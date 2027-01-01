//! Draw the Void quads over Fia's sprite field. Use posed hands for the
//! first Void form. The transformation row has its own field.

use ambition_content_schemas::rules::FiaAuraRules;
use ambition_persistence::save::AmbitionGameSave;
use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, LiveRooms, SessionScopedEntity, SpawnSessionScopedExt,
};
use ambition_platformer2d_world::governing_rules::LiveRuleRooms;
use ambition_render::rendering::planar_mesh::{
    install_planar_material, PlanarUnitQuad, PreparedPlanarMesh,
};
use ambition_render::rendering::actors::rigged::{
    ask_for_parts, forget_parts, PartSetDraws, PartSetRequest,
};
use super::body_trail::{HandTrail, TrailLook};
use ambition_render::rendering::{
    ActorOverlaySet, BodyImageReader, BodyOwnedDrawableSync, BodySurfaceOverlay,
    CharacterAnimation, FeatureVisual, PlayerVisual, RoomVisual, SpriteVisualSync,
};
use ambition_sprite_sheet::character::{
    rigged::{ComposedBodyDemand, ComposedBodyDemandSet},
    CharacterAnim, CharacterAnimator,
};
use bevy::{
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d},
};

const FADE_SECONDS: f32 = 0.22;
/// The aura is drawn twice: behind her body, and (a sparse part of it, and
/// the near halves of the rings about her fists) in front of it.
const BEHIND: f32 = -0.25;
const IN_FRONT: f32 = 0.7;
/// How far the envelope's quad reaches past her body's on each side.
const QUAD_REACH: f32 = 0.3;
/// One band, the unit of the aura's sizes and speeds, in parts of her
/// frame's height.
const BAND: f32 = 0.05;
/// The readers of her hand parts, and the tracks each reads.
const HAND_READERS: [(&str, &[&str]); 2] = [
    ("fia_aura:near_hand", &["near_hand", "front_hand"]),
    ("fia_aura:far_hand", &["far_hand", "back_hand"]),
];

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
struct FiaEnvelopeMaterial {
    #[uniform(0)]
    uv_rect: Vec4,
    #[uniform(1)]
    control: Vec4,
    #[uniform(2)]
    frame_rect: Vec4,
    #[uniform(3)]
    geometry: Vec4,
    #[texture(4)]
    #[sampler(5)]
    image: Handle<Image>,
    /// Her hands on this quad (mesh uv, y down): xy near, zw far; below 0
    /// for a hand that is not drawn.
    #[uniform(6)]
    hands: Vec4,
    /// x = field source, y = front layer, z = red field, w = power.
    #[uniform(7)]
    style: Vec4,
}

impl Material2d for FiaEnvelopeMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_content/presentation/shaders/fia_envelope.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[cfg(feature = "card_view")]
impl ambition_render::rendering::card_view::CardMaterialSource for FiaEnvelopeMaterial {}

/// The envelope's strength on a body now, eased toward its look's level.
#[derive(Component, Debug, Clone, Copy)]
struct FiaEnvelope {
    level: f32,
    seconds: f32,
    kind: Field,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Red,
    Guard,
    Hands,
    Body,
}

impl Field {
    fn at_hands(self) -> bool {
        matches!(self, Self::Guard | Self::Hands)
    }

    fn red(self) -> bool {
        matches!(self, Self::Guard | Self::Red)
    }
}

#[derive(Component, Debug)]
#[relationship_target(relationship = EnvelopeOverlay, linked_spawn)]
struct EnvelopeSource(Vec<Entity>);

#[derive(Component, Debug)]
#[relationship(relationship_target = EnvelopeSource)]
struct EnvelopeOverlay {
    #[relationship]
    source: Entity,
    /// The overlay in front of her body, else the one behind.
    front: bool,
}

pub(super) fn install(app: &mut App) {
    if !app
        .world()
        .contains_resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>()
    {
        return;
    }
    super::void_quads::install_library(app);
    ambition_platformer2d::content_asset!(app, "src/presentation/shaders/fia_envelope.wgsl");
    if app.get_sub_app(bevy::render::RenderApp).is_none()
        || !app.world().contains_resource::<Assets<Mesh>>()
    {
        return;
    }
    install_planar_material::<FiaEnvelopeMaterial>(app);
    #[cfg(feature = "card_view")]
    ambition_render::rendering::card_view::install_card_mesh_material::<FiaEnvelopeMaterial>(app);
    // After the animators publish the frame, so the body image is this one.
    app.add_systems(
        Update,
        advance_envelopes
            .after(CharacterAnimation)
            .in_set(ComposedBodyDemandSet)
            .in_set(SpriteVisualSync),
    );
    bevy_system_sleep::sleep_until(app, &[], bevy_system_sleep::any::<With<FiaEnvelope>>(), |app| {
        app.add_systems(
            Update,
            (attach_overlays, sync_overlays)
                .chain()
                .in_set(ActorOverlaySet)
                .in_set(BodyOwnedDrawableSync),
        );
    });
}

fn field(animator: &CharacterAnimator, rules: &FiaAuraRules) -> Option<(Field, f32)> {
    use ambition_content_schemas::rules::FiaField;
    Some(match *rules.sheets.get(animator.spec.target())? {
        FiaField::Base => {
            if attacking(animator.asked().0) {
                (Field::Red, 0.62)
            } else if matches!(animator.authored_row_name(), Some("fight_idle" | "fight_walk")) {
                (Field::Guard, 1.0)
            } else {
                return None;
            }
        }
        FiaField::Hands(level) => (Field::Hands, level),
        FiaField::Body(level) => (Field::Body, level),
    })
}

fn attacking(pose: CharacterAnim) -> bool {
    use CharacterAnim::*;
    matches!(pose, Slash | AttackSide | AttackUp | AttackDown | AirNeutral |
        AirForward | AirBack | AirDown | AirUp | LedgeGetupAttack | Punch | Special | Charge)
}

fn story_power(rules: &FiaAuraRules, knows: impl Fn(&str) -> bool) -> f32 {
    rules.story_power.iter().rev().find(|step| knows(&step.flag))
        .map_or(1.0, |step| step.multiplier)
}

/// The band's width at `level`, in parts of her frame's height.
fn band_at(level: f32) -> f32 {
    BAND * (0.6 + 0.4 * level)
}

#[allow(clippy::type_complexity)]
fn advance_envelopes(
    mut commands: Commands,
    time: ambition_time::PresentationTime,
    mut demand: ResMut<ComposedBodyDemand>,
    tuning: Option<Res<crate::tuning::AmbitionTuning>>,
    save: Option<Res<AmbitionGameSave>>,
    rooms: LiveRuleRooms,
    mut bodies: Query<
        (Entity, &CharacterAnimator, Option<&mut FiaEnvelope>, Option<&PartSetRequest>, Option<&HandTrail>),
        Or<(With<FeatureVisual>, With<PlayerVisual>)>,
    >,
) {
    let dt = time.wall_dt().clamp(0.0, 0.1);
    let defaults = FiaAuraRules::default();
    let rules = tuning.as_ref().map_or(&defaults, |tuning| &tuning.0.fia_aura);
    let story = story_power(rules, |flag| save.as_ref().is_some_and(|save| save.data().flag(flag)));
    for (body, animator, state, asked, trail) in &mut bodies {
        let (kind, mut target) = field(animator, rules)
            .unwrap_or((Field::Red, 0.0));
        if !kind.red() && story != 1.0
            && rooms.room_of(body).is_some_and(|room| crate::AMBITION_RULES.governs(rooms.of(room)))
        {
            target = (target * story).min(1.6);
        }
        let transforming = animator.current == CharacterAnim::Transform;
        // Her dash burns in an aura of its own (`ignition_looks.ron`).
        if transforming || animator.authored_row_name() == Some("fia_dragon_dash") {
            target = 0.0;
        }
        let mut next = match state.as_deref() {
            Some(state) => *state,
            None if target > 0.0 => FiaEnvelope { level: 0.0, seconds: 0.0, kind },
            None => continue,
        };
        next.level = if transforming { 0.0 } else {
            next.level + (target - next.level).clamp(-dt / FADE_SECONDS, dt / FADE_SECONDS)
        };
        next.seconds = (next.seconds + dt) % 1000.0;
        if target > 0.0 {
            next.kind = kind;
        }
        let wanted_trail = (target > 0.0 && kind != Field::Guard).then_some(HandTrail {
            look: if kind.red() { TrailLook::Red } else { TrailLook::Void },
            half_size: if kind.red() { 1.8 } else { 2.1 + 0.85 * target },
        });
        if trail.copied() != wanted_trail {
            if let Some(wanted) = wanted_trail {
                commands.entity(body).try_insert(wanted);
            } else {
                commands.entity(body).try_remove::<HandTrail>();
            }
        }
        let reads_hands = asked.is_some_and(|asked| asked.tracks_of(HAND_READERS[0].0).is_some());
        let needs_hands = next.kind.at_hands() && next.level > 0.0;
        if needs_hands && !reads_hands {
            for (reader, tracks) in HAND_READERS {
                ask_for_parts(&mut commands, body, reader, tracks);
            }
        } else if !needs_hands && reads_hands {
            for (reader, _) in HAND_READERS {
                forget_parts(&mut commands, body, reader);
            }
        }
        if target <= 0.0 && next.level <= 0.0 {
            commands.entity(body).try_remove::<FiaEnvelope>();
            continue;
        }
        match state {
            Some(mut state) => *state = next,
            None => { commands.entity(body).try_insert(next); }
        }
        // The band is read from one image of her: ask a part-drawn body for
        // the same composed image a hit flash or a portal uses.
        demand.declare(body);
    }
}

fn attach_overlays(
    mut commands: Commands,
    quad: Res<PlanarUnitQuad>,
    mut materials: ResMut<Assets<FiaEnvelopeMaterial>>,
    sources: Query<
        (Entity, Option<&SessionScopedEntity>, Option<&InRoomInstance>),
        (With<FiaEnvelope>, Without<EnvelopeSource>),
    >,
) {
    for (source, session, room) in &sources {
        for front in [false, true] {
            let material = materials.add(FiaEnvelopeMaterial {
                uv_rect: Vec4::ZERO,
                control: Vec4::ZERO,
                frame_rect: Vec4::new(0.0, 0.0, 1.0, 1.0),
                geometry: Vec4::ZERO,
                image: Handle::default(),
                hands: Vec4::splat(-1.0),
                style: Vec4::ZERO,
            });
            commands.spawn_session_scoped(
                super::overlay_scope_of(session, room),
                (
                    Name::new(if front { "Fia aura (front)" } else { "Fia aura (behind)" }),
                    RoomVisual,
                    quad.prepare(material),
                    Transform::IDENTITY,
                    Visibility::Hidden,
                    BodySurfaceOverlay::for_body(source),
                    EnvelopeOverlay { source, front },
                ),
            );
        }
    }
}

#[allow(clippy::type_complexity)]
fn sync_overlays(
    mut commands: Commands,
    images: BodyImageReader,
    states: Query<(&FiaEnvelope, Option<&PartSetDraws>)>,
    rooms: LiveRooms,
    mut overlays: Query<
        (
            Entity,
            &EnvelopeOverlay,
            &mut Transform,
            &mut Visibility,
            &PreparedPlanarMesh<FiaEnvelopeMaterial>,
        ),
        With<BodySurfaceOverlay>,
    >,
    mut materials: ResMut<Assets<FiaEnvelopeMaterial>>,
) {
    for (entity, overlay, mut transform, mut visibility, draw) in &mut overlays {
        let Ok((state, draws)) = states.get(overlay.source) else {
            commands.entity(entity).try_despawn();
            continue;
        };
        if rooms.of(entity) != rooms.of(overlay.source) {
            commands.entity(entity).try_despawn();
            continue;
        }
        let Some(image) = images.get(overlay.source) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let Some(mut material) = materials.get_mut(&draw.material) else {
            continue;
        };
        let frame = image.content_rect();
        let frame_pixels =
            image.region.rect.size() * Vec2::new(frame.z - frame.x, frame.w - frame.y);
        material.uv_rect = image.region.uv_rect();
        material.frame_rect = frame;
        material.control = Vec4::new(
            state.seconds,
            image.flip_bits() as f32,
            state.level.sqrt().min(1.0),
            image.opacity,
        );
        material.geometry = Vec4::new(
            frame_pixels.x.max(1.0),
            frame_pixels.y.max(1.0),
            QUAD_REACH,
            frame_pixels.y * band_at(state.level),
        );
        let mut place = image.overlay_transform(if overlay.front { IN_FRONT } else { BEHIND });
        material.image = image.image;
        place.scale.x *= 1.0 + 2.0 * QUAD_REACH;
        place.scale.y *= 1.0 + 2.0 * QUAD_REACH;
        // Her hands on this quad, from her posed parts.
        let to_quad = place.compute_affine().inverse();
        let hand = |reader: &str| {
            let draws = draws?;
            let part = draws.parts(reader).last()?;
            let world = draws.place.to_matrix() * part.local.to_matrix();
            let local = to_quad.transform_point3(world.transform_point3(Vec3::ZERO));
            Some(Vec2::new(local.x + 0.5, 0.5 - local.y))
        };
        let near = hand(HAND_READERS[0].0).unwrap_or(Vec2::splat(-1.0));
        let far = hand(HAND_READERS[1].0).unwrap_or(Vec2::splat(-1.0));
        material.hands = Vec4::new(near.x, near.y, far.x, far.y);
        material.style = Vec4::new(
            f32::from(u8::from(!state.kind.at_hands())),
            f32::from(u8::from(overlay.front)),
            f32::from(u8::from(state.kind.red())),
            state.level,
        );
        transform.set_if_neq(place);
        visibility.set_if_neq(Visibility::Visible);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn story_power_reads_the_latest_flag_in_authored_order() {
        use ambition_content_schemas::rules::FiaStoryPower;

        let rules = FiaAuraRules {
            story_power: vec![
                FiaStoryPower { flag: "study".into(), multiplier: 0.65 },
                FiaStoryPower { flag: "practice".into(), multiplier: 1.2 },
            ],
            ..FiaAuraRules::default()
        };
        assert_eq!(story_power(&rules, |_| false), 1.0);
        assert_eq!(story_power(&rules, |flag| flag == "study"), 0.65);
        assert_eq!(story_power(&rules, |_| true), 1.2);
    }

    #[test]
    fn the_band_is_thin_and_widens_with_the_look() {
        let (quiet, full, descent) = (band_at(0.55), band_at(1.0), band_at(1.35));
        assert!(quiet < full && full < descent);
        // A quad flies at most 3 bands a second for 2.3 seconds (7 bands),
        // and must stay inside the overlay's quad.
        assert!(descent * 7.0 < QUAD_REACH * 1.5, "{descent}");
    }
}
