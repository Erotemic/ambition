//! A script gives a body a path. The movement step carries it along each segment.

use ambition_characters::{
    actor::BodyHealth,
    control::{claim_control_hold, release_control_hold, ControlHold, ControlHolds},
};
use ambition_combat::{
    place::{WhereReads, WhoReads},
    OutOfPlay,
};
use ambition_combat_port::{
    body_path::{BodyPathPort, BodyPathRequest, DOMAIN},
    place::Where,
};
use ambition_extension_host::{ExtensionAppExt, ExtensionOutbox, InActorThink, InBodyContact, InTechniqueExecution, LowersIn};
use ambition_extension_sdk::phases::{ACTOR_THINK, BODY_CONTACT, TECHNIQUE_EXECUTION};
use ambition_platformer2d_core::{
    self as ae,
    movement::{self, PoseHold, PoseOwnedExternally},
};
use ambition_platformer2d_shared_tangle::{
    action_results::{
        begin_action_request, declare_action_domain, publish_action_result, publish_outcome, ActionCancellationPolicy,
        ActionOutcome, ActionReply, ActionStage,
    },
    lifecycle::{InRoomInstance, RoomFreeze},
    schedule::{BodyPathSet, GameplayGated, SimScheduleExt},
};
use bevy::prelude::*;
use std::hash::{Hash, Hasher};

const ARRIVED: ActionOutcome = ActionOutcome::ends("arrived", ActionStage::Applied, "the body reached the last point");
const BLOCKED: ActionOutcome = ActionOutcome::ends("blocked", ActionStage::Applied, "a solid stopped the body");
const INTERRUPTED: ActionOutcome = ActionOutcome::ends("interrupted", ActionStage::Canceled, "the body left play or the room");
const OUTCOMES: &[ActionOutcome] = &[
    ARRIVED,
    BLOCKED,
    INTERRUPTED,
    ActionOutcome::refusal("busy", "another action holds the pose"),
    ActionOutcome::refusal("no_body", "the body is not in play in this room"),
    ActionOutcome::refusal(
        "invalid_path",
        "give known places, a positive duration and smooth or linear easing",
    ),
];

pub fn install(app: &mut App) {
    declare_action_domain(app, DOMAIN, ActionCancellationPolicy::Unsupported, OUTCOMES);
    app.install_extension_submitted_request::<BodyPathPort, _>(ACTOR_THINK, "ambition_abilities", start::<InActorThink>);
    app.install_extension_submitted_request::<BodyPathPort, _>(BODY_CONTACT, "ambition_abilities", start::<InBodyContact>);
    app.install_extension_submitted_request::<BodyPathPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_abilities",
        start::<InTechniqueExecution>,
    );
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        follow_body_paths
            .run_if(any_with_component::<BodyPath>)
            .after(crate::pending_transit::move_pending_transits)
            .in_set(BodyPathSet::Carry)
            .in_set(GameplayGated),
    );
    app.add_observer(removed);
}

#[derive(Component, Clone, Debug, PartialEq)]
pub struct BodyPath {
    // Each point has its distance from the start along the path.
    points: Vec<(ae::Vec2, f32)>,
    next: usize,
    seconds: f32,
    elapsed: f32,
    smooth: bool,
    through_walls: bool,
    leave_velocity: ae::Vec2,
    room: Option<InRoomInstance>,
    reply: Option<ActionReply>,
}

impl BodyPath {
    pub fn probe(&self) -> u64 {
        let mut h = ae::snapshot::PortableHasher::new();
        for (p, distance) in &self.points {
            (p.x.to_bits(), p.y.to_bits(), distance.to_bits()).hash(&mut h);
        }
        (
            self.next as u64,
            self.seconds.to_bits(),
            self.elapsed.to_bits(),
            self.smooth,
            self.through_walls,
            self.leave_velocity.x.to_bits(),
            self.leave_velocity.y.to_bits(),
            self.room,
        )
            .hash(&mut h);
        if let Some(reply) = &self.reply {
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
        h.finish()
    }

    fn advance(&mut self, dt: f32, kin: &ae::BodyKinematics, solids: Option<&ae::World>) -> (ae::Vec2, Option<ActionOutcome>) {
        self.elapsed = (self.elapsed + dt).min(self.seconds);
        let t = self.elapsed / self.seconds;
        let phase = if self.smooth { t * t * (3.0 - 2.0 * t) } else { t };
        let distance = self.points.last().unwrap().1 * phase;
        let mut probe = *kin;
        // A long tick can cross more than one corner. Sweep each leg in turn.
        while let Some(&(to, end)) = self.points.get(self.next) {
            let (from, start) = self.points[self.next - 1];
            let goal = if distance >= end {
                to
            } else {
                from.lerp(to, (distance - start) / (end - start))
            };
            if let Some(world) = solids.filter(|_| !self.through_walls) {
                let step = goal - probe.pos;
                movement::shift_frozen_body(world, &mut probe, step);
                if probe.pos.distance_squared(goal) > 1e-6 {
                    return (probe.pos, Some(BLOCKED));
                }
            }
            probe.pos = goal;
            if distance < end {
                return (goal, None);
            }
            self.next += 1;
        }
        (probe.pos, Some(ARRIVED))
    }
}

fn start<L: LowersIn>(world: &mut World) {
    let requests = world.resource_mut::<ExtensionOutbox>().drain::<BodyPathPort>(&L::PHASE);
    for request in requests {
        let dispatch = begin_action_request::<BodyPathPort>(world, request.state_scope, &request.entry, &request.value);
        if !dispatch.execute {
            continue;
        }
        let result = world
            .run_system_cached_with(start_one, (request.scope, request.value, dispatch.reply.clone()))
            .unwrap_or(Err("no_body"));
        if let Err(code) = result {
            if dispatch.reply.is_none() {
                warn!("{}: body_path refused ({code})", request.entry);
            }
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
    }
}

fn start_one(
    In((scope, request, reply)): In<(Entity, BodyPathRequest, Option<ActionReply>)>,
    who: WhoReads,
    places: WhereReads,
    bodies: Query<
        (
            Option<&InRoomInstance>,
            Option<&BodyHealth>,
            Has<PoseOwnedExternally>,
            Has<BodyPath>,
        ),
        (With<movement::MotionModel>, Without<OutOfPlay>),
    >,
    mut commands: Commands,
) -> Result<(), &'static str> {
    let body = who.body(scope, &request.who).map_err(|_| "no_body")?;
    let (room, health, held, moving) = bodies.get(body).map_err(|_| "no_body")?;
    if health.is_some_and(|h| !h.alive()) {
        return Err("no_body");
    }
    if held || moving {
        return Err("busy");
    }
    let leave_velocity = ae::Vec2::from(request.leave_velocity);
    if request.points.is_empty() || !request.seconds.is_finite() || request.seconds <= 0.0 || !leave_velocity.is_finite() {
        return Err("invalid_path");
    }
    let smooth = match request.ease.as_str() {
        "smooth" => true,
        "linear" => false,
        _ => return Err("invalid_path"),
    };
    let mut from = places.point(body, &Where::Body, None).map_err(|_| "no_body")?;
    let mut distance = 0.0;
    let mut points = Vec::with_capacity(request.points.len() + 1);
    points.push((from, distance));
    for point in request.points {
        let to = places.point(body, &point, None).map_err(|_| "invalid_path")?;
        distance += from.distance(to);
        if !distance.is_finite() {
            return Err("invalid_path");
        }
        points.push((to, distance));
        from = to;
    }
    commands.entity(body).insert(BodyPath {
        points,
        next: 1,
        seconds: request.seconds,
        elapsed: 0.0,
        smooth,
        through_walls: request.through_walls,
        leave_velocity,
        room: room.copied(),
        reply,
    });
    claim_control_hold(&mut commands, body, ControlHold::ScriptPath);
    movement::claim_pose_hold(&mut commands, body, PoseHold::ScriptPath);
    Ok(())
}

fn follow_body_paths(
    mut commands: Commands,
    time: Res<ambition_time::WorldTime>,
    freeze: RoomFreeze,
    mut paths: Query<(
        Entity,
        &mut BodyPath,
        Option<&BodyHealth>,
        Has<OutOfPlay>,
        Option<&ControlHolds>,
        Option<&PoseOwnedExternally>,
    )>,
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    mut bodies: crate::extension::TransitBodies,
) {
    for (body, mut path, health, out, control, pose) in &mut paths {
        let mut step = || {
            if out || health.is_some_and(|h| !h.alive()) {
                return Some(INTERRUPTED);
            }
            let Ok((mut item, mut model, room)) = bodies.get_mut(body) else {
                return Some(INTERRUPTED);
            };
            if room.copied() != path.room {
                return Some(INTERRUPTED);
            }
            if !control.is_some_and(|c| c.holds(ControlHold::ScriptPath)) {
                claim_control_hold(&mut commands, body, ControlHold::ScriptPath);
            }
            if !pose.is_some_and(|p| p.holds(PoseHold::ScriptPath)) {
                movement::claim_pose_hold(&mut commands, body, PoseHold::ScriptPath);
            }
            let dt = time.sim_dt() * freeze.scale_of(body);
            if dt <= 0.0 {
                return None;
            }
            let mut clusters = item.as_clusters_mut();
            let solids = collision.room(room).and_then(|r| r.solids());
            let (at, outcome) = path.advance(dt, clusters.kinematics, solids.as_deref());
            let velocity = if outcome.is_some_and(|end| end.code == ARRIVED.code) {
                movement::TransitVelocity::Set(path.leave_velocity)
            } else {
                movement::TransitVelocity::Zero
            };
            movement::transit_body(&mut model, &mut clusters, at, velocity);
            outcome
        };
        if let Some(outcome) = step() {
            finish(&mut commands, path.reply.take(), outcome);
            commands.entity(body).remove::<BodyPath>();
        }
    }
}

fn finish(commands: &mut Commands, reply: Option<ActionReply>, outcome: ActionOutcome) {
    if let Some(reply) = reply {
        commands.queue(move |world: &mut World| {
            publish_outcome(world, Some(&reply), &outcome, Vec::new());
        });
    }
}

// A room can retire the body before the next carry.
fn removed(on: On<Remove, BodyPath>, mut commands: Commands, paths: Query<&BodyPath>, mut holds: Query<&mut ControlHolds>) {
    if let Ok(path) = paths.get(on.entity) {
        finish(&mut commands, path.reply.clone(), INTERRUPTED);
    }
    release_control_hold(
        &mut commands,
        on.entity,
        holds.get_mut(on.entity).ok().as_deref_mut(),
        ControlHold::ScriptPath,
    );
    movement::release_pose_hold(&mut commands, on.entity, PoseHold::ScriptPath);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_characters::actor::Health;
    use ambition_platformer2d_shared_tangle::body::AncillaryMovementBundle;

    fn trip() -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(ambition_time::WorldTime::new(0.25, 0.25))
            .add_observer(removed)
            .add_systems(Update, follow_body_paths);
        let body = app
            .world_mut()
            .spawn((
                ae::BodyKinematics {
                    facing: -1.0,
                    ..Default::default()
                },
                movement::MotionModel::default(),
                AncillaryMovementBundle::from_scratch(ae::BodyClusterScratch::new_with_abilities(
                    ae::Vec2::ZERO,
                    ae::AbilitySet::default(),
                )),
                BodyHealth::new(Health::new(10)),
            ))
            .id();
        let request = BodyPathRequest {
            who: ambition_combat_port::place::Who::Own,
            points: vec![
                Where::Ahead([10.0, 0.0]),
                Where::Offset([-10.0, 20.0]),
                Where::World([0.0, 20.0]),
            ],
            seconds: 1.0,
            ease: "linear".into(),
            through_walls: false,
            leave_velocity: [2.0, -3.0],
            reply: None,
        };
        app.world_mut()
            .run_system_cached_with(start_one, (body, request, None))
            .unwrap()
            .unwrap();
        (app, body)
    }

    #[test]
    fn body_path_releases_its_holds_and_leaves_velocity() {
        let (mut app, body) = trip();
        app.update();
        assert_eq!(
            app.world().get::<ae::BodyKinematics>(body).unwrap().pos,
            ae::Vec2::new(-10.0, 0.0)
        );
        assert!(app.world().get::<ControlHolds>(body).unwrap().holds(ControlHold::ScriptPath));
        assert!(app
            .world()
            .get::<PoseOwnedExternally>(body)
            .unwrap()
            .holds(PoseHold::ScriptPath));
        app.world_mut()
            .entity_mut(body)
            .remove::<(ControlHolds, PoseOwnedExternally)>();
        app.update();
        assert!(app.world().get::<ControlHolds>(body).unwrap().holds(ControlHold::ScriptPath));
        assert!(app
            .world()
            .get::<PoseOwnedExternally>(body)
            .unwrap()
            .holds(PoseHold::ScriptPath));
        app.update();
        app.update();
        let kin = app.world().get::<ae::BodyKinematics>(body).unwrap();
        assert_eq!(kin.pos, ae::Vec2::new(0.0, 20.0));
        assert_eq!(kin.vel, ae::Vec2::new(2.0, -3.0));
        assert!(app.world().get::<ControlHolds>(body).is_none());
        assert!(app.world().get::<PoseOwnedExternally>(body).is_none());
    }

    #[test]
    fn death_interrupts_a_body_path_without_releasing_another_hold() {
        let (mut app, body) = trip();
        app.update();
        app.update();
        let at = app.world().get::<ae::BodyKinematics>(body).unwrap().pos;
        app.world_mut()
            .get_mut::<ControlHolds>(body)
            .unwrap()
            .claim(ControlHold::Talk);
        app.world_mut().get_mut::<BodyHealth>(body).unwrap().damage(10);
        app.update();
        assert_eq!(app.world().get::<ae::BodyKinematics>(body).unwrap().pos, at);
        assert!(app.world().get::<BodyPath>(body).is_none());
        assert!(app.world().get::<PoseOwnedExternally>(body).is_none());
        let holds = app.world().get::<ControlHolds>(body).unwrap();
        assert!(holds.holds(ControlHold::Talk));
        assert!(!holds.holds(ControlHold::ScriptPath));
    }
}
