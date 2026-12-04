//! The engine floor's own rollback declarations.
//!
//! ⭐⭐ WHY THE FLOOR DECLARES ITS OWN, and it was an open judgement rather than
//! an oversight. The runtime IS the engine composition and these are not a
//! foreign domain's types, so "the composition may declare the floor's state" is
//! a defensible reading — but `ambition_time` is equally a floor crate and has
//! declared its own since 2026-08-26. Two floor crates answering the same
//! question differently is the split the federation exists to end, and the
//! hand-kept list had already grown a duplicate row nobody noticed
//! (`QuestAdvanceRequested`, twice, twenty lines apart, silently deduped). A list
//! nobody owns grows rows nobody notices; that is the argument as a defect rather
//! than as a principle.
//!
//! ⭐ AND THE PAYOFF IS COMPILER-VISIBLE: a new body-cluster component's
//! registration is now an obligation next to the type, not a thing to remember in
//! a distant crate.
//!
//! ⛔ THE STABLE NAMES DO NOT MOVE. They are identities on the wire, not
//! addresses, so relocating a declaration is not a schema change — only the OWNER
//! string moves, from the composition to the crate that defines the types. Same
//! rule the clock's move and `ambition_persistence`'s followed.

use crate::snapshot::RollbackRegistrar;

const OWNER: &str = env!("CARGO_PKG_NAME");

pub fn register_rollback_state<R>(registrar: &mut R)
where
    R: RollbackRegistrar,
{    registrar.rollback_component_canonical::<crate::body_clusters::ActorSurfaceState>(
        OWNER,
        "actor.surface_state",
    );

    use crate::body_clusters as bc;

    // The live room root's geometry (OW1 cut 3: one root per live room).
    registrar.rollback_component_clone::<crate::RoomGeometry>(OWNER, "root.geometry");

    // Core body state.
    registrar
        .rollback_component_canonical::<bc::BodyAbilities>(OWNER, "body.abilities")
        .rollback_component_canonical::<bc::BodyGroundState>(OWNER, "body.ground")
        .rollback_component_canonical::<bc::BodyWallState>(OWNER, "body.wall")
        .rollback_component_canonical::<bc::BodyJumpState>(OWNER, "body.jump")
        .rollback_component_canonical::<bc::BodyDashState>(OWNER, "body.dash")
        .rollback_component_canonical::<bc::BodyFlightState>(OWNER, "body.flight")
        .rollback_component_canonical::<bc::BodyBlinkState>(OWNER, "body.blink")
        .rollback_component_canonical::<bc::BodyDodgeState>(OWNER, "body.dodge")
        .rollback_component_canonical::<bc::BodyShieldState>(OWNER, "body.shield")
        .rollback_component_canonical::<bc::BodyRestartLatch>(OWNER, "body.restart_latch")
        .rollback_component_canonical::<bc::BodyActionBuffer>(OWNER, "body.action_buffer")
        .rollback_component_canonical::<bc::BodyBaseSize>(OWNER, "body.base_size")
        .rollback_component_canonical::<crate::frame::EnvironmentalProfileRequest>(OWNER, "body.profile_request")
        .rollback_component_canonical::<crate::player_state::BodyForms>(OWNER, "body.forms")
        .rollback_component_canonical::<bc::SweepSample>(OWNER, "body.sweep_sample")
        .rollback_component_canonical::<crate::resources::ActorResources>(OWNER, "body.resources")
        .rollback_component_canonical::<crate::effects::BodyEffects>(OWNER, "body.effects");

    // Per-body state a live match lands on, and the body's own shape.
    registrar
        .rollback_component_canonical::<crate::geometry::CenteredAabb>(OWNER, "actor.centered_aabb")
        .rollback_component_canonical::<bc::BodyModeState>(OWNER, "actor.body_mode")
        .rollback_component_canonical::<bc::BodyLedgeState>(OWNER, "actor.ledge")
        .rollback_component_canonical::<bc::DepthPlane>(OWNER, "body.depth_plane")
        .rollback_component_canonical::<bc::Unmirrored>(OWNER, "body.unmirrored")
        .rollback_component_canonical::<crate::MotionModel>(OWNER, "actor.motion_model");
    // The movement step publishes these facts, and the brains read them BEFORE
    // the next movement step (a running body reads the reach of its dash
    // attack). So a rewind must bring back the value of the previous step: a
    // value the abandoned timeline left is not this timeline's
    // (SHOT-END-REPLAY: a replay read `running` from the future and chose
    // another mode).
    registrar.rollback_component_clone_probed::<crate::BodyMotionFacts>(
        OWNER,
        "actor.body_motion_facts",
        crate::BodyMotionFacts::rollback_probe,
    );

    // Value-bearing bookkeeping a recreated entity cannot re-derive.
    registrar.rollback_component_clone::<bc::AbilityBase>(OWNER, "body.ability_base");
    // The feel the worn character authors. Wearing another character inserts,
    // replaces or removes it, so it changes with rewound state.
    registrar.rollback_component_clone_probed::<bc::AuthoredMovementTuning>(
        OWNER,
        "body.authored_movement_tuning",
        |tuning| (u64::from(tuning.0.gravity.to_bits()) << 32) | u64::from(tuning.0.run_accel.to_bits()),
    );

    registrar.declare_rollback_derived_component::<crate::BodyFrameOutput>(
        OWNER,
        "derived.player_body_frame_output",
        "republished by body integration every simulation frame",
    );
    registrar.declare_rollback_derived_component::<crate::movement::SettledMotion>(
        OWNER,
        "derived.settled_motion",
        "the kernel checks the restored inputs before it reuses the result",
    );

    // DECLARED DERIVED — not state, and each says what rebuilds it.
    registrar
        .declare_rollback_derived_component::<bc::BodyEnvironmentContact>(
            OWNER,
            "derived.body_environment_contact",
            "rewritten every movement step from body geometry and the live world",
        )
        .declare_rollback_derived_component::<crate::ability_projection::AbilityContributions>(
            OWNER,
            "derived.ability_contributions",
            "each source rewrites its own key from its own state before integration every tick",
        )
        .declare_rollback_derived_resource::<crate::control_frame::ControlFrame>(
            OWNER,
            "derived.control_frame",
            "per-tick input frame regenerated from the synchronized input stream",
        );
}
