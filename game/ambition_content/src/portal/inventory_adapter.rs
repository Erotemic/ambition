//! Ambition's portal gun is an ordinary held item (`portal_gun`): it lies in
//! the world as a `GroundItem`, a body takes it up and puts it down like any
//! other item, the menu equips and stows it like any other, and the held-item
//! renderer draws it. This adapter is the one place that knows the gun opens
//! portals: whatever holds it is a [`PortalGenerator`], and so is a gun lying
//! in the world, so its pair's portals stay open while it is on the floor.
//!
//! The portal sword is another: it opens its ends by cutting (`cut_adapter`),
//! so its Attack is a slash and not a shot.

use bevy::prelude::*;

use ambition_combat::held_items::HeldItem;
use ambition_held_items::GroundItem;
use ambition_portal2d::{OwnedPortalPair, PortalGenerator, PortalOpens};

/// The held items that open portals.
pub const PORTAL_GENERATOR_ITEMS: &[(&str, PortalOpens)] =
    &[("portal_gun", PortalOpens::ByShot), ("portal_sword", PortalOpens::ByCut)];

/// How the held item `id` opens portals; `None` for one that opens none.
pub fn opens_portals(id: &str) -> Option<PortalOpens> {
    PORTAL_GENERATOR_ITEMS.iter().find(|(item, _)| *item == id).map(|(_, opens)| *opens)
}

/// A body holding a portal-opening item is a [`PortalGenerator`], and one that
/// holds none is not; a portal-opening item lying in the world is one too.
/// (sim)
///
/// Every tick, not on change: a hand emptied by a removal satisfies no
/// `Changed` filter. A body takes up the pair it last held
/// ([`OwnedPortalPair`]), 0 if it never held one, and keeps that pair after
/// the item leaves its hand.
#[allow(clippy::type_complexity)]
pub fn reconcile_portal_generators(
    mut commands: Commands,
    mut bodies: Query<
        (
            Entity,
            Option<&HeldItem>,
            Option<&mut PortalGenerator>,
            Option<&OwnedPortalPair>,
            Option<&ambition_platformer2d_core::BodyKinematics>,
        ),
        (Or<(With<HeldItem>, With<PortalGenerator>)>, Without<GroundItem>),
    >,
    items: Query<(Entity, &GroundItem), Without<PortalGenerator>>,
    mut sfx: ambition_sfx::SfxWriter,
) {
    for (body, held, generator, owned, kin) in &mut bodies {
        let opens = held.and_then(|held| opens_portals(held.id()));
        let generating = generator.is_some();
        if let (Some(opens), Some(mut generator)) = (opens, generator) {
            if generator.opens != opens {
                generator.opens = opens;
            }
        }
        if let Some(opens) = opens.filter(|_| !generating) {
            let pair = owned.map_or(0, |owned| owned.0);
            commands
                .entity(body)
                .insert((PortalGenerator { opens, ..PortalGenerator::for_pair(pair) }, OwnedPortalPair(pair)));
            // A rising charge-up as the device wakes in the hand.
            if let Some(kin) = kin {
                sfx.write(ambition_sfx::SfxMessage::Play {
                    id: ambition_sfx::ids::PORTAL_POWERUP,
                    emitter: kin.pos.into(),
                });
            }
        } else if opens.is_none() && generating {
            commands.entity(body).remove::<PortalGenerator>();
        }
    }
    for (item, ground) in &items {
        if let Some(opens) = opens_portals(ground.spec.id.as_str()) {
            commands.entity(item).insert(PortalGenerator { opens, ..PortalGenerator::default() });
        }
    }
}

#[cfg(test)]
mod tests;
