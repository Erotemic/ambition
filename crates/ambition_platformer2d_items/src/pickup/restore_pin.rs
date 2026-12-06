//! The item domain's pin of a checkpoint restore
//! (`lifecycle::CheckpointDomainPin`): the bag, the purse and the mints the
//! restore promises, and the rows of the objects it keeps where they are.
//!
//! A death is local to its participant and room (Q151). So the bag a restore
//! promises is the checkpoint's and what each grant it keeps gave; an object
//! in a room it spares stays where it is now; and a throw whose object the
//! restore keeps stays spent. All of it is read ONCE, at the acceptance.

use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::lifecycle::{
    DomainRestoreInputs, RestoreUnderPin, SessionWorldRef,
};

use super::minted_horizon::{ItemCheckpointRestoreInputs, MintedItemBaseline, OwnedItemsBaseline};

impl DomainRestoreInputs for ItemCheckpointRestoreInputs {
    const DOMAIN: &'static str = "entitlements";

    fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_u64};
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.minted.checksum());
        put_u64(&mut bytes, self.owned.checksum());
        checksum_bytes(&bytes)
    }

    fn verify(&self, world: &World) -> Result<(), String> {
        match world.get_resource::<ambition_items::OwnedItems>() {
            Some(live) if live != self.owned.remembered() => Err(
                "the applied bag does not match the quantities this operation was accepted with".to_string(),
            ),
            _ => Ok(()),
        }
    }
}

/// Pin the item domain's half of the restore being accepted.
///
/// - A New Game pins the bag this composition begins with (`StartingBag`)
///   and no mints. A composition with no starting bag has an empty one.
/// - A restore with no replay (the session-start resume) pins the baselines
///   as they stand: the load has just written them.
/// - A checkpoint restore pins what it keeps, below.
///
/// A composition with no item baselines pins nothing: absent is not empty.
pub fn pin_item_restore_inputs(
    mut pin: ResMut<RestoreUnderPin>,
    replay: Option<Res<ambition_combat::events::ReplayUnderPin>>,
    baselines: (Option<SessionWorldRef<MintedItemBaseline>>, Option<SessionWorldRef<OwnedItemsBaseline>>),
    // What a kept grant's item stacks as.
    items: ambition_items::ItemCatalogRead<'_>,
    starting: Option<Res<crate::starting_bag::StartingBag>>,
    // What the records since the checkpoint say a restore keeps.
    since: (
        // The one-time pickups consumed since the checkpoint, with their owners.
        Option<Res<crate::pickups::ConsumedSinceCheckpoint>>,
        // What the rewards since the checkpoint gave, and the defeats they
        // came from: the restore keeps those of a defeat it keeps (Q151).
        Option<Res<super::RewardGrantsSinceCheckpoint>>,
        Option<Res<ambition_boss_encounter::BossDefeatsSinceCheckpoint>>,
        // The quantities that throws made into objects since the checkpoint
        // (review 2026-10-05, P3).
        Option<Res<ambition_held_items::BagSpendsSinceCheckpoint>>,
        // What conversations gave and took since the checkpoint: kept with
        // the facts (Q164).
        Option<Res<super::BagChangesSinceCheckpoint>>,
    ),
    // The thrown objects, the bodies that hold them and their rooms, and the
    // live ledger: the restore keeps each object in a room it spares, and
    // the spend that made it.
    objects: Query<(
        &ambition_platformer2d_shared_tangle::sim_id::SimId,
        &ambition_held_items::ItemCustody,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    )>,
    holders: Query<(
        Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    )>,
    live_ledger: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
) {
    let (minted, owned) = baselines;
    let (consumed, grants, defeats, spends, conversations) = since;
    if pin.fresh {
        if minted.is_some() && owned.is_some() {
            let mut owned = OwnedItemsBaseline::default();
            owned.adopt(starting.as_ref().map(|starting| starting.bag().clone()).unwrap_or_default());
            pin.pin(ItemCheckpointRestoreInputs {
                minted: Default::default(),
                owned,
                grants: Default::default(),
                spends: Default::default(),
                changes: Default::default(),
            });
        }
        return;
    }
    let subject = replay.as_ref().and_then(|replay| replay.0.subject.as_ref().map(|subject| (&replay.0, subject)));
    let Some((replay, subject)) = subject else {
        if let Some((minted, owned)) = minted.zip(owned) {
            pin.pin(ItemCheckpointRestoreInputs {
                minted: (**minted).clone(),
                owned: (**owned).clone(),
                grants: Default::default(),
                spends: Default::default(),
                changes: Default::default(),
            });
        }
        return;
    };
    let (spared, spared_participants, sim_id) = (&replay.spared, &replay.spared_participants, &subject.sim_id);
    let spared_participants_are_none = spared_participants.is_empty();
    let spared_room = |stamp, root| {
        ambition_platformer2d_shared_tangle::lifecycle::live_room_of(stamp, root)
            .is_some_and(|room| spared.contains(&room))
    };
    // The objects in a room the restore spares, lying there or held by a
    // body there, each with the identity of the body that holds it. A
    // holder with no identity cannot be named in the custody the restore
    // pins, so its object is not kept.
    let living_on: Vec<(
        ambition_platformer2d_shared_tangle::sim_id::SimId,
        Option<ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId>,
    )> = objects
        .iter()
        .filter_map(|(id, custody, stamp, root)| match *custody {
            ambition_held_items::ItemCustody::InWorld => {
                spared_room(stamp, root).then(|| (id.clone(), None))
            }
            ambition_held_items::ItemCustody::Held { holder } => holders
                .get(holder)
                .ok()
                .filter(|(_, stamp, root)| spared_room(*stamp, *root))
                .and_then(|(holder, stamp, root)| {
                    let room = ambition_platformer2d_shared_tangle::lifecycle::live_room_of(stamp, root);
                    holder.map(|holder| {
                        (id.clone(), Some(ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(holder.clone(), room)))
                    })
                }),
        })
        .collect();
    // The ledger this restore promises: the checkpoint's, and the one-time
    // pickups a spared participant consumed since it and the chests one
    // opened (Q151). Corrected here, in the lifecycle inputs the session
    // pinned, so the room the restore rebuilds and the verification both
    // read it.
    if let Some(inputs) = pin.lifecycle.as_mut() {
        if let Some(consumed) = consumed.as_ref() {
            let mut ledger = inputs.occurrences.remembered().clone();
            let written = ledger.consume(consumed.owned_by(spared_participants))
                + ledger.spend(consumed.spent_owned_by(spared_participants));
            if written > 0 {
                inputs.occurrences.adopt(ledger);
            }
        }
        // And each object in a spared room where it is now: the restore
        // does not rewind that room. Without this, the rebuilt room
        // authors the object again from the checkpoint's row while it
        // lives on in the spared room (two copies), and the custody
        // restore takes it out of a spared participant's hand. An object
        // the checkpoint had in a hand goes back to that hand: the
        // banked custody is older than the spared room's claim, and the
        // custody restore moves the object, so there is one copy
        // (`a_death_takes_back_what_was_put_down_in_another_players_room`).
        let kept: Vec<_> = living_on
            .iter()
            .filter(|(id, _)| !inputs.custody.was_carried(id))
            .collect();
        if !kept.is_empty() {
            let mut rows: std::collections::BTreeMap<_, _> = inputs
                .occurrences
                .remembered()
                .rows()
                .map(|(id, row)| (id.clone(), row.clone()))
                .collect();
            let mut held: std::collections::BTreeMap<_, _> = inputs
                .custody
                .addressed_rows()
                .map(|(id, holder)| (id.clone(), holder.clone()))
                .collect();
            for (id, holder) in kept.iter().copied() {
                let now = match holder {
                    Some(holder) => {
                        held.insert(id.clone(), holder.clone());
                        Some(ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts::InCustody)
                    }
                    None => live_ledger.as_ref().and_then(|ledger| ledger.whereabouts(id)).cloned(),
                };
                match now {
                    Some(row) => rows.insert(id.clone(), row),
                    None => rows.remove(id),
                };
            }
            let mut ledger = inputs.occurrences.remembered().clone();
            // A kept row keeps its provenance: an object minted after the
            // checkpoint is a runtime mint in the ledger this restore pins
            // too, so the checkpoint compaction can drop it once it is
            // consumed. `adopt_mints` keeps a mark only for an id with a row.
            let marks: Vec<_> = ledger
                .mints()
                .cloned()
                .chain(kept.iter().map(|(id, _)| (*id).clone()).filter(|id| {
                    live_ledger.as_ref().is_some_and(|ledger| ledger.is_mint(id))
                }))
                .collect();
            ledger.adopt_rows(rows);
            ledger.adopt_mints(marks);
            inputs.occurrences.adopt(ledger);
            inputs.custody.adopt_addressed(held);
        }
    }
    let lifecycle = pin.lifecycle.as_ref();
    // The bag and the purse this restore promises: the checkpoint's, and
    // what each grant it keeps gave (Q151): a reward of a defeat that
    // another participant keeps stays, and so does what a pickup or a
    // chest in another participant's room gave. The purse is the primary
    // body's, so it keeps the coins that body collected.
    let item = minted.zip(owned).map(|(minted, owned)| {
        let mut owned = (**owned).clone();
        let mut kept_grants = super::RewardGrantsSinceCheckpoint::default();
        let mut kept_spends = ambition_held_items::BagSpendsSinceCheckpoint::default();
        let mut kept_conversations = super::BagChangesSinceCheckpoint::default();
        if let (Some(grants), Some(defeats)) = (grants.as_ref(), defeats.as_ref()) {
            let (mut bosses, mut placements) =
                (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
            for (placement, defeat) in
                defeats.retracted_by_restore(spared, spared_participants, subject.room)
            {
                placements.insert(placement.clone());
                bosses.extend(defeat.boss.clone());
            }
            let mut bag = owned.remembered().clone();
            let mut purse = owned.purse();
            for grant in grants.kept_by_restore(&bosses, &placements, spared_participants) {
                if let Some((item, n)) = grant.granted.item {
                    bag.grant(items.get(), item, n);
                }
                if grant.collector == *sim_id {
                    purse += grant.granted.coins;
                }
            }
            owned.adopt(bag);
            owned.adopt_purse(purse);
            kept_grants = grants.after_restore(&bosses, &placements, spared_participants);
        }
        // Narrative changes follow retained facts. Other exchanges follow
        // the participants who retain their source room.
        if let Some(since) = conversations.as_ref() {
            kept_conversations = since.after_restore(spared_participants, !spared_participants_are_none);
            let (mut bag, mut purse) = (owned.remembered().clone(), owned.purse());
            kept_conversations.apply_to(&mut bag, &mut purse, sim_id, items.get());
            owned.adopt(bag);
            owned.adopt_purse(purse);
        }
        // And without what each throw since the checkpoint spent, when
        // the restore keeps what its object became (review 2026-10-05,
        // finding 2): an object in a room the restore spares, lying there
        // or held by a body there; or the object's end, which the ledger
        // this restore pins still holds (a bomb that exploded in a room a
        // spared participant was in). The subject's room is never spared,
        // so an object in the subject's hand is not kept. An object the
        // restore takes back gives its quantity back, and so does an
        // object lying in a room that is not live, whose row the pinned
        // ledger does not hold: the restore takes the row back.
        //
        // ⛔ NOT THE LIVE OBJECT ALONE. An object that is no longer an
        // entity ended or lies in a room that is not live, and either way
        // the answer is in the ledger, not in the world.
        let pinned = lifecycle.map(|inputs| inputs.occurrences.remembered());
        if let Some(spends) = spends.as_ref() {
            let kept = |object: &ambition_platformer2d_shared_tangle::sim_id::SimId| {
                pinned.is_some_and(|ledger| {
                    matches!(
                        ledger.whereabouts(object),
                        Some(ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts::Consumed)
                    )
                }) || objects.iter().any(|(id, custody, stamp, root)| {
                    id == object
                        && match *custody {
                            ambition_held_items::ItemCustody::InWorld => spared_room(stamp, root),
                            ambition_held_items::ItemCustody::Held { holder } => {
                                holders.get(holder).is_ok_and(|(_, stamp, root)| spared_room(stamp, root))
                            }
                        }
                })
            };
            kept_spends = spends.keeping(|spend| kept(&spend.object));
            // A kept pocket gives its quantity: the object's end stands,
            // so the quantity it became stands too. It is the same test
            // as a throw's, read the other way.
            let mut bag = owned.remembered().clone();
            let mut changed = false;
            for spend in kept_spends.spends() {
                match spend.exchange {
                    ambition_held_items::BagExchange::Spent => changed |= bag.take(spend.item, 1) > 0,
                    ambition_held_items::BagExchange::Pocketed => {
                        bag.put_back(spend.item, 1);
                        changed = true;
                    }
                }
            }
            if changed {
                owned.adopt(bag);
            }
        }
        super::minted_horizon::ItemCheckpointRestoreInputs {
            minted: (**minted).clone(),
            owned,
            grants: kept_grants,
            spends: kept_spends,
            changes: kept_conversations,
        }
    });
    if let Some(item) = item {
        pin.pin(item);
    }
}
