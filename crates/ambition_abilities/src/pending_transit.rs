//! Move bodies in the carry step so all path readers see the travel.
//! An item moves in that step. Other phases request the next carry.
use ambition_combat::place::WhereReads;
use ambition_combat_port::{
    Transit, TransitPort,
    transit::{Arrival, DOMAIN},
};
use ambition_extension_host::{
    ExtensionAppExt, ExtensionOutbox, InActorThink, InBodyContact, InBossConduct, InTechniqueExecution, InWieldedUse,
    LowersIn,
};
use ambition_extension_sdk::{Port, phases::*};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::{
    action_results::{
        ActionCancellationPolicy, ActionOutcome, ActionReply, ActionStage, begin_action_request, declare_action_domain,
        publish_outcome,
    },
    lifecycle::InRoomInstance,
    schedule::{BodyPathSet, GameplayGated, SimScheduleExt},
};
use bevy::prelude::*;
use std::hash::{Hash, Hasher};

const ARRIVED: ActionOutcome = ActionOutcome::ends("arrived", ActionStage::Applied, "the body reached the place");
const SHORT: ActionOutcome = ActionOutcome::ends("stopped_short", ActionStage::Applied, "a solid stopped the body");
const LEFT: ActionOutcome = ActionOutcome::refusal("left_room", "the body left the room before the carry");
const ABSENT: ActionOutcome = ActionOutcome::refusal("no_body", "the subject has no motion");
const INVALID: ActionOutcome =
    ActionOutcome::refusal("invalid_place", "the place, velocity or facing is not available");
const OUTCOMES: &[ActionOutcome] = &[ARRIVED, SHORT, LEFT, ABSENT, INVALID];

pub fn install(app: &mut App) {
    declare_action_domain(app, DOMAIN, ActionCancellationPolicy::Unsupported, OUTCOMES);
    app.install_extension_submitted_request::<TransitPort, _>(WIELDED_USE, "ambition_abilities", lower_transits);
}

pub fn install_deferred(app: &mut App) {
    declare_action_domain(app, DOMAIN, ActionCancellationPolicy::Unsupported, OUTCOMES);
    app.install_extension_submitted_request::<TransitPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        receive::<InTechniqueExecution>,
    );
    app.install_extension_submitted_request::<TransitPort, _>(
        ACTOR_THINK,
        "ambition_abilities",
        receive::<InActorThink>,
    );
    app.install_extension_submitted_request::<TransitPort, _>(
        BOSS_CONDUCT,
        "ambition_abilities",
        receive::<InBossConduct>,
    );
    app.install_extension_submitted_request::<TransitPort, _>(
        BODY_CONTACT,
        "ambition_abilities",
        receive::<InBodyContact>,
    );
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        move_pending_transits
            .run_if(any_with_component::<PendingTransit>)
            .in_set(BodyPathSet::Carry)
            .in_set(GameplayGated),
    );
}

#[derive(Component, Clone, Debug, PartialEq, Default)]
pub struct PendingTransit(Vec<Trip>);

#[derive(Clone, Debug, PartialEq)]
struct Trip {
    request: Transit,
    room: Option<InRoomInstance>,
    reply: Option<ActionReply>,
    requested_at: Option<u64>,
}

pub fn pending_transit_probe(pending: &PendingTransit) -> u64 {
    let mut h = ae::snapshot::PortableHasher::new();
    let mut bytes = Vec::new();
    for trip in &pending.0 {
        bytes.clear();
        TransitPort::encode(&trip.request, &mut bytes);
        h.write(&bytes);
        (trip.room, trip.requested_at).hash(&mut h);
        if let Some(reply) = &trip.reply {
            let r = &reply.recipient;
            let t = &reply.ticket;
            (
                r.session,
                r.occurrence,
                &r.subject,
                &t.entry,
                &t.domain,
                t.request,
                t.occurrence,
                t.room,
                t.generation,
            )
                .hash(&mut h);
        }
    }
    h.finish()
}

fn lower_transits(world: &mut World) {
    receive::<InWieldedUse>(world);
}

fn receive<L: LowersIn>(world: &mut World) {
    for submitted in world.resource_mut::<ExtensionOutbox>().drain::<TransitPort>(&L::PHASE) {
        let action =
            begin_action_request::<TransitPort>(world, submitted.state_scope, &submitted.entry, &submitted.value);
        if !action.execute {
            continue;
        }
        let body = submitted.scope;
        if world.get::<ae::BodyKinematics>(body).is_none() {
            report(world, action.reply.as_ref(), ABSENT);
            continue;
        }
        let trip = Trip {
            request: submitted.value,
            room: world.get::<InRoomInstance>(body).copied(),
            reply: action.reply,
            requested_at: world.get_resource::<ambition_time::SimTick>().map(|tick| tick.0),
        };
        if L::PHASE == WIELDED_USE {
            apply(world, body, trip);
        } else if let Some(mut pending) = world.get_mut::<PendingTransit>(body) {
            pending.0.push(trip);
        } else {
            world.entity_mut(body).insert(PendingTransit(vec![trip]));
        }
    }
}

pub fn move_pending_transits(world: &mut World, query: &mut QueryState<Entity, With<PendingTransit>>) {
    let tick = world.get_resource::<ambition_time::SimTick>().map(|t| t.0);
    let mut bodies: Vec<_> = query.iter(world).collect();
    bodies.sort_unstable();
    for body in bodies {
        // Actor decisions run before this carry. Their requests belong to the next one.
        let mut pending = world.get_mut::<PendingTransit>(body).unwrap();
        let count = pending
            .0
            .partition_point(|trip| tick.is_none() || trip.requested_at != tick);
        if count == 0 {
            continue;
        }
        let ready = if count == pending.0.len() {
            world.entity_mut(body).take::<PendingTransit>().unwrap().0
        } else {
            pending.0.drain(..count).collect()
        };
        for trip in ready {
            apply(world, body, trip);
        }
    }
}

fn report(world: &mut World, reply: Option<&ActionReply>, outcome: ActionOutcome) {
    if reply.is_some() {
        publish_outcome(world, reply, &outcome, Vec::new());
    } else if outcome.stage == ActionStage::Rejected {
        warn!("transit refused: {}", outcome.meaning);
    }
}

fn apply(world: &mut World, body: Entity, trip: Trip) {
    let outcome = if world.get::<InRoomInstance>(body).copied() != trip.room {
        LEFT
    } else {
        world
            .run_system_cached_with(move_one, (body, trip.request))
            .unwrap_or(ABSENT)
    };
    report(world, trip.reply.as_ref(), outcome);
}

fn move_one(
    In((body, request)): In<(Entity, Transit)>,
    mut reads: ParamSet<(WhereReads, crate::extension::TransitBodies)>,
    world: ambition_platformer2d_world::collision::CollisionWorld,
    mut class_b: Option<ResMut<ambition_platformer2d_shared_tangle::class_b::ClassBRemapLog>>,
) -> ActionOutcome {
    let Ok(to) = reads.p0().point(body, &request.to, None) else {
        return INVALID;
    };
    if !to.is_finite() || request.face.is_some_and(|v| !v.is_finite()) {
        return INVALID;
    }
    let velocity = match request.velocity {
        Arrival::Keep => ae::movement::TransitVelocity::Keep,
        Arrival::Stop => ae::movement::TransitVelocity::Zero,
        Arrival::Set(v) if ae::Vec2::from(v).is_finite() => ae::movement::TransitVelocity::Set(v.into()),
        _ => return INVALID,
    };
    let mut bodies = reads.p1();
    let Ok((mut cluster_item, mut model, room)) = bodies.get_mut(body) else {
        return ABSENT;
    };
    let mut clusters = cluster_item.as_clusters_mut();
    let from = clusters.kinematics.pos;
    let delta = to - from;
    let distance = delta.length();
    if !distance.is_finite() {
        return INVALID;
    }
    let mut target = to;
    if !request.through_walls && distance > 0.0 {
        if let Some(solids) = world.room(room).and_then(|room| room.solids()) {
            target = ae::movement::blink_target(
                &*solids,
                from,
                delta / distance,
                distance,
                clusters.kinematics.half_extent(),
            );
        }
    }
    ae::movement::transit_body(&mut model, &mut clusters, target, velocity);
    if let Some(face) = request.face {
        clusters.kinematics.facing = face;
    }
    if let Some(log) = class_b.as_deref_mut() {
        log.record(
            body,
            ambition_platformer2d_shared_tangle::class_b::ClassBRemap::ScriptedTeleport,
        );
    }
    if target.abs_diff_eq(to, 0.001) { ARRIVED } else { SHORT }
}
