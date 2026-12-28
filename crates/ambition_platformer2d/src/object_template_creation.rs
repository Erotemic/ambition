//! `create_object`: the parts of an object template, made while a room runs.
//!
//! The parts are expanded and converted as those of a placed object are, and
//! are made as one batch by [`crate::object_creation`]. So a part can be what
//! that batch can make: a character or a breakable. A lock wall, an exit or a
//! switch belongs to the map; `create_mechanism` makes doors and lifts.

use ambition_breakables::creation::{BreakableCreationLimits, RuntimeBreakable};
use ambition_characters::actor::ActorFaction;
use ambition_entity_catalog::placements::{CharacterBrain, PlacementSchema, SpawnDisposition};
use ambition_extension_host::{ExtensionOutbox, LowersIn};
use ambition_extension_sdk::{action::ActionStage, script::ScriptValue};
use ambition_platformer2d_construction::runtime::{ActorCreationLimits, ComposedInitialization, RuntimeActor};
use ambition_platformer2d_ldtk::{emission_of, RoomEmission};
use ambition_platformer2d_shared_tangle::action_results::{publish_action_result, ActionOutcome};
use ambition_platformer2d_world::object_templates::{ExpandedPart, ObjectUse};
use ambition_platformer2d_world::{governing_rules::RulesOf, rooms::SpawnFacing, world_manifest::WorldManifest};
use ambition_world_port::behavior::BehaviorBinding;
use ambition_world_port::creation::{CreateObject, CreateObjectPort, CREATE_OBJECT_DOMAIN};
use ambition_world_port::object_target::ObjectTarget;
use bevy::{ecs::system::SystemState, prelude::*};

/// What `world.create_object` answers.
const OUTCOMES: &[ActionOutcome] = &[
    ActionOutcome::ends("object_created", ActionStage::Applied, "every part was made; the subjects name them"),
    ActionOutcome::refusal("object_refused", "nothing was made; the message says why"),
];

pub(crate) fn install(app: &mut App) {
    ambition_platformer2d_shared_tangle::action_results::declare_action_domain(app, CREATE_OBJECT_DOMAIN,
        ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Unsupported, OUTCOMES);
    ambition_extension_host::install_submitted_request_in_body_phases!(app, CreateObjectPort,
        "ambition_platformer2d_construction", lower);
}

/// A part, as the batch makes it. Its key is its name in the template.
enum Made {
    Actor { character: String, aabb: ambition_platformer2d_core::Aabb, faction: ActorFaction, face_left: bool },
    Prop { label: String, aabb: ambition_platformer2d_core::Aabb, spec: ambition_entity_catalog::placements::BreakableSpec },
}

fn made(part: ExpandedPart) -> Result<Made, String> {
    let noun = part.noun.clone();
    let RoomEmission { mut enemy_spawns, mut placements, mount_links, .. } = emission_of(part)?;
    if !mount_links.is_empty() {
        return Err("a character that a script makes cannot be `mounted_on` another".into());
    }
    if let Some(spawn) = enemy_spawns.pop() {
        let spec = spawn.payload;
        // What the batch cannot carry is refused, and not dropped.
        let mut carried = ambition_platformer2d_world::rooms::EnemySpawnSpec::new(CharacterBrain::Passive, spec.character_id.clone());
        carried.facing = spec.facing;
        carried.disposition = spec.disposition;
        if carried != spec {
            return Err("an `EnemySpawn` that a script makes states `character_id`, `facing` and `disposition` only".into());
        }
        return Ok(Made::Actor {
            character: spec.character_id.to_string(),
            aabb: spawn.aabb,
            faction: match spec.disposition {
                Some(SpawnDisposition::Peaceful) => ActorFaction::Npc,
                Some(SpawnDisposition::Hostile) | None => ActorFaction::Enemy,
            },
            face_left: spec.facing == SpawnFacing::Left,
        });
    }
    match placements.pop() {
        Some(record) => match record.schema {
            PlacementSchema::Breakable(spec) => Ok(Made::Prop { label: record.name, aabb: record.aabb, spec }),
            _ => Err(format!("a `{noun}` cannot be made while the room runs")),
        },
        None => Err(format!("a `{noun}` belongs to the map, and cannot be made while the room runs")),
    }
}

/// The text of a parameter, as a map states it.
fn params(value: &ScriptValue) -> Result<Vec<(String, String)>, String> {
    match value {
        ScriptValue::Unit => Ok(Vec::new()),
        ScriptValue::Map(rows) => rows
            .iter()
            .map(|(name, value)| {
                let text = match value {
                    ScriptValue::Bool(value) => value.to_string(),
                    ScriptValue::Int(value) => value.to_string(),
                    ScriptValue::Num(value) => value.to_string(),
                    ScriptValue::Text(value) => value.clone(),
                    _ => return Err(format!("the parameter `{name}` is not a number, a text or a yes and no")),
                };
                Ok((name.clone(), text))
            })
            .collect(),
        _ => Err("`params` is a map: `#{price: 5}`".into()),
    }
}

type Rules = SystemState<(RulesOf<'static, 'static, ActorCreationLimits>, RulesOf<'static, 'static, BreakableCreationLimits>)>;

fn lower<L: LowersIn>(world: &mut World, mut rules: Local<Option<Rules>>) {
    let submitted = world.resource_mut::<ExtensionOutbox>().drain::<CreateObjectPort>(&L::PHASE);
    if submitted.is_empty() {
        return;
    }
    let rules = rules.get_or_insert_with(|| SystemState::new(world));
    for submitted in submitted {
        let dispatch = ambition_platformer2d_shared_tangle::action_results::begin_action_request::<CreateObjectPort>(
            world, submitted.state_scope, &submitted.entry, &submitted.value);
        if !dispatch.execute {
            continue;
        }
        let limits = rules.get(world).ok()
            .map(|(actors, props)| (actors.of(submitted.scope).copied().unwrap_or_default(),
                props.of(submitted.scope).copied().unwrap_or_default()))
            .unwrap_or_default();
        let (stage, code, message, subjects) = match create(world, submitted.scope, &submitted.value, limits) {
            Ok(subjects) => (ActionStage::Applied, "object_created", String::new(), subjects),
            Err(why) => (ActionStage::Rejected, "object_refused", format!("template `{}`: {why}", submitted.value.template), Vec::new()),
        };
        publish_action_result(world, dispatch.reply.as_ref(), stage, true, code, message, subjects);
    }
}

fn create(
    world: &mut World,
    caller: Entity,
    request: &CreateObject,
    (actor_limits, prop_limits): (ActorCreationLimits, BreakableCreationLimits),
) -> Result<Vec<ambition_extension_sdk::action::ActionSubject>, String> {
    let template = world
        .get_resource::<WorldManifest>()
        .and_then(|manifest| manifest.object_templates.0.get(&request.template))
        .cloned()
        .ok_or("the game has no template of this name")?;
    if request.id.is_empty() || !request.at.iter().all(|at| at.is_finite()) {
        return Err("it needs an `id` and a place".into());
    }
    if let Some((name, _)) = request.slots.iter().find(|(name, _)| !template.slots.contains(name)) {
        return Err(format!("it has no slot `{name}`"));
    }
    let placed = template
        .expand(&ObjectUse {
            id: &request.id,
            at: (request.at[0].round() as i32, request.at[1].round() as i32),
            flip_x: request.flip_x,
            params: params(&request.params)?,
            slots: Vec::new(),
        })
        .map_err(|problems| problems.join("; "))?;
    let mut names = Vec::new();
    let mut parts = Vec::new();
    for (name, part) in template.parts.keys().zip(placed.parts) {
        parts.push(made(part).map_err(|why| format!("part `{name}`: {why}"))?);
        names.push(name.clone());
    }
    let references: Vec<(String, ObjectTarget)> = names
        .iter()
        .map(|name| (name.clone(), ObjectTarget::Local(name.clone())))
        .chain(request.slots.iter().map(|(name, object)| (name.clone(), ObjectTarget::Live(*object))))
        .collect();
    let mut bindings: Vec<Vec<BehaviorBinding>> = vec![Vec::new(); parts.len()];
    for script in &placed.scripts {
        let on = names.iter().position(|name| *name == script.on)
            .ok_or_else(|| format!("the script `{}` is on the slot `{}`; a script that makes an object can bind one to its parts only", script.module, script.on))?;
        bindings[on].push(ambition_platformer2d_runtime::object_scripts::binding(world, script, &references)
            .map_err(|why| format!("the script `{}`: {why}", script.module))?);
    }
    // The batch has the characters first.
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by_key(|index| matches!(parts[*index], Made::Prop { .. }));
    let groups: Vec<&[BehaviorBinding]> = order.iter().map(|index| bindings[*index].as_slice()).collect();
    let prepared = ambition_platformer2d_runtime::object_behaviors::prepare_creation(world, caller, &groups)?;
    let (mut actors, mut props) = (Vec::new(), Vec::new());
    for (index, owned) in order.iter().zip(prepared) {
        let key = names[*index].clone();
        match &parts[*index] {
            Made::Actor { character, aabb, faction, face_left } => actors.push(RuntimeActor {
                key, character: character.clone(), aabb: *aabb, faction: *faction, face_left: *face_left,
                starting_wallet: None, holds: Vec::new(),
                initialization: ComposedInitialization { root: Default::default(), owned },
            }),
            Made::Prop { label, aabb, spec } => props.push(RuntimeBreakable {
                key, label: label.clone(), aabb: *aabb, spec: spec.clone(),
                initialization: ComposedInitialization { root: (), owned },
            }),
        }
    }
    let created = crate::object_creation::create_objects(world, caller, &actors, &[], actor_limits, &props, prop_limits)?;
    Ok(order.iter().zip(created.actors.into_iter().chain(created.props)).map(|(index, entity)| {
        let mut subject = ambition_platformer2d_shared_tangle::action_results::object_action_subject(world, entity)
            .expect("a published object has a live occurrence");
        subject.key = names[*index].clone();
        subject
    }).collect())
}
