//! Bodies with no quarrel keep out of each other's way.
//!
//! Two rules, for each body that goes somewhere for itself:
//!
//! - **On the way.** Two that go the same way at the same pace, one over the
//!   other, read as one body. The one behind goes slower until it is
//!   [`FILE_GAP`] behind ([`ElbowRoom::pace_of`]).
//! - **At the place.** A place where somebody stands is taken: a visit that
//!   shares its place ([`super::visit::Visit::shares`]) ends beside them
//!   ([`ElbowRoom::spot`]).
//!
//! A party keeps its own spacing ([`super::lead::Company`]), and a body with a
//! foe thinks of the foe. [`observe_elbow_room`] reads each body once a tick,
//! before the navigation advisor, which gives the answers to the brain.
//! Derived from rollback state each tick; nothing is kept.

use std::collections::HashMap;

use bevy::prelude::*;

use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::{
    frame_env::ResolvedMotionFrame,
    lifecycle::{LiveRoomInstance, LiveRooms},
    sim_id::SimId,
};

use super::visit::{Visit, VisitOutcome};

/// The open floor between two bodies that go the same way, side to side (px).
const FILE_GAP: f32 = 40.0;
/// The open floor between two bodies that stand at one place (px).
const STAND_GAP: f32 = 24.0;
/// How much slower than the one in front the one behind goes, for each px that
/// the gap is short (1/s).
const OPENING: f32 = 1.2;
/// The slowest that the one behind goes, as a part of the pace in front.
const SLOWEST: f32 = 0.45;
/// A body this much faster than the one in front goes past it.
const PASSES: f32 = 1.3;
/// Slower than this is no walk (px/s).
const GOES: f32 = 20.0;
/// The farthest from its place that a visit ends to be out of the way (px).
const ASIDE: f32 = 150.0;

/// A body as the others see it, along the side axis of its own frame.
#[derive(Clone, Debug)]
struct Seen {
    entity: Entity,
    room: Option<LiveRoomInstance>,
    id: SimId,
    along: f32,
    /// Its middle on the fall axis, and half its height.
    level: f32,
    half: ae::Vec2,
    /// Its speed along the side axis.
    speed: f32,
    stands: bool,
    /// It has a place to go to and does not move: it starts, or it waits for its way.
    waits: bool,
    files: bool,
}

impl Seen {
    fn beside(&self, other: &Self) -> bool {
        self.room == other.room && self.entity != other.entity
            && (self.level - other.level).abs() <= self.half.y.max(other.half.y)
    }
}

/// Where each peaceful body is and how it goes, this tick.
#[derive(Resource, Default)]
pub struct ElbowRoom {
    seen: Vec<Seen>,
    paces: HashMap<Entity, f32>,
}

impl ElbowRoom {
    /// The pace for a body that walks on another's heels, or `None`.
    pub fn pace_of(&self, body: Entity) -> Option<f32> {
        self.paces.get(&body).copied()
    }

    /// Where `body` stands when it goes to the place at `along`: there, or
    /// beside those who stand there. `reaches` says if the floor of the place
    /// has a point.
    pub(super) fn spot(&self, body: Entity, along: f32, reaches: impl Fn(f32) -> bool) -> f32 {
        let Some(me) = self.seen.iter().find(|seen| seen.entity == body) else { return along };
        let near: Vec<&Seen> = self.seen.iter()
            .filter(|other| (other.stands || (other.waits && other.id < me.id)) && me.beside(other) && (other.along - along).abs() <= ASIDE + me.half.x + other.half.x)
            .collect();
        let clear = |at: f32| near.iter().all(|other| (other.along - at).abs() >= me.half.x + other.half.x);
        if clear(along) {
            return along;
        }
        near.iter()
            .flat_map(|other| {
                let gap = me.half.x + other.half.x + STAND_GAP;
                [other.along - gap, other.along + gap]
            })
            .filter(|at| (at - along).abs() <= ASIDE && clear(*at) && reaches(*at))
            // The nearest to the place. Of two, the one on its own side.
            .min_by(|a, b| {
                let key = |at: f32| ((at - along).abs() / 8.0).round();
                key(*a).total_cmp(&key(*b))
                    .then((a - me.along).abs().total_cmp(&(b - me.along).abs()))
                    .then(a.total_cmp(b))
            })
            .unwrap_or(along)
    }

    fn set(&mut self, seen: Vec<Seen>) {
        self.paces.clear();
        for me in seen.iter().filter(|me| me.files) {
            let way = me.speed.signum();
            let pace = seen.iter()
                .filter(|other| other.files && me.beside(other) && other.speed * way > GOES)
                .filter_map(|other| {
                    let ahead = (other.along - me.along) * way;
                    // Of two at one point, one is in front: any one, but the same one each tick.
                    let behind = ahead > 1.0 || (ahead.abs() <= 1.0 && other.id < me.id);
                    let missing = me.half.x + other.half.x + FILE_GAP - ahead;
                    let front = other.speed.abs();
                    (behind && missing > 0.0 && me.speed.abs() <= front * PASSES)
                        .then(|| (front - OPENING * missing).max(front * SLOWEST))
                })
                .min_by(f32::total_cmp);
            if let Some(pace) = pace {
                self.paces.insert(me.entity, pace);
            }
        }
        self.seen = seen;
    }
}

/// OBSERVE: see where the peaceful bodies stand and go.
#[allow(clippy::type_complexity)]
pub fn observe_elbow_room(
    rooms: LiveRooms,
    mut elbow: ResMut<ElbowRoom>,
    bodies: Query<
        (
            Entity, &SimId, &ae::BodyKinematics, &ae::BodyGroundState, &ResolvedMotionFrame,
            Option<&ambition_combat::components::ActorTarget>,
            Option<&ambition_characters::actor::BodyHealth>,
            Option<&Visit>,
            Has<super::lead::Company>,
        ),
        (
            With<ambition_characters::brain::Brain>,
            Without<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
            Without<ambition_characters::control::DrivingParticipant>,
            Without<super::dormancy::Dormant>,
        ),
    >,
) {
    let seen = bodies.iter()
        .filter(|(_, _, _, ground, _, target, health, ..)| {
            ground.on_ground && health.is_none_or(|health| health.alive())
                && target.is_none_or(|target| target.entity.is_none())
        })
        .map(|(entity, id, kin, _, frame, _, _, visit, company)| {
            let (side, down) = (frame.get().side(), frame.down());
            let half = kin.size() * 0.5;
            let speed = kin.vel.dot(side);
            let goes = visit.is_some_and(|visit| visit.outcome == VisitOutcome::Pending && !visit.paused);
            Seen {
                entity,
                room: rooms.of(entity),
                id: id.clone(),
                along: kin.pos.dot(side),
                level: kin.pos.dot(down),
                half: ae::Vec2::new((side * half).length(), (down * half).length()),
                speed,
                stands: !goes && speed.abs() <= GOES,
                waits: goes && speed.abs() <= GOES,
                files: !company && speed.abs() > GOES,
            }
        })
        .collect();
    elbow.set(seen);
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn seen(world: &mut World, name: &str, along: f32, speed: f32) -> Seen {
        Seen {
            entity: world.spawn_empty().id(),
            room: None,
            id: SimId::placement(name),
            along,
            level: 0.0,
            half: ae::Vec2::new(16.0, 48.0),
            speed,
            stands: speed == 0.0,
            waits: false,
            files: speed != 0.0,
        }
    }

    fn walk(mut bodies: Vec<Seen>, own: &[f32], seconds: f32) -> Vec<Seen> {
        let mut elbow = ElbowRoom::default();
        for _ in 0..(seconds / DT) as usize {
            elbow.set(bodies.clone());
            for (body, own) in bodies.iter_mut().zip(own) {
                body.speed = elbow.pace_of(body.entity).map_or(*own, |pace| pace.min(own.abs()) * own.signum());
                body.along += body.speed * DT;
            }
        }
        bodies
    }

    #[test]
    fn walkers_who_start_at_one_point_go_in_file() {
        let mut world = World::new();
        let three = ["ren", "hayashi", "tsuru"].map(|name| seen(&mut world, name, 0.0, 90.0)).to_vec();
        let mut at: Vec<f32> = walk(three, &[90.0; 3], 6.0).iter().map(|body| body.along).collect();
        at.sort_by(f32::total_cmp);
        assert!(at.windows(2).all(|pair| pair[1] - pair[0] > 40.0), "{at:?}");
        // The first one does not wait.
        assert!((at[2] - 540.0).abs() < 2.0, "{at:?}");
    }

    #[test]
    fn those_who_meet_and_those_who_are_faster_go_past() {
        let mut world = World::new();
        let meet = vec![seen(&mut world, "a", 0.0, 90.0), seen(&mut world, "b", 200.0, -90.0)];
        let after = walk(meet, &[90.0, -90.0], 3.0);
        assert!((after[0].along - 270.0).abs() < 2.0 && (after[1].along + 70.0).abs() < 2.0);
        let pass = vec![seen(&mut world, "fast", 0.0, 160.0), seen(&mut world, "slow", 100.0, 80.0)];
        assert!((walk(pass, &[160.0, 80.0], 3.0)[0].along - 480.0).abs() < 3.0);
    }

    #[test]
    fn a_taken_place_puts_the_next_one_beside_it() {
        let mut world = World::new();
        let (me, a) = (seen(&mut world, "me", -300.0, 90.0), seen(&mut world, "a", 2.0, 0.0));
        let body = me.entity;
        let mut elbow = ElbowRoom::default();
        elbow.set(vec![me.clone(), a.clone()]);
        let first = elbow.spot(body, 0.0, |_| true);
        assert!((first - (2.0 - 56.0)).abs() < 0.1, "on its own side: {first}");
        // A wall on that side: the other side.
        let other = elbow.spot(body, 0.0, |at| at > -10.0);
        assert!((other - 58.0).abs() < 0.1, "{other}");
        // Both sides taken: past one of them.
        let mut crowd = vec![me, a];
        crowd.extend([seen(&mut world, "b", -54.0, 0.0), seen(&mut world, "c", 58.0, 0.0)]);
        elbow.set(crowd);
        assert!((elbow.spot(body, 0.0, |_| true) + 110.0).abs() < 0.1);
        // Two who wait at one point do not both go aside.
        let wait = |name, world: &mut World| Seen { stands: false, waits: true, ..seen(world, name, 0.0, 0.0) };
        let (a, b) = (wait("a", &mut world), wait("b", &mut world));
        let two = [a.entity, b.entity];
        let mut pair = ElbowRoom::default();
        pair.set(vec![a, b]);
        assert_eq!(pair.spot(two[0], 0.0, |_| true), 0.0);
        assert!(pair.spot(two[1], 0.0, |_| true).abs() > 50.0);
        // No room at all: the place that it was sent to.
        assert_eq!(elbow.spot(body, 0.0, |_| false), 0.0);
        assert_eq!(elbow.spot(body, 400.0, |_| true), 400.0);
    }
}
