//! Backend-neutral rollback schema composition.
//!
//! Gameplay domains own their concrete declarations through
//! [`RollbackRegistrar`](ambition_platformer2d_core::snapshot::RollbackRegistrar).  This module composes those declarations into stable
//! schema metadata for every simulation host. A concrete rollback backend may
//! call the same composition function with its own registrar to install storage,
//! checksums, mapping, and load behavior without making the generic runtime
//! depend on that backend.

use ambition_platformer2d_core::snapshot::{RollbackRegistrar, checksum_bytes};
use bevy::prelude::*;

pub mod authority;
pub mod registrar;
pub mod registry;
pub mod resource_snapshot;
pub mod room_snapshot;

pub use authority::{
    ActiveRollbackAuthority, RollbackConfirmationState, RollbackDiagnostic,
    RollbackDiagnosticHistory, RollbackTimelineContract, RollbackTimelineGeneration,
    RollbackTimelineStatus, SessionRollbackConfirmation,
};
pub use registrar::{SchemaRollbackRegistrar, detail};
pub use registry::*;

/// Install the host-independent typed rollback schema used by prepared-content
/// identity. This plugin records metadata only; rollback hosts install their
/// backend machinery through the same declarations in their owning crate.
pub struct AmbitionRollbackSchemaPlugin;

impl Plugin for AmbitionRollbackSchemaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RollbackRegistry>();
        let mut registrar = SchemaRollbackRegistrar::new(app);
        register_engine_rollback_state(&mut registrar);
    }
}

const ENGINE: &str = "ambition_platformer2d_runtime";

/// Rebuild the addressed work sets after a peer restore updates journals in place.
pub fn rebuild_addressed_work_after_peer_restore(world: &mut World) {
    crate::behavior_inbox::rebuild_after_peer_restore(world);
}

pub fn register_engine_rollback_state(registrar: &mut impl RollbackRegistrar) {
    use ambition_platformer2d_core::snapshot::DomainDeclaration;
    crate::behavior_inbox::register_rollback_state(registrar);
    crate::obstructions::register_rollback_state(registrar);
    crate::behavior_events::register_rollback_state(registrar);
    crate::world_values::register_rollback_state(registrar);
    crate::hud_values::register_rollback_state(registrar);
    crate::activity_seat::register_rollback_state(registrar);
    crate::panels::register_rollback_state(registrar);
    crate::story_script::register_rollback_state(registrar);
    crate::object_scripts::register_rollback_state(registrar);
    registrar.rollback_component_canonical::<crate::object_behaviors::LocalCallWatches>(ENGINE, "script.local_call_watches");
    registrar.rollback_component_canonical::<crate::object_behaviors::ObjectCallResults>(ENGINE, "script.object_call_results");
    registrar.rollback_component_canonical::<crate::object_behaviors::BehaviorInstance>(ENGINE, "script.behavior_instance");
    registrar.clear_message_on_rollback::<crate::activities::ActivityEndRequested>(ENGINE, "message.activity_end_requested");
    registrar.clear_message_on_rollback::<crate::stocks_match::SuddenDeathBegan>(ENGINE, "message.sudden_death_began");
    registrar.rollback_resource_clone_checksum::<crate::death_fee::DeathFees>(
        ENGINE,
        "death.fees",
        "owed fees and lying parcels, Debug-text FNV",
        crate::death_fee::DeathFees::probe,
    );
    registrar.rollback_resource_clone_checksum::<crate::death_fee::DeathFeesInRooms>(
        ENGINE,
        "death.fees_in_rooms",
        "the fee and parcel changes rooms made within the rewind horizon, with what each replaced, which a room rewind puts back (ISL-2d)",
        crate::death_fee::DeathFeesInRooms::probe,
    );
    registrar.rollback_resource_clone_checksum::<crate::world_facts::ClockJumpsInRooms>(
        ENGINE,
        "world.clock_jumps_in_rooms",
        "the day-clock jumps rooms made within the rewind horizon, which the replay of another room takes on their ticks",
        crate::world_facts::ClockJumpsInRooms::checksum,
    );
    // ⭐ NO `body_clusters` ALIAS ANY MORE, and its absence is the measurement:
    // this function no longer names a single one of the floor's types.

    // DOMAIN-OWNED ROLLBACK DECLARATIONS. The composition supplies one backend-neutral
    // registrar; each capability names its own concrete types and projections.
    // This is composition, not a type census: adding state to an existing domain
    // edits only that domain, and the runtime contains no gameplay type paths.
    <ambition_held_items::HeldItemsDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_abilities::AbilitiesDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_platformer2d_actor_spawn::body_seed::BodySeedDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_platformer2d_actor_spawn::ActorSpawnDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_encounter::EncounterDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_combat::CombatDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_world_returns::WorldReturnsDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_world_items::WorldItemsDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_match::MatchDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_damage::DamageDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_platformer2d_actor::ActorDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_npc_lives::NpcLivesDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_platformer2d_session::GameplaySessionDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_mount::MountDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_characters::CharactersDomain as DomainDeclaration>::rollback_rows(registrar);
    // ⭐ THE FLOOR DECLARES ITS OWN NOW, and the precedent that settled it is the
    // line right below: `ambition_time` is equally a floor crate and has done so
    // since 2026-08-26. Two floor crates answering the question differently was
    // the last split left in the federation.
    <ambition_platformer2d_core::CoreDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_time::TimeDomain as DomainDeclaration>::rollback_rows(registrar);
    #[cfg(feature = "dialogue")]
    <ambition_conversation::ConversationDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_sprite_sheet::SpriteSheetDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_platformer2d_shared_tangle::SharedTangleDomain as DomainDeclaration>::rollback_rows(registrar);
    ambition_authored_logic::rollback_registration::register_rollback_state(registrar);
    <ambition_vfx::VfxDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_items::ItemsDomain as DomainDeclaration>::rollback_rows(registrar);
    // Portal rollback state exists only when the portal capability is enabled.
    #[cfg(feature = "portal")]
    <ambition_portal2d::PortalDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_persistence::PersistenceDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_projectiles::ProjectilesDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_platformer2d_items::PickupsDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_extension_host::ExtensionHostDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_sim_view::SimViewDomain as DomainDeclaration>::rollback_rows(registrar);
    <ambition_platformer2d_world::WorldDomain as DomainDeclaration>::rollback_rows(registrar);
    registrar.declare_rollback_derived_resource::<crate::authored_switch_commands::AuthoredSwitchCommands>(
        ENGINE,
        "derived.authored_switch_commands",
        "authored switch verbs prepared for the active room; recomputed from the room set and LDtk project",
    );
    <ambition_platformer2d_interaction::InteractionDomain as DomainDeclaration>::rollback_rows(registrar);

    // Rollback participation. These anchors cover the canonical session root,
    // every simulated body, projectile-only entities, encounter authorities,
    // and any semantic-identity entity that does not fit those families.
    //
    //  actor-owned anchors now live in
    // `ambition_platformer2d_actor::register_rollback_state`; only
    // foundation/runtime-owned rows remain below. In-flight strike volumes (moveset melee
    // windows, DamageBox effects, world AOEs).

    // Canonical live-session root. Authored definitions are immutable and bound
    // by PreparedContentIdentity; only mutable selection/cursor state rewinds.
    //
    //  actor-owned members moved to
    // `ambition_platformer2d_actor::register_rollback_state`, and the
    // geometry to `ambition_platformer2d_core`'s own.

    // Global authoritative resources.
    // ⭐ THE CLOCK'S OWN STATE IS NOT HERE ANY MORE. `SimTick`, `WorldTime`,
    // `ClockState` and `ProperTimeScale` are declared by `ambition_time`, which
    // was already declaring four other resources of its own from
    // `register_rollback_state` at the top of this function — so the same crate's
    // state had two owners. Stable names unchanged; the wire did not move.
    //
    // The moving platforms are a live room's own state now, registered by
    // `ambition_platformer2d_world` beside the room set (OW1 cut 3b).
    // The gate portals' live phase is registered there too: `GatePortalPhases`
    // documents why an integrator whose input rewinds must rewind with it, and
    // `register_gate_portal_rollback_state` (called with the domain-owned
    // declarations at the top of this function) performs the registration
    // through the floor's `RollbackRegistrar` vocabulary. It carries a VALUE
    // projection, not a presence probe — see that function.

    // ⛔⛔ NOT SNAPSHOTTED, AND THAT IS THE POINT. This used to be
    // `rollback_resource_clone`, which cloned the WHOLE recorded input history
    // into every GGRS save — so saving frame N cost N, and a recorded session
    // paid for its own length quadratically.
    //
    // It was registered because `InputStream::push` was append-only, so a
    // resimulated tick recorded itself a second time and only the restore kept
    // the stream contiguous. `push` is tick-ADDRESSED now: re-recording a tick
    // the stream has already passed discards the abandoned tail and rewrites
    // from there. That is what a rewind means, so the recorder reproduces its
    // own correct state from the resimulation instead of being restored to it —
    // and the confirmed prefix, which is the part that grows, never moves.
    registrar.declare_rollback_derived_resource::<crate::InputStreamRecorder>(
        ENGINE,
        "derived.input_stream_recorder",
        "tick-addressed recording: a resimulation rewrites its own tail, so the \
         stream needs no restore — and snapshotting it made frame N cost N",
    );

    // ⭐ CORE BODY STATE IS NOT HERE ANY MORE — fifteen body-cluster components,
    // declared by `ambition_platformer2d_core` beside the types themselves.
    // In-flight strike volumes — the components on the `entity:hitbox` family (see the
    // require_rollback anchor above). G2b: probed through the OWNER's stable identity, paired with
    // the hitbox's own — the same treatment `ProjectileOwner` has. A strike volume remapped onto
    // the wrong body damages the wrong faction's targets, and a presence count could not tell that
    // from a correct restore. The victims this strike has ALREADY hit. Losing one from the set is a
    // sustained overlap re-hitting a body it already hit, which is exactly the kind of one-frame
    // difference the aggregate reports as a desync with no name attached. G2b: probed through the
    // fired victims' stable identities. A presence count sees the component and nothing of WHO is
    // in the set, so a remap redirecting one victim to the wrong body changes no census — and the
    // visible consequence is a sustained overlap re-firing an on-hit at a body it has already fired
    // at.

    // A live match's per-body state. Registered together because they are one decision — match
    // activation — landing on a body, and a rewind that kept some and dropped others would
    // produce a fighter that is half in the match. S4 — the stocks loop's own state. A stock
    // count that is NOT rollback state un-spends itself on a rewind: the body comes back and
    // the count does not, so a fighter loses the same stock twice or never loses it at all.
    // Elimination is the same fact one step later, and a rewind that restores a fighter while
    // leaving it eliminated is a body standing in a match nothing will ever let it play. The
    // "already announced" latch for a stocks match's outcome.
    // ⭐ the rows `actor.centered_aabb`, `actor.body_mode`, `actor.ledge` and
    // `actor.motion_model` are `ambition_platformer2d_core`'s and are declared there.

    // Register values a recreated rollback entity cannot safely reconstruct from another
    // authoritative source. This includes identity/projection memos, rig/custody maps, authored
    // presentation bindings, mutable world-feature state, and pickup latches. Value-bearing
    // bookkeeping is probed by value rather than presence/count so swaps and stale derivation
    // records cannot pass a census unchanged.
    registrar
        // Runtime-staged actors need this marker after restore so presentation can
        // rediscover them. `SfxSource` must also survive for projectiles because it
        // is stamped at spawn and may outlive the firing body; probe it by value.
        // A level's request to leave its room, on the mode owner: whether it
        // has asked, where to, and for how long decide what the sim records.
        // The `present_when` answers a live room last acted on: a rewind
        // across an arrival takes back the answer with the body.
        .rollback_component_clone_probed::<crate::live_presence::RoomPresence>(
            ENGINE,
            "room.presence",
            crate::live_presence::RoomPresence::probe,
        )
        .rollback_component_clone_probed::<crate::room_departure::Departure>(
            ENGINE,
            "session.room_departure",
            crate::room_departure::Departure::checksum,
        )
        .rollback_component_clone_probed::<ambition_sfx::BodyPresentationSource>(
            ENGINE,
            "presentation.body_source",
            |source| checksum_bytes(source.id().as_str().as_bytes()),
        )
        // The marker that says the per-tick derivation OWNS that source and may retract
        // it. Losing it across a restore would strand a body's source: the derivation
        // stops maintaining what it can no longer recognise as its own.
        .rollback_component_clone::<ambition_sfx::DerivedPresentationSource>(
            ENGINE,
            "presentation.body_source_derived",
        )
        // ⛔⛤ THEIR REASONS ARE RECORDED IN ANOTHER CRATE'S TEST, NOT HERE.
        // `rollback_exit_oracle.rs`'s `PRESENCE_ONLY` allowlist carries them —
        // `Name` is *"authored debug name; immutable at runtime"* and `Transform`
        // is *"presentation transform, republished from BodyKinematics every
        // frame"* — and that allowlist is what makes them decided placements
        // rather than accidents. A reader at the registration site cannot see it.
        //
        // ⚠ AND THE COMMENT THAT USED TO SIT HERE WAS ABOUT NEITHER OF THEM. It
        // described portal-gun cooldown/in-flight/pickup timers, which left for
        // `ambition_portal2d::register_rollback_state`; the carve moved the code
        // and left the reason, which then read as these two lines' justification.
        // Both are bevy engine types, so they are also the only two rows of 175 in
        // `scripts/measure/measure_unchecksummed_rollback_rows.py` that this repository
        // does not define — its type index cannot see them either.
        .rollback_component_clone::<bevy::prelude::Name>(ENGINE, "entity.name")
        .rollback_component_clone::<bevy::prelude::Transform>(ENGINE, "entity.transform");

    // These values are guaranteed to be republished before any downstream
    // consumer in each GGRS frame, so storing them would duplicate authority.
    //  this DECLARED-DERIVED group lost its actor-owned head to
    // `ambition_platformer2d_actor::register_rollback_state`; the rest belongs to
    // `ambition_characters`.
    registrar.declare_rollback_derived_component::<bevy::prelude::GlobalTransform>(
        ENGINE,
        "derived.global_transform",
        "Bevy transform propagation rebuilds it from Transform and hierarchy",
    )
    // AE6. Derived, not state: `project_combat_rules` rebuilds it in WorldPrep
    // every tick from the match's declaration folded over the world's baseline,
    // both of which outlive any rollback window — the declaration is route
    // lifecycle (`Update`, outside the sim) and the baseline is authored tuning.
    // Registering it as STATE would be the borrow again: a rewind would restore
    // a rules value independently of the declaration that produced it, and the
    // two could then disagree for a frame.
;
    // `ProjectileOwner(Entity)` is authoritative entity-bearing rollback state
    // and is restored with entity remapping; not every projectile carries a
    // `SpawnOrigin` from which ownership could be re-derived.
    //
    // Boss simulation animation state is also covered here so rollback restores
    // the cursor that drives derived hurtbox samples.

    // `ProjectileView` is not declared: it rebuilds in `Update`
    // (`FrameViewSync`), outside the rewinding schedule, so a replay does not
    // recompute it. ⚠ The frame-derived RESOURCE that used to close this
    // chain, `derived.control_frame`, is the floor's and is declared there.

    // Abandoned-future transient ingress must be empty after LoadWorld. Replayed inputs and
    // deterministic systems regenerate the correct messages. S4 — the stocks loop's two
    // messages.
    registrar.clear_message_on_rollback::<ambition_platformer2d_world::rooms::RoomLoaded>(
        ENGINE,
        "message.room_loaded",
    )
    // ⚠ `ambition_sfx` CANNOT DECLARE ITS OWN. It is the one domain crate left in
    // this list that cannot see `RollbackRegistrar`: its dependencies are
    // `ambition_sfx_bank` plus an OPTIONAL `bevy_ecs`, deliberately near-leaf, and
    // giving it `ambition_platformer2d_core` to federate two rows would buy a
    // dependency edge with a declaration. So these stay here, owned by the
    // composition, and that is the answer rather than an omission.
    .clear_message_on_rollback::<ambition_sfx::OwnedSfxMessage>(ENGINE, "message.owned_sfx");
}
