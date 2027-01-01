//! Reusable, content-free portal mechanic.
//!
//! Owns portal topology, placement, transit math, carves, lifecycle, events,
//! and schedule labels. Hosts provide input/inventory bindings, collision-world
//! application, room-reset policy, rendering/audio/VFX, and content-specific
//! behavior through adapters around [`PortalPlugin`].
//!
//! Whatever opens portals is a [`PortalGenerator`]; the crate does not know
//! what carries one. Ambition's portal gun is an ordinary held item, and its
//! adapter gives the holder a generator.
//!
//! Every entity with [`BodyKinematics`](ambition_platformer2d_core::BodyKinematics)
//! takes the generic [`portal_transit`] path, which derives how each body takes
//! part from what it is. The crate depends only on `bevy`,
//! `ambition_platformer2d_core`, and `ambition_platformer2d_shared_tangle`, so it stays
//! deterministic and host-free.

mod color;
pub mod connection;
mod eviction;
pub mod extension;
mod generator;
mod generator_lifecycle;
mod gun_projectile;
mod lifecycle;
mod link;
mod messages;
mod observation;
mod passages;
/// Pure portal-piece geometry. Public because host overlays read it.
pub mod pieces;
mod placement;
mod plugin;
mod rooms;
mod schedule;
mod transit;
mod tuning;
mod types;
/// Pure through-portal view geometry (the view map and the view cone). Public
/// because renderers build capture cameras and cone UVs from it.
pub mod view;

pub use color::{PortalChannel, PortalChannelColor, PortalGunColor};
pub use connection::{resolve_portal_connections, PortalConnection, PortalConventionPolicy};
pub use eviction::{
    evict_straddlers_on_portal_change,
    portals_or_their_frames, retract_room_portal_frames, PortalFrameHistory,
    PortalFramesInRooms,
};
pub use generator::{
    portal_generators_active_toggle_system, portal_toggle_system, OwnedPortalPair, PortalGenerator, PortalOpens,
};
pub use generator_lifecycle::despawn_orphaned_portals;
pub use gun_projectile::{
    is_portal_placeable, open_gun_portals, portal_fire_system, step_portal_shot, GunPlacement,
    GunPortalOutcome, PortalShot, PortalShotStep, PortalShotWorld,
};
pub use lifecycle::clear_portals_on_reset;
pub use link::{
    link_hash, resolve_portal_links, PortalHistoryAdvance, PortalLink, PortalLinkResolution, LINK_CHANNEL_FIRST, UNRESOLVED_LINK_CHANNEL,
};
pub use messages::{
    ClearPortals, FirePortalGenerator, PortalBodyEntered, PortalFireIntent, PortalGeneratorToggled, PortalShotFired,
    PortalToggleOutcome, TogglePortalGenerator, TogglePortalGeneratorsActive,
};
pub use placement::{
    seat_on_surface,
    first_portal_crossing, first_portal_crossing_through, host_material_depth, measure_host_depth, portal_fits,
    held_side_travel_flips,
    raycast_through_portals, raycast_through_portals_tuned,
    transit_step, transit_step_with_record, PortalCrossing, CrossingRefusal, PortalTransfer, TransitStep,
};
pub use passages::{linked_pair_links, linked_pairs, publish_portal_apertures, publish_portal_passages, AdmittedPortals};
pub use transit::{
    portal_transit, portals_or_transits, publish_portal_carves, prepare_body_crossing, commit_body_transfer, PreparedPortalTransfer,
    tick_portal_cooldowns, BodyTeleported, PortalBodyTransited, PortalCarves, PortalHole,
    PortalBackside, PortalEmission, PortalInputWarp, PortalTransit,
};
pub use tuning::{
    propose_editable_portal_tuning, publish_editable_portal_tuning, EditablePortalTuning,
    PortalConvention, PortalGeometry, PortalTuning, portal_tuning_domain, PortalTuningDomain,
};
pub use types::{
    find_portal, portal_box,
    PlacedPortal, PortalHost, PortalHostDepths, PortalLook, PortalTransitCooldown, MIN_EXIT_SPEED, PORTAL_OPENING_HALF, PORTAL_OVERLAP_GAP, PORTAL_VISUAL_THICKNESS, stable_portal_order};
pub use view::{
    aperture_wedge, aperture_wedge_multi, blend_cones, cone_from_entry_quad, copy_roll, copy_transform, copy_transform_of,
    copy_transform_for_convention, map_viewpoint_frame, view_cone, view_point, visible_cone,
    window_eye, PortalCopyTransform, PortalViewMap, PortalViewpointFrame, ViewCone,
};

pub use plugin::{PortalGeneratorPlugin, PortalPlugin, PortalSimulationPlugin};
pub use rooms::{PortalHostDepthsByRoom, PortalRoom, PortalRooms, PortalsByRoom};
pub use schedule::PortalSet;

// Domain-owned rollback declaration; the host supplies the backend registrar.
mod rollback_registration;
#[cfg(test)]
mod turned_body_tests;
#[cfg(test)]
mod body_contract_tests;
#[cfg(any(test, feature = "test-owner"))]
pub mod test_owner;
mod snag;
pub use snag::{fits_through, Outline};
pub use rollback_registration::{
    register_portal_generator_rollback_state, register_portal_rollback_state, register_rollback_state,
};

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct PortalDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for PortalDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
    /// The frame history describes one session's rooms. The first room of each
    /// session has the same live key
    /// ([`LiveRoomInstance::ACTIVATION`](ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION)),
    /// so a frame the last session left would read as a portal of the new room
    /// that closed, and the first tick's eviction would push a body away from
    /// a plane that is not in its world (measured 2026-10-04 on the shell host).
    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session.reset_with_each_session::<PortalFrameHistory>();
    }
}
