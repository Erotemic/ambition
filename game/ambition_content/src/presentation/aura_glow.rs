//! The Aura form's persistent look (story mechanics SM12, R1): while a
//! player's body wears the `aura` row, a warm light stands behind it and
//! breathes. It is an [`ActorGlow`]: light, never dark, drawn as a plain
//! tinted sprite at the low tiers, so it reads with shaders off, and it is
//! presentation only. While the aura is worn it takes the place of the
//! route's player highlight; when the aura comes off, the highlight returns.

use bevy::prelude::*;

use ambition_characters::equipment::WornEquipment;
use ambition_platformer2d_shared_tangle::gameplay_presentation::{ActorGlow, GlowLayer, GlowPulse};
use ambition_platformer2d_shared_tangle::lifecycle::PlayerVisual;

/// The worn row of the Aura item.
pub const AURA_ROW: &str = "aura";

/// The light of the Aura form: gold, wide, behind the body, breathing.
pub fn aura_glow() -> ActorGlow {
    ActorGlow {
        color: [1.0, 0.82, 0.32],
        layer: GlowLayer::Behind,
        offset: [0.0, 0.1],
        pulse: Some(GlowPulse { period_ticks: 90, depth: 0.35 }),
        ..ActorGlow::soft(1.25, 0.22)
    }
}

/// This crate put the glow on the body; it takes it off again.
#[derive(Component)]
struct AuraGlowGrant;

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, show_the_aura);
}

fn show_the_aura(
    mut commands: Commands,
    bodies: Query<(Entity, Option<&WornEquipment>, Has<AuraGlowGrant>), With<PlayerVisual>>,
) {
    for (body, worn, shown) in &bodies {
        let wears = worn.is_some_and(|worn| worn.wears(AURA_ROW));
        if wears && !shown {
            commands
                .entity(body)
                .try_remove::<ambition_render::rendering::actor_glow::PlayerGlowGrant>()
                .try_insert((aura_glow(), AuraGlowGrant));
        } else if !wears && shown {
            commands.entity(body).try_remove::<(ActorGlow, AuraGlowGrant)>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_aura_comes_and_goes_with_its_row() {
        let mut app = App::new();
        install(&mut app);
        let mut worn = WornEquipment::default();
        worn.equip(ambition_characters::equipment::EquipmentRow { id: AURA_ROW.into(), ..Default::default() });
        let body = app.world_mut().spawn((PlayerVisual, worn)).id();
        app.update();
        assert_eq!(app.world().get::<ActorGlow>(body), Some(&aura_glow()), "the worn aura glows");
        app.world_mut().entity_mut(body).insert(WornEquipment::default());
        app.update();
        assert!(app.world().get::<ActorGlow>(body).is_none(), "off with its row");
    }
}
