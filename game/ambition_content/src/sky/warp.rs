//! Warp, the fast flight of the Ship of the Imagination
//! (`docs/planning/engine/continuous-space-travel-spike.md`, S5). The ship's
//! warp drive is an upgrade (`warpdrive` in `items.ron`): with it, the ship
//! has a Warp button. One press starts warp and the next one ends it. In warp
//! the ship goes faster and faster the way it is steered: a little in a room,
//! more in a sky, and most in space. In space it slows by itself before a
//! planet's pull, so it does not hit the planet at full speed.
//!
//! Between the planets nothing pulls, so a body whose flight is off drifts, and
//! keeps the down it had ([`next_down`]).
//!
//! Both are timed effects on the body, so they rewind and end with its others.
//! The ship is in warp while it holds the effect.

use ambition_platformer2d::world::rooms::LiveRoomDefinition;
use ambition_platformer2d_core::effects::{BodyEffects, EffectSource, NumericAttribute, NumericOp};
use ambition_platformer2d_core::{self as ae, BodyKinematics};
use ambition_platformer2d_shared_tangle::frame_env::{FrameResolveSet, KeptDown};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
use bevy::prelude::*;

use ambition_characters::action_scheme::{declare_native_technique_route, ResolvedTechniqueEdges, VehicleControls};
use ambition_characters::control::ActorControl;
use ambition_entity_catalog::action_scheme::{ActionGate, ActionId, ActionSpec, ControlSlot};
use ambition_mount::{ActiveRides, EnclosesRider, MountSlot};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::items::{ItemCatalogRead, OwnedItems};

use super::{planets_in, round_factor, space_at, Planet, GROUND_Y};
use crate::imagination_ship::SHIP;

/// The effect source of warp: its term is how many times faster the ship flies.
pub const WARP: EffectSource = EffectSource::named("ambition.warp");
const THICK_AIR: EffectSource = EffectSource::named("ambition.thick_air");
/// A unit of longitude covers more distance at altitude.
const ROUND_THE_PLANET: EffectSource = EffectSource::named("ambition.round_the_planet");
/// The effect source of the free fall between the planets.
const ADRIFT: EffectSource = EffectSource::named("ambition.adrift");

/// The most that warp multiplies the speed of flight, in space, in a sky, and
/// in any other room.
pub const FASTEST: f32 = 10.0;
const FASTEST_IN_A_SKY: f32 = 3.0;
const FASTEST_IN_A_ROOM: f32 = 1.6;
/// How long it takes to get to the fastest from rest.
const SECONDS_TO_FASTEST: f32 = 2.0;
/// How far from a pull each more of the ship's own speed is allowed: it slows
/// as it comes in.
const SLOWING: f32 = 900.0;
/// A ship this slow is not going anywhere.
const UNDER_WAY: f32 = 200.0;
/// How long an effect stays when nothing renews it.
const HOLD: f32 = 0.25;

/// How near a body's down must be to a planet's (cosine) to follow it with the
/// stick held.
const IN_LINE: f32 = 0.5;

/// The ship's warp button, as its scheme and its prompt name it.
pub const DRIVE: &str = "ship_warp";
/// The item that is the drive.
const DRIVE_ITEM: &str = "warpdrive";

/// Whether `at` is out of the pull of every planet of `space`.
fn adrift(space: &str, at: ae::Vec2) -> bool {
    planets_in(space).all(|planet| planet.at().distance(at) > planet.pull())
}

/// How far a body at `at` in `space` that goes the way `way` is from the first
/// pull it meets. 0 in one, infinite when it meets none.
fn to_pull(space: &str, at: ae::Vec2, way: ae::Vec2) -> f32 {
    let meets = |planet: &Planet| {
        let away = planet.at() - at;
        let (along, pull) = (away.dot(way), planet.pull());
        if away.length() <= pull {
            return 0.0;
        }
        let half = pull * pull - (away.length_squared() - along * along);
        if along <= 0.0 || half <= 0.0 { f32::INFINITY } else { (along - half.sqrt()).max(0.0) }
    };
    planets_in(space).map(meets).fold(f32::INFINITY, f32::min)
}

/// The most warp gives a ship in the room `id`, at `at` with velocity `vel`.
fn limit(id: &str, at: ae::Vec2, vel: ae::Vec2) -> f32 {
    if space_at(id).is_some() {
        FASTEST.min(FASTEST_IN_A_SKY + to_pull(id, at, vel.normalize_or_zero()) / SLOWING)
    } else if Planet::with_sky(id).is_some() {
        let high = super::smoothstep([super::BOTTOM + 150.0, super::BOTTOM + 1150.0], GROUND_Y - at.y);
        FASTEST_IN_A_ROOM + high * (FASTEST_IN_A_SKY - FASTEST_IN_A_ROOM)
    } else {
        FASTEST_IN_A_ROOM
    }
}

/// A velocity in the room `id`, as the picture moves: a way round a planet
/// counts for more, the higher it is flown.
fn in_the_picture(id: &str, at: ae::Vec2, vel: ae::Vec2) -> ae::Vec2 {
    let round = Planet::with_sky(id).map_or(1.0, |planet| round_factor(planet, GROUND_Y - at.y));
    ae::Vec2::new(vel.x * round, vel.y)
}

/// The fraction of the atmosphere below the ship.
fn altitude(id: &str, at: ae::Vec2) -> f32 {
    if space_at(id).is_some() {
        1.0
    } else if Planet::with_sky(id).is_some() {
        ((GROUND_Y - at.y - super::BOTTOM) / (super::TOP - super::BOTTOM)).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn air(height: f32, times: f32) -> f32 {
    let density = 1.0 - super::smoothstep([0.0, 1.0], height);
    let bypass = ((times - 1.0) / (FASTEST_IN_A_ROOM - 1.0)).clamp(0.0, 1.0);
    1.0 - 0.45 * density * (1.0 - bypass)
}

pub(crate) fn buffeting(id: &str, at: ae::Vec2, velocity: ae::Vec2) -> f32 {
    let speed = in_the_picture(id, at, velocity).length();
    (1.0 - super::smoothstep([0.0, 0.4], altitude(id, at))) * super::smoothstep([UNDER_WAY, 500.0], speed)
}

/// How many times faster the ship flies now, from how much faster it did.
fn warp(id: &str, at: ae::Vec2, vel: ae::Vec2, before: f32, dt: f32) -> f32 {
    if in_the_picture(id, at, vel).length() < UNDER_WAY {
        return 1.0;
    }
    (before + (FASTEST - 1.0) * dt / SECONDS_TO_FASTEST).min(limit(id, at, vel))
}

/// How many times faster `effects` make the body fly.
pub fn warp_of(effects: &BodyEffects) -> f32 {
    effects
        .iter()
        .filter(|application| application.source == WARP)
        .flat_map(|application| &application.terms)
        .find_map(|(_, op)| if let NumericOp::Mul(times) = op { Some(*times) } else { None })
        .unwrap_or(1.0)
}

/// Fit the ship with its drive while the bag holds one. God mode's Every Item
/// fits it always.
fn fit_the_drive(
    owned: Option<Res<OwnedItems>>,
    items: ItemCatalogRead,
    powers: Option<Res<ae::DeveloperPowers>>,
    rooms: Query<(&LiveRoomInstance, &LiveRoomDefinition)>,
    mut ships: Query<(&CharacterForm, &InRoomInstance, &mut EnclosesRider)>,
) {
    if ships.is_empty() {
        return;
    }
    let owns = |owned: Res<OwnedItems>| items.get().item(DRIVE_ITEM).is_some_and(|drive| owned.has(drive));
    let fitted = powers.is_some_and(|powers| powers.every_item) || owned.is_some_and(owns);
    for (form, stamp, mut cabin) in &mut ships {
        if form.id() != SHIP { continue; }
        let Some((_, room)) = rooms.iter().find(|(id, _)| **id == stamp.0) else { continue };
        let navigation = super::course::space(room.spec()).is_some();
        let has = |id: &str| cabin.controls.0.iter().any(|spec| spec.id.as_str() == id);
        if has(DRIVE) != fitted || has(super::course::FOLLOW) != navigation {
            let mut controls = VehicleControls(fitted.then(drive).into_iter().collect());
            if navigation { controls.0.extend(super::course::controls()); }
            cabin.controls = controls;
        }
    }
}

fn drive() -> ActionSpec {
    ActionSpec {
        id: ActionId::new(DRIVE),
        slot: ControlSlot::Burst,
        display_name: Some("Warp".into()),
        visual: None,
        gate: ActionGate::Technique(DRIVE.into()),
    }
}

/// A press of the button starts warp, and the next one ends it.
fn work_the_drive(
    rides: ActiveRides,
    pilots: Query<&ResolvedTechniqueEdges>,
    mut ships: Query<(&CharacterForm, &mut BodyEffects)>,
) {
    for (pilot, ship) in rides.pairs() {
        if !pilots.get(pilot).is_ok_and(|edges| edges.pressed(DRIVE)) {
            continue;
        }
        let Ok((form, mut effects)) = ships.get_mut(ship) else { continue };
        if form.id() != SHIP {
            continue;
        }
        if effects.holds(WARP) {
            effects.end(WARP);
        } else {
            effects.grant(WARP, &[(NumericAttribute::Flight, NumericOp::Mul(1.0))], HOLD);
        }
    }
}

/// The down of a body in `space`, from the one it kept. Between the planets it
/// keeps its down. In a pull its down is the way to that planet's middle, but a
/// body that comes in some other way up turns only when its stick is let go:
/// a held stick means the same way until then. If it turned at once, a stick
/// held up on the way to a planet would take the body away from it again.
pub fn next_down(space: &str, at: ae::Vec2, kept: Option<ae::Vec2>, steered: bool) -> ae::Vec2 {
    let inward = planets_in(space)
        .map(|planet| (planet.at() - at, planet.pull()))
        .find(|(away, pull)| away.length() < *pull)
        .and_then(|(away, _)| away.try_normalize());
    match (inward, kept) {
        (None, kept) => kept.unwrap_or(ae::DEFAULT_GRAVITY_DIR),
        (Some(inward), Some(kept)) if steered && kept.dot(inward) < IN_LINE => kept,
        (Some(inward), _) => inward,
    }
}

/// Give each controlled body in space its down, and take it back elsewhere.
fn keep_the_down(
    rooms: Query<(&LiveRoomInstance, &LiveRoomDefinition)>,
    mut bodies: Query<(Entity, &InRoomInstance, &BodyKinematics, &ActorControl, Option<&mut KeptDown>)>,
    mut commands: Commands,
) {
    for (entity, stamp, body, control, kept) in &mut bodies {
        let space = rooms.iter().find(|(room, _)| **room == stamp.0).map(|(_, definition)| definition.id());
        let Some(space) = space.filter(|id| space_at(id).is_some()) else {
            if kept.is_some() {
                commands.entity(entity).remove::<KeptDown>();
            }
            continue;
        };
        let steered = control.0.locomotion.vec().length() > 0.2;
        let down = next_down(space, body.pos, kept.as_ref().map(|kept| kept.0), steered);
        match kept {
            Some(mut kept) => {
                kept.set_if_neq(KeptDown(down));
            }
            None => {
                commands.entity(entity).insert(KeptDown(down));
            }
        }
    }
}

/// The ships in warp, and the free fall of each body between the planets.
fn fly_between_planets(
    time: Res<ambition_time::WorldTime>,
    rooms: Query<(&LiveRoomInstance, &LiveRoomDefinition)>,
    mut bodies: Query<(&InRoomInstance, &BodyKinematics, &mut BodyEffects, Option<&MountSlot>, Option<&CharacterForm>)>,
    mut shakes: MessageWriter<ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest>,
) {
    let dt = time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    for (stamp, body, mut effects, slot, form) in &mut bodies {
        let warping = effects.holds(WARP);
        let Some((_, room)) = rooms.iter().find(|(room, _)| stamp.0 == **room) else { continue };
        if space_at(room.id()).is_some() && adrift(room.id(), body.pos) {
            effects.grant(ADRIFT, &[(NumericAttribute::Gravity, NumericOp::Mul(0.0))], HOLD);
        }
        if let Some(planet) = Planet::with_sky(room.id()) {
            let width = round_factor(planet, GROUND_Y - body.pos.y);
            effects.grant(ROUND_THE_PLANET, &[(NumericAttribute::FlightSideDistance, NumericOp::Mul(width))], HOLD);
        } else if effects.holds(ROUND_THE_PLANET) {
            effects.end(ROUND_THE_PLANET);
        }
        let piloted = slot.is_some_and(|slot| slot.rider.is_some());
        let times = if warping && piloted {
            let times = warp(room.id(), body.pos, body.vel, warp_of(&effects), dt);
            effects.grant(WARP, &[(NumericAttribute::Flight, NumericOp::Mul(times))], HOLD);
            times
        } else {
            if warping {
                effects.end(WARP);
            }
            1.0
        };
        let ship = form.is_some_and(|form| form.id() == SHIP);
        let factor = if ship { air(altitude(room.id(), body.pos), times) } else { 1.0 };
        if factor < 1.0 {
            effects.grant(THICK_AIR, &[(NumericAttribute::Flight, NumericOp::Mul(factor))], HOLD);
        } else if effects.holds(THICK_AIR) {
            effects.end(THICK_AIR);
        }
        if ship && piloted {
            let amplitude_px = 0.85 * buffeting(room.id(), body.pos, body.vel);
            if amplitude_px > 0.0 {
                shakes.write(ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest {
                    room: Some(stamp.0), amplitude_px,
                });
            }
        }
    }
}

pub(crate) fn install(app: &mut App) {
    use ambition_platformer2d::runtime::in_base_mode;
    use ambition_platformer2d::actors::control::{AcceptedControlReaders, BodyControlGate};
    use ambition_platformer2d_shared_tangle::schedule::{GameplayGated, SimScheduleExt};
    super::course::install(app);
    let sim = app.sim_schedule();
    declare_native_technique_route(app, DRIVE, "ambition_content::sky::warp", "Burst, in `work_the_drive`");
    app.add_systems(sim, keep_the_down.run_if(in_base_mode).before(FrameResolveSet));
    app.add_systems(sim, fit_the_drive.run_if(in_base_mode).before(BodyControlGate));
    app.add_systems(sim, work_the_drive.in_set(AcceptedControlReaders));
    app.add_systems(sim, fly_between_planets.in_set(GameplayGated));
}

#[cfg(test)]
mod tests {
    use super::super::{PLANETS, SPACE};
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn the_air_thins_across_the_sky_and_warp_cuts_through_it() {
        let sky = PLANETS[0].sky;
        let at = |h| ae::Vec2::new(0.0, GROUND_Y - h);
        let bottom = at(super::super::BOTTOM);
        let top = at(super::super::TOP);
        let speed = |id, p| 820.0 * air(altitude(id, p), 1.0);
        assert_eq!(speed("town", bottom), speed(sky, bottom));
        assert_eq!(speed(sky, top), speed(SPACE, top));
        assert!((speed(sky, bottom) - 450.0).abs() < 2.0);
        assert!((speed(sky, bottom.lerp(top, 0.5)) - 635.5).abs() < 1.0);
        assert_eq!(speed(sky, top), 820.0);
        for t in 0..=10 {
            let h = t as f32 / 10.0;
            assert_eq!(air(h, FASTEST_IN_A_ROOM), 1.0);
            assert_eq!(air(h, FASTEST_IN_A_SKY), 1.0);
        }
    }

    /// From the edge of one planet's pull to the edge of the other's: warp is
    /// much shorter than flight, and the ship has slowed when it gets there.
    #[test]
    fn a_leg_is_short_and_the_ship_slows_before_the_planet() {
        const OWN: f32 = 820.0;
        let (from, to) = (&PLANETS[0], &PLANETS[2]);
        let way = (to.at() - from.at()).normalize();
        let mut at = from.at() + way * (from.pull() + 1.0);
        let leg = to_pull(SPACE, at, way);
        let (mut times, mut seconds, mut most) = (1.0f32, 0.0, 1.0f32);
        while to_pull(SPACE, at, way) > 0.0 {
            times = warp(SPACE, at, way * OWN * times, times, DT);
            most = most.max(times);
            at += way * OWN * times * DT;
            seconds += DT;
            assert!(seconds < 60.0, "it does not get there");
        }
        assert_eq!(most, FASTEST);
        assert!(times < FASTEST_IN_A_SKY * 1.1, "it comes in at {times} times its speed");
        assert!(seconds < leg / OWN * 0.25, "{seconds} s, and {} s without warp", leg / OWN);
    }

    /// The picture goes as fast round a planet as up from it, at each height,
    /// and warp holds on the smallest one.
    #[test]
    fn one_speed_round_each_planet() {
        for planet in &PLANETS {
            for height in [900.0, 1800.0, 3200.0] {
                let at = ae::Vec2::new(planet.home_x(), GROUND_Y - height);
                for course in [ae::Vec2::X, ae::Vec2::NEG_Y, ae::Vec2::new(0.6, -0.8)] {
                    let vel = ae::Vec2::new(course.x / round_factor(planet, height), course.y) * 820.0;
                    let seen = in_the_picture(planet.sky, at, vel).length();
                    assert!((seen - 820.0).abs() < 1.0, "{} at {height}: {seen}", planet.title);
                    assert!(warp(planet.sky, at, vel, 1.5, DT) > 1.5, "warp stops round {}", planet.title);
                }
            }
        }
    }

    /// A stick held up takes a body out of one pull and into the next, and does
    /// not turn it back at either edge.
    #[test]
    fn a_held_stick_goes_one_way_across_space() {
        let (from, to) = (&PLANETS[0], &PLANETS[2]);
        let way = (to.at() - from.at()).normalize();
        let mut at = from.at() + way * from.pull() * 0.9;
        let mut down = next_down(SPACE, at, None, true);
        assert!(down.dot(way) < -0.99, "up is the way out");
        while (to.at() - at).length() > to.pull() * 0.8 {
            down = next_down(SPACE, at, Some(down), true);
            at -= down * 50.0;
            assert!((to.at() - at).length() < (to.at() - from.at()).length(), "it turned back at {at:?}");
        }
        assert!(next_down(SPACE, at, Some(down), false).dot(way) > 0.99, "a free stick lets the planet turn it");
    }

    /// It goes as fast whichever way it is steered, and slows for a planet
    /// that is only grazed.
    #[test]
    fn a_ship_warps_any_way_and_slows_only_for_a_planet_ahead() {
        let (from, to) = (&PLANETS[0], &PLANETS[2]);
        let way = (to.at() - from.at()).normalize();
        let between = from.at() + way * (from.pull() + 9000.0);
        assert_eq!(limit(SPACE, between, way.perp() * 820.0), FASTEST);
        // 1000 short of the pull, on a line 0.6 of the pull to the side of its middle.
        let edge = to.at() + way.perp() * to.pull() * 0.6 - way * (to.pull() * 0.8 + 1000.0);
        assert!((to_pull(SPACE, edge, way) - 1000.0).abs() < 5.0);
        assert!(limit(SPACE, edge, way * 820.0) < 6.0, "it does not see the edge of the pull");
        let past = to.at() + way.perp() * to.pull() * 1.1 - way * (to.pull() + 1000.0);
        assert_eq!(limit(SPACE, past, way * 820.0), FASTEST, "it slows for a planet it misses");
        assert_eq!(warp(SPACE, between, way * 100.0, 4.0, DT), 1.0, "a ship at rest");
    }
}
