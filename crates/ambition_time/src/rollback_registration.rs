//! Domain-owned rollback declarations; the host supplies the backend registrar.

use ambition_snapshot::snapshot::RollbackRegistrar;

const OWNER: &str = env!("CARGO_PKG_NAME");

pub fn register_rollback_state<R>(registrar: &mut R)
where
    R: RollbackRegistrar,
{
    registrar.declare_rollback_derived_resource::<crate::SimStepPeriod>(
        OWNER,
        "derived.sim_step_period",
        "fixed period derived from the host tick rate at installation; immutable within a timeline",
    );
    registrar.rollback_component_canonical::<crate::GameplayElapsed>(OWNER, "resource.gameplay_elapsed");
    registrar.rollback_resource_canonical::<crate::time_control::RequestedClockScale>(
        OWNER,
        "resource.requested_clock_scale",
    );
    registrar.rollback_resource_canonical::<crate::time_control::RegimePolicy>(
        OWNER,
        "resource.clock_regime_policy",
    );
    registrar.clear_message_on_rollback::<crate::time_control::ClockResetRequest>(
        OWNER,
        "message.clock_reset_request",
    );
    registrar.clear_message_on_rollback::<crate::time_control::ClockScaleRequest>(
        OWNER,
        "message.clock_scale_request",
    );
    // The host-intent ledger raises it again on each simulation of its tick.
    registrar.clear_message_on_rollback::<crate::ClockAdvanceRequest>(
        OWNER,
        "message.clock_advance_request",
    );
    // ⛔⛔ THESE FOUR WERE DECLARED BY THE RUNTIME, under `ENGINE`, while this
    // function already existed three lines up. The same crate's rollback state
    // was owned in TWO places — the split the federation exists to end, and the
    // sharpest instance of it, because the domain-owned half was RIGHT HERE.
    //
    // ⭐ THE STABLE NAMES ARE UNCHANGED. They are identities on the wire, not
    // addresses, so moving the declaration is not a schema change; only the
    // OWNER string moves, from the composition to the crate that defines the
    // types.
    registrar.rollback_resource_canonical::<crate::SimTick>(OWNER, "resource.sim_tick");
    registrar.rollback_resource_canonical::<crate::WorldTime>(OWNER, "resource.world_time");
    registrar.rollback_resource_canonical::<crate::ClockState>(OWNER, "resource.clock_state");
    registrar.rollback_resource_canonical::<crate::DayClock>(OWNER, "resource.day_clock");
    registrar.rollback_resource_canonical::<crate::weather::WeatherChanges>(OWNER, "resource.weather_changes");
    registrar
        .rollback_component_canonical::<crate::ProperTimeScale>(OWNER, "actor.proper_time_scale");
    registrar
        .rollback_component_canonical::<crate::ClockDilation>(OWNER, "actor.clock_dilation");
}
