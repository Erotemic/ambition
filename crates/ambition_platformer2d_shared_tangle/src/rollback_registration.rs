//! Rollback declaration owned by `ambition_platformer2d_shared_tangle`.
//!
//! Shared body/lifecycle primitives name their own rewindable state here. The
//! host supplies storage and GGRS integration through [`RollbackRegistrar`].

use ambition_platformer2d_core::snapshot::RollbackRegistrar;

const OWNER: &str = env!("CARGO_PKG_NAME");

/// Register everything the primitives domain needs rewound.
pub fn register_rollback_state<R>(registrar: &mut R)
where
    R: RollbackRegistrar,
{
    registrar.rollback_component_canonical::<crate::action_results::ActionMailbox>(OWNER, "actions.mailbox");
    registrar.declare_rollback_derived_resource::<crate::action_results::ActionOutcomeWork>(
        OWNER,
        "derived.action_outcome_work",
        "The mailbox owns pending results. Restore rebuilds the receiver set from the mailboxes.",
    );
    // Chosen on an earlier tick and read by the body's next step: a rewind
    // across the choice restores whether stone held it.
    registrar.rollback_component_clone_checksum::<crate::body::PassesSolids>(
        OWNER,
        "body.passes_solids",
        "a body whose own movement meets none of its room's solids",
        |_| 1,
    );
    // A knocked-out body's flight: a rewind across the hit flies it again.
    registrar.rollback_component_clone_probed::<crate::body::Launched>(OWNER, "body.launched", |launched| launched.probe());
    registrar.rollback_component_canonical::<crate::lifecycle::ObjectScopeOwner>(OWNER, "objects.scope_owner");
    registrar.rollback_component_canonical::<crate::lifecycle::ObjectOccurrence>(OWNER, "objects.occurrence");
    // An occurrence's identity, its scope owner and its session are this
    // App's binding of the object, not how it continues (HP2).
    registrar.declare_subject_binding("objects.scope_owner").declare_subject_binding("objects.occurrence");
    registrar.rollback_component_canonical::<crate::lifecycle::ObjectOccurrenceSequence>(OWNER, "objects.occurrence_sequence");
    registrar.require_rollback::<crate::lifecycle::ObjectOccurrence>(OWNER, "entity:object_occurrence");
    // Every live claim, shadowed ones included: restoring only a winner would
    // forget a ride under a possession across a rewind.
    registrar
        .rollback_component_canonical::<crate::temporary_control::ControlClaims>(
            OWNER,
            "actor.control_claims",
        );
    // The body a reset hands back, split out of `actor.config` (2026-08-26) so a
    // mount dismount can restore a rider without naming the monolith's authored
    // actor definition. Same shape as the row above: authored, immutable after
    // spawn, cloned rather than encoded.
    registrar.rollback_component_clone::<crate::body::SpawnBaseline>(
        OWNER,
        "actor.spawn_baseline",
    );
    // ⛔ THE STABLE NAME STAYS `mount.mass` THOUGH THE TYPE LEFT `mount`. It is
    // an IDENTITY on the wire, not an address: renaming it to match the new home
    // would be a declared schema change bought for tidiness, and every peer would
    // have to agree to it. The type moved to `shared_tangle::body` because two
    // domains share it; the wire does not care where a type lives.
    registrar.rollback_component_clone::<crate::body::Mass>(
        OWNER,
        "mount.mass",
    );
    registrar.rollback_component_clone::<crate::lifecycle::SpawnedThisAttempt>(
        OWNER,
        "lifecycle.spawned_this_attempt",
    );

    // Save application is a rollback-relevant latch because the state it guards
    // rewinds even though the literal Update systems that set it do not resimulate.
    registrar.rollback_resource_clone::<crate::lifecycle::SaveRestored>(
        OWNER,
        "resource.save_restored",
    );

    // ⛔⛔ THE SAFE-POSITION MECHANIC'S DECLARATIONS, AND THEY ARRIVED A COMMIT
    // LATE. `6dca281` moved the types, the snapshot codecs and every consumer
    // here and left these two rows behind in the actor monolith — whose header
    // says it "names only state defined in this crate" — which is the SAME
    // incomplete carve already fixed for mount and for rooms earlier the same
    // day. Moving a type is four things, and the registration is the one that
    // compiles fine where it is.
    //
    // ⛔ THE STABLE NAMES DO NOT MOVE. `resource.sandbox_sim_state` and
    // `player.safety_state` are identities on the wire; the schema fingerprint
    // deliberately excludes owner labels so an ownership repoint is not a
    // wire-format event.
    // A component of the session root (C03), under the same key.
    registrar.rollback_component_canonical::<crate::safe_position::RoomTransitionCooldown>(
        OWNER,
        "resource.sandbox_sim_state",
    );
    registrar.rollback_component_canonical::<crate::safe_position::PlayerSafetyState>(
        OWNER,
        "player.safety_state",
    );
    registrar.require_rollback::<ambition_platformer2d_core::BodyKinematics>(OWNER, "entity:body_kinematics");
    // The room a mode owner is in, and whether it has just arrived there: an
    // arrival decides what a game's level starts over.
    registrar.rollback_component_clone_probed::<crate::lifecycle::ModeVisit>(
        OWNER,
        "session.mode_visit",
        crate::lifecycle::ModeVisit::checksum,
    );
    registrar
        .require_rollback::<crate::lifecycle::FeatureSimEntity>(OWNER, "entity:feature_sim_entity");
    // `WorldTime` is the canonical clock; this is its mirror, written at the
    // head of every tick (`SimClockHead`) before any reader. Snapshotting both
    // made two canonical answers to one fact.
    registrar.declare_rollback_derived_resource::<crate::time::SimDt>(
        OWNER,
        "resource.sim_dt",
        "mirrored from WorldTime::sim_dt at SimClockHead, ahead of every reader",
    );
    registrar
        .rollback_resource_canonical::<crate::gravity::BaseGravity>(OWNER, "resource.base_gravity");
    registrar.rollback_resource_clone_checksum::<crate::gravity::GravityTurnsInRooms>(
        OWNER,
        "resource.gravity_turns_in_rooms",
        "the gravity turns rooms made within the rewind horizon, with what each replaced, which a room rewind puts back (ISL-2d)",
        crate::gravity::GravityTurnsInRooms::checksum,
    );
    // The PRIMARY body's frame, mirrored for the camera, HUD and touch
    // glyphs. No simulation system reads it (bodies read their own frame), and
    // `resolve_active_gravity` rewrites it every tick before any reader.
    registrar.declare_rollback_derived_resource::<crate::gravity::GravityField>(
        OWNER,
        "resource.gravity_field",
        "re-derived from the primary body's ResolvedMotionFrame in FrameResolveSet; read only by presentation",
    );
    // ⛔⛔ A TEMPORARY WELL IS SPAWNED MID-MATCH, so the room-load re-derivation
    // that covers an AUTHORED gravity zone covers nothing here. A gravity
    // grenade's fuse spawns this pair, `tick_temporary_zones` counts `remaining`
    // down, and the zone despawns at zero — existence, position and countdown
    // are all authoritative simulation state on an entity nothing anchored.
    //
    // ⭐ THE ANCHOR IS `TemporaryZone`, NOT `GravityZone`, and that is the whole
    // distinction: an authored column is room geometry a room load rebuilds, and
    // enlisting every one of them in the rollback sweep would pay for state that
    // never changes. Only the zone with a lifetime is dynamic, so only it carries
    // the anchor — and `GravityZone` is registered as state because a restored
    // temporary entity that came back without its aabb would pull nothing.
    registrar.require_rollback::<crate::gravity::TemporaryZone>(OWNER, "entity:temporary_zone");
    registrar.rollback_component_clone_probed::<crate::gravity::TemporaryZone>(
        OWNER,
        "gravity.temporary_zone",
        |zone| zone.remaining.to_bits() as u64,
    );
    // ⛔⛔ AND AN AUTHORED OSCILLATING COLUMN IS DYNAMIC TOO, which the note above
    // got wrong by generalizing from the STATIC case. `oscillate_gravity_zones`
    // runs every simulation tick and advances `phase`, then rewrites the zone's
    // `aabb` from it — so a column the room authored carries authoritative
    // MUTABLE state, and the sandbox ships one with a 150px amplitude.
    //
    // ⛔ A ROOM LOAD CANNOT RECONSTRUCT IT. Re-running the constructor rebuilds
    // phase ZERO, not the phase at historical tick N, so "room geometry a room
    // load rebuilds" is true of the region's SHAPE and false of where it is. A
    // rewind through a moving column had no snapshot to restore its position
    // from, and every body riding that column rode it to the wrong place.
    //
    // ⭐ STILL ONLY THE MOVING ONES. A static authored column omits
    // `OscillatingZone` entirely (see `gravity::construction`), so anchoring THIS
    // component enlists the sliding columns and leaves the walls of gravity out
    // of the sweep — the same "only the dynamic one carries the anchor"
    // distinction the temporary well makes, applied to the fact that made it
    // dynamic.
    registrar
        .require_rollback::<crate::gravity::OscillatingZone>(OWNER, "entity:oscillating_zone");
    registrar.rollback_component_clone_probed::<crate::gravity::OscillatingZone>(
        OWNER,
        "gravity.oscillating_zone",
        // The phase is the whole of the mutable state; amplitude, frequency,
        // half-extent and base centre are authored constants the room owns.
        |zone| zone.phase.to_bits() as u64,
    );
    registrar.rollback_component_clone_probed::<crate::gravity::GravityZone>(
        OWNER,
        "gravity.zone",
        |zone| {
            ((zone.aabb.min.x.to_bits() as u64) << 32)
                ^ (zone.aabb.min.y.to_bits() as u64)
                ^ ((zone.aabb.max.x.to_bits() as u64) << 16)
                ^ (zone.aabb.max.y.to_bits() as u64)
                ^ ((zone.dir.x.to_bits() as u64) << 48)
                ^ (zone.dir.y.to_bits() as u64)
        },
    );
    registrar.rollback_component_canonical::<crate::sim_id::SimId>(OWNER, "entity.sim_id");
    registrar.declare_subject_binding("entity.sim_id");
    registrar.rollback_component_canonical::<ambition_platformer2d_core::BodyKinematics>(OWNER, "body.kinematics");
    registrar
        .rollback_component_canonical::<crate::sim_id::SimIdCounter>(OWNER, "body.sim_id_counter");
    // ⛔⛤ THE FIRST COMPONENT TO STATE A PEER PROJECTION. Its whole string was
    // compared between peers while two of its three terms — the binding's
    // app-local epoch and the owning session's activation count — are per-App.
    // It snapshots WHOLE, so a rewind restores the local ownership the
    // construction scope's gather filter and A10's candidate-vs-live separation
    // both depend on; only the COMPARISON narrows.
    registrar.rollback_component_canonical_checksum::<crate::construction::TransactionId>(
        OWNER,
        "component.construction_transaction_id",
        "bevy_ggrs canonical codec snapshot + checksum over the content identity, the room and \
         the construction lane, excluding the host-local content epoch and session stamps",
        crate::construction::TransactionId::peer_stable_checksum,
    );
    registrar.declare_subject_binding("component.construction_transaction_id");
    registrar.rollback_component_canonical::<crate::construction::SpawnOrigin>(
        OWNER,
        "entity.spawn_origin",
    );
    registrar.declare_subject_binding("entity.spawn_origin");
    registrar
        .rollback_component_clone::<crate::lifecycle::RoomVisual>(OWNER, "lifecycle.room_visual");
    registrar.rollback_component_clone::<crate::lifecycle::PlayerVisual>(
        OWNER,
        "lifecycle.player_visual",
    );
    registrar.rollback_component_clone::<crate::body::PrimaryBody>(OWNER, "marker.primary_body");
    registrar.rollback_component_clone::<crate::lifecycle::FeatureSimEntity>(
        OWNER,
        "marker.feature_sim_entity",
    );
    // A construction-time marker on a simulated body, exactly like `PlayerVisual`
    // beside it: it decides whether the pose read model is published for this
    // entity, and a rewind that dropped it would stop publishing mid-match.
    registrar
        .rollback_component_clone::<crate::lifecycle::PosedBody>(OWNER, "marker.posed_body");
    registrar
        .rollback_component_clone::<crate::markers::PlayerEntity>(OWNER, "marker.player_entity");
    registrar
        .rollback_component_clone::<crate::markers::PrimaryPlayer>(OWNER, "marker.primary_player");
    registrar.declare_rollback_derived_resource::<crate::markers::ControlledSubject>(
        OWNER,
        "derived.controlled_subject",
        "resolved from the entity holding DrivingParticipant for the active slot",
    );
    registrar.declare_rollback_derived_resource::<crate::class_b::ClassBRemapLog>(
        OWNER,
        "derived.class_b_remap_log",
        "frame-local diagnostic ledger cleared before every simulation step",
    );
    registrar.declare_rollback_derived_resource::<crate::gravity::GravityZones>(
        OWNER,
        "derived.gravity_zones",
        "rebuilt from authoritative GravityZone components before body integration",
    );
    registrar.declare_rollback_derived_resource::<crate::body::BodyContactSnapshot>(
        OWNER,
        "derived.body_contact_snapshot",
        "cleared and refilled from authoritative BodyKinematics before decisions and movement each tick",
    );
    registrar.declare_rollback_derived_resource::<crate::lifecycle::AwayFromAuthoredRoom>(
        OWNER,
        "derived.away_from_authored_room",
        "rewritten every tick from the bodies' live rooms and provenance, immediately \
         before the custody projection that reads it",
    );
    registrar.rollback_component_clone_probed::<ambition_platformer2d_core::movement::BodyContact>(
        OWNER,
        "body.contact",
        // probed, not presence-only. The capability is a NUMBER: two peers
        // can agree a body is solid and disagree about how hard, which is a
        // divergence in every step that body takes beside another one.
        |contact| u64::from(contact.resistance.to_bits()),
    );
    registrar
        .rollback_component_canonical::<crate::lifecycle::RoomScopedEntity>(OWNER, "scope.room");
    registrar.declare_subject_binding("scope.room");
    // A body an undertaking moved: its whereabouts are kept when it is away.
    registrar.rollback_component_clone_probed::<crate::lifecycle::KeepsItsWhereabouts>(
        OWNER,
        "scope.keeps_its_whereabouts",
        |_| 1,
    );
    // A live room's root carries its identity and geometry, so it is a carrier
    // like the session root, and a rewind that re-creates it re-creates the
    // marker the collision world finds it by.
    registrar.require_rollback::<crate::lifecycle::RoomInstanceRoot>(OWNER, "root:room_instance");
    registrar.rollback_component_canonical::<crate::lifecycle::RoomInstanceRoot>(
        OWNER,
        "root.room_instance",
    );
    // Which live room an occupant belongs to. A rewind that re-creates the
    // occupant must give its room back, or a sweep keyed by instance misses it.
    registrar.rollback_component_canonical::<crate::lifecycle::InRoomInstance>(
        OWNER,
        "scope.room_instance",
    );
    // A live room instance is a number local to this App.
    registrar.declare_subject_binding("scope.room_instance");
    // The mode owner is anchored, so a rewind can re-create it. The marker must
    // come back with it, or the mode sweep cannot find the owner when the mode
    // ends. The mode name is authored, so it is the same on every peer.
    registrar
        .rollback_component_canonical::<crate::lifecycle::ModeScopedEntity>(OWNER, "scope.mode");
    registrar.declare_subject_binding("scope.mode");
    // ⛔ SNAPSHOTTED BUT NOT CHECKSUMMED. The value is a host-local activation
    // count, so two peers with different session histories would disagree about
    // a mechanically identical world if it entered the peer checksum. It still
    // has to survive a rewind: `construction`'s scope gather reads it to filter
    // another session's entities out of the scope.
    registrar.rollback_component_clone_probed::<crate::lifecycle::SessionScopedEntity>(
        OWNER,
        "scope.session",
        |scoped| scoped.0 .0,
    );
    // `InCustodyOf` is reprojected each tick from rollback-authoritative
    // custody and possession state, late in the tick (the item residency step
    // and the body custody projection). Systems that must run before bodies
    // collide (the zone walls) read it earlier, so they read the projection the
    // previous tick left. Restored with the snapshot, that is the same value on
    // a resimulated frame as on its first run; derived, it was whatever the
    // latest forward frame left. The custodian is probed by stable identity.
    registrar.rollback_component_clone_entity_set::<crate::lifecycle::InCustodyOf>(
        OWNER,
        "lifecycle.in_custody_of",
        |custody| vec![custody.custodian],
    );
    registrar.rollback_map_entities::<crate::lifecycle::InCustodyOf>(OWNER, "map.in_custody_of");
    // Loaded authored occurrences are republished from live state. Unloaded
    // placement rows only disappear at confirmed room transitions, which a
    // rewind cannot cross.
    // ⛔⛤ **REGISTERED, NOT DERIVED, AND THE OLD DECLARATION WAS FALSE.** This
    // was `declare_rollback_derived_resource` with the justification
    // *"republished from live state while its room is loaded"*. Two shipped
    // facts contradict it:
    //
    //   - New Game cleared the ledger from INSIDE this schedule
    //     (`ResetProcessing`) until 2026-09-29, so it mutated the ledger
    //     authoritatively and a rewind across that clear could not undo it;
    //   - a `Placed` row for a room that is not resident has NO live producer,
    //     so there is nothing the republish argument could call on to rebuild it.
    //
    // ⇒ Measured: one `adopt_rows` call inside the schedule desyncs the sync
    // test at frames 3, 4 and 5 for a write at tick 5 — no save file, no load,
    // no New Game. Held by
    // `one_write_to_the_occurrence_ledger_does_not_desync_the_sync_test`.
    //
    // ⭐ AND THE TYPE ASKED FOR THIS ITSELF. `AuthoredOccurrences::rewind_argument`
    // said *"if a non-rederived whereabouts state gains a producer, this ledger
    // must become registered value state with a value-sensitive probe"* — and
    // `adopt_rows`, 100 lines above it in the same file, was already that
    // producer. The contract named its own trigger and missed the one it had.
    //
    // ⚠ ENTITY-FREE, so a plain clone snapshot is the whole story: the rows are
    // `BTreeMap<SimId, OccurrenceWhereabouts>` and `SimId` is a stable identity
    // that `LoadWorld` does not remap. No `MapEntities`, no entity-set probe.
    registrar.rollback_resource_clone_checksum::<crate::lifecycle::AuthoredOccurrences>(
        OWNER,
        "resource.placement_continuity",
        "authoritative occurrence whereabouts; domain-separated fold over (SimId, whereabouts)",
        crate::lifecycle::AuthoredOccurrences::peer_stable_checksum,
    );

    // Checkpoint-baseline values and their message cursors are declared beside the lifecycle
    // horizon that owns them.
    crate::lifecycle::horizon::register_checkpoint_rollback_state(registrar);
    registrar.rollback_component_canonical::<crate::frame_env::CarriedAcceleration>(
        OWNER, "body.carried_acceleration",
    );
    registrar.rollback_component_canonical::<crate::frame_env::KeptDown>(OWNER, "body.kept_down");
    registrar.rollback_component_canonical::<crate::projectile::ProjectileGameplay>(
        OWNER,
        "projectile.gameplay",
    );
    // ⛔ THE SHOT'S OWN VICTIM LEDGER, and it is the same shape and the same
    // registrar path as `combat.hitbox_hits` because it is the same rule: a
    // continuous stretch of contact owns ONE per-victim answer, and a returning
    // shot's second leg is a second stretch. An entity set cannot be snapshot by
    // value — bevy_ggrs destroys and recreates what it names — so it clones and
    // probes through the targets' stable sim identities.
    registrar.rollback_component_clone_entity_set::<crate::projectile::ProjectileHits>(
        OWNER,
        "projectile.hits",
        |hits| hits.hit.iter().copied().collect(),
    );
    registrar
        .rollback_map_entities::<crate::projectile::ProjectileHits>(OWNER, "map.projectile_hits");
    registrar.declare_rollback_derived_component::<crate::frame_env::ResolvedMotionFrame>(
        OWNER,
        "derived.resolved_motion_frame",
        "published every tick from the live environment",
    );
    registrar.require_rollback::<crate::frame_env::ForceZone>(OWNER, "entity:force_zone");
    registrar.rollback_component_canonical::<crate::frame_env::ForceZone>(
        OWNER,
        "frame_env.force_zone",
    );
    registrar.declare_rollback_derived_resource::<crate::frame_env::ForceZones>(
        OWNER,
        "derived.force_zones",
        "per-tick zone snapshot rebuilt by collect_force_zones",
    );
    registrar.declare_rollback_derived_component::<crate::feature_overlay::FeatureEcsWorldOverlay>(
        OWNER,
        "derived.feature_ecs_world_overlay",
        "collision contributions rebuilt from ECS feature state every tick",
    );
    registrar.declare_dynamic_anchor::<crate::projectile::ProjectileGameplay>(
        OWNER,
        "dynamic.projectile",
        "Rollback entity recreation plus the complete projectile component family",
    );
    // Authored-command delivery is an in-tick channel: a rewind clears the
    // abandoned branch and the narrative ledger republishes the request.
    registrar.clear_message_on_rollback::<crate::authored_logic::RunAuthoredCommand>(
        OWNER,
        "message.run_authored_command",
    );

    // The deterministic round-scope allocator is optional because games without
    // a match never install it.
    registrar.rollback_resource_optional_canonical::<crate::lifecycle::ActiveRoundScope>(
        OWNER,
        "resource.active_round_scope",
    );

    registrar.declare_rollback_derived_resource::<crate::markers::CastFramingTuning>(
        OWNER,
        "derived.cast_framing_tuning",
        "camera-only projection of prepared match framing or engine defaults",
    );
    registrar.rollback_component_clone::<crate::camera_ease::PlayerBlinkCameraState>(
        OWNER,
        "player.blink_camera_state",
    );
    registrar.clear_message_on_rollback::<crate::body::MountDied>(OWNER, "message.mount_died");
    registrar.clear_message_on_rollback::<crate::camera_ease::CameraShakeRequest>(
        OWNER,
        "message.camera_shake_request",
    );
    registrar.clear_message_on_rollback::<crate::camera_ease::FinishZoomRequest>(
        OWNER,
        "message.finish_zoom_request",
    );
    // A component of the session root, republished by each asking domain
    // every tick from state that is itself registered.
    registrar.declare_rollback_derived_component::<crate::camera_ease::RoomZoomRequests>(
        OWNER,
        "derived.room_zoom_requests",
        "the zoom each live room's gameplay asks for, republished each tick",
    );
    // A gravity cycle is a request from outside the simulation (a dev hotkey,
    // the menu); an abandoned branch's request must not replay after a rewind.
    // The host-intent ledger raises it again on each simulation of its tick.
    registrar.clear_message_on_rollback::<crate::gravity::AmbientGravityRequest>(
        OWNER,
        "message.ambient_gravity_request",
    );
}
