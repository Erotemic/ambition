//! What a tick's brains need to know about the OTHER bodies.
//!
//! This is the OBSERVATION half of the actor tick, separated from the decision
//! half it feeds. It was ninety lines of interleaved map-building at the top of
//! `tick_actor_brains`, which made the boundary between "look at the world" and
//! "decide what this body does" a matter of reading far enough down.
//!
//! the phases are what make it legible, not the line count. Observation
//! reads every body once and derives; decision reads the derived facts per body.
//! Nothing here touches ECS state, so the derivations are ordinary values a test
//! can build without an App.
//!
//! The caller records deaths among actors and controlled home bodies.

use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
use bevy::prelude::Entity;
use std::collections::{BTreeMap, BTreeSet};

use ambition_characters::actor::ActorFaction;
use ambition_characters::brain::smash::CrowdingSignal;
use ambition_combat::crowd::CrowdKind;

/// One body's contribution to the crowd picture.
pub(crate) struct ObservedBody<'a> {
    pub id: &'a str,
    pub pos: ae::Vec2,
    pub kind: CrowdKind,
    pub faction: Option<ActorFaction>,
    /// The body this one is fighting, when it holds a target.
    pub foe: Option<Entity>,
    /// The live room the body is in (its `InRoomInstance`). A crowd is one
    /// live room's bodies.
    pub room: Option<LiveRoomInstance>,
}

/// Accumulator for one tick's observation pass.
#[derive(Default)]
pub(crate) struct CrowdObservation {
    dead: BTreeSet<Entity>,
    /// One crowd per live room (OW1 cut 5d): a body in another room does not
    /// crowd this one.
    rooms: BTreeMap<Option<LiveRoomInstance>, Vec<CrowdMember>>,
}

/// One fighter of a room's crowd.
struct CrowdMember {
    /// The stable key of the member's order ([`CrowdObservation::finish`]).
    id: String,
    entity: Entity,
    pos: ae::Vec2,
    kind: CrowdKind,
    faction: Option<ActorFaction>,
    foe: Option<Entity>,
}

impl CrowdObservation {
    pub(crate) fn note_dead(&mut self, body: Entity) {
        self.dead.insert(body);
    }

    /// Add a living fighter to its room's crowd.
    pub(crate) fn note_fighter(&mut self, entity: Entity, body: ObservedBody<'_>) {
        self.rooms.entry(body.room).or_default().push(CrowdMember {
            id: body.id.to_string(),
            entity,
            pos: body.pos,
            kind: body.kind,
            faction: body.faction,
            foe: body.foe,
        });
    }

    /// Derive the facts the decision half reads.
    pub(crate) fn finish(self) -> CrowdFacts {
        let mut facts = CrowdFacts {
            dead: self.dead,
            ..CrowdFacts::default()
        };
        for mut crowd in self.rooms.into_values() {
            // CANONICAL ORDER, and it is not cosmetic. The crowd is built by
            // iterating a Bevy Query, whose order is not stable and is outright
            // reshuffled by GGRS entity recreation on rollback. Both derivations
            // below break ties over it — `nearest_neighbors` keeps the
            // first-found nearest among equidistant peers, and the crowding sum is
            // float addition, which is not associative — so an unstable order is a
            // desync, not a wobble. The actor id is the stable semantic key.
            crowd.sort_by(|a, b| a.id.cmp(&b.id));
            facts.neighbor_by_entity.extend(nearest_neighbors(&crowd));
            facts.crowding_by_entity.extend(crowding(&crowd));
        }
        facts
    }
}

/// The place of each member's nearest neighbour of its own kind (O(N²), N ≤ a
/// few): a "personal space" signal, so two flyers close to each other can push
/// apart even when their slot anchors are far apart. A member with no peer of
/// its kind has none.
fn nearest_neighbors(crowd: &[CrowdMember]) -> impl Iterator<Item = (Entity, ae::Vec2)> + '_ {
    crowd.iter().filter_map(|a| {
        let mut nearest: Option<(f32, ae::Vec2)> = None;
        for b in crowd.iter().filter(|b| b.entity != a.entity && b.kind == a.kind) {
            let d = (a.pos - b.pos).length_squared();
            if nearest.is_none_or(|(best, _)| d < best) {
                nearest = Some((d, b.pos));
            }
        }
        nearest.map(|(_, pos)| (a.entity, pos))
    })
}

/// Each member's personal-space pressure, which brains like Smash read so that
/// clustered actors push apart. A flyer uses a wider radius and counts only
/// other flyers (so sharks do not stack).
fn crowding(crowd: &[CrowdMember]) -> impl Iterator<Item = (Entity, CrowdingSignal)> + '_ {
    const CROWDING_RADIUS_PX: f32 = 80.0;
    const AERIAL_CROWDING_RADIUS_PX: f32 = 220.0;
    crowd.iter().filter_map(|a| {
        let aerial = a.kind == CrowdKind::Aerial;
        let radius = if aerial { AERIAL_CROWDING_RADIUS_PX } else { CROWDING_RADIUS_PX };
        let mut count: u8 = 0;
        let mut centroid = ae::Vec2::ZERO;
        let mut nearest = ae::Vec2::ZERO;
        let mut least = f32::INFINITY;
        for b in crowd.iter().filter(|b| b.entity != a.entity) {
            // Anti-clump is for ALLIES spreading out — an OPPONENT is to fight, not a
            // neighbor to avoid. Counting one freezes hostiles who should close (the
            // duel). A body is an opponent if it's a different faction OR it's the one
            // this fighter is actively targeting (its grudge foe in a same-faction
            // duel) — either way, don't anti-clump away from it.
            if a.faction != b.faction || a.foe == Some(b.entity) || (aerial && b.kind != CrowdKind::Aerial) {
                continue;
            }
            let distance = a.pos.distance_squared(b.pos);
            if distance <= radius * radius {
                if distance < least {
                    least = distance;
                    nearest = b.pos - a.pos;
                }
                count = count.saturating_add(1);
                centroid += b.pos;
            }
        }
        (count > 0).then(|| {
            centroid /= count as f32;
            let signal = CrowdingSignal {
                same_faction_count: count,
                nearest_ally: nearest,
                away_dir: (a.pos - centroid).normalize_or_zero(),
                pressure: CrowdingSignal::compute_pressure(count),
            };
            (a.entity, signal)
        })
    })
}

/// The derived crowd picture one tick's decisions read.
///
/// Keyed by the body, not by its actor id: two instances of one room hold
/// the same ids, and each body reads its own room's answer.
#[derive(Default)]
pub(crate) struct CrowdFacts {
    dead: BTreeSet<Entity>,
    neighbor_by_entity: BTreeMap<Entity, ae::Vec2>,
    crowding_by_entity: BTreeMap<Entity, CrowdingSignal>,
}

impl CrowdFacts {
    /// Is this body still alive? Unknown bodies read as alive, which is what a
    /// brain should assume about something it cannot see die.
    pub(crate) fn is_alive(&self, body: Entity) -> bool {
        !self.dead.contains(&body)
    }

    /// Personal-space pressure on this body, if it is in the fight at all.
    pub(crate) fn crowding(
        &self,
        body: Entity,
    ) -> Option<CrowdingSignal> {
        self.crowding_by_entity.get(&body).copied()
    }

    /// Nearest same-kind neighbour per body — handed to the movement phase for
    /// surface-walker steering.
    pub(crate) fn neighbor_index(&self) -> &BTreeMap<Entity, ae::Vec2> {
        &self.neighbor_by_entity
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(id: &str, x: f32) -> ObservedBody<'_> {
        ObservedBody {
            id,
            pos: ae::Vec2::new(x, 0.0),
            kind: CrowdKind::Ground,
            faction: Some(ActorFaction::Enemy),
            foe: None,
            room: None,
        }
    }

    fn entity(index: u32) -> Entity {
        Entity::from_raw_u32(index).expect("a valid test entity id")
    }

    /// OW1 cut 5d: a crowd is one live room's bodies.
    ///
    /// Live rooms #0 and #1 are two instances of one room, so each holds a
    /// fighter `a` and a fighter `b`. In #0 they stand together; in #1 they
    /// stand far apart. The control is #0: each crowds the other, and `a`'s
    /// nearest neighbour is #0's `b`. The subject is #1: nobody is crowded,
    /// and `a`'s nearest neighbour is #1's `b`. Keyed by actor id, the two
    /// rooms were one crowd of two `a`s and two `b`s.
    #[test]
    fn a_body_is_crowded_only_by_its_own_live_room() {
        let first = LiveRoomInstance::ACTIVATION;
        let second = first.next();
        let in_room = |id, x, room| ObservedBody {
            room: Some(room),
            ..body(id, x)
        };
        let mut o = CrowdObservation::default();
        o.note_fighter(entity(1), in_room("a", 0.0, first));
        o.note_fighter(entity(2), in_room("b", 8.0, first));
        o.note_fighter(entity(3), in_room("a", 1000.0, second));
        o.note_fighter(entity(4), in_room("b", 1300.0, second));
        let facts = o.finish();

        assert!(
            facts.crowding(entity(1)).is_some() && facts.crowding(entity(2)).is_some(),
            "control: two fighters sharing a spot in one room do not feel each other"
        );
        assert_eq!(
            facts.neighbor_index().get(&entity(1)),
            Some(&ae::Vec2::new(8.0, 0.0)),
            "control: #0's `a` does not see #0's `b` as its nearest neighbour"
        );
        assert!(
            facts.crowding(entity(3)).is_none() && facts.crowding(entity(4)).is_none(),
            "a fighter was crowded by a body in another live room"
        );
        assert_eq!(
            facts.neighbor_index().get(&entity(3)),
            Some(&ae::Vec2::new(1300.0, 0.0)),
            "#1's `a` took its nearest neighbour from another live room"
        );
    }

    /// Observation order does not reach the derivations.
    ///
    /// Bevy query order is unstable and GGRS entity recreation reshuffles it, so
    /// two orderings of the same bodies must derive the same crowd. The sort by
    /// actor id inside `finish` is what makes that true.
    #[test]
    fn the_same_bodies_derive_the_same_crowd_in_any_order() {
        // Each id keeps its own body in both orders, so the two derivations
        // are compared body by body.
        let ids: [(&str, f32); 3] = [("a", 0.0), ("b", 6.0), ("c", 12.0)];
        let build = |flip: bool| {
            let mut o = CrowdObservation::default();
            let order: Vec<usize> = if flip { vec![2, 0, 1] } else { vec![0, 1, 2] };
            for i in order {
                let (id, x) = ids[i];
                o.note_fighter(entity(i as u32 + 1), body(id, x));
            }
            o.finish()
        };
        let (a, b) = (build(false), build(true));
        for (i, (id, _)) in ids.iter().enumerate() {
            let body = entity(i as u32 + 1);
            assert_eq!(
                a.crowding(body).map(|c| c.pressure),
                b.crowding(body).map(|c| c.pressure),
                "'{id}' crowds differently depending on query order — that is a desync, \
                 not a wobble: this feeds rollback-registered decisions"
            );
            assert_eq!(
                a.neighbor_index().get(&body),
                b.neighbor_index().get(&body),
                "'{id}' has a different nearest neighbour depending on query order"
            );
        }
    }

    /// The facts of a crowd in one room: `(x, kind, faction, foe)` for each
    /// member, whose entity is its index and one more.
    fn facts_of(crowd: &[(f32, CrowdKind, ActorFaction, Option<u32>)]) -> CrowdFacts {
        let mut o = CrowdObservation::default();
        let ids: Vec<String> = (0..crowd.len()).map(|i| format!("member_{i}")).collect();
        for (i, (x, kind, faction, foe)) in crowd.iter().enumerate() {
            let seen = ObservedBody { kind: *kind, faction: Some(*faction), foe: foe.map(entity), ..body(&ids[i], *x) };
            o.note_fighter(entity(i as u32 + 1), seen);
        }
        o.finish()
    }

    #[test]
    fn nearest_neighbor_is_same_kind_and_closest() {
        let enemy = ActorFaction::Enemy;
        let facts = facts_of(&[
            (0.0, CrowdKind::Ground, enemy, None),
            (10.0, CrowdKind::Ground, enemy, None),
            (100.0, CrowdKind::Ground, enemy, None),
            (1.0, CrowdKind::Aerial, enemy, None), // closer but the wrong kind
        ]);
        assert_eq!(facts.neighbor_index().get(&entity(1)), Some(&ae::Vec2::new(10.0, 0.0)));
        assert!(!facts.neighbor_index().contains_key(&entity(4)), "the one flyer has no peer");
    }

    #[test]
    fn crowding_pushes_clustered_ground_actors_apart() {
        let enemy = ActorFaction::Enemy;
        let facts = facts_of(&[(0.0, CrowdKind::Ground, enemy, None), (20.0, CrowdKind::Ground, enemy, None)]);
        let (a, b) = (facts.crowding(entity(1)).unwrap(), facts.crowding(entity(2)).unwrap());
        assert_eq!(a.same_faction_count, 1);
        assert!(a.away_dir.x < 0.0 && b.away_dir.x > 0.0, "{:?} {:?}", a.away_dir, b.away_dir);
        let far = facts_of(&[(0.0, CrowdKind::Ground, enemy, None), (500.0, CrowdKind::Ground, enemy, None)]);
        assert!(far.crowding(entity(1)).is_none(), "outside the radius");
    }

    /// The duel stall: an opponent that counted as a crowd would freeze both
    /// fighters. An opponent is of a different faction, or is the one this
    /// fighter targets (a grudge between two of one faction).
    #[test]
    fn an_opponent_does_not_crowd() {
        let ground = CrowdKind::Ground;
        let hostile = facts_of(&[(0.0, ground, ActorFaction::Enemy, None), (20.0, ground, ActorFaction::Boss, None)]);
        assert!(hostile.crowding(entity(1)).is_none() && hostile.crowding(entity(2)).is_none());
        let grudge = facts_of(&[(0.0, ground, ActorFaction::Npc, Some(2)), (20.0, ground, ActorFaction::Npc, Some(1))]);
        assert!(grudge.crowding(entity(1)).is_none() && grudge.crowding(entity(2)).is_none());
    }

    #[test]
    fn aerial_actors_crowd_at_a_wider_radius_than_ground() {
        let at_150 = |kind| facts_of(&[(0.0, kind, ActorFaction::Enemy, None), (150.0, kind, ActorFaction::Enemy, None)]);
        assert!(at_150(CrowdKind::Aerial).crowding(entity(1)).is_some());
        assert!(at_150(CrowdKind::Ground).crowding(entity(1)).is_none());
    }
}
