//! The same crossing and recovery facts select the body and portrait look.

use crate::tuning::AmbitionTuning;
use ambition_persistence::save::AmbitionGameSave;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_render::rendering::actors::rigged::UpperBodyLean;
use ambition_render::rendering::{
    CharacterAnimation, FeatureVisual, SpriteVisualSync, WorldSpriteRaster,
};
use ambition_sim_view::{ActorAnimIndex, ActorRenderIndex};
use ambition_sprite_sheet::character::{CharacterAnim, CharacterAnimator};
use bevy::prelude::*;

pub(super) fn unwell(
    tuning: &AmbitionTuning,
    save: Option<&AmbitionGameSave>,
    character: &str,
) -> bool {
    let Some(recovery) = tuning
        .0
        .gate_sickness
        .get(character)
        .and_then(|row| row.recovery.as_ref())
    else {
        return false;
    };
    save.is_some_and(|save| {
        save.data().flag(&recovery.arrival)
            && !recovery.ends_on.iter().any(|flag| save.data().flag(flag))
    })
}

pub(super) fn pallor(color: Color) -> Color {
    let mut tint = color.to_srgba();
    tint.red *= 0.82;
    tint.blue *= 0.87;
    tint.into()
}

pub(super) fn install(app: &mut App) {
    app.add_systems(
        Update,
        show.after(CharacterAnimation)
            .in_set(SpriteVisualSync)
            .in_set(ambition_sprite_sheet::character::rigged::ComposedBodyDemandSet),
    );
}

/// One heavy step per stride. A seated traveler bends forward at the same joint.
fn slump(animator: &CharacterAnimator, requested: CharacterAnim) -> Option<f32> {
    let count = animator
        .spec
        .frame_count_at(animator.authored_slot())
        .max(1);
    let phase =
        std::f32::consts::TAU * (animator.frame as f32 + animator.frame_phase()) / count as f32;
    let degrees = match (requested, animator.authored_row_name()) {
        (CharacterAnim::Walk | CharacterAnim::Run, Some("walk" | "run") | None) => {
            15.0 + 7.0 * phase.sin() + 2.0 * (phase * 2.0).sin()
        }
        (CharacterAnim::Idle, Some("crouch")) => 8.0 + 2.0 * phase.sin(),
        (CharacterAnim::Idle, Some("idle" | "idle_side" | "idle_front") | None) => {
            14.0 + 2.0 * phase.sin()
        }
        (CharacterAnim::Idle | CharacterAnim::SitIdle, Some("sit" | "sit_idle")) => {
            19.0 + 2.0 * phase.sin()
        }
        _ => return None,
    };
    Some(degrees.to_radians())
}

#[derive(Component)]
struct Recovering;

fn show(
    mut commands: Commands,
    tuning: Res<AmbitionTuning>,
    save: Option<Res<AmbitionGameSave>>,
    actors: Option<Res<ActorRenderIndex>>,
    animations: Option<Res<ActorAnimIndex>>,
    rooms: LiveRooms,
    mut visuals: Query<(
        Entity,
        &FeatureVisual,
        WorldSpriteRaster,
        &CharacterAnimator,
        Option<&mut UpperBodyLean>,
        Has<Recovering>,
    )>,
) {
    let (Some(actors), Some(animations)) = (actors, animations) else {
        return;
    };
    for (entity, visual, mut raster, animator, lean, recovering) in &mut visuals {
        if lean.is_some() && !recovering {
            continue;
        }
        let room = rooms.of(entity);
        let ill = actors
            .get_in(&visual.id, room)
            .and_then(|actor| actor.sprite_character_id.as_deref())
            .is_some_and(|id| unwell(&tuning, save.as_deref(), id));
        let angle = if ill {
            raster.tint(pallor);
            animations
                .get_in(&visual.id, room)
                .and_then(|pose| slump(animator, pose.anim).map(|angle| angle * pose.facing))
        } else {
            None
        };
        match (lean, angle) {
            (Some(mut old), Some(angle)) => {
                old.set_if_neq(UpperBodyLean(angle));
            }
            (None, Some(angle)) => {
                commands
                    .entity(entity)
                    .try_insert((Recovering, UpperBodyLean(angle)));
            }
            (Some(_), None) => {
                commands
                    .entity(entity)
                    .try_remove::<(Recovering, UpperBodyLean)>();
            }
            (None, None) => {}
        }
    }
}
