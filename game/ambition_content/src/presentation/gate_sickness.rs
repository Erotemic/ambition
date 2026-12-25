//! The same crossing and recovery facts select the body and portrait look.

use ambition_persistence::save::AmbitionGameSave;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_render::rendering::{CharacterAnimation, FeatureVisual, SpriteVisualSync, WorldSpriteRaster};
use ambition_sim_view::{ActorAnimIndex, ActorRenderIndex};
use ambition_sprite_sheet::character::CharacterAnimator;
use bevy::prelude::*;

pub(super) fn unwell(save: Option<&AmbitionGameSave>, character: &str) -> bool {
    let (arrival, recovery) = match character {
        "npc_alice" => ("intro_alice_at_station", &["frontier_inn_alice_met"][..]),
        // He is well when he gets up, with or without a talk.
        "npc_bob" => ("intro_bob_at_station", &["frontier_inn_bob_met", "west_bob_got_up"][..]),
        _ => return false,
    };
    save.is_some_and(|save| save.data().flag(arrival) && !recovery.iter().any(|flag| save.data().flag(flag)))
}

pub(super) fn pallor(color: Color) -> Color {
    let mut tint = color.to_srgba();
    tint.red *= 0.82;
    tint.blue *= 0.87;
    tint.into()
}

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, show.after(CharacterAnimation).in_set(SpriteVisualSync)
        .in_set(ambition_sprite_sheet::character::rigged::ComposedBodyDemandSet));
}

fn show(
    save: Option<Res<AmbitionGameSave>>,
    actors: Option<Res<ActorRenderIndex>>,
    animations: Option<Res<ActorAnimIndex>>,
    rooms: LiveRooms,
    mut visuals: Query<(Entity, &FeatureVisual, WorldSpriteRaster), With<CharacterAnimator>>,
) {
    let (Some(save), Some(actors), Some(animations)) = (save, actors, animations) else { return };
    if !save.data().flag("intro_departed") { return; }
    for (entity, visual, mut raster) in &mut visuals {
        let room = rooms.of(entity);
        let Some(id) = actors.get_in(&visual.id, room).and_then(|actor| actor.sprite_character_id.as_deref()) else { continue };
        if unwell(Some(&save), id) && animations.get_in(&visual.id, room).is_some() {
            raster.tint(pallor);
        }
    }
}
