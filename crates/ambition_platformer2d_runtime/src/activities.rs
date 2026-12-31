//! How a song, a card table or a fight ended, for a story to ask.
//!
//! `activity.ended <activity> <result>` is one question for all of them. The
//! activity's owner names its results. A song or a table records one with
//! `activity.end`, or from Rust with `story::activity_ended`. A fight is
//! `fight.<encounter or boss id>` with the result `won` or `lost`, and it is
//! read from the record that the fight's owner keeps.

use ambition_combat::events::SetFlagsRequested;
use ambition_persistence::save::AmbitionGameSave;
use ambition_persistence::save_data::PersistedEncounterState;
use ambition_persistence::story::{activity_ended, activity_fact};
use ambition_authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId, ConditionOutcome,
    Deferred, DeferredCancel, ParamKind, ParamSpec, PublishCommand as _, PublishCondition as _, WhyNot,
};
use bevy::ecs::message::Messages;
use bevy::prelude::*;

/// The first word of an activity that is a fight.
pub const FIGHT: &str = "fight.";

const PARAMS: &[ParamSpec] = &[
    ParamSpec { name: "activity", kind: ParamKind::Name, summary: "the activity: a table (`poker.wet_whistle`), a song, or `fight.<encounter id>`" },
    ParamSpec { name: "result", kind: ParamKind::Name, summary: "the result, as the activity names it: `won`, `lost`, `left`" },
];

pub fn ended_descriptor() -> ConditionDescriptor {
    ConditionDescriptor {
        id: ConditionId::new("activity", "ended"),
        summary: "true when the activity ended with the named result the last time",
        params: PARAMS,
    }
}

pub fn ended(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(activity), Some(result)) = (args[0].as_name(), args[1].as_name()) else {
        return ConditionOutcome::unanswerable("`activity.ended` takes an activity and a result");
    };
    let Some(save) = world.get_resource::<AmbitionGameSave>() else {
        return ConditionOutcome::unanswerable("no save layer is installed");
    };
    let save = save.data();
    let holds = match activity.strip_prefix(FIGHT) {
        Some(fight) => {
            let asked = match result {
                "won" => PersistedEncounterState::Cleared,
                "lost" => PersistedEncounterState::Failed,
                _ => return ConditionOutcome::unanswerable("a fight ends `won` or `lost`"),
            };
            save.encounter(fight) == asked || save.boss(fight) == asked
        }
        None => save.flag(&activity_fact(activity, result)),
    };
    ConditionOutcome::from_bool(holds, || WhyNot::new("activity.ended", activity, format!("it did not end `{result}` the last time")))
}

pub fn end_descriptor() -> CommandDescriptor {
    CommandDescriptor {
        id: CommandId::new("activity", "end"),
        summary: "record how an activity ended, in place of its last result",
        params: PARAMS,
    }
}

pub fn end(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (Some(activity), Some(result)) = (args[0].as_name(), args[1].as_name()) else {
        return CommandOutcome::refused("`activity.end` takes an activity and a result");
    };
    if activity.starts_with(FIGHT) {
        return CommandOutcome::refused("a fight's own record says how it ended");
    }
    match record_end(world, activity, result, context.room, context.reply.clone()) {
        Ok(()) => CommandOutcome::Queued,
        Err(why) => CommandOutcome::refused(why),
    }
}

/// Record that `activity` ended with `result`, in place of its last result.
pub fn record_end(
    world: &mut World,
    activity: &str,
    result: &str,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>,
) -> Result<(), &'static str> {
    let save = world.get_resource::<AmbitionGameSave>().ok_or("no save layer is installed")?;
    let changes = activity_ended(save.data(), activity, result);
    if !world.contains_resource::<Messages<SetFlagsRequested>>() {
        return Err("no world-fact channel is installed, so nothing would record the result");
    }
    // Asked in a room, it is that room's write, which a rewind of the room
    // takes back. A write that changes nothing has no date.
    let differs = changes.iter().any(|(fact, on)| save.data().flag(fact) != *on);
    let written = room
        .filter(|_| differs)
        .zip(world.get_resource::<ambition_time::SimTick>().map(|tick| tick.0))
        .map(|(room, tick)| ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick });
    world.write_message(SetFlagsRequested { changes, reply, written });
    Ok(())
}

pub struct ActivitiesPlugin;

impl Plugin for ActivitiesPlugin {
    fn build(&self, app: &mut App) {
        app.publish_condition(ended_descriptor(), ended);
        app.publish_deferred_command(end_descriptor(), end, Deferred {
            outcomes: crate::world_facts::FLAGS_WRITTEN,
            // The effect bus checks the ticket before it writes.
            cancel: DeferredCancel::PendingTicket,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_authored_logic::{AuthoredAsk, ConditionCatalog};

    #[test]
    fn a_story_asks_one_question_of_a_song_a_table_and_a_fight() {
        let mut app = App::new();
        app.init_resource::<AmbitionGameSave>().publish_condition(ended_descriptor(), ended);
        let world = app.world_mut();
        let holds = |world: &World, line: &str| {
            let catalog = world.resource::<ConditionCatalog>();
            catalog.holds(world, &catalog.prepare_line(line).unwrap(), None, &AuthoredAsk::new("test", "activity"))
        };
        let end = |world: &mut World, activity: &str, result: &str| {
            let mut save = world.resource_mut::<AmbitionGameSave>();
            for (fact, on) in activity_ended(save.data(), activity, result) {
                save.data_mut().set_flag(fact, on);
            }
        };
        assert!(!holds(world, "activity.ended poker.saloon won"));
        end(world, "poker.saloon", "lost");
        end(world, "poker.saloon.back", "won");
        end(world, "poker.saloon", "won");
        assert!(holds(world, "activity.ended poker.saloon won and activity.ended poker.saloon played"));
        assert!(!holds(world, "activity.ended poker.saloon lost"), "the last result replaces the one before it");
        assert!(holds(world, "activity.ended poker.saloon.back won"), "another table keeps its own");

        world.resource_mut::<AmbitionGameSave>().data_mut().set_encounter("yard", PersistedEncounterState::Failed);
        assert!(holds(world, "activity.ended fight.yard lost") && !holds(world, "activity.ended fight.yard won"));
        world.resource_mut::<AmbitionGameSave>().data_mut().set_boss("king", PersistedEncounterState::Cleared);
        assert!(holds(world, "activity.ended fight.king won"));
    }
}
