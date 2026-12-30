//! Native character construction with declared script-state initialization.

use bevy::{ecs::system::SystemState, prelude::*};
use ambition_extension_host::{AdmittedExtensions, BodyRecords, ExtensionOutbox, LowersIn};
use ambition_extension_sdk::action::ActionStage;
use ambition_platformer2d_construction::runtime::{ActorCreationLimits, RuntimeActor, RuntimeLink, ComposedInitialization};
use ambition_platformer2d_shared_tangle::action_results::publish_action_result;
use ambition_platformer2d_world::governing_rules::RulesOf;
use ambition_world_port::creation::*;

pub const CREATE_DOMAIN: &str = "world.create_actors";

/// What `world.create_actors` answers.
const CREATE_OUTCOMES: &[ambition_platformer2d_shared_tangle::action_results::ActionOutcome] = &[
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("actors_created", ActionStage::Applied, "every requested actor was created; the subjects name them"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("actor_creation_refused", "the batch was refused whole; the message says why"),
];

/// What retiring a creation answers.
const RETIRE_OUTCOMES: &[ambition_platformer2d_shared_tangle::action_results::ActionOutcome] = &[
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("creation_retired", ActionStage::Applied, "the caller's creation left the world"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("unknown_object", "the reference names no object the caller may reach"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("not_your_creation", "the object's provenance does not name the caller"),
];

pub fn install(app: &mut App) {
    ambition_platformer2d_shared_tangle::action_results::declare_action_domain(app, CREATE_DOMAIN,
        ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Unsupported, CREATE_OUTCOMES);
    ambition_extension_host::install_submitted_request_in_body_phases!(app, CreateActorsPort,
        "ambition_platformer2d_construction", lower);
    ambition_platformer2d_shared_tangle::action_results::declare_action_domain(app, RETIRE_CREATION_DOMAIN,
        ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Unsupported, RETIRE_OUTCOMES);
    ambition_extension_host::install_submitted_request_in_body_phases!(app, RetireCreationPort,
        "ambition_platformer2d_construction", retire);
}

/// Retire what the caller created: an object whose provenance names the
/// caller as its parent leaves the world now, and its subscribers hear
/// `object_retired` at the tail of the tick.
pub(crate) fn own_creation(
    world: &World, caller: Entity, reference: ambition_extension_sdk::ObjectRef,
) -> Result<Entity, &'static str> {
    use ambition_platformer2d_shared_tangle::{construction::SpawnOrigin, sim_id::SimId};
    crate::object_behaviors::target(world, caller, reference)
            .map_err(|_| "unknown_object")
            .and_then(|object| {
                let creator = world.get::<SimId>(caller).ok_or("not_your_creation")?;
                match world.get::<SpawnOrigin>(object) {
                    Some(SpawnOrigin::Dynamic { parent, .. }) if parent == creator => Ok(object),
                    _ => Err("not_your_creation"),
                }
            })
}

fn retire<L: LowersIn>(world: &mut World) {

    let submitted = world.resource_mut::<ExtensionOutbox>().drain::<RetireCreationPort>(&L::PHASE);
    for submitted in submitted {
        let request = submitted.value;
        let dispatch = ambition_platformer2d_shared_tangle::action_results::begin_action_request::<RetireCreationPort>(
            world, submitted.state_scope, &submitted.entry, &request);
        if !dispatch.execute { continue; }
        // The caller's session and island first: provenance does not let a
        // creator mutate a child another authority holds.
        let found = own_creation(world, submitted.scope, request.object);
        match found {
            Ok(object) => {
                let subjects = ambition_platformer2d_shared_tangle::action_results::object_action_subject(world, object)
                    .into_iter().collect();
                world.entity_mut(object).despawn();
                publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Applied, true, "creation_retired", "", subjects);
            }
            Err(code) => {
                if dispatch.reply.is_none() { warn!("{} asked to retire {:?}: {code}", submitted.entry, request.object); }
                publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Rejected, true, code, "", Vec::new());
            }
        }
    }
}

type CreationRules = SystemState<RulesOf<'static, 'static, ActorCreationLimits>>;
fn lower<L: LowersIn>(world: &mut World, mut rules: Local<Option<CreationRules>>) {
    let submitted = world.resource_mut::<ExtensionOutbox>().drain::<CreateActorsPort>(&L::PHASE);
    if submitted.is_empty() { return; }
    let rules = rules.get_or_insert_with(|| SystemState::new(world));
    for submitted in submitted {
        let request = submitted.value;
        let dispatch = ambition_platformer2d_shared_tangle::action_results::begin_action_request::<CreateActorsPort>(
            world, submitted.state_scope, &submitted.entry, &request);
        if !dispatch.execute { continue; }
        let limits = rules.get(world).ok().and_then(|rules| rules.of(submitted.scope).copied()).unwrap_or_default();
        let result = prepare_state(world, &submitted.entry, &request.actors, limits).and_then(|states| {
            let bindings = crate::object_behaviors::prepare_creation(world, submitted.scope,
                &request.actors.iter().map(|actor| actor.bindings.as_slice()).collect::<Vec<_>>())?;
            let actors = runtime_actors(world, submitted.scope, &request.actors, states, bindings);
            let links = runtime_links(&request.links);
            let created = ambition_platformer2d_construction::runtime::create_actors(world,
                submitted.scope, &actors, &links, limits)?;
            Ok(created.into_iter().map(|actor|
                ambition_platformer2d_shared_tangle::action_results::object_action_subject(world, actor.entity)
                    .expect("a published actor has a live occurrence")).collect())
        });
        match result {
            Ok(ids) => { publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Applied, true,
                "actors_created", "", ids); }
            Err(reason) => { publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Rejected, true,
                "actor_creation_refused", reason, Vec::new()); }
        }
    }
}

/// A requested actor's root state and private behavior instances.
pub type ActorInitialization = ComposedInitialization<BodyRecords, crate::object_behaviors::BehaviorInitialization>;

/// The native actors `nodes` ask for, with their prepared state and bindings.
pub fn runtime_actors(world: &World, caller: Entity, nodes: &[ActorNode],
    states: Vec<Vec<crate::record_seeds::PreparedSeed>>,
    bindings: Vec<Vec<crate::object_behaviors::PreparedBehaviorState>>) -> Vec<RuntimeActor<ActorInitialization>> {
    let inherit = world.get::<ambition_characters::actor::ActorFaction>(caller)
        .copied().unwrap_or(ambition_characters::actor::ActorFaction::Neutral);
    nodes.iter().zip(states).zip(bindings).map(|((actor, states), bindings)| RuntimeActor {
        key: actor.key.clone(), character: actor.character.clone(),
        aabb: ambition_platformer2d_core::Aabb::new(actor.at.into(), actor.half_extents.into()),
        faction: faction(actor.allegiance, inherit), face_left: actor.face_left,
        starting_wallet: actor.starting_wallet, holds: actor.holds.clone(),
        initialization: {
            let mut records = BodyRecords::default();
            for (key, shape, record) in states { records.put(key, shape, record); }
            ComposedInitialization {root: records, owned: bindings}
        },
    }).collect()
}

/// The native relations `links` ask for.
pub fn runtime_links(links: &[ActorLink]) -> Vec<RuntimeLink> {
    links.iter().map(|link| RuntimeLink {
        from: link.from.clone(), to: link.to.clone(), relation: match link.kind {
            ActorLinkKind::Grudge => ambition_platformer2d_construction::ActorRelation::Grudge,
            ActorLinkKind::Mount => ambition_platformer2d_construction::ActorRelation::Mount,
        },
    }).collect()
}

/// Check each actor's box and prepare its declared state records.
pub fn prepare_state(world: &World, entry: &str, actors: &[ActorNode], limits: ActorCreationLimits)
    -> Result<Vec<Vec<crate::record_seeds::PreparedSeed>>, String> {
    if actors.len() > limits.max_actors as usize { return Err("Too many requested actors.".into()); }
    let admitted = &world.resource::<AdmittedExtensions>().0;
    let entry = admitted.entries.iter().find(|active| active.path == entry).ok_or("The source entry is no longer installed.")?;
    // The byte bound covers the whole request, not each actor.
    let mut bytes = 0usize;
    actors.iter().map(|actor| {
        if actor.at.iter().chain(&actor.half_extents).any(|n| !n.is_finite())
            || actor.half_extents.iter().any(|n| *n <= 0.0) {
            return Err(format!("Actor {} has an invalid placement box.", actor.key));
        }
        if actor.state.len() > limits.max_state_records as usize { return Err("Too many initial state records.".into()); }
        crate::record_seeds::prepare_record_seeds(admitted, &entry.descriptor.writes, &actor.state,
            &mut bytes, limits.max_state_bytes, &format!("Actor {}", actor.key))
    }).collect()
}

fn faction(value: SpawnAllegiance, inherit: ambition_characters::actor::ActorFaction)
    -> ambition_characters::actor::ActorFaction {
    use ambition_characters::actor::ActorFaction as F;
    match value { SpawnAllegiance::Inherit => inherit, SpawnAllegiance::Player => F::Player,
        SpawnAllegiance::Enemy => F::Enemy, SpawnAllegiance::Npc => F::Npc,
        SpawnAllegiance::Boss => F::Boss, SpawnAllegiance::Neutral => F::Neutral }
}
