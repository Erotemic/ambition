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
    // After the queue starts a cutscene and before it ticks: a cutscene with
    // no beats starts and ends on one tick, and is seen playing here.
    let sim = ambition_platformer2d_shared_tangle::schedule::SimScheduleExt::sim_schedule(app);
    app.add_systems(
        sim,
        answer_cutscene_asks
            .run_if(|asks: Query<(), With<CutsceneAsks>>| !asks.is_empty())
            .after(crate::drain_cutscene_triggers)
            .before(crate::tick_active_cutscene)
            .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::Cutscene),
    );
}

pub(crate) fn register_rollback_state(registrar: &mut impl ambition_platformer2d_core::snapshot::RollbackRegistrar) {
    registrar.rollback_component_canonical::<CutsceneAsks>(OWNER, "script.cutscene_asks");
}

/// A `play_cutscene` with a reply, waiting for its cutscene to start or end.
#[derive(Clone, Debug, PartialEq)]
pub struct CutsceneAsk {
    id: String,
    room: u32,
    ticket: ambition_extension_sdk::action::ActionTicket,
    began: bool,
}
ambition_extension_sdk::port_record! { CutsceneAsk { id: String, room: u32,
    ticket: ambition_extension_sdk::action::ActionTicket, began: bool } }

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
                        world.get_resource::<ambition_platformer2d_shared_tangle::authored_logic::CommandCatalog>(),
                        world.get_resource::<ambition_platformer2d_shared_tangle::authored_logic::ConditionCatalog>(),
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
                match composed {
                    Some(scene) => queue.request_scene_in(scene, room),
                    None => queue.request_in(id.clone(), room),
                }
                if let Some(reply) = dispatch.reply.as_ref() {
                    world.entity_mut(submitted.state_scope).entry::<CutsceneAsks>().or_default().into_mut().rows
                        .push(CutsceneAsk {id, room, ticket: reply.ticket.clone(), began: false});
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

/// Answer each asked cutscene from playback: `started` the first tick it is
/// seen playing, and terminal `cutscene_ended` the first tick after it stops.
/// One that is neither playing nor waiting in the queue and never began was
/// passed over by the queue (its seen flag was set meanwhile): `cutscene_not_played`.
fn answer_cutscene_asks(world: &mut World) {
    use ambition_extension_sdk::action::{ActionResult, ActionStage};
    use ambition_platformer2d_shared_tangle::action_results::ActionMailbox;
    let now = world.get_resource::<ambition_time::SimTick>().map_or(0, |tick| tick.0);
    let playing: Vec<(String, u32)> = world
        .get_resource::<ambition_cutscene::ActiveCutscene>()
        .map(|active| active.iter().filter_map(|cutscene| Some((cutscene.script_id().to_owned(), cutscene.room?))).collect())
        .unwrap_or_default();
    let queued = world.get_resource::<ambition_cutscene::CutsceneTriggerQueue>().map(|queue| queue.0.clone()).unwrap_or_default();
    let replay = world.get_resource::<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>().cloned();
    let mut holders = world.query_filtered::<Entity, With<CutsceneAsks>>();
    let holders: Vec<Entity> = holders.iter(world).collect();
    for holder in holders {
        let mut asks = world.get::<CutsceneAsks>(holder).unwrap().clone();
        let mut answers = Vec::new();
        asks.rows.retain_mut(|ask| {
            if replay.as_ref().is_some_and(|replay| !replay.allows(Some(LiveRoomInstance::from_ordinal(ask.room)))) {
                return true;
            }
            let plays = playing.iter().any(|(id, room)| *id == ask.id && *room == ask.room);
            let waits = queued.iter().any(|trigger| trigger.id == ask.id && trigger.room == Some(ask.room));
            if plays {
                if !ask.began {
                    ask.began = true;
                    answers.push((ask.ticket.clone(), ActionStage::Applied, false, "cutscene_started"));
                }
                true
            } else if ask.began {
                answers.push((ask.ticket.clone(), ActionStage::Completed, true, "cutscene_ended"));
                false
            } else if waits {
                true
            } else {
                answers.push((ask.ticket.clone(), ActionStage::Failed, true, "cutscene_not_played"));
                false
            }
        });
        let Some(mailbox) = world.get::<ActionMailbox>(holder) else {
            world.entity_mut(holder).remove::<CutsceneAsks>();
            continue;
        };
        // A canceled or expired ticket is no longer waited for.
        asks.rows.retain(|ask| mailbox.is_pending(&ask.ticket));
        for (ticket, stage, terminal, code) in answers {
            ambition_platformer2d_shared_tangle::action_results::publish_action_result_on_entity(world,
                holder, ActionResult {ticket, stage, terminal, tick: now, code: code.into(),
                message: String::new(), subjects: Vec::new()});
        }
        if *world.get::<CutsceneAsks>(holder).unwrap() != asks {
            *world.get_mut::<CutsceneAsks>(holder).unwrap() = asks;
        }
    }
}
