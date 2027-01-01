//! The outside of a thing that a body can go into: a railway car, a hut.
//!
//! A prop sheet's row names the outside and the box that is inside it
//! ([`ambition_sprite_sheet::prop_sheets::PropCover`]). The thing's own picture is its cutaway. The outside is
//! drawn over it and over the actors in the box, and it fades while a player
//! is in the box. A body beside the thing, or on its roof, is in front of it.
//!
//! The rule is the same for a room prop and for a moving platform, because
//! both draw a prop sheet. The outside is a child of the picture, so it moves,
//! shakes and goes away with it.

use ambition_characters::control::DrivingParticipant;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::config::world_to_bevy;
use ambition_platformer2d_shared_tangle::gameplay_presentation::CastsLight;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRoomOf, RoomInstanceRoot};
use ambition_sprite_sheet::character::{build_character_presentation_with_render_size, CharacterAnimator};
use ambition_sprite_sheet::game_assets::GameAssets;
use ambition_sprite_sheet::prop_sheets::PropSheets;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::actors::BoundSpriteQuality;
use super::moving_platforms::{MovingPlatformVisual, PlatformLooks, FRONT_LAYER_Z};
use super::primitives::{FeatureVisual, PlayerVisual, PropVisual};
use super::sprite_frame::{PreparedSpriteFrame, WorldSpriteRaster};

/// How long the outside takes to go or to come back.
const FADE_SECONDS: f32 = 0.22;
/// How far under the floor of the box the feet of a body in it can be: the
/// rounding of a body that stands. A station platform is further down.
const FLOOR_SLACK: f32 = 4.0;
/// The step between two actors behind one outside.
const ORDER_STEP: f32 = 0.01;

/// The outside of the picture that is its parent.
#[derive(Component, Debug)]
#[require(crate::rendering::WorldSprite)]
pub struct PictureCover {
    /// The box inside, from the place of the picture (y up).
    inside: Rect,
    flip_x: bool,
    /// 1 is closed. `None` until it is first judged, so a player who starts
    /// in the thing does not see it open.
    opacity: Option<f32>,
}

impl PictureCover {
    /// Whether a body with these feet is in the box of a picture at `place`.
    fn holds(&self, place: Vec2, feet: Vec2) -> bool {
        let at = feet - place;
        (self.inside.min.x..=self.inside.max.x).contains(&at.x)
            && at.y >= self.inside.min.y - FLOOR_SLACK
            && at.y < self.inside.max.y
    }
}

/// On an actor's visual: an outside is drawn over it, and over its limbs.
#[derive(Component, Debug)]
pub struct BehindCover;

/// A point of the frame, from the place of a picture of this size and anchor.
fn frame_point((x, y): (f32, f32), size: Vec2, anchor: Vec2, flip_x: bool) -> Vec2 {
    let at = (Vec2::new(x - 0.5, 0.5 - y) - anchor) * size;
    if flip_x { Vec2::new(-at.x, at.y) } else { at }
}

type Hosts<'w, 's> = Query<
    'w,
    's,
    (
        Option<&'static PropVisual>,
        Option<&'static MovingPlatformVisual>,
        Option<&'static CharacterAnimator>,
        // A thing drawn before its sheet loads has no picture yet.
        (Option<&'static PreparedSpriteFrame>, Option<&'static Sprite>),
        &'static Transform,
        Has<super::world::PropTile>,
    ),
    Without<PictureCover>,
>;

/// The kind of prop sheet that a picture draws.
fn sheet_kind<'a>(
    prop: Option<&'a PropVisual>,
    platform: Option<&'a MovingPlatformVisual>,
    looks: Option<&'a PlatformLooks>,
) -> Option<&'a str> {
    if let Some(prop) = prop {
        return Some(&prop.kind);
    }
    let platform = platform.filter(|platform| !platform.front && platform.gear.is_none())?;
    let kind = platform.sheet.as_deref()?;
    Some(looks.and_then(|looks| looks.0.get(kind)?.sheet.as_deref()).unwrap_or(kind))
}

fn drawn_flipped((prepared, sprite): (Option<&PreparedSpriteFrame>, Option<&Sprite>)) -> bool {
    prepared.map(|frame| &frame.raster).or(sprite).is_some_and(|sprite| sprite.flip_x)
}

/// Give each picture that has an outside its outside, and draw it again when
/// its art or the side it faces changes.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn sync_picture_covers(
    mut commands: Commands,
    sheets: Option<Res<PropSheets>>,
    looks: Option<Res<PlatformLooks>>,
    assets: Option<Res<GameAssets>>,
    hosts: Hosts,
    new: Query<Entity, Or<(Added<PropVisual>, Added<MovingPlatformVisual>)>>,
    all: Query<Entity, Or<(With<PropVisual>, With<MovingPlatformVisual>)>>,
    covers: Query<(Entity, &ChildOf, &PictureCover, &BoundSpriteQuality)>,
    // Pictures that wait for the art of their outside.
    mut waiting: Local<Vec<Entity>>,
) {
    let (Some(sheets), Some(assets)) = (sheets, assets) else { return };
    let mut wanted = std::mem::take(&mut *waiting);
    if sheets.is_changed() {
        wanted = all.iter().collect();
        for (cover, ..) in &covers {
            commands.entity(cover).despawn();
        }
    } else {
        wanted.extend(&new);
        for (entity, host, cover, bound) in &covers {
            let host = host.parent();
            let Ok((prop, platform, _, raster, ..)) = hosts.get(host) else { continue };
            let current = sheet_kind(prop, platform, looks.as_deref())
                .and_then(|kind| assets.characters.prop_asset_for_kind(&sheets.cover(kind)?.sheet));
            if current.is_some_and(|asset| *bound != BoundSpriteQuality::of(asset)) || drawn_flipped(raster) != cover.flip_x {
                commands.entity(entity).despawn();
                wanted.push(host);
            }
        }
    }
    for host in wanted {
        let Ok((prop, platform, animator, raster, place, tile)) = hosts.get(host) else { continue };
        let Some(cover) = sheet_kind(prop, platform, looks.as_deref()).filter(|_| !tile).and_then(|kind| sheets.cover(kind)) else {
            continue;
        };
        let (Some(asset), Some(basis)) = (
            assets.characters.prop_asset_for_kind(&cover.sheet),
            animator.and_then(|animator| animator.render_basis.as_ref()),
        ) else {
            waiting.push(host);
            continue;
        };
        let flip_x = drawn_flipped(raster);
        let (mut sprite, mut anchor, _) =
            build_character_presentation_with_render_size(asset, basis.render_size, Anchor(basis.feet_anchor));
        sprite.flip_x = flip_x;
        if flip_x {
            anchor.0.x = -anchor.0.x;
        }
        let point = |at| frame_point(at, basis.render_size, basis.feet_anchor, flip_x);
        let lamps: Vec<_> = cover
            .lamps
            .iter()
            .map(|lamp| {
                (
                    Transform::from_translation(point(lamp.at).extend(0.0)),
                    Visibility::Inherited,
                    CastsLight { radius: lamp.radius, intensity: lamp.intensity, color: lamp.color },
                )
            })
            .collect();
        commands.entity(host).with_child((
            PreparedSpriteFrame { raster: sprite, anchor }.with_plane(),
            Transform::from_xyz(0.0, 0.0, FRONT_LAYER_Z - place.translation.z),
            Visibility::Inherited,
            PictureCover { inside: Rect::from_corners(point(cover.inside.0), point(cover.inside.1)), flip_x, opacity: None },
            BoundSpriteQuality::of(asset),
            Name::new(format!("Outside: {}", cover.sheet)),
            Children::spawn(SpawnIter(lamps.into_iter())),
        ));
    }
}

/// Fade the outside of each thing that a player is in, and put the actors in
/// a closed one behind its outside.
///
/// After the bodies are placed, which writes each depth again on each frame,
/// and before what is placed from a body's root.
#[allow(clippy::type_complexity)]
pub fn open_covers_for_players(
    mut commands: Commands,
    time: Res<Time>,
    rooms: Query<(&LiveRoomInstance, &ae::RoomGeometry), With<RoomInstanceRoot>>,
    specs: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    platforms: LiveRoomOf<ambition_platformer2d_world::collision::MovingPlatformSet>,
    passengers: Query<&ambition_platformer2d_world::cabins::InCabin>,
    features: Res<ambition_sim_view::FeatureViewIndex>,
    hosts: Query<(&Transform, Option<&MovingPlatformVisual>, Option<&PropVisual>), (Without<PictureCover>, Without<FeatureVisual>)>,
    mut covers: Query<(&ChildOf, &mut PictureCover, WorldSpriteRaster)>,
    // A player's own body, and a body that a player drives.
    players: Query<(Entity, &ambition_sim_view::BodyPoseView), Or<(With<PlayerVisual>, With<DrivingParticipant>)>>,
    mut actors: Query<(Entity, &FeatureVisual, &mut Transform, Has<BehindCover>), (Without<PlayerVisual>, Without<PictureCover>)>,
) {
    let live = specs.live();
    let worlds: HashMap<LiveRoomInstance, &ae::World> = rooms.iter().map(|(room, world)| (*room, &world.0)).collect();
    let feet = |room: Option<LiveRoomInstance>, pos: ae::Vec2, size: ae::Vec2| {
        let world = worlds.get(&room?)?;
        Some((room, world_to_bevy(world, pos + ae::Vec2::new(0.0, size.y * 0.5), 0.0).truncate()))
    };
    let players: Vec<_> = players.iter().filter_map(|(body, pose)| feet(live.of(body), pose.pos, pose.size).map(|at| (body, at))).collect();
    let mut closed = Vec::new();
    for (host, mut cover, mut raster) in &mut covers {
        let Ok((place, platform, prop)) = hosts.get(host.parent()) else { continue };
        let (room, place) = (live.of(host.parent()), place.translation.truncate());
        let cabin = room.and_then(|room| {
            let spec = specs.definition_in(room)?.spec();
            let ride = platform.and_then(|p| platforms.in_room(room)?.0.get(p.index));
            spec.cabins.iter().find(|c| match &c.rides {
                Some(id) => ride.is_some_and(|p| p.id == *id),
                None => prop.is_some_and(|p| p.name == c.id),
            })
        });
        let entered = players.iter().any(|&(body, (at, feet))| at == room && match cabin {
            Some(car) => passengers.get(body).is_ok_and(|p| p.inside() == Some(&car.id)),
            None => cover.holds(place, feet),
        });
        let end = if entered { 0.0 } else { 1.0 };
        let step = time.delta_secs() / FADE_SECONDS;
        let opacity = cover.opacity.map_or(end, |now| now + (end - now).clamp(-step, step));
        if cover.opacity != Some(opacity) {
            cover.opacity = Some(opacity);
            raster.tint(|color| color.with_alpha(opacity));
        }
        if opacity > 0.0 {
            closed.push((room, place, cover.into_inner(), cabin));
        }
    }
    let mut behind = 0;
    for (entity, visual, mut transform, marked) in &mut actors {
        let hidden = !closed.is_empty() && {
            let room = live.of(entity);
            features
                .get_in(&visual.id, room)
                .filter(|view| view.kind == ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind::Actor)
                .and_then(|view| feet(room, view.pos, view.size))
                .is_some_and(|(room, feet)| {
                    let source = features.source_in(&visual.id, room);
                    !players.iter().any(|(body, _)| Some(*body) == source)
                        && closed.iter().any(|(at, place, cover, cabin)| *at == room && match cabin {
                            Some(car) => source.and_then(|e| passengers.get(e).ok()).is_some_and(|p| p.inside() == Some(&car.id)),
                            None => cover.holds(*place, feet),
                        })
                })
        };
        if hidden {
            // Its parts, its flash and what it holds are in its band.
            transform.translation.z = FRONT_LAYER_Z - super::BODY_DEPTH_BAND - behind as f32 * ORDER_STEP;
            behind = (behind + 1) % 64;
        }
        if hidden != marked {
            let mut actor = commands.entity(entity);
            if hidden {
                actor.try_insert(BehindCover);
            } else {
                actor.try_remove::<BehindCover>();
            }
        }
    }
}

/// Run condition of [`open_covers_for_players`].
pub fn covers_or_hidden_actors(covers: Query<(), With<PictureCover>>, hidden: Query<(), With<BehindCover>>) -> bool {
    !covers.is_empty() || !hidden.is_empty()
}
