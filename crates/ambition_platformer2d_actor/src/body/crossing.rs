//! The cohort of a direct crossing and the native relation effects it
//! settles (REL3).
//!
//! Direction and errand move a body to another live room without a
//! publication. The bodies that go are found from the crossing's actual root:
//! what is in its custody, and what is attached to it (a mount it actively
//! rides, the limbs of a limbed body; `ambition_mount::attachment_edges`).
//! `InCustodyOf` alone grows only beneath a root that travels already, so a
//! room-scoped NPC rider's mount carries no custody edge.

use std::collections::BTreeSet;

use ambition_characters::actor::limb::Limb;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::InCustodyOf;
use bevy::prelude::{Commands, Entity, Query, World};

/// The reads that find a crossing's cohort.
#[derive(bevy::ecs::system::SystemParam)]
pub struct CrossingCohort<'w, 's> {
    custody: Query<'w, 's, (Entity, &'static InCustodyOf)>,
    rides: ambition_mount::ActiveRides<'w, 's>,
    limbs: Query<'w, 's, (Entity, &'static Limb)>,
    /// Items in a hand (XR1). An item a room-resident body holds carries no
    /// `InCustodyOf` (residency keeps it with the room), so the edges above
    /// do not find it.
    held: Query<
        'w,
        's,
        (
            Entity,
            &'static ambition_held_items::ItemCustody,
            &'static ambition_platformer2d_shared_tangle::sim_id::SimId,
            Option<&'static ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
        ),
        bevy::prelude::With<ambition_held_items::GroundItem>,
    >,
}

/// An item a member of a crossing holds (see [`CrossingCohort::held_by`]).
pub struct HeldOccurrence {
    pub item: Entity,
    pub sim_id: ambition_platformer2d_shared_tangle::sim_id::SimId,
    /// Built from an authored record, so its home room would author it again.
    pub authored: bool,
}

impl CrossingCohort<'_, '_> {
    /// `(member, anchor)` edges: custody, active rides and limbs.
    pub fn edges(&self) -> Vec<(Entity, Entity)> {
        let mut edges: Vec<_> = self.custody.iter().map(|(entity, held)| (entity, held.custodian)).collect();
        edges.extend(ambition_mount::attachment_edges_of(
            self.rides.pairs(),
            self.limbs.iter().map(|(limb, of)| (limb, of.of)),
        ));
        edges
    }

    /// The items the members of `moving` hold. On a live-to-live crossing
    /// they go where their holder goes ([`carry_held_items`]). The dormant
    /// roads keep their own group rule (XR3) and do not read this.
    pub fn held_by(&self, moving: &BTreeSet<Entity>) -> Vec<HeldOccurrence> {
        self.held
            .iter()
            .filter_map(|(item, custody, sim_id, origin)| {
                let ambition_held_items::ItemCustody::Held { holder } = *custody else { return None };
                moving.contains(&holder).then(|| HeldOccurrence {
                    item,
                    sim_id: sim_id.clone(),
                    authored: matches!(
                        origin,
                        Some(ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Authored { .. })
                    ),
                })
            })
            .collect()
    }
}

/// The ridden mounts a crossing seats at its arrival, and the other members
/// it carries along, read apart from the bodies the crossing road itself
/// moves (`F` leaves those out).
#[derive(bevy::ecs::system::SystemParam)]
pub struct SeatReads<'w, 's, F: bevy::ecs::query::QueryFilter + 'static> {
    mounts: Query<
        'w,
        's,
        (&'static ambition_mount::Mountable, &'static ae::BodyKinematics, bevy::prelude::Has<ae::Unmirrored>),
        F,
    >,
    bodies: Query<'w, 's, &'static ae::BodyKinematics, F>,
}

/// Where `root`, crossing with `moving` into live room `into`, arrives, or
/// `None` when the crossing does not fit there whole (XR2).
///
/// `nominal` is the transition's arrival. The body that stands on the floor
/// keeps the standard body's feet there
/// ([`ambition_platformer2d_world::rooms::arrival_feet`]): the root itself,
/// or, for a root that rides a mount in `moving`, that mount, seated beneath
/// it as the crossing's settlement seats it
/// ([`ambition_mount::mount_root_beneath`]) with the rider on its seat. Each
/// of those bodies must fit whole in the destination walls as it meets them
/// (`authored` when the room has no collision view yet); a body that passes
/// solids is not asked. A ridden mount whose seat cannot be read is not
/// admitted. Every other member (a limb, a body in custody, the mount's own
/// attachments) keeps its offset from its anchor, as
/// [`ambition_mount::arrive_attachments`] settles it, and must fit there too.
/// There is no search: a refused crossing keeps its cohort whole where it
/// was.
#[allow(clippy::too_many_arguments)]
pub fn admit_crossing_arrival<F: bevy::ecs::query::QueryFilter>(
    cohort: &CrossingCohort,
    seats: &SeatReads<F>,
    collision: &ambition_platformer2d_world::collision::CollisionWorld,
    into: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    authored: Option<&ae::World>,
    root: Entity,
    rider: &ae::BodyKinematics,
    nominal: ae::Vec2,
    moving: &BTreeSet<Entity>,
) -> Option<ae::Vec2> {
    let stamp = ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance(into);
    let fits = |body: Entity, at: ae::Vec2, size: ae::Vec2| {
        if collision.passes_solids(body) {
            return true;
        }
        let walls = collision.room(Some(&stamp)).and_then(|room| room.solids_for(body));
        walls.as_deref().or(authored).is_some_and(|walls| ambition_platformer2d_world::rooms::body_fits(walls, at, size))
    };
    let feet = ambition_platformer2d_world::rooms::arrival_feet(nominal);
    let size = rider.size();
    // Each placed member's displacement, from the root out along its anchors.
    let mut placed: std::collections::BTreeMap<Entity, ae::Vec2> = std::collections::BTreeMap::new();
    let at = match cohort.rides.mount_of(root).filter(|mount| moving.contains(mount)) {
        None => {
            let at = ae::Vec2::new(nominal.x, feet - size.y * 0.5);
            if !fits(root, at, size) {
                return None;
            }
            at
        }
        Some(mount) => {
            let (mountable, mount_body, unmirrored) = seats.mounts.get(mount).ok()?;
            let seated = ae::BodyKinematics { pos: nominal, ..*rider };
            let beneath = ambition_mount::mount_root_beneath(mountable.seat, mount_body, unmirrored, &seated).ok()?;
            let mount_size = mount_body.size();
            let lift = ae::Vec2::new(0.0, feet - (beneath.y + mount_size.y * 0.5));
            let at = nominal + lift;
            if !(fits(mount, beneath + lift, mount_size) && fits(root, at, size)) {
                return None;
            }
            placed.insert(mount, beneath + lift - mount_body.pos);
            at
        }
    };
    placed.insert(root, at - rider.pos);
    let edges = cohort.edges();
    while let Some((attachment, anchor)) = edges
        .iter()
        .copied()
        .find(|(attachment, anchor)| moving.contains(attachment) && !placed.contains_key(attachment) && placed.contains_key(anchor))
    {
        let follows = placed[&anchor];
        placed.insert(attachment, follows);
        if let Ok(body) = seats.bodies.get(attachment) {
            if !fits(attachment, body.pos + follows, body.size()) {
                return None;
            }
        }
    }
    Some(at)
}

/// Where `body` alone (`size`), crossing into a room that is not live, lies
/// there: the feet its `Placed` row keeps, which the room rebuilds it on.
/// They are a live arrival's feet ([`admit_crossing_arrival`]), and the body
/// must fit whole there in the room's `authored` walls, the only walls it has
/// while it is not live; a body that passes solids is not asked. `None` when
/// it does not fit (XR2).
pub fn admit_dormant_arrival(
    collision: &ambition_platformer2d_world::collision::CollisionWorld,
    authored: Option<&ae::World>,
    body: Entity,
    size: ae::Vec2,
    nominal: ae::Vec2,
) -> Option<ae::Vec2> {
    let feet = ae::Vec2::new(nominal.x, ambition_platformer2d_world::rooms::arrival_feet(nominal));
    let at = feet - ae::Vec2::new(0.0, size.y * 0.5);
    let fits = collision.passes_solids(body)
        || authored.is_some_and(|walls| ambition_platformer2d_world::rooms::body_fits(walls, at, size));
    fits.then_some(feet)
}

/// Take the items `held` into live room `into` with their holders (XR1), and
/// say where they now are: `Placed` in `into_id` at `at` (the holder's
/// arrival), as a body that walks there is. The row keeps the room the item
/// left from building it again, or its authored home from authoring it a
/// second time, while it lives in `into`. An item the ledger neither
/// remembers nor authored has nothing to keep from being built.
pub fn carry_held_items(
    commands: &mut Commands,
    held: &[HeldOccurrence],
    into: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    into_id: &str,
    at: ae::Vec2,
    mut occurrences: Option<&mut ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>,
) {
    for occurrence in held {
        commands
            .entity(occurrence.item)
            .insert(ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance(into));
        if let Some(occurrences) = occurrences.as_deref_mut() {
            if occurrence.authored || occurrences.remembers(&occurrence.sim_id) {
                // A custody row (a body that travels holds it) is the
                // custody leg's, and is refused here.
                let _ = occurrences.admit_crossing(occurrence.sim_id.clone(), into_id, at);
            }
        }
    }
}

/// Whether every item in `held` can be put down in a room nobody holds: the
/// ledger remembers it there (an authored item, or one it already has a row
/// for), from no row or a `Placed` row. An item it would not remember would
/// be lost with its holder.
pub fn held_items_can_be_placed(
    held: &[HeldOccurrence],
    occurrences: Option<&ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>,
) -> bool {
    held.is_empty()
        || occurrences.is_some_and(|occurrences| {
            held.iter().all(|occurrence| {
                (occurrence.authored || occurrences.remembers(&occurrence.sim_id))
                    && occurrences.admits_crossing(&occurrence.sim_id)
            })
        })
}

/// A holder crossing into a room nobody holds puts what it holds down at its
/// arrival there (XR3): each item's row places it in `into_id` at `at`, and
/// the item leaves the live world with its holder. The destination builds it
/// lying there when it is built; the holder, rebuilt from its own row, has an
/// empty hand. Asked first by [`held_items_can_be_placed`].
pub fn place_held_items_in_dormant(
    commands: &mut Commands,
    held: &[HeldOccurrence],
    into_id: &str,
    at: ae::Vec2,
    occurrences: &mut ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences,
) {
    for occurrence in held {
        let placed = occurrences.admit_crossing(occurrence.sim_id.clone(), into_id, at);
        debug_assert!(placed, "a held item asked as placeable was refused: {:?}", occurrence.sim_id);
        commands.entity(occurrence.item).despawn();
    }
}

/// Queue the native effects of one accepted crossing of `moving`, rooted at
/// `root`, in the order they apply after the membership writes: the
/// attachments stand at the arrival when the root moved (`moved_by`), a ride
/// or hold the crossing splits ends by its own owner's road. A crossing that
/// despawns its cohort passes no `moved_by` and settles the splits before
/// the despawn it queues next.
pub fn settle_crossing(commands: &mut Commands, root: Entity, moved_by: Option<ae::Vec2>, moving: &BTreeSet<Entity>) {
    let moving = moving.clone();
    commands.queue(move |world: &mut World| {
        if let Some(moved_by) = moved_by {
            ambition_mount::arrive_attachments(world, root, moved_by, &moving);
            ambition_held_items::arrive_carried_items(world, &moving);
        }
        ambition_mount::end_separated_rides(world, &moving);
        ambition_combat::capture::systems::release_separated_captures(world, &moving);
    });
}

/// Where a direct crossing goes, as it reads on the tick it is decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CrossingDestination {
    /// The one live instance of the destination.
    Live(ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance),
    /// A room with no live instance, by authored id: the body is rebuilt
    /// there from its row.
    Dormant(String),
    /// Out of the scene: the zone leads nowhere.
    Leaves,
    /// Several live instances of the destination, so no one of them yet.
    Undetermined,
}

impl CrossingDestination {
    fn probe(&self) -> u64 {
        match self {
            Self::Live(into) => 1 ^ (u64::from(into.ordinal()) << 8),
            Self::Dormant(room) => 2 ^ ae::snapshot::checksum_bytes(room.as_bytes()).rotate_left(8),
            Self::Leaves => 3,
            Self::Undetermined => 4,
        }
    }
}

/// A direct crossing (a sent body's, an errand's) decided and not yet made,
/// under a host that rewinds rooms one at a time (XR4). Rollback state of the
/// body, so it belongs to its source room's history.
///
/// The crossing waits until the tick that decided it is confirmed: a late
/// input can still correct the source room before then, and a replay of that
/// room restores the body to before this record. If the corrected run still
/// brings the body to its zone, the next live tick decides again (a later
/// tick, which waits again); if not, nothing is left to make, so the
/// crossing is withdrawn.
///
/// The zone and the destination bind the decision. A crossing whose
/// destination changes while it waits (a ring dialed elsewhere, the
/// destination's instance retired or joined by another) is a new decision,
/// so it also waits for the tick that saw the new destination to be
/// confirmed: that change may itself be corrected.
#[derive(bevy::prelude::Component, Clone, Debug, PartialEq, Eq)]
pub struct DepartureDecided {
    pub zone: String,
    pub into: CrossingDestination,
    pub on: u64,
}

impl DepartureDecided {
    pub fn probe(&self) -> u64 {
        ae::navigation::mix(ae::snapshot::checksum_bytes(self.zone.as_bytes()) ^ self.on ^ self.into.probe().rotate_left(17))
    }
}

/// Whether a direct crossing through `zone` into `into`, ready on tick
/// `now`, is made now.
///
/// Without a room-rewinding host it is made at once, as a whole-world
/// rollback replays it whole. That host is one that takes the crossings'
/// cuts (`gated`: `DirectCrossingCuts` is installed) and has published this
/// tick's `ConfirmedFrameBoundary`: a hosted host that rewinds no room
/// publishes none, and a boundary older than this tick is not its word on
/// this one. Under it, the first ready tick records the decision and every
/// later one waits until that tick is confirmed.
#[allow(clippy::too_many_arguments)]
pub fn departure_due(
    commands: &mut Commands,
    body: Entity,
    decided: Option<&DepartureDecided>,
    zone: &str,
    into: &CrossingDestination,
    now: u64,
    boundary: Option<&ae::ConfirmedFrameBoundary>,
    gated: bool,
) -> bool {
    let Some(boundary) = boundary.filter(|boundary| gated && i64::from(boundary.current) >= now as i64) else {
        return true;
    };
    match decided {
        Some(decided) if decided.zone == zone && decided.into == *into => {
            i64::from(boundary.confirmed) >= decided.on as i64
        },
        _ => {
            commands.entity(body).insert(DepartureDecided { zone: zone.to_owned(), into: into.clone(), on: now });
            false
        },
    }
}

/// A body that is no longer ready to cross holds no decision: a later arrival
/// at the zone is decided on its own tick.
pub fn forget_departure(commands: &mut Commands, body: Entity, decided: Option<&DepartureDecided>) {
    if decided.is_some() {
        commands.entity(body).remove::<DepartureDecided>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
    use bevy::ecs::world::CommandQueue;

    fn due(world: &mut World, body: Entity, into: &CrossingDestination, now: u64, confirmed: i32) -> bool {
        let boundary = ae::ConfirmedFrameBoundary { current: now as i32, confirmed, ..Default::default() };
        let decided = world.get::<DepartureDecided>(body).cloned();
        let mut queue = CommandQueue::default();
        let due = departure_due(&mut Commands::new(&mut queue, world), body, decided.as_ref(), "east", into, now, Some(&boundary), true);
        queue.apply(world);
        due
    }

    /// A destination that changes while the crossing waits is a new
    /// decision: the confirmation of the old one does not cover it.
    #[test]
    fn a_crossing_whose_destination_changes_waits_again() {
        let mut world = World::new();
        let body = world.spawn_empty().id();
        let b = CrossingDestination::Live(LiveRoomInstance::from_ordinal(2));
        let c = CrossingDestination::Dormant("c".to_string());
        assert!(!due(&mut world, body, &b, 10, 5), "the first ready tick decides");
        assert!(!due(&mut world, body, &b, 11, 9), "and waits for that tick");
        assert!(!due(&mut world, body, &c, 12, 10), "the destination changed: decided again");
        assert_eq!(
            world.get::<DepartureDecided>(body),
            Some(&DepartureDecided { zone: "east".to_string(), into: c.clone(), on: 12 })
        );
        assert!(!due(&mut world, body, &c, 13, 11));
        assert!(due(&mut world, body, &c, 14, 12), "made once the new decision's tick is confirmed");
    }
}
