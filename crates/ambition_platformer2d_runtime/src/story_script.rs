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

mod commands;
mod clock;
mod defeats;
mod blocks;

/// Each key is a command domain. Its value names the provider that owns it.
#[derive(Resource, Clone, Default)]
pub struct CommandDomains(pub std::collections::BTreeMap<String, String>);

pub fn install(app: &mut App) {
    commands::install(app);
    clock::install(app);
    defeats::install(app);
    blocks::install(app);
    #[cfg(feature = "ambition_breakables")]
    app.install_extension_observation::<RoomPropsPort>(
        ambition_extension_sdk::phases::BOSS_CONDUCT,
        "ambition_platformer2d_runtime",
        props_in_room,
    );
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
    app.install_extension_submitted_request::<ObjectPushPort, _>(
        ACTOR_THINK,
        "ambition_platformer2d_runtime",
        push_objects,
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
    registrar.rollback_component_clone_probed::<blocks::Strikes>("ambition_platformer2d_runtime","script.contacts",blocks::Strikes::probe);
    registrar.rollback_component_clone_probed::<blocks::Changes>("ambition_platformer2d_runtime","script.blocks",blocks::probe);
    registrar.rollback_component_clone_probed::<clock::Visits>("ambition_platformer2d_runtime","script.visits",clock::Visits::probe);
    registrar.rollback_component_clone_probed::<clock::EventClock>("ambition_platformer2d_runtime","script.clock",clock::EventClock::probe);
    registrar.rollback_component_canonical::<defeats::Defeats>("ambition_platformer2d_runtime","script.defeats");
    registrar.rollback_component_canonical::<defeats::Returned>("ambition_platformer2d_runtime","script.returned");
    registrar.rollback_component_clone_probed::<commands::PendingCommands>(
        "ambition_platformer2d_runtime", "script.pending_commands", commands::PendingCommands::probe,
    );
    registrar.rollback_component_canonical::<StoryBegun>("ambition_platformer2d_runtime", "script.story_begun");
}

#[cfg(feature = "ambition_breakables")]
fn prop_view(
    prop: &ambition_breakables::BreakableFeature,
    bounds: &ae::CenteredAabb,
    loose: Option<&ambition_held_items::LooseProp>,
    settled: bool,
    object: ambition_extension_sdk::ObjectRef,
) -> Option<StoryProp> {
    Some(StoryProp {
        key: prop.creation_key.clone()?,
        object,
        position: bounds.center.to_array(),
        size: (bounds.half_size * 2.0).to_array(),
        alive: !prop.broken(),
        hung: loose.is_some_and(|body| body.hung),
        on_ground: settled,
        struck_recently: prop.struck_recently(),
    })
}

#[cfg(feature = "ambition_breakables")]
fn props_in_room(world: &World, scope: Entity) -> Option<Vec<StoryProp>> {
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, object_reference};
    let room = world.get::<InRoomInstance>(scope)?;
    let mut visible = Vec::new();
    if let Some(mut props) = world.try_query::<(
        Entity, &InRoomInstance, &ambition_breakables::BreakableFeature,
        &ae::CenteredAabb, Option<&ambition_held_items::LooseProp>, Has<ambition_held_items::SettledItem>,
    )>() {
        visible.extend(props.iter(world).filter_map(|(entity, at, prop, bounds, loose, settled)| {
            if at != room || prop.creation_key.is_none() { return None; }
            prop_view(prop, bounds, loose, settled, object_reference(world, entity)?)
        }));
    }
    visible.sort_by_key(|prop| prop.object);
    Some(visible)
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
    #[cfg(feature = "ambition_breakables")]
    objects: ambition_platformer2d_shared_tangle::lifecycle::LiveObjects,
    #[cfg(feature = "ambition_breakables")]
    props: Query<(Entity, &ambition_breakables::BreakableFeature, &ae::CenteredAabb, Option<&ambition_held_items::LooseProp>, Has<ambition_held_items::SettledItem>)>,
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
    let selectors = admitted.0.bound_on(&P::KEY);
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
        #[cfg(not(feature = "ambition_breakables"))]
        let visible = Vec::new();
        #[cfg(feature = "ambition_breakables")]
        let visible = {
            let mut visible: Vec<_> = props.iter().filter_map(|(entity, prop, bounds, loose, settled)| {
                if rooms.of(entity) != Some(*room) { return None; }
                prop_view(prop, bounds, loose, settled, objects.reference(entity)?)
            }).collect();
            visible.sort_by_key(|prop| prop.object);
            visible
        };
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
                props: visible,
                marks,
            },
        );
    }
}

fn push_objects(world: &mut World) {
    for push in world.resource_mut::<ExtensionOutbox>().drain::<ObjectPushPort>(&ACTOR_THINK) {
        let request = push.value;
        let result = crate::actor_creation::own_creation(world, push.scope, request.object)
            .and_then(|target| {
                let velocity = ae::Vec2::from_array(request.velocity);
                if !velocity.is_finite() {
                    return Err("The velocity must be finite.");
                }
                let mut object = world.entity_mut(target);
                let mut prop = object.get_mut::<ambition_held_items::LooseProp>().ok_or("The object is not loose.")?;
                prop.hung = false;
                prop.launch = Some(velocity);
                object.remove::<ambition_held_items::SettledItem>();
                Ok(())
            });
        if let Err(reason) = result {
            warn!("Object push from {} refused: {reason}", push.entry);
        }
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
                let mut request = RunAuthoredCommand::prepared(&prepared,
                    AuthoredAsk::new("script", submitted.entry.to_string())).in_room(room).with_reply(dispatch.reply);
                if !world.entity(submitted.scope).contains::<RoomInstanceRoot>() {
                    request.caller = world.get::<SimId>(submitted.scope).cloned().map(|id|
                        ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(id, room));
                    request.seat = world.get::<DrivingParticipant>(submitted.scope).map(|driver| driver.0.0);
                }
                world.write_message(request);
            }
            Err(problem) => {
                publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Rejected, true,
                    "command_invalid", problem.clone(), Vec::new());
                warn!("story command from {} refused: {problem}", submitted.entry);
            }
        }
    }
}
