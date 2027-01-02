//! The script port for playback: a module asks for a cutscene and, when it
//! asked for a reply, hears when the cutscene starts and ends.
//!
//! Installed with playback. A composition that leaves playback out offers no
//! `play_cutscene` port, so a module that requires it is refused at admission.

use ambition_extension_host::{ExtensionAppExt, ExtensionOutbox};
use ambition_extension_sdk::action::ActionStage;
use ambition_extension_sdk::phases::ACTOR_THINK;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
use ambition_world_port::PlayCutscenePort;
use bevy::prelude::*;

const OWNER: &str = env!("CARGO_PKG_NAME");

/// What `story.play_cutscene` answers.
const OUTCOMES: &[ambition_platformer2d_shared_tangle::action_results::ActionOutcome] = {
    use ambition_platformer2d_shared_tangle::action_results::ActionOutcome as O;
    &[
        O { code: "cutscene_queued", stage: ActionStage::Admitted, terminal: false, subjects: &[],
            meaning: "the scene waits its turn in the caller's room" },
        O { code: "cutscene_started", stage: ActionStage::Applied, terminal: false, subjects: &[],
            meaning: "the scene began playing" },
        O::ends("cutscene_ended", ActionStage::Completed, "the scene played to its end"),
        O { code: "cutscene_not_played", stage: ActionStage::Failed, terminal: true, subjects: &[],
            meaning: "the queued scene left the queue without playing" },
        O::refusal("run_exhausted", "the room has no more run numbers"),
        O::ends("cutscene_failed", ActionStage::Failed, "a required beat failed"),
        O::refusal("unknown_cutscene", "no scene of that id, or this profile plays no cutscenes"),
        O::refusal("scene_refused", "the composed scene does not read, or a line of it does not prepare (the message says which)"),
        O::refusal("no_room", "the caller is in no live room"),
        O::refusal("cutscene_already_seen", "the scene's seen flag is set"),
        O::refusal("cutscene_ask_queue_full", "the caller already waits on as many scenes as it may"),
    ]
};

pub(crate) fn install(app: &mut App) {
    app.install_extension_submitted_request::<PlayCutscenePort, _>(ACTOR_THINK, OWNER, lower_cutscenes);
    ambition_platformer2d_shared_tangle::action_results::declare_action_domain(app, "story.play_cutscene",
        ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Unsupported, OUTCOMES);

}

pub(crate) fn register_rollback_state(registrar: &mut impl ambition_platformer2d_core::snapshot::RollbackRegistrar) {
    registrar.rollback_component_canonical::<CutsceneAsks>(OWNER, "script.cutscene_asks");
}

/// A `play_cutscene` with a reply, waiting for its cutscene to start or end.
#[derive(Clone, Debug, PartialEq)]
pub struct CutsceneAsk {
    run: u32,
    room: u32,
    ticket: ambition_extension_sdk::action::ActionTicket,
}
ambition_extension_sdk::port_record! { CutsceneAsk { run: u32, room: u32,
    ticket: ambition_extension_sdk::action::ActionTicket } }

/// The cutscenes a scope asked for and has not been answered about. It sits
/// on the entity whose mailbox holds the tickets, so it rewinds with them.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct CutsceneAsks { rows: Vec<CutsceneAsk> }
ambition_extension_sdk::port_record! { CutsceneAsks { rows: Vec<CutsceneAsk> } }
impl ambition_platformer2d_core::snapshot::SnapshotState for CutsceneAsks {
    fn encode(&self, out: &mut Vec<u8>) {
        let mut bytes = Vec::new();
        ambition_extension_sdk::structure::put(self, &mut bytes);
        ambition_platformer2d_core::snapshot::put_bytes(out, &bytes);
    }
    fn decode(reader: &mut ambition_platformer2d_core::snapshot::Reader<'_>) -> Option<Self> {
        ambition_extension_sdk::wire::decode_all(reader.bytes()?, ambition_extension_sdk::structure::read).ok()
    }
}
/// The most cutscene asks one scope holds unanswered.
pub const MAX_CUTSCENE_ASKS: usize = 8;

fn caller_room(world: &World, scope: Entity) -> Option<LiveRoomInstance> {
    world.get::<LiveRoomInstance>(scope).copied()
        .or_else(|| world.get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>(scope).map(|at| at.0))
}

fn lower_cutscenes(world: &mut World) {
    use ambition_extension_sdk::action::ActionStage;
    use ambition_platformer2d_shared_tangle::action_results::{begin_action_request, publish_action_result};
    let submitted: Vec<_> = world.resource_mut::<ExtensionOutbox>().drain::<PlayCutscenePort>(&ACTOR_THINK);
    for submitted in submitted {
        let dispatch = begin_action_request::<PlayCutscenePort>(world, submitted.state_scope, &submitted.entry, &submitted.value);
        if !dispatch.execute { continue; }
        let id = submitted.value.id;
        let mut detail = String::new();
        let asks_full = dispatch.reply.is_some() && world.get::<CutsceneAsks>(submitted.state_scope)
            .is_some_and(|asks| asks.rows.len() >= MAX_CUTSCENE_ASKS);
        let checked = (|| -> Result<(u32, Option<ambition_cutscene::CutsceneScript>), &'static str> {
            // No library or queue: this profile plays no cutscenes.
            if !world.contains_resource::<ambition_cutscene::CutsceneTriggerQueue>() {
                return Err("unknown_cutscene");
            }
            // A composed scene is checked as the library's scripts are: read,
            // and every line prepared, before it is queued.
            let composed = match submitted.value.scene.as_deref() {
                Some(text) => {
                    let scene = ambition_cutscene::CutsceneScript::composed(&id, text).map_err(|why| {
                        detail = why;
                        "scene_refused"
                    })?;
                    let refused = crate::script_line_refusals(
                        &scene,
                        world.get_resource::<ambition_authored_logic::CommandCatalog>(),
                        world.get_resource::<ambition_authored_logic::ConditionCatalog>(),
                    );
                    if !refused.is_empty() {
                        detail = refused.join("; ");
                        return Err("scene_refused");
                    }
                    Some(scene)
                }
                None => None,
            };
            let library = world.get_resource::<ambition_cutscene::CutsceneLibrary>();
            let script = composed.as_ref().or_else(|| library.and_then(|library| library.get(&id))).ok_or("unknown_cutscene")?;
            let room = caller_room(world, submitted.scope).ok_or("no_room")?;
            if script.seen_flag.as_deref().is_some_and(|seen| world.get_resource::<ambition_persistence::save::AmbitionGameSave>()
                .is_some_and(|save| save.data().flag(seen))) {
                return Err("cutscene_already_seen");
            }
            if asks_full { return Err("cutscene_ask_queue_full"); }
            Ok((room.ordinal(), composed))
        })();
        match checked {
            Ok((room, composed)) => {
                let mut queue = world.resource_mut::<ambition_cutscene::CutsceneTriggerQueue>();
                use ambition_cutscene::Admission;
                let run = match queue.admit(id, Some(room), composed) {
                    Admission::Joined(run) | Admission::Created(run) => run,
                    Admission::Refused => {
                        publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Rejected, true, "run_exhausted", "", Vec::new());
                        continue;
                    }
                };
                if let Some(reply) = dispatch.reply.as_ref() {
                    world.entity_mut(submitted.state_scope).entry::<CutsceneAsks>().or_default().into_mut().rows
                        .push(CutsceneAsk {run, room, ticket: reply.ticket.clone()});
                    publish_action_result(world, Some(reply), ActionStage::Admitted, false, "cutscene_queued", "", Vec::new());
                }
            }
            Err(code) => {
                if dispatch.reply.is_none() {
                    warn!("cutscene {id:?} from {} refused: {code} {detail}", submitted.entry);
                }
                publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Rejected, true, code, &detail, Vec::new());
            }
        }
    }
}

/// Answer only at a playback boundary. An empty scene crosses both in one tick.
pub(crate) fn notify(commands: &mut Commands, room: Option<u32>, run: u32, stage: ActionStage, code: &'static str) {
    use ambition_extension_sdk::action::ActionResult;
    use ambition_platformer2d_shared_tangle::action_results::{ActionMailbox, publish_action_result_on_entity};
    let Some(room) = room else { return };
    if run == 0 { return; }
    commands.queue(move |world: &mut World| {
        let now = world.get_resource::<ambition_time::SimTick>().map_or(0, |tick| tick.0);
        let terminal = stage != ActionStage::Applied;
        let mut answers = Vec::new();
        let mut holders = world.query::<(Entity, &mut CutsceneAsks, Option<&ActionMailbox>)>();
        for (holder, mut asks, mailbox) in holders.iter_mut(world) {
            if !asks.rows.iter().any(|a| (a.room, a.run) == (room, run)) { continue; }
            asks.rows.retain(|ask| {
                if (ask.room, ask.run) != (room, run) { return true; }
                if !mailbox.is_some_and(|m| m.is_pending(&ask.ticket)) { return false; }
                answers.push((holder, ask.ticket.clone()));
                !terminal
            });
        }
        for (holder, ticket) in answers {
            publish_action_result_on_entity(world, holder, ActionResult {
                ticket, stage, terminal, tick: now, code: code.into(),
                message: String::new(), subjects: Vec::new(),
            });
        }
    });
}
