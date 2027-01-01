//! The end of a fighter that was knocked out off the top. It is a star: the
//! fighter tumbles away into the background and winks out. Now and then it
//! goes the other way, and hits the glass in front of the camera.
//!
//! Over the top there is sky to fall into, so the fighter is seen once more,
//! small and far. The column of light of the other knockouts
//! ([`super::knockout`]) would stand in front of it, so it is not drawn. The
//! last stock keeps the column: its body leaves the match, and the results
//! must not wait.
//!
//! Presentation only: a copy of the picture the body draws, on the render
//! clock. The stock and the respawn do not know of it.

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::transform::helper::TransformHelper;

use ambition_platformer2d_core::{world::WorldEdgeMargins, RoomGeometry, Vec2 as WorldVec2, World as RoomWorld};
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, LiveRoomInstance, LiveRoomOf, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_sfx::{SfxMessage, SfxWriter};
use ambition_vfx::vfx::{KnockoutBeatRequested, VfxMessage, VfxWriter};

use super::actors::rigged::{RiggedLocalSample, RiggedPresentation, RiggedPresentedBy};
use super::dash_afterimage::picture_of;
use super::sprite_frame::PreparedSpriteFrame;

/// How long the fall into the distance takes, in seconds. The fighter is back
/// after the ruleset's respawn delay, so it winks before that.
const FALL_SECONDS: f32 = 0.85;
/// Where the fall starts and ends in the frame, as parts of its height from
/// the middle: over the top edge, then in the upper sky, over the fight.
const FALL_FROM: f32 = -0.50;
const FALL_TO: f32 = -0.14;
/// How far to a side the fall can be, as a part of half the frame's width.
const FALL_SIDE: f32 = 0.70;
/// The size of the body when it comes into view, thrown past the camera, and
/// when it winks.
const NEAR_SCALE: f32 = 2.4;
const FAR_SCALE: f32 = 0.16;
/// How far it drifts to the nearer side on the way, as a part of the frame's
/// width: off the plume that its launch left.
const DRIFT: f32 = 0.10;
/// How far it turns on the way, in radians.
const TUMBLE: f32 = 13.0;
/// Behind the stage, in front of the backdrop.
const STAR_Z: f32 = ambition_platformer2d_core::config::WORLD_Z_BLOCK - 1.0;

/// One in this many knockouts over the top hits the glass.
const GLASS_ONE_IN: u32 = 4;
/// When the body meets the glass and when it lets go of it, as parts of the
/// fall's time.
const GLASS_HIT: f32 = 0.24;
const GLASS_LET_GO: f32 = 0.56;
/// Where it hits, from the middle of the frame, as parts of the frame's size:
/// high, and to the side it left by, off the fight.
const GLASS_AT: WorldVec2 = WorldVec2::new(0.25, -0.12);
const GLASS_FAR_SCALE: f32 = 0.35;
/// The body's scale on the glass, for each world unit of the frame's height:
/// the glass is in front of the camera, so the zoom does not change it.
const GLASS_SCALE: f32 = 0.0095;
/// How it leans on the glass, in radians.
const GLASS_LEAN: f32 = 0.38;
/// In front of the fight and its effects.
const GLASS_Z: f32 = ambition_platformer2d_core::config::WORLD_Z_FX + 5.0;
/// The cracks of light that the hit throws out, as a part of the frame's
/// height.
const CRACK_LENGTH: f32 = 0.46;
const CRACK_SECONDS: f32 = 0.30;

/// The wink: a star of four long points and four short ones. Its size across,
/// in world units.
const WINK_LENGTH: f32 = 130.0;
const WINK_SECONDS: f32 = 0.32;
const WINK_COLOR: [f32; 4] = [0.86, 0.96, 1.0, 1.0];

/// One piece of the picture that falls.
#[derive(Component, Debug)]
#[require(super::WorldSprite)]
pub struct StarFall {
    age: f32,
    /// The piece's place on the body, from the body's middle.
    piece: Transform,
    /// Where the body left play, in world space.
    from: WorldVec2,
    room: Option<LiveRoomInstance>,
    /// One piece of each fall makes the wink, or the cracks.
    leads: bool,
    ending: Ending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    Star,
    Glass,
}

/// Which end a knockout has. It comes from the flight itself, so a tick that
/// is played again ends the same way.
fn ending_of(launch: WorldVec2, pos: WorldVec2) -> Ending {
    let mix = [launch.x, launch.y, pos.x, pos.y]
        .iter()
        .fold(0x811c_9dc5_u32, |mix, part| (mix ^ part.to_bits()).wrapping_mul(0x0100_0193).rotate_left(13));
    if (mix >> 7) % GLASS_ONE_IN == 0 { Ending::Glass } else { Ending::Star }
}

/// Whether a body at `pos` left play over the top: it is past the top margin
/// by more than it is past a side.
pub fn left_over_the_top(pos: WorldVec2, size: WorldVec2, edges: &WorldEdgeMargins) -> bool {
    let Some(rise) = edges.rise.filter(|rise| *rise > 0.0) else {
        return false;
    };
    let over = -pos.y / rise;
    let aside = edges.side.filter(|side| *side > 0.0).map_or(0.0, |side| (-pos.x).max(pos.x - size.x) / side);
    over > 0.8 && over > aside
}

/// Whether a knockout is a star: over the top, with a stock left.
pub(super) fn is_a_star(knockout: &KnockoutBeatRequested, worlds: &LiveRoomOf<RoomGeometry>) -> bool {
    !knockout.eliminated
        && knockout
            .room
            .and_then(|room| worlds.in_room(room))
            .is_some_and(|geometry| left_over_the_top(knockout.pos, geometry.0.size, &geometry.0.edges))
}

/// Start the fall of each fighter that was knocked out over the top.
pub(super) fn start_star_falls(
    mut commands: Commands,
    mut knockouts: MessageReader<KnockoutBeatRequested>,
    worlds: LiveRoomOf<RoomGeometry>,
    bodies: Query<(
        Option<&PreparedSpriteFrame>, Option<&Sprite>, Option<&Anchor>, Option<&RiggedPresentedBy>,
        Has<super::actors::SpriteOriginalState>,
    ), With<Transform>>,
    // A body draws itself, or the visual with its feature id does.
    visuals: Query<(Entity, &super::primitives::FeatureVisual)>,
    owners: Query<(&RiggedPresentation, &RiggedLocalSample)>,
    transforms: TransformHelper,
    session: Option<Res<ActiveSessionScope>>,
) {
    for knockout in knockouts.read() {
        let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else { continue };
        if !is_a_star(knockout, &worlds) {
            continue;
        }
        let drawn = if bodies.contains(knockout.body) {
            Some(knockout.body)
        } else {
            knockout.feature_id.as_ref().and_then(|id| {
                // Two live rooms can have one id.
                visuals.iter().find(|(entity, visual)| visual.id == *id && worlds.room_of(*entity) == knockout.room).map(|(entity, _)| entity)
            })
        };
        let Some(drawn) = drawn else { continue };
        let Ok((prepared, sprite, anchor, presented, placeholder)) = bodies.get(drawn) else { continue };
        let Ok(root) = transforms.compute_global_transform(drawn) else { continue };
        let whole = PreparedSpriteFrame::select(prepared, sprite, anchor, placeholder);
        let rigged = presented.and_then(|by| owners.get(by.owner()).ok());
        let ending = ending_of(knockout.launch, knockout.pos);
        let middle = Transform::from_translation(root.translation()).compute_affine().inverse();
        for (index, (raster, anchor, pose, colours)) in picture_of(root, whole, rigged).into_iter().enumerate() {
            let piece = Transform::from_matrix(Mat4::from(middle * pose.compute_affine()));
            let mut star = commands.spawn_session_scoped(
                scope.in_room(knockout.room),
                (
                    Name::new("knockout star"),
                    PreparedSpriteFrame { raster, anchor },
                    // Placed by `fall_away` on its first frame.
                    Transform::from_scale(Vec3::ZERO),
                    StarFall { age: 0.0, piece, from: knockout.pos, room: knockout.room, leads: index == 0, ending },
                ),
            );
            if let Some(colours) = colours {
                star.insert(colours);
            }
        }
    }
}

/// Carry each fall on: a star winks at the end of it, and a body that hits
/// the glass cracks it on the way.
pub(super) fn fall_away(
    time: Res<Time>,
    mut commands: Commands,
    mut pieces: Query<(Entity, &mut StarFall, &mut Transform)>,
    // Placed in the frame and not in the room: the camera closes in on the
    // fighters who are left, and the star must stay in the sky over them.
    views: Query<
        (&ambition_sim_view::CameraViewState, Option<&ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot>),
        With<ambition_sim_view::LocalView>,
    >,
    worlds: LiveRoomOf<RoomGeometry>,
    mut vfx: VfxWriter,
    mut sfx: SfxWriter,
) {
    for (entity, mut fall, mut transform) in &mut pieces {
        let before = fall.age / FALL_SECONDS;
        fall.age += time.delta_secs();
        let t = (fall.age / FALL_SECONDS).min(1.0);
        let world: Option<&RoomWorld> = fall.room.and_then(|room| worlds.in_room(room)).map(|geometry| &geometry.0);
        let frame = super::per_view::nearest_view_framing(&views, fall.room, fall.from);
        let (Some(world), Some(frame)) = (world, frame) else {
            commands.entity(entity).despawn();
            continue;
        };
        if fall.ending == Ending::Glass {
            let pose = on_the_glass(fall.from, world.size.x * 0.5, frame.center_world, frame.visible_view, t);
            if fall.leads && before < GLASS_HIT && t >= GLASS_HIT {
                crack(&mut vfx, &mut sfx, fall.room, pose.place, CRACK_LENGTH * frame.visible_view.y);
            }
            if t >= 1.0 {
                commands.entity(entity).despawn();
                continue;
            }
            let whole = Transform {
                translation: ambition_platformer2d_core::config::world_to_bevy(world, pose.place, GLASS_Z),
                rotation: Quat::from_rotation_z(pose.turn),
                scale: pose.scale.extend(1.0),
            };
            *transform = whole * fall.piece;
            transform.translation.z = GLASS_Z + fall.piece.translation.z.clamp(-0.5, 0.5) * 0.1;
            continue;
        }
        let place = place_in_frame(fall.from, world.size.x * 0.5, frame.center_world, frame.visible_view, t);
        if t >= 1.0 {
            if fall.leads {
                let mut vfx = vfx.for_room(fall.room);
                for point in 0..8 {
                    let toward = WorldVec2::from_angle(point as f32 * std::f32::consts::FRAC_PI_4);
                    let reach = if point % 2 == 0 { 1.0 } else { 0.42 };
                    vfx.write(VfxMessage::Beam {
                        pos: place,
                        toward,
                        length: WINK_LENGTH * 0.5 * reach,
                        width: WINK_LENGTH * 0.07,
                        color: WINK_COLOR,
                        seconds: WINK_SECONDS,
                    });
                }
                sfx.in_space(vfx.sfx_space())
                    .write(SfxMessage::Play { id: ambition_sfx::ids::SHOW_KO_TWINKLE, emitter: place.into() });
            }
            commands.entity(entity).despawn();
            continue;
        }
        // Steadily, and not as one over its distance: that is a speck before
        // anybody has seen who it was.
        let scale = NEAR_SCALE + (FAR_SCALE - NEAR_SCALE) * t;
        let whole = Transform {
            translation: ambition_platformer2d_core::config::world_to_bevy(world, place, STAR_Z),
            rotation: Quat::from_rotation_z(TUMBLE * t),
            scale: Vec3::new(scale, scale, 1.0),
        };
        *transform = whole * fall.piece;
        // The pieces keep their order in a thin sheet.
        transform.translation.z = STAR_Z + fall.piece.translation.z.clamp(-0.5, 0.5) * 0.1;
    }
}

/// Where a body that left play at `from` is in the frame, `t` of the way
/// through its fall. It drifts to the side of the room (its middle is
/// `middle_x`) and not of the frame, which moves under it.
fn place_in_frame(from: WorldVec2, middle_x: f32, centre: WorldVec2, visible: WorldVec2, t: f32) -> WorldVec2 {
    let half = visible.x * 0.5 * FALL_SIDE;
    let down = 1.0 - (1.0 - t) * (1.0 - t);
    let aside = visible.x * DRIFT * t * if from.x < middle_x { -1.0 } else { 1.0 };
    WorldVec2::new(
        from.x.clamp(centre.x - half, centre.x + half) + aside,
        centre.y + visible.y * (FALL_FROM + (FALL_TO - FALL_FROM) * down),
    )
}

/// How a body that hits the glass is drawn.
struct GlassPose {
    place: WorldVec2,
    scale: Vec2,
    turn: f32,
}

/// The body `t` of the way through its time: it comes at the camera, holds
/// flat on the glass, then slides out of the bottom of the frame.
fn on_the_glass(from: WorldVec2, middle_x: f32, centre: WorldVec2, visible: WorldVec2, t: f32) -> GlassPose {
    let side = if from.x < middle_x { -1.0 } else { 1.0 };
    let on_glass = GLASS_SCALE * visible.y;
    let hit = centre + WorldVec2::new(GLASS_AT.x * side, GLASS_AT.y) * visible;
    if t < GLASS_HIT {
        // It grows as a thing at a steady speed does: most of it at the end.
        let near = (t / GLASS_HIT).powi(2);
        let start = centre + WorldVec2::new(GLASS_AT.x * side * 0.5, FALL_FROM) * visible;
        return GlassPose {
            place: start.lerp(hit, near),
            scale: Vec2::splat(GLASS_FAR_SCALE + (on_glass - GLASS_FAR_SCALE) * near),
            turn: side * (GLASS_LEAN + std::f32::consts::TAU * (1.0 - near)),
        };
    }
    // Flat at the hit, and round again as it holds.
    let held = ((t - GLASS_HIT) / (GLASS_LET_GO - GLASS_HIT)).min(1.0);
    let flat = 0.22 * (1.0 - held).powi(2);
    let slide = ((t - GLASS_LET_GO) / (1.0 - GLASS_LET_GO)).max(0.0);
    GlassPose {
        // A slow creep, then away: far enough that the feet leave the frame.
        place: hit + WorldVec2::new(0.0, visible.y * (0.03 * held + 1.05 * slide * slide)),
        scale: Vec2::new(1.0 + flat, 1.0 - flat) * on_glass,
        turn: side * GLASS_LEAN,
    }
}

/// The light and the sound of a body on the glass at `place`.
fn crack(vfx: &mut VfxWriter, sfx: &mut SfxWriter, room: Option<LiveRoomInstance>, place: WorldVec2, length: f32) {
    let mut vfx = vfx.for_room(room);
    // Uneven in angle and in length: a crack and not a star.
    for (angle, reach) in [(0.2, 1.0), (0.9, 0.6), (1.5, 0.85), (2.3, 0.7), (2.9, 1.0), (3.7, 0.65), (4.4, 0.95), (5.0, 0.55), (5.7, 0.9)] {
        vfx.write(VfxMessage::Beam {
            pos: place,
            toward: WorldVec2::from_angle(angle),
            length: length * reach,
            width: length * 0.035,
            color: WINK_COLOR,
            seconds: CRACK_SECONDS,
        });
    }
    sfx.in_space(vfx.sfx_space())
        .write(SfxMessage::Play { id: ambition_sfx::ids::WORLD_GLASS_HIT, emitter: place.into() });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::{insert_live_room_component, spawn_live_room, InRoomInstance};

    /// Two live rooms have a fighter with one id. The fall is the picture of
    /// the fighter in the room of the knockout.
    #[test]
    fn a_fall_has_the_picture_of_the_fighter_in_its_own_room() {
        let mut app = App::new();
        app.add_message::<KnockoutBeatRequested>().add_systems(Update, start_star_falls);
        let edges = WorldEdgeMargins { rise: Some(240.0), ..Default::default() };
        let mut stage = RoomWorld::new("stage", WorldVec2::new(640.0, 480.0), WorldVec2::ZERO, Vec::new());
        stage.edges = edges;
        let (first, second) = (LiveRoomInstance::ACTIVATION, LiveRoomInstance::ACTIVATION.next());
        insert_live_room_component(app.world_mut(), RoomGeometry(stage.clone()));
        spawn_live_room(app.world_mut(), second, RoomGeometry(stage));
        for (room, color) in [(first, Color::WHITE), (second, Color::BLACK)] {
            app.world_mut().spawn((
                super::super::primitives::FeatureVisual { id: "fighter".into() },
                InRoomInstance(room),
                Sprite { color, ..default() },
                GlobalTransform::default(),
                Transform::default(),
            ));
        }
        let gone = app.world_mut().spawn_empty().id();
        for (room, color) in [(first, Color::WHITE), (second, Color::BLACK)] {
            app.world_mut().write_message(KnockoutBeatRequested {
                body: gone,
                feature_id: Some("fighter".into()),
                pos: WorldVec2::new(320.0, -300.0),
                eliminated: false,
                launch: WorldVec2::ZERO,
                room: Some(room),
            });
            app.update();
            let drawn: Vec<_> = app.world_mut().query::<(&StarFall, &PreparedSpriteFrame)>().iter(app.world())
                .filter(|(fall, _)| fall.room == Some(room)).map(|(_, frame)| frame.raster.color).collect();
            assert_eq!(drawn, [color]);
        }
    }

    /// Only the top is sky: a body that is further past a side, or that fell,
    /// is not a star.
    #[test]
    fn only_a_knockout_over_the_top_is_a_star() {
        let size = WorldVec2::new(640.0, 480.0);
        let edges = WorldEdgeMargins { fall: 240.0, side: Some(400.0), rise: Some(240.0), ..Default::default() };
        let star = |x: f32, y: f32| left_over_the_top(WorldVec2::new(x, y), size, &edges);
        assert!(star(320.0, -240.0));
        assert!(star(-90.0, -240.0));
        assert!(!star(1040.0, -200.0));
        assert!(!star(320.0, 720.0));
        assert!(!left_over_the_top(WorldVec2::new(320.0, -240.0), size, &WorldEdgeMargins::default()));
    }
}
