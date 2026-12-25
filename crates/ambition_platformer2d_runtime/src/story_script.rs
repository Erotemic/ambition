//! Room story scripts read simulation facts and request domain actions.
//! Each invocation belongs to one live room. Records use the room root.

use ambition_characters::actor::{BodyCombat, BodyHealth, CharacterForm};
use ambition_characters::control::DrivingParticipant;
use ambition_extension_host::{
    AdmittedExtensions, ExtensionAppExt, ExtensionInvocations, ExtensionOutbox,
};
use ambition_extension_sdk::{phases::ACTOR_THINK, Port};
use ambition_platformer2d_core as ae;
use ambition_authored_logic::{AuthoredAsk, CommandCatalog, RunAuthoredCommand};
use ambition_platformer2d_shared_tangle::{
    lifecycle::{LiveRoomInstance, LiveRooms, RoomFreeze, RoomInstanceRoot},
    sim_id::SimId,
};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use bevy::prelude::*;

use ambition_world_port::*;

pub fn install(app: &mut App) {
    app.install_extension_trigger::<StoryTickPort, _>(
        ACTOR_THINK,
        "ambition_platformer2d_runtime",
        queue_story::<StoryTickPort>.run_if(ambition_extension_host::trigger_is_bound::<StoryTickPort>),
    );
    app.install_extension_trigger::<StoryBeganPort, _>(
        ACTOR_THINK,
        "ambition_platformer2d_runtime",
        queue_story::<StoryBeganPort>.run_if(ambition_extension_host::trigger_is_bound::<StoryBeganPort>),
    );
    app.install_extension_submitted_request::<StoryCommandPort, _>(
        ACTOR_THINK,
        "ambition_platformer2d_runtime",
        lower_commands,
    );
}

/// A room instance whose `story_began` entries have run. It sits on the room
/// root, beside the records they wrote, so a rewind across the first tick
/// takes both away and the setup runs again.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct StoryBegun { begun: bool }
ambition_extension_sdk::port_record! { StoryBegun { begun: bool } }
impl ambition_platformer2d_core::snapshot::SnapshotState for StoryBegun {
    fn encode(&self, out: &mut Vec<u8>) {
        let mut bytes = Vec::new();
        ambition_extension_sdk::structure::put(self, &mut bytes);
        ambition_platformer2d_core::snapshot::put_bytes(out, &bytes);
    }
    fn decode(reader: &mut ambition_platformer2d_core::snapshot::Reader<'_>) -> Option<Self> {
        ambition_extension_sdk::wire::decode_all(reader.bytes()?, ambition_extension_sdk::structure::read).ok()
    }
}

pub(crate) fn register_rollback_state(registrar: &mut impl ambition_platformer2d_core::snapshot::RollbackRegistrar) {
    registrar.rollback_component_canonical::<StoryBegun>("ambition_platformer2d_runtime", "script.story_begun");
}

/// The selector is a room definition id. Each live instance gets its own
/// invocation: every running tick for `story_tick`, the first for
/// `story_began`.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn queue_story<P: Port<Value = StoryTick>>(
    mut commands: Commands,
    begun: Query<(), With<StoryBegun>>,
    admitted: Res<AdmittedExtensions>,
    time: Res<ambition_time::WorldTime>,
    mut invocations: ResMut<ExtensionInvocations>,
    // A scene holding the room is the room's own fact (`SceneHold`, which
    // playback publishes); a composition without playback has none.
    roots: Query<(Entity, &LiveRoomInstance, Option<&ambition_platformer2d_shared_tangle::lifecycle::SceneHold>), With<RoomInstanceRoot>>,
    bodies: Query<(
        Entity,
        &SimId,
        &CharacterForm,
        &ae::BodyKinematics,
        &ae::BodyGroundState,
        &BodyHealth,
        &BodyCombat,
        Has<DrivingParticipant>,
    )>,
    rooms: LiveRooms,
    specs: LiveRoomSpecs,
    pace: RoomFreeze,
    save: Res<ambition_persistence::save::AmbitionGameSave>,
    #[cfg(feature = "dialogue")]
    conversation: Option<Res<ambition_conversation::ActiveConversation>>,
) {
    if time.sim_dt() <= 0.0 {
        return;
    }
    let selectors: std::collections::BTreeSet<_> = admitted
        .0
        .entries
        .iter()
        .filter(|entry| entry.descriptor.trigger.port == P::KEY)
        .map(|entry| entry.descriptor.trigger.selector.to_string())
        .collect();
    let mut roots: Vec<_> = roots.iter().collect();
    roots.sort_by_key(|(_, room, _)| **room);
    for (root, room, scene_hold) in roots {
        if pace.scale_of(root) <= 0.0 {
            continue;
        }
        let Some(spec) = specs
            .spec_of(root)
            .filter(|spec| selectors.contains(&spec.id))
        else {
            continue;
        };
        let once = P::KEY == StoryBeganPort::KEY;
        if once {
            if begun.contains(root) {
                continue;
            }
            commands.entity(root).insert(StoryBegun {begun: true});
        }
        let busy = ambition_platformer2d_shared_tangle::lifecycle::SceneHold::held(scene_hold);
        #[cfg(feature = "dialogue")]
        let busy = busy || conversation
                .as_ref()
                .is_some_and(|active| active.conversations().any(|live| {
                    live.initiator
                        .or(live.talker)
                        .and_then(|body| rooms.of(body))
                        .is_none_or(|at| at == *room)
                }));
        let mut members: Vec<_> = bodies
            .iter()
            .filter(|(body, ..)| rooms.of(*body) == Some(*room))
            .map(
                |(_, id, form, kin, ground, health, combat, driven)| StoryBody {
                    id: id.as_str().to_owned(),
                    form: form.id().to_owned(),
                    position: [kin.pos.x, kin.pos.y],
                    size: [kin.size().x, kin.size().y],
                    on_ground: ground.on_ground,
                    alive: health.alive(),
                    driven,
                    struck_recently: combat.recently_struck(),
                },
            )
            .collect();
        members.sort_by(|a, b| a.id.cmp(&b.id));
        let mut flags: Vec<_> = save
            .data()
            .flags()
            .iter()
            .filter(|flag| flag.on)
            .map(|flag| flag.id.clone())
            .collect();
        flags.sort();
        let mut marks: Vec<_> = spec
            .debug_labels
            .iter()
            .map(|label| {
                let at = label.payload.position;
                StoryMark {
                    name: label.name.clone(),
                    position: [at.x, at.y],
                }
            })
            .collect();
        marks.sort_by(|a, b| a.name.cmp(&b.name));
        invocations.trigger::<P>(
            &ACTOR_THINK,
            spec.id.clone(),
            root,
            None,
            false,
            StoryTick {
                busy,
                flags,
                bodies: members,
                marks,
            },
        );
    }
}

fn lower_commands(world: &mut World) {
    use ambition_platformer2d_shared_tangle::action_results::publish_action_result;
    use ambition_extension_sdk::action::ActionStage;
    let submitted: Vec<_> = world.resource_mut::<ExtensionOutbox>().drain::<StoryCommandPort>(&ACTOR_THINK);
    for submitted in submitted {
        let dispatch = ambition_platformer2d_shared_tangle::action_results::begin_action_request::<StoryCommandPort>(
            world, submitted.state_scope, &submitted.entry, &submitted.value);
        if !dispatch.execute { continue; }
        let room = world.get::<LiveRoomInstance>(submitted.scope).copied()
            .or_else(|| world.get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>(submitted.scope).map(|at| at.0));
        let prepared = room.ok_or_else(|| "The caller has no live room.".to_owned())
            .and_then(|_| world.resource::<CommandCatalog>().prepare_line(&submitted.value.line).map_err(|problem| problem.to_string()));
        match prepared {
            Ok(prepared) => {
                world.write_message(RunAuthoredCommand::prepared(&prepared,
                    AuthoredAsk::new("script", submitted.entry.to_string())).in_room(room).with_reply(dispatch.reply));
            }
            Err(problem) => {
                publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Rejected, true,
                    "command_invalid", problem.clone(), Vec::new());
                warn!("story command from {} refused: {problem}", submitted.entry);
            }
        }
    }
}
