//! The daily lives of residents: what each one plans for its hours, where it
//! sits, sleeps and plays, whom it meets, what it knows, and the trips it goes
//! on with others.
//!
//! The actor kernel (`ambition_platformer2d_actor`) moves a body where it is
//! sent and does not name a life. It announces that direction takes a body over
//! ([`TakenOver`](ambition_platformer2d_actor::body::direction::TakenOver)),
//! and a life yields to it.

use ambition_platformer2d_actor::body::BodyStep;
use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;
use bevy::prelude::*;

pub mod activity;
pub mod expedition;
pub mod gathering;
pub mod knowledge;
pub mod life;
pub mod office;
pub mod performance;
pub mod property;
pub mod law;
mod rollback_registration;
pub mod seating;
pub mod social;

pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session.
pub struct NpcLivesDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for NpcLivesDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
    /// A new session's lives start from the book, not from the last session's
    /// ledger.
    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session.reset_with_each_session::<life::LifeLedger>();
        session.reset_with_each_session::<law::LawLedger>();
    }
}

/// Residents live their authored days.
pub struct NpcLivesPlugin;

impl Plugin for NpcLivesPlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        // A life plans and carries its plan out after its visit is settled,
        // so a step that arrived this tick is done this tick.
        app.init_resource::<crate::life::LifeBook>();
        app.init_resource::<crate::life::LifeLedger>();
        app.init_resource::<crate::social::SocialBook>();
        // A resident sees the harm a stimulus did before a rally reads who
        // saw it. The lives' group installs its own observer; the dispatch
        // names none of it.
        app.add_systems(
            sim,
            crate::social::observe_harm
                .after(BodyStep::HarmTaken)
                .before(BodyStep::AlliesRally)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::GameplayEffects),
        );
        crate::social::publish_conditions(app);
        // An owner sees a player break their things, once the hits have landed.
        app.init_resource::<crate::property::PropertyBook>();
        app.init_resource::<law::LawBook>().init_resource::<law::LawLedger>();
        ambition_durable_sections::DurableSectionApp::durable_section::<law::Offences, _, _>(
            app, law::mirror, law::restore,
        );
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app, "resource.law_offences", law::retract,
        );
        app.add_systems(
            sim,
            (crate::property::see_what_broke, crate::property::find_what_broke, law::observe)
                .chain()
                .after(ambition_platformer2d_shared_tangle::schedule::ObjectHitSlot)
                .after(crate::social::observe_harm)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::GameplayEffects),
        );
        crate::property::publish(app);
        law::publish(app);
        app.add_systems(sim, law::protect
            .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep));
        app.add_systems(sim, law::advance.run_if(law::due).after(law::observe)
            .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::GameplayEffects));
        crate::performance::publish(app);
        crate::gathering::publish_operations(app);
        ambition_durable_sections::DurableSectionApp::durable_section::<
            crate::property::BillsSection, _, _,
        >(app, crate::property::mirror, crate::property::restore);
        // Residents who stand together pass on the news they learned.
        app.add_systems(
            sim,
            crate::knowledge::share_news
                .after(crate::social::observe_harm)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::GameplayEffects),
        );
        crate::knowledge::publish(app);
        crate::expedition::publish_operations(app);
        crate::office::publish_operations(app);
        ambition_durable_sections::DurableSectionApp::durable_section::<
            crate::office::OfficesSection, _, _,
        >(app, crate::office::mirror, crate::office::restore);
        ambition_durable_sections::DurableSectionApp::durable_section::<
            crate::social::SocialMemorySection, _, _,
        >(app, crate::social::mirror, crate::social::restore);
        ambition_durable_sections::DurableSectionApp::durable_section::<
            crate::expedition::ExpeditionsSection, _, _,
        >(app, crate::expedition::mirror, crate::expedition::restore);
        ambition_durable_sections::DurableSectionApp::durable_section::<
            crate::gathering::GatheringsSection, _, _,
        >(app, crate::gathering::mirror, crate::gathering::restore);
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app, "resource.gatherings", crate::gathering::retract,
        );
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app, "resource.resident_witnesses", crate::social::retract_room_witnesses,
        );
        // A rewound room takes back the bookings its lives made after the
        // tick it was saved at (ISL-2c).
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.life_ledger_bookings",
            crate::life::retract_room_bookings,
        );
        ambition_platformer2d_shared_tangle::lifecycle::declare_session::<NpcLivesDomain>(app);
        app.add_systems(
            sim,
            (
                crate::seating::leave_with_the_plan.run_if(any_with_component::<crate::seating::FurnitureUse>),
                crate::seating::claim_seats,
            )
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                .after(BodyStep::VisitsSettled)
                .before(BodyStep::SeatsTaken),
        );
        app.add_systems(
            sim,
            (
                crate::seating::take_instruments
                    .after(ambition_platformer2d_interaction::InteractSelectionSet)
                    .run_if(any_with_component::<ambition_characters::control::DrivingParticipant>),
                crate::life::attach_lives.run_if(|book: Res<crate::life::LifeBook>| !book.lives.is_empty()),
                crate::life::live_lives.run_if(any_with_component::<crate::life::Life>),
                crate::performance::release.run_if(any_with_component::<crate::performance::PlayingItem>),
                crate::performance::attend_sitters.run_if(
                    any_with_component::<crate::performance::SittingIn>
                        .or_else(any_with_component::<crate::performance::BorrowedInstrument>)
                        .or_else(any_with_component::<crate::seating::FurnitureUse>),
                ),
                crate::life::put_returning_lives.run_if(any_with_component::<crate::life::Life>),
                crate::life::keep_life_ledger.run_if(any_with_component::<crate::life::Life>),
                crate::office::dress_the_holders
                    .run_if(|book: Res<crate::life::LifeBook>| !book.offices.is_empty()),
                crate::gathering::advance
                    .run_if(|book: Res<crate::life::LifeBook>| !book.gatherings.is_empty())
                    .run_if(any_with_component::<crate::seating::FurnitureUse>),
            )
                .chain()
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                .after(BodyStep::SeatsTaken)
                .before(ambition_platformer2d_shared_tangle::schedule::HeldItemStep::Use),
        );
        // A press to talk to a sleeper, before the interaction takes presses.
        app.init_resource::<ambition_platformer2d_interaction::AwaitedTalks>();
        app.add_systems(
            sim,
            crate::seating::wake_to_talk
                .run_if(
                    any_with_component::<crate::seating::FurnitureUse>
                        .or_else(|talks: Res<ambition_platformer2d_interaction::AwaitedTalks>| !talks.0.is_empty()),
                )
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated)
                .after(ambition_platformer2d_interaction::InteractSelectionSet)
                .before(ambition_platformer2d_shared_tangle::schedule::FeatureInteractionSet::Actuate)
                .before(crate::seating::leave_with_the_plan),
        );
        // What the residents say about the seats, for the engine that offers them.
        app.init_resource::<crate::performance::SitInSlots>();
        app.add_systems(
            sim,
            (
                (
                    crate::seating::list_the_tables,
                    crate::seating::claim_seats,
                )
                    .chain()
                    .before(BodyStep::SeatsOffered),
                crate::seating::offer_instruments
                    .run_if(any_with_component::<ambition_characters::control::DrivingParticipant>)
                    .after(BodyStep::SeatsOffered)
                    .before(ambition_platformer2d_interaction::InteractSelectionSet),
            )
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PlayerInput),
        );
        // The scenes at a table hold their residents' voices; the ambient
        // bark reads the held value and names none of this group.
        app.add_systems(
            sim,
            (
                crate::gathering::attend_to_the_cue.run_if(any_with_component::<crate::seating::FurnitureUse>),
                crate::office::attend_the_handing_over
                    .run_if(|book: Res<crate::life::LifeBook>| !book.offices.is_empty()),
                crate::activity::attend_while_saying.run_if(any_with_component::<crate::life::Life>),
            )
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep)
                .after(BodyStep::RestStated)
                .before(BodyStep::Attention),
        );
        app.add_systems(
            sim,
            crate::activity::state_task_stances
                .run_if(any_with_component::<crate::life::Life>)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep)
                .before(BodyStep::RestStated),
        );
        app.add_systems(
            sim,
            crate::gathering::hold_voices
                .run_if(any_with_component::<ambition_platformer2d_actor::body::VoiceHeld>)
                .in_set(BodyStep::RestStated)
                .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep)
                .before(BodyStep::IdleBarks),
        );
        // The lives in the durable save: mirrored like every other durable
        // family, restored on the tick a loaded save is applied, and cleared
        // by a New Game.
        ambition_durable_sections::DurableSectionApp::durable_section::<
            crate::life::DayClockSection,
            _,
            _,
        >(app, crate::life::mirror_day_clock, crate::life::restore_day_clock);
        app.add_systems(
            sim,
            crate::life::persist_lives_to_save
                .in_set(ambition_platformer2d_shared_tangle::lifecycle::DurableHorizonSet::DomainMirror),
        );
        app.add_systems(
            sim,
            crate::life::restore_lives_from_save
                .after(ambition_durable_sections::RestoreSection::of::<crate::life::DayClockSection>())
                .in_set(ambition_platformer2d_shared_tangle::lifecycle::DurableRestoreSet::Domains),
        );
        app.add_systems(
            ambition_platformer2d_shared_tangle::lifecycle::CheckpointDomainApply,
            crate::life::start_lives_fresh,
        );
        // Outside the gate: a conversation stops gated systems, and this is
        // what stops a talked-to body's plan.
        #[cfg(feature = "dialogue")]
        app.add_systems(
            sim,
            crate::life::interrupt_talked_to_lives
                .run_if(any_with_component::<crate::life::Life>)
                .before(crate::life::live_lives),
        );
        app.add_observer(crate::life::yield_when_taken_over);
    }
}
