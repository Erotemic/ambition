//! Default portal-seam visuals: portal labels and the disorientation
//! indicator. A portal's own look is in `glow.rs`; what a pair carries is
//! drawn by `carry.rs`.
//!
//! Shots in flight are drawn by `shot_visuals.rs`.
//!
//! Every system here is read-only over the portal sim and rebuilds its transient
//! entities each frame, so visuals cannot desync from the sim.

use bevy::prelude::*;

use ambition_platformer2d_core as ae;

use ambition_portal2d::{PlacedPortal, PortalInputWarp, PortalShot};

use crate::{shot_visuals, PortalFrames};

/// Marks a sprite entity that visualizes a [`PlacedPortal`]. Rebuilt each frame from
/// the sim portals, so it never drifts.
#[derive(Component)]
pub struct PortalVisual;

/// Marks a quad that draws one piece of what a portal pair carries: the part
/// in front of the entry, or the part out of the exit ([`crate::carry`]).
#[derive(Component, Clone, Copy, Debug)]
pub struct PortalBodyPiece;

/// Marks the transient "portal disorientation" indicator above the controlled
/// body — visible exactly while held movement input is portal-warped.
#[derive(Component)]
pub struct PortalDisorientIndicator;

/// Show a small indicator over the controlled body whenever movement input is
/// portal-warped ([`PortalInputWarp`]) — so the "held left but moving right"
/// state is legible, and it disappears the instant the warp drops (on release /
/// redirect). Placeholder dot+glyph for now; a nicer effect (incl. on the
/// joystick visual) can replace it later.
///
/// Drawn for the host-tagged [`crate::PortalAffordanceBody`], so this crate
/// never names a "player".
pub fn sync_portal_disorientation_indicator(
    mut commands: Commands,
    frames: PortalFrames,
    existing: Query<Entity, With<PortalDisorientIndicator>>,
    carrier: Query<
        (Entity, &crate::PortalBodyView, Has<PortalInputWarp>),
        With<crate::PortalAffordanceBody>,
    >,
) {
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    let Ok((body, kin, warped)) = carrier.single() else {
        return;
    };
    if !warped {
        return;
    }
    let Some(placement) = frames.of(body) else {
        return;
    };
    // A little spinning-arrow glyph just above the head.
    let pos = kin.pos + Vec2::new(0.0, -(kin.size.y * 0.5 + 16.0));
    let translation = placement.frame.to_render(pos, ae::config::WORLD_Z_PLAYER + 9.0);
    commands.spawn((
        PortalDisorientIndicator,
        placement.stamp(),
        Text2d::new("\u{21BB}"), // ↻ clockwise open circle arrow
        TextFont {
            font_size: FontSize::Px(18.0),
            ..default()
        },
        TextColor(Color::srgb(0.74, 0.92, 1.0)),
        Transform::from_translation(translation),
        Name::new("Portal disorientation indicator"),
    ));
}

/// The colour-name label of each portal, and each shot in flight. Rebuilt from the sim entities each frame, and reconciled with what
/// is drawn: a visual whose source wants the same look in the same room is
/// kept and moved, any other is despawned, and what is missing is spawned. A
/// label is a `Text2d`, and a new one is laid out again, so each placed portal
/// was laid out each frame while they were despawned and spawned every frame.
///
/// The portal's own look is its line of light (`crate::glow`), which is kept
/// from frame to frame because it has effects that take time.
pub fn sync_portal_visuals(
    mut commands: Commands,
    frames: PortalFrames,
    mut visuals: Query<(Entity, &shot_visuals::PortalVisualDrawn, &mut Transform), With<PortalVisual>>,
    portals: Query<(Entity, &PlacedPortal)>,
    projectiles: Query<(Entity, &PortalShot)>,
    presented_time: Option<Res<crate::PortalPresentedTime>>,
    debug: Option<Res<crate::PortalDebugOverlay>>,
    palette: crate::colors::PortalPalette,
) {
    use shot_visuals::{PortalVisualDrawn, PortalVisualLook};
    let mut wanted: Vec<(PortalVisualDrawn, Transform)> = Vec::new();
    shot_visuals::want_portal_shot_visuals(&frames, &projectiles, &palette, &mut wanted);
    // Each portal in its own live room's frame, at the time bodies are drawn.
    for (source, portal) in crate::presented_portals(portals.iter(), presented_time.as_deref()) {
        let portal = &portal;
        if portal.opening.is_some() { continue; }
        // A generated channel has a number for a name (`c128`), which tells a
        // player nothing: it is drawn in the debug view only.
        let numbered = matches!(
            portal.channel,
            ambition_portal2d::PortalChannel::Authored(ambition_portal2d::PortalChannelColor::Indexed(_))
        );
        if numbered && !debug.as_ref().is_some_and(|debug| debug.enabled) { continue; }
        let Some(placement) = frames.of(source) else {
            continue;
        };
        // A small color-name label just out in front of the face, so portals can
        // be referred to precisely (each linked pair is a distinct complementary
        // color: purple↔yellow, teal↔red, …). The color name IS the identifier.
        let n = portal.normal.normalize_or_zero();
        let label_pos = portal.pos + n * 24.0;
        let label_translation = placement.frame.to_render(label_pos, crate::PORTAL_FRAME_Z + crate::PORTAL_LABEL_STEP);
        wanted.push((
            PortalVisualDrawn { source, room: placement.room, look: PortalVisualLook::Label(portal.channel), core: palette.of(placement.room).display(portal.channel).1 },
            Transform::from_translation(label_translation),
        ));
    }
    let mut taken = vec![false; wanted.len()];
    for (entity, drawn, mut transform) in &mut visuals {
        let kept = (0..wanted.len()).find(|&at| !taken[at] && wanted[at].0 == *drawn);
        match kept {
            Some(at) => {
                taken[at] = true;
                transform.set_if_neq(wanted[at].1);
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for ((drawn, transform), taken) in wanted.into_iter().zip(taken) {
        if taken {
            continue;
        }
        match drawn.look {
            PortalVisualLook::Label(channel) => {
                commands.spawn((
                    PortalVisual,
                    drawn,
                    Text2d::new(channel.name()),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(drawn.core),
                    transform,
                    ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance(drawn.room),
                    Name::new("Portal label"),
                ));
            }
            PortalVisualLook::Shot(_) => shot_visuals::spawn_shot_visual(&mut commands, drawn, transform),
        }
    }
}

#[cfg(test)]
mod tests;
