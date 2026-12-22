//! The light a worn row stands behind a player's body: an [`ActorGlow`],
//! light and never dark, drawn as a plain tinted sprite at the low tiers, so
//! it reads with shaders off. It is presentation only. While one is shown it
//! takes the place of the route's player highlight, which returns after it.
//!
//! * The `aura` row (story mechanics SM12, R1): a warm gold light, breathing.
//! * The Portal Edge (SM14): a small light in the colour of the portal end
//!   the next cut opens. The Aura's light takes its place.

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

/// The light of a body that cuts portals: the colour of the end it opens next.
#[cfg(feature = "portal")]
pub fn portal_edge_glow(end: ambition_portal2d::PortalGunColor) -> ActorGlow {
    let color = end.channel().display().0.to_srgba();
    ActorGlow {
        color: [color.red, color.green, color.blue],
        layer: GlowLayer::Behind,
        ..ActorGlow::soft(0.85, 0.3)
    }
}

/// This crate put the glow on the body; it takes it off again.
#[derive(Component)]
struct WornGlowGrant;

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, show_worn_lights);
}

#[cfg(feature = "portal")]
type Generator = ambition_portal2d::PortalGenerator;
#[cfg(not(feature = "portal"))]
type Generator = PlayerVisual;

#[cfg(feature = "portal")]
fn cutting_glow(generator: Option<&Generator>) -> Option<ActorGlow> {
    generator
        .filter(|generator| generator.opens == ambition_portal2d::PortalOpens::ByCut)
        .map(|generator| portal_edge_glow(generator.next_color))
}
#[cfg(not(feature = "portal"))]
fn cutting_glow(_: Option<&Generator>) -> Option<ActorGlow> {
    None
}

#[allow(clippy::type_complexity)]
fn show_worn_lights(
    mut commands: Commands,
    bodies: Query<
        (Entity, Option<&WornEquipment>, Option<&Generator>, Option<&ActorGlow>, Has<WornGlowGrant>),
        With<PlayerVisual>,
    >,
) {
    for (body, worn, generator, shown, granted) in &bodies {
        let wanted = if worn.is_some_and(|worn| worn.wears(AURA_ROW)) {
            Some(aura_glow())
        } else {
            cutting_glow(generator)
        };
        match wanted {
            Some(glow) if !granted || shown != Some(&glow) => {
                commands
                    .entity(body)
                    .try_remove::<ambition_render::rendering::actor_glow::PlayerGlowGrant>()
                    .try_insert((glow, WornGlowGrant));
            }
            None if granted => {
                commands.entity(body).try_remove::<(ActorGlow, WornGlowGrant)>();
            }
            _ => {}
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

    #[cfg(feature = "portal")]
    #[test]
    fn a_cutting_body_glows_in_the_colour_of_its_next_end() {
        use ambition_portal2d::{PortalGenerator, PortalGunColor, PortalOpens};
        let mut app = App::new();
        install(&mut app);
        let cutting = PortalGenerator { opens: PortalOpens::ByCut, ..PortalGenerator::default() };
        let body = app.world_mut().spawn((PlayerVisual, cutting)).id();
        app.update();
        assert_eq!(app.world().get::<ActorGlow>(body), Some(&portal_edge_glow(PortalGunColor::BLUE)));
        app.world_mut().get_mut::<PortalGenerator>(body).unwrap().next_color = PortalGunColor::ORANGE;
        app.update();
        assert_eq!(app.world().get::<ActorGlow>(body), Some(&portal_edge_glow(PortalGunColor::ORANGE)));
        app.world_mut().get_mut::<PortalGenerator>(body).unwrap().opens = PortalOpens::ByShot;
        app.update();
        assert!(app.world().get::<ActorGlow>(body).is_none(), "a gun's art shows its end itself");
    }
}
