//! The shared bag's committed road for rooms that rewind alone (CW2).
//!
//! Under one rollback authority (local play, GGRS) a cell grant or use
//! changes the bag on its own tick: everything that could have read the bag
//! rewinds with it. When a room rewinds alone, another room may read the bag
//! between the write and the rewind. An undo of the write cannot undo what
//! that reader did with it, so the bag takes no write from such a room until
//! the writing tick is confirmed.
//!
//! - **Authority selects the road; admission only accepts or refuses on it.**
//!   [`admit_grant`] / [`admit_use`] classify the request: a body under one
//!   rollback authority applies now ([`BagAdmission::Immediate`]); a body in
//!   a room that rewinds alone is held ([`BagAdmission::Held`]); a request
//!   whose authority, identity or tick cannot be told under independent
//!   rooms is refused. A refusal never falls through to an immediate write.
//! - **Each room spends its own proposal credits.** A room holds at most
//!   [`PROPOSAL_CREDITS_PER_ROOM`] proposals in flight. A proposal takes a
//!   credit when it is made and gives it back at its decision's cut. The
//!   balance at a tick is counted from that room's own proposals and the
//!   decisions on them (kept for the rewind horizon), so a replay of the room
//!   meets the admissions it met before, whatever another room has queued
//!   since. A request past the room's credits is refused.
//! - **The bag decides on confirmation.** On the live tick that confirms a
//!   proposal's tick in its own room's history (ISL-3b/CW4: a late guest in
//!   another room does not hold it back) the bag decides it once. The
//!   proposals ready on one tick are decided by (tick, room, order within
//!   the room's tick); the order between rooms is the order their histories
//!   settle. A grant enters the bag; a use takes one cell (an allocation) or
//!   is refused (`bag_empty`, or `settlement_full` when no allocation row can
//!   be reserved, with no debit).
//! - **An allocation owns its cell until it is settled.** The allocation is
//!   disposed of in the body's room at its cut: used (the heal or the Mana)
//!   or unused (the body is gone, or the cell does nothing for it). The
//!   disposition belongs to the room's history: a replay of the cut
//!   recomputes it, without another debit. When the cut is confirmed the
//!   recorded disposition settles once: an unused cell goes back to the bag,
//!   a used one is consumed. Nothing is refunded before that, and an open
//!   allocation never expires.
//! - **An exchange is allocated the same way (CW3).** A merchant's deal is
//!   an [`InventoryExchange`]: items the bag gives up and receives, coins the
//!   body's wallet pays and receives. At its decision the bag takes the costs
//!   and checks that the grants will fit, counting the grants of every open
//!   exchange; either refusal is the exchange's own code. The body's room
//!   then does the wallet's side at the cut (its disposition): paid and
//!   received, or unused when the body is gone or cannot pay. At settlement
//!   a used exchange's grants enter the bag, and an unused one's costs go
//!   back. So the bag gives nothing that a rewind can take back, and no room
//!   reads a grant before the body that paid for it is final.
//!
//! The owner page is `docs/systems/hosted-multiplayer.md`.

use bevy::prelude::*;
use std::sync::Arc;

use ambition_characters::actor::BodyWallet;
use ambition_items::transaction::InventoryExchange;
use ambition_items::{Item, OwnedItems};
use ambition_platformer2d_shared_tangle::lifecycle::{
    ensure_object_occurrence, simulation_island, InRoomInstance, LiveRoomInstance, ObjectOccurrence, RoomReplay, RoomWrite,
    SimulationIsland, SimulationIslands, ROOM_REWIND_HORIZON_TICKS,
};

/// How many proposals one room may have in flight.
pub const PROPOSAL_CREDITS_PER_ROOM: usize = 16;
/// How many allocations may be open or kept as receipts at once. A use that
/// cannot reserve its row is refused before the bag is debited.
pub const MAX_ALLOCATIONS: usize = 64;

/// What a room asked of the shared bag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BagOperation {
    /// A conversation gave `count` of `item`.
    Grant { item: Item, count: u32 },
    /// The body `body` uses one `item` (a cell). The recipient is the body's
    /// occurrence, one lifetime: a body built again at the same placement is
    /// another recipient.
    Use { item: Item, body: ObjectOccurrence },
    /// The body `body` agreed to `exchange` (a merchant's deal): the bag's
    /// items and the body's wallet. `retention` is how its record survives a
    /// checkpoint restore.
    Exchange { exchange: InventoryExchange, body: ObjectOccurrence, retention: crate::pickup::BagChangeRetention },
}

/// How the bag took one request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BagAdmission {
    /// One rollback authority: the caller applies it on this tick.
    Immediate,
    /// Held for the bag's decision once its tick is confirmed.
    Held,
    /// Refused, with nothing written and no effect: `no_authority`,
    /// `no_identity`, `no_tick` or `credits_spent`.
    Refused(&'static str),
}

/// One proposal's identity: the room and tick that made it, and its order
/// among that room's proposals on that tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProposalId {
    pub written: RoomWrite,
    pub order: u32,
}

/// The bag's decision on one confirmed proposal, or the settlement of one
/// allocation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BagDecision {
    /// The live tick it was decided on: the proposal's credit returns to its
    /// room here.
    pub tick: u64,
    pub id: ProposalId,
    pub operation: BagOperation,
    /// A decision: `granted`, `allocated`, or the refusals `bag_empty`,
    /// `settlement_full` and an exchange's own (`insufficient_items`,
    /// `stack_full`, ...). A settlement: `consumed` or `returned`.
    pub outcome: &'static str,
}

impl BagDecision {
    fn settles(&self) -> bool {
        matches!(self.outcome, "consumed" | "returned")
    }
}

/// A sale can also consume a limited resource outside the bag.
/// An open allocation reserves its share until the wallet decision is final.
pub trait ExchangeClaim: Send + Sync + std::fmt::Debug {
    fn stock_key(&self) -> Option<&str>;
    fn check(&self, world: &World) -> Result<(), &'static str>;
    fn commit(&self, world: &mut World);
    /// Apply the effects that belong to the buyer's room. A replay of
    /// the settlement tick repeats only these effects.
    fn deliver(&self, world: &mut World, body: Entity);
}

#[derive(Clone, Debug)]
struct Proposed {
    claim: Option<Arc<dyn ExchangeClaim>>,
    id: ProposalId,
    operation: BagOperation,
}

/// What the body's room did with an allocated cell at its cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Disposition {
    Used,
    Unused,
}

/// What the bag set aside for a body at a decision.
#[derive(Clone, Debug)]
enum Allocation {
    /// One cell, taken from the bag.
    Cell(Item),
    /// An exchange whose costs were taken from the bag; its grants enter the
    /// bag when it settles used.
    Exchange { exchange: InventoryExchange, retention: crate::pickup::BagChangeRetention },
}

/// What the bag set aside for a body, disposed of in its room at `cut`.
#[derive(Clone, Debug)]
struct Allocated {
    claim: Option<Arc<dyn ExchangeClaim>>,
    delivered: Option<u64>,
    id: ProposalId,
    cut: u64,
    body: ObjectOccurrence,
    allocation: Allocation,
    disposition: Disposition,
    settled: bool,
}

impl Allocated {
    /// The operation this allocation answers, for its settlement's record.
    fn operation(&self) -> BagOperation {
        match &self.allocation {
            Allocation::Cell(item) => BagOperation::Use { item: *item, body: self.body },
            Allocation::Exchange { exchange, retention } => {
                BagOperation::Exchange { exchange: exchange.clone(), body: self.body, retention: retention.clone() }
            }
        }
    }
}

/// Proposals from rooms that rewind alone, waiting for their tick to be
/// confirmed; the allocations the bag made and their dispositions; and the
/// bag's decisions. Settled allocations and decisions are kept for the
/// rewind horizon ([`ROOM_REWIND_HORIZON_TICKS`]); an open allocation is
/// kept until it settles.
#[derive(Resource, Clone, Debug, Default)]
pub struct HeldBagOperations {
    proposed: Vec<Proposed>,
    allocated: Vec<Allocated>,
    decided: Vec<BagDecision>,
}

impl HeldBagOperations {
    /// Each of these allocations holds one unit.
    pub fn reserved_stock(&self) -> impl Iterator<Item = &str> {
        self.allocated.iter().filter(|row| !row.settled)
            .filter_map(|row| row.claim.as_ref()?.stock_key())
    }

    /// Proposals waiting for their tick to be confirmed.
    pub fn len(&self) -> usize {
        self.proposed.len()
    }
    pub fn is_empty(&self) -> bool {
        self.proposed.is_empty()
    }
    /// The bag's decisions and settlements within the rewind horizon, in
    /// the order made.
    pub fn decisions(&self) -> &[BagDecision] {
        &self.decided
    }
    /// Allocations not yet settled.
    pub fn open_allocations(&self) -> usize {
        self.allocated.iter().filter(|row| !row.settled).count()
    }
    /// Whether [`settle_bag_operations`] has anything to do.
    pub fn busy(&self) -> bool {
        !self.proposed.is_empty() || !self.allocated.is_empty()
    }
    /// The credits `room` has left at `tick`: its proposals made by then
    /// that were not yet decided by then. Counted from the room's own
    /// history, so a replay of the room meets the balance it met before.
    pub fn credits(&self, room: LiveRoomInstance, tick: u64) -> usize {
        let made_by = |id: &ProposalId| id.written.room == room && id.written.tick <= tick;
        let waiting = self.proposed.iter().filter(|row| made_by(&row.id)).count();
        let deciding = self.decided.iter().filter(|row| !row.settles() && made_by(&row.id) && row.tick > tick).count();
        PROPOSAL_CREDITS_PER_ROOM.saturating_sub(waiting + deciding)
    }
}

/// The room `body` proposes from, when it is in a room that rewinds alone.
pub fn proposing_room(world: &World, body: Entity) -> Option<LiveRoomInstance> {
    match simulation_island(world, body)? {
        SimulationIsland::Room(_, room) => Some(room),
        SimulationIsland::Session(_) => None,
    }
}

/// The rollback authority a request from `body` belongs to: `Ok(None)` for
/// one authority, `Ok(Some(room))` for a room that rewinds alone, and a
/// refusal when independent rooms are on and the request names no body
/// whose room can be told.
fn authority(world: &World, body: Option<Entity>) -> Result<Option<LiveRoomInstance>, &'static str> {
    let independent = world.contains_resource::<SimulationIslands>();
    match body.and_then(|body| simulation_island(world, body)) {
        Some(SimulationIsland::Room(_, room)) => Ok(Some(room)),
        Some(SimulationIsland::Session(_)) => Ok(None),
        None if independent => Err("no_authority"),
        None => Ok(None),
    }
}

/// Admit a conversation's grant from `body`'s seat. An immediate grant is
/// the caller's to apply.
pub fn admit_grant(world: &mut World, body: Option<Entity>, item: Item, count: u32) -> BagAdmission {
    match authority(world, body) {
        Err(why) => BagAdmission::Refused(why),
        Ok(None) => BagAdmission::Immediate,
        Ok(Some(room)) => hold(world, room, BagOperation::Grant { item, count }),
    }
}

/// Admit `body`'s use of one `item`. An immediate use is the caller's to
/// apply.
pub fn admit_use(world: &mut World, body: Entity, item: Item) -> BagAdmission {
    match authority(world, Some(body)) {
        Err(why) => BagAdmission::Refused(why),
        Ok(None) => BagAdmission::Immediate,
        Ok(Some(room)) => match ensure_object_occurrence(world, body) {
            Some(occurrence) => hold(world, room, BagOperation::Use { item, body: occurrence }),
            None => BagAdmission::Refused("no_identity"),
        },
    }
}

/// Admit `body`'s `exchange` (a merchant's deal). An immediate exchange is
/// the caller's to apply, to the bag and the body's wallet together.
pub fn admit_exchange(
    world: &mut World,
    body: Entity,
    exchange: &InventoryExchange,
    retention: crate::pickup::BagChangeRetention,
) -> BagAdmission {
    admit_sale(world, body, exchange, retention, None)
}

/// Submit the additional claim with the exchange. A room rewind takes
/// both back through the same proposal.
pub fn admit_sale(
    world: &mut World,
    body: Entity,
    exchange: &InventoryExchange,
    retention: crate::pickup::BagChangeRetention,
    claim: Option<Arc<dyn ExchangeClaim>>,
) -> BagAdmission {
    match authority(world, Some(body)) {
        Err(why) => BagAdmission::Refused(why),
        Ok(None) => BagAdmission::Immediate,
        Ok(Some(room)) => match ensure_object_occurrence(world, body) {
            Some(occurrence) => {
                propose(world, room, BagOperation::Exchange { exchange: exchange.clone(), body: occurrence, retention }, claim)
            }
            None => BagAdmission::Refused("no_identity"),
        },
    }
}

/// Hold `operation` from `room` on this tick, spending one of its credits.
fn hold(world: &mut World, room: LiveRoomInstance, operation: BagOperation) -> BagAdmission {
    propose(world, room, operation, None)
}

fn propose(world: &mut World, room: LiveRoomInstance, operation: BagOperation, claim: Option<Arc<dyn ExchangeClaim>>) -> BagAdmission {
    let Some(tick) = world.get_resource::<ambition_time::SimTick>().map(|tick| tick.0) else {
        return BagAdmission::Refused("no_tick");
    };
    let mut store = world.get_resource_or_init::<HeldBagOperations>();
    if store.credits(room, tick) == 0 {
        warn!(target: "crate::committed_bag", "bag proposal refused, {room:?} has no credits left: {operation:?}");
        return BagAdmission::Refused("credits_spent");
    }
    let written = RoomWrite { room, tick };
    let order = store.proposed.iter().filter(|row| row.id.written == written).count() as u32;
    store.proposed.push(Proposed { id: ProposalId { written, order }, operation, claim });
    BagAdmission::Held
}

/// Whether one `item` does anything for `body`, by its catalog use: a heal
/// for a body with health, Mana for a body that holds Mana. An item with no
/// use does nothing.
pub fn cell_takes_effect(world: &World, body: Entity, item: Item) -> bool {
    match ambition_items::item_catalog(world).use_effect(item) {
        Some(ambition_items::ItemUse::RestoreHealth(_)) => world.get::<ambition_characters::actor::BodyHealth>(body).is_some(),
        Some(ambition_items::ItemUse::RestoreMana(_)) => world
            .get::<ambition_platformer2d_core::resources::ActorResources>(body)
            .is_some_and(|bank| bank.level_of(&ambition_entity_catalog::mana::MANA).is_some()),
        None => false,
    }
}

/// Apply one `item`'s use to `body`: the heal is a request the heal
/// applier reads later this tick; the Mana is refilled now.
pub fn apply_cell_effect(world: &mut World, body: Entity, item: Item) {
    match ambition_items::item_catalog(world).use_effect(item) {
        Some(ambition_items::ItemUse::RestoreHealth(amount)) => {
            world.write_message(ambition_damage::healing::BodyHealRequested::new(amount, body));
        }
        Some(ambition_items::ItemUse::RestoreMana(amount)) => {
            if let Some(mut bank) = world.get_mut::<ambition_platformer2d_core::resources::ActorResources>(body) {
                if let Some(mana) = bank.level_of_mut(&ambition_entity_catalog::mana::MANA) {
                    mana.refill(amount);
                }
            }
        }
        None => {}
    }
}

/// On a live tick, decide every proposal whose tick is confirmed, then
/// settle every allocation whose cut is confirmed. While a room replays,
/// dispose again of the allocations it was given on the tick now running.
/// (sim)
pub fn settle_bag_operations(world: &mut World) {
    if world.contains_resource::<RoomReplay>() {
        dispose_again(world);
    } else {
        decide_confirmed(world);
        settle_confirmed(world);
    }
}

/// Whether `tick` of `room`'s history can never be replayed: by the room's
/// own history where the host names it (ISL-3b/CW4), so a late guest in
/// another room does not hold this room's proposals back; otherwise by the
/// whole world's boundary.
fn confirmed(world: &World, room: LiveRoomInstance, tick: u64) -> bool {
    RoomWrite { room, tick }.is_confirmed(world)
}

fn decide_confirmed(world: &mut World) {
    let now = world.resource::<ambition_time::SimTick>().0;
    let kept = |tick: u64| tick.saturating_add(ROOM_REWIND_HORIZON_TICKS) >= now;
    let proposed = {
        let mut store = world.resource_mut::<HeldBagOperations>();
        store.allocated.retain(|row| !row.settled || kept(row.delivered.unwrap_or(row.cut)));
        store.decided.retain(|row| kept(row.tick));
        std::mem::take(&mut store.proposed)
    };
    // Each proposal waits for its own room's history. Those ready on one
    // live tick are decided in (tick, room, order); a proposal whose room
    // settles later is decided on a later tick, whatever its own tick.
    let (mut ready, waiting): (Vec<Proposed>, Vec<Proposed>) =
        proposed.into_iter().partition(|row| confirmed(world, row.id.written.room, row.id.written.tick));
    world.resource_mut::<HeldBagOperations>().proposed = waiting;
    ready.sort_by_key(|row| (row.id.written.tick, row.id.written.room.ordinal(), row.id.order));
    for row in ready {
        let outcome = decide(world, now, &row);
        info!(target: "crate::committed_bag", "{:?} from {:?} -> {outcome}", row.operation, row.id);
        world.resource_mut::<HeldBagOperations>().decided.push(BagDecision {
            tick: now,
            id: row.id,
            operation: row.operation,
            outcome,
        });
    }
}

fn decide(world: &mut World, now: u64, row: &Proposed) -> &'static str {
    match &row.operation {
        BagOperation::Grant { item, count } => {
            let before = world.resource::<OwnedItems>().count(*item);
            world.resource_scope(|world, mut bag: Mut<OwnedItems>| {
                bag.grant(ambition_items::item_catalog(world), *item, *count);
            });
            let gained = world.resource::<OwnedItems>().count(*item) - before;
            // Committed: no room rewind takes it back, so it names no room.
            if let Some(mut since) = world.get_resource_mut::<crate::pickup::BagChangesSinceCheckpoint>() {
                since.record(crate::pickup::BagChange {
                    item: Some(*item),
                    gained,
                    gave: 0,
                    payer: None,
                    coins: 0,
                    written: None,
                    retention: crate::pickup::minted_horizon::BagChangeRetention::NarrativeFacts,
                });
            }
            "granted"
        }
        BagOperation::Use { item, body } => {
            // Reserve the row that settles the allocation before debiting.
            if world.resource::<HeldBagOperations>().allocated.len() >= MAX_ALLOCATIONS {
                return "settlement_full";
            }
            if world.resource_mut::<OwnedItems>().take(*item, 1) == 0 {
                return "bag_empty";
            }
            allocate(world, row, now, *body, Allocation::Cell(*item));
            "allocated"
        }
        BagOperation::Exchange { exchange, body, retention } => {
            if world.resource::<HeldBagOperations>().allocated.len() >= MAX_ALLOCATIONS {
                return "settlement_full";
            }
            if let Some(claim) = &row.claim {
                if let Err(why) = claim.check(world) {
                    return why;
                }
            }
            // The bag's side, against the bag as it will be once every open
            // exchange's grants have entered it. The wallet's side is the
            // body's room's, at the cut.
            let bag_side = InventoryExchange { costs: exchange.costs.clone(), grants: exchange.grants.clone(), ..Default::default() };
            let mut ahead = world.resource::<OwnedItems>().clone();
            let catalog = ambition_items::item_catalog(world);
            for open in world.resource::<HeldBagOperations>().allocated.iter().filter(|row| !row.settled) {
                if let Allocation::Exchange { exchange, .. } = &open.allocation {
                    for grant in &exchange.grants {
                        ahead.grant(catalog, grant.item, grant.count);
                    }
                }
            }
            if let Err(refusal) = bag_side.check(catalog, &ahead, None) {
                return refusal.code();
            }
            for cost in &exchange.costs {
                world.resource_mut::<OwnedItems>().take(cost.item, cost.count);
                record_bag_change(world, cost.item, 0, cost.count, retention);
            }
            allocate(world, row, now, *body, Allocation::Exchange { exchange: exchange.clone(), retention: retention.clone() });
            "allocated"
        }
    }
}

/// Keep a committed change of the bag for the checkpoint's record. It is
/// final, so it names no room a rewind could take it back with.
fn record_bag_change(world: &mut World, item: Item, gained: u32, gave: u32, retention: &crate::pickup::BagChangeRetention) {
    if let Some(mut since) = world.get_resource_mut::<crate::pickup::BagChangesSinceCheckpoint>() {
        since.record(crate::pickup::BagChange {
            item: Some(item),
            gained,
            gave,
            payer: None,
            coins: 0,
            written: None,
            retention: retention.clone(),
        });
    }
}

/// Keep what the bag set aside, disposed of in the body's room now.
fn allocate(world: &mut World, row: &Proposed, cut: u64, body: ObjectOccurrence, allocation: Allocation) {
    let mut allocated = Allocated {
        id: row.id, claim: row.claim.clone(), delivered: None, cut, body, allocation,
        disposition: Disposition::Unused, settled: false,
    };
    allocated.disposition = dispose(world, &allocated);
    world.resource_mut::<HeldBagOperations>().allocated.push(allocated);
}

fn buyer(world: &mut World, row: &Allocated) -> Option<Entity> {
    world.query::<(Entity, &ObjectOccurrence, &InRoomInstance)>()
        .iter(world)
        .find(|(_, id, at)| **id == row.body && at.0 == row.id.written.room)
        .map(|(body, ..)| body)
}

fn deliver(world: &mut World, row: &Allocated) {
    if let Some(claim) = &row.claim {
        if let Some(body) = buyer(world, row) {
            claim.deliver(world, body);
        }
    }
}

/// The body's room disposes of one allocation at its cut: a cell's effect,
/// for a body the cell does something for; an exchange's wallet side, for a
/// body that can pay. Otherwise the allocation stays unused. The body is the
/// occurrence that asked, still in the proposing room.
fn dispose(world: &mut World, allocated: &Allocated) -> Disposition {
    let room = allocated.id.written.room;
    let Some(body) = buyer(world, allocated) else { return Disposition::Unused };
    match &allocated.allocation {
        Allocation::Cell(item) if cell_takes_effect(world, body, *item) => {
            apply_cell_effect(world, body, *item);
            Disposition::Used
        }
        Allocation::Exchange { exchange, retention } if settle_wallet(world, body, exchange) => {
            // The coins are the room's act at the cut: a rewind of the room
            // takes this record back, and its replay disposes again.
            let coins = exchange.receive_coins as i32 - exchange.pay_coins as i32;
            let payer = world.get::<ambition_platformer2d_shared_tangle::sim_id::SimId>(body).cloned();
            if let Some(mut since) = world.get_resource_mut::<crate::pickup::BagChangesSinceCheckpoint>() {
                since.record(crate::pickup::BagChange {
                    item: None,
                    gained: 0,
                    gave: 0,
                    payer,
                    coins,
                    written: Some(RoomWrite { room, tick: allocated.cut }),
                    retention: retention.clone(),
                });
            }
            Disposition::Used
        }
        _ => Disposition::Unused,
    }
}

/// The wallet's side of `exchange` on `body`: pay, then receive. False, with
/// the wallet unchanged, when the body has no wallet, cannot pay, or the
/// payout would overflow.
fn settle_wallet(world: &mut World, body: Entity, exchange: &InventoryExchange) -> bool {
    if exchange.pay_coins == 0 && exchange.receive_coins == 0 {
        return true;
    }
    let (Ok(pay), Ok(receive)) = (i32::try_from(exchange.pay_coins), i32::try_from(exchange.receive_coins)) else {
        return false;
    };
    let Some(mut wallet) = world.get_mut::<BodyWallet>(body) else { return false };
    let mut purse = *wallet;
    if !purse.try_spend(pay) || purse.balance.checked_add(receive).is_none() {
        return false;
    }
    purse.add(receive);
    *wallet = purse;
    true
}

/// Settle each open allocation whose cut is confirmed, by the disposition
/// its room recorded: an unused cell goes back to the bag.
fn settle_confirmed(world: &mut World) {
    let now = world.resource::<ambition_time::SimTick>().0;
    let due: Vec<usize> = {
        let store = world.resource::<HeldBagOperations>();
        (0..store.allocated.len())
            .filter(|&at| !store.allocated[at].settled && confirmed(world, store.allocated[at].id.written.room, store.allocated[at].cut))
            .collect()
    };
    for at in due {
        let row = {
            let mut store = world.resource_mut::<HeldBagOperations>();
            store.allocated[at].settled = true;
            store.allocated[at].clone()
        };
        let outcome = match (&row.allocation, row.disposition) {
            (Allocation::Cell(_), Disposition::Used) => "consumed",
            (Allocation::Cell(item), Disposition::Unused) => {
                world.resource_mut::<OwnedItems>().put_back(*item, 1);
                "returned"
            }
            // The decision kept room for these grants against every other
            // open exchange. A gain from another road (a pickup) can still
            // fill a stack first; the bag then holds what fits.
            (Allocation::Exchange { exchange, retention }, Disposition::Used) => {
                for grant in &exchange.grants {
                    world.resource_scope(|world, mut bag: Mut<OwnedItems>| {
                        bag.grant(ambition_items::item_catalog(world), grant.item, grant.count);
                    });
                    record_bag_change(world, grant.item, grant.count, 0, retention);
                }
                "consumed"
            }
            (Allocation::Exchange { exchange, retention }, Disposition::Unused) => {
                for cost in &exchange.costs {
                    world.resource_mut::<OwnedItems>().put_back(cost.item, cost.count);
                    record_bag_change(world, cost.item, cost.count, 0, retention);
                }
                "returned"
            }
        };
        if let Some(claim) = row.claim.as_ref().filter(|_| row.disposition == Disposition::Used) {
            claim.commit(world);
            world.resource_mut::<HeldBagOperations>().allocated[at].delivered = Some(now);
            deliver(world, &row);
        }
        info!(target: "crate::committed_bag", "allocation {:?} -> {outcome}", row.id);
        let operation = row.operation();
        world.resource_mut::<HeldBagOperations>().decided.push(BagDecision { tick: now, id: row.id, operation, outcome });
    }
}

fn dispose_again(world: &mut World) {
    let replay = *world.resource::<RoomReplay>();
    let now = world.resource::<ambition_time::SimTick>().0;
    let due: Vec<usize> = {
        let store = world.resource::<HeldBagOperations>();
        (0..store.allocated.len())
            .filter(|&at| {
                let row = &store.allocated[at];
                ((!row.settled && row.cut == now) || row.delivered == Some(now)) && replay.allows(Some(row.id.written.room))
            })
            .collect()
    };
    for at in due {
        let row = world.resource::<HeldBagOperations>().allocated[at].clone();
        if row.delivered == Some(now) {
            deliver(world, &row);
            continue;
        }
        let disposition = dispose(world, &row);
        world.resource_mut::<HeldBagOperations>().allocated[at].disposition = disposition;
    }
}

/// A rewind of `room` to `saved_at` drops the proposals it made after it.
/// Their credits come back with them; the decided ones were confirmed, so
/// the rewind cannot reach them.
pub fn retract_room(world: &mut World, room: LiveRoomInstance, saved_at: u64) {
    if let Some(mut store) = world.get_resource_mut::<HeldBagOperations>() {
        store.proposed.retain(|row| !row.id.written.retracted_by(room, saved_at));
    }
}

impl HeldBagOperations {
    /// A checkpoint restore put the bag and the purse back to the checkpoint
    /// with the changes that `kept` names. What is still open and is not kept
    /// ends here: its settlement would give the bag an item that the restore
    /// already put back, or the goods of a deal whose coins went back.
    ///
    /// A cell has no record since the checkpoint, so the restored bag always
    /// holds it. A use that no decision took yet took nothing from the bag.
    pub fn after_restore(&mut self, kept: &crate::pickup::minted_horizon::KeptRetentions) {
        self.proposed.retain(|row| match &row.operation {
            BagOperation::Grant { .. } => kept.facts,
            BagOperation::Exchange { retention, .. } => kept.keeps(retention),
            BagOperation::Use { .. } => true,
        });
        for row in self.allocated.iter_mut().filter(|row| !row.settled) {
            row.settled = match &row.allocation {
                Allocation::Cell(_) => true,
                Allocation::Exchange { retention, .. } => !kept.keeps(retention),
            };
        }
    }
}

/// A new session starts with nothing held.
pub fn forget(mut store: ResMut<HeldBagOperations>) {
    *store = HeldBagOperations::default();
}

#[cfg(test)]
mod retirement_tests {
    use super::*;
    use ambition_platformer2d_core::ConfirmedFrameBoundary;
    use ambition_platformer2d_shared_tangle::lifecycle::{RoomInstanceRoot, SessionScopeId, SessionScopedEntity};
    use ambition_platformer2d_shared_tangle::sim_id::SimId;

    const LAB: LiveRoomInstance = LiveRoomInstance::ACTIVATION.next();
    const HUB: LiveRoomInstance = LAB.next();
    /// A later live instance of the lab, minted after the first retired.
    const LAB_AGAIN: LiveRoomInstance = HUB.next();

    /// Two rooms that rewind alone, one Health Cell in the bag, and nothing
    /// confirmed after tick 9.
    fn world() -> World {
        let mut world = World::new();
        world.insert_resource(SimulationIslands);
        world.insert_resource(ambition_time::SimTick(10));
        world.insert_resource(ConfirmedFrameBoundary { current: 10, confirmed: 9, session: 0 });
        world.init_resource::<OwnedItems>();
        // A cell's use is its catalog row's (`use_effect`).
        world.insert_resource(ambition_items::test_item_catalog().clone());
        world.resource_mut::<OwnedItems>().put_back(ambition_items::test_item("healthcell"), 1);
        world.init_resource::<HeldBagOperations>();
        world.init_resource::<bevy::ecs::message::Messages<ambition_damage::healing::BodyHealRequested>>();
        world
    }

    /// The bag a restore put back holds the cell that an open allocation set
    /// aside, so that allocation gives nothing back when it settles.
    #[test]
    fn a_restore_ends_an_open_allocation() {
        let mut world = world();
        let cell = ambition_items::test_item("healthcell");
        let who = body(&mut world, "patient", LAB);
        assert_eq!(admit_use(&mut world, who, cell), BagAdmission::Held);
        // Confirmed: the bag sets the cell aside. Its body is gone by then,
        // so the cell stays unused.
        world.despawn(who);
        world.insert_resource(ambition_time::SimTick(12));
        world.insert_resource(ConfirmedFrameBoundary { current: 12, confirmed: 11, session: 0 });
        settle_bag_operations(&mut world);
        assert_eq!(world.resource::<HeldBagOperations>().open_allocations(), 1, "premise: the cell is set aside");
        assert_eq!(world.resource::<OwnedItems>().count(cell), 0);
        // The restore puts the checkpoint's bag back, the cell in it.
        world.resource_mut::<OwnedItems>().put_back(cell, 1);
        world.resource_mut::<HeldBagOperations>().after_restore(&Default::default());
        world.insert_resource(ambition_time::SimTick(20));
        world.insert_resource(ConfirmedFrameBoundary { current: 20, confirmed: 19, session: 0 });
        settle_bag_operations(&mut world);
        assert_eq!(world.resource::<OwnedItems>().count(cell), 1, "one cell became two");
    }

    /// A body of placement `id` in `room`, with its occurrence (the room's
    /// root is made on first use).
    fn body(world: &mut World, id: &str, room: LiveRoomInstance) -> Entity {
        let rooted = world.query_filtered::<&LiveRoomInstance, With<RoomInstanceRoot>>().iter(world).any(|at| *at == room);
        if !rooted {
            world.spawn((RoomInstanceRoot, room, SessionScopedEntity(SessionScopeId(1))));
        }
        let body = world
            .spawn((
                SimId::placement(id),
                InRoomInstance(room),
                SessionScopedEntity(SessionScopeId(1)),
                ambition_characters::actor::BodyHealth::new(ambition_characters::actor::Health::new(3)),
            ))
            .id();
        ensure_object_occurrence(world, body).expect("the fixture body has an occurrence");
        body
    }

    /// Confirm every tick up to `tick` and let the bag decide and settle.
    fn confirm(world: &mut World, tick: u64) {
        world.resource_mut::<ambition_time::SimTick>().0 = tick;
        *world.resource_mut::<ConfirmedFrameBoundary>() = ConfirmedFrameBoundary { current: tick as i32, confirmed: tick as i32, session: 0 };
        settle_bag_operations(world);
    }

    fn outcomes(world: &World) -> Vec<&'static str> {
        world.resource::<HeldBagOperations>().decisions().iter().map(|row| row.outcome).collect()
    }

    fn heals(world: &World) -> usize {
        world.resource::<bevy::ecs::message::Messages<ambition_damage::healing::BodyHealRequested>>().len()
    }

    /// CW2 retirement: a use whose recipient's room retires before the
    /// decision gives that body nothing, and the cell comes back once. A
    /// later instance of the same room, with a body of the same placement,
    /// is a different address: the old allocation does not reach it. Neither
    /// does a body built again at the same placement in the same room, which
    /// is another occurrence. The control keeps the recipient in its room, and
    /// the cell is used.
    #[test]
    fn a_recipient_whose_room_retires_before_the_cut_gets_nothing_and_the_cell_returns_once() {
        let mut stays = world();
        let bob = body(&mut stays, "bob", LAB);
        assert_eq!(admit_use(&mut stays, bob, ambition_items::test_item("healthcell")), BagAdmission::Held);
        confirm(&mut stays, 12);
        assert_eq!((outcomes(&stays), heals(&stays)), (vec!["allocated", "consumed"], 1), "control: a recipient in its room is healed");

        let mut leaves = world();
        let bob = body(&mut leaves, "bob", LAB);
        assert_eq!(admit_use(&mut leaves, bob, ambition_items::test_item("healthcell")), BagAdmission::Held);
        // The lab retires: Bob is in the hub, and a new lab holds a body of
        // the same placement.
        leaves.entity_mut(bob).insert(InRoomInstance(HUB));
        body(&mut leaves, "bob", LAB_AGAIN);
        confirm(&mut leaves, 12);
        assert_eq!(outcomes(&leaves), vec!["allocated", "returned"]);
        assert_eq!(heals(&leaves), 0, "the cell reached a body at another address");
        assert_eq!(leaves.resource::<OwnedItems>().count(ambition_items::test_item("healthcell")), 1, "the cell did not come back");
        confirm(&mut leaves, 13);
        assert_eq!(leaves.resource::<OwnedItems>().count(ambition_items::test_item("healthcell")), 1, "the cell came back twice");
        assert_eq!(leaves.resource::<HeldBagOperations>().open_allocations(), 0);

        // Bob dies before the cut and his placement is built again in the
        // same room: the same SimId and room, another occurrence.
        let mut rebuilt = world();
        let bob = body(&mut rebuilt, "bob", LAB);
        assert_eq!(admit_use(&mut rebuilt, bob, ambition_items::test_item("healthcell")), BagAdmission::Held);
        rebuilt.despawn(bob);
        body(&mut rebuilt, "bob", LAB);
        confirm(&mut rebuilt, 12);
        assert_eq!(outcomes(&rebuilt), vec!["allocated", "returned"]);
        assert_eq!(heals(&rebuilt), 0, "the cell reached a later occurrence of the same placement");
    }

    /// CW3: a deal from a room that rewinds alone. `buys` pays `price` for
    /// one `item`; a sale gives one `item` for `price`.
    fn deal(item: &str, price: u32, buys: bool) -> InventoryExchange {
        let one = vec![ambition_items::transaction::ItemAmount { item: ambition_items::test_item(item), count: 1 }];
        if buys {
            InventoryExchange { grants: one, pay_coins: price, ..Default::default() }
        } else {
            InventoryExchange { costs: one, receive_coins: price, ..Default::default() }
        }
    }

    fn propose(world: &mut World, body: Entity, exchange: InventoryExchange) {
        let admitted = admit_exchange(world, body, &exchange, crate::pickup::BagChangeRetention::NarrativeFacts);
        assert_eq!(admitted, BagAdmission::Held, "premise: a room that rewinds alone proposes its deal");
    }

    fn balance(world: &World, body: Entity) -> i32 {
        world.get::<BodyWallet>(body).expect("the fixture body has a wallet").balance
    }

    fn count(world: &World, item: &str) -> u32 {
        world.resource::<OwnedItems>().count(ambition_items::test_item(item))
    }

    /// CW3: a purchase changes nothing while it is proposed. At its decision
    /// the body's room pays; the bag receives the item only when the cut is
    /// confirmed, so no room reads a gain a rewind could take back.
    #[test]
    fn a_purchase_pays_at_its_cut_and_the_bag_receives_at_settlement() {
        let mut world = world();
        let bob = body(&mut world, "bob", LAB);
        world.entity_mut(bob).insert(BodyWallet { balance: 30 });
        propose(&mut world, bob, deal("manacell", 10, true));
        settle_bag_operations(&mut world);
        assert_eq!((balance(&world, bob), count(&world, "manacell")), (30, 0), "a proposal changed the wallet or the bag");

        // Decided on tick 12, while tick 12 itself is not yet confirmed.
        world.resource_mut::<ambition_time::SimTick>().0 = 12;
        *world.resource_mut::<ConfirmedFrameBoundary>() = ConfirmedFrameBoundary { current: 12, confirmed: 11, session: 0 };
        settle_bag_operations(&mut world);
        assert_eq!(outcomes(&world), vec!["allocated"]);
        assert_eq!((balance(&world, bob), count(&world, "manacell")), (20, 0), "the room did not pay at the cut, or the bag gained early");

        confirm(&mut world, 13);
        assert_eq!(outcomes(&world), vec!["allocated", "consumed"]);
        assert_eq!((balance(&world, bob), count(&world, "manacell")), (20, 1));
    }

    /// CW3: two rooms sell the bag's one item on one tick. The bag decides in
    /// order: the first sale takes it and its body is paid; the second is
    /// refused by the exchange's own code, and its body is paid nothing.
    #[test]
    fn two_sales_of_one_item_are_decided_once() {
        let mut world = world();
        world.resource_mut::<OwnedItems>().put_back(ambition_items::test_item("manacell"), 1);
        let bob = body(&mut world, "bob", LAB);
        let alice = body(&mut world, "alice", HUB);
        for body in [bob, alice] {
            world.entity_mut(body).insert(BodyWallet { balance: 0 });
            propose(&mut world, body, deal("manacell", 4, false));
        }
        confirm(&mut world, 12);
        assert_eq!(outcomes(&world), vec!["allocated", "insufficient_items", "consumed"]);
        assert_eq!((balance(&world, bob), balance(&world, alice), count(&world, "manacell")), (4, 0, 0));
    }

    /// CW3: a purchase whose body can no longer pay at the cut is unused.
    /// Nothing enters the bag and the wallet keeps what it holds.
    #[test]
    fn a_purchase_the_wallet_cannot_pay_at_the_cut_is_returned() {
        let mut world = world();
        let bob = body(&mut world, "bob", LAB);
        world.entity_mut(bob).insert(BodyWallet { balance: 30 });
        propose(&mut world, bob, deal("manacell", 10, true));
        world.get_mut::<BodyWallet>(bob).unwrap().balance = 5;
        confirm(&mut world, 12);
        assert_eq!(outcomes(&world), vec!["allocated", "returned"]);
        assert_eq!((balance(&world, bob), count(&world, "manacell")), (5, 0));
    }

    /// CW3: the bag keeps room for every open exchange's grants. The Portal
    /// Gun stacks to one, so a second purchase decided before the first
    /// settles is refused, though the bag is still empty.
    #[test]
    fn an_open_purchase_keeps_its_room_in_the_stack() {
        let mut world = world();
        let bob = body(&mut world, "bob", LAB);
        let alice = body(&mut world, "alice", HUB);
        for body in [bob, alice] {
            world.entity_mut(body).insert(BodyWallet { balance: 30 });
            propose(&mut world, body, deal("portalgun", 10, true));
        }
        world.resource_mut::<ambition_time::SimTick>().0 = 12;
        *world.resource_mut::<ConfirmedFrameBoundary>() = ConfirmedFrameBoundary { current: 12, confirmed: 11, session: 0 };
        settle_bag_operations(&mut world);
        assert_eq!(outcomes(&world), vec!["allocated", "stack_full"]);
        confirm(&mut world, 13);
        assert_eq!((balance(&world, bob), balance(&world, alice), count(&world, "portalgun")), (20, 30, 1));
    }

    /// CW2: a decision row retires after the rewind horizon, and no tick a
    /// room can still replay counted it: a replay that crosses the original
    /// acknowledgement cut meets the same credits as before the row retired,
    /// neither early nor twice.
    #[test]
    fn a_retired_decision_changes_no_credit_a_replay_can_meet() {
        let mut world = world();
        let alice = body(&mut world, "alice", HUB);
        assert_eq!(admit_grant(&mut world, Some(alice), ambition_items::test_item("healthcell"), 1), BagAdmission::Held);
        confirm(&mut world, 12);
        let full = PROPOSAL_CREDITS_PER_ROOM;
        let credits = |world: &World, tick| world.resource::<HeldBagOperations>().credits(HUB, tick);
        assert_eq!((credits(&world, 11), credits(&world, 12)), (full - 1, full), "the decision at 12 returns the credit");
        let last_kept = 12 + ROOM_REWIND_HORIZON_TICKS;
        confirm(&mut world, last_kept);
        assert_eq!(outcomes(&world).len(), 1, "premise: the decision is still kept");
        let reachable = |now: u64| now - ROOM_REWIND_HORIZON_TICKS..=now;
        let before: Vec<usize> = reachable(last_kept + 1).map(|tick| credits(&world, tick)).collect();
        confirm(&mut world, last_kept + 1);
        assert!(outcomes(&world).is_empty(), "premise: the decision row retired");
        let after: Vec<usize> = reachable(last_kept + 1).map(|tick| credits(&world, tick)).collect();
        assert_eq!(before, after, "a retired decision changed a credit a replay can meet");
        assert!(after.iter().all(|left| *left == full));
    }

    /// CW2 retirement: a proposal whose source room retires before its tick
    /// is confirmed is still decided at its cut. The retired room can rewind
    /// no more, so what it proposed is final; the record is not dropped, and
    /// nothing is decided before the cut.
    #[test]
    fn a_proposal_whose_source_room_retires_is_decided_at_its_cut() {
        let mut world = world();
        let alice = body(&mut world, "alice", HUB);
        assert_eq!(admit_grant(&mut world, Some(alice), ambition_items::test_item("healthcell"), 1), BagAdmission::Held);
        world.despawn(alice);
        settle_bag_operations(&mut world);
        assert!(outcomes(&world).is_empty(), "a proposal was decided before its tick was confirmed");
        assert_eq!(world.resource::<HeldBagOperations>().len(), 1, "the retired room's proposal was dropped");
        confirm(&mut world, 12);
        assert_eq!(outcomes(&world), vec!["granted"]);
    }
}
