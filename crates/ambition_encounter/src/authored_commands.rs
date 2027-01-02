//! Authored `encounter.signal`, `encounter.start`, `encounter.complete` and
//! `encounter.reset` commands.
//!
//! The command publishes the encounter domain's existing [`EncounterCommand`]
//! through the shared authored-command catalog. Its target uses a prepared
//! [`SimId`] reference rather than a free-form name: unresolved targets are
//! refused during command preparation, and execution reads the encounter id from
//! the resolved occurrence rather than parsing identity back out of the string.

use bevy::prelude::{App, World};

use ambition_authored_logic::{
    AuthoredArg, CommandDescriptor, CommandId, CommandOutcome, ParamKind, ParamSpec, PublishCommand,
};
use ambition_platformer2d_shared_tangle::sim_id::SimId;

use crate::entity::Encounter;
use crate::lifecycle::{EncounterCommand, EncounterCommandKind};

const TARGET: ParamSpec = ParamSpec {
    name: "encounter",
    kind: ParamKind::Reference,
    summary: "the encounter occurrence to signal, as `encounter:<id>`",
};

const KEY: ParamSpec = ParamSpec {
    name: "key",
    kind: ParamKind::Name,
    summary: "the stable signal key its objective consumes",
};

/// Publish this domain's authored verbs. Called by
/// [`EncounterRegistryPlugin`](crate::EncounterRegistryPlugin).
pub(crate) fn publish_authored_commands(app: &mut App) {
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("music", "play"),
            summary: "request a track or a cue state in the room of the caller",
            params: &[ParamSpec { name: "program", kind: ParamKind::Name, summary: "a track, cue:id:state, or an empty name to release the request" }],
        },
        play_music,
    );
    // The encounter's reducer takes each command later in the tick, and
    // checks its ticket first.
    let deferred = ambition_authored_logic::Deferred {
        outcomes: ENCOUNTER_COMMAND,
        cancel: ambition_authored_logic::DeferredCancel::PendingTicket,
    };
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("encounter", "signal"),
            summary: "record a stable signal key against a live encounter's objective",
            params: &[TARGET, KEY],
        },
        signal,
        deferred,
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("encounter", "start"),
            summary: "start a live encounter that is inactive; any other phase ignores it",
            params: &[START_TARGET],
        },
        |world, args, context| ask(world, args, context, "encounter.start", EncounterCommandKind::Start),
        deferred,
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("encounter", "complete"),
            summary: "win a live encounter that is in progress: the scene ended the fight and not a blow",
            params: &[COMPLETE_TARGET],
        },
        |world, args, context| ask(world, args, context, "encounter.complete", EncounterCommandKind::Complete),
        deferred,
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("encounter", "reset"),
            summary: "make a live encounter inactive again, so that it can start one more time",
            params: &[RESET_TARGET],
        },
        |world, args, context| ask(world, args, context, "encounter.reset", EncounterCommandKind::Reset),
        deferred,
    );
}

/// What the encounter's reducer answers a command it takes.
const ENCOUNTER_COMMAND: &[ambition_platformer2d_shared_tangle::action_results::ActionOutcome] = &[
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("encounter_applied", ambition_extension_sdk::action::ActionStage::Applied, "the encounter took the command"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("encounter_phase_refused", ambition_extension_sdk::action::ActionStage::Rejected, "the encounter's phase refuses the command"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("encounter_gone", ambition_extension_sdk::action::ActionStage::Failed, "the encounter left before the command was applied"),
];

const START_TARGET: ParamSpec = ParamSpec {
    name: "encounter",
    kind: ParamKind::Reference,
    summary: "the encounter occurrence to start, as `encounter:<id>`",
};

const COMPLETE_TARGET: ParamSpec = ParamSpec {
    name: "encounter",
    kind: ParamKind::Reference,
    summary: "the encounter occurrence to win, as `encounter:<id>`",
};

const RESET_TARGET: ParamSpec = ParamSpec {
    name: "encounter",
    kind: ParamKind::Reference,
    summary: "the encounter occurrence to make inactive, as `encounter:<id>`",
};

fn play_music(world: &mut World, args: &[AuthoredArg], context: &ambition_authored_logic::CommandContext) -> CommandOutcome {
    use crate::music::{MusicProgram, MusicStates, NarrativeMusicRequest};
    let Some(name) = args[0].as_name() else { return CommandOutcome::refused("expected a music program") };
    let program = if let Some(cue) = name.strip_prefix("cue:") {
        let Some((id, state)) = cue.split_once(':') else {
            return CommandOutcome::refused("use cue:id:state");
        };
        let program = MusicProgram::Cue { id: id.into(), state: state.into() };
        if let Err(error) = program.check(world.get_resource::<MusicStates>()) {
            return CommandOutcome::refused(error);
        }
        Some(program)
    } else {
        (!name.is_empty()).then(|| MusicProgram::Track(name.to_owned()))
    };
    let Some(mut music) = world.get_resource_mut::<NarrativeMusicRequest>() else {
        return CommandOutcome::refused("music is not available");
    };
    music.request(context.room.map(|room| room.ordinal()), context.caller.as_ref().map(|body| body.sim_id.clone()), program);
    CommandOutcome::Done
}

/// Start, win or reset one live encounter (`kind`, for the command `verb`).
///
/// The reducer performs a [`EncounterCommandKind::Start`] only from `Inactive`. So a caller that asks on
/// every tick (a room's `while_live` line) starts it once, and a completed
/// encounter is not started again. The occurrence rule is the one
/// [`signal`] uses.
fn ask(
    world: &mut World,
    args: &[AuthoredArg],
    context: &ambition_authored_logic::CommandContext,
    verb: &str,
    kind: EncounterCommandKind,
) -> CommandOutcome {
    let room = context.room;
    let Some(target) = args[0].as_reference() else {
        return CommandOutcome::refused(format!("`{verb}` takes an occurrence reference"));
    };
    let occurrences = resolve_encounter(world, target, room);
    let [(encounter_id, room)] = occurrences.as_slice() else {
        return CommandOutcome::refused(if occurrences.is_empty() {
            format!(
                "no live encounter occurrence `{target}` — either the room that spawns it \
                 is not active or the authored reference names something else"
            )
        } else {
            format!(
                "`{target}` has {} live occurrences (rooms {:?}), and `{verb}` names no \
                 room to tell them apart",
                occurrences.len(),
                occurrences.iter().map(|(_, room)| *room).collect::<Vec<_>>(),
            )
        });
    };
    if !world.contains_resource::<bevy::ecs::message::Messages<EncounterCommand>>() {
        return CommandOutcome::refused("No encounter command consumer is installed.");
    }
    world.write_message(EncounterCommand::new(encounter_id.clone(), kind).in_room(*room).with_reply(context.reply.clone()));
    CommandOutcome::Queued
}

/// Tell one live encounter that a fact it is waiting for has happened.
///
///  it writes [`EncounterCommand`] rather than touching a lifecycle, which
/// is the shape the command contract asks a runner for: ask the domain through
/// the bus the domain already owns, so the request is consumed on the same tick
/// by the same reducer that has always consumed it, and the rollback question is
/// answered by construction. Nothing new joins the wire.
///
///  it does not depend on query iteration order. The reference names an
/// authored encounter, and each live room that holds it holds an occurrence
/// of it (see [`crate::occurrence`]). A request asked in a live room signals
/// that room's occurrence. One that is no room's signals the one occurrence
/// there is, and refuses when two live rooms each hold one: which of them was
/// meant is not written anywhere it can read.
fn signal(world: &mut World, args: &[AuthoredArg], context: &ambition_authored_logic::CommandContext) -> CommandOutcome {
    let room = context.room;
    let (Some(target), Some(key)) = (args[0].as_reference(), args[1].as_name()) else {
        return CommandOutcome::refused(
            "`encounter.signal` takes an occurrence reference and a signal key",
        );
    };
    let occurrences = resolve_encounter(world, target, room);
    let [(encounter_id, room)] = occurrences.as_slice() else {
        return CommandOutcome::refused(if occurrences.is_empty() {
            format!(
                "no live encounter occurrence `{target}` — either the room that spawns it \
                 is not active or the authored reference names something else"
            )
        } else {
            format!(
                "`{target}` has {} live occurrences (rooms {:?}), and the signal names no \
                 room to tell them apart",
                occurrences.len(),
                occurrences.iter().map(|(_, room)| *room).collect::<Vec<_>>(),
            )
        });
    };
    if !world.contains_resource::<bevy::ecs::message::Messages<EncounterCommand>>() {
        return CommandOutcome::refused("No encounter command consumer is installed.");
    }
    world.write_message(EncounterCommand::signal(encounter_id.clone(), key).in_room(*room).with_reply(context.reply.clone()));
    CommandOutcome::Queued
}

/// The encounter id and live room of every occurrence a reference names.
///
/// A request asked in a live room (a switch's, a room's line) resolves the
/// occurrence in that room, so two live rooms that each hold the encounter are
/// told apart by where the ask came from. When that room holds none, it
/// resolves the occurrence that is no room's (a session's encounter, such as
/// the symmetry attunement): that one is every room's. A request that is no
/// room's sees every occurrence.
fn resolve_encounter(
    world: &mut World,
    target: &SimId,
    asked_in: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
) -> Vec<(String, Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>)> {
    let mut occurrences = world.query::<(
        &SimId,
        &Encounter,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    )>();
    let mut found: Vec<_> = occurrences
        .iter(world)
        .filter(|(sim_id, ..)| *sim_id == target)
        .map(|(_, encounter, stamp)| (encounter.id.clone(), stamp.map(|stamp| stamp.0)))
        .collect();
    if asked_in.is_some() {
        let roomless = |(_, room): &(String, Option<_>)| room.is_none();
        let in_room: Vec<_> = found.iter().filter(|(_, room)| *room == asked_in).cloned().collect();
        found = if in_room.is_empty() { found.into_iter().filter(roomless).collect() } else { in_room };
    }
    found.sort();
    found
}

#[cfg(test)]
mod tests;
