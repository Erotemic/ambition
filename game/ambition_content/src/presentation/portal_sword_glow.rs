//! The light behind a body that holds the portal sword (story mechanics
//! SM14): an [`ActorGlow`] in the colour of the portal end its next cut
//! opens. Presentation only. While it is shown it takes the place of the
//! route's player highlight, which returns after it.

use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::gameplay_presentation::{ActorGlow, GlowLayer};
use ambition_platformer2d_shared_tangle::lifecycle::PlayerVisual;
use ambition_portal2d::{PortalGenerator, PortalGunColor, PortalOpens};

/// The light of a body that cuts portals: the colour of the end it opens next.
pub fn portal_sword_glow(end: PortalGunColor) -> ActorGlow {
    let color = end.channel().display().0.to_srgba();
    ActorGlow {
        color: [color.red, color.green, color.blue],
        layer: GlowLayer::Behind,
        ..ActorGlow::soft(0.85, 0.3)
    }
}

/// This module put the glow on the body; it takes it off again.
#[derive(Component)]
struct PortalSwordGlowGrant;

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, show_the_next_end);
}

#[allow(clippy::type_complexity)]
fn show_the_next_end(
    mut commands: Commands,
    bodies: Query<
        (Entity, Option<&PortalGenerator>, Option<&ActorGlow>, Has<PortalSwordGlowGrant>),
        With<PlayerVisual>,
    >,
) {
    for (body, generator, shown, granted) in &bodies {
        let wanted = generator
            .filter(|generator| generator.opens == PortalOpens::ByCut)
            .map(|generator| portal_sword_glow(generator.next_color));
        match wanted {
            Some(glow) if !granted || shown != Some(&glow) => {
                commands
                    .entity(body)
                    .try_remove::<ambition_render::rendering::actor_glow::PlayerGlowGrant>()
                    .try_insert((glow, PortalSwordGlowGrant));
            }
            None if granted => {
                commands.entity(body).try_remove::<(ActorGlow, PortalSwordGlowGrant)>();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cutting_body_glows_in_the_colour_of_its_next_end() {
        let mut app = App::new();
        install(&mut app);
        let cutting = PortalGenerator { opens: PortalOpens::ByCut, ..PortalGenerator::default() };
        let body = app.world_mut().spawn((PlayerVisual, cutting)).id();
        app.update();
        assert_eq!(app.world().get::<ActorGlow>(body), Some(&portal_sword_glow(PortalGunColor::BLUE)));
        app.world_mut().get_mut::<PortalGenerator>(body).unwrap().next_color = PortalGunColor::ORANGE;
        app.update();
        assert_eq!(app.world().get::<ActorGlow>(body), Some(&portal_sword_glow(PortalGunColor::ORANGE)));
        app.world_mut().get_mut::<PortalGenerator>(body).unwrap().opens = PortalOpens::ByShot;
        app.update();
        assert!(app.world().get::<ActorGlow>(body).is_none(), "a gun's art shows its end itself");
    }
}
