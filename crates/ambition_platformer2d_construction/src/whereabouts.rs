//! Where an authored body is when it is not in the room that authored it
//! (Q38, OW3): a persistent character's durable whereabouts, and the
//! population occurrences that live away from home.
//!
//! The ruling: a persistent open-world character can be carried anywhere and
//! stays there. Its authored room is not a tether. So the authored home, the
//! durable whereabouts and the live occurrence are three facts, and this module
//! writes the second one for bodies, as `record_placed_ground_items` writes it
//! for objects.
//!
//! A body enters the ledger the way an object does: through custody. A
//! possessed or carried body has an `InCustody` row (the custody projection
//! writes it). When the custody ends, this producer writes `Placed { room, at }`
//! for the live room the body is in. From then on the room that authored it
//! does not build it (the outlook suppresses it there), and the room it lies in
//! builds it at `at` (the outlook reinstates it there). `at` is the body's
//! FEET point, because a placement record is placed by its footprint's bottom
//! (`actor_spawn_center_for_collision`), and the feet do not depend on the
//! size the character is built at.
//!
//! Only a persistent character that a room can build again somewhere else is
//! recorded: a `DeadStaysDead` NPC placement (an NPC placement always is,
//! `NPC_PLACEMENT_RESPAWN`). A respawning population occurrence stays where it
//! is carried while it lives and comes back from its authored room when its
//! room retires, which is what having no row does. A persistent enemy has no
//! row yet either, so it does the same.

use bevy::prelude::*;

/// Does this body keep durable whereabouts: a `DeadStaysDead` body that a
/// room can build again somewhere else? Today that is an authored PLACEMENT
/// record (an NPC), which the room it lies in plans through its home room's
/// lowering.
///
/// One rule for both producers here. A body that this says `true` for gets a
/// `Placed` row from [`record_placed_bodies`]; every other authored body that
/// lives away from home is held as carried by
/// [`record_bodies_away_from_home`]. A persistent enemy or boss has no row,
/// so it is held as carried like a population body while it lives, and its
/// home builds it when its room retires.
pub fn keeps_durable_whereabouts(
    room_set: &ambition_platformer2d_world::rooms::LiveRoomSpecs,
    config: &ambition_combat::actor_tuning::ActorConfig,
    origin: Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
) -> bool {
    if config.tuning.respawn != ambition_entity_catalog::placements::RespawnPolicy::DeadStaysDead {
        return false;
    }
    match origin {
        Some(ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Authored { source, instance }) => room_set
            .rooms()
            .definition_by_id(source)
            .is_some_and(|home| home.spec().placements.iter().any(|record| record.id.as_str() == instance)),
        _ => false,
    }
}

/// A body's row is written again only when it changes rooms or moves this far
/// from the recorded point. A roaming character would otherwise rewrite the
/// ledger (and the save rows that mirror it) on every tick it walks. The live
/// body is the authority while its room is live; the row is what is left when
/// the room retires, so a lag under this distance is the price.
pub const WHEREABOUTS_REFRESH_DISTANCE: f32 = 32.0;

/// The live room a body is in and its feet point, for a persistent authored
/// body that came to rest after custody, by room id.
///
/// The rule for "came to rest here" is the item producer's: the row is
/// `InCustody` (a hand or a seat just let go of it), or `Placed` in the room
/// it is in now (it is being republished where it already is). A `Placed` row
/// naming another room is a stale duplicate, and a body with no row was never
/// moved, so its authored record is the whole story.
#[allow(clippy::type_complexity)]
pub fn record_placed_bodies(
    room_set: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    bodies: Query<
        (
            Entity,
            &ambition_platformer2d_shared_tangle::sim_id::SimId,
            &ambition_platformer2d_core::body_clusters::BodyKinematics,
            &ambition_combat::actor_tuning::ActorConfig,
            Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
            bevy::prelude::Has<ambition_platformer2d_shared_tangle::lifecycle::KeepsItsWhereabouts>,
        ),
        (
            With<ambition_platformer2d_shared_tangle::lifecycle::RoomScopedEntity>,
            Without<ambition_platformer2d_shared_tangle::lifecycle::InCustodyOf>,
        ),
    >,
    // Required: the runtime that schedules this system also adds
    // `HeldItemSimulationPlugin`, which owns the ledger.
    mut occurrences: ResMut<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>,
    moved: Query<(), bevy::prelude::With<ambition_platformer2d_shared_tangle::lifecycle::KeepsItsWhereabouts>>,
) {
    use ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts;
    let Some(room_set) = room_set else {
        return;
    };
    // Nothing is in custody, nothing was ever placed, and no undertaking
    // moved a body: the common tick.
    if occurrences.is_empty() && moved.is_empty() {
        return;
    }
    // BTreeMaps, not the query's order: this value reaches a construction plan.
    let mut rooms: std::collections::BTreeMap<
        String,
        std::collections::BTreeMap<ambition_platformer2d_shared_tangle::sim_id::SimId, ambition_platformer2d_core::Vec2>,
    > = std::collections::BTreeMap::new();
    let mut spec_of = room_set.specs_for_subjects();
    let mut origins = Vec::new();
    let mut firsts = Vec::new();
    for (entity, sim_id, kinematics, config, origin, stamp, keeps) in &bodies {
        let whereabouts = occurrences.whereabouts(sim_id);
        // A body with no row is where its record put it, unless an
        // undertaking moved it (`KeepsItsWhereabouts`).
        if whereabouts.is_none() && !keeps {
            continue;
        }
        if matches!(whereabouts, Some(OccurrenceWhereabouts::Consumed | OccurrenceWhereabouts::Spent)) {
            continue;
        }
        if !keeps_durable_whereabouts(&room_set, config, origin) {
            continue;
        }
        let Some(spec) = spec_of(entity, stamp) else {
            continue;
        };
        let room = &spec.id;
        let feet = ambition_platformer2d_core::Vec2::new(
            kinematics.pos.x,
            kinematics.pos.y + kinematics.size().y * 0.5,
        );
        let write = match whereabouts {
            Some(OccurrenceWhereabouts::InCustody) => true,
            Some(OccurrenceWhereabouts::Placed { room: recorded, at }) => {
                recorded == room && at.distance(feet) > WHEREABOUTS_REFRESH_DISTANCE
            }
            Some(OccurrenceWhereabouts::Consumed | OccurrenceWhereabouts::Spent) => false,
            // The first row of a moved body: once it is away from its record.
            None => authored_feet(&room_set, origin).is_none_or(|(home, at)| {
                home != room.as_str() || at.distance(feet) > WHEREABOUTS_REFRESH_DISTANCE
            }),
        };
        // A row for a family no room can build elsewhere would suppress the
        // body at home and build it nowhere (`keeps_durable_whereabouts`).
        if write {
            if whereabouts.is_none() {
                // A first row: the body went there by its own movement.
                firsts.push((sim_id.clone(), room.clone(), feet));
            } else {
                rooms.entry(room.clone()).or_default().insert(sim_id.clone(), feet);
            }
            origins.push((sim_id.clone(), origin.cloned()));
        }
    }
    for (sim_id, origin) in origins {
        occurrences.note_origin_of(&sim_id, origin.as_ref());
    }
    for (sim_id, room, feet) in firsts {
        let _ = occurrences.admit_crossing(sim_id, &room, feet);
    }
    for (room, placed) in rooms {
        let refused = occurrences.republish_placements(&room, placed);
        debug_assert!(
            refused.is_empty(),
            "the ledger refused bodies this producer should never have offered: {refused:?}"
        );
    }
}

/// The room that authored a body and the feet point of its record.
fn authored_feet<'a>(
    room_set: &'a ambition_platformer2d_world::rooms::LiveRoomSpecs,
    origin: Option<&'a ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
) -> Option<(&'a str, ambition_platformer2d_core::Vec2)> {
    let Some(ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Authored { source, instance }) = origin else {
        return None;
    };
    let home = room_set.rooms().definition_by_id(source)?;
    let record = home.spec().placements.iter().find(|record| record.id.as_str() == instance)?;
    let feet = ambition_platformer2d_core::Vec2::new((record.aabb.min.x + record.aabb.max.x) * 0.5, record.aabb.max.y);
    Some((source.as_str(), feet))
}

/// The authored bodies with no durable whereabouts (the population, and a
/// persistent enemy) that live in a live room other than the room that
/// authored them, for the custody projection (Q38).
///
/// A respawning occurrence carried into another room and let go there has no
/// durable row (it is not a persistent character), so without this its home
/// room authored it again while it still lived in the other room: two bodies
/// of one identity, when another player holds that room. In the set, the
/// custody projection holds it as carried, so the home room does not author
/// it. When it dies or its room retires, it leaves the set, and the home
/// room authors the replacement.
///
/// A crossing's destination is prepared from the ledger as it stood before
/// the crossing was recorded, so an away body in the room the crossing retires
/// is released for that preparation by the transition (`CustodyEndingAtCommit`
/// in `ambition_platformer2d_runtime`), not here.
///
/// Written every tick from rollback state, before its one reader. A body in
/// custody is already carried, and a body with durable whereabouts
/// (`keeps_durable_whereabouts`) has a row instead. A persistent body with
/// no row (an enemy) is in the set.
#[allow(clippy::type_complexity)]
pub fn record_bodies_away_from_home(
    room_set: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    bodies: Query<
        (
            Entity,
            &ambition_platformer2d_shared_tangle::sim_id::SimId,
            &ambition_combat::actor_tuning::ActorConfig,
            &ambition_platformer2d_shared_tangle::construction::SpawnOrigin,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        ),
        (
            With<ambition_platformer2d_shared_tangle::lifecycle::RoomScopedEntity>,
            Without<ambition_platformer2d_shared_tangle::lifecycle::InCustodyOf>,
        ),
    >,
    away: Option<ResMut<ambition_platformer2d_shared_tangle::lifecycle::AwayFromAuthoredRoom>>,
) {
    let Some(mut away) = away else {
        return;
    };
    let mut now = std::collections::BTreeSet::new();
    if let Some(room_set) = room_set {
        let mut spec_of = room_set.specs_for_subjects();
        for (entity, sim_id, config, origin, stamp) in &bodies {
            let ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Authored { source, .. } = origin else {
                continue;
            };
            let Some(spec) = spec_of(entity, stamp) else {
                continue;
            };
            // At home is the common case and the cheap question, so it is
            // asked first; the durable-whereabouts test scans room records.
            if &spec.id == source {
                continue;
            }
            // A body with durable whereabouts has a row instead.
            if keeps_durable_whereabouts(&room_set, config, Some(origin)) {
                continue;
            }
            now.insert(sim_id.clone());
        }
    }
    // Compared first, so the reader's change detection stays quiet.
    if away.0 != now {
        away.0 = now;
    }
}
