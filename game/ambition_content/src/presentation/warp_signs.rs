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
use ambition_render::rendering::{PreparedSpriteFrame, RoomVisual, ViewCameraSet, WorldSpriteRaster};
use ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot;

use crate::sky::warp::{warp_of, DRIVE, FASTEST, WARP};
use crate::sky::{smoothstep, PLANETS, SPACE};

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
}

/// One streak: its place across the view and its start along it, from 0 to 1.
#[derive(Component, Clone, Copy, Debug)]
struct Streak {
    across: f32,
    along: f32,
    long: f32,
}

pub fn install(app: &mut App) {
    app.add_systems(
        Update,
        (hang_the_signs, pose_the_signs, pose_the_streaks)
            .chain()
            .after(ViewCameraSet)
            .run_if(any_with_component::<EnclosesRider>.or_else(any_with_component::<Sign>).or_else(in_space)),
    );
}

fn in_space(rooms: LiveRoomSpecs) -> bool {
    rooms.live_rooms().any(|(_, definition)| rooms.rooms().spec(definition).id == SPACE)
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
                Text2d::new(words),
                TextFont { font_size: bevy::text::FontSize::Px(size), ..default() },
                TextColor(Color::NONE),
                Anchor::CENTER,
                Transform::from_xyz(0.0, 0.0, SIGN_Z),
                RoomVisual,
            )
        };
        if rooms.rooms().spec(definition).id == SPACE && !has(Sign::Planet(0)) {
            for (index, planet) in PLANETS.iter().enumerate() {
                commands.spawn_session_scoped(scope, (text(planet.title.into(), 20.0), Sign::Planet(index)));
            }
        }
        if has(Sign::Start) || !ships.iter().any(|stamp| stamp.0 == room) {
            continue;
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
                    PreparedSpriteFrame::centered(Sprite::from_color(Color::NONE, Vec2::ONE)).with_plane(),
                    Transform::from_xyz(0.0, 0.0, STREAK_Z),
                    RoomVisual,
                    streak,
                ),
            );
        }
    }
}

/// The ship that the player at this screen is inside, if it has a drive: its
/// room, its velocity, and its warp if it is in it.
fn ship_of(
    controlled: Option<&ControlledSubject>,
    rides: &ActiveRides,
    ships: &Query<(&InRoomInstance, &EnclosesRider, &BodyKinematics, &BodyEffects)>,
) -> Option<(InRoomInstance, Vec2, Option<f32>)> {
    let ship = rides.mount_of(controlled?.0?)?;
    let (room, cabin, body, effects) = ships.get(ship).ok()?;
    let fitted = cabin.controls.0.iter().any(|control| control.id.as_str() == DRIVE);
    fitted.then(|| (*room, Vec2::new(body.vel.x, -body.vel.y), effects.holds(WARP).then(|| warp_of(effects))))
}

/// The place for a name at `at`: under the `placed` names that it would overlap.
fn under(placed: impl Iterator<Item = Vec2>, at: Vec2) -> Vec2 {
    let over = |other: Vec2| (other - at).abs().cmplt(NAME_ROOM).all();
    let lowest = placed.filter(|other| over(*other)).map(|other| other.y).reduce(f32::min);
    Vec2::new(at.x, lowest.map_or(at.y, |y| at.y.min(y - NAME_ROOM.y)))
}

fn pose_the_signs(
    rooms: LiveRoomSpecs,
    views: Query<&ResolvedCameraSnapshot>,
    controlled: Option<Res<ControlledSubject>>,
    rides: ActiveRides,
    ships: Query<(&InRoomInstance, &EnclosesRider, &BodyKinematics, &BodyEffects)>,
    mut signs: Query<(&Sign, &InRoomInstance, &mut Transform, &mut TextColor)>,
) {
    let ship = ship_of(controlled.as_deref(), &rides, &ships);
    for (sign, stamp, mut transform, mut color) in &mut signs {
        let Some(definition) = rooms.definition_in(stamp.0) else { continue };
        let Some(frame) = views.iter().filter_map(|view| view.frame()).find(|frame| frame.room == stamp.0) else { continue };
        let world = &definition.spec().world;
        let view = frame.snapshot.visible_view;
        let turn = Quat::from_rotation_z(frame.snapshot.rotation_radians);
        let middle = world_to_bevy(world, frame.snapshot.center_world, SIGN_Z);
        let warp = ship.filter(|(room, ..)| room.0 == stamp.0).map(|(_, _, warp)| warp);
        let (offset, alpha) = match sign {
            Sign::Start => (turn * Vec3::new(0.0, -view.y * BUTTON, 0.0), if warp == Some(None) { 1.0 } else { 0.0 }),
            Sign::Stop => (turn * Vec3::new(0.0, -view.y * BUTTON, 0.0), if matches!(warp, Some(Some(_))) { 1.0 } else { 0.0 }),
            Sign::Planet(index) => {
                // On the screen, from its middle: inside the arrow, and gone with it.
                let name = |index: usize| {
                    let planet = &PLANETS[index];
                    let away = (world_to_bevy(world, planet.at(), SIGN_Z) - middle).truncate();
                    let way = away.normalize_or(Vec2::Y).extend(0.0);
                    let shown = smoothstep([0.0, view.y * 0.15], away.length() - planet.radius() - view.y * 0.42);
                    ((turn.inverse() * way).truncate() * TEXT_VIEW * 0.36, shown)
                };
                let others = (0..*index).map(name).filter(|(_, shown)| *shown > 0.0).map(|(at, _)| at);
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
    views: Query<&ResolvedCameraSnapshot>,
    controlled: Option<Res<ControlledSubject>>,
    rides: ActiveRides,
    ships: Query<(&InRoomInstance, &EnclosesRider, &BodyKinematics, &BodyEffects)>,
    mut streaks: Query<(&mut Streak, &InRoomInstance, &mut Transform, WorldSpriteRaster)>,
) {
    let ship = ship_of(controlled.as_deref(), &rides, &ships);
    for (mut streak, stamp, mut transform, mut raster) in &mut streaks {
        let flown = ship.filter(|(room, ..)| room.0 == stamp.0);
        let fast = flown.map_or(0.0, |(_, _, warp)| smoothstep([1.1, FASTEST * 0.7], warp.unwrap_or(1.0)));
        let color = Color::srgba(0.80, 0.90, 1.0, (0.15 + 0.55 * fast) * f32::from(fast > 0.0));
        raster.edit(|sprite| {
            if sprite.color != color {
                sprite.color = color;
            }
        });
        let Some((_, vel, _)) = flown.filter(|_| fast > 0.0) else { continue };
        let Some(definition) = rooms.definition_in(stamp.0) else { continue };
        let Some(frame) = views.iter().filter_map(|view| view.frame()).find(|frame| frame.room == stamp.0) else { continue };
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
}
