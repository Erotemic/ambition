//! Runtime phase order and shared simulation gates.

use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::lifecycle::simulation_authorized;
use ambition_platformer2d_shared_tangle::schedule::{
    gameplay_allowed, CombatSet, DialogueStopsTheWorld, GameMode, GameplayGated, GameplaySimulationRoot,
    Platformer2dSimulationPhase, PlayerInputSet, PlayerSimulationSet, RoomTransitionSet,
    SimScheduleExt, WorldPrepSet,
};

/// Run condition of [`GameplayGated`] and of the portal sets: gameplay is
/// allowed, and no scene holds the world still for a talk that it opened
/// (`WorldInTalk::Waits`). The second is asked of the conversation, which
/// rewinds; the mode does not.
pub(crate) fn gameplay_goes_on(
    mode: Res<State<GameMode>>,
    dialogue_policy: Option<Res<DialogueStopsTheWorld>>,
    #[cfg(feature = "dialogue")] conversation: Option<Res<ambition_conversation::ActiveConversation>>,
) -> bool {
    #[cfg(feature = "dialogue")]
    if *mode.get() == GameMode::Dialogue
        && conversation.is_some_and(|conversation| conversation.conversations().any(|live| live.staged))
    {
        return false;
    }
    gameplay_allowed(mode, dialogue_policy)
}

/// Configure the chained ordering between [`Platformer2dSimulationPhase`] variants.
///
/// Within `CoreSimulation`:
/// `WorldPrep → PlayerInput → PlayerSimulation → RoomTransition →
/// Combat → PresentationSync`. The six sub-sets are nested in
/// `CoreSimulation` so `.before/.after(CoreSimulation)` covers them
/// transitively.
///
/// Top-level chain after `CoreSimulation`:
/// `FeatureCollection → FeatureInteraction →
/// EncounterSimulation → Cutscene → GameplayEffects → Progression`.
///
/// `ResetProcessing` and `Trace` are tail consumers — they observe
/// state after the main sim has resolved, so they're each configured
/// `.after(CoreSimulation)` without joining the chain.
///
/// `PresentationVisualSync` is the one presentation-side set in the list; it is configured
/// alongside the sim so that in frame-stepped mode it keeps its `.after(FeatureViewSync)` edge.
///
/// [`SimSchedule`]: ambition_platformer2d_shared_tangle::schedule::SimSchedule
pub fn configure_platformer2d_simulation_phases(app: &mut App) {
    let sim = app.sim_schedule();

    // THE session gate. Every Platformer2dSimulationPhase variant is nested inside
    // `GameplaySimulationRoot` below, so this ONE condition puts the whole
    // gameplay simulation (tick timeline included) to sleep at frontend routes
    // in session-gated hosts, and is inert everywhere else
    // (see `simulation_authorized`).
    app.configure_sets(sim, GameplaySimulationRoot.run_if(simulation_authorized));

    // THE MODE gate, and it is a DIFFERENT question from the session gate above:
    // `simulation_authorized` asks whose simulation this is, `gameplay_allowed`
    // asks whether the mode is one that simulates at all. It was attached to 84
    // systems one at a time, which is 84 evaluations of one answer per run;
    // here it is evaluated once. `portal_schedule.rs` already did this for its
    // own four sets — this is that pattern applied to the rest.
    app.configure_sets(sim, GameplayGated.run_if(gameplay_goes_on));
    app.configure_sets(
        sim,
        (
            Platformer2dSimulationPhase::CoreSimulation,
            Platformer2dSimulationPhase::FeatureCollection,
            Platformer2dSimulationPhase::FeatureInteraction,
            Platformer2dSimulationPhase::EncounterSimulation,
            Platformer2dSimulationPhase::Cutscene,
            Platformer2dSimulationPhase::GameplayEffects,
            Platformer2dSimulationPhase::Progression,
            Platformer2dSimulationPhase::ResetProcessing,
            Platformer2dSimulationPhase::FeatureViewSync,
            Platformer2dSimulationPhase::PresentationVisualSync,
            Platformer2dSimulationPhase::Trace,
        )
            .in_set(GameplaySimulationRoot),
    );

    // THE CLOCK, ahead of every phase that reads this tick's time.
    app.configure_sets(
        sim,
        ambition_platformer2d_shared_tangle::schedule::SimClockHead
            .in_set(GameplaySimulationRoot)
            .before(Platformer2dSimulationPhase::CoreSimulation),
    );

    // Sub-sets inside CoreSimulation, ordered.
    //
    // CONTROL-SEAM ORDERING: `PlayerInput` runs BEFORE `WorldPrep`. This is the slot-input
    // invariant — `PlayerInput` finalizes this frame's device input, publishes it into
    // `SlotControls`, and resolves `ControlledSubject`; only THEN does `WorldPrep` tick the
    // actor brains, bosses' among them (`tick_actor_brains`). So a possessed body
    // holding a seat reads THIS frame's input, not last frame's.
    app.configure_sets(
        sim,
        (
            Platformer2dSimulationPhase::PlayerInput,
            Platformer2dSimulationPhase::WorldPrep,
            Platformer2dSimulationPhase::PlayerSimulation,
            Platformer2dSimulationPhase::RoomTransition,
            Platformer2dSimulationPhase::Combat,
            Platformer2dSimulationPhase::PresentationSync,
        )
            .chain()
            .in_set(Platformer2dSimulationPhase::CoreSimulation),
    );

    // The phases INSIDE PlayerInput. Naming them changed no order — this is the
    // chain `register_player_input_systems` already had — but it turns "run after
    // the persona is built" from a leaf-system reference into a statement about a
    // phase. See `PlayerInputSet` for why that distinction cost a schedule cycle.
    app.configure_sets(
        sim,
        (
            PlayerInputSet::Device,
            PlayerInputSet::CharacterProjection,
            PlayerInputSet::PosedGeometry,
            PlayerInputSet::Persona,
            PlayerInputSet::Brain,
        )
            .chain()
            .in_set(Platformer2dSimulationPhase::PlayerInput),
    );
    // ⛔⛔ `ControlGate` AND `BodyMode` ARE NOT IN THIS PHASE, and they cannot
    // be. Both act on FINISHED control, and control is finished for a possessed
    // body here (`Brain`) but not for an autonomous one until
    // `ActorDecisionSet::Publish`, a whole phase later. A gate that ran here ran
    // BEFORE half the frames it exists to gate — which is exactly why every
    // restriction over control was registered TWICE (D202).
    //
    // ⇒ they are placed by `configure_actor_decision_phases`, in `WorldPrep`,
    // between the second publication and integration. The enum's own docs say so.

    app.configure_sets(
        sim,
        (
            RoomTransitionSet::Detect,
            RoomTransitionSet::Apply,
            RoomTransitionSet::Reset,
        )
            .chain()
            .in_set(Platformer2dSimulationPhase::RoomTransition),
    );

    // The movement anchor inside WorldPrep. Three placement sets around the one
    // movement system, NOT a decomposition of the chain — see `WorldPrepSet` for
    // why that restraint is deliberate.
    app.configure_sets(
        sim,
        (
            WorldPrepSet::BeforeIntegrate,
            WorldPrepSet::Integrate,
            WorldPrepSet::AfterIntegrate,
        )
            .chain()
            .in_set(Platformer2dSimulationPhase::WorldPrep),
    );
    // Every body's effective verbs, from its base and this tick's contributions.
    // Sources write their contribution in `BeforeIntegrate`; movement reads the
    // result in `Integrate`.
    app.add_systems(
        sim,
        ambition_platformer2d_core::project_body_abilities
            .after(WorldPrepSet::BeforeIntegrate)
            .before(WorldPrepSet::Integrate)
            .in_set(Platformer2dSimulationPhase::WorldPrep),
    );
    // A LABEL, not a chain position: see `WorldPrepSet::ContactDamage` for why
    // chaining it would add edges nobody chose.
    //
    // ⭐ ONE chosen edge, though, and it is the one contact damage actually
    // needs: it reads poses, so it runs after everything that writes them —
    // integration and the external constraints that follow it, the captive hold
    // among them. Stated at the SET.
    //
    // ⛔ NOT `.after(<one pose writer>)`. The dependency is on POSES BEING
    // SETTLED — a property of the whole phase — and naming one contributor to it
    // goes stale the moment another joins.
    app.configure_sets(
        sim,
        WorldPrepSet::ContactDamage
            .after(WorldPrepSet::AfterIntegrate)
            .in_set(Platformer2dSimulationPhase::WorldPrep),
    );

    // The travelled-path contract: carries, then the readers of the settled path.
    app.configure_sets(
        sim,
        (
            ambition_platformer2d_shared_tangle::schedule::BodyPathSet::Carry,
            ambition_platformer2d_shared_tangle::schedule::BodyPathSet::Constrain,
            ambition_platformer2d_shared_tangle::schedule::BodyPathSet::Contacts,
            ambition_platformer2d_shared_tangle::schedule::BodyPathSet::Crossing,
        )
            .chain()
            .in_set(Platformer2dSimulationPhase::PlayerSimulation),
    );
    // A wielded traversal (a blink, a dive, a recall) is a transit: it
    // collapses the body's record at the arrival. The contacts read the record
    // after it, so a body that blinks into a hazard is hit on the tick it
    // arrives. This order was stated only through the extension host's pull
    // port (a member of `WieldedAbilities` that is in `BodyPathSet::Carry`),
    // which is there for another reason. The cost of this direction: the path
    // a body travelled in the step before it blinked is not read by the ECS
    // hazards on that tick (LEVEL-BOX-READERS in the planning queue).
    app.configure_sets(
        sim,
        ambition_platformer2d_shared_tangle::schedule::BodyPathSet::Contacts
            .after(ambition_platformer2d_shared_tangle::schedule::ItemPickupSet::WieldedAbilities),
    );

    // Body feedback runs after possession and before outcome policy. Hosts can
    // add observers to the same phase.
    app.configure_sets(
        sim,
        (
            PlayerSimulationSet::Possession,
            PlayerSimulationSet::PostPossession,
            PlayerSimulationSet::Outcome,
        )
            .chain()
            .in_set(Platformer2dSimulationPhase::PlayerSimulation),
    );

    // The phases INSIDE Combat, plus the two content slots between them. Same
    // reasoning as `PlayerInputSet` above: this is the chain the combat schedule
    // already had, and naming it turns "run once damage has resolved" from a leaf
    // reference into a phase.
    app.configure_sets(
        sim,
        (
            CombatSet::Trigger,
            CombatSet::Playback,
            CombatSet::Materialize,
            CombatSet::Resolve,
            CombatSet::ContentFlavor,
            CombatSet::Settle,
        )
            .chain()
            .in_set(Platformer2dSimulationPhase::Combat),
    );
    // `ContentSpecials` sits INSIDE `Materialize` rather than between phases: a
    // boss special dispatched this frame must reach its content technique this
    // frame, and the effect executors that drain its output are in the same
    // phase. Nesting says that; an edge between phases would not.
    app.configure_sets(
        sim,
        CombatSet::ContentSpecials.in_set(CombatSet::Materialize),
    );

    // Top-level chain. ResetProcessing joins the main chain (rather
    // than floating off as a `.after(CoreSimulation)` tail) because
    // its work — despawn every RoomScopedEntity (every RoomVisual +
    // any future sim-only entities) plus feature sim entities, flip
    // the active room, re-spawn the start room — is exactly the kind
    // of feature-state mutation FeatureViewSync exists to observe.
    // Placing it BEFORE FeatureViewSync guarantees the cache reflects
    // the post-reset feature set on the reset frame, not one frame
    // later.
    app.configure_sets(
        sim,
        (
            Platformer2dSimulationPhase::CoreSimulation,
            Platformer2dSimulationPhase::FeatureCollection,
            Platformer2dSimulationPhase::FeatureInteraction,
            Platformer2dSimulationPhase::EncounterSimulation,
            Platformer2dSimulationPhase::Cutscene,
            Platformer2dSimulationPhase::GameplayEffects,
            Platformer2dSimulationPhase::Progression,
            Platformer2dSimulationPhase::ResetProcessing,
            // FeatureViewSync is the final sim-side tail; everything
            // that mutates ECS feature state — including
            // ResetProcessing — has already run.
            Platformer2dSimulationPhase::FeatureViewSync,
        )
            .chain(),
    )
    .configure_sets(
        sim,
        Platformer2dSimulationPhase::Trace
            .after(Platformer2dSimulationPhase::CoreSimulation),
    )
    // Presentation visual chain: must observe this frame's
    // FeatureViewIndex rebuild. Owning the ordering at the set level
    // means every system added to `PresentationVisualSync` inherits
    // the `.after(FeatureViewSync)` constraint without re-typing it
    // — and a test can hang a probe in the set to verify the
    // ordering survives.
    .configure_sets(
        sim,
        Platformer2dSimulationPhase::PresentationVisualSync
            .after(Platformer2dSimulationPhase::FeatureViewSync),
    );

    app.configure_sets(
        sim,
        ambition_input::InputSet::Route.before(ambition_characters::control::PrimarySlotInputCommit),
    );
}
