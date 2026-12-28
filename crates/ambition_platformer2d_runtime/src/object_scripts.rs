//! The scripts of the placed objects of a room (`RoomSpec::object_scripts`):
//! bound one time in each live room, on the road of `attach_behaviors`.
//!
//! A script that cannot be bound is named in the log, and its room opens
//! without it.

use ambition_extension_host::{AdmittedExtensions, ExtensionSet};
use ambition_extension_sdk::{phases::ACTOR_THINK, script::ScriptValue, ObjectRef};
use ambition_platformer2d_shared_tangle::lifecycle::*;
use ambition_platformer2d_world::object_templates::{FieldValue, ObjectScript, ScriptThing};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use ambition_world_port::{behavior::*, object_target::ObjectTarget};
use bevy::{ecs::system::SystemState, prelude::*};

/// A room instance whose placed objects have their scripts. It sits on the
/// room root, so a rewind across the first tick takes it away with them.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct ObjectScriptsBound;
impl ambition_platformer2d_core::snapshot::SnapshotState for ObjectScriptsBound {
    fn encode(&self, _: &mut Vec<u8>) {}
    fn decode(_: &mut ambition_platformer2d_core::snapshot::Reader<'_>) -> Option<Self> {
        Some(Self)
    }
}

pub(crate) fn register_rollback_state(registrar: &mut impl ambition_platformer2d_core::snapshot::RollbackRegistrar) {
    registrar.rollback_component_canonical::<ObjectScriptsBound>("ambition_platformer2d_runtime", "script.object_scripts_bound");
}

pub(crate) fn install(app: &mut App) {
    let schedule = ambition_extension_host::extension_schedule(app.world()).expect("the extension host is installed first");
    app.add_systems(
        schedule,
        bind.run_if(a_room_waits)
            .in_set(ExtensionSet::Phase(ACTOR_THINK))
            .before(ExtensionSet::Collect(ACTOR_THINK)),
    );
}

type Waiting = (With<RoomInstanceRoot>, Without<ObjectScriptsBound>);

fn a_room_waits(roots: Query<Entity, Waiting>, specs: LiveRoomSpecs) -> bool {
    roots.iter().any(|root| specs.spec_of(root).is_some_and(|spec| !spec.object_scripts.is_empty()))
}

fn bind(world: &mut World) {
    let mut state = SystemState::<(Query<(Entity, &LiveRoomInstance, &SessionScopedEntity), Waiting>, LiveRoomSpecs)>::new(world);
    let Ok((roots, specs)) = state.get(world) else { return };
    let mut rooms: Vec<_> = roots
        .iter()
        .filter_map(|(root, room, session)| Some((root, *room, session.0, specs.spec_of(root)?)))
        .filter(|(.., spec)| !spec.object_scripts.is_empty())
        .map(|(root, room, session, spec)| (root, room, session, spec.id.clone(), spec.object_scripts.clone()))
        .collect();
    rooms.sort_by_key(|(_, room, session, ..)| (*session, *room));
    for (root, room, session, id, scripts) in rooms {
        let index = AuthoredObjectIndex::capture(world);
        let find = |thing: &ScriptThing| -> Result<Option<ObjectRef>, AuthoredLookupError> {
            for placement in &thing.placements {
                match index.resolve(session, room, &id, placement) {
                    Err(AuthoredLookupError::Absent) => {}
                    found => return found.map(Some),
                }
            }
            Ok(None)
        };
        // A thing of the room that has no address yet has one on a later tick.
        if scripts.iter().flat_map(|script| &script.things).any(|thing| find(thing) == Err(AuthoredLookupError::Unpublished)) {
            continue;
        }
        for script in &scripts {
            let named = |what: String| format!("room `{id}`, object `{}`, script `{}` on `{}`: {what}", script.object, script.module, script.on);
            let references: Vec<(String, ObjectRef)> = script
                .things
                .iter()
                .filter_map(|thing| Some((thing.name.clone(), find(thing).ok().flatten()?)))
                .collect();
            // What the save says is spent is not in the room, and needs no script.
            let Some((_, on)) = references.iter().find(|(name, _)| *name == script.on).cloned() else {
                info!("{}", named("the room does not have it".into()));
                continue;
            };
            let references: Vec<_> = references.into_iter().map(|(name, object)| (name, ObjectTarget::Live(object))).collect();
            let bound = binding(world, script, &references).and_then(|binding| {
                crate::object_behaviors::attach_to(world, on, &[binding])
            });
            if let Err(why) = bound {
                error!("{}", named(format!("not bound: {why}")));
            }
        }
        world.entity_mut(root).insert(ObjectScriptsBound);
    }
}

/// The binding of `script`: each entry of its module that a behavior can have
/// is a method with the entry's name, and one for a fact hears it of the part
/// it is on and of each part it names.
pub fn binding(world: &World, script: &ObjectScript, references: &[(String, ObjectTarget)]) -> Result<BehaviorBinding, String> {
    let admitted = &world.resource::<AdmittedExtensions>().0;
    let sources = world.resource::<crate::behavior_events::NativeSources>();
    let prefix = format!("{}/", script.module);
    let mut methods = Vec::new();
    let mut subscriptions = Vec::new();
    for entry in admitted.entries.iter().filter(|entry| entry.path.starts_with(&prefix)) {
        let name = &entry.path[prefix.len()..];
        if !script.entries.is_empty() && !script.entries.iter().any(|wanted| wanted == name) {
            continue;
        }
        let fact = sources.for_entry(entry).is_some();
        if !fact && !crate::object_behaviors::method_bound(admitted, &entry.path) {
            continue;
        }
        methods.push(BehaviorMethod { name: name.to_owned(), entry: entry.path.clone() });
        if fact {
            let heard = std::iter::once(&script.on).chain(&script.hears);
            subscriptions.extend(heard.filter(|name| references.iter().any(|(known, _)| known == *name)).map(|source| {
                BehaviorSubscription { key: format!("{source}.{name}"), source: source.clone(), method: name.to_owned() }
            }));
        }
    }
    if let Some(missing) = script.entries.iter().find(|wanted| !methods.iter().any(|method| method.name == **wanted)) {
        return Err(format!("the module has no entry `{missing}` that an object can run"));
    }
    if methods.is_empty() {
        return Err("no module of this name has an entry that an object can run".into());
    }
    let values = script.values.iter().map(|(name, value)| {
        let value = match value {
            FieldValue::Bool(value) => ScriptValue::Bool(*value),
            FieldValue::Int(value) => ScriptValue::Int(*value),
            FieldValue::Float(value) => ScriptValue::Num(*value as f32),
            FieldValue::Text(value) => ScriptValue::Text(value.clone()),
        };
        (name.clone(), value)
    });
    Ok(BehaviorBinding {
        key: script.key.clone(),
        methods,
        subscriptions,
        references: references.to_vec(),
        params: ScriptValue::Map(values.collect()),
        state: Vec::new(),
    })
}
