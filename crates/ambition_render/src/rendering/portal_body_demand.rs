//! Request composed pictures for bodies near a paired opening.

use ambition_portal2d_presentation::{
    PlacedPortal, PortalBodyView, PortalCarrySelection, PortalFrames, PortalTransitView,
};
use ambition_sprite_sheet::character::{CharacterAnimator, rigged::ComposedBodyDemand};
use bevy::prelude::*;

use super::actors::rigged::{LimbTwin, RiggedPresentedBy};

/// Prepare the picture before a body reaches the opening. Keep the picture
/// for the full transit, including a limb that carries its host's picture.
pub fn declare_portal_body_demand(
    frames: PortalFrames,
    portals: Query<(Entity, &PlacedPortal)>,
    selection: Option<Res<PortalCarrySelection>>,
    bodies: Query<
        (
            Entity,
            &Transform,
            &CharacterAnimator,
            Option<&PortalBodyView>,
            Has<PortalTransitView>,
            Option<&LimbTwin>,
        ),
        (With<RiggedPresentedBy>, Without<ChildOf>),
    >,
    mut demand: ResMut<ComposedBodyDemand>,
) {
    if selection.is_some_and(|selection| !selection.enabled) {
        return;
    }
    let by_room = frames.portals_by_room(portals.iter());
    for (entity, transform, animator, body, in_transit, limb_twin) in &bodies {
        // The parts over the limbs are drawn uncut, in no pair.
        if limb_twin.is_some_and(LimbTwin::is_over) {
            continue;
        }
        let Some(placement) = frames.of(entity) else {
            continue;
        };
        let room_portals = by_room.in_room(Some(placement.room));
        let center = ambition_platformer2d_core::config::bevy_size_to_world(
            placement.frame.size,
            transform.translation.truncate(),
        );
        let art_reach = animator.render_basis.map_or(0.0, |basis| basis.render_size.length())
            * transform.scale.truncate().abs().max_element();
        if room_portals.iter().any(|portal| {
            if !room_portals
                .iter()
                .any(|other| other.channel == portal.channel.partner())
            {
                return false;
            }
            // ⛔ A limb twin is placed on its host, and its limb can be far
            // from there: only the limb's own body says what it is near. Each
            // twin is a picture the size of its host, and a giant has one for
            // each limb, so a twin that is near nothing must ask for none.
            in_transit
                || (limb_twin.is_none() && near_opening(portal, center, art_reach))
                || body.is_some_and(|body| near_opening(portal, body.pos, body.size.length() * 0.5))
        }) {
            demand.declare(entity);
        }
    }
}

fn near_opening(portal: &PlacedPortal, center: Vec2, reach: f32) -> bool {
    let mouth = portal.opening_face();
    let along = Vec2::new(-mouth.normal.y, mouth.normal.x);
    let from_mouth = center - mouth.center;
    let closest = along
        * from_mouth
            .dot(along)
            .clamp(-mouth.half_along, mouth.half_along);
    // The extra opening width gives the capture time to prepare during approach.
    let prepare_reach = reach + 2.0 * mouth.half_along + mouth.half_out;
    (from_mouth - closest).length_squared() <= prepare_reach * prepare_reach
}
