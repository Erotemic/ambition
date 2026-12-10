//! An errand: a goal given to a body from outside (NAVIGATION, slice 1).
//!
//! A body that carries an [`Errand`] goes to fetch one item, named by its
//! stable identity. The navigation advisor looks at the item for the body
//! (`ErrandSight`, in the body's `NavAdvice`), a navigating brain goes to the
//! place, and [`settle_errands`] ends the errand: the body takes the item when
//! it touches it, by the one take of a ground item, or the errand is refused
//! with its reason.
//!
//! The take is not an Attack press. A brain that attacks near an item does not
//! take it; a body takes an item only because its errand asks for that item.
//!
//! A caller that asked for a result (a script's `actor.fetch` with an action
//! reply) gets the errand's own end: `applied` (`item_fetched`) when the body
//! holds the item, `failed` with the refusal's code otherwise, and `canceled`
//! (`errand_replaced`) when another direction of the body replaces the errand.
//!
//! Rollback state: what the body is doing, and how its errand ended, are facts
//! that a rewind restores.

use ambition_platformer2d_core as ae;
use ae::navigation::ErrandSight;
use ae::AabbExt;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::{Commands, Component, Entity, Query, Res};

use super::navigation::NavigationAdvice;

/// Fetch the item `fetch`. Given from outside: by a test, a script or a
/// policy above the brain.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Errand {
    pub fetch: SimId,
    pub outcome: ErrandOutcome,
    /// The caller's action ticket, settled when the errand ends.
    pub reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>,
}

impl Errand {
    pub fn fetch(item: SimId) -> Self {
        Self { fetch: item, outcome: ErrandOutcome::Pending, reply: None }
    }

    /// This errand, answering `reply` when it ends.
    pub fn answering(mut self, reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>) -> Self {
        self.reply = reply;
        self
    }

    /// One number for the errand, for the rollback probe: a restore that
    /// brought back another errand, or another outcome, is a mismatch.
    pub fn probe(&self) -> u64 {
        let named = ae::snapshot::checksum_bytes(self.fetch.as_str().as_bytes());
        let outcome = match self.outcome {
            ErrandOutcome::Pending => 0,
            ErrandOutcome::Done => 1,
            ErrandOutcome::Refused(ErrandRefusal::NoRoute) => 2,
            ErrandOutcome::Refused(ErrandRefusal::Gone) => 3,
            ErrandOutcome::Refused(ErrandRefusal::HandFull) => 4,
            ErrandOutcome::Refused(ErrandRefusal::ExecutionFailed) => 5,
            ErrandOutcome::Refused(ErrandRefusal::CannotLeaveWhole) => 6,
            ErrandOutcome::Refused(ErrandRefusal::NoRoomToArrive) => 7,
        };
        ae::navigation::mix(named ^ outcome)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrandOutcome {
    Pending,
    /// The body holds the item.
    Done,
    Refused(ErrandRefusal),
}

impl ErrandRefusal {
    /// The code a caller's action result carries.
    pub fn code(self) -> &'static str {
        match self {
            Self::NoRoute => "no_route",
            Self::ExecutionFailed => "execution_failed",
            Self::Gone => "item_gone",
            Self::HandFull => "hand_full",
            Self::CannotLeaveWhole => "cannot_leave_whole",
            Self::NoRoomToArrive => "no_room_to_arrive",
        }
    }
}

/// Settle the caller's ticket of an errand that just ended. Queued as a
/// command: the end is decided in a system that does not hold the world.
fn answer(commands: &mut Commands, errand: &mut Errand) {
    let Some(reply) = errand.reply.take() else { return };
    use ambition_extension_sdk::action::ActionStage;
    let (stage, code) = match errand.outcome {
        ErrandOutcome::Pending => return,
        ErrandOutcome::Done => (ActionStage::Applied, "item_fetched"),
        ErrandOutcome::Refused(why) => (ActionStage::Failed, why.code()),
    };
    commands.queue(move |world: &mut bevy::prelude::World| {
        ambition_platformer2d_shared_tangle::action_results::publish_action_result(
            world, Some(&reply), stage, true, code, "", Vec::new());
    });
}

/// Cancel the caller's ticket of `body`'s errand, which another direction is
/// about to replace.
pub(crate) fn cancel_replaced(world: &mut bevy::prelude::World, body: Entity) {
    let Some(reply) = world.get_mut::<Errand>(body).and_then(|mut errand| errand.reply.take()) else { return };
    ambition_platformer2d_shared_tangle::action_results::publish_action_result(world, Some(&reply),
        ambition_extension_sdk::action::ActionStage::Canceled, true, "errand_replaced", "", Vec::new());
}

/// Why an errand ended without the item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrandRefusal {
    /// The item lies where the body cannot get to it: in the body's room over
    /// no surface the body reaches with its own movement, or in a room no
    /// route of rooms leads into (another live instance of the body's own
    /// room, or past a room that is live twice), or in two other rooms at
    /// once, so the errand names neither.
    NoRoute,
    /// The actor could not complete the route after its permitted retries.
    ExecutionFailed,
    /// The item lies nowhere the body could go for it: another body holds it,
    /// or no live room and no ledger row has it.
    Gone,
    /// The body holds something already. A body holds one thing.
    HandFull,
    /// The way to the item leads through a room nobody holds, and something
    /// goes with the body that building that room again would not put back:
    /// an item in its hand, a mount it rides, its limbs. The body stays,
    /// whole (XR3).
    CannotLeaveWhole,
    /// The body does not fit where the door puts it in the room it leads to
    /// (XR2). It stays, whole, rather than arrive inside a wall.
    NoRoomToArrive,
}

/// Where the errand item of a body lies, as the advisor sees it: in the body's
/// live room, in the world, and named by the errand. `None`: not there.
pub(crate) fn errand_item_at<'a>(
    errand: &Errand,
    body_room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    rooms: &ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    items: impl IntoIterator<Item = (Entity, &'a SimId, &'a ae::BodyKinematics, &'a ambition_held_items::ItemCustody)>,
) -> Option<ae::Vec2> {
    items
        .into_iter()
        .find(|(item, id, _, custody)| **id == errand.fetch && custody.in_world() && rooms.of(*item) == body_room)
        .map(|(_, _, ground, _)| ground.pos)
}

/// The first crossing of the route from the live room `body_room` to the
/// errand's item in another room: the zone of `body_room` it starts at, the
/// room that zone leads into, and where a body comes out there.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ErrandCrossing {
    pub zone: ae::Aabb,
    pub zone_id: String,
    pub into: CrossInto,
    pub into_id: String,
    pub arrival: ae::Vec2,
}

/// The room a crossing leads into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CrossInto {
    /// A live room: the body goes into it.
    Live(ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance),
    /// A room that is not live: the body leaves through the ledger, and the
    /// room builds it when it is live again.
    Dormant,
}

/// [`ErrandCrossing`] for `errand`. The item lies in another live room, or,
/// for a body that `may_leave` the live rooms (one with durable whereabouts),
/// in a room that is not live, where the ledger puts it.
///
/// ⛔ THE ITEM'S LIVE ROOM, NOT ITS DEFINITION. A definition can be live
/// twice, and the item lies in one of the two. The last hop enters the item's
/// own live room. A route through a definition that is live twice is
/// refused: no rule says which of the two its door leads into, and the
/// least instance is not an answer.
///
/// `Err(Gone)` when the item lies nowhere the body could go for it.
/// `Err(NoRoute)` when it lies in a live room no route of live rooms leads
/// into: another live instance of the body's own room, a room past one that
/// is not live (a body that no slot drives does not open a room, and it
/// leaves the live rooms only for its item), or past one that is live twice;
/// and when items of its identity lie in two other live rooms (two live
/// instances of the room that authors it): the errand names neither.
pub(crate) fn errand_crossing<'a>(
    errand: &Errand,
    body_room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    may_leave: bool,
    specs: &ambition_platformer2d_world::rooms::LiveRoomSpecs,
    ledger: Option<&ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>,
    items: impl IntoIterator<Item = (Entity, &'a SimId, &'a ambition_held_items::ItemCustody)>,
) -> Result<ErrandCrossing, ErrandRefusal> {
    use ErrandRefusal::{Gone, NoRoute};
    let rooms = specs.rooms();
    // The live rooms of a definition.
    let live_of = |index: usize| -> Vec<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance> {
        specs
            .live_rooms()
            .filter(|(_, definition)| definition.catalog_index() == Some(index))
            .map(|(live, _)| live)
            .collect()
    };
    let from = specs.definition_in(body_room).ok_or(Gone)?;
    // Every item of the errand's identity lying in the world, by room. An
    // authored placement lies once in each live instance of its room.
    let lying: Vec<Option<_>> = items
        .into_iter()
        .filter(|(_, id, custody)| **id == errand.fetch && custody.in_world())
        .map(|(item, ..)| specs.live().of(item))
        .collect();
    // One in the body's own room is the errand's there, not a crossing's.
    if lying.contains(&Some(body_room)) {
        return Err(Gone);
    }
    // The definition the item lies in, and its live room when it is live.
    let (to, item_room) = match lying.as_slice() {
        // Not lying in a live room: where the ledger puts it, when that room
        // is not live.
        [] => {
            if !may_leave {
                return Err(Gone);
            }
            let ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts::Placed { room, .. } =
                ledger.ok_or(Gone)?.whereabouts(&errand.fetch).ok_or(Gone)?
            else {
                return Err(Gone);
            };
            let to = rooms.definition_by_id(room).ok_or(Gone)?;
            if to.catalog_index().is_some_and(|index| !live_of(index).is_empty()) {
                return Err(Gone);
            }
            (to, None)
        }
        [item_room] => {
            let item_room = item_room.ok_or(Gone)?;
            (specs.definition_in(item_room).ok_or(Gone)?.clone(), Some(item_room))
        }
        // Lying in two other rooms: no rule says which one the errand
        // names, and the first one found is not an answer.
        _ => return Err(NoRoute),
    };
    // Another live instance of the body's own room: no door leads there.
    if to == *from {
        return Err(NoRoute);
    }
    // A route over the authored catalog: a room no catalog lists has none.
    let route = rooms
        .route(from.catalog_index().ok_or(NoRoute)?, to.catalog_index().ok_or(NoRoute)?)
        .ok_or(NoRoute)?;
    // The live room the hop into `index` enters, or `None` for a room that
    // is not live. The last hop of a route to a live item enters the item's
    // room; any other hop enters the definition's one live room.
    let enters = |index: usize, last: bool| -> Result<Option<_>, ErrandRefusal> {
        if last && item_room.is_some() {
            return Ok(item_room);
        }
        match live_of(index).as_slice() {
            [] => Ok(None),
            [one] => Ok(Some(*one)),
            _ => Err(NoRoute),
        }
    };
    for (n, hop) in route.iter().enumerate() {
        let entered = enters(hop.to, n + 1 == route.len())?;
        if item_room.is_some() && entered.is_none() {
            return Err(NoRoute);
        }
    }
    let first = route.first().ok_or(NoRoute)?;
    let zone = rooms.spec(from).loading_zones.iter().find(|zone| zone.id == first.zone).ok_or(NoRoute)?;
    let transition = rooms.transition_through(from, &first.zone).ok_or(NoRoute)?;
    Ok(ErrandCrossing {
        zone: zone.aabb,
        zone_id: zone.id.clone(),
        into: enters(first.to, route.len() == 1)?.map_or(CrossInto::Dormant, CrossInto::Live),
        into_id: rooms.rooms[first.to].id.clone(),
        arrival: transition.arrival,
    })
}

/// A body on an errand that stands in the zone where its route to the item
/// starts goes into the next live room: what it carries goes with it
/// (`custody_closure`), its room stamp names that room, and it comes out at
/// the zone's arrival. The road of a second seat's return
/// (`return_a_fallen_participant`), not a player's crossing:
/// both rooms are live, so no room is built or retired, and a body no slot
/// drives has no participant to keep a room for.
///
/// A body that keeps durable whereabouts gets its `Placed` row in the room it
/// went into, so the room that authored it does not author it again while it
/// lives there. The advisor sees the item in the new room on the next tick.
///
/// Into a room that is not live, a body with durable whereabouts leaves
/// through the ledger: its `Placed` row names that room at the arrival, and
/// it is despawned. The room builds it there when it is live again (the
/// outlook reinstates it), and the errand ends with the body. A body that
/// holds or wears something does not leave: what it carries has no road to a
/// room that is not live. Its errand ends refused
/// ([`ErrandRefusal::CannotLeaveWhole`]) and the body stays, whole.
///
/// ⛔ A gate portal that is shut for the player is shut for the errand too
/// (`GatePortalRegistry::lets_through`): the body waits in the zone until the
/// portal is `On`.
#[allow(clippy::type_complexity)]
pub fn cross_on_errands(
    mut commands: Commands,
    advice: Res<NavigationAdvice>,
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    items: Query<(
        Entity,
        &SimId,
        &ambition_held_items::ItemCustody,
    )>,
    cohort: super::crossing::CrossingCohort,
    mut bodies: Query<(
        Entity,
        &mut Errand,
        &SimId,
        &ambition_combat::actor_tuning::ActorConfig,
        Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
        ae::BodyClusterQueryData,
        &mut ae::movement::MotionModel,
        Option<&super::crossing::DepartureDecided>,
    )>,
    mut occurrences: Option<bevy::prelude::ResMut<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
    // When a crossing under a room-rewinding host may be made (XR4). A
    // replay hides the other rooms, so a destination would read as dormant:
    // a replay only decides (again) and the crossing waits for a live tick.
    replay: Option<bevy::prelude::Res<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>>,
    (tick, boundary): (Res<ambition_time::SimTick>, Option<Res<ae::ConfirmedFrameBoundary>>),
    admission: ambition_platformer2d_world::rooms::CrossingAdmission,
    // The rooms each crossing touched, for a host that rewinds rooms alone.
    mut cuts: Option<bevy::prelude::ResMut<ambition_platformer2d_shared_tangle::lifecycle::DirectCrossingCuts>>,
    // The destination's walls as this body meets them, for its arrival.
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    seats: super::crossing::SeatReads<bevy::prelude::Without<Errand>>,
) {
    let Some(specs) = specs else {
        return;
    };
    let mut edges: Option<Vec<(Entity, Entity)>> = None;
    for (body, mut errand, sim_id, config, origin, mut cluster, mut model, decided) in &mut bodies {
        if errand.outcome != ErrandOutcome::Pending || !matches!(advice.of(body).errand, ErrandSight::Door(_)) {
            super::crossing::forget_departure(&mut commands, body, decided);
            continue;
        }
        let Some(body_room) = specs.live().of(body) else {
            continue;
        };
        let durable = ambition_platformer2d_construction::whereabouts::keeps_durable_whereabouts(&specs, config, origin);
        let Ok(crossing) =
            errand_crossing(&errand, body_room, durable, &specs, occurrences.as_deref(), items.iter())
        else {
            continue;
        };
        // The reach of the body is its collision box, as for a take.
        if !cluster.kinematics.aabb().strict_intersects(crossing.zone) {
            super::crossing::forget_departure(&mut commands, body, decided);
            continue;
        }
        if !admission.lets_through(&crossing.zone_id) {
            super::crossing::forget_departure(&mut commands, body, decided);
            continue;
        }
        // Under a host that rewinds rooms alone, made only once the tick that
        // decided it, for this destination, is confirmed (XR4).
        let destination = match crossing.into {
            CrossInto::Live(into) => super::crossing::CrossingDestination::Live(into),
            CrossInto::Dormant => super::crossing::CrossingDestination::Dormant(crossing.into_id.clone()),
        };
        if !super::crossing::departure_due(
            &mut commands,
            body,
            decided,
            &crossing.zone_id,
            &destination,
            tick.0,
            boundary.as_deref(),
            cuts.is_some(),
        ) || replay.is_some()
        {
            continue;
        }
        super::crossing::forget_departure(&mut commands, body, decided);
        let edges = edges.get_or_insert_with(|| cohort.edges());
        let moving = ambition_platformer2d_shared_tangle::lifecycle::custody_closure([body], edges);
        let into = match crossing.into {
            CrossInto::Live(into) => into,
            CrossInto::Dormant => {
                let Some(occurrences) = occurrences.as_deref_mut() else {
                    continue;
                };
                // The held item is not an edge of `moving` (XR1): asked apart,
                // and put down at the arrival when it can be remembered there.
                let held = cohort.held_by(&moving);
                if moving.len() != 1 || !super::crossing::held_items_can_be_placed(&held, Some(occurrences)) {
                    errand.outcome = ErrandOutcome::Refused(ErrandRefusal::CannotLeaveWhole);
                    continue;
                }
                let rooms = specs.rooms();
                let into = rooms.definition_by_id(&crossing.into_id);
                let authored = into.as_ref().map(|definition| &definition.spec().world);
                let size = cluster.kinematics.size();
                let Some(feet) =
                    super::crossing::admit_dormant_arrival(&collision, authored, body, size, crossing.arrival)
                else {
                    errand.outcome = ErrandOutcome::Refused(ErrandRefusal::NoRoomToArrive);
                    continue;
                };
                occurrences.note_origin_of(sim_id, origin);
                if occurrences.admit_crossing(sim_id.clone(), &crossing.into_id, feet) {
                    let centre = ae::Vec2::new(feet.x, feet.y - size.y * 0.5);
                    super::crossing::place_held_items_in_dormant(&mut commands, &held, &crossing.into_id, centre, occurrences);
                    commands.entity(body).despawn();
                    if let Some(cuts) = cuts.as_deref_mut() {
                        cuts.0.insert(body_room);
                    }
                }
                continue;
            }
        };
        // The crossing arrives only where it fits whole (XR2).
        let authored = specs.definition_in(into).map(|definition| &specs.rooms().spec(definition).world);
        let admitted = super::crossing::admit_crossing_arrival(
            &cohort,
            &seats,
            &collision,
            into,
            authored,
            body,
            &cluster.kinematics,
            crossing.arrival,
            &moving,
        );
        let Some(arrival) = admitted else {
            errand.outcome = ErrandOutcome::Refused(ErrandRefusal::NoRoomToArrive);
            continue;
        };
        for member in &moving {
            commands
                .entity(*member)
                .insert(ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance(into));
        }
        let held = cohort.held_by(&moving);
        super::crossing::carry_held_items(&mut commands, &held, into, &crossing.into_id, arrival, occurrences.as_deref_mut());
        if let Some(cuts) = cuts.as_deref_mut() {
            cuts.0.extend([body_room, into]);
        }
        let moved_by = arrival - cluster.kinematics.pos;
        let mut clusters = cluster.as_clusters_mut();
        ae::movement::transit_body(&mut model, &mut clusters, arrival, ae::movement::TransitVelocity::Zero);
        super::crossing::settle_crossing(&mut commands, body, Some(moved_by), &moving);
        if let Some(occurrences) = occurrences.as_deref_mut() {
            if durable {
                let feet = ae::Vec2::new(arrival.x, arrival.y + clusters.kinematics.size().y * 0.5);
                occurrences.note_origin_of(sim_id, origin);
                let admitted = occurrences.admit_crossing(sim_id.clone(), &crossing.into_id, feet);
                // A body that walks is in no custody, and a body with a
                // terminal row is not alive to walk.
                debug_assert!(admitted, "the ledger refused the crossing of {sim_id:?}");
            }
        }
    }
}

/// End each pending errand that can end this tick. Runs after the press
/// pickup, so a body that took an item by a press this tick has a full hand.
pub fn settle_errands(
    mut commands: Commands,
    advice: Res<NavigationAdvice>,
    mut bodies: Query<(
        Entity,
        &mut Errand,
        &ae::BodyKinematics,
        ambition_combat::hand::RepertoireQuery,
    )>,
    mut grounds: Query<(
        Entity,
        &SimId,
        &ambition_held_items::GroundItem,
        &ae::BodyKinematics,
        &mut ambition_held_items::ItemCustody,
    )>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    for (body, mut errand, kinematics, mut repertoire) in &mut bodies {
        if errand.outcome != ErrandOutcome::Pending {
            continue;
        }
        match advice.of(body).errand {
            ErrandSight::NoRoute => {
                errand.outcome = ErrandOutcome::Refused(ErrandRefusal::NoRoute);
                answer(&mut commands, &mut errand);
                continue;
            }
            ErrandSight::ExecutionFailed => {
                errand.outcome = ErrandOutcome::Refused(ErrandRefusal::ExecutionFailed);
                answer(&mut commands, &mut errand);
                continue;
            }
            ErrandSight::Gone => {
                errand.outcome = ErrandOutcome::Refused(ErrandRefusal::Gone);
                answer(&mut commands, &mut errand);
                continue;
            }
            ErrandSight::NoRequest | ErrandSight::Waiting(_) => continue,
            // On the way to the zone that leads to the item.
            ErrandSight::Door(_) => continue,
            ErrandSight::At(_) => {}
        }
        if repertoire.held.is_some() {
            errand.outcome = ErrandOutcome::Refused(ErrandRefusal::HandFull);
            answer(&mut commands, &mut errand);
            continue;
        }
        // The reach of the body is its collision box, as for a press.
        let reach = kinematics.aabb();
        for (item, id, ground, item_body, mut custody) in &mut grounds {
            if *id != errand.fetch || !custody.in_world() || rooms.of(item) != rooms.of(body) {
                continue;
            }
            if reach.strict_intersects(item_body.aabb()) {
                ambition_held_items::take_ground_item(
                    &mut commands,
                    body,
                    &mut repertoire,
                    item,
                    ground,
                    item_body,
                    &mut custody,
                    kinematics,
                );
                errand.outcome = ErrandOutcome::Done;
                answer(&mut commands, &mut errand);
            }
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_held_items::{GroundItem, ItemCustody};
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
    use ambition_platformer2d_world::rooms::{
        LiveRoomSpecs, LoadingZone, LoadingZoneActivation, RoomLink, RoomSet, RoomSpec,
    };
    use bevy::ecs::system::RunSystemOnce;
    use bevy::prelude::World;

    const BLINK: &str = "ground_blink";

    fn room(id: &str, doors: &[&str]) -> RoomSpec {
        let mut spec = RoomSpec::new(id, ae::World::new(id, ae::Vec2::new(640.0, 480.0), ae::Vec2::ZERO, Vec::new()));
        spec.loading_zones = doors
            .iter()
            .map(|door| LoadingZone {
                id: door.to_string(),
                name: door.to_string(),
                activation: LoadingZoneActivation::Door,
                aabb: ae::Aabb::new(ae::Vec2::new(600.0, 400.0), ae::Vec2::new(16.0, 32.0)),
                presentation: Default::default(),
            })
            .collect();
        spec
    }

    /// A live room of `id`'s definition, the next instance after `after`.
    fn another_live_room(world: &mut World, id: &str, after: LiveRoomInstance) -> LiveRoomInstance {
        let definition = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<RoomSet>(world)
            .expect("a room set")
            .definition_by_id(id)
            .expect("the room is in the set");
        let live = after.next();
        world.spawn((RoomInstanceRoot, live, definition));
        live
    }

    /// The Blink, lying in the live room `room`.
    fn the_blink_in(world: &mut World, room: LiveRoomInstance) {
        world.spawn((
            SimId::placement(BLINK),
            GroundItem::at_rest(
                ambition_characters::brain::HeldItemSpec {
                    id: "apple".into(),
                    melee: None,
                    ranged: None,
                    use_behavior: Default::default(),
                },
                ae::Vec2::new(100.0, 100.0),
                ae::Vec2::new(8.0, 8.0),
            ),
            ItemCustody::InWorld,
            InRoomInstance(room),
        ));
    }

    /// The first crossing of an errand for the Blink, for a body in `body_room`.
    fn crossing(world: &mut World, body_room: LiveRoomInstance) -> Result<ErrandCrossing, ErrandRefusal> {
        let errand = Errand::fetch(SimId::placement(BLINK));
        world
            .run_system_once(
                move |specs: LiveRoomSpecs, items: Query<(Entity, &SimId, &ItemCustody), bevy::prelude::With<GroundItem>>| {
                    errand_crossing(&errand, body_room, false, &specs, None, items.iter())
                },
            )
            .expect("the crossing is asked")
    }

    /// An item in another live instance of the body's own room is there, and no
    /// door leads to it: the errand has no route, and the item is not gone.
    #[test]
    fn an_item_in_another_instance_of_the_bodys_room_has_no_route_and_is_not_gone() {
        let mut world = World::new();
        ambition_platformer2d_world::rooms::insert_room_set(
            &mut world,
            RoomSet::from_parts_or_panic("hub", vec![room("hub", &[])], Vec::new()),
        );
        let hub = LiveRoomInstance::ACTIVATION;
        let second = another_live_room(&mut world, "hub", hub);
        the_blink_in(&mut world, second);
        assert_eq!(
            crossing(&mut world, hub),
            Err(ErrandRefusal::NoRoute),
            "the Blink lies in the hub's second instance"
        );
    }

    /// ⭐ THE BODY GOES INTO THE LIVE ROOM ITS ITEM LIES IN. The cellar is live
    /// twice, and the Blink lies in the second: the door leads into that one,
    /// not into the first of its kind. A route that chose the least instance of
    /// the definition went into a room the Blink was not in.
    #[test]
    fn the_crossing_goes_into_the_live_room_the_item_lies_in() {
        let mut world = World::new();
        ambition_platformer2d_world::rooms::insert_room_set(
            &mut world,
            RoomSet::from_parts_or_panic(
                "hub",
                vec![room("hub", &["door"]), room("cellar", &["door"])],
                vec![RoomLink {
                    from_room: "hub".into(),
                    from_zone: "door".into(),
                    to_room: "cellar".into(),
                    to_zone: "door".into(),
                    bidirectional: true,
                }],
            ),
        );
        let hub = LiveRoomInstance::ACTIVATION;
        let first = another_live_room(&mut world, "cellar", hub);
        let second = another_live_room(&mut world, "cellar", first);
        the_blink_in(&mut world, second);
        let crossing = crossing(&mut world, hub).expect("a door leads to the Blink's room");
        assert_eq!(
            (crossing.zone_id.as_str(), crossing.into),
            ("door", CrossInto::Live(second)),
            "the room the crossing goes into (the first cellar is {first:?})"
        );
    }
}
