//! Bounded rule queries use the shared body participation and targeting owners.

use std::collections::BTreeSet;

use ambition_characters::{actor::ActorFaction, control::DrivingParticipant};
use ambition_combat_port::body_query::*;
use ambition_extension_host::{
    ExtensionAppExt, ExtensionOutbox, LowersIn, ObservationContext,
};
use ambition_extension_sdk::{
    action::{ActionResultPort, ActionStage},
    phases::ACTOR_THINK,
};
use ambition_platformer2d_core::{self as ae, snapshot::SnapshotState};
use ambition_platformer2d_shared_tangle::{
    action_results::{ActionMailbox, publish_action_result},
    lifecycle::{InRoomInstance, SessionScopedEntity, ObjectOccurrence, ensure_object_occurrence, live_room_root_for},
    sim_id::SimId,
};
use ambition_platformer2d_world::governing_rules::RulesOf;
use bevy::{ecs::system::SystemState, prelude::*};

pub const QUERY_DOMAIN: &str = "combat.body_query";

/// A game can set these limits in its room rules. Requests choose smaller bounds.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BodyQueryLimits {
    pub max_targets: u32,
    pub max_radius: f32,
}
impl Default for BodyQueryLimits {
    fn default() -> Self {
        Self {
            max_targets: 32,
            max_radius: 8192.0,
        }
    }
}
impl BodyQueryLimits {
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if self.max_targets == 0 {
            problems.push("body_queries.max_targets must be positive".into());
        }
        if !self.max_radius.is_finite() || self.max_radius <= 0.0 {
            problems.push("body_queries.max_radius must be finite and positive".into());
        }
        problems
    }
}

#[derive(Component, Clone, Debug, Default)]
pub struct BodyQueryHistory {
    results: Vec<BodyQueryResult>,
}
ambition_extension_sdk::port_record! { BodyQueryHistory { results: Vec<BodyQueryResult> } }
impl SnapshotState for BodyQueryHistory {
    fn encode(&self, out: &mut Vec<u8>) {
        let mut bytes = Vec::new();
        ambition_extension_sdk::structure::put(self, &mut bytes);
        ae::snapshot::put_bytes(out, &bytes);
    }
    fn decode(reader: &mut ae::snapshot::Reader<'_>) -> Option<Self> {
        ambition_extension_sdk::wire::decode_all(
            reader.bytes()?,
            ambition_extension_sdk::structure::read::<Self>,
        )
        .ok()
    }
}

/// What `combat.body_query` answers. Each selected body is a subject keyed by
/// its identity, so the success declares no fixed roles.
const QUERY_OUTCOMES: &[ambition_platformer2d_shared_tangle::action_results::ActionOutcome] = &[
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("body_query_ready", ActionStage::Applied, "the targets are in the caller's query history"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("invalid_query_limits", "the room's query limits are invalid"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("invalid_query_geometry", "the origin or radius is not finite, or the radius is negative"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("query_budget_exceeded", "the radius, limit or address count exceeds the room's limits"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("no_combat_source", "a relation was asked by a caller with no faction"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("mixed_target_addresses", "identities and references in one request"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("invalid_required_targets", "require_all with no addresses, or more than the limit"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("no_live_scope", "the caller belongs to no session"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("no_live_room", "the caller's room is not live"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("foreign_object_reference", "a reference names another session"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("invalid_body_position", "a candidate's position is not finite"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("ambiguous_body_identity", "an identity names more than one body"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("ambiguous_object_reference", "a reference names more than one body"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("target_missing", "a required target is not in play"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("object_reference_unavailable", "a target has no object occurrence"),
];

pub fn install(app: &mut App) {
    ambition_platformer2d_shared_tangle::action_results::declare_action_domain(app, QUERY_DOMAIN,
        ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Unsupported, QUERY_OUTCOMES);
    ambition_extension_host::install_submitted_request_in_body_phases!(app, BodyQueryPort, "ambition_combat", lower);
    app.install_extension_context_observation::<BodyQueryResultPort>(
        ACTOR_THINK,
        "ambition_combat",
        result_of_reply,
    );
}

fn result_of_reply(
    world: &World,
    context: ObservationContext<'_>,
) -> Option<Option<BodyQueryResult>> {
    let Some(result) = context.trigger::<ActionResultPort>() else { return Some(None); };
    Some(
        (result.ticket.domain == QUERY_DOMAIN && result.stage == ActionStage::Applied)
            .then(|| {
                world
                    .get::<BodyQueryHistory>(context.state_scope)?
                    .results
                    .iter()
                    .find(|query| query.ticket == result.ticket)
                    .cloned()
            })
            .flatten(),
    )
}

type QueryRules = SystemState<RulesOf<'static, 'static, BodyQueryLimits>>;
fn lower<L: LowersIn>(world: &mut World, mut rules: Local<Option<QueryRules>>) {
    let submitted = world
        .resource_mut::<ExtensionOutbox>()
        .drain::<BodyQueryPort>(&L::PHASE);
    if submitted.is_empty() {
        return;
    }
    let rules = rules.get_or_insert_with(|| SystemState::new(world));
    for submitted in submitted {
        let request = submitted.value;
        let dispatch = ambition_platformer2d_shared_tangle::action_results::begin_action_request::<BodyQueryPort>(
            world, submitted.state_scope, &submitted.entry, &request);
        if !dispatch.execute {
            continue;
        }
        let limits = rules
            .get(world)
            .ok()
            .and_then(|rules| rules.of(submitted.scope).copied())
            .unwrap_or_default();
        let selected = select(world, submitted.scope, &request, limits);
        match selected {
            Err(code) => {
                publish_action_result(
                    world,
                    dispatch.reply.as_ref(),
                    ActionStage::Rejected,
                    true,
                    code,
                    "",
                    Vec::new(),
                );
            }
            Ok((targets, truncated)) => {
                // A query with no ticket has nobody to read its answer.
                let Some(ticket) = dispatch.reply.as_ref().map(|reply| reply.ticket.clone()) else { continue };
                let result = BodyQueryResult {
                    room: scope_room(world, submitted.scope).unwrap().ordinal(),
                    ticket,
                    observed_at: world
                        .get_resource::<ambition_time::SimTick>()
                        .map_or(0, |tick| tick.0),
                    phase: L::PHASE.0.to_string(),
                    truncated,
                    targets,
                };
                let identities = result.targets.iter().map(|target|
                    ambition_extension_sdk::action::ActionSubject {key: target.id.clone(), object: Some(target.object)}).collect();
                if world.get::<BodyQueryHistory>(submitted.state_scope).is_none() {
                    world
                        .entity_mut(submitted.state_scope)
                        .insert(BodyQueryHistory::default());
                }
                let tickets: std::collections::BTreeSet<_> = world.get::<ActionMailbox>(submitted.state_scope).unwrap()
                    .payload_tickets().cloned().collect();
                let mut history = world.get_mut::<BodyQueryHistory>(submitted.state_scope).unwrap();
                history.results.retain(|row| tickets.contains(&row.ticket));
                history.results.push(result);
                publish_action_result(
                    world,
                    dispatch.reply.as_ref(),
                    ActionStage::Applied,
                    true,
                    "body_query_ready",
                    "",
                    identities,
                );
            }
        }
    }
}


fn scope_room(world: &World, scope: Entity) -> Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance> {
    use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, RoomInstanceRoot};
    world.get::<InRoomInstance>(scope).map(|at| at.0)
        .or_else(|| world.get::<RoomInstanceRoot>(scope).and(world.get::<LiveRoomInstance>(scope).copied()))
}

fn select(
    world: &mut World,
    scope: Entity,
    request: &BodyQuery,
    limits: BodyQueryLimits,
) -> Result<(Vec<BodyTarget>, bool), &'static str> {
    if !limits.problems().is_empty() {
        return Err("invalid_query_limits");
    }
    if request.origin.iter().any(|value| !value.is_finite())
        || !request.radius.is_finite()
        || request.radius < 0.0
    {
        return Err("invalid_query_geometry");
    }
    if request.radius > limits.max_radius
        || request.limit == 0
        || request.limit > limits.max_targets
        || request.identities.len() > limits.max_targets as usize
        || request.references.len() > limits.max_targets as usize
    {
        return Err("query_budget_exceeded");
    }
    if request.relation.is_some() && world.get::<ActorFaction>(scope).is_none() {
        return Err("no_combat_source");
    }
    if !request.identities.is_empty() && !request.references.is_empty() { return Err("mixed_target_addresses"); }
    let references: BTreeSet<_> = request.references.iter().copied().collect();
    let identities: BTreeSet<_> = request.identities.iter().map(String::as_str).collect();
    if request.require_all && ((identities.is_empty() && references.is_empty())
        || identities.len().max(references.len()) > request.limit as usize) {
        return Err("invalid_required_targets");
    }
    let session = *world
        .get::<SessionScopedEntity>(scope)
        .ok_or("no_live_scope")?;
    let room = scope_room(world, scope).ok_or("no_live_room")?;
    if live_room_root_for(world, session.0, room).is_none() { return Err("no_live_room"); }
    if references.iter().any(|reference| !reference.is_bound() || reference.session != session.0.0) {
        return Err("foreign_object_reference");
    }
    let mut bodies = world.query::<(
        Entity,
        &SimId,
        &SessionScopedEntity,
        &InRoomInstance,
        &ae::BodyKinematics,
    )>();
    let mut found = BTreeSet::new();
    let mut found_references = BTreeSet::new();
    let mut targets = Vec::new();
    for (entity, id, owner, at, kin) in bodies.iter(world) {
        if owner.0 != session.0 || at.0 != room || !request.include_self && entity == scope {
            continue;
        }
        if !identities.is_empty() && !identities.contains(id.as_str()) {
            continue;
        }
        let reference = world.get::<ObjectOccurrence>(entity).map(|stamp| stamp.reference(session.0)).unwrap_or_default();
        if !references.is_empty() && !references.contains(&reference) { continue; }
        if crate::util::body_is_untouchable(
            world.get(entity),
            world
                .entity(entity)
                .contains::<crate::death_rules::OutOfPlay>(),
            world.get(entity),
        ) {
            continue;
        }
        let relation = crate::targeting::observed_relation(world, scope, entity);
        if request
            .relation
            .is_some_and(|wanted| Some(wanted) != relation)
        {
            continue;
        }
        let dx = f64::from(kin.pos.x) - f64::from(request.origin[0]);
        let dy = f64::from(kin.pos.y) - f64::from(request.origin[1]);
        let squared = dx * dx + dy * dy;
        if !squared.is_finite() {
            return Err("invalid_body_position");
        }
        if squared > f64::from(request.radius).powi(2) {
            continue;
        }
        if !found.insert(id.as_str()) && !identities.is_empty() { return Err("ambiguous_body_identity"); }
        if reference.is_bound() && !found_references.insert(reference) { return Err("ambiguous_object_reference"); }
        let aabb = kin.aabb();
        targets.push((squared, entity, BodyTarget {
            id: id.as_str().to_owned(),
            object: reference,
            position: kin.pos.to_array(),
            size: (aabb.max - aabb.min).to_array(),
            velocity: kin.vel.to_array(),
            driven: world.get::<DrivingParticipant>(entity).is_some(),
            relation,
            distance: squared.sqrt() as f32,
        }));
    }
    if request.require_all && ((!identities.is_empty() && found.len() != identities.len())
        || (!references.is_empty() && found_references.intersection(&references).count() != references.len())) {
        return Err("target_missing");
    }
    targets.sort_by(|(a, _, left), (b, _, right)| a.total_cmp(b).then(left.id.cmp(&right.id)).then(left.object.cmp(&right.object)));
    let mut names = std::collections::BTreeMap::<&str, bool>::new();
    for (_, _, target) in &targets {
        if let Some(bound) = names.insert(&target.id, target.object.is_bound()) {
            if !bound || !target.object.is_bound() { return Err("ambiguous_body_identity"); }
        }
    }
    let truncated = targets.len() > request.limit as usize;
    targets.truncate(request.limit as usize);
    let mut selected = Vec::new();
    for (_, entity, mut target) in targets {
        target.object = ensure_object_occurrence(world, entity).ok_or("object_reference_unavailable")?.reference(session.0);
        selected.push(target);
    }
    Ok((selected, truncated))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_characters::control::PlayerSlot;
    use ambition_extension_sdk::action::ReplyTo;
    use ambition_combat_port::targets::TargetRelation;
    use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, SessionScopeId};

    fn body(world: &mut World, name: &str, x: f32, team: &str, room: u32) -> Entity {
        if live_room_root_for(world, SessionScopeId(1), LiveRoomInstance::from_ordinal(room)).is_none() {
            world.spawn((ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot,
                LiveRoomInstance::from_ordinal(room), SessionScopedEntity(SessionScopeId(1))));
        }
        world
            .spawn((
                SimId::placement(name),
                ae::BodyKinematics {
                    pos: ae::Vec2::new(x, 0.0),
                    ..Default::default()
                },
                ActorFaction::Npc,
                crate::targeting::MatchTeam::new(team),
                SessionScopedEntity(SessionScopeId(1)),
                InRoomInstance(LiveRoomInstance::from_ordinal(room)),
            ))
            .id()
    }
    fn request() -> BodyQuery {
        BodyQuery {
            reply: ReplyTo {
                request: 0,
                selector: "test::query/result".into(),
            },
            origin: [0.0, 0.0],
            radius: 100.0,
            limit: 1,
            relation: Some(TargetRelation::Foe),
            include_self: false,
            identities: Vec::new(),
            references: Vec::new(),
            require_all: false,
        }
    }

    #[test]
    fn bounded_queries_use_shared_relationships_and_identity_order_for_every_controller() {
        for driven in [false, true] {
            let mut world = World::new();
            let scope = body(&mut world, "source", 0.0, "red", 0);
            if driven {
                world
                    .entity_mut(scope)
                    .insert(DrivingParticipant(PlayerSlot(0)));
            }
            body(&mut world, "b", -10.0, "blue", 0);
            let first = body(&mut world, "a", 10.0, "blue", 0);
            world
                .entity_mut(first)
                .insert(DrivingParticipant(PlayerSlot(1)));
            body(&mut world, "ally", 1.0, "red", 0);
            body(&mut world, "other-room", 2.0, "blue", 1);
            let gone = body(&mut world, "out-of-play", 3.0, "blue", 0);
            world.entity_mut(gone).insert(crate::death_rules::OutOfPlay);
            let foreign = body(&mut world, "other-session", 4.0, "blue", 0);
            world
                .entity_mut(foreign)
                .insert(SessionScopedEntity(SessionScopeId(2)));
            let (targets, truncated) =
                select(&mut world, scope, &request(), BodyQueryLimits::default()).unwrap();
            assert!(truncated);
            assert_eq!(targets.len(), 1);
            assert_eq!(targets[0].id, SimId::placement("a").as_str());
            assert!(targets[0].driven);
            assert_eq!(targets[0].relation, Some(TargetRelation::Foe));
        }
    }

    #[test]
    fn an_exact_follow_up_refuses_a_body_that_left_or_changed_relationship() {
        let mut world = World::new();
        let scope = body(&mut world, "source", 0.0, "red", 0);
        let target = body(&mut world, "target", 10.0, "blue", 0);
        let mut ask = request();
        ask.identities = vec![SimId::placement("target").as_str().into()];
        ask.require_all = true;
        assert_eq!(
            select(&mut world, scope, &ask, BodyQueryLimits::default())
                .unwrap()
                .0
                .len(),
            1
        );
        world
            .entity_mut(target)
            .insert(crate::targeting::MatchTeam::new("red"));
        assert_eq!(
            select(&mut world, scope, &ask, BodyQueryLimits::default()),
            Err("target_missing")
        );
        let mut aggression = crate::components::ActorAggression::passive();
        aggression.grudge = Some(crate::components::Grudge::Body(target));
        world.entity_mut(scope).insert(aggression);
        assert!(select(&mut world, scope, &ask, BodyQueryLimits::default()).is_ok());
        world.despawn(target);
        assert_eq!(
            select(&mut world, scope, &ask, BodyQueryLimits::default()),
            Err("target_missing")
        );
    }
    #[test]
    fn an_occurrence_query_does_not_rebind_to_an_equal_authored_replacement() {
        let mut world = World::new();
        let scope = body(&mut world, "source", 0.0, "red", 0);
        let target = body(&mut world, "target", 10.0, "blue", 0);
        let address = select(&mut world, scope, &request(), BodyQueryLimits::default()).unwrap().0[0].object;
        let mut ask = request();
        ask.references = vec![address];
        ask.require_all = true;
        assert_eq!(select(&mut world, scope, &ask, BodyQueryLimits::default()).unwrap().0[0].object, address);
        world.despawn(target);
        let replacement = body(&mut world, "target", 10.0, "blue", 0);
        assert_eq!(select(&mut world, scope, &ask, BodyQueryLimits::default()), Err("target_missing"));
        let new_address = ensure_object_occurrence(&mut world, replacement).unwrap().reference(SessionScopeId(1));
        assert_ne!(address, new_address);
        ask.references = vec![new_address];
        assert_eq!(select(&mut world, scope, &ask, BodyQueryLimits::default()).unwrap().0[0].object, new_address);
    }

}
