//! Recurring group commitments. Each member travels on its own journey.

use std::collections::BTreeMap;

use ambition_characters::{actor::BodyHealth, control::brain_binding::BrainBinding};
use ambition_persistence::save_data::{DurableSection, SectionRead};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::{
    authored_logic::{
        AuthoredArg, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec,
        PublishCondition, WhyNot,
    },
    lifecycle::{
        live_room_of, session_world_component, AuthoredOccurrences, LiveBodyId, LiveRoomInstance,
    },
    sim_id::SimId,
};
use ambition_platformer2d_world::rooms::{live_room_spec_of, RoomSet};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{
    direction::{direct_journey, Fighting, Posed},
    errand::Errand,
    journey::{
        canonical_occurrence, place_feet, send_unseen_on, whereabouts_of, Journey, Journeys,
        Whereabouts,
    },
    life::{LifeBook, LifeLedger},
    visit::{Visit, VisitOwner},
};

#[derive(Clone, Debug)]
pub struct Expedition {
    pub every_days: u32,
    pub hours: (u8, u8),
    pub rendezvous: String,
    pub brain: String,
    pub members: BTreeMap<String, (String, String)>,
    pub leg_minutes: u16,
    pub site_minutes: u16,
    pub site_rows: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Phase {
    Outbound,
    AtSite,
    Returning,
    Returned,
    TurnedBack,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Member {
    resident: String,
    occurrence: String,
    site: String,
    home: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Commitment {
    day: u32,
    phase: Phase,
    deadline: u64,
    surveyed: bool,
    brain: String,
    party: Vec<Member>,
}

impl ambition_persistence::durable_section::CanonicalEncoding for Phase {}
ambition_persistence::canonical_encoding!(Member {
    resident,
    occurrence,
    site,
    home
});
ambition_persistence::canonical_encoding!(Commitment {
    day,
    phase,
    deadline,
    surveyed,
    brain,
    party
});

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ExpeditionLog(BTreeMap<String, Commitment>);

impl Commitment {
    fn active(&self) -> bool {
        matches!(
            self.phase,
            Phase::Outbound | Phase::AtSite | Phase::Returning
        )
    }
}

impl ExpeditionLog {
    pub(crate) fn has_active(&self) -> bool {
        self.0.values().any(Commitment::active)
    }

    pub(crate) fn commits(&self, resident: &str) -> bool {
        self.0.values().any(|trip| {
            trip.active() && trip.party.iter().any(|member| member.resident == resident)
        })
    }

    pub(crate) fn site_pose<'a>(
        &self,
        book: &'a LifeBook,
        id: &SimId,
        resident: &str,
        clock: &ambition_time::DayClock,
        cycle: &ambition_time::DayCycle,
    ) -> Option<(&'a str, f32)> {
        self.0.iter().find_map(|(name, trip)| {
            let spec = book.expeditions.get(name)?;
            if trip.phase != Phase::AtSite || !trip.party.iter().any(|member| member.occurrence == id.as_str()) {
                return None;
            }
            let row = spec.site_rows.get(resident)?;
            let start = trip.deadline.saturating_sub(u64::from(spec.site_minutes));
            let now = f64::from(clock.day) * 1440.0 + f64::from(clock.hour(cycle)) * 60.0;
            let elapsed = (now - start as f64).max(0.0) as f32 * cycle.day_length_s / 1440.0;
            Some((row.as_str(), elapsed))
        })
    }
}

pub(crate) struct ExpeditionsSection;

impl DurableSection for ExpeditionsSection {
    const KEY: &'static str = "actor.expeditions";
    type Value = BTreeMap<String, Commitment>;
}

pub(crate) fn mirror(
    In(saved): In<Option<BTreeMap<String, Commitment>>>,
    ledger: Res<LifeLedger>,
) -> Option<BTreeMap<String, Commitment>> {
    let log = &ledger.expeditions.0;
    (ledger.is_changed() && saved.as_ref() != Some(log) && (saved.is_some() || !log.is_empty()))
        .then(|| log.clone())
}

pub(crate) fn restore(
    In(saved): In<SectionRead<BTreeMap<String, Commitment>>>,
    mut ledger: ResMut<LifeLedger>,
) {
    ledger.expeditions.0 = match saved {
        SectionRead::Read(log) => log,
        _ => BTreeMap::new(),
    };
}

pub(crate) fn publish_conditions(app: &mut App) {
    const EXPEDITION: ParamSpec = ParamSpec {
        name: "expedition",
        kind: ParamKind::Name,
        summary: "the authored expedition",
    };
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("expedition", "returned"),
            summary: "the party returned after it completed the objective",
            params: &[EXPEDITION],
        },
        |world, args| {
            let Some(name) = args.first().and_then(AuthoredArg::as_name) else {
                return ConditionOutcome::unanswerable("expected an expedition name");
            };
            let Some(ledger) = world.get_resource::<LifeLedger>() else {
                return ConditionOutcome::unanswerable("this session has no expedition ledger");
            };
            ConditionOutcome::from_bool(
                ledger
                    .expeditions
                    .0
                    .get(name)
                    .is_some_and(|trip| trip.phase == Phase::Returned),
                || {
                    WhyNot::new(
                        "expedition",
                        name,
                        "the party has yet to return from the objective",
                    )
                },
            )
        },
    );
}

struct Traveler {
    body: Option<Entity>,
    room: String,
    feet: ae::Vec2,
    available: bool,
}

fn traveler(
    world: &World,
    rooms: &RoomSet,
    live: &BTreeMap<SimId, Entity>,
    id: &SimId,
) -> Option<Traveler> {
    if let Some(&body) = live.get(id) {
        let entity = world.entity(body);
        let kin = entity.get::<ae::BodyKinematics>()?;
        let room = live_room_spec_of(world, body)?.id.clone();
        let available = entity
            .get::<BodyHealth>()
            .is_some_and(|health| health.alive())
            && !entity.contains::<ambition_characters::control::DrivingParticipant>()
            && !entity.contains::<Fighting>()
            && !entity.contains::<Posed>()
            && !entity.contains::<Errand>()
            && !entity
                .get::<BrainBinding>()
                .is_some_and(BrainBinding::is_provoked)
            && !entity
                .get::<Visit>()
                .is_some_and(|visit| visit.owner == VisitOwner::Direction);
        return Some(Traveler {
            body: Some(body),
            room,
            feet: ae::Vec2::new(kin.pos.x, kin.aabb().max.y),
            available,
        });
    }
    let occurrences = world.get_resource::<AuthoredOccurrences>()?;
    let Whereabouts::At { room, at } = whereabouts_of(occurrences, rooms, id) else {
        return None;
    };
    let available = world
        .resource::<super::condition::OccurrenceConditions>()
        .by_occurrence
        .get(id)
        .is_none_or(|condition| condition.health > 0);
    Some(Traveler {
        body: None,
        room,
        feet: at,
        available,
    })
}

fn room_of<'a>(rooms: &'a RoomSet, place: &str) -> Option<&'a str> {
    rooms.anchor_room(place.strip_prefix('@')?)
}

fn route_exists(rooms: &RoomSet, from: &str, to: &str) -> bool {
    if from == to {
        return true;
    }
    rooms
        .room_index_by_id(from)
        .zip(rooms.room_index_by_id(to))
        .is_some_and(|(from, to)| rooms.route(from, to).is_some())
}

fn assigned_trip(record: Option<&super::journey::JourneyRecord>, name: &str, anchor: &str) -> bool {
    record
        .is_some_and(|record| record.commitment.as_deref() == Some(name) && record.place == anchor)
}

fn reached(rooms: &RoomSet, traveler: &Traveler, anchor: &str) -> bool {
    room_of(rooms, anchor)
        .filter(|room| *room == traveler.room)
        .and_then(|room| rooms.definition_by_id(room))
        .and_then(|room| place_feet(room.spec(), anchor, traveler.feet))
        .is_some_and(|target| target.distance(traveler.feet) <= 32.0)
}

fn send(world: &mut World, id: SimId, traveler: &Traveler, journey: Journey) {
    if let Some(body) = traveler.body {
        let live = live_room_of(world.get(body), world.get::<LiveRoomInstance>(body));
        direct_journey(world, body, LiveBodyId::new(id, live), journey);
    } else {
        let _ = send_unseen_on(world, id, journey);
    }
}

fn assigned_journey(name: &str, room: &str, place: &str, brain: &str) -> Journey {
    let mut journey = Journey::to(room, place, brain);
    journey.commitment = Some(name.into());
    journey
}

fn admit(
    world: &mut World,
    rooms: &RoomSet,
    live: &BTreeMap<SimId, Entity>,
    name: &str,
    spec: &Expedition,
    day: u32,
    minute: u64,
) -> Option<Commitment> {
    let rendezvous = room_of(rooms, &spec.rendezvous)?;
    let mut ready = Vec::with_capacity(spec.members.len());
    for (resident, (site, home)) in &spec.members {
        let id = canonical_occurrence(world, resident).ok()?;
        let here = traveler(world, rooms, live, &id)?;
        let destination = room_of(rooms, site)?;
        let home_room = room_of(rooms, home)?;
        if !here.available
            || here.room != rendezvous
            || world.resource::<Journeys>().records.contains_key(&id)
            || world.resource::<LifeLedger>().expeditions.commits(resident)
            || !route_exists(rooms, &here.room, destination)
            || !route_exists(rooms, destination, home_room)
        {
            return None;
        }
        let member = Member {
            resident: resident.clone(),
            occurrence: id.as_str().into(),
            site: site.clone(),
            home: home.clone(),
        };
        ready.push((id, here, destination, member));
    }
    let party = ready
        .into_iter()
        .map(|(id, here, destination, member)| {
            send(
                world,
                id,
                &here,
                assigned_journey(name, destination, &member.site, &spec.brain),
            );
            member
        })
        .collect();
    Some(Commitment {
        day,
        phase: Phase::Outbound,
        deadline: minute + u64::from(spec.leg_minutes),
        surveyed: false,
        brain: spec.brain.clone(),
        party,
    })
}

fn step(
    world: &mut World,
    rooms: &RoomSet,
    live: &BTreeMap<SimId, Entity>,
    name: &str,
    trip: &mut Commitment,
    minute: u64,
    leg_minutes: u64,
    site_minutes: u64,
) {
    let party: Vec<_> = trip
        .party
        .iter()
        .map(|member| {
            let id = SimId::from_snapshot(member.occurrence.clone());
            let here = traveler(world, rooms, live, &id);
            (member, id, here)
        })
        .collect();
    if trip.phase == Phase::Outbound {
        let mut all_at_site = true;
        let mut can_continue = true;
        for (member, id, here) in &party {
            let pending = assigned_trip(
                world.resource::<Journeys>().records.get(id),
                name,
                &member.site,
            );
            let at_site = !pending
                && here
                    .as_ref()
                    .is_some_and(|here| here.available && reached(rooms, here, &member.site));
            all_at_site &= at_site;
            can_continue &= pending || at_site;
        }
        if all_at_site {
            trip.phase = Phase::AtSite;
            trip.deadline = minute + site_minutes;
        } else if !can_continue || minute >= trip.deadline {
            trip.phase = Phase::Returning;
            trip.deadline = minute + leg_minutes;
        }
    }
    if trip.phase == Phase::AtSite {
        if minute >= trip.deadline {
            trip.surveyed = party.iter().all(|(member, _, here)| {
                here.as_ref()
                    .is_some_and(|here| here.available && reached(rooms, here, &member.site))
            });
            trip.phase = Phase::Returning;
            trip.deadline = minute + leg_minutes;
        } else {
            // A body can move during a room load or an interruption.
            // Keep the survey and send that body back to its place.
            for (member, id, here) in &party {
                let Some(here) = here.as_ref().filter(|here| here.available) else { continue };
                if reached(rooms, here, &member.site) || world.resource::<Journeys>().records.contains_key(id) {
                    continue;
                }
                if let Some(site) = room_of(rooms, &member.site).filter(|site| route_exists(rooms, &here.room, site)) {
                    send(world, id.clone(), here, assigned_journey(name, site, &member.site, &trip.brain));
                }
            }
        }
    }
    if trip.phase != Phase::Returning {
        return;
    }
    let mut all_home = true;
    for (member, id, here) in party {
        let pending = world.resource::<Journeys>().records.get(&id);
        let Some(here) = here else {
            all_home = false;
            continue;
        };
        if pending.is_none() && reached(rooms, &here, &member.home) {
            continue;
        }
        all_home = false;
        if here.available && (pending.is_none() || assigned_trip(pending, name, &member.site)) {
            if let Some(home) =
                room_of(rooms, &member.home).filter(|home| route_exists(rooms, &here.room, home))
            {
                send(
                    world,
                    id,
                    &here,
                    assigned_journey(name, home, &member.home, &trip.brain),
                );
            }
        }
    }
    if all_home || minute >= trip.deadline {
        trip.phase = if all_home && trip.surveyed {
            Phase::Returned
        } else {
            Phase::TurnedBack
        };
    }
}

/// Admit a group together. Advance only while the whole session is running.
pub fn advance_expeditions(world: &mut World) {
    let (Some(book), Some(ledger), Some(clock), Some(cycle), Some(tick)) = (
        world.get_resource::<LifeBook>(),
        world.get_resource::<LifeLedger>(),
        world.get_resource::<ambition_time::DayClock>(),
        world.get_resource::<ambition_time::DayCycle>(),
        world.get_resource::<ambition_time::SimTick>(),
    ) else {
        return;
    };
    if tick.0 % 15 != 0 || clock.day == 0 || cycle.day_length_s <= 0.0 {
        return;
    }
    let day = clock.day;
    let hour = clock.hour(cycle);
    let minute = u64::from(day) * 1440 + (hour * 60.0) as u64;
    let active: Vec<_> = ledger
        .expeditions
        .0
        .iter()
        .filter(|(_, trip)| trip.active())
        .map(|(name, trip)| {
            let (leg, site) = book.expeditions.get(name).map_or((120, 8), |spec| {
                (u64::from(spec.leg_minutes), u64::from(spec.site_minutes))
            });
            (name.clone(), trip.clone(), leg, site)
        })
        .collect();
    let open: Vec<_> = book
        .expeditions
        .iter()
        .filter(|(name, spec)| {
            spec.every_days > 0
                && day % spec.every_days == 0
                && hour >= f32::from(spec.hours.0)
                && hour < f32::from(spec.hours.1)
                && ledger
                    .expeditions
                    .0
                    .get(*name)
                    .is_none_or(|trip| trip.day != day && !trip.active())
        })
        .map(|(name, spec)| (name.clone(), spec.clone()))
        .collect();
    if active.is_empty() && open.is_empty() {
        return;
    }
    let Some(rooms) = session_world_component::<RoomSet>(world).cloned() else {
        return;
    };
    let mut bodies = world.query_filtered::<(&SimId, Entity), With<ae::BodyKinematics>>();
    let live = bodies
        .iter(world)
        .map(|(id, entity)| (id.clone(), entity))
        .collect();
    for (name, mut trip, leg_minutes, site_minutes) in active {
        step(world, &rooms, &live, &name, &mut trip, minute, leg_minutes, site_minutes);
        let mut ledger = world.resource_mut::<LifeLedger>();
        if ledger.expeditions.0.get(&name) != Some(&trip) {
            ledger.expeditions.0.insert(name, trip);
        }
    }
    for (name, spec) in open {
        if let Some(trip) = admit(world, &rooms, &live, &name, &spec, day, minute) {
            world
                .resource_mut::<LifeLedger>()
                .expeditions
                .0
                .insert(name, trip);
        }
    }
}
