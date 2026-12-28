//! One checked batch of actors and props: every object is built, or none is.
//!
//! Each kind keeps its own checks and rows (`plan_actors`, `plan_breakables`).
//! This adapter reserves one identity range for the whole batch and commits
//! the rows together, so a behavior binding of either kind can name an object
//! of the other kind by its local key.
//!
//! A prop is a breakable, so this adapter joins the runtime's behavior
//! bindings to the breakables domain, and the facade is the one crate that
//! depends on both. A build without the breakables offers neither
//! `world.create_objects` nor `world.create_breakables`; `world.create_actors`
//! is the runtime's.

use std::collections::BTreeMap;

use ambition_breakables::creation::{BreakableCreationLimits, RuntimeBreakable};
use ambition_extension_host::{BodyRecords, ExtensionOutbox, LowersIn};
use ambition_extension_sdk::action::ActionStage;
use ambition_platformer2d_construction::runtime::{
    ActorCreationLimits, ComposedInitialization, RuntimeActor, RuntimeConstruction, RuntimeLink,
};
use ambition_platformer2d_shared_tangle::action_results::{publish_action_result, ActionOutcome};
use ambition_platformer2d_world::governing_rules::RulesOf;
use ambition_world_port::creation::{CreateObjects, CreateObjectsPort, CREATE_OBJECTS_DOMAIN};
use bevy::{ecs::system::SystemState, prelude::*};

/// What `world.create_objects` answers.
const OUTCOMES: &[ActionOutcome] = &[
    ActionOutcome::ends("objects_created", ActionStage::Applied,
        "every requested object was created; the subjects name the actors, then the props"),
    ActionOutcome::refusal("object_creation_refused", "the batch was refused whole; the message says why"),
];

fn install(app: &mut App) {
    ambition_platformer2d_shared_tangle::action_results::declare_action_domain(app, CREATE_OBJECTS_DOMAIN,
        ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Unsupported, OUTCOMES);
    ambition_extension_host::install_submitted_request_in_body_phases!(app, CreateObjectsPort,
        "ambition_platformer2d_construction", lower);
}

/// The ports that create breakables, alone or with actors. Add it after the
/// core group: the ports need its extension host and its behavior bindings.
pub(crate) struct ObjectCreationPlugin;

impl Plugin for ObjectCreationPlugin {
    fn build(&self, app: &mut App) {
        crate::breakable_creation::install(app);
        install(app);
        #[cfg(feature = "ldtk")]
        crate::object_template_creation::install(app);
    }
}

/// The private instances both kinds carry. An actor's root records are
/// added at commit (`create_objects`), since a prop has none.
type Initialization = ComposedInitialization<(), ambition_platformer2d_runtime::object_behaviors::BehaviorInitialization>;

/// The roots one mixed batch published, each kind in request order.
pub(crate) struct CreatedObjects {
    pub(crate) actors: Vec<Entity>,
    pub(crate) props: Vec<Entity>,
}

/// Build `actors` and `props` as one batch for `caller`, or refuse it whole
/// with no births and no spent identities. Keys are unique across both
/// kinds; a local reference may name either.
pub(crate) fn create_objects(
    world: &mut World,
    caller: Entity,
    actors: &[RuntimeActor<ambition_platformer2d_runtime::actor_creation::ActorInitialization>],
    links: &[RuntimeLink],
    actor_limits: ActorCreationLimits,
    props: &[RuntimeBreakable<crate::breakable_creation::PropInitialization>],
    prop_limits: BreakableCreationLimits,
) -> Result<CreatedObjects, String> {
    if actors.is_empty() && props.is_empty() {
        return Err("The batch names no object.".into());
    }
    let mut records = BTreeMap::new();
    let actors: Vec<RuntimeActor<Initialization>> = actors.iter().map(|actor| {
        records.insert(actor.key.clone(), actor.initialization.root.clone());
        RuntimeActor {
            key: actor.key.clone(), character: actor.character.clone(), aabb: actor.aabb,
            faction: actor.faction, face_left: actor.face_left,
            starting_wallet: actor.starting_wallet, holds: actor.holds.clone(),
            initialization: ComposedInitialization { root: (), owned: actor.initialization.owned.clone() },
        }
    }).collect();
    let context = RuntimeConstruction::prepare(world, caller, actors.len() + props.len())?;
    let mut planned_actors = ambition_platformer2d_construction::runtime::plan_actors(
        world, &context, 0, &actors, links, actor_limits)?;
    let mut planned_props = ambition_breakables::creation::plan_breakables(
        world, &context, actors.len(), props, prop_limits)?;
    let mut names = planned_actors.names.clone();
    for (key, id) in &planned_props.names {
        if names.insert(key.clone(), id.clone()).is_some() {
            return Err(format!("Object key {key} names both an actor and a prop."));
        }
    }
    let mut states = planned_actors.states();
    states.extend(planned_props.states());
    let records: BTreeMap<_, BodyRecords> = records.into_iter()
        .map(|(key, records)| (planned_actors.names[key.as_str()].clone(), records)).collect();
    let mut rows = std::mem::take(&mut planned_actors.rows);
    rows.append(&mut planned_props.rows);
    let receipt = context.commit(world, rows, &names, &states, |id, root| {
        planned_actors.decorate(id, root);
        if let Some(records) = records.get(id) {
            root.insert(records.clone());
        }
    })?;
    Ok(CreatedObjects {
        actors: planned_actors.created(&receipt).into_iter().map(|actor| actor.entity).collect(),
        props: planned_props.created(&receipt).into_iter().map(|prop| prop.entity).collect(),
    })
}

type Rules = SystemState<(
    RulesOf<'static, 'static, ActorCreationLimits>,
    RulesOf<'static, 'static, BreakableCreationLimits>,
)>;

fn lower<L: LowersIn>(world: &mut World, mut rules: Local<Option<Rules>>) {
    let submitted = world.resource_mut::<ExtensionOutbox>().drain::<CreateObjectsPort>(&L::PHASE);
    if submitted.is_empty() { return; }
    let rules = rules.get_or_insert_with(|| SystemState::new(world));
    for submitted in submitted {
        let request: CreateObjects = submitted.value;
        let dispatch = ambition_platformer2d_shared_tangle::action_results::begin_action_request::<CreateObjectsPort>(
            world, submitted.state_scope, &submitted.entry, &request);
        if !dispatch.execute { continue; }
        let (actor_limits, prop_limits) = rules.get(world).ok()
            .map(|(actors, props)| (actors.of(submitted.scope).copied().unwrap_or_default(),
                props.of(submitted.scope).copied().unwrap_or_default()))
            .unwrap_or_default();
        let result = ambition_platformer2d_runtime::actor_creation::prepare_state(world, &submitted.entry, &request.actors, actor_limits)
            .and_then(|states| {
                let groups: Vec<_> = request.actors.iter().map(|actor| actor.bindings.as_slice())
                    .chain(request.props.iter().map(|prop| prop.bindings.as_slice())).collect();
                let mut bindings = ambition_platformer2d_runtime::object_behaviors::prepare_creation(world, submitted.scope, &groups)?;
                let prop_bindings = bindings.split_off(request.actors.len());
                let actors = ambition_platformer2d_runtime::actor_creation::runtime_actors(world, submitted.scope, &request.actors, states, bindings);
                let props: Vec<_> = request.props.iter().zip(prop_bindings)
                    .map(|(prop, bindings)| crate::breakable_creation::runtime_breakable(prop, bindings)).collect();
                let links = ambition_platformer2d_runtime::actor_creation::runtime_links(&request.links);
                let created = create_objects(world, submitted.scope, &actors, &links, actor_limits, &props, prop_limits)?;
                Ok(created.actors.into_iter().chain(created.props).map(|entity|
                    ambition_platformer2d_shared_tangle::action_results::object_action_subject(world, entity)
                        .expect("a published object has a live occurrence")).collect())
            });
        match result {
            Ok(subjects) => { publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Applied, true,
                "objects_created", "", subjects); }
            Err(reason) => { publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Rejected, true,
                "object_creation_refused", reason, Vec::new()); }
        }
    }
}
