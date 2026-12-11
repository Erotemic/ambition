//! What the breakables domain lets authored content ask.
//!
//! `breakable.broken <occurrence>`: a scene that follows a break (a raider's
//! charge through a barn door) waits on the door itself, not on a flag some
//! native observer sets for it.

use ambition_platformer2d_shared_tangle::authored_logic::{
    AuthoredArg, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec, WhyNot,
};
use ambition_platformer2d_shared_tangle::lifecycle::{
    AuthoredOccurrences, InRoomInstance, LiveRoomInstance, OccurrenceWhereabouts,
};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::World;

use crate::BreakableFeature;

/// The domain segment of the conditions in this file.
pub const DOMAIN: &str = "breakable";

const OCCURRENCE: ParamSpec = ParamSpec {
    name: "occurrence",
    kind: ParamKind::Reference,
    summary: "the authored breakable (`placement:intro_barn_door`)",
};

/// `breakable.broken <occurrence>`.
pub fn broken_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new(DOMAIN, "broken"),
        summary: "true once the named breakable is broken: its live body is broken, or it is gone for good",
        params: &[OCCURRENCE],
    }
}

/// `breakable.broken`, of every live room: see [`broken_descriptor`].
pub fn broken(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    answer(world, args, None)
}

/// `breakable.broken`, as the live room `room` reads it: its own body of the
/// breakable, where two live instances of one room each build one.
pub fn broken_in(world: &World, room: LiveRoomInstance, args: &[AuthoredArg]) -> ConditionOutcome {
    answer(world, args, Some(room))
}

fn answer(world: &World, args: &[AuthoredArg], room: Option<LiveRoomInstance>) -> ConditionOutcome {
    let Some(wanted) = args[0].as_reference() else {
        return ConditionOutcome::unanswerable("`occurrence` must be a prepared reference");
    };
    let why = || WhyNot::new("breakable.broken", wanted.as_str(), "the breakable stands");
    if let Some(mut bodies) = world.try_query::<(&SimId, &BreakableFeature, Option<&InRoomInstance>)>() {
        let found = bodies
            .iter(world)
            .find(|(id, _, at)| *id == wanted && room.is_none_or(|room| at.is_some_and(|at| at.0 == room)))
            .map(|(_, breakable, _)| breakable.broken());
        if let Some(broken) = found {
            return ConditionOutcome::from_bool(broken, why);
        }
    }
    // Not built: a breakable broken for good keeps a terminal row.
    let gone = world.get_resource::<AuthoredOccurrences>().and_then(|ledger| ledger.whereabouts(wanted).cloned());
    match gone {
        Some(OccurrenceWhereabouts::Spent | OccurrenceWhereabouts::Consumed) => ConditionOutcome::from_bool(true, why),
        _ => ConditionOutcome::unanswerable(format!("no live breakable `{wanted}`, and no record that it broke for good")),
    }
}
