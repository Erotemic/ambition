//! Gate sickness (story mechanics SM8, `docs/planning/game/story-mechanics.md`):
//! a biological traveller comes out of a gate slowed, and recovers after the
//! seconds its row in `ambition_rules.ron` (`gate_sickness`) states. A robot
//! has no row and is not affected. The slow is one timed body effect, so it
//! rewinds and ends with the body's other effects.

use ambition_platformer2d_core::effects::{BodyEffects, EffectSource, NumericAttribute, NumericOp};
use bevy::prelude::*;

/// The effect source of gate sickness: one per body, so a second gate trip
/// restarts the recovery rather than adding a second slow.
pub const GATE_SICKNESS: EffectSource = EffectSource::named("ambition.gate_sickness");

/// How much of its speed a gate-sick traveller keeps.
const SICK_SPEED: f32 = 0.55;

/// Each traveller with a row that comes out of a gate is gate-sick.
pub fn sicken_gate_travelers(
    tuning: Option<Res<crate::tuning::AmbitionTuning>>,
    mut bodies: Query<(
        &ambition_platformer2d::session::rooms::passage::ZonePassage,
        &ambition_platformer2d::characters::actor::CharacterForm,
        &mut BodyEffects,
    )>,
) {
    let Some(tuning) = tuning else { return };
    let rows = &tuning.0.gate_sickness;
    if rows.is_empty() {
        return;
    }
    use ambition_platformer2d::session::rooms::passage::{PassageKind, PassageStage};
    for (passage, form, mut effects) in &mut bodies {
        if passage.kind != PassageKind::Gate || passage.stage != PassageStage::Exiting {
            continue;
        }
        let Some(seconds) = rows.get(form.id()).map(|rule| rule.seconds).filter(|seconds| *seconds > 0.0) else {
            continue;
        };
        if effects.holds(GATE_SICKNESS) {
            continue;
        }
        effects.grant(
            GATE_SICKNESS,
            &[
                (NumericAttribute::TopSpeed, NumericOp::Mul(SICK_SPEED)),
                (NumericAttribute::GroundAccel, NumericOp::Mul(SICK_SPEED)),
            ],
            seconds,
        );
    }
}

/// Keep the engine's flight fuel rate equal to `ambition_rules.ron`'s
/// `flight_fuel` (story mechanics SM21), and follow a content reload.
pub fn hold_flight_fuel(
    tuning: Option<Res<crate::tuning::AmbitionTuning>>,
    fuel: Option<Res<ambition_platformer2d::abilities::mana::FlightFuel>>,
    mut commands: Commands,
) {
    use ambition_platformer2d::abilities::mana::FlightFuel;
    let wanted = tuning.and_then(|tuning| tuning.0.flight_fuel).map(|rule| FlightFuel {
        glide_per_sec: rule.glide_per_sec,
        fly_per_sec: rule.fly_per_sec,
        reserve: rule.reserve,
    });
    match (wanted, fuel.as_deref()) {
        (Some(wanted), Some(fuel)) if *fuel == wanted => {}
        (Some(wanted), _) => commands.insert_resource(wanted),
        (None, Some(_)) => commands.remove_resource::<FlightFuel>(),
        (None, None) => {}
    }
}

/// Install gate sickness and the flight fuel rate in the simulation.
pub(crate) fn install(app: &mut App) {
    use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
    let sim = app.sim_schedule();
    app.add_systems(sim, (sicken_gate_travelers, hold_flight_fuel).run_if(ambition_platformer2d::runtime::in_base_mode));
}
