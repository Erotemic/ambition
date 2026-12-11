//! Deliver native action results at the next actor read cut.

use ambition_extension_host::{
    AdmittedExtensions, ExtensionAppExt, ExtensionOutbox, ExtensionSet,
};
use ambition_extension_sdk::{action::*, phases::*};
use ambition_platformer2d_shared_tangle::{
    action_results::{self, ActionMailbox, ActionOutcomeWork, ActionSourceRetirement},
};
use bevy::prelude::*;

/// What `actions.cancel` answers: the cancellation was applied, or the
/// refusal its owner or the mailbox gave (`ActionCancellationRefusal`).
const CANCEL_OUTCOMES: &[action_results::ActionOutcome] = {
    use action_results::ActionOutcome as O;
    &[
        O::ends("action_canceled", ActionStage::Applied, "the owner settled the work before answering"),
        O::refusal("cancel_foreign_module", "a module may cancel only its own tickets"),
        O::refusal("cancel_unknown_ticket", "no pending ticket matches"),
        O::refusal("cancel_already_terminal", "the ticket was already answered"),
        O::refusal("cancel_unknown_domain", "the ticket names no registered action domain"),
        O::refusal("cancel_unsupported", "the operation cannot be cancelled"),
        O::refusal("cancel_application_started", "the irreversible part already happened"),
        O::refusal("cancel_owner_refused", "the work goes on by itself (a fight)"),
        O::refusal("cancel_work_not_held", "no owner holds the work"),
    ]
};

pub fn install(app: &mut App) {
    app.init_resource::<ActionOutcomeWork>();
    app.install_action_refusal_handler(action_results::refuse_action_submission);
    ambition_platformer2d_shared_tangle::action_results::declare_action_domain(app, "actions.cancel",
        ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Unsupported, CANCEL_OUTCOMES);
    use ambition_platformer2d_shared_tangle::schedule::{
        GameplaySimulationRoot, Platformer2dSimulationPhase, SimClockHead, SimScheduleExt,
    };
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        retire_sources
            .in_set(GameplaySimulationRoot)
            .after(ExtensionSet::Admit)
            .after(SimClockHead)
            .before(Platformer2dSimulationPhase::CoreSimulation),
    );
    app.install_extension_trigger::<ActionResultPort, _>(
        ACTOR_THINK,
        "ambition_platformer2d_runtime",
        crate::behavior_inbox::collect_outcomes,
    );
    app.install_extension_submitted_request::<CancelActionPort, _>(
        ACTOR_THINK,
        "ambition_platformer2d_runtime",
        cancel_actions,
    );
    for phase in [
        ACTOR_THINK,
        TECHNIQUE_EXECUTION,
        WIELDED_USE,
        MODULE_ENTITY_TICK,
        BOSS_CONDUCT,
        BODY_CONTACT,
        HIT_REACTION,
    ] {
        app.install_extension_context_observation::<ActionResultsPort>(
            phase,
            "ambition_platformer2d_runtime",
            |world, context| {
                Some(
                    world
                        .get::<ActionMailbox>(context.state_scope)
                        .map_or_else(ActionResults::default, ActionMailbox::history),
                )
            },
        );
    }
}

fn retire_sources(
    admitted: Res<AdmittedExtensions>,
    mut retirement: ActionSourceRetirement,
) {
    retirement.check(admitted.is_changed(), |entry| {
        admitted.0.entry_named(entry).is_some() || action_results::is_native_entry(entry)
    });
}

fn cancel_actions(world: &mut World) {
    use action_results::{begin_action_control, cancel_action, settle_action_control};
    use ambition_extension_sdk::Port;
    let submitted = world.resource_mut::<ExtensionOutbox>().drain::<CancelActionPort>(&ACTOR_THINK);
    for submitted in submitted {
        let request = submitted.value;
        let Some(action) = CancelActionPort::action(&request) else { continue };
        // ⛔ Not ordinary admission: a cancellation takes no pending slot, so
        // a caller whose 32 slots are full can still cancel one of them.
        let dispatch = begin_action_control(world, submitted.state_scope, &submitted.entry, &action);
        if !dispatch.execute { continue; }
        let authorized = submitted.entry.rsplit_once('/').map(|(module, _)| module)
            == request.ticket.entry.rsplit_once('/').map(|(module, _)| module);
        let result = if authorized {
            cancel_action(world, submitted.state_scope, &request.ticket).map_err(|refusal| refusal.code())
        } else { Err("cancel_foreign_module") };
        let (stage, code) = match result {
            Ok(()) => (ActionStage::Applied, "action_canceled"),
            Err(code) => (ActionStage::Rejected, code),
        };
        settle_action_control(world, dispatch.reply.as_ref(), &action, stage, code);
    }
}
