//! The room graph's own rollback declaration.
//!
//! The world crate registers the types it defines (`RoomSet`, the live-room
//! instance, gate portals) rather than the actor runtime, so a capability's
//! state is declared by its owner. The stable names are wire identities, not
//! addresses; the owner label is organizational and the readable baseline
//! omits it.
//!
//! A live room's METADATA has no row: it is the `RoomSet` entry its
//! `LiveRoomDefinition` names, read where needed, so the set and a copy of
//! that entry cannot disagree after a restore.

use ambition_platformer2d_core::snapshot::{
    checksum_bytes, put_str, put_u64, RollbackRegistrar,
};

/// Named to match `GATE_PORTAL_ROLLBACK_OWNER` beside it rather than derived
/// from `CARGO_PKG_NAME`: both declarations belong to the same crate and should
/// read the same way in a dump.
const OWNER: &str = "ambition_platformer2d_world";

/// The activation/start room identity, which is what a desync check needs from
/// the graph. Which room is live is each root's `LiveRoomDefinition` row.
///
/// Hash the identity, not the graph. Rewinding into a different room is the
/// divergence to catch. Room specs are authored content that simulation does
/// not change, so hashing them would cost a full walk and detect nothing.
fn room_set_checksum(rooms: &super::RoomSet) -> u64 {
    let mut bytes = Vec::new();
    put_str(&mut bytes, &rooms.activation_spec().id);
    put_str(&mut bytes, rooms.start_id());
    // The next live room this session mints: a peer that has published one
    // more room mints a different identity next.
    put_u64(&mut bytes, u64::from(rooms.next_live_room.ordinal()));
    checksum_bytes(&bytes)
}

/// A live room's definition by its address. The saved frame keeps the
/// definition itself (a clone shares it), so a restore returns the exact
/// version without resolving the address again.
fn live_room_definition_checksum(definition: &super::LiveRoomDefinition) -> u64 {
    let mut bytes = Vec::new();
    put_str(&mut bytes, definition.id());
    checksum_bytes(&bytes)
}

/// Register the room graph's rewound state.
pub fn register_rollback_state<R>(registrar: &mut R)
where
    R: RollbackRegistrar,
{
    registrar.declare_rollback_derived_resource::<super::GateRingPositions>(
        OWNER,
        "derived.gate_ring_positions",
        "flat-map positions projected from the admitted gate catalog and world files",
    );
    registrar.declare_rollback_derived_resource::<super::ZoneRoutes>(
        OWNER,
        "derived.zone_routes",
        "each owner states its zones' routes again on every step from its own registered state",
    );
    registrar.clear_message_on_rollback::<super::ZoneRouteRefused>(OWNER, "message.zone_route_refused");
    registrar.require_rollback::<super::RoomSet>(OWNER, "root:room_set");
    // The rooms the session entered: a rewind across a room change must enter
    // the room again when it resimulates. On the session root, so a new
    // session's root is born with no memory.
    registrar.rollback_component_clone_checksum::<super::RoomEntries>(
        OWNER,
        "session.room_entries",
        "the room ids live at the last look and the rooms entered on this tick",
        super::RoomEntries::checksum,
    );
    // What scenes did to a live room's props: a panel raised, a bulb
    // blinking. On the room root, so the room rewinds it alone.
    registrar.rollback_component_clone_probed::<super::RoomSetPieces>(OWNER, "room.set_pieces", |pieces| pieces.probe());
    // How strongly each fire a scene changed burns, on the room root too.
    registrar.rollback_component_clone_probed::<super::RoomFires>(OWNER, "room.fires", |fires| fires.probe());
    // A scripted lift's occurrence: GGRS must reproduce the ENTITY, as it does
    // a shrine's, so a rewind across its creation or retirement brings back
    // the object a caller names. Its one field is written at construction,
    // and is saved anyway: a restore that recreates the entity needs it for
    // the lift's next retirement to take its platform row.
    registrar.require_rollback::<crate::platforms::MechanismLift>(OWNER, "entity:mechanism_lift");
    registrar.rollback_component_canonical::<crate::platforms::MechanismLift>(OWNER, "entity.mechanism_lift");
    // A scripted door: GGRS reproduces the entity, and its state rewinds
    // with it, since a switch press opens or shuts it inside the window.
    registrar.require_rollback::<crate::mechanism_doors::MechanismDoor>(OWNER, "entity:mechanism_door");
    registrar.rollback_component_canonical::<crate::mechanism_doors::MechanismDoor>(OWNER, "entity.mechanism_door");
    registrar.rollback_component_clone_checksum::<super::RoomSet>(
        OWNER,
        "root.room_set",
        "activation/start room identity and next live room checksum",
        room_set_checksum,
    );
    // The room-set checksum cannot tell a revisit from the earlier visit:
    // index and id are the same. This row makes that distinction. It is
    // canonical rather than clone because the whole value is the identity.
    registrar.rollback_component_canonical::<super::LiveRoomInstance>(
        OWNER,
        "root.live_room_instance",
    );
    // Which definition a live room instantiates, on its own root (OW1 cut 5e).
    // A rewind across a publication returns the root to the room it was.
    registrar.rollback_component_clone_checksum::<crate::rooms::LiveRoomDefinition>(
        OWNER,
        "root.live_room_definition",
        "the address of the definition the live room instantiates",
        live_room_definition_checksum,
    );
    // A live room's moving platforms, on its own root beside its geometry.
    // Their kinematics advance every frame, so a rewind restores them.
    registrar.rollback_component_canonical::<crate::collision::MovingPlatformSet>(
        OWNER,
        "root.moving_platform_set",
    );
    // A body stands on and is carried by these platforms: a guest predicting
    // a body in the room takes their phase and cursor with it (HP4).
    registrar.declare_body_environment("root.moving_platform_set");
    // Each kept world is keyed by the change ticks of its room's parts, and a
    // restore writes them: a rewind finds no walls of the abandoned branch.
    registrar.declare_rollback_derived_resource::<crate::collision::ComposedSolids>(
        OWNER,
        "derived.composed_solids",
        "the walls composed from each room's parts, keyed by their change ticks",
    );
}
