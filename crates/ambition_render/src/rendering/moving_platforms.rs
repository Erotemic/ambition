//! A moving platform's picture, drawn the way every other room feature's is.
//!
//! This family derives the picture from the authoritative
//! `MovingPlatformSet`. The visual is not spawned inside the
//! room-construction transaction (`transaction::open` to
//! `transaction::close`).
//!
//! Every room feature is drawn reactively: each render family discovers its
//! own population, and [`super::features`] draws a marked rectangle for any
//! published id no family claims. Moving platforms follow the same model.
//!
//! Nothing here writes platform state. The set is only read, and the visuals
//! are reconciled to it. A restore that rewinds `MovingPlatformSet` is
//! followed on the next frame by matching visuals.

use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::config::{world_to_bevy, WORLD_Z_DUMMY};
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, LiveRoomInstance, RoomInstanceRoot, RoomVisual, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_platformer2d_world::collision::MovingPlatformSet;
use ambition_platformer2d_world::platforms::MovingPlatformState;
use ambition_sprite_sheet::character::CharacterAnimator;
use ambition_sprite_sheet::game_assets::GameAssets;
use super::sprite_frame::PreparedSpriteFrame;
use bevy::prelude::*;
use bevy::sprite::Anchor;

/// How a platform drawn as a sheet (`MovingPlatformState::visual`, a
/// registered prop sheet kind) looks on it. A game states its looks in its
/// pack (`platform_looks`), so the type is the schema's row.
pub use ambition_sprite_sheet::prop_sheets::PlatformLook;
use ambition_sprite_sheet::prop_sheets::RunningGear;

/// The row of a layer of `look`, and the depth it is drawn at: `None` for the
/// front layer of a look that has none.
fn look_layer(look: &PlatformLook, front: bool) -> Option<(&str, f32)> {
    if front {
        look.front_row.as_deref().map(|row| (row, FRONT_LAYER_Z))
    } else {
        Some((look.row.as_str(), back_layer_z(look)))
    }
}

/// Where a platform is drawn: over the room's scenery, behind each body. A
/// room drawn as one picture (a hall, a shaft) is scenery, and a platform
/// under it was hidden (2026-10-30: the Eureka tether's car vanished in its
/// station's hall).
pub(super) const BACK_LAYER_Z: f32 = super::world::SCENERY_Z_FRONT + 0.01;
/// Where a platform on a second track ([`PlatformLook::behind`]) is drawn, with
/// its wheels, behind the station and over the far
/// country.
pub(super) const SECOND_TRACK_Z: f32 = super::world::SCENERY_Z_BACK - 0.01;

fn back_layer_z(look: &PlatformLook) -> f32 {
    if look.behind { SECOND_TRACK_Z } else { BACK_LAYER_Z }
}

/// Where the front row of a platform's sheet is drawn: over the room's
/// furniture (a chest, a switch, a pickup) and behind each body, so a body
/// that walks past the cart is in front of it. A body IN the thing is drawn
/// behind it, in one of the thing's own seats ([`Vessel::seat_z`],
/// [`seat_bodies_in_vessels`]).
///
/// It was in front of each body (`WORLD_Z_PLAYER + 6`), and the cart's near
/// rail was drawn over the Creator and the robot standing on the floor beside
/// it (Jon, 2026-11-17). Under an actor stepped back a depth plane
/// (`DEPTH_PLANE_Z_STEP`), so the gnu beside the cart is in front of it too.
pub(super) const FRONT_LAYER_Z: f32 = WORLD_Z_DUMMY + 4.5;
pub(super) const PASSING_LAYER_Z: f32 = FRONT_LAYER_Z + 0.5;
/// How far a wheel is behind its platform's picture, and a rod over it.
const GEAR_Z: f32 = 0.004;
/// How far apart two bodies in one vessel are: more than the depth a body's
/// own parts spread over (`SLOT_DEPTH_STEP` a part), so two seated bodies are
/// two order blocks and their parts never interleave.
const SEAT_DEPTH_STEP: f32 = 0.01;
/// How far under a vessel's top a body's feet may be and still stand in it:
/// the rounding of a body standing on a platform.
const VESSEL_FLOOR_SLACK: f32 = 4.0;

/// The looks a game registers for its platform sheets, by kind.
#[derive(Resource, Default, Clone, Debug)]
pub struct PlatformLooks(
    pub bevy::platform::collections::HashMap<String, PlatformLook>,
    /// The kinds each content provider stated ([`Self::state`]).
    std::collections::BTreeMap<String, Vec<String>>,
);

impl PlatformLooks {
    /// The looks keyed by kind, with no provider stated: a fixture's.
    pub fn of(looks: bevy::platform::collections::HashMap<String, PlatformLook>) -> Self {
        Self(looks, Default::default())
    }

    /// State `provider`'s looks: they replace what it stated before, and a
    /// kind it no longer states is withdrawn. The looks remember which kinds
    /// are `provider`'s, so the provider keeps no list of its own. A kind
    /// another provider holds is refused, and nothing changes.
    pub fn state(&mut self, provider: &str, rows: &ambition_sprite_sheet::prop_sheets::PlatformLookRows) -> Result<(), String> {
        let previous = self.1.get(provider).cloned().unwrap_or_default();
        let taken: Vec<&String> = rows.keys().filter(|kind| self.0.contains_key(*kind) && !previous.contains(kind)).collect();
        if !taken.is_empty() {
            return Err(format!("platform look kind(s) {taken:?} belong to another provider"));
        }
        self.0.retain(|kind, _| !previous.contains(kind));
        self.0.extend(rows.iter().map(|(kind, look)| (kind.clone(), look.clone())));
        self.1.insert(provider.to_string(), rows.keys().cloned().collect());
        Ok(())
    }
}

/// Register [`PlatformLook`]s from a content plugin's `build`.
pub trait PlatformLooksAppExt {
    fn register_platform_look(&mut self, kind: impl Into<String>, look: PlatformLook) -> &mut Self;
    /// State `provider`'s rows of a pack's `platform_looks`
    /// ([`PlatformLooks::state`]); another provider's kind panics here.
    fn state_platform_looks(&mut self, provider: &str, rows: &ambition_sprite_sheet::prop_sheets::PlatformLookRows) -> &mut Self;
}

impl PlatformLooksAppExt for App {
    fn register_platform_look(&mut self, kind: impl Into<String>, look: PlatformLook) -> &mut Self {
        self.world_mut()
            .get_resource_or_init::<PlatformLooks>()
            .0
            .insert(kind.into(), look);
        self
    }

    fn state_platform_looks(&mut self, provider: &str, rows: &ambition_sprite_sheet::prop_sheets::PlatformLookRows) -> &mut Self {
        if let Err(problem) = self.world_mut().get_resource_or_init::<PlatformLooks>().state(provider, rows) {
            panic!("`{provider}`'s platform looks: {problem}");
        }
        self
    }
}

/// Whether `platform` is drawn as in a mirror: by its look, or because it has
/// walked round and faces the other way.
pub(super) fn is_mirrored(look: &PlatformLook, platform: &MovingPlatformState) -> bool {
    look.mirrored != platform.turned_to().is_some_and(|way| way < 0.0)
}

/// The quad and anchor a platform's sheet is drawn at, and where: the frame
/// scaled so its `span_px` is the platform's width, anchored so frame row
/// `top_px` (at the span's middle) is the platform's top centre.
fn sheet_geometry(look: &PlatformLook, platform: &MovingPlatformState) -> (Vec2, Anchor) {
    let frame_px = Vec2::from(look.frame_px);
    let k = sheet_scale(look, platform);
    let anchor_px = Vec2::new((look.span_px[0] + look.span_px[1]) * 0.5, look.top_px);
    let anchor = Vec2::new(anchor_px.x / frame_px.x - 0.5, 0.5 - anchor_px.y / frame_px.y);
    (frame_px * k, Anchor(anchor))
}

/// World px for each pixel of the frame of `look` on `platform`.
pub(super) fn sheet_scale(look: &PlatformLook, platform: &MovingPlatformState) -> f32 {
    platform.size.x / (look.span_px[1] - look.span_px[0]).max(1.0)
}

/// Where the pixel `px` of the frame is while the platform is drawn at `at`.
pub(super) fn sheet_place(look: &PlatformLook, platform: &MovingPlatformState, at: ae::Vec2, px: [f32; 2]) -> ae::Vec2 {
    let origin = Vec2::new((look.span_px[0] + look.span_px[1]) * 0.5, look.top_px);
    let mut off = Vec2::from(px) - origin;
    if is_mirrored(look, platform) {
        off.x = -off.x;
    }
    sheet_point(platform, at) + off * sheet_scale(look, platform) - ae::Vec2::Y * flight_lift(look, platform, at.x)
}

/// How far up a platform that flies to the other end of its train is drawn.
fn flight_lift(look: &PlatformLook, platform: &MovingPlatformState, x: f32) -> f32 {
    look.flies.as_ref().zip(platform.walked(x)).map_or(0.0, |(flies, gone)| flies.lift(gone, sheet_scale(look, platform)))
}

/// Where a wheel or a rod is drawn while its platform is drawn at `at`. It
/// has turned by the place of the platform, so the parts of one engine agree,
/// and a part that comes into view is where it must be.
fn gear_place(world: &ae::World, look: &PlatformLook, gear: &RunningGear, platform: &MovingPlatformState, at: ae::Vec2) -> Transform {
    let (px, turned) = gear.at(at.x / sheet_scale(look, platform).max(f32::EPSILON));
    let z = back_layer_z(look) + if gear.over { GEAR_Z } else { -GEAR_Z };
    Transform::from_translation(world_to_bevy(world, sheet_place(look, platform, at, px), z))
        // World y is down and Bevy's is up.
        .with_rotation(Quat::from_rotation_z(-turned))
}

/// The sheet `platform` is drawn as, its look and its art: `None` until its
/// look is registered and its art has loaded (it is drawn plain until then).
fn sheet_look<'a>(
    platform: &'a MovingPlatformState,
    looks: Option<&'a PlatformLooks>,
    assets: Option<&'a GameAssets>,
) -> Option<(&'a str, &'a PlatformLook, &'a ambition_sprite_sheet::character::CharacterSpriteAsset)> {
    let kind = platform.visual.as_deref()?;
    let look = looks?.0.get(kind)?;
    let asset = assets?.characters.prop_asset_for_kind(look.sheet.as_deref().unwrap_or(kind))?;
    Some((kind, look, asset))
}

/// The `visual` of a platform that has no picture of its own: it is under the
/// picture of another thing (a step of the collision under the drawn ramp of
/// the cart). A platform with no `visual` is drawn as a plain rectangle, so
/// "no picture" needs a word.
pub const HIDDEN_PLATFORM_VISUAL: &str = "none";

fn is_hidden(platform: &MovingPlatformState) -> bool {
    platform.visual.as_deref() == Some(HIDDEN_PLATFORM_VISUAL)
}

/// Where a sheet-drawn platform's picture stands: the top centre of the
/// platform drawn at `at`.
fn sheet_point(platform: &MovingPlatformState, at: ae::Vec2) -> ae::Vec2 {
    ae::Vec2::new(at.x, at.y - platform.size.y * 0.5)
}

/// Each platform drawn where it is this frame, between its ticks, as a body
/// is (`ambition_sim_view::PresentedPose`). A rider and the camera that
/// follows it are drawn at presented poses that move every frame; a platform
/// drawn at its tick position stepped against them, and the Mockingbird's
/// shark lift vibrated under its rider (Jon, 2026-11-11).
#[derive(Default)]
pub struct PresentedPlatforms(bevy::platform::collections::HashMap<(LiveRoomInstance, usize), ambition_sim_view::PresentedPose>);

/// How a thing that shakes at one speed ([`PlatformLook::hum`]) is off its
/// place: how far up (screen), and its turn. Its still end stays where it is.
fn hum_offset(look: &PlatformLook, platform: &MovingPlatformState, mended: impl Fn(&str) -> bool, tick: u64) -> Option<(f32, f32)> {
    let hum = look.hum.as_ref()?;
    if hum.mended_by.as_deref().is_some_and(mended) {
        return Some((0.0, 0.0));
    }
    let strength = hum.strength(platform.last_delta().x * TICKS_PER_SECOND);
    // Two rates that do not meet: it rattles, and does not swing.
    let t = tick as f32 / TICKS_PER_SECOND * std::f32::consts::TAU;
    let shake = hum.shake_px * strength * (0.7 * (t * 13.0).sin() + 0.3 * (t * 21.7).sin());
    let turn = shake / platform.size.x.max(1.0) * if hum.east_end { 1.0 } else { -1.0 };
    Some((shake * 0.5, turn))
}

/// The rate of the simulation.
const TICKS_PER_SECOND: f32 = 60.0;

/// Whether the sheet is drawn flipped: it faces the way the platform flies
/// THROUGH THE AIR. `air_x` is how fast the room's air moves (its sky's
/// scroll, world px/s; `0.0` for a sky that stands still).
///
/// A platform slower than the air that carries it flies the other way through
/// it. The Mockingbird's sharks drift toward it at 105 px/s under a sky that
/// runs past at 800 px/s, so they fly away from it and lose ground: they face
/// away from it. A platform that does not move through the air faces right.
fn sheet_flipped(look: &PlatformLook, platform: &MovingPlatformState, air_x: f32) -> bool {
    let through_air = platform.velocity_x().unwrap_or(0.0) - air_x;
    let flown = through_air < 0.0;
    flown != (look.authored_faces_left != is_mirrored(look, platform))
}

/// The picture of one moving platform, tied to its index in the authoritative
/// [`MovingPlatformSet`] of its live room.
///
/// The room and the index are the identity: each set is a positional roster
/// rebuilt by room construction, so a platform has no id of its own. A room
/// change replaces the whole roster and all its visuals.
#[derive(Component)]
#[require(crate::rendering::WorldSprite)]
pub struct MovingPlatformVisual {
    /// The live room whose set holds the platform. The visual is stamped with
    /// it too, so only a view that frames that room draws it.
    pub room: LiveRoomInstance,
    pub index: usize,
    /// The sheet it is drawn as, when it is one: a slot whose platform now
    /// wants another look is drawn again.
    pub sheet: Option<String>,
    /// This is the front layer of its sheet ([`PlatformLook::front_row`]).
    pub front: bool,
    /// The place of this wheel or rod in [`PlatformLook::running_gear`].
    pub gear: Option<usize>,
}

/// The box a body stands IN on a platform whose sheet has a near side
/// ([`PlatformLook::front_row`]): over the platform's width, from its top up
/// to the top of the near side ([`PlatformLook::rim_px`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Vessel<'a> {
    platform: &'a str,
    room: LiveRoomInstance,
    /// The depth its near side is drawn at.
    front_z: f32,
    left: f32,
    right: f32,
    top: f32,
    rim: f32,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VesselOccurrence {
    pub(super) room: LiveRoomInstance,
    platform: Box<str>,
}

#[derive(Component)]
pub(super) struct VesselPanel {
    pub vessel: VesselOccurrence,
    pub near: bool,
}

impl<'a> Vessel<'a> {
    fn occurrence(&self) -> VesselOccurrence {
        VesselOccurrence { room: self.room, platform: self.platform.into() }
    }

    fn of(room: LiveRoomInstance, platform: &'a MovingPlatformState, look: &PlatformLook) -> Option<Self> {
        look.front_row.as_ref()?;
        let span = (look.span_px[1] - look.span_px[0]).max(1.0);
        let k = platform.size.x / span;
        let half = platform.size * 0.5;
        let (_, front_z) = look_layer(look, true)?;
        Some(Self {
            platform: &platform.id,
            room,
            front_z,
            left: platform.pos.x - half.x,
            right: platform.pos.x + half.x,
            top: platform.pos.y - half.y,
            rim: look.rim_px.unwrap_or(0.0).max(0.0) * k,
        })
    }

    /// Whether a body of this box, in this room, stands in the vessel: its
    /// middle over the bed, and its feet on the bed or over it below the top
    /// of the near side. (World y runs down.)
    fn holds(&self, room: Option<LiveRoomInstance>, pos: ae::Vec2, size: ae::Vec2) -> bool {
        let feet = pos.y + size.y * 0.5;
        room == Some(self.room)
            && (self.left..=self.right).contains(&pos.x)
            && (self.top - self.rim..=self.top + VESSEL_FLOOR_SLACK).contains(&feet)
    }

    /// The depth of the body in seat `seat` of the vessel: a whole body
    /// depth band ([`super::BODY_DEPTH_BAND`]) under the near side, so the
    /// body's parts, its flash and the art in its hands, which are all drawn
    /// within the band over the body, are hidden by the near side with it.
    /// Each further seat is one step further back, over the back layer.
    fn seat_z(&self, seat: usize) -> f32 {
        let z = self.front_z - super::BODY_DEPTH_BAND - seat as f32 * SEAT_DEPTH_STEP;
        z.max(BACK_LAYER_Z + SEAT_DEPTH_STEP)
    }
}

/// On a body's visual: it is seated in a vessel ([`seat_bodies_in_vessels`]),
/// so what is drawn from it stays inside its seat, under the near side. A
/// limb drawn apart reads it (`follow_limb_twins`).
#[derive(Component, Debug)]
pub struct SeatedInVessel {
    pub vessel: VesselOccurrence,
    pub slot: usize,
}

/// Draw each body that stands IN a thing (the cart's bed) behind that thing's
/// near side, and leave every other body in front of it: the near side is
/// drawn behind the bodies ([`FRONT_LAYER_Z`]), and a body in the vessel is
/// placed in one of the vessel's seats, under it ([`Vessel::seat_z`]). One
/// picture of the cart serves a body in it and a body beside it at once.
///
/// After the bodies are placed (`actors::sync_visuals` writes each body's z
/// every frame), so a body that climbs out is drawn in front again on the
/// next frame without anything to undo; and before every drawable placed from
/// the body's root (`BodyOwnedDrawableSync`: the rig's parts, the flash, the
/// held and wielded art), so they are placed from the seat in the same frame.
///
/// The bodies of one vessel take its seats in entity order, so two of them
/// are two order blocks and keep their order while both stay in.
pub fn seat_bodies_in_vessels(
    platforms: Query<(&LiveRoomInstance, &MovingPlatformSet), With<RoomInstanceRoot>>,
    looks: Option<Res<PlatformLooks>>,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    features: Res<ambition_sim_view::FeatureViewIndex>,
    mut players: Query<
        (Entity, &mut Transform, &ambition_sim_view::BodyPoseView),
        (With<super::primitives::PlayerVisual>, Without<super::primitives::FeatureVisual>),
    >,
    mut actors: Query<
        (Entity, &super::primitives::FeatureVisual, &mut Transform),
        Without<super::primitives::PlayerVisual>,
    >,
    marked: Query<(Entity, &SeatedInVessel)>,
    mut commands: Commands,
    mut seated: Local<Vec<(usize, Entity)>>,
) {
    seated.clear();
    let vessels: Vec<Vessel<'_>> = looks
        .map(|looks| {
            platforms
                .iter()
                .flat_map(|(room, set)| {
                    set.0.iter().filter_map(|platform| {
                        let look = looks.0.get(platform.visual.as_deref().filter(|_| !is_hidden(platform))?)?;
                        Vessel::of(*room, platform, look)
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    if vessels.is_empty() {
        for (entity, _) in &marked {
            commands.entity(entity).try_remove::<SeatedInVessel>();
        }
        return;
    }
    let vessel_of = |entity, room, pos: ae::Vec2, size: ae::Vec2| {
        let current = marked.get(entity).ok().map(|(_, seat)| &seat.vessel);
        let feet = pos.y + size.y * 0.5;
        vessels.iter().enumerate().filter(|(_, vessel)| vessel.holds(room, pos, size))
            .min_by(|(_, a), (_, b)| {
                let moved = |v: &Vessel<'_>| current.is_none_or(|seat| {
                    seat.room != v.room || seat.platform.as_ref() != v.platform
                });
                (a.top - feet).abs().total_cmp(&(b.top - feet).abs())
                    .then_with(|| moved(a).cmp(&moved(b)))
                    .then_with(|| a.platform.cmp(b.platform))
            })
            .map(|(index, _)| index)
    };
    for (entity, _, pose) in &players {
        if let Some(vessel) = vessel_of(entity, live.of(entity), pose.pos, pose.size) {
            seated.push((vessel, entity));
        }
    }
    for (entity, visual, _) in &actors {
        // The actor of this id in the visual's own live room: two rooms may
        // each hold an actor of one authored id.
        let room = live.of(entity);
        let Some(view) = features.get_in(&visual.id, room) else { continue };
        if view.kind != ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind::Actor {
            continue;
        }
        if let Some(vessel) = vessel_of(entity, room, view.pos, view.size) {
            seated.push((vessel, entity));
        }
    }
    seated.sort_unstable();
    // A body that left its cart, or whose cart is gone, is drawn by its own
    // depth again.
    for (entity, _) in &marked {
        if !seated.iter().any(|&(_, body)| body == entity) {
            commands.entity(entity).try_remove::<SeatedInVessel>();
        }
    }
    let mut seat = 0;
    for (i, &(vessel, entity)) in seated.iter().enumerate() {
        seat = if i > 0 && seated[i - 1].0 == vessel { seat + 1 } else { 0 };
        let vessel = &vessels[vessel];
        if marked.get(entity).ok().is_none_or(|(_, current)| {
            current.slot != seat || current.vessel.room != vessel.room || current.vessel.platform.as_ref() != vessel.platform
        }) {
            commands.entity(entity).try_insert(SeatedInVessel {
                vessel: vessel.occurrence(),
                slot: seat,
            });
        }
        let z = vessel.seat_z(seat);
        let transform = match players.get_mut(entity) {
            Ok((_, transform, _)) => Some(transform),
            Err(_) => actors.get_mut(entity).ok().map(|(_, _, transform)| transform),
        };
        if let Some(mut transform) = transform {
            if transform.translation.z != z {
                transform.translation.z = z;
            }
        }
    }
}

/// Run condition of [`seat_bodies_in_vessels`]: a platform to seat a body
/// in, or a body still marked seated to release.
pub fn platforms_or_seated_bodies(
    rooms: Query<Option<&MovingPlatformSet>, With<RoomInstanceRoot>>,
    visuals: Query<(), With<MovingPlatformVisual>>,
    seated: Query<(), With<SeatedInVessel>>,
) -> bool {
    !seated.is_empty() || platforms_or_their_visuals(rooms, visuals)
}

/// Run condition of [`sync_moving_platform_visuals`]: a live room has a
/// moving platform to draw, or a platform visual exists to move or retire.
pub fn platforms_or_their_visuals(
    rooms: Query<Option<&MovingPlatformSet>, With<RoomInstanceRoot>>,
    visuals: Query<(), With<MovingPlatformVisual>>,
) -> bool {
    !visuals.is_empty() || rooms.iter().any(|set| set.is_some_and(|set| !set.0.is_empty()))
}

/// Reconcile the moving-platform visuals against the authoritative set of
/// each live room.
///
/// Spawns what is missing, retires what a set no longer has (or what a room
/// that is no longer live had), and moves and resizes the rest. Idempotent:
/// it compares populations instead of reacting to events, so it needs no
/// change detection and cannot double-spawn during a rollback resimulation.
pub(super) fn sync_moving_platform_visuals(
    mut commands: Commands,
    reach: Option<Res<super::far_art::WideRoomReach>>,
    active_session: Option<Res<ActiveSessionScope>>,
    // Each live room's geometry and its platforms, off its own root: a
    // platform is placed by the geometry of the room that holds it.
    rooms: Query<
        (
            &LiveRoomInstance,
            &ae::RoomGeometry,
            Option<&MovingPlatformSet>,
            Option<&ambition_platformer2d_world::rooms::LiveRoomDefinition>,
        ),
        With<RoomInstanceRoot>,
    >,
    // Each room's authored sky: a sheet faces the way it flies through it.
    room_specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    mut existing: Query<(
        Entity,
        &MovingPlatformVisual,
        &mut Transform,
        super::actors::SheetBinding,
        Option<&mut CharacterAnimator>,
        Option<&VesselPanel>,
    )>,
    looks: Option<Res<PlatformLooks>>,
    assets: Option<Res<GameAssets>>,
    time: Option<Res<Time>>,
    mut scene: super::actors::SheetFramePublication,
    (save, tick, phase, framing, mut presented): (
        Option<Res<ambition_persistence::save::AmbitionGameSave>>,
        Option<Res<ambition_time::SimTick>>,
        Option<Res<ambition_sim_view::PresentationPhase>>,
        Option<Res<ambition_platformer2d_shared_tangle::markers::CastFramingTuning>>,
        Local<PresentedPlatforms>,
    ),
) {
    // Per live room: its geometry, its platforms and its sky speed.
    let live: Vec<(LiveRoomInstance, &ae::World, &[MovingPlatformState], f32)> = rooms
        .iter()
        .map(|(room, world, platform_set, definition)| {
            let air_x = definition
                .zip(room_specs.as_ref())
                .and_then(|(definition, specs)| specs.rooms().spec(definition).metadata.visual_profile.sky_scroll_px_s)
                .map_or(0.0, |px_s| px_s as f32);
            (*room, &world.0, platform_set.map_or(&[][..], |set| &set.0[..]), air_x)
        })
        .collect();
    let dt = time.map_or(0.0, |time| time.delta_secs());
    let (tick, phase) = (tick.map_or(0, |tick| tick.0), phase.map_or(0.0, |phase| phase.get()));
    let mended = |flag: &str| save.as_ref().is_some_and(|save| save.data().flag(flag));
    let interpolate = framing.is_some_and(|framing| framing.interpolate_poses);
    presented.0.retain(|(room, index), _| {
        live.iter().any(|(at, _, platforms, _)| at == room && *index < platforms.len())
    });
    let drawn_at: Vec<Vec<Option<ae::Vec2>>> = live
        .iter()
        .map(|(room, world, platforms, _)| {
            platforms
                .iter()
                .enumerate()
                .map(|(index, platform)| {
                    if is_hidden(platform) {
                        return None;
                    }
                    if let Some(reach) = reach.as_deref().filter(|reach| !reach.views.is_empty()) {
                        let x = world_to_bevy(world, platform.pos, 0.0).x;
                        let half = platform.size.max_element() * 0.5;
                        if !reach.holds_span(*room, x - half, x + half) {
                            return None;
                        }
                    }
                    // A platform that moves more than its own size in a tick
                    // jumped (a loop wrapping round): drawn as a jump.
                    let leap = platform.size.max_element() * 3.0;
                    let pose = presented
                        .0
                        .entry((*room, index))
                        .or_insert_with(|| ambition_sim_view::PresentedPose::at(platform.pos, tick));
                    pose.follow(platform.pos, tick, leap, phase, interpolate);
                    Some(pose.presented())
                })
                .collect()
        })
        .collect();
    // The sheet a platform is drawn as, when its look is registered and its
    // art has loaded; otherwise it is drawn plain until they are.
    let (looks, assets) = (looks.as_deref(), assets.as_deref());
    let sheet_of = |platform| sheet_look(platform, looks, assets);
    // Retire first, so a vanished index is not mistaken for a survivor when a
    // shorter roster reuses its slot.
    // For each room and platform: its picture, and the front layer of its sheet.
    let mut drawn: Vec<Vec<[bool; 2]>> = live.iter().map(|(_, _, platforms, _)| vec![[false; 2]; platforms.len()]).collect();
    let mut geared: bevy::platform::collections::HashSet<(usize, usize, usize)> = Default::default();
    for (entity, visual, mut transform, mut binding, animator, panel) in &mut existing {
        let found = live.iter().position(|(room, ..)| *room == visual.room).and_then(|slot| {
            let (_, world, platforms, air_x) = live[slot];
            let at = (*drawn_at[slot].get(visual.index)?)?;
            Some((slot, world, &platforms[visual.index], air_x, at))
        });
        let Some((slot, world, platform, air_x, at)) = found else {
            commands.entity(entity).despawn();
            continue;
        };
        let sheet = sheet_of(platform);
        if sheet.map(|(kind, ..)| kind) != visual.sheet.as_deref() {
            // Its look changed (its art arrived, or the slot is another
            // platform's now): drawn again below.
            commands.entity(entity).despawn();
            continue;
        }
        if let Some(nth) = visual.gear {
            let Some((look, gear)) = sheet.and_then(|(_, look, _)| Some((look, look.running_gear.get(nth)?))) else {
                commands.entity(entity).despawn();
                continue;
            };
            geared.insert((slot, visual.index, nth));
            let place = gear_place(world, look, gear, platform, at);
            if *transform != place {
                *transform = place;
            }
            if let Some(mut animator) = animator {
                super::actors::advance_bound_sheet(entity, &mut binding, &mut scene, &mut animator, dt, false);
            }
            continue;
        }
        let layer = sheet.and_then(|(_, look, _)| look_layer(look, visual.front));
        if visual.front && layer.is_none() {
            // A front layer of a look that has none now.
            commands.entity(entity).despawn();
            continue;
        }
        let vessel = sheet.and_then(|(_, look, _)| Vessel::of(visual.room, platform, look));
        if let Some(vessel) = vessel {
            if panel.is_none_or(|panel| panel.vessel.platform.as_ref() != vessel.platform) {
                commands.entity(entity).insert(VesselPanel { vessel: vessel.occurrence(), near: visual.front });
            }
        } else if panel.is_some() {
            commands.entity(entity).remove::<VesselPanel>();
        }
        drawn[slot][visual.index][usize::from(visual.front)] = true;
        let mut place = *transform;
        match (sheet.zip(layer), animator) {
            (Some(((_, look, _), (row, z))), Some(mut animator)) => {
                place.translation = world_to_bevy(world, sheet_point(platform, at), z);
                if let Some((up, turn)) = hum_offset(look, platform, mended, tick) {
                    place.translation.y += up;
                    place.rotation = Quat::from_rotation_z(turn);
                }
                // A loop: no move plays a platform's row, so nothing ends it.
                let form = platform.form();
                let walk = platform.walks();
                let row = walk.or(form.map(|form| form.row.as_str())).unwrap_or(row);
                let flight = look.flies.as_ref().and_then(|flight| flight.shoes.as_ref())
                    .zip(platform.walked(at.x))
                    .map(|(shoes, gone)| shoes.row(row, gone));
                let row = flight.map_or(row, |(pose, _)| pose);
                if walk.is_some() {
                    place.translation.z = PASSING_LAYER_Z;
                    place.translation.y += flight_lift(look, platform, at.x);
                }
                animator.request_loop([row], ambition_sprite_sheet::character::CharacterAnim::Walk);
                let rolled = |rolls: f32| {
                    let gone = at.x / sheet_scale(look, platform).max(f32::EPSILON);
                    // A mirrored wheel turns the other way.
                    let way = if is_mirrored(look, platform) { -1.0 } else { 1.0 };
                    (way * gone / rolls).rem_euclid(1.0)
                };
                animator.slave_clip_to(match form {
                    Some(_) if walk.is_some() => flight.map(|(_, phase)| phase).or_else(|| look.walks_px.map(rolled)),
                    // A change goes once. A form that has no change loops.
                    Some(form) => (form.seconds > 0.0).then(|| form.progress()),
                    None => look.rolls_px.map(rolled),
                });
                super::actors::advance_bound_sheet(
                    entity, &mut binding, &mut scene, &mut animator, dt,
                    sheet_flipped(look, platform, air_x),
                );
            }
            _ => {
                place.translation = world_to_bevy(world, at, BACK_LAYER_Z);
                // A plank turns; world +y is down and Bevy's is up, so the
                // turn is mirrored.
                place.rotation = Quat::from_rotation_z(-platform.angle());
                if let Some(mut frame) = scene.plain_frame(entity) {
                    let size = Some(Vec2::new(platform.size.x, platform.size.y));
                    if frame.raster.custom_size != size {
                        frame.raster.custom_size = size;
                    }
                    PreparedSpriteFrame::bind_changes(&frame, binding.sprite, binding.anchor);
                } else if let Some(mut sprite) = binding.sprite {
                    let size = Some(Vec2::new(platform.size.x, platform.size.y));
                    if sprite.custom_size != size {
                        sprite.custom_size = size;
                    }
                }
            }
        }
        transform.set_if_neq(place);
    }

    // Spawning needs a session scope; retiring does not, so a mid-frame
    // teardown still clears the population.
    let Some(session_scope) =
        SessionSpawnScope::for_optional_active_session(active_session.as_deref())
    else {
        return;
    };
    for (slot, &(room, world, platforms, air_x)) in live.iter().enumerate() {
        // Stamped with its room: the room's retirement and render band take it.
        let session_scope = session_scope.in_room(Some(room));
        for (index, platform) in platforms.iter().enumerate() {
            let Some(at) = drawn_at[slot][index] else { continue };
            if let Some((kind, look, asset)) = sheet_of(platform) {
                for front in [false, true] {
                    let Some((_, z)) = look_layer(look, front).filter(|_| !drawn[slot][index][usize::from(front)]) else {
                        continue;
                    };
                    let (render_size, anchor) = sheet_geometry(look, platform);
                    let (mut sprite, anchor, animator) =
                        ambition_sprite_sheet::character::build_character_presentation_with_render_size(
                            asset,
                            render_size,
                            anchor,
                        );
                    sprite.flip_x = sheet_flipped(look, platform, air_x);
                    let layer = if front { " front" } else { "" };
                    let entity = commands.spawn_session_scoped(
                        session_scope,
                        (
                            PreparedSpriteFrame { raster: sprite, anchor }.with_plane(),
                            animator,
                            Transform::from_translation(world_to_bevy(world, sheet_point(platform, at), z)),
                            Name::new(format!("Moving platform {index}: {} ({kind}{layer})", platform.name)),
                            MovingPlatformVisual { room, index, sheet: Some(kind.to_string()), front, gear: None },
                            super::actors::BoundSpriteQuality::of(asset),
                            RoomVisual,
                        ),
                    ).id();
                    if let Some(vessel) = Vessel::of(room, platform, look) {
                        commands.entity(entity).insert(VesselPanel { vessel: vessel.occurrence(), near: front });
                    }
                }
                for (nth, gear) in look.running_gear.iter().enumerate() {
                    let Some(asset) = assets
                        .filter(|_| !geared.contains(&(slot, index, nth)))
                        .and_then(|assets| assets.characters.prop_asset_for_kind(&gear.sheet))
                    else {
                        continue;
                    };
                    let (sprite, anchor, animator) = ambition_sprite_sheet::character::build_character_presentation_with_render_size(
                        asset,
                        Vec2::from(gear.size_px) * sheet_scale(look, platform),
                        Anchor::CENTER,
                    );
                    commands.spawn_session_scoped(
                        session_scope,
                        (
                            PreparedSpriteFrame { raster: sprite, anchor }.with_plane(),
                            animator,
                            gear_place(world, look, gear, platform, at),
                            Name::new(format!("Moving platform {index}: {} ({} {nth})", platform.name, gear.sheet)),
                            MovingPlatformVisual { room, index, sheet: Some(kind.to_string()), front: false, gear: Some(nth) },
                            super::actors::BoundSpriteQuality::of(asset),
                            RoomVisual,
                        ),
                    );
                }
                continue;
            }
            if drawn[slot][index][0] {
                continue;
            }
            // The picture is of a deck: a platform that is higher than it is
            // wide has a flat block.
            let deck = (platform.size.x > platform.size.y).then_some(ambition_sprite_sheet::game_assets::EntitySprite::MovingPlatform);
            let flat = Color::srgba(0.35, 0.74, 1.0, 0.92);
            let size = Vec2::new(platform.size.x, platform.size.y);
            let sprite = match assets {
                Some(assets) => ambition_sprite_sheet::game_assets::entity_sprite_or_color(assets, deck, size, flat),
                None => Sprite::from_color(flat, size),
            };
            commands.spawn_session_scoped(
                session_scope,
                (
                    PreparedSpriteFrame::centered(sprite).with_plane(),
                    Transform::from_translation(world_to_bevy(
                        world,
                        at,
                        BACK_LAYER_Z,
                    ))
                    .with_rotation(Quat::from_rotation_z(-platform.angle())),
                    Name::new(format!("Moving platform {index}: {}", platform.name)),
                    MovingPlatformVisual { room, index, sheet: None, front: false, gear: None },
                    RoomVisual,
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_world::platforms::MovingPlatformState;

    fn platform(name: &str, x: f32) -> MovingPlatformState {
        let mut state = MovingPlatformState::from_authored(
            ae::Vec2::new(x, 200.0),
            ae::Vec2::new(96.0, 16.0),
            240.0,
            130.0,
        );
        state.name = name.to_string();
        state
    }

    fn app_with_platforms(states: Vec<MovingPlatformState>) -> App {
        let mut app = App::new();
        app.init_resource::<ActiveSessionScope>();
        app.world_mut().resource_mut::<ActiveSessionScope>().begin();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            ae::RoomGeometry(ae::World::new(
                "moving platform fixture",
                ae::Vec2::new(1280.0, 720.0),
                ae::Vec2::ZERO,
                Vec::new(),
            )),
        );
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            MovingPlatformSet(states),
        );
        app.add_systems(Update, sync_moving_platform_visuals);
        app
    }

    #[test]
    fn a_rider_keeps_its_vessel_when_two_equal_beds_overlap() {
        let cart = |id: &str, x| {
            let mut cart = MovingPlatformState::from_authored(
                ae::Vec2::new(x, 108.0), ae::Vec2::new(96.0, 16.0), 0.0, 0.0,
            ).with_visual("cart");
            cart.id = id.to_owned();
            cart
        };
        let mut app = app_with_platforms(vec![cart("rear", 40.0), cart("front", 100.0)]);
        app.init_resource::<ambition_sim_view::FeatureViewIndex>()
            .insert_resource(PlatformLooks::of(bevy::platform::collections::HashMap::from([("cart".into(), PlatformLook {
                sheet: None,
                row: "idle".into(),
                frame_px: [100.0, 60.0],
                span_px: [2.0, 98.0],
                top_px: 40.0,
                authored_faces_left: false,
                front_row: Some("rail".into()),
                rim_px: Some(12.0),
                ..Default::default()
            })])))
            .add_systems(Update, seat_bodies_in_vessels);
        let rider = app.world_mut().spawn((
            super::super::primitives::PlayerVisual,
            Transform::default(),
            ambition_sim_view::BodyPoseView {
                pos: ae::Vec2::new(110.0, 84.0),
                size: ae::Vec2::new(16.0, 32.0),
                ..default()
            },
        )).id();
        app.update();
        let assert_vessel = |app: &App, id| {
            let seat = app.world().get::<SeatedInVessel>(rider).unwrap();
            assert_eq!(seat.vessel.platform.as_ref(), id);
        };
        assert_vessel(&app, "front");
        app.world_mut().get_mut::<ambition_sim_view::BodyPoseView>(rider).unwrap().pos.x = 70.0;
        app.update();
        assert_vessel(&app, "front");
        app.world_mut().get_mut::<ambition_sim_view::BodyPoseView>(rider).unwrap().pos.x = 40.0;
        app.update();
        assert_vessel(&app, "rear");
    }

    fn visuals(app: &mut App) -> Vec<(usize, ae::Vec2)> {
        let mut q = app
            .world_mut()
            .query::<(&MovingPlatformVisual, &Transform)>();
        let world = app.world();
        let mut rows: Vec<(usize, ae::Vec2)> = q
            .iter(world)
            .map(|(visual, transform)| {
                (
                    visual.index,
                    ae::Vec2::new(transform.translation.x, transform.translation.y),
                )
            })
            .collect();
        rows.sort_by_key(|(index, _)| *index);
        rows
    }

    #[test]
    fn the_last_view_to_leave_a_platform_releases_its_picture() {
        use ambition_platformer2d_shared_tangle::camera_layers::{Reach, WideRoomReach};
        let mut app = app_with_platforms(vec![platform("train", 640.0)]);
        let view = Reach { room: LiveRoomInstance::ACTIVATION, x: 0.0, half: 3000.0 };
        app.insert_resource(WideRoomReach {
            views: vec![Reach { x: 10000.0, ..view }, view],
            portal: false,
        });
        app.update();
        assert_eq!(visuals(&mut app).len(), 1);
        app.world_mut().resource_mut::<WideRoomReach>().views.pop();
        app.update();
        assert!(visuals(&mut app).is_empty());
        app.world_mut().resource_mut::<WideRoomReach>().views.push(view);
        app.update();
        assert_eq!(visuals(&mut app).len(), 1);
    }

    /// A platform is drawn where it is this frame, between its ticks, as a
    /// body is: half a tick on, it is drawn half a tick's travel on. Drawn at
    /// its tick position, it stepped once a tick under a rider drawn smoothly
    /// (the Mockingbird's shark lift vibrated, Jon 2026-11-11).
    #[test]
    fn a_moving_platform_is_drawn_between_its_ticks() {
        let mut app = app_with_platforms(vec![platform("lift", 100.0)]);
        app.insert_resource(ambition_time::SimTick(1));
        app.init_resource::<ambition_sim_view::PresentationPhase>();
        app.update();
        let mut sets = app.world_mut().query::<&mut MovingPlatformSet>();
        sets.iter_mut(app.world_mut()).next().expect("the fixture room has platforms").0[0].pos.y -= 10.0;
        app.insert_resource(ambition_time::SimTick(2));
        app.world_mut().resource_mut::<ambition_sim_view::PresentationPhase>().set(0.0);
        app.update();
        let at_the_tick = visuals(&mut app)[0].1;
        app.world_mut().resource_mut::<ambition_sim_view::PresentationPhase>().set(0.5);
        app.update();
        let half_a_tick_on = visuals(&mut app)[0].1;
        // World +y is down, Bevy's is up: rising 10 px a tick is +10 in Bevy.
        assert!(
            (half_a_tick_on.y - at_the_tick.y - 5.0).abs() < 1e-3,
            "half a tick on, the platform is drawn where its tick put it ({at_the_tick:?} -> {half_a_tick_on:?})"
        );
    }

    /// A platform gets its visual without the room construction transaction
    /// spawning one: the set exists, and the family draws it.
    #[test]
    fn a_platform_in_the_set_gets_a_visual_without_any_construction_commit() {
        let mut app = app_with_platforms(vec![platform("a", 100.0), platform("b", 400.0)]);
        app.update();
        let drawn = visuals(&mut app);
        assert_eq!(drawn.len(), 2, "one visual per platform in the set");
        assert_eq!(drawn[0].0, 0);
        assert_eq!(drawn[1].0, 1);

        let mut platforms = app.world_mut().query::<(Entity, &MovingPlatformVisual)>();
        let first = platforms.iter(app.world()).find(|(_, visual)| visual.index == 0).unwrap().0;
        app.world_mut().entity_mut(first).remove::<Sprite>();
        let size = ae::Vec2::new(30.0, 120.0);
        ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component_mut::<MovingPlatformSet>(
            app.world_mut(),
        ).unwrap().0[0].size = size;
        app.update();
        assert_eq!(visuals(&mut app).len(), 2);
        let frame = app.world().get::<PreparedSpriteFrame>(first).unwrap();
        assert_eq!(frame.raster.custom_size, Some(Vec2::new(size.x, size.y)));
    }

    /// A platform's visual follows its set while a second room is live (a
    /// door's neighbour, a gate link), as every other drawable does.
    #[test]
    fn the_visual_follows_its_set_while_a_second_room_is_live() {
        let mut app = app_with_platforms(vec![platform("a", 100.0)]);
        app.update();
        let before = visuals(&mut app)[0].1;
        ambition_platformer2d_shared_tangle::lifecycle::spawn_live_room(
            app.world_mut(),
            ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION.next(),
            ae::RoomGeometry(ae::World::new("neighbour", ae::Vec2::new(640.0, 360.0), ae::Vec2::ZERO, Vec::new())),
        );
        let mut sets = app.world_mut().query::<&mut MovingPlatformSet>();
        sets.iter_mut(app.world_mut()).next().expect("the fixture room has platforms").0[0].pos =
            ae::Vec2::new(900.0, 200.0);
        app.update();
        let after = visuals(&mut app)[0].1;
        assert!(
            (after.x - before.x).abs() > 100.0,
            "with two live rooms the visual must still follow its set ({before:?} -> {after:?})"
        );
    }

    /// Split screen: each live room draws its own platforms, stamped with
    /// that room, so a view that frames the other room does not draw them
    /// (`isolate_live_rooms` bands by the stamp). Unstamped, a platform of
    /// one player's room was drawn in the other player's view.
    #[test]
    fn each_live_room_draws_its_own_platforms_stamped_with_that_room() {
        use ambition_platformer2d_shared_tangle::lifecycle::{spawn_live_room, InRoomInstance};
        let mut app = app_with_platforms(vec![platform("first", 100.0)]);
        let second = LiveRoomInstance::ACTIVATION.next();
        let root = spawn_live_room(
            app.world_mut(),
            second,
            ae::RoomGeometry(ae::World::new("second", ae::Vec2::new(1280.0, 720.0), ae::Vec2::ZERO, Vec::new())),
        );
        app.world_mut().entity_mut(root).insert(MovingPlatformSet(vec![platform("second a", 300.0), platform("second b", 700.0)]));
        app.update();

        let mut q = app.world_mut().query::<(&MovingPlatformVisual, &Name, Option<&InRoomInstance>)>();
        let mut rows: Vec<(LiveRoomInstance, usize, String, Option<LiveRoomInstance>)> = q
            .iter(app.world())
            .map(|(visual, name, stamp)| (visual.room, visual.index, name.to_string(), stamp.map(|stamp| stamp.0)))
            .collect();
        rows.sort_by_key(|(room, index, ..)| (*room, *index));
        let first = LiveRoomInstance::ACTIVATION;
        assert_eq!(
            rows.iter().map(|(room, index, _, stamp)| (*room, *index, *stamp)).collect::<Vec<_>>(),
            vec![(first, 0, Some(first)), (second, 0, Some(second)), (second, 1, Some(second))],
            "each platform is drawn once, keyed and stamped by its own room: {rows:?}"
        );
        assert!(rows[1].2.contains("second a") && rows[2].2.contains("second b"), "a visual is of its own room's platform: {rows:?}");

        // The second room is no longer live: its visuals go with it.
        app.world_mut().entity_mut(root).despawn();
        app.update();
        assert_eq!(visuals(&mut app).len(), 1, "a room that is not live keeps no platform visual");
    }

    /// It follows the authoritative set instead of remembering.
    ///
    /// A reconcile keeps no state, so it cannot overwrite restored platform
    /// state after a cross-room restore. A platform moved by any means (a tick,
    /// a room change, a rollback restore) is followed.
    #[test]
    fn the_visual_follows_a_restored_set_instead_of_remembering_a_start() {
        let mut app = app_with_platforms(vec![platform("a", 100.0)]);
        app.update();
        let before = visuals(&mut app)[0].1;

        // A jump like a rollback restore or room change: the set says somewhere
        // else, with no event.
        ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component_mut::<MovingPlatformSet>(app.world_mut()).expect("the fixture room has platforms").0[0].pos = ae::Vec2::new(900.0, 200.0);
        app.update();
        let after = visuals(&mut app)[0].1;

        assert!(
            (after.x - before.x).abs() > 100.0,
            "the visual must follow the authoritative set ({before:?} -> {after:?}); \
             a family that remembered its own start would still be at the old place"
        );
        assert_eq!(visuals(&mut app).len(), 1, "and it must not double-spawn");
    }

    fn shark_look() -> PlatformLook {
        PlatformLook {
            sheet: None,
            row: "idle".into(),
            frame_px: [217.0, 125.0],
            span_px: [40.0, 176.0],
            top_px: 60.0,
            authored_faces_left: false,
            front_row: None,
            rim_px: None,
            ..Default::default()
        }
    }

    #[test]
    fn a_wagon_shakes_at_its_loose_end_at_one_speed_until_it_is_mended() {
        let hum = ambition_sprite_sheet::prop_sheets::PlatformHum {
            at_px_s: 130.0, within_px_s: 40.0, shake_px: 6.0, east_end: true, mended_by: Some("mended".into()),
        };
        let look = PlatformLook { hum: Some(hum.clone()), ..shark_look() };
        let mut wagon = flying(300.0);
        let most = |wagon: &MovingPlatformState, mended: bool| {
            (0..60).filter_map(|tick| hum_offset(&look, wagon, |_| mended, tick)).map(|(up, turn)| {
                // The still end, half a wagon west of the middle.
                assert!((up - turn * wagon.size.x * 0.5).abs() < 0.001, "the west end stays");
                up.abs()
            }).fold(0.0, f32::max)
        };
        assert_eq!(most(&wagon, false), 0.0, "it stands");
        wagon.update(1.0 / 60.0);
        assert!(most(&wagon, false) > 1.5, "it shakes at 130 px/s");
        assert_eq!(most(&wagon, true), 0.0);
        assert_eq!((hum.strength(-130.0), hum.strength(90.0), hum.strength(200.0)), (1.0, 0.0, 0.0));
    }

    /// A platform that sweeps `dx` at 130 px/s: right for a positive `dx`.
    fn flying(dx: f32) -> MovingPlatformState {
        MovingPlatformState::from_authored(ae::Vec2::new(400.0, 200.0), ae::Vec2::new(96.0, 16.0), dx, 130.0)
    }

    /// A sheet faces the way its platform flies through the air (Jon,
    /// 2026-10-08: the Mockingbird's sharks must face away from it).
    ///
    /// Measured before: the facing was the platform's own heading, so sharks
    /// that drift toward the Mockingbird faced it.
    #[test]
    fn a_sheet_faces_the_way_its_platform_flies_through_the_air() {
        let look = shark_look();
        let (right, left) = (flying(240.0), flying(-240.0));
        assert_eq!((right.velocity_x(), left.velocity_x()), (Some(130.0), Some(-130.0)), "premise");

        // Still air: it faces its own heading.
        assert!(!sheet_flipped(&look, &right, 0.0));
        assert!(sheet_flipped(&look, &left, 0.0), "in still air a sheet drawn facing right is flipped to fly left");

        // The sky runs left faster than the platform drifts left: through the
        // air the platform flies right, away from what holds the left side.
        assert!(!sheet_flipped(&look, &left, -800.0), "a shark that loses ground to the sky faces the way it flees");
        // A platform faster than the sky still faces its heading.
        assert!(sheet_flipped(&look, &left, -100.0));
        // The sky runs right: a platform that drifts right slower than it
        // flies left through it.
        assert!(sheet_flipped(&look, &right, 800.0));
    }

    /// A sheet-drawn platform loops its row for as long as it is drawn (Jon,
    /// 2026-10-08: the sharks played one cycle and stopped).
    ///
    /// Measured before: the row was asked for as a move's clip, which holds
    /// its last frame.
    #[test]
    fn a_sheet_drawn_platform_loops_its_row() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use ambition_sprite_sheet::character::{try_load_spec_for_target, CharacterSpriteAsset, SheetTuning};
        const SHARK: &str = "burning_flying_shark";

        let spec = try_load_spec_for_target(&sprite_content, SHARK, &SheetTuning::new(1.0, 0)).expect("the shark's baked sheet");
        let slot = spec.clip_slot(["idle"]).expect("the shark's idle row");
        let idle = ambition_sprite_sheet::character::CharacterAnim::Idle;
        assert_eq!(spec.slot_for_anim(idle), slot, "premise: the idle row is the idle pose");
        let (frames, cycle_s) = (spec.frame_count(idle), spec.clip_seconds(idle));
        assert!(frames > 1, "premise: a row of one frame cannot show a loop");
        let page = ambition_sprite_sheet::character::CharacterSpritePage {
            texture: Handle::default(),
            layout: Handle::default(),
        };
        let asset = CharacterSpriteAsset {
            texture: Handle::default(),
            layout: Handle::default(),
            spec,
            pages: vec![page],
            requested_tier: Default::default(),
            resolved_tier: Default::default(),
            rigged: None,
        };

        let mut app = app_with_platforms(vec![platform("shark", 400.0).with_visual(SHARK)]);
        let mut assets = GameAssets::default();
        assets.characters.props.insert(SHARK.to_string(), asset);
        app.insert_resource(assets);
        app.world_mut().get_resource_or_init::<PlatformLooks>().0.insert(SHARK.to_string(), shark_look());
        app.init_resource::<Time>();

        // Three cycles, at 60 Hz.
        let dt = 1.0 / 60.0;
        let mut seen = Vec::new();
        for _ in 0..(3.0 * cycle_s / dt) as usize {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(dt));
            app.update();
            let mut q = app.world_mut().query::<(&MovingPlatformVisual, &CharacterAnimator)>();
            if let Some((_, animator)) = q.iter(app.world()).next() {
                assert_eq!(animator.drawn_row(), Some(slot), "it draws the row of its look");
                seen.push(animator.frame);
            }
        }
        assert!(!seen.is_empty(), "premise: the platform is drawn as its sheet");
        let restarts = seen.windows(2).filter(|pair| pair[1] < pair[0]).count();
        assert!(restarts >= 2, "in three cycles the row started again {restarts} time(s): {seen:?}");
        let last_third = &seen[seen.len() * 2 / 3..];
        assert!(
            last_third.iter().any(|frame| *frame != last_third[0]),
            "the drawing stopped on frame {} in the third cycle",
            last_third[0]
        );
    }

    /// A platform whose `visual` is the word for no picture is not drawn: it
    /// is under the picture of another thing.
    #[test]
    fn a_hidden_platform_has_no_picture() {
        let mut app = app_with_platforms(vec![
            platform("a step", 100.0).with_visual(HIDDEN_PLATFORM_VISUAL),
            platform("plain", 400.0),
        ]);
        app.update();
        let drawn = visuals(&mut app);
        assert_eq!(drawn.len(), 1, "the hidden platform has no visual: {drawn:?}");
        assert_eq!(drawn[0].0, 1, "the plain one is drawn");
    }

    /// A platform is drawn at one size from a sheet of any size: the look is
    /// measured in the frame of the full-size sheet, and a reduced copy of the
    /// sheet has a smaller frame.
    #[test]
    fn the_size_of_the_picture_is_the_size_of_the_platform_and_not_of_the_sheet() {
        let look = shark_look();
        let platform = platform("shark", 400.0);
        let (size, anchor) = sheet_geometry(&look, &platform);
        // The span of the look (136 px) is the width of the platform (96).
        let k = 96.0 / 136.0;
        assert!((size - Vec2::new(217.0 * k, 125.0 * k)).length() < 1e-3, "{size:?}");
        assert!((anchor.0 - Vec2::new(108.0 / 217.0 - 0.5, 0.5 - 60.0 / 125.0)).length() < 1e-4, "{:?}", anchor.0);
    }

    /// A look with a front row draws two pictures of one platform: the row of
    /// the look behind each body, and the front row in front of each body
    /// (Jon, 2026-10-10: a body on the cart of the intro must be IN the cart,
    /// behind its near rail).
    #[test]
    fn a_front_row_is_drawn_in_front_of_a_body_and_the_row_behind_it() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use ambition_sprite_sheet::character::{try_load_spec_for_target, CharacterSpriteAsset, SheetTuning};
        const CART: &str = "intro_cart";

        let spec = try_load_spec_for_target(&sprite_content, CART, &SheetTuning::new(1.0, 0)).expect("the cart's baked sheet");
        let (back, front) = (
            spec.clip_slot(["idle"]).expect("the cart's idle row"),
            spec.clip_slot(["front"]).expect("the cart's front row"),
        );
        assert_ne!(back, front, "premise: the two rows are two pictures");
        let page = ambition_sprite_sheet::character::CharacterSpritePage {
            texture: Handle::default(),
            layout: Handle::default(),
        };
        let asset = CharacterSpriteAsset {
            texture: Handle::default(),
            layout: Handle::default(),
            spec,
            pages: vec![page],
            requested_tier: Default::default(),
            resolved_tier: Default::default(),
            rigged: None,
        };
        let look = PlatformLook { front_row: Some("front".into()), ..shark_look() };

        let mut app = app_with_platforms(vec![platform("cart", 400.0).with_visual(CART)]);
        let mut assets = GameAssets::default();
        assets.characters.props.insert(CART.to_string(), asset);
        app.insert_resource(assets);
        app.world_mut().get_resource_or_init::<PlatformLooks>().0.insert(CART.to_string(), look);
        app.init_resource::<Time>();
        // The first update draws them, the second gives each its row.
        app.update();
        app.update();
        app.update();

        let mut q = app.world_mut().query::<(&MovingPlatformVisual, &Transform, &CharacterAnimator)>();
        let mut layers: Vec<(bool, f32, Option<usize>)> = q
            .iter(app.world())
            .map(|(visual, transform, animator)| (visual.front, transform.translation.z, animator.drawn_row()))
            .collect();
        layers.sort_by_key(|(front, ..)| *front);
        assert_eq!(layers.len(), 2, "one platform with a front row is two pictures, and no more: {layers:?}");
        let ((_, back_z, back_row), (_, front_z, front_row)) = (layers[0], layers[1]);
        assert_eq!((back_row, front_row), (Some(back), Some(front)), "each layer draws its own row");
        // A body beside the cart is in front of both layers; a body in it is
        // between them (`seat_bodies_in_vessels`), with the whole band drawn
        // over it (its parts, its flash, the art in its hands) still under
        // the front layer.
        let (player, actor) = (ambition_platformer2d_core::config::WORLD_Z_PLAYER, WORLD_Z_DUMMY + 5.0);
        let seat = front_z - crate::rendering::BODY_DEPTH_BAND;
        let top_of_seated = seat + crate::rendering::BODY_DEPTH_BAND - f32::EPSILON * 32.0;
        assert!(
            back_z < seat && top_of_seated < front_z && front_z < actor && actor < player,
            "back {back_z} < in the vessel {seat}..{top_of_seated} < front {front_z} < an actor {actor} < the player {player}"
        );
        // Over the switch a seated body may ride past.
        assert!(seat > WORLD_Z_DUMMY + 2.0, "a seated body {seat} is over a switch");
    }

    /// A shorter roster retires the visuals it no longer has. A room change
    /// replaces the whole set; nothing may be left drawing the old room's
    /// platforms.
    #[test]
    fn a_platform_that_leaves_the_set_stops_being_drawn() {
        let mut app = app_with_platforms(vec![platform("a", 100.0), platform("b", 400.0)]);
        app.update();
        assert_eq!(visuals(&mut app).len(), 2);

        ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component_mut::<MovingPlatformSet>(app.world_mut()).expect("the fixture room has platforms").0.pop();
        app.update();
        let drawn = visuals(&mut app);
        assert_eq!(drawn.len(), 1, "the departed platform's visual is retired");
        assert_eq!(drawn[0].0, 0);
    }
}
