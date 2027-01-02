//! Commands are written after actor decisions. Keep them in the caller's scope until its next decision.
use super::*;
use ambition_authored_logic::{
    AuthoredArg, CommandContext, CommandId, CommandOutcome, Deferred, DeferredCancel, ParamKind,
    ParamSpec, commands::PublishedCommand,
};
use ambition_extension_host::{Admitted, InvocationEvent, InvocationReceipt};
use ambition_extension_sdk::{script::ScriptValue, structure::Field};
use ambition_platformer2d_shared_tangle::{
    action_results::{ActionOutcome, ActionReply, ActionStage, action_is_pending, publish_outcome},
    lifecycle::{
        LiveBodies, LiveBodyId, live_room_root_for, live_session_scope, session_world_entity,
    },
};
use ambition_world_port::commands::{ArgumentKind, Command as Call, CommandPort};
use std::collections::BTreeMap;

const RAN: ActionOutcome = ActionOutcome::ends(
    "ran",
    ActionStage::Completed,
    "the entry committed its record and requests",
);
const FAULT: ActionOutcome =
    ActionOutcome::ends("faulted", ActionStage::Failed, "the command entry failed");
const GONE: ActionOutcome = ActionOutcome::ends(
    "gone",
    ActionStage::Canceled,
    "the caller or the command left",
);

pub(super) fn install(app: &mut App) {
    app.init_resource::<Bindings>().init_resource::<Receipts>();
    ambition_extension_host::query::register::<CommandPort>(app);
    ambition_extension_host::reload::link_candidates_with(app, |world, _, candidate| {
        collect(world, candidate).map(|_| ())
    });
    ambition_extension_host::reload::on_publication(app, publish);
    app.install_extension_trigger::<CommandPort, _>(
        ACTOR_THINK,
        "ambition_platformer2d_runtime",
        deliver.run_if(any_with_component::<PendingCommands>),
    );
}

#[derive(Resource, Default)]
struct Bindings(BTreeMap<CommandId, (String, u64)>);

fn collect(
    world: &World,
    admitted: &Admitted,
) -> Result<(Bindings, Vec<PublishedCommand>), String> {
    let mut bindings = Bindings::default();
    let mut commands = Vec::new();
    let catalog = world.get_resource::<CommandCatalog>();
    for entry in &admitted.entries {
        if entry.descriptor.trigger.port != CommandPort::KEY {
            continue;
        }
        let name = entry.descriptor.trigger.selector.as_ref();
        let id = CommandId::parse(name)
            .ok_or_else(|| format!("{}: expected provider.verb, got {name}", entry.path))?;
        let owner = world
            .get_resource::<CommandDomains>()
            .and_then(|domains| domains.0.get(id.domain()))
            .map(String::as_str)
            .unwrap_or_else(|| id.domain());
        if owner != entry.module.provider.as_ref() {
            return Err(format!(
                "{} cannot publish a command for {}",
                entry.path,
                id.domain()
            ));
        }
        if catalog.is_some_and(|c| {
            c.describe_domain(id.domain())
                .any(|row| c.is_native(&row.id))
        }) || bindings
            .0
            .insert(id.clone(), (entry.path.clone(), entry.module_identity))
            .is_some()
        {
            return Err(format!("{name} already has an owner"));
        }
        let spec = entry
            .settings::<CommandPort>()
            .ok_or_else(|| format!("missing declaration for {name}"))?;
        let params = spec
            .args
            .iter()
            .map(|arg| ParamSpec {
                name: arg.name.clone(),
                summary: "module argument",
                kind: match arg.kind {
                    ArgumentKind::Name => ParamKind::Name,
                    ArgumentKind::Truth => ParamKind::Truth,
                    ArgumentKind::Number => ParamKind::Number,
                    ArgumentKind::Individual => ParamKind::Individual,
                },
            })
            .collect();
        commands.push(PublishedCommand {
            id,
            summary: spec.doc.clone(),
            params,
        });
    }
    Ok((bindings, commands))
}

fn publish(world: &mut World, admitted: &Admitted) {
    let (bindings, commands) = collect(world, admitted)
        .unwrap_or_else(|problem| panic!("module command admission: {problem}"));
    world.insert_resource(bindings);
    world
        .get_resource_or_init::<CommandCatalog>()
        .replace_modules(
            commands,
            queue,
            Deferred {
                outcomes: &[RAN, FAULT, GONE],
                cancel: DeferredCancel::PendingTicket,
            },
        );
}

#[derive(Clone, Debug, serde::Serialize)]
struct Pending {
    name: String,
    identity: u64,

    caller: Option<String>,
    bytes: Vec<u8>,
    reply: Option<ActionReply>,
}

#[derive(Component, Clone, Debug, Default, serde::Serialize)]
pub(super) struct PendingCommands(Vec<Pending>);

impl PendingCommands {
    pub(super) fn probe(&self) -> u64 {
        ae::snapshot::checksum_bytes(&ae::snapshot::canonical::encode(self).expect("pending commands"))
    }
}

fn queue(
    world: &mut World,
    command: &PublishedCommand,
    args: &[AuthoredArg],
    context: &CommandContext,
) -> CommandOutcome {
    let root = match context
        .caller
        .as_ref()
        .and_then(|c| c.room)
        .or(context.room)
    {
        Some(room) => {
            live_session_scope(world).and_then(|session| live_room_root_for(world, session, room))
        }
        None => session_world_entity(world),
    };
    let Some(root) = root else {
        return CommandOutcome::refused("the caller has no live scope");
    };
    let mut fields = Vec::with_capacity(args.len());
    for (spec, arg) in command.params.iter().zip(args) {
        let value = match arg {
            AuthoredArg::Name(s) => ScriptValue::Text(s.clone()),
            AuthoredArg::Number(n) => ScriptValue::Num(*n as f32),
            AuthoredArg::Truth(t) => ScriptValue::Bool(*t),
            AuthoredArg::Reference(id) | AuthoredArg::Occupant(id, _) => {
                ScriptValue::Text(id.as_str().into())
            }
            AuthoredArg::Role(name) => {
                return CommandOutcome::refused(format!("unbound role {name}"));
            }
        };
        fields.push((spec.name.clone(), value));
    }
    let args = match ScriptValue::from_script(&ScriptValue::Map(fields)) {
        Ok(v) => v,
        Err(problem) => return CommandOutcome::refused(problem),
    };
    let mut bytes = Vec::new();
    CommandPort::encode(&Call { args }, &mut bytes);
    let pending = Pending {
        name: command.id.to_string(),
        identity: world.resource::<Bindings>().0[&command.id].1,
        caller: context
            .caller
            .as_ref()
            .map(|c| c.sim_id.as_str().to_owned()),

        bytes,
        reply: context.reply.clone(),
    };
    if let Some(mut queue) = world.get_mut::<PendingCommands>(root) {
        queue.0.push(pending);
    } else {
        world
            .entity_mut(root)
            .insert(PendingCommands(vec![pending]));
    }
    CommandOutcome::Queued
}

// Receipts exist only between submission and settlement in the same phase.
#[derive(Default, Resource)]
struct Receipts(Vec<Option<ActionReply>>);
fn settle(world: &mut World, _: Entity, index: u64, event: InvocationEvent) {
    if event == InvocationEvent::Started {
        return;
    }
    let Some(reply) = world.resource_mut::<Receipts>().0[index as usize].take() else {
        return;
    };
    let result = match event {
        InvocationEvent::Committed => RAN,
        InvocationEvent::Faulted => FAULT,
        _ => GONE,
    };
    publish_outcome(world, Some(&reply), &result, Vec::new());
}

fn caller(In(body): In<LiveBodyId>, bodies: LiveBodies) -> Option<Entity> {
    bodies.entity_of(&body)
}
fn ready(
    roots: Query<(Entity, Option<&LiveRoomInstance>), With<PendingCommands>>,
    freeze: RoomFreeze,
    replay: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>>,
) -> Vec<(Entity, Option<LiveRoomInstance>)> {
    let mut ready: Vec<_> = roots
        .iter()
        .filter(|(root, room)| replay.as_ref().is_none_or(|r| r.allows(room.copied())) && freeze.scale_of(*root) > 0.0)
        .map(|(root, room)| (root, room.copied()))
        .collect();
    ready.sort_by_key(|(_, room)| *room);
    ready
}
fn deliver(world: &mut World) {
    world.resource_mut::<Receipts>().0.clear();
    let roots = world
        .run_system_cached(ready)
        .expect("read pending command scopes");
    for (root, room) in roots {
        let Some(queue) = world.entity_mut(root).take::<PendingCommands>() else {
            continue;
        };
        for call in queue.0 {
            if !action_is_pending(world, call.reply.as_ref()) {
                continue;
            }
            let subject = if let Some(id) = call.caller {
                world
                    .run_system_cached_with(caller, LiveBodyId::new(SimId::from_snapshot(id), room))
                    .ok()
                    .flatten()
            } else {
                Some(root)
            };
            let binding = CommandId::parse(&call.name)
                .and_then(|id| world.resource::<Bindings>().0.get(&id))
                .filter(|(_, identity)| *identity == call.identity);
            let Some((subject, (path, _))) = subject.zip(binding.cloned()) else {
                publish_outcome(world, call.reply.as_ref(), &GONE, Vec::new());
                continue;
            };
            let Ok(value) =
                ambition_extension_sdk::wire::decode_all(&call.bytes, CommandPort::decode)
            else {
                publish_outcome(world, call.reply.as_ref(), &FAULT, Vec::new());
                continue;
            };
            if let Some(reply) = call.reply {
                let mut receipts = world.resource_mut::<Receipts>();
                let sequence = receipts.0.len() as u64;
                receipts.0.push(Some(reply));
                world
                    .resource_mut::<ExtensionInvocations>()
                    .trigger_entry_with_receipt::<CommandPort>(
                        &ACTOR_THINK,
                        path,
                        call.name,
                        subject,
                        value,
                        InvocationReceipt {
                            sequence,
                            notify: settle,
                        },
                    );
            } else {
                world
                    .resource_mut::<ExtensionInvocations>()
                    .trigger_entry::<CommandPort>(&ACTOR_THINK, path, call.name, subject, value);
            }
        }
    }
}
