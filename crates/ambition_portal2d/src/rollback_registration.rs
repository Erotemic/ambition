//! Rollback declaration owned by `ambition_portal2d`.
//!
//! Portal simulation and portal generators register separately, like their
//! plugins, so portal-only users do not get generator state.
//! [`register_rollback_state`] registers both.
//!
//! The host supplies the backend through [`RollbackRegistrar`]. This module has
//! no `bevy_ggrs` dependency and no host/composition logic.

use ambition_platformer2d_core::snapshot::RollbackRegistrar;

const OWNER: &str = env!("CARGO_PKG_NAME");

/// One number for each channel: a gun end by its slot, an authored channel
/// above them.
fn look_probe(channel: crate::PortalChannel) -> u64 {
    use crate::{PortalChannel, PortalChannelColor as C};
    match channel {
        PortalChannel::Gun(gun) => u64::from(gun.slot),
        PortalChannel::Authored(color) => {
            0x100
                + match color {
                    C::Purple => 0,
                    C::Yellow => 1,
                    C::Teal => 2,
                    C::Red => 3,
                    C::Green => 4,
                    C::Magenta => 5,
                    C::Cyan => 6,
                    C::Rose => 7,
                    C::Indexed(index) => 0x100 + u64::from(index),
                }
        }
    }
}

/// Register reusable portal topology/transit/shot state, with no generator
/// custody or control vocabulary.
pub fn register_portal_rollback_state<R>(registrar: &mut R)
where
    R: RollbackRegistrar,
{
    registrar.require_rollback::<crate::PlacedPortal>(OWNER, "entity:placed_portal");
    registrar.rollback_resource_clone::<crate::PortalFrameHistory>(
        OWNER,
        "resource.portal_frame_history",
    );
    registrar.rollback_resource_clone::<crate::PortalFramesInRooms>(
        OWNER,
        "resource.portal_frames_in_rooms",
    );
    registrar.rollback_component_clone::<crate::PortalTransit>(OWNER, "portal.transit");
    registrar.declare_rollback_derived_component::<ambition_platformer2d_core::CrossedTravel>(
        OWNER,
        "portal.crossed_travel",
        "the tick's travel up to a root crossing, cleared and rewritten by every tick's transit before any contact reads it",
    );
    // Whether a body is on the back of a pair decides whether the pair may
    // take it, so a rewind restores it with the body.
    registrar.rollback_component_clone_probed::<crate::PortalBackside>(OWNER, "portal.backside", |back| {
        look_probe(back.channel)
    });
    registrar.rollback_component_clone::<crate::PlacedPortal>(OWNER, "portal.placed");
    use ambition_platformer2d_shared_tangle::markers::CastFramingInterest;
    registrar.rollback_component_clone_entity_ref::<CastFramingInterest>(OWNER, "portal.framing_interest", |region| region.owner);
    registrar.rollback_map_entities::<CastFramingInterest>(OWNER, "map.portal.framing_interest");
    // A portal's link and its look are part of the portal: a rewind across a
    // pair's close re-creates its ends, and an end with no link pairs with
    // nothing.
    // The probes read the values, so the exit oracle sees a link or a look
    // that a rewind restored wrong, not only one that it lost.
    registrar.rollback_component_clone_probed::<crate::PortalLink>(OWNER, "portal.link", |link| link.0);
    registrar.rollback_component_clone_probed::<crate::PortalLook>(OWNER, "portal.look", |look| look_probe(look.0));
    // A connection's convention was resolved when it was established (from
    // the gravity then), so it cannot be derived again: a rewind restores it,
    // and its partner, with the end. The policy is spawn-time state of an end
    // a rewind may re-create.
    registrar.rollback_component_clone_entity_ref::<crate::PortalConnection>(
        OWNER,
        "portal.connection",
        |connection| connection.partner,
    );
    registrar.rollback_map_entities::<crate::PortalConnection>(OWNER, "map.portal.connection");
    registrar.rollback_component_clone_probed::<crate::PortalConventionPolicy>(
        OWNER,
        "portal.convention_policy",
        |policy| match policy {
            crate::PortalConventionPolicy::Rotation => 0,
            crate::PortalConventionPolicy::Reflection => 1,
            crate::PortalConventionPolicy::Automatic => 2,
        },
    );
    // The pairs a module holds, and on each end the body that holds it: a
    // rewind that lost them would spawn the pair again on the replay.
    registrar
        .rollback_component_cursor::<crate::extension::HeldPortalPairs>(OWNER, "portal.held_pairs")
        .rollback_map_entities::<crate::extension::HeldPortalPairs>(OWNER, "map.portal.held_pairs");
    registrar.rollback_component_clone_entity_ref::<crate::extension::HeldPortalOf>(
        OWNER,
        "portal.held_portal_of",
        |of| of.0,
    );
    registrar.rollback_map_entities::<crate::extension::HeldPortalOf>(OWNER, "map.portal.held_portal_of");
    registrar.declare_rollback_derived_component::<crate::extension::HeldLightLines>(
        OWNER,
        "derived.portal.held_light_lines",
        "written again each tick from the module's rollback record; presentation reads it",
    );
    registrar.rollback_component_clone_probed::<crate::PortalTransitCooldown>(
        OWNER,
        "portal.transit_cooldown",
        |cooldown| cooldown.remaining.to_bits() as u64,
    );
    registrar.rollback_component_clone::<crate::PortalEmission>(OWNER, "portal.emission");
    // A crossing inserts it and a released hold removes it, so a rollback
    // across either edge must restore it with the body. The probe is the held
    // direction the warp compares live input against.
    registrar.rollback_component_clone_probed::<crate::PortalInputWarp>(
        OWNER,
        "portal.input_warp",
        |warp| (u64::from(warp.anchor.x.to_bits()) << 32) | u64::from(warp.anchor.y.to_bits()),
    );
    // A shot is a generic portal opener (any emitter of `PortalFireIntent`).
    //
    // The codec and the anchor are separate. `rollback_component_clone` says
    // what to save if the entity is in the rollback set; `require_rollback`
    // puts it there. A shot is spawned mid-match and decides where a portal
    // opens, so it must be an anchor, or a mispredicted shot could survive a
    // rollback.
    registrar.require_rollback::<crate::PortalShot>(OWNER, "entity:portal_shot");
    registrar.rollback_component_clone::<crate::PortalShot>(OWNER, "portal.shot");
    registrar.declare_rollback_derived_resource::<crate::PortalCarves>(
        OWNER,
        "derived.portal_carves",
        "rebuilt from placed portals and transit occupancy each frame",
    );
    registrar.declare_rollback_derived_resource::<
        ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry,
    >(
        OWNER,
        "derived.portal_passages",
        "rebuilt from placed portals and transit occupancy each frame",
    );
    registrar.declare_rollback_derived_resource::<crate::AdmittedPortals>(
        OWNER,
        "derived.admitted_portals",
        "the placed portals as body integration admitted them; republished each tick before bodies step (portal M1b)",
    );
    registrar.declare_rollback_derived_resource::<crate::PortalHostDepthsByRoom>(
        OWNER,
        "derived.portal_host_depths",
        "republished from the authoritative collision world each frame",
    );
    registrar.clear_message_on_rollback::<crate::ClearPortals>(OWNER, "message.clear_portals");
    registrar.clear_message_on_rollback::<crate::PortalBodyEntered>(
        OWNER,
        "message.portal_body_entered",
    );
    registrar
        .clear_message_on_rollback::<crate::PortalFireIntent>(OWNER, "message.portal_fire_intent");
    registrar
        .clear_message_on_rollback::<crate::PortalShotFired>(OWNER, "message.portal_shot_fired");
    registrar.clear_message_on_rollback::<crate::BodyTeleported>(OWNER, "message.body_teleported");
    registrar.clear_message_on_rollback::<crate::PortalBodyTransited>(
        OWNER,
        "message.portal_body_transited",
    );
}

/// Register state owned by portal generators.
pub fn register_portal_generator_rollback_state<R>(registrar: &mut R)
where
    R: RollbackRegistrar,
{
    registrar.rollback_component_clone::<crate::PortalGenerator>(OWNER, "portal.generator");
    // The owned pair outlives the generator, so it is rollback state too.
    // Probed, so the checksum sees the pair value and not only presence. The
    // projection is the `u8` itself.
    registrar.rollback_component_clone_probed::<crate::OwnedPortalPair>(
        OWNER,
        "portal.owned_pair",
        |pair| u64::from(pair.0),
    );
    registrar.clear_message_on_rollback::<crate::FirePortalGenerator>(OWNER, "message.fire_portal_generator");
    registrar
        .clear_message_on_rollback::<crate::TogglePortalGenerator>(OWNER, "message.toggle_portal_generator");
    registrar
        .clear_message_on_rollback::<crate::PortalGeneratorToggled>(OWNER, "message.portal_generator_toggled");
    registrar.clear_message_on_rollback::<crate::TogglePortalGeneratorsActive>(
        OWNER,
        "message.toggle_portal_generators_active",
    );
}

/// Full portal registration, including generators. Portal-only compositions call
/// [`register_portal_rollback_state`].
pub fn register_rollback_state<R>(registrar: &mut R)
where
    R: RollbackRegistrar,
{
    register_portal_rollback_state(registrar);
    register_portal_generator_rollback_state(registrar);
}
