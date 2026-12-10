//! A cutscene's `Attempt` beat: its line asked for a result, the way a
//! script's `story_command` with a reply is, and its answer read back.
//!
//! The request is made under the cutscene's own native caller entry
//! (`native::cutscene/<script>`) in its room's action mailbox (the room
//! root's), so the native owner of the command settles it as it settles a
//! script's: at the walk's end, the grip, the release. The request number is
//! the tick it is asked on, kept in the cutscene's runtime, so a rewind puts
//! the question back with the mailbox that holds its answer.
//!
//! A beat that runs out unanswered and cancels its work
//! ([`ambition_cutscene::AttemptLate::Cancel`]) cancels it here, through the
//! command's native owner (`cancel_action`), before it goes on.

use ambition_cutscene::ActiveCutscene;
use ambition_extension_sdk::action::{ActionStage, ReplyTo};
use ambition_platformer2d_shared_tangle::action_results::{
    begin_action, cancel_action, ActionCancellationRefusal, ActionMailbox, NATIVE_ENTRY_PREFIX,
};
use ambition_platformer2d_shared_tangle::authored_logic::{AuthoredAsk, CommandCatalog, RunAuthoredCommand};
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, RoomInstanceRoot, RoomReplay};
use bevy::prelude::*;

/// The caller entry a script's attempts are asked under.
fn entry_of(script: &str) -> String {
    format!("{NATIVE_ENTRY_PREFIX}cutscene/{script}")
}

/// Ask each playing cutscene's `Attempt` beat that is not asked yet, and
/// settle each one whose answer came: `then` for an applied or completed
/// command, `otherwise` for a refused, failed or canceled one. One that
/// cannot be asked (a cutscene of the whole world, which has no room to
/// answer in, or a line that does not prepare) takes `otherwise` at once.
/// (sim, before the cutscenes tick)
pub fn try_cutscene_attempts(world: &mut World) {
    let mut playing = world.resource_mut::<ActiveCutscene>().take_all();
    let replay = world.get_resource::<RoomReplay>().cloned();
    let tick = world.get_resource::<ambition_time::SimTick>().map_or(0, |tick| tick.0);
    let roots: Vec<(Entity, u32)> = world
        .query_filtered::<(Entity, &LiveRoomInstance), With<RoomInstanceRoot>>()
        .iter(world)
        .map(|(root, room)| (root, room.ordinal()))
        .collect();
    for cutscene in &mut playing {
        if replay.as_ref().is_some_and(|replay| !replay.allows(cutscene.room.map(LiveRoomInstance::from_ordinal))) {
            continue;
        }
        let script = cutscene.script_id().to_owned();
        let entry = entry_of(&script);
        let scope = cutscene.room.and_then(|room| roots.iter().find(|(_, at)| *at == room).map(|(root, _)| *root));
        if let Some(line) = cutscene.runtime.attempt_to_ask().map(str::to_owned) {
            let asked = match scope {
                Some(scope) => ask(world, scope, &entry, &script, &line, &cutscene.roles, cutscene.room, tick),
                None => Err("a cutscene of the whole world has no room to answer it".to_owned()),
            };
            match asked {
                Ok(request) => cutscene.runtime.asked(request),
                Err(why) => {
                    warn!("cutscene `{script}` cannot try `{line}`: {why}; it goes on as refused");
                    cutscene.runtime.settle_attempt(false);
                }
            }
        } else if let Some(request) = cutscene.runtime.attempt {
            let mailbox = scope.and_then(|scope| world.get::<ActionMailbox>(scope));
            let Some(mailbox) = mailbox else {
                // The room or its mailbox is gone: no answer can come.
                cutscene.runtime.settle_attempt(false);
                continue;
            };
            let rows = mailbox.history().entries;
            let ticket = mailbox.pending_ticket(&entry, request).cloned();
            let ours = |row: &&ambition_extension_sdk::action::ActionJournalEntry| {
                row.result.ticket.request == request && row.result.ticket.entry == entry
            };
            let succeeded = |stage: ActionStage| matches!(stage, ActionStage::Applied | ActionStage::Completed);
            if let Some(row) = rows.iter().filter(ours).find(|row| row.result.terminal) {
                cutscene.runtime.settle_attempt(succeeded(row.result.stage));
            } else if cutscene.runtime.attempt_to_cancel().is_some() {
                let canceled = match (scope, ticket) {
                    (Some(scope), Some(ticket)) => cancel_action(world, scope, &ticket),
                    _ => Err(ActionCancellationRefusal::UnknownTicket),
                };
                match canceled {
                    Ok(()) => {}
                    // It answered in the meantime: the answer decides, read next tick.
                    Err(ActionCancellationRefusal::AlreadyTerminal) => continue,
                    Err(refusal) => warn!(
                        "cutscene `{script}` stopped waiting for its attempt, which cannot be canceled ({}); \
                         its work goes on",
                        refusal.code()
                    ),
                }
                cutscene.runtime.settle_attempt(false);
            }
        }
    }
    world.resource_mut::<ActiveCutscene>().put(playing);
}

/// Ask `line` for its result in `scope`'s mailbox; the request it was asked
/// under.
#[allow(clippy::too_many_arguments)]
fn ask(
    world: &mut World,
    scope: Entity,
    entry: &str,
    script: &str,
    line: &str,
    roles: &[(String, String)],
    room: Option<u32>,
    tick: u64,
) -> Result<u32, String> {
    let catalog = world.get_resource::<CommandCatalog>().ok_or("this composition publishes no commands")?;
    let call = catalog
        .prepare_line(line)
        .map_err(|why| why.to_string())
        .and_then(|call| call.bound(&crate::role_bindings(roles, room)))?;
    let request = u32::try_from(tick).unwrap_or(u32::MAX);
    let asked = ReplyTo { request, selector: entry.to_owned() };
    let reply = begin_action(world, scope, entry, "authored.command", Some(&asked), 0)
        .reply
        .ok_or("the room's mailbox did not take the request")?;
    world.write_message(
        RunAuthoredCommand::prepared(&call, AuthoredAsk::new("cutscene", script.to_owned()))
            .in_room(room.map(LiveRoomInstance::from_ordinal))
            .with_reply(Some(reply)),
    );
    Ok(request)
}
