//! Engine-generic per-frame player lifecycle and its host extension slots.
//! Hosts order against semantic sets here rather than runtime leaf systems.

use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
use ambition_platformer2d_shared_tangle::schedule::{gameplay_suspended, GameplayGated};
use ambition_platformer2d_shared_tangle::schedule::{
    Platformer2dSimulationPhase, PlayerInputSet, PlayerSimulationSet,
};

/// Registers the engine-generic player frame for windowed and headless hosts.
pub struct PlayerSchedulePlugin;

impl Plugin for PlayerSchedulePlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        ambition_platformer2d_session::participants::require_participants_on_session_root(app);
        // The hard-fall shake is a request; its channel may arrive before the
        // engine group that registers it.
        app.add_message::<ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest>();
        app.add_systems(sim, crate::body_feedback::emit_body_movement_feedback
            .in_set(GameplayGated)
            .in_set(PlayerSimulationSet::PostPossession));
        // Crushing C1: this tick's obstructions, once bodies have stepped.
        app.init_resource::<crate::obstructions::TickObstructions>();
        // C4: each pinched body answers by its resistance (the default,
        // rigid, takes nothing).
        app.add_systems(sim, (crate::obstructions::publish_tick_obstructions,
                crate::obstructions::respond_to_obstructions,
                crate::obstructions::recover_squashed_bodies).chain()
            .in_set(GameplayGated)
            .in_set(PlayerSimulationSet::PostPossession));
        app.add_systems(sim, crate::trains::crush_in_the_works
            .in_set(GameplayGated)
            .in_set(PlayerSimulationSet::PostPossession));
        // The game's one-way rule on each room's world, before bodies step.
        app.add_systems(sim, crate::obstructions::apply_one_way_rule
            .in_set(ambition_platformer2d_shared_tangle::schedule::SimClockHead)
            .after(crate::sim_clock::world_time::SimDtMirrored));
        // Which ticks each render frame stepped, for presentation readers
        // that must tell a rewind's restated messages from new ones.
        app.init_resource::<ambition_time::SteppedTicks>();
        app.add_systems(First, ambition_time::clear_stepped_ticks);
        // The time of day the clock head turns (still without a `DayCycle`).
        app.init_resource::<ambition_time::DayClock>();
        // A rollback session reads it on its first frame, before a script selects a weather.
        app.init_resource::<ambition_time::weather::WeatherChanges>();
        // The time of day is session-relative, as the tick is.
        ambition_platformer2d_shared_tangle::lifecycle::declare_session::<ambition_time::TimeDomain>(app);
        app.register_required_components_with::<ambition_platformer2d_shared_tangle::markers::PlayerEntity, ambition_platformer2d_core::CenteredAabb>(
            || ambition_platformer2d_core::CenteredAabb::new(ambition_platformer2d_core::Vec2::ZERO, ambition_platformer2d_core::Vec2::ZERO),
        );
        // Every player body carries the same published silhouette used by other bodies.
        // The default is unpublished, not intangible: consumers fall back to the coarse
        // box until the publisher supplies this tick's authored volumes.
        app.register_required_components::<ambition_platformer2d_shared_tangle::markers::PlayerEntity, ambition_combat::components::DamageableVolumes>();

        // Snapshot time before input: suspension first zeros the clock target, then
        // `refresh_world_time` publishes one coherent `sim_dt` for the frame.
        app.add_systems(
            sim,
            (
                // THE TIMELINE, first thing in the step: every system below
                // this line — and every hash or recorded input frame — belongs
                // to the tick this names. Unconditional: a suspended world
                // still advances its timeline, it just moves zero sim seconds.
                ambition_time::advance_sim_tick,
                ambition_time::record_stepped_tick,
                ambition_time::time_control::apply_suspended_time_scale_system
                    .run_if(gameplay_suspended),
                ambition_time::refresh_world_time,
                // Mirror the freshly-snapshotted `WorldTime::sim_dt()` into
                // the runtime crate's neutral `SimDt` so every downstream
                // runtime system (gravity / zones / orient-roll) reads scaled
                // dt without a sandbox dependency.
                crate::sim_clock::world_time::mirror_sim_dt_into_runtime
                    .in_set(crate::sim_clock::world_time::SimDtMirrored),
            )
                .chain()
                .in_set(ambition_platformer2d_shared_tangle::schedule::SimClockHead),
        );
        // The time of day turns by this step's sim seconds (a game with no
        // `DayCycle` has no day), once the step's time is published.
        app.add_systems(
            sim,
            ambition_time::advance_day_clock
                .in_set(ambition_platformer2d_shared_tangle::schedule::SimClockHead)
                .after(crate::sim_clock::world_time::SimDtMirrored),
        );
        // A developer's jump of the time of day is a host intent, so each
        // simulation of its tick makes the same jump.
        app.add_plugins(ambition_platformer2d_shared_tangle::host_intents::HostIntentPlugin::<
            ambition_time::ClockAdvanceRequest,
        >::default());
        app.add_systems(
            sim,
            crate::world_facts::apply_clock_advance_requests
                .run_if(ambition_platformer2d_core::a_message_waits::<ambition_time::ClockAdvanceRequest>)
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplaySimulationRoot)
                .after(ambition_platformer2d_shared_tangle::host_intents::release_every_host_intent)
                .before(Platformer2dSimulationPhase::CoreSimulation),
        );
        app.add_plugins(ambition_platformer2d_shared_tangle::host_intents::HostIntentPlugin::<
            ambition_authored_logic::AskedLine,
        >::default());
        app.add_systems(
            sim,
            crate::story_requests::apply
                .run_if(ambition_platformer2d_core::a_message_waits::<ambition_authored_logic::AskedLine>)
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplaySimulationRoot)
                .after(ambition_platformer2d_shared_tangle::host_intents::release_every_host_intent)
                .before(Platformer2dSimulationPhase::CoreSimulation),
        );

        // Consume clock requests after every producer in the frame. `WorldTime` is still
        // refreshed at the next frame head, while requests produced this frame are not
        // left pending across the frame boundary. Suspended gameplay uses the zero-scale path.
        app.add_systems(
            sim,
            (
                crate::sim_clock::time_control::emit_primary_observer_time_intent
                    .in_set(GameplayGated),
                ambition_time::time_control::apply_clock_scale_requests
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_time::time_control::ClockScaleRequest>)
                    .in_set(GameplayGated),
                crate::sim_clock::time_control::smooth_sim_clock_toward_target_system
                    .in_set(GameplayGated),
                ambition_time::time_control::apply_clock_reset_requests
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_time::time_control::ClockResetRequest>)
                    .in_set(GameplayGated),
            )
                .chain()
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplaySimulationRoot)
                .after(Platformer2dSimulationPhase::ResetProcessing)
                .before(Platformer2dSimulationPhase::FeatureViewSync),
        );

        // The dev-tools DOMAIN set (its systems live in `DevToolsSimPlugin`;
        // decision #9: the assembly orders sets, never dev leaf systems).
        // ── PlayerInput, part B: input → controlled subject → brains ──────
        //
        // The host's reset/replay pair slots into the A→B gap (module docs).
        app.add_systems(
            sim,
            (
                // Input timers and interaction consume the `WorldTime` snapshot refreshed at the
                // head of this schedule, then feed the normal input routing window.
                // A room cooldown, body reactions, and seat gestures use the
                // current time snapshot. Each has its own state owner.
                // The sandbox reset runs before `InputTimersAdvanced`.
                (
                    ambition_platformer2d_actor::control::tick_room_transition_cooldown
                        .run_if(ambition_platformer2d_actor::control::input_systems::a_room_cooldown_runs),
                    (
                        ambition_platformer2d_actor::body::advance_body_reactions,
                        crate::room_schedule::hold_crossing_bodies,
                    ).chain(),
                    ambition_platformer2d_actor::control::derive_slot_direction_gestures,
                )
                    .in_set(ambition_platformer2d_actor::control::InputTimersAdvanced)
                    .in_set(GameplayGated)
                    .after(ambition_time::refresh_world_time)
                    .in_set(ambition_input::InputSet::Route),
                ambition_platformer2d_actor::control::interaction_input_system
                    .in_set(ambition_platformer2d_actor::control::InteractionInputBuffered)
                    .in_set(GameplayGated)
                    .after(ambition_time::refresh_world_time),
                // Portal input stays owned by `PortalPlugin`. Resolve the body driven by each
                // `DrivingParticipant`; the host has already committed `SlotControls` for all
                // seats. Mirror the primary slot only for consumers of the legacy `ControlFrame`
                // surface.
                (
                    ambition_platformer2d_actor::control::possession::resolve_controlled_subject,
                    ambition_platformer2d_actor::control::publish_seat_controls_when_nobody_else_does
                        .in_set(ambition_characters::control::PrimarySlotInputCommit),
                    //  and the MIRROR, once, for every host. `ControlFrame`
                    // is seat zero's output now; the forensic trace codec and the
                    // harness's action encoder read it, and they must be able to
                    // whatever clock the composition runs on.
                    crate::input::mirror_primary_slot_to_control_frame,
                )
                    .chain(),
            )
                .chain()
                .in_set(PlayerInputSet::Device),
        );

        // IN1: the admitted cut. Recording here keeps what reset, gestures and interaction
        // later spend or rewrite; a replay injects at the same seam and those stages run again.
        app.configure_sets(
            sim,
            crate::input_stream::AdmittedSeatInput
                .in_set(Platformer2dSimulationPhase::PlayerInput)
                .after(crate::input_sampling::LocalInputPublication)
                .before(crate::sandbox_reset::RoomReplayAdmission)
                .before(PlayerInputSet::Device),
        );
        app.add_systems(
            sim,
            crate::input_stream::record_input_stream
                .run_if(crate::input_stream::input_stream_recording)
                .in_set(crate::input_stream::AdmittedSeatInput),
        );

        // Resolve the persona before body-control consumers. The match's seat
        // terms are published first, in the vocabulary the persona reads.
        app.init_resource::<ambition_combat::worn_kit::SeatTermsBook>();
        app.add_systems(
            sim,
            (
                ambition_match::publish_seat_terms,
                ambition_platformer2d_actor::avatar::apply_worn_character_gameplay,
            )
                .chain()
                .in_set(PlayerInputSet::Persona),
        );
        // Rebuild granted actions after the persona phase.
        app.add_systems(
            sim,
            ambition_combat::hand::reconcile_effective_repertoire
                .in_set(ambition_combat::hand::EffectiveRepertoireReconciled)
                .after(PlayerInputSet::Persona)
                .in_set(Platformer2dSimulationPhase::PlayerInput),
        );
        app.add_systems(
            sim,
            ambition_platformer2d_actor::control::tick_controlled_brains
                .in_set(ambition_platformer2d_actor::control::ControlledBrainTick)
                .in_set(PlayerInputSet::Brain),
        );
        // Body mode consumes finished participant and autonomous control before integration.
        app.add_systems(
            sim,
            ambition_platformer2d_actor::body_mode::update_body_mode
                .in_set(PlayerInputSet::BodyMode),
        );
        // Causal recording runs in the simulation schedule after the frame stamp so
        // replay state and publisher timing refer to the same simulation frame.
        #[cfg(feature = "causal")]
        app.add_systems(
            sim,
            (
                crate::causal::stamp_causal_frame,
                (
                    crate::causal::record_execution_identity,
                    // Observe movement intent after the brain. The observer is read-only so
                    // instrumentation cannot perturb rollback state.
                    crate::causal::record_player_movement_intent
                        .after(ambition_platformer2d_actor::control::ControlledBrainTick),
                )
                    .in_set(crate::causal::RecordingSet::Publish),
            )
                .chain()
                .in_set(PlayerInputSet::Brain),
        );
        // The body recorders, each where it reads what it explains.
        #[cfg(feature = "causal")]
        {
            use ambition_platformer2d_shared_tangle::schedule::{CombatSet, WorldPrepSet};
            app.add_systems(
                sim,
                (
                    // After publication and before the control gate: it reads
                    // this tick's published `ActorControl`, not the previous
                    // tick's frame and not the gated one.
                    crate::causal::record_body_control_frame
                        .after(ambition_platformer2d_shared_tangle::schedule::ActorDecisionSet::Publish)
                        .before(PlayerInputSet::ControlGate),
                    // Movement operations are published during integration; no
                    // ordering against post-integration projection.
                    crate::causal::record_movement_operations.in_set(WorldPrepSet::AfterIntegrate),
                    // `Settle` reads this tick's damage outcome rather than
                    // producing it, which is what an explanation of it is.
                    (crate::causal::record_hit_resolutions, crate::causal::record_hit_reactions)
                        .chain()
                        .in_set(CombatSet::Settle),
                ),
            );
        }
        app.add_systems(
            sim,
            (
                // ⛔⛔ ONE SAMPLE-THEN-BLANK, AND THIS IS THE ONE (D202).
                //
                // Sampling reads the captive's mash out of the frame; blanking is
                // what takes it away. The pair used to exist TWICE — once here
                // and once in `WorldPrepSet::BeforeIntegrate` — because this set
                // ran BEFORE autonomous control was published and could not gate
                // it. That was correct only by an invariant nothing enforced: the
                // first blank was what stopped the second sampler crediting the
                // same human press, so deleting either blank doubled a held
                // human's escape rate in silence.
                //
                // ⇒ this whole SET now runs in `WorldPrep`, after BOTH
                // publications, so one copy gates every body in the world. The
                // pair moved back into it from `BeforeIntegrate` because a scripted
                // body must be blanked BEFORE the gate consumers below read its
                // frame — see `configure_actor_decision_phases`.
                ambition_combat::capture::systems::sample_capture_escape.run_if(ambition_combat::capture::a_capture_stands).in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::Captures)),
                // The captor's stick, read for the throw edge. Beside the
                // captive's escape sampling because both are the RULESET's
                // reading of a capture's inputs, and both are scoped by asking
                // for `SmashHoldState`.
                ambition_combat::capture::systems::arm_smash_throw_edge.run_if(ambition_combat::capture::a_capture_stands).in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::Captures)),
                ambition_platformer2d_actor::control::blank_scripted_control_frames
                    .run_if(any_with_component::<ambition_characters::control::ControlHolds>
                        .or_else(any_with_component::<ambition_platformer2d_actor::body::furniture::FurnitureUse>)),
                ambition_combat::capture::systems::restrict_captor_control.run_if(ambition_combat::capture::a_capture_stands).in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(ambition_platformer2d_shared_tangle::capability::Capability::Captures)),
                // ActionSet gates the generic resolver, but the body shield,
                // slash/recoil, and charge-projectile paths still read raw control.
                // Sanitize those direct verbs from the same worn kit before any
                // simulation/effects phase consumes them.
                ambition_platformer2d_actor::control::gate_body_control
                    .in_set(ambition_platformer2d_actor::control::BodyControlGate),
                // A folded `bubble_shield` special MOVE forces `shield_held` for
                // its duration, so pressing Special raises the ONE shield through
                // the same kernel path a held guard does. After the gate, which
                // keeps the persona's shield verb alive.
                ambition_platformer2d_actor::avatar::sustain_bubble_shield,
            )
                .chain()
                .in_set(PlayerInputSet::ControlGate),
        );

        // A rule that reads what the gate accepted runs after the gate and
        // before the body integrates the frame, in the gate's phase.
        app.configure_sets(
            sim,
            ambition_platformer2d_actor::control::AcceptedControlReaders
                .in_set(Platformer2dSimulationPhase::WorldPrep)
                .after(ambition_platformer2d_actor::control::BodyControlGate)
                .before(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::Integrate),
        );

        // The content dialogue-followup slot lives in PlayerInput; the HOST
        // adds the consumer-relative edge (`.before(its replay consumer)`) —
        // the engine only gives the slot its phase home.
        app.configure_sets(
            sim,
            ambition_platformer2d_shared_tangle::lifecycle::ContentDialogueFollowupSet
                .in_set(Platformer2dSimulationPhase::PlayerInput),
        );

        // Universal-brain effects resolver — AFTER `WorldPrep` so it observes
        // THIS frame's actor `ActorControl` (the actor/boss brain ticks run in
        // WorldPrep), and before `PlayerSimulation`/`Combat` where the
        // consumers spawn hitboxes/projectiles, same frame.
        app.add_systems(
            sim,
            (
                ambition_combat::action_emission::emit_brain_action_messages,
                ambition_combat::action_emission::emit_player_projectile_tick_messages,
                ambition_combat::extension::reaction::press_parry_answers
                    .run_if(any_with_component::<ambition_combat::extension::reaction::PressedAnswers>),
            )
                .chain()
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplaySimulationRoot)
                .after(Platformer2dSimulationPhase::WorldPrep)
                .before(Platformer2dSimulationPhase::PlayerSimulation),
        );
        // The count of the tick's actions, after the last of their writers (a
        // move's timed event, a held gun's shot): the channel
        // is cleared on a rewind, so a reader before a writer misses its
        // message (the in-tick contract, `in_tick_messages`).
        app.add_systems(
            sim,
            ambition_combat::action_emission::observe_brain_action_counter
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplaySimulationRoot)
                .after(Platformer2dSimulationPhase::ResetProcessing)
                .before(Platformer2dSimulationPhase::FeatureViewSync),
        );

        // Possession transfers each seat to its driven body. The home body is inert.
        app.add_systems(
            sim,
            (
                ambition_platformer2d_actor::control::possession::possession_trigger_system
                    .in_set(GameplayGated),
                ambition_platformer2d_actor::control::possession::release_possession_if_target_lost.run_if(
                    |state: bevy::prelude::Res<ambition_platformer2d_actor::control::possession::PossessionState>| {
                        state.any_possessed()
                    },
                ),
                // Reproject body custody after possession settles. It remains ungated so room
                // transitions can read settled residency while gameplay is suspended.
                ambition_platformer2d_actor::body_custody::project_body_custody
                    //  the LABEL the item domain orders against, and it is
                    // on the system rather than on `Possession` because what the
                    // item chain depends on is body custody being SETTLED, not
                    // possession having happened. See `BodyCustodySettled`.
                    .in_set(ambition_platformer2d_shared_tangle::lifecycle::BodyCustodySettled),
                // Reproject `DrivingParticipant` from settled possession state so later systems
                // can query control authority without depending on the brain representation.
                ambition_platformer2d_actor::control::project_driving_participant,
            )
                .chain()
                .in_set(PlayerSimulationSet::Possession),
        );
        // Where a persistent character was left (Q38): beside the item
        // producer, and before the custody projection retracts the `InCustody`
        // row that is the evidence the body was carried.
        app.add_systems(
            sim,
            ambition_platformer2d_construction::whereabouts::record_placed_bodies
                .in_set(ambition_platformer2d_shared_tangle::schedule::ResidencyStep::Record),
        );
        // And where a population occurrence lives away from the room that
        // authored it (Q38): the custody projection holds it as carried, so
        // its home room does not build it a second time while it lives.
        app.init_resource::<ambition_platformer2d_shared_tangle::lifecycle::AwayFromAuthoredRoom>();
        app.add_systems(
            sim,
            ambition_platformer2d_construction::whereabouts::record_bodies_away_from_home
                .in_set(ambition_platformer2d_shared_tangle::schedule::ResidencyStep::Record),
        );
        // The damage policy the simulation reads changes only through the
        // mechanical-edit chain, before the timeline advances. A settings
        // change stops and rebases a local timeline, or waits behind a foreign
        // one, so no resimulated frame reads a policy its timeline did not
        // have. See `ambition_damage::ProposedPlayerDamagePolicy`.
        app.init_resource::<ambition_damage::PlayerDamagePolicy>();
        app.init_resource::<ambition_damage::ProposedPlayerDamagePolicy>();
        app.init_resource::<ambition_platformer2d_core::PendingMechanicalEdits>();
        app.add_systems(
            bevy::app::PreUpdate,
            (
                ambition_damage::propose_player_damage_policy
                    .in_set(ambition_platformer2d_core::MechanicalEditSet::Propose),
                ambition_damage::publish_player_damage_policy
                    .in_set(ambition_platformer2d_core::MechanicalEditSet::Publish),
            ),
        );
        // ⛔⛤ **THE FEEL-TUNING EDITOR ROAD, `Q120`'s FIFTH — AND IT REGISTERS
        // HERE BECAUSE `ambition_dev_tools` DOES NOT DEPEND ON `ambition_combat`.**
        // Adding that edge to reach one resource would be dependency convenience
        // wearing ownership's clothes; `MechanicalEditSet` is published by
        // `ambition_platformer2d_core`, so this composes into the same
        // Propose→Admit→Publish chain the other four use without it.
        //
        // The inspector edited `FeelTuning` DIRECTLY until
        // 2026-09-14 — the resource deterministic simulation reads, with no
        // proposal, no admission and no rebase. See
        // `ambition_combat::feel::EditableFeelTuning`.
        {
            let seeded = app
                .world()
                .get_resource::<ambition_combat::feel::FeelTuning>()
                .copied()
                .unwrap_or_default();
            app.insert_resource(ambition_combat::feel::EditableFeelTuning(seeded));
        }
        app.add_systems(
            bevy::app::PreUpdate,
            (
                ambition_combat::feel::propose_editable_feel_tuning
                    .in_set(ambition_platformer2d_core::MechanicalEditSet::Propose),
                ambition_combat::feel::publish_editable_feel_tuning
                    .in_set(ambition_platformer2d_core::MechanicalEditSet::Publish),
            ),
        );
        app.add_systems(
            sim,
            (
                ambition_damage::apply_player_hit_events
                    .in_set(
                        ambition_damage::PlayerHitResolutionSet,
                    )
                    .in_set(GameplayGated),
                // Kernel deaths bypass hit resolution, so publish their death fact here after
                // movement has flagged the reset. This remains ungated so suspended dialogue
                // cannot swallow a pit/drown/tile-hazard death.
                ambition_platformer2d_actor::avatar::publish_kernel_reset_death,
                // Open the out-of-play window in the death frame so later simulation stops acting
                // on the body. Tick it in the same chain; a zero-length interlude closes immediately.
                ambition_platformer2d_session::death::open_death_interlude
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::death_rules::ActorDiedMessage>),
                ambition_combat::death_rules::tick_death_interlude
                    .run_if(bevy::prelude::any_with_component::<ambition_combat::death_rules::DeathInterlude>),
            )
                .chain()
                .in_set(PlayerSimulationSet::Outcome),
        );
        // A death drawn (PLAYER-DEATH): after the window opens, so it reads the
        // same death message the window did; the arrival once the restart has
        // taken `OutOfPlay` off.
        app.add_systems(
            sim,
            (
                crate::death_look::draw_death_departures
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::death_rules::ActorDiedMessage>)
                    .after(ambition_platformer2d_session::death::open_death_interlude),
                crate::death_look::draw_death_arrivals,
            )
                .in_set(PlayerSimulationSet::Outcome),
        );
        // A death's fee (PLAYER-DEATH): owed from the same death message, taken
        // once the body is back in play, and its coins kept in the world.
        app.init_resource::<crate::death_fee::DeathFees>();
        ambition_platformer2d_shared_tangle::lifecycle::declare_session::<crate::death_fee::DeathFeesDomain>(app);
        ambition_durable_sections::DurableSectionApp::durable_section::<crate::death_fee::DeathFeesSection, _, _>(
            app,
            crate::death_fee::mirror_death_fees,
            crate::death_fee::restore_death_fees,
        );
        app.add_systems(
            ambition_platformer2d_shared_tangle::lifecycle::CheckpointDomainApply,
            crate::death_fee::forget_death_fees_on_fresh_run
                .run_if(resource_exists::<ambition_platformer2d_shared_tangle::lifecycle::FreshRunRestore>),
        );
        app.init_resource::<ambition_platformer2d_world::platforms::timetable::TrainsSeen>();
        // A rewound room puts back the fees and parcels it changed after the
        // tick it was saved at (ISL-2d).
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_log::<crate::death_fee::DeathFeesInRooms>(app);
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.death_fees_in_rooms",
            crate::death_fee::retract_room_death_fees,
        );
        app.add_systems(
            sim,
            (
                crate::death_fee::owe_death_fees
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_combat::death_rules::ActorDiedMessage>)
                    .after(ambition_platformer2d_session::death::open_death_interlude),
                crate::death_fee::take_death_fees,
                crate::death_fee::place_death_parcels,
            )
                .chain()
                .in_set(PlayerSimulationSet::Outcome),
        );
        // Close the death interlude next frame immediately before replay consumption.
        // `RoomReplayRequested` is cleared on rollback, so request production and consumption
        // must share a resimulated frame and be derived only from snapshot state. The death
        // window still opens on the original frame because `ActorDiedMessage` is also cleared.
        app.add_systems(
            sim,
            ambition_platformer2d_session::death::close_death_interlude
                .run_if(bevy::prelude::any_with_component::<ambition_combat::death_rules::DeathInterlude>)
                .in_set(Platformer2dSimulationPhase::PlayerInput)
                .before(crate::sandbox_reset::RoomReplayAdmission),
        );
        // A menu's leave retires a participant through the host-intent ledger,
        // before a Start on the same tick could join it again.
        app.add_plugins(ambition_platformer2d_shared_tangle::host_intents::HostIntentPlugin::<
            ambition_platformer2d_session::leave::ParticipantLeaveRequested,
        >::default());
        app.add_systems(
            sim,
            ambition_platformer2d_session::leave::retire_leaving_participants
                .in_set(Platformer2dSimulationPhase::PlayerInput)
                .after(ambition_platformer2d_shared_tangle::schedule::PlayerInputSet::Device)
                .before(ambition_platformer2d_session::join::seat_a_joining_participant),
        );
        app.add_plugins(ambition_platformer2d_shared_tangle::host_intents::HostIntentPlugin::<
            ambition_platformer2d_session::join::ChooseHome,
        >::default());
        app.add_systems(
            sim,
            ambition_platformer2d_session::join::change_home_at_safety
                .in_set(Platformer2dSimulationPhase::PlayerInput)
                .after(ambition_platformer2d_session::leave::retire_leaving_participants)
                .before(ambition_platformer2d_session::join::seat_a_joining_participant),
        );
        // Start admits an unjoined participant before character projection.
        app.add_systems(
            sim,
            ambition_platformer2d_session::join::seat_a_joining_participant
                .in_set(Platformer2dSimulationPhase::PlayerInput)
                .after(ambition_platformer2d_shared_tangle::schedule::PlayerInputSet::Device)
                .before(ambition_platformer2d_shared_tangle::schedule::PlayerInputSet::CharacterProjection),
        );
        // Every respawn in the workspace announces itself through the derived
        // `BodyRestarted`, so returning a body to play needs no line at any of
        // the call sites that bring one back.
        app.add_observer(
            ambition_platformer2d_session::death::clear_out_of_play_on_restart,
        );

        // Presentation timers decay even while gameplay is suspended.
        app.add_systems(
            sim,
            ambition_platformer2d_actor::control::cleanup_timers_system
                .in_set(Platformer2dSimulationPhase::PresentationSync),
        );
    }
}
