//! What tells the player how to go fast, and that they do
//! ([`crate::sky::warp`]): the ship's Warp button by its picture at the foot
//! of the view, streaks that go by in warp, and the names of the planets at
//! the arrows of space.
//!
//! It reads the ship and the view, and decides nothing.

use bevy::prelude::*;
use bevy::sprite::Anchor;

use ambition_mount::{ActiveRides, EnclosesRider};
use ambition_platformer2d_core::{config::world_to_bevy, BodyEffects, BodyKinematics};
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, InRoomInstance, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_platformer2d_shared_tangle::markers::ControlledSubject;
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use ambition_render::rendering::control_legend::ControlLegend;
use ambition_render::rendering::{PreparedSpriteFrame, RoomVisual, ViewCameraSet, WorldSprite, WorldSpriteRaster, WorldText};
use ambition_sim_view::camera_snapshot::{ResolvedCameraFrame, ResolvedCameraSnapshot};
use ambition_sim_view::ResolvedViewSubject;

mod instruments;
use crate::sky::course;
use crate::sky::warp::{warp_of, DRIVE, FASTEST, WARP};
use crate::sky::{planets_in, smoothstep, space_at, Planet, PLANETS};

/// Over the cast and the marks of space.
const SIGN_Z: f32 = 61.0;
/// Behind the cast.
const STREAK_Z: f32 = -0.3;
/// How far under the middle of the view the button is, as a share of its
/// height: under the marks of the planets.
const BUTTON: f32 = 0.465;
/// The view height that the text is drawn for: it keeps its size on the screen.
const TEXT_VIEW: f32 = 720.0;
const STREAKS: u32 = 36;
/// Two names nearer than this overlap, px at [`TEXT_VIEW`].
const NAME_ROOM: Vec2 = Vec2::new(170.0, 26.0);

/// A line of text at the foot of the view, or a planet's name.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum Sign {
    /// The button, while the ship can start warp.
    Start,
    /// The button, in warp.
    Stop,
    Planet(usize),
    Course(usize),
    CourseInfo,
    ChartName(usize),
}

/// One streak: its place across the view and its start along it, from 0 to 1.
#[derive(Component, Clone, Copy, Debug)]
struct Streak {
    across: f32,
    along: f32,
    long: f32,
}

pub fn install(app: &mut App) {
    instruments::install(app);
    // Run once more after the last ship leaves so that the wind stops.
    app.add_systems(Update, wind.after(ViewCameraSet));
    let mut a_ship_or_a_sign = bevy_system_sleep::any::<Or<(With<EnclosesRider>, With<Sign>)>>();
    let mut in_space = super::in_a_room(|room| space_at(&room.id).is_some());
    let in_use = move |world: &World| a_ship_or_a_sign(world) || in_space(world);
    bevy_system_sleep::sleep_until(app, &[], in_use, |app| {
        app.add_systems(
            Update,
            (hang_the_signs, pose_the_signs, pose_the_streaks, instruments::pose).chain().after(ViewCameraSet),
        );
    });
}

fn wind(
    pilots: Pilots,
    rooms: LiveRoomSpecs,
    loops: Option<ambition_sfx::SfxLoopWriter>,
    mut blowing: Local<bool>,
) {
    let Some(mut loops) = loops else { return };
    let key = ambition_sfx::SfxLoopKey(u64::from_be_bytes(*b"SHIPWIND"));
    let audible = pilots.views.iter().filter_map(|(view, _)| view.frame()).any(|frame| {
        let Some((_, Some(ship))) = pilots.view_of(InRoomInstance(frame.room)) else { return false };
        let Some(room) = rooms.definition_in(frame.room) else { return false };
        let Ok((_, _, body, _)) = pilots.ships.get(ship.entity) else { return false };
        crate::sky::warp::buffeting(room.id(), body.pos, body.vel) > 0.1
    });
    if audible {
        loops.hold(key, ambition_sfx::ids::HAZARD_WIND_GUST_LOOP, ambition_sfx::SfxEmitter::Global, 0.45);
        *blowing = true;
    } else if std::mem::take(&mut *blowing) {
        loops.stop(key, 0.6);
    }
}

fn dice(index: u32, salt: u32) -> f32 {
    let mixed = index.wrapping_mul(2_654_435_761).wrapping_add(salt.wrapping_mul(40_503)) ^ 0x9E37_79B9;
    (mixed.wrapping_mul(2_246_822_519) >> 8) as f32 / (1u32 << 24) as f32
}

/// Give a room its signs when a ship is in it, and space its names.
fn hang_the_signs(
    mut commands: Commands,
    rooms: LiveRoomSpecs,
    hung: Query<(&InRoomInstance, &Sign)>,
    ships: Query<&InRoomInstance, With<EnclosesRider>>,
    session: Option<Res<ActiveSessionScope>>,
) {
    let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else { return };
    for (room, definition) in rooms.live_rooms() {
        let scope = scope.in_room(Some(room));
        let has = |wanted: Sign| hung.iter().any(|(stamp, sign)| stamp.0 == room && *sign == wanted);
        let text = |words: String, size: f32| {
            (
                WorldText,
                Text2d::new(words),
                TextFont { font_size: bevy::text::FontSize::Px(size), ..default() },
                TextColor(Color::NONE),
                Anchor::CENTER,
                Transform::from_xyz(0.0, 0.0, SIGN_Z),
                RoomVisual,
            )
        };
        for planet in planets_in(&rooms.rooms().spec(definition).id) {
            if !has(Sign::Planet(planet.index())) {
                commands.spawn_session_scoped(scope, (text(planet.title.into(), 20.0), Sign::Planet(planet.index())));
            }
        }
        if has(Sign::Start) || !ships.iter().any(|stamp| stamp.0 == room) {
            continue;
        }
        if let Some(space) = course::space(definition.spec()) {
            for planet in planets_in(space) {
                commands.spawn_session_scoped(scope, (text(planet.title.trim_start_matches("The ").into(), 17.0), Sign::ChartName(planet.index())));
                let line = format!("{{action:{}}} Next planet     Hold {{action:{}}} Fly to {}", course::NEXT, course::FOLLOW, planet.title);
                let legend = ControlLegend::for_text(&line).expect("course controls");
                commands.spawn_session_scoped(scope, (text(legend.unresolved_text(), 23.0), legend, Sign::Course(planet.index())));
            }
            commands.spawn_session_scoped(scope, (text(String::new(), 19.0), Sign::CourseInfo));
            instruments::hang(&mut commands, scope, space);
        }
        for (sign, words) in [(Sign::Start, "Warp"), (Sign::Stop, "Stop warp")] {
            let legend = ControlLegend::for_text(&format!("{{action:{DRIVE}}}  {words}")).expect("it names a control");
            commands.spawn_session_scoped(scope, (text(legend.unresolved_text(), 30.0), legend, sign));
        }
        for index in 0..STREAKS {
            let streak = Streak { across: dice(index, 1), along: dice(index, 2), long: dice(index, 3) };
            commands.spawn_session_scoped(
                scope,
                (
                    WorldSprite,
                    PreparedSpriteFrame::centered(Sprite::from_color(Color::NONE, Vec2::ONE)).with_plane(),
                    Transform::from_xyz(0.0, 0.0, STREAK_Z),
                    RoomVisual,
                    streak,
                ),
            );
        }
    }
}

/// The ship in the view, with its velocity and drive state.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Flown {
    entity: Entity,
    fitted: bool,
    guided: bool,
    vel: Vec2,
    warp: Option<f32>,
}

/// The views of this machine, and the ships that the bodies they follow are in.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Pilots<'w, 's> {
    views: Query<'w, 's, (&'static ResolvedCameraSnapshot, Option<&'static ResolvedViewSubject>)>,
    controlled: Option<Res<'w, ControlledSubject>>,
    status: Query<'w, 's, &'static ambition_combat::extension::status::BodyStatuses>,
    rides: ActiveRides<'w, 's>,
    ships: Query<'w, 's, (&'static InRoomInstance, &'static EnclosesRider, &'static BodyKinematics, &'static BodyEffects)>,
}

impl Pilots<'_, '_> {
    pub(super) fn aboard(&self, room: InRoomInstance) -> bool {
        self.view_of(room).is_some_and(|(_, ship)| ship.is_some())
    }

    /// The ship in `room` that `pilot` is inside.
    fn ship_of(&self, pilot: Entity, room: InRoomInstance) -> Option<Flown> {
        let entity = self.rides.mount_of(pilot)?;
        let (stamp, cabin, body, effects) = self.ships.get(entity).ok()?;
        let fitted = cabin.controls.0.iter().any(|control| control.id.as_str() == DRIVE);
        let guided = cabin.controls.0.iter().any(|spec| spec.id.as_str() == course::FOLLOW);
        (stamp.0 == room.0 && (fitted || guided)).then(|| Flown {
            entity, fitted, guided, vel: Vec2::new(body.vel.x, -body.vel.y), warp: effects.holds(WARP).then(|| warp_of(effects))
        })
    }

    /// The view that the signs of `room` are hung in, and the ship that its
    /// player is inside. A view of a pilot comes before another view of the
    /// same room.
    fn view_of(&self, room: InRoomInstance) -> Option<(&ResolvedCameraFrame, Option<Flown>)> {
        let default = self.controlled.as_ref().and_then(|controlled| controlled.0);
        let mut views = self.views.iter().filter_map(|(view, follows)| {
            let frame = view.frame().filter(|frame| frame.room == room.0)?;
            // A view that names no body follows the default one.
            let pilot = follows.and_then(|follows| follows.0).or(default);
            Some((frame, pilot.and_then(|pilot| self.ship_of(pilot, room))))
        });
        let first = views.next()?;
        if first.1.is_some() { Some(first) } else { Some(views.find(|(_, ship)| ship.is_some()).unwrap_or(first)) }
    }
}

/// The place for a name at `at`: under the `placed` names that it would overlap.
fn under(placed: impl Iterator<Item = Vec2>, at: Vec2) -> Vec2 {
    let over = |other: Vec2| (other - at).abs().cmplt(NAME_ROOM).all();
    let lowest = placed.filter(|other| over(*other)).map(|other| other.y).reduce(f32::min);
    Vec2::new(at.x, lowest.map_or(at.y, |y| at.y.min(y - NAME_ROOM.y)))
}

fn pose_the_signs(
    rooms: LiveRoomSpecs,
    pilots: Pilots,
    mut signs: Query<(&Sign, &InRoomInstance, &mut Transform, &mut TextColor, &mut Text2d)>,
) {
    for (sign, stamp, mut transform, mut color, mut text) in &mut signs {
        let Some(definition) = rooms.definition_in(stamp.0) else { continue };
        let Some((frame, ship)) = pilots.view_of(*stamp) else { continue };
        let world = &definition.spec().world;
        let view = frame.snapshot.visible_view;
        let turn = Quat::from_rotation_z(frame.snapshot.rotation_radians);
        let middle = world_to_bevy(world, frame.snapshot.center_world, SIGN_Z);
        let warp = ship.filter(|s| s.fitted).map(|ship| ship.warp);
        let (offset, alpha) = match sign {
            Sign::Start => (turn * Vec3::new(0.0, -view.y * BUTTON, 0.0), if warp == Some(None) { 1.0 } else { 0.0 }),
            Sign::Stop => (turn * Vec3::new(0.0, -view.y * BUTTON, 0.0), if matches!(warp, Some(Some(_))) { 1.0 } else { 0.0 }),
            Sign::ChartName(index) => {
                let p = &PLANETS[*index];
                let width = view.x * TEXT_VIEW / view.y;
                let mut at = instruments::chart_point(p.space, width, p.at());
                at.x = at.x.clamp(78.0 - width * 0.5, 176.0 - width * 0.5);
                at.y += if at.y < 155.0 { 18.0 } else { -18.0 };
                (turn * (at * view.y / TEXT_VIEW).extend(0.0), f32::from(ship.is_some_and(|s| s.guided)))
            }
            Sign::CourseInfo => {
                let info = ship.filter(|s| s.guided).and_then(|s| {
                    let target = course::destination(definition.spec(), pilots.status.get(s.entity).ok())?;
                    Some(instruments::readout(definition.spec(), frame.follow_world, target))
                });
                let visible = info.is_some();
                if let Some(info) = info {
                    if text.0 != info { text.0 = info; }
                }
                (turn * Vec3::new(0.0, view.y * 0.416, 0.0), f32::from(visible))
            }
            Sign::Course(index) => {
                let target = ship.filter(|s| s.guided).and_then(|s| course::destination(definition.spec(), pilots.status.get(s.entity).ok()));
                let visible = target.is_some_and(|planet| planet.index() == *index);
                (turn * Vec3::new(0.0, view.y * 0.46, 0.0), f32::from(visible))
            }
            Sign::Planet(index) => {
                // On the screen, from its middle: inside the arrow, and gone with it.
                let name = |index: usize| {
                    let planet = &PLANETS[index];
                    let away = (world_to_bevy(world, planet.at(), SIGN_Z) - middle).truncate();
                    let way = away.normalize_or(Vec2::Y).extend(0.0);
                    let shown = smoothstep([0.0, view.y * 0.15], away.length() - planet.radius() - view.y * super::sky::MARK_ARROW);
                    // Leave space for the full label when the arrow points sideways.
                    let direction = (turn.inverse() * way).truncate();
                    let gap = direction.abs().dot(NAME_ROOM * 0.5) + 20.0;
                    (direction * (TEXT_VIEW * super::sky::MARK_ARROW - gap), shown)
                };
                let others = planets_in(PLANETS[*index].space).map(Planet::index).filter(|other| other < index).map(name).filter(|(_, shown)| *shown > 0.0).map(|(at, _)| at);
                let (at, shown) = name(*index);
                (turn * (under(others, at) * view.y / TEXT_VIEW).extend(0.0), shown)
            }
        };
        transform.set_if_neq(
            Transform::from_translation(middle + offset)
                .with_rotation(turn)
                .with_scale(Vec3::new(view.y / TEXT_VIEW, view.y / TEXT_VIEW, 1.0)),
        );
        color.set_if_neq(TextColor(Color::srgba(1.0, 0.95, 0.80, alpha)));
    }
}

/// Streaks go by against the ship's way, longer and brighter as it goes faster.
fn pose_the_streaks(
    time: Res<Time>,
    rooms: LiveRoomSpecs,
    pilots: Pilots,
    mut streaks: Query<(&mut Streak, &InRoomInstance, &mut Transform, WorldSpriteRaster)>,
) {
    for (mut streak, stamp, mut transform, mut raster) in &mut streaks {
        let view = pilots.view_of(*stamp);
        let fast = view.and_then(|(_, ship)| ship).map_or(0.0, |ship| smoothstep([1.1, FASTEST * 0.7], ship.warp.unwrap_or(1.0)));
        let color = Color::srgba(0.80, 0.90, 1.0, (0.15 + 0.55 * fast) * f32::from(fast > 0.0));
        raster.edit(|sprite| {
            if sprite.color != color {
                sprite.color = color;
            }
        });
        let Some((frame, Some(Flown { vel, .. }))) = view.filter(|_| fast > 0.0) else { continue };
        let Some(definition) = rooms.definition_in(stamp.0) else { continue };
        let view = frame.snapshot.visible_view;
        let way = vel.normalize_or(Vec2::X);
        let across = view.length();
        streak.along = (streak.along - time.delta_secs() * (0.8 + 2.2 * fast) * (0.6 + 0.8 * streak.long)).rem_euclid(1.0);
        let at = way * (streak.along - 0.5) * across + way.perp() * (streak.across - 0.5) * across;
        let middle = world_to_bevy(&definition.spec().world, frame.snapshot.center_world, STREAK_Z);
        let long = view.y * (0.03 + 0.28 * fast) * (0.5 + streak.long);
        *transform = Transform::from_translation(middle + at.extend(0.0))
            .with_rotation(Quat::from_rotation_arc_2d(Vec2::X, way))
            .with_scale(Vec3::new(long, view.y * 0.0028, 1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_would_cover_another_goes_under_it() {
        let first = Vec2::new(-250.0, 10.0);
        assert_eq!(under([first].into_iter(), Vec2::new(-245.0, 14.0)), Vec2::new(-245.0, 10.0 - NAME_ROOM.y));
        let far = Vec2::new(0.0, -250.0);
        assert_eq!(under([first].into_iter(), far), far);
    }

    /// Two players of one machine, each in a room of its own and with a view
    /// of its own. The second one is in a ship with a drive. Its button is in
    /// its own room, and the first room has none.
    #[test]
    fn the_button_is_shown_to_the_player_who_flies() {
        use ambition_characters::action_scheme::VehicleControls;
        use ambition_entity_catalog::action_scheme::{ActionGate, ActionId, ActionSpec, ControlSlot};
        use ambition_mount::{MountSlot, RidingOn};
        use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let rooms = [LiveRoomInstance::ACTIVATION, LiveRoomInstance::ACTIVATION.next()];
        let [first, second] = rooms.map(|room| {
            let body = world.spawn(InRoomInstance(room)).id();
            let frame = ResolvedCameraFrame { snapshot: default(), follow_world: Vec2::ZERO, room };
            world.spawn((ResolvedCameraSnapshot(Some(frame)), ResolvedViewSubject(Some(body))));
            body
        });
        world.insert_resource(ControlledSubject(Some(first)));
        let drive = ActionSpec {
            id: ActionId::new(DRIVE),
            slot: ControlSlot::Burst,
            display_name: None,
            visual: None,
            gate: ActionGate::Technique(DRIVE.into()),
        };
        let cabin = EnclosesRider { controls: VehicleControls(vec![drive]), speed: 100.0 };
        let ship = world
            .spawn((InRoomInstance(rooms[1]), cabin, BodyKinematics::default(), BodyEffects::default(), MountSlot { rider: Some(second) }))
            .id();
        world.entity_mut(second).insert(RidingOn { mount: ship });

        let flown = world.run_system_once(move |pilots: Pilots| rooms.map(|room| pilots.view_of(InRoomInstance(room)).expect("the room has a view").1)).unwrap();
        assert_eq!(flown, [None, Some(Flown { entity: ship, fitted: true, guided: false, vel: Vec2::new(0.0, -0.0), warp: None })]);
    }
}
