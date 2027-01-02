//! The live energy field a powered look stands in, as the `power_fields` of
//! the Ambition rules author it. The sheet draws the body and what touches
//! it; the field has its own clock, so it never restarts with an animation.
//!
//! One mesh is behind the body and one is in front of it. Lines are laid out
//! as triangles, so the field needs no shader and goes through portals as any
//! [`FoldedMesh`] does.

mod shape;

use std::collections::{HashMap, HashSet};

use ambition_characters::actor::character_catalog::CharacterCatalog;

use ambition_platformer2d_core::{config::world_to_bevy, RoomGeometry};
use ambition_platformer2d_shared_tangle::{
    body::geometry::PartSource,
    lifecycle::{InRoomInstance, LiveRoomOf, LiveRooms, SessionScopedEntity, SpawnSessionScopedExt},
};
use ambition_render::{
    folded_mesh::{Composite, FoldedMesh, Tris},
    lines::Detail,
    quality::ResolvedVisualQuality,
    rendering::{
        actor_glow::passage_alpha, ActorOverlaySet, BodyFrameGeometry, BodyOwnedDrawableSync,
        BodySurfaceOverlay, FeatureVisual, PlayerVisual,
    },
};
use ambition_sim_view::{ActorAnimIndex, FeatureViewIndex, PassageLookView};
use ambition_sprite_sheet::character::{CharacterAnim, CharacterAnimator};
use bevy::prelude::*;

use shape::Motion;

/// Behind the body, and in front of it, inside its depth band.
const BEHIND: f32 = -0.3;
const IN_FRONT: f32 = 0.72;
/// A field comes up as the reveal of its look plays, and goes with a death.
const RISE_SECONDS: f32 = 1.1;
const FALL_SECONDS: f32 = 0.35;
/// How quickly the field follows a strike, and lets go of it.
const STRIKE_RATE: f32 = 14.0;
const SETTLE_RATE: f32 = 4.0;
/// The lean of the field's top against the body's motion: seconds of travel,
/// and the most of it, in body heights.
const LEAN_SECONDS: f32 = 0.06;
const MOST_LEAN: f32 = 0.28;

#[derive(Component, Debug, Default)]
struct PowerField {
    target: String,
    level: f32,
    motion: Motion,
    last_at: Option<Vec2>,
}

#[derive(Component, Debug)]
#[relationship_target(relationship = FieldLayer, linked_spawn)]
struct FieldLayers(Vec<Entity>);

#[derive(Component, Debug)]
#[relationship(relationship_target = FieldLayers)]
struct FieldLayer {
    #[relationship]
    body: Entity,
    front: bool,
}

pub(super) fn install(app: &mut App) {
    if app.get_sub_app(bevy::render::RenderApp).is_none() {
        return;
    }
    app.add_systems(Update, attend_fields.in_set(ActorOverlaySet).in_set(BodyOwnedDrawableSync));
    bevy_system_sleep::sleep_until(app, &[], bevy_system_sleep::any::<With<PowerField>>(), |app| {
        app.add_systems(
            Update,
            draw_fields.after(attend_fields).in_set(ActorOverlaySet).in_set(BodyOwnedDrawableSync),
        );
    });
}

/// Where a strike sends the field: along the facing, and up.
fn strike(pose: CharacterAnim) -> Option<Vec2> {
    use CharacterAnim::*;
    Some(match pose {
        Slash | AttackSide | AirForward | Punch | LedgeGetupAttack => Vec2::X,
        AttackUp | AirUp => Vec2::Y,
        AttackDown | AirDown => Vec2::NEG_Y,
        AirBack => Vec2::NEG_X,
        AirNeutral | Special | Charge => Vec2::ZERO,
        _ => return None,
    })
}

#[allow(clippy::type_complexity)]
fn attend_fields(
    mut commands: Commands,
    time: ambition_time::PresentationTime,
    tuning: Option<Res<crate::tuning::AmbitionTuning>>,
    catalog: Option<Res<CharacterCatalog>>,
    mut inherited: Local<HashMap<String, String>>,
    rooms: LiveRooms,
    mut bodies: Query<
        (Entity, &CharacterAnimator, &Transform, Option<&mut PowerField>, Option<&FieldLayers>,
            Option<&SessionScopedEntity>, Option<&InRoomInstance>),
        Or<(With<FeatureVisual>, With<PlayerVisual>)>,
    >,
) {
    let Some(tuning) = tuning else { return };
    // A generated colour has its own target. Only the base sheet needs field data.
    if tuning.is_changed() || catalog.as_ref().is_some_and(|c| c.is_changed()) {
        inherited.clear();
        if let Some(catalog) = catalog {
            for row in catalog.data().characters.values().filter(|row| row.generation.is_some()) {
                let Some(base) = row.form_of.as_deref().and_then(|id| catalog.get(id)) else { continue };
                let (Some(target), Some(source)) = (row.manifest_target(), base.manifest_target()) else { continue };
                if tuning.0.power_fields.contains_key(source) && !tuning.0.power_fields.contains_key(target) {
                    inherited.insert(target.to_owned(), source.to_owned());
                }
            }
        }
    }
    let dt = time.scaled_dt().clamp(0.0, 0.1);
    for (body, animator, at, field, layers, session, room) in &mut bodies {
        let sheet = animator.spec.target();
        let target = inherited.get(sheet).map_or(sheet, String::as_str);
        let authored = tuning.0.power_fields.contains_key(target);
        let Some(mut field) = field else {
            if authored {
                commands.entity(body).try_insert(PowerField { target: target.to_owned(), ..default() });
            }
            continue;
        };
        if !authored {
            commands.entity(body).try_remove::<(PowerField, FieldLayers)>();
            continue;
        }
        if field.target != target {
            target.clone_into(&mut field.target);
        }
        let dying = animator.current == CharacterAnim::Death;
        field.level = if dying { field.level - dt / FALL_SECONDS } else { field.level + dt / RISE_SECONDS }.clamp(0.0, 1.0);
        let here = at.translation.truncate();
        if dt > 0.0 {
            let travel = field.last_at.map_or(Vec2::ZERO, |last| here - last);
            // A jump of place is not motion.
            let speed = if travel.length() > 120.0 { Vec2::ZERO } else { travel / dt };
            let struck = strike(animator.asked().0);
            let motion = &mut field.motion;
            motion.seconds = (motion.seconds + dt) % 3600.0;
            motion.speed += (speed - motion.speed) * (1.0 - (-8.0 * dt).exp());
            let rate = if struck.is_some() { STRIKE_RATE } else { SETTLE_RATE };
            let follow = 1.0 - (-rate * dt).exp();
            motion.drive += (f32::from(u8::from(struck.is_some())) - motion.drive) * follow;
            motion.toward += (struck.unwrap_or(Vec2::ZERO) - motion.toward) * follow;
        }
        field.last_at = Some(here);
        let placed: HashSet<_> = layers.iter().flat_map(|layers| &layers.0).map(|layer| rooms.of(*layer)).collect();
        if placed.len() == 1 && placed.contains(&rooms.of(body)) {
            continue;
        }
        commands.entity(body).try_remove::<FieldLayers>();
        for front in [false, true] {
            commands.spawn_session_scoped(
                super::overlay_scope_of(session, room),
                (
                    Name::new(if front { "Power field (front)" } else { "Power field (behind)" }),
                    FoldedMesh { composite: Composite::Blend, ..Default::default() },
                    Transform::default(),
                    Visibility::Hidden,
                    BodySurfaceOverlay::for_body(body),
                    FieldLayer { body, front },
                ),
            );
        }
    }
}

#[allow(clippy::type_complexity)]
fn draw_fields(
    tuning: Option<Res<crate::tuning::AmbitionTuning>>,
    quality: Option<Res<ResolvedVisualQuality>>,
    world: LiveRoomOf<RoomGeometry>,
    rooms: LiveRooms,
    features: Option<Res<FeatureViewIndex>>,
    frames: Option<Res<ActorAnimIndex>>,
    bodies: Query<
        (Entity, &PowerField, &FieldLayers, BodyFrameGeometry, Option<&Visibility>,
            Option<&FeatureVisual>, Option<&PassageLookView>),
        Without<FieldLayer>,
    >,
    mut layers: Query<(&FieldLayer, &mut FoldedMesh, &mut Visibility)>,
) {
    let Some(tuning) = tuning else { return };
    let detail = Detail::of(quality.as_deref());
    for (body, field, drawn, geometry, shown, feature, passage) in &bodies {
        let room = rooms.of(body);
        let alpha = field.level * passage_alpha(passage, feature, room, frames.as_deref());
        let hidden = shown == Some(&Visibility::Hidden) || alpha <= 0.0;
        let meshes = (!hidden).then(|| {
            let look = tuning.0.power_fields.get(&field.target)?;
            let (middle, height) = geometry.standing_body()?;
            let origin = world_to_bevy(&world.of(body)?.0, Vec2::ZERO, 0.0).truncate();
            let place = *geometry.transform;
            let height_drawn = height * place.scale.y.abs();
            let facing = if geometry.mirrors_x() { -1.0 } else { 1.0 };
            let turned = place.rotation.inverse() * field.motion.speed.extend(0.0);
            let motion = Motion {
                toward: field.motion.toward * Vec2::new(facing, 1.0),
                lean: (-turned.truncate() * LEAN_SECONDS / height_drawn.max(1.0)).clamp_length_max(MOST_LEAN),
                ..field.motion
            };
            let feet = middle - Vec2::Y * height * 0.5;
            let to_world = |p: Vec2| {
                let at = place.transform_point((feet + p * height).extend(0.0)).truncate() - origin;
                Vec2::new(at.x, -at.y)
            };
            let mut layers = shape::lay_out(look, &motion, alpha, &detail);
            for layer in &mut layers {
                for at in &mut layer.positions {
                    *at = to_world(*at);
                }
            }
            Some((layers, to_world(Vec2::new(0.0, 0.5)), place.translation.z))
        }).flatten();
        // A feature's visual is not its body; a player's is.
        let carrier = match feature {
            Some(feature) => features.as_ref().and_then(|index| index.source_in(&feature.id, room)),
            None => Some(body),
        };
        let source = carrier.map_or_else(PartSource::default, PartSource::Body);
        let (mut layout, root, z) = meshes.unwrap_or_default();
        for layer in &drawn.0 {
            let Ok((layer, mut mesh, mut visibility)) = layers.get_mut(*layer) else { continue };
            let tris: Tris = std::mem::take(&mut layout[usize::from(layer.front)]);
            visibility.set_if_neq(if tris.is_empty() { Visibility::Hidden } else { Visibility::Visible });
            if !tris.is_empty() {
                *mesh = FoldedMesh {
                    tris, root, source, composite: Composite::Blend,
                    z: z + if layer.front { IN_FRONT } else { BEHIND },
                };
            }
        }
    }
}
