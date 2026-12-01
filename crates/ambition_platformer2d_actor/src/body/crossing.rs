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
