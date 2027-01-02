//! Scheduled and requested group trips. Each member travels on its own journey.

use std::collections::{BTreeMap, BTreeSet};

use ambition_characters::{actor::BodyHealth, control::brain_binding::BrainBinding};
use ambition_persistence::save_data::{DurableSection, SectionRead};
use ambition_platformer2d_core as ae;
use ambition_authored_logic::{AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec, PublishCommand, PublishCondition, WhyNot};
use ambition_platformer2d_shared_tangle::{
    lifecycle::{
        live_room_of, session_world_component, AuthoredOccurrences, LiveBodyId, LiveRoomInstance,
    },
    sim_id::SimId,
};
use ambition_platformer2d_world::rooms::{live_room_spec_of, RoomSet};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use ambition_platformer2d_actor::body::direction::{direct_journey, Fighting, Posed};
use ambition_platformer2d_actor::body::errand::Errand;
use ambition_platformer2d_actor::body::journey::{ canonical_occurrence, place_feet, send_unseen_on, whereabouts_of, Journey, Journeys, Whereabouts, };
use crate::life::{LifeBook, LifeLedger};
use ambition_platformer2d_actor::body::visit::{Visit, VisitOwner};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Departure {
    EveryDays(u32),
    GuardRequest,
}

/// A stop on a road that a world fact opens. The party meets there before it
/// goes on to its rally places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenRoad {
    /// The authored condition line, asked when the party sets out.
    pub when: String,
    /// The place of each member at the stop.
    pub stop: BTreeMap<String, String>,
}

/// Whether an authored condition line holds now.
fn holds(world: &World, line: &str) -> bool {
    use ambition_authored_logic::{AuthoredAsk, ConditionCatalog};
    world.get_resource::<ConditionCatalog>().is_some_and(|catalog| {
        catalog
            .prepare_line(line)
            .is_ok_and(|when| catalog.ask(world, &when, None, &AuthoredAsk::new("expedition", "road")).is_satisfied())
    })
}

/// The fight that stands between the party and its site. Until it is won the
/// members go to their marks there, and not on to the site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClearFirst {
    /// The authored condition line that says it is won.
    pub until: String,
    /// The place of each member in the fight.
    pub marks: BTreeMap<String, String>,
}

/// One thing a member does to open the road, when no guest is there to do it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoadTask {
    /// Where it is done.
    pub at: String,
    /// The authored condition line that says it is done.
    pub until: String,
    /// The command lines that do it, each on its own. `{who}` is the member.
    pub run: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Expedition {
    pub departure: Departure,
    pub helps_blocked_to: Vec<String>,
    pub hours: (u8, u8),
    pub rendezvous: String,
    pub rally: BTreeMap<String, String>,
    /// A road that is not always open. The party goes by it when it can.
    pub open_road: Option<OpenRoad>,
    /// Pass through this room on the way to the site. The return can use a shortcut.
    pub outbound_via: Option<String>,
    /// Renew these rooms on departure.
    pub renews: Vec<String>,
    pub brain: String,
    pub members: BTreeMap<String, (String, String)>,
    pub leg_minutes: u16,
    pub site_minutes: u16,
    pub prep_minutes: u16,
    pub prep_rows: BTreeMap<String, String>,
    pub site_rows: BTreeMap<String, String>,
    /// The party fights the foes it meets in a dangerous room.
    pub clears_the_road: bool,
    pub formation: Vec<String>,
    pub needs_at_site: Vec<String>,
    /// A fight to win on the way to the site.
    pub clears: Option<ClearFirst>,
    /// What a member does, in order, to open the road for a party that a
    /// player sees and is no guest of. With a guest, it is the guest's to do.
    pub road_tasks: Vec<RoadTask>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Phase {
    Outbound,
    AtSite,
    Returning,
    Returned,
    TurnedBack,
    Preparing,
    Approach,
    Gathering,
    Finishing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Setback {
    Route,
    MemberUnavailable,
    Injury,
    InterruptedSurvey,
    Loss,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Member {
    resident: String,
    occurrence: String,
    #[serde(default)]
    rally: Option<String>,
    site: String,
    home: String,
    #[serde(default)]
    damage: i32,
}

impl Member {
    fn first_stop(&self) -> &str {
        self.rally.as_deref().unwrap_or(&self.site)
    }
}

// The first arrival starts the wait. The last arrival starts the pause.
const RALLY_WAIT_MINUTES: u64 = 30;
const RALLY_PAUSE_MINUTES: u64 = 3;
/// Ticks for a member of a party that fights to mend one health at rest (2 s
/// at 60 Hz), as a follower does. A multiple of the party's own pace.
const MEND_TICKS: u64 = 120;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Commitment {
    started: u64,
    day: u32,
    phase: Phase,
    deadline: u64,
    surveyed: bool,
    brain: String,
    party: Vec<Member>,
    // A companion controls its own actions. Only members owe the group a stop.
    #[serde(default)]
    companions: BTreeSet<String>,
    /// A guard asked by a traveler can turn back if the traveler leaves.
    #[serde(default)]
    traveler: Option<String>,
    #[serde(default)]
    setback: Option<Setback>,
    #[serde(default)]
    site_ready_since: Option<u64>,
}

impl ambition_persistence::durable_section::CanonicalEncoding for Phase {}
impl ambition_persistence::durable_section::CanonicalEncoding for Setback {}
ambition_persistence::canonical_encoding!(Member {
    resident,
    occurrence,
    rally,
    site,
    home,
    damage
});
ambition_persistence::canonical_encoding!(Commitment {
    started,
    day,
    phase,
    deadline,
    surveyed,
    brain,
    party,
    companions,
    traveler,
    setback,
    site_ready_since
});

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ExpeditionLog(BTreeMap<String, Commitment>);

impl Commitment {
    fn active(&self) -> bool {
        matches!(
            self.phase,
            Phase::Finishing | Phase::Preparing | Phase::Approach | Phase::Gathering | Phase::Outbound | Phase::AtSite | Phase::Returning
        )
    }
}

use ambition_platformer2d_actor::body::lead::Company;

fn set_company(world: &mut World, live: &BTreeMap<SimId, Entity>, trip: &Commitment, spec: Option<&Expedition>) {
    let position = |key: &String| {
        let id = SimId::from_snapshot(key.clone());
        let body = *live.get(&id)?;
        let room = live_room_of(world.get(body), world.get(body))?;
        Some((id, room, world.get::<ae::BodyKinematics>(body)?.pos))
    };
    let guests: Vec<_> = trip.companions.iter().filter_map(position).collect();
    let members: Vec<_> = trip.party.iter().filter_map(|m| position(&m.occurrence)).collect();
    for member in &trip.party {
        let id = SimId::from_snapshot(member.occurrence.clone());
        let Some(&body) = live.get(&id) else { continue };
        let current = world.get::<Company>(body);
        let next = (|| {
            if !trip.active() || world.get::<Fighting>(body).is_some() { return None; }
            let (_, room, at) = members.iter().find(|v| v.0 == id)?;
            let end = world.get::<Visit>(body)?.place;
            let mut group = if trip.companions.is_empty() { &members } else { &guests }
                .iter().filter(|v| v.1 == *room).collect::<Vec<_>>();
            group.sort_by(|a,b| a.2.distance_squared(end).total_cmp(&b.2.distance_squared(end)).then(a.0.cmp(&b.0)));
            if trip.companions.is_empty() {
                let middle = group.get(group.len() / 2)?;
                let lag = at.distance(end) - middle.2.distance(end);
                let threshold = if current.is_some_and(|c| c.catching) { 80.0 } else { 160.0 };
                return (lag > threshold).then(|| Company { player: middle.0.clone(), slot: 0, catching: true });
            }
            let slot = spec.and_then(|s| s.formation.iter().position(|key| key == &member.resident)).unwrap_or(0);
            Some(Company { player: group.first()?.0.clone(), slot: slot as u8, catching: false })
        })();
        if current != next.as_ref() {
            if let Some(c) = next { world.entity_mut(body).insert(c); }
            else { world.entity_mut(body).remove::<Company>(); }
        }
    }
}

/// Whether this party member, whose room is asleep, travels with no guest.
pub fn unaccompanied(world: &World, name: &str, id: &SimId) -> bool {
    world.get_resource::<LifeLedger>().is_some_and(|ledger|
        ledger.expeditions.0.get(name).is_some_and(|trip| trip.active() && trip.companions.is_empty())
            && ledger.trip_member(name, id))
}

/// Companions and distance from the front of this party at a door.
pub fn party_at_door<'a>(world: &'a World, name: &str, id: &SimId) -> Option<(&'a BTreeSet<String>, usize, usize)> {
    let trip = world.get_resource::<LifeLedger>()?.expeditions.0.get(name)?;
    if !trip.active() || trip.companions.is_empty() { return None; }
    let member = trip.party.iter().find(|m| m.occurrence == id.as_str())?;
    let formation = &world.get_resource::<LifeBook>()?.expeditions.get(name)?.formation;
    let slot = formation.iter().position(|m| *m == member.resident).unwrap_or(0);
    Some((&trip.companions, slot, formation.len().saturating_sub(slot + 1)))
}

pub fn travelers(world: &World) -> BTreeSet<SimId> {
    world.get_resource::<LifeLedger>().into_iter()
        .flat_map(|ledger| ledger.expeditions.0.values())
        .filter(|trip| trip.active() && trip.phase != Phase::Finishing)
        .flat_map(|trip| trip.party.iter().map(|member| SimId::from_snapshot(member.occurrence.clone())))
        .collect()
}

impl LifeLedger {
    /// The start tick and direction of an active trip.
    pub fn trip(&self, name: &str) -> Option<(u64, bool)> {
        let trip = self.expeditions.0.get(name).filter(|trip| trip.active())?;
        Some((trip.started, trip.phase == Phase::Returning))
    }

    /// Whether a guest travels with this active trip.
    pub fn trip_has_a_guest(&self, name: &str) -> bool {
        self.expeditions.0.get(name).is_some_and(|trip| trip.active() && !trip.companions.is_empty())
    }

    pub fn trip_member(&self, name: &str, id: &SimId) -> bool {
        self.expeditions.0.get(name).is_some_and(|trip| trip.party.iter().any(|m| m.occurrence == id.as_str()))
    }

    /// The phase and the next condition of each active trip for the developer view.
    pub fn trip_progress(&self, book: &LifeBook, journeys: &Journeys) -> Vec<String> {
        self.expeditions.0.iter().filter(|(_, trip)| trip.active()).map(|(name, trip)| {
            let reason = match trip.phase {
                Phase::Finishing => "finish current action",
                Phase::Preparing => "prepare to leave",
                Phase::Approach | Phase::Gathering if !trip.companions.is_empty() => "companion near the meeting place",
                Phase::Approach | Phase::Gathering => "meet at the marks",
                Phase::Outbound if book.expeditions.get(name).and_then(|spec| spec.clears.as_ref()).is_some_and(|fight| {
                    trip.party.iter().filter_map(|m| journeys.records.get(&SimId::from_snapshot(m.occurrence.clone())))
                        .any(|record| fight.marks.values().any(|mark| *mark == record.place))
                }) => "win the fight on the road",
                Phase::Outbound | Phase::AtSite => "work at the site",
                Phase::Returning => "return home",
                Phase::TurnedBack | Phase::Returned => unreachable!(),
            };
            let pending = trip.party.iter().filter(|m| {
                !matches!(trip.phase, Phase::Outbound | Phase::AtSite)
                    || book.expeditions.get(name).is_none_or(|s| s.needs_at_site.is_empty() || s.needs_at_site.contains(&m.resident))
            }).find_map(|m| {
                let record = journeys.records.get(&SimId::from_snapshot(m.occurrence.clone()))?;
                Some(format!("{} to {}", m.resident, record.place))
            });
            format!("{name} {:?}  {reason}  {}", trip.phase, pending.unwrap_or_default())
        }).collect()
    }

    pub fn companions_of<'a>(&'a self, guest: &'a SimId) -> impl Iterator<Item = SimId> + 'a {
        self.expeditions.0.values()
            .filter(move |trip| trip.active() && trip.companions.contains(guest.as_str()))
            .flat_map(|trip| trip.party.iter().map(|member| SimId::from_snapshot(member.occurrence.clone())))
    }
}

impl ExpeditionLog {
    pub(crate) fn has_active(&self) -> bool {
        self.0.values().any(Commitment::active)
    }

    pub(crate) fn commits(&self, resident: &str) -> bool {
        self.0.values().any(|trip| {
            trip.active() && trip.phase != Phase::Finishing
                && trip.party.iter().any(|member| member.resident == resident)
        })
    }

    pub(crate) fn activity_pose<'a>(
        &self,
        book: &'a LifeBook,
        id: &SimId,
        resident: &str,
        clock: &ambition_time::DayClock,
        cycle: &ambition_time::DayCycle,
    ) -> Option<crate::life::ActivityPose<'a>> {
        self.0.iter().find_map(|(name, trip)| {
            let spec = book.expeditions.get(name)?;
            if !trip.party.iter().any(|member| member.occurrence == id.as_str()) {
                return None;
            }
            let (rows, length) = match trip.phase {
                Phase::Preparing => (&spec.prep_rows, spec.prep_minutes),
                Phase::AtSite => (&spec.site_rows, spec.site_minutes),
                _ => return None,
            };
            let row = rows.get(resident)?;
            let start = trip.site_ready_since.unwrap_or_else(|| trip.deadline.saturating_sub(u64::from(length)));
            let now = f64::from(clock.day) * 1440.0 + f64::from(clock.hour(cycle)) * 60.0;
            let elapsed = (now - start as f64).max(0.0) as f32 * cycle.day_length_s / 1440.0;
            book.pose_at(row, elapsed)
        })
    }
}

pub(crate) struct ExpeditionsSection;

impl DurableSection for ExpeditionsSection {
    const KEY: &'static str = "actor.expeditions";
    const VERSION: u32 = 3;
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

pub(crate) fn publish_operations(app: &mut App) {
    const EXPEDITION: ParamSpec = ParamSpec {
        name: "expedition",
        kind: ParamKind::Name,
        summary: "the authored expedition",
    };
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("expedition", "start"),
            summary: "start an outing when the party is together and available",
            params: &[EXPEDITION],
        },
        start,
    );
    const COMPANION: ParamSpec = ParamSpec {
        name: "companion",
        kind: ParamKind::Individual,
        summary: "the body that travels with the party under its own control",
    };
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("expedition", "ask_guard"),
            summary: "ask one available guard to accompany an individual to a stop and return",
            params: &[EXPEDITION, COMPANION],
        },
        |world, args, context| {
            let [AuthoredArg::Name(name), who] = args else {
                return CommandOutcome::refused("expected an expedition and a requester");
            };
            match ambition_platformer2d_actor::body::direction::individual(world, who, context.room) {
                Ok(id) => request(world, name, Some(&id)),
                Err(why) => CommandOutcome::refused(why),
            }
        },
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("expedition", "assigned"),
            summary: "this resident has a task on the active expedition",
            params: &[EXPEDITION, ParamSpec {
                name: "resident", kind: ParamKind::Name, summary: "resident name",
            }],
        },
        |world, args| answer(world, args, |trip| {
            trip.active() && trip.party.iter().any(|m| Some(m.resident.as_str()) == args.get(1).and_then(AuthoredArg::as_name))
        }),
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("expedition", "join"),
            summary: "ask the party to keep pace with a companion",
            params: &[EXPEDITION, COMPANION],
        },
        |world, args, context| accompany(world, args, context, true),
    );
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("expedition", "leave"),
            summary: "stop waiting for a companion without ending the expedition",
            params: &[EXPEDITION, COMPANION],
        },
        |world, args, context| accompany(world, args, context, false),
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("expedition", "accompanying"),
            summary: "the party is travelling with this companion",
            params: &[EXPEDITION, COMPANION],
        },
        |world, args| {
            let Some(who) = args.get(1) else {
                return ConditionOutcome::unanswerable("expected a companion");
            };
            answer(world, args, |trip| trip.active() && trip.companions.iter().any(|key| {
                if let Some(id) = who.as_reference() { return key == id.as_str(); }
                let id = SimId::from_snapshot(key.clone());
                ambition_platformer2d_actor::body::direction::bound_body(world, &id, None).ok()
                    .and_then(|(body, _)| world.get::<ambition_characters::actor::CharacterForm>(body))
                    .is_some_and(|form| Some(form.id()) == who.as_name())
            }))
        },
    );
    type Read = fn(&World, &[AuthoredArg]) -> ConditionOutcome;
    let conditions: [(&str, &str, Read); 13] = [
        ("finishing", "a volunteer must finish a task before leaving", |world, args| {
            answer(world, args, |trip| trip.phase == Phase::Finishing)
        }),
        ("active", "the party has an outing in progress", |world, args| answer(world, args, Commitment::active)),
        ("approaching", "the party is going to the meeting point", |world, args| {
            answer(world, args, |trip| trip.phase == Phase::Approach)
        }),
        ("gathering", "the party is gathering before entry", |world, args| {
            answer(world, args, |trip| trip.phase == Phase::Gathering)
        }),
        ("outbound", "the party is on the way to the objective", |world, args| {
            answer(world, args, |trip| trip.phase == Phase::Outbound)
        }),
        ("at_site", "the party is working at the objective", |world, args| {
            answer(world, args, |trip| trip.phase == Phase::AtSite)
        }),
        ("returning", "the party is on the way home", |world, args| {
            answer(world, args, |trip| trip.phase == Phase::Returning)
        }),
        ("returned", "the party returned after it completed the objective", |world, args| {
            answer(world, args, |trip| trip.phase == Phase::Returned)
        }),
        ("preparing", "the party is preparing to leave", |world, args| {
            answer(world, args, |trip| trip.phase == Phase::Preparing)
        }),
        ("turned_back", "the party ended the outing before it completed the objective", |world, args| {
            answer(world, args, |trip| trip.phase == Phase::TurnedBack)
        }),
        ("loss", "the party returned without a member who died on the trip", |world, args| {
            answer(world, args, |trip| trip.phase == Phase::TurnedBack && trip.setback == Some(Setback::Loss))
        }),
        ("injury", "the party ended the outing after a member was hurt", |world, args| {
            answer(world, args, |trip| trip.phase == Phase::TurnedBack && trip.setback == Some(Setback::Injury))
        }),
        ("route_failed", "the party ended the outing because its route failed", |world, args| {
            answer(world, args, |trip| trip.phase == Phase::TurnedBack && trip.setback == Some(Setback::Route))
        }),
    ];
    for (id, summary, read) in conditions {
        app.publish_condition(
            ConditionDescriptor { id: ConditionId::new("expedition", id), summary, params: &[EXPEDITION] },
            read,
        );
    }
}

fn answer(world: &World, args: &[AuthoredArg], matches: impl FnOnce(&Commitment) -> bool) -> ConditionOutcome {
    let Some(name) = args.first().and_then(AuthoredArg::as_name) else {
        return ConditionOutcome::unanswerable("expected an expedition name");
    };
    let Some(ledger) = world.get_resource::<LifeLedger>() else {
        return ConditionOutcome::unanswerable("this session has no expedition ledger");
    };
    ConditionOutcome::from_bool(ledger.expeditions.0.get(name).is_some_and(matches),
        || WhyNot::new("expedition", name, "the trip is in another phase"))
}

pub(crate) struct Traveler {
    pub(crate) body: Option<Entity>,
    pub(crate) room: String,
    pub(crate) feet: ae::Vec2,
    pub(crate) available: bool,
    pub(crate) health: i32,
    pub(crate) damage: i32,
}

pub(crate) fn traveler(
    world: &World,
    rooms: &RoomSet,
    live: &BTreeMap<SimId, Entity>,
    id: &SimId,
) -> Option<Traveler> {
    if let Some(&body) = live.get(id) {
        let entity = world.entity(body);
        let kin = entity.get::<ae::BodyKinematics>()?;
        let health = entity.get::<BodyHealth>()?;
        let room = live_room_spec_of(world, body)?.id.clone();
        let available = health.alive()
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
            health: health.current(),
            damage: health.damage_taken(),
        });
    }
    let occurrences = world.get_resource::<AuthoredOccurrences>()?;
    let Whereabouts::At { room, at } = whereabouts_of(occurrences, rooms, id) else {
        return None;
    };
    let condition = world
        .resource::<ambition_platformer2d_actor::body::condition::OccurrenceConditions>()
        .by_occurrence
        .get(id);
    Some(Traveler {
        body: None,
        room,
        feet: at,
        available: condition.is_none_or(|condition| condition.health > 0),
        health: condition.map_or(0, |condition| condition.health),
        damage: condition.map_or(0, |condition| condition.damage_taken),
    })
}

pub(crate) fn room_of<'a>(rooms: &'a RoomSet, place: &str) -> Option<&'a str> {
    rooms.anchor_room(place.strip_prefix('@')?)
}

pub(crate) fn route_exists(rooms: &RoomSet, from: &str, to: &str) -> bool {
    if from == to {
        return true;
    }
    rooms
        .room_index_by_id(from)
        .zip(rooms.room_index_by_id(to))
        .is_some_and(|(from, to)| rooms.route(from, to).is_some())
}

pub(crate) fn reached(rooms: &RoomSet, traveler: &Traveler, anchor: &str) -> bool {
    near(rooms, traveler, anchor, 32.0)
}

/// How far (px) from the approach a member can wait for a shut road.
const WAITING_ROOM: f32 = 160.0;

fn near(rooms: &RoomSet, traveler: &Traveler, anchor: &str, reach: f32) -> bool {
    room_of(rooms, anchor)
        .filter(|room| *room == traveler.room)
        .and_then(|room| rooms.definition_by_id(room))
        .and_then(|room| place_feet(room.spec(), anchor, traveler.feet))
        .is_some_and(|target| target.distance(traveler.feet) <= reach)
}

pub(crate) fn send(world: &mut World, id: SimId, traveler: &Traveler, journey: Journey) {
    if let Some(body) = traveler.body {
        let live = live_room_of(world.get(body), world.get::<LiveRoomInstance>(body));
        direct_journey(world, body, LiveBodyId::new(id, live), journey);
    } else {
        let _ = send_unseen_on(world, id, journey);
    }
}

pub(crate) fn assigned_journey(name: &str, room: &str, place: &str, brain: &str) -> Journey {
    let mut journey = Journey::to(room, place, brain);
    journey.commitment = Some(name.into());
    journey
}

pub(crate) fn live_bodies(world: &mut World) -> BTreeMap<SimId, Entity> {
    let mut bodies = world.query_filtered::<(&SimId, Entity), With<ae::BodyKinematics>>();
    bodies.iter(world).map(|(id, entity)| (id.clone(), entity)).collect()
}

// A request replaces the calendar check. Both paths use the same admission.
fn start(world: &mut World, args: &[AuthoredArg], _: &CommandContext) -> CommandOutcome {
    let Some(name) = args.first().and_then(AuthoredArg::as_name) else {
        return CommandOutcome::refused("expected an expedition name");
    };
    request(world, name, None)
}

fn request(world: &mut World, name: &str, requester: Option<&SimId>) -> CommandOutcome {
    let Some(spec) = world.get_resource::<LifeBook>().and_then(|book| book.expeditions.get(name)).cloned() else {
        return CommandOutcome::refused(format!("unknown expedition `{name}`"));
    };
    if requester.is_some() != (spec.departure == Departure::GuardRequest) {
        return CommandOutcome::refused("the expedition has a different departure policy");
    }
    let (Some(rooms), Some(clock), Some(cycle), Some(ledger)) = (
        session_world_component::<RoomSet>(world).cloned(), world.get_resource::<ambition_time::DayClock>(),
        world.get_resource::<ambition_time::DayCycle>(), world.get_resource::<LifeLedger>(),
    ) else { return CommandOutcome::refused("no active settlement"); };
    if ledger.expeditions.0.get(name).is_some_and(Commitment::active) || clock.day == 0 || cycle.day_length_s <= 0.0 {
        return CommandOutcome::refused("the expedition cannot start now");
    }
    if requester.is_some() && !(f32::from(spec.hours.0)..f32::from(spec.hours.1)).contains(&clock.hour(cycle)) {
        return CommandOutcome::refused("outside the volunteer window");
    }
    let day = clock.day;
    let minute = u64::from(day) * 1440 + (clock.hour(cycle) * 60.0) as u64;
    let live = live_bodies(world);
    let Some(trip) = admit(world, &rooms, &live, name, &spec, day, minute, requester) else {
        return CommandOutcome::refused("the party or its route is unavailable");
    };
    renew_route(world, &spec);
    world.resource_mut::<LifeLedger>().expeditions.0.insert(name.to_owned(), trip);
    CommandOutcome::Done
}

fn accompany(world: &mut World, args: &[AuthoredArg], context: &CommandContext, join: bool) -> CommandOutcome {
    let [AuthoredArg::Name(name), who] = args else {
        return CommandOutcome::refused("expected an expedition and a companion");
    };
    let id = match ambition_platformer2d_actor::body::direction::individual(world, who, context.room) {
        Ok(id) => id,
        Err(why) => return CommandOutcome::refused(why),
    };
    let Some(mut ledger) = world.get_resource_mut::<LifeLedger>() else {
        return CommandOutcome::refused("no expedition ledger");
    };
    let Some(trip) = ledger.expeditions.0.get_mut(name).filter(|trip| trip.active()) else {
        return CommandOutcome::refused("the expedition is not active");
    };
    if trip.party.iter().any(|member| member.occurrence == id.as_str()) {
        return CommandOutcome::refused("this body already has a task on the expedition");
    }
    if join {
        trip.companions.insert(id.as_str().to_owned());
    } else {
        trip.companions.remove(id.as_str());
    }
    CommandOutcome::Done
}

// A volunteer can finish a short action first. Its life keeps that action
// until it ends. The promise reserves the resident for one request.
fn finishing(world: &World, body: Entity) -> bool {
    use crate::life::{Doing, Life};
    world.get::<Life>(body).is_some_and(|life| {
        matches!(life.doing, Doing::GoingTo(_) | Doing::Sitting | Doing::Holding { .. })
    })
}

fn willing_guard(
    world: &World, resident: &str, body: Entity, requester: &SimId,
    spec: &Expedition, minute: u64,
) -> bool {
    let Some(health) = world.get::<BodyHealth>(body) else { return false };
    if health.current() <= health.max() / 2
        || !ambition_platformer2d_actor::body::rally::has_fighting_move(world.get(body), world.get(body))
        || ambition_characters::prepared::session_cast(world).and_then(|cast| {
            ambition_platformer2d_actor_spawn::brain_builders::authored_provoked_policy(cast, resident)
        }).is_none()
        || world.get_resource::<ambition_platformer2d_actor::body::witnesses::ResidentWitnesses>()
            .is_some_and(|memory| memory.distrusts(resident, requester.as_str()))
    {
        return false;
    }
    let delay = u64::from(spec.prep_minutes);
    if let Some(crate::life::Doing::Holding { until }) = world.get::<crate::life::Life>(body).map(|life| &life.doing) {
        let cycle = world.resource::<ambition_time::DayCycle>();
        let now = crate::life::day_seconds(world.resource(), cycle);
        if *until > now + delay as f64 * f64::from(cycle.day_length_s) / 1440.0 {
            return false;
        }
    }
    // Allow for both legs before the next scheduled departure.
    let back = minute + delay + 2 * u64::from(spec.leg_minutes) + u64::from(spec.site_minutes);
    let day = minute / 1440;
    let ledger = world.resource::<LifeLedger>();
    !world.resource::<LifeBook>().expeditions.iter().any(|(name, other)| {
        let Departure::EveryDays(days) = other.departure else { return false };
        let period = u64::from(days);
        if period == 0 || !other.members.contains_key(resident) {
            return false;
        }
        let mut next = day.div_ceil(period) * period;
        if next == day && (minute % 1440 >= u64::from(other.hours.1) * 60
            || ledger.expeditions.0.get(name).is_some_and(|trip| u64::from(trip.day) == day))
        {
            next += period;
        }
        next * 1440 + u64::from(other.hours.0) * 60 <= back
    })
}

fn renew_route(world: &mut World, spec: &Expedition) {
    if spec.renews.is_empty() { return; }
    let changes = spec.renews.iter()
        .map(|id| (ambition_persistence::save_data::renew_room_flag(id), true))
        .collect();
    world.write_message(ambition_combat::events::SetFlagsRequested { changes, reply: None, written: None });
}

fn admit(
    world: &mut World,
    rooms: &RoomSet,
    live: &BTreeMap<SimId, Entity>,
    name: &str,
    spec: &Expedition,
    day: u32,
    minute: u64,
    requester: Option<&SimId>,
) -> Option<Commitment> {
    let rendezvous = room_of(rooms, &spec.rendezvous)?;
    let candidate = |(resident, (site, home)): (&String, &(String, String))| {
        let id = canonical_occurrence(world, resident).ok()?;
        let here = traveler(world, rooms, live, &id)?;
        let rally = spec.rally.get(resident).cloned();
        let objective = room_of(rooms, site)?;
        let destination = room_of(rooms, rally.as_deref().unwrap_or(site))?;
        let home_room = room_of(rooms, home)?;
        if !here.available
            || here.room != rendezvous
            || world.resource::<Journeys>().records.contains_key(&id)
            || world.resource::<LifeLedger>().expeditions.0.values().any(|trip| {
                trip.active() && trip.party.iter().any(|m| &m.resident == resident)
            })
            || !route_exists(rooms, &here.room, destination)
            || !route_exists(rooms, destination, objective)
            || !route_exists(rooms, objective, home_room)
        {
            return None;
        }
        let member = Member {
            resident: resident.clone(),
            occurrence: id.as_str().into(),
            rally,
            site: site.clone(),
            home: home.clone(),
            damage: here.damage,
        };
        Some((id, here, destination, member))
    };
    let candidates: Vec<_> = spec.members.iter().filter_map(candidate).collect();
    let mut deferred = false;
    let ready = if let Some(guest) = requester {
        let guest_body = *live.get(guest)?;
        let room = live_room_of(world.get(guest_body), world.get(guest_body))?;
        let at = world.get::<ae::BodyKinematics>(guest_body)?.pos;
        let ((busy, _), chosen) = candidates.into_iter().filter_map(|entry| {
            let (id, here, _, member) = &entry;
            let body = here.body?;
            if id == guest || live_room_of(world.get(body), world.get(body))? != room
                || !willing_guard(world, &member.resident, body, guest, spec, minute)
            {
                return None;
            }
            let busy = finishing(world, body);
            if busy && spec.prep_minutes == 0 { return None; }
            Some(((busy, here.feet.distance(at) as u32), entry))
        }).min_by_key(|(cost, _)| *cost)?;
        deferred = busy;
        vec![chosen]
    } else {
        if candidates.len() != spec.members.len() { return None; }
        candidates
    };
    let prepared = !deferred && (requester.is_some() || spec.prep_minutes == 0);
    if prepared {
        for (id, here, destination, member) in &ready {
            send(
                world,
                id.clone(),
                here,
                assigned_journey(name, destination, member.first_stop(), &spec.brain),
            );
        }
    } else if !deferred {
        for (_, here, _, _) in &ready {
            let Some(body) = here.body else { continue };
            if let Some(mut life) = world.get_mut::<crate::life::Life>(body) {
                crate::life::yield_to_direction(&mut life);
            }
            if world.get::<Visit>(body).is_some_and(|visit| matches!(visit.owner, VisitOwner::Life { .. })) {
                world.entity_mut(body).remove::<Visit>();
            }
        }
    }
    Some(Commitment {
        started: world.resource::<ambition_time::SimTick>().0,
        day,
        phase: if deferred { Phase::Finishing } else if !prepared { Phase::Preparing } else if spec.rally.is_empty() { Phase::Outbound } else { Phase::Approach },
        deadline: minute + u64::from(if prepared { spec.leg_minutes } else { spec.prep_minutes }),
        surveyed: false,
        brain: spec.brain.clone(),
        traveler: None,
        companions: requester.into_iter().map(|id| id.as_str().to_owned()).collect(),
        party: ready.into_iter().map(|(_, _, _, member)| member).collect(),
        setback: None,
        site_ready_since: None,
    })
}

impl Expedition {
    /// The next thing to do before the road is open. The last task opens it:
    /// when that one holds, whoever did it, there is nothing left to do.
    fn next_road_task(&self, world: &World) -> Option<&RoadTask> {
        if holds(world, &self.road_tasks.last()?.until) {
            return None;
        }
        self.road_tasks.iter().find(|task| !holds(world, &task.until))
    }
}

/// The task that opens the road for a party with no guest, who does it, and
/// whether they are at it: the live member farthest ahead in the formation, in
/// the task's room.
fn road_task<'a>(
    world: &World, rooms: &RoomSet, live: &BTreeMap<SimId, Entity>, trip: &Commitment, spec: &'a Expedition,
) -> Option<(&'a RoadTask, String, Option<Entity>)> {
    if trip.phase != Phase::Outbound || !trip.companions.is_empty() {
        return None;
    }
    let task = spec.next_road_task(world)?;
    let room = room_of(rooms, &task.at)?;
    let (member, here) = trip.party.iter()
        .filter_map(|member| Some((member, traveler(world, rooms, live, &SimId::from_snapshot(member.occurrence.clone()))?)))
        .filter(|(_, here)| here.available && here.body.is_some() && here.room == room)
        .max_by_key(|(member, _)| spec.formation.iter().position(|key| *key == member.resident))?;
    let body = here.body.filter(|_| reached(rooms, &here, &task.at));
    Some((task, member.resident.clone(), body))
}

/// Ask for the commands of each road task whose member is at its place. It runs
/// before the authored commands of the tick, which are the only road to them.
pub fn do_road_tasks(world: &mut World) {
    use ambition_authored_logic::{AuthoredAsk, CommandCatalog, RunAuthoredCommand};
    if !world.get_resource::<ambition_time::SimTick>().is_some_and(|tick| tick.0 % 15 == 0) {
        return;
    }
    let trips: Vec<_> = match (world.get_resource::<LifeBook>(), world.get_resource::<LifeLedger>()) {
        (Some(book), Some(ledger)) => ledger.expeditions.0.iter()
            .filter(|(_, trip)| trip.phase == Phase::Outbound && trip.companions.is_empty())
            .filter_map(|(name, trip)| Some((trip.clone(), book.expeditions.get(name).filter(|spec| !spec.road_tasks.is_empty())?.clone())))
            .collect(),
        _ => return,
    };
    if trips.is_empty() {
        return;
    }
    let Some(rooms) = session_world_component::<RoomSet>(world).cloned() else { return };
    let live = live_bodies(world);
    for (trip, spec) in trips {
        let Some((task, who, Some(body))) = road_task(world, &rooms, &live, &trip, &spec) else { continue };
        let room = live_room_of(world.get(body), world.get(body));
        for line in &task.run {
            let line = line.replace("{who}", &who);
            let Some(catalog) = world.get_resource::<CommandCatalog>() else { return };
            match catalog.prepare_line(&line) {
                Ok(command) => {
                    let ask = AuthoredAsk::new("expedition", "road_task");
                    world.write_message(RunAuthoredCommand::prepared(&command, ask).in_room(room));
                }
                Err(why) => error!("an expedition cannot run `{line}`: {why:?}"),
            }
        }
    }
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
    spec: Option<&Expedition>,
) {
    if let Some(key) = trip.traveler.as_ref().filter(|_| !matches!(trip.phase, Phase::Returning | Phase::AtSite)) {
        let id = SimId::from_snapshot(key.clone());
        let traveling = world.resource::<Journeys>().records.get(&id).is_some_and(|road| {
            road.commitment.is_none() && spec.is_some_and(|s| s.helps_blocked_to.contains(&road.place))
        });
        if !trip.companions.contains(key) || !traveling {
            trip.companions.remove(key);
            trip.setback = Some(Setback::MemberUnavailable);
            if matches!(trip.phase, Phase::Finishing | Phase::Preparing) {
                trip.phase = Phase::TurnedBack;
                return;
            }
            trip.phase = Phase::Returning;
            trip.deadline = minute + leg_minutes;
        }
    }
    let setting_out = trip.phase == Phase::Preparing && minute >= trip.deadline;
    let accompanied = !trip.companions.is_empty();
    let road = spec.filter(|_| !accompanied).and_then(|spec| spec.open_road.as_ref());
    if let Some(road) = road.filter(|road| setting_out && holds(world, &road.when)) {
        for member in &mut trip.party {
            if let Some(stop) = road.stop.get(&member.resident) {
                member.rally = Some(stop.clone());
            }
        }
    }
    // A traveler in custody can return. Only a recorded death removes a
    // member from the count required at home. Keep the original roster.
    let fates = ambition_platformer2d_construction::PersistedFates::saved_in(world);
    let party: Vec<_> = trip
        .party
        .iter()
        .filter_map(|member| {
            let id = SimId::from_snapshot(member.occurrence.clone());
            if id.placement_key().is_some_and(|key| {
                fates.npc_fate(&key) == ambition_platformer2d_actor_spawn::RecordedFate::Dead
            }) {
                return None;
            }
            let here = traveler(world, rooms, live, &id);
            Some((member, id, here))
        })
        .collect();
    if party.len() != trip.party.len() {
        trip.setback = Some(Setback::Loss);
        if trip.phase != Phase::Returning {
            trip.phase = Phase::Returning;
            trip.deadline = minute + leg_minutes;
        }
    }
    // Keep enough health to survive the same damage on the way home. A party
    // that fights its way expects blows and mends between its fights: it goes
    // home when a member has a quarter of their health left.
    let fights = spec.is_some_and(|spec| spec.clears_the_road);
    let injury = party.iter().any(|(member, _, here)| {
        here.as_ref().is_some_and(|here| {
            let taken = here.damage.saturating_sub(member.damage);
            taken > 0 && if fights { here.health * 3 <= here.damage } else { taken >= here.health }
        })
    });
    // A guest's party mends as it goes: it does not leave the guest in a fight.
    let injury = injury && !(fights && accompanied);
    let missing = party.iter().any(|(_, _, here)| here.is_none());
    if trip.phase == Phase::Finishing {
        let (_, id, here) = &party[0];
        let body = here.as_ref().filter(|here| here.available).and_then(|here| here.body);
        if injury || trip.companions.is_empty() || minute >= trip.deadline
            || world.resource::<Journeys>().records.contains_key(id) || body.is_none()
        {
            trip.setback = Some(if injury { Setback::Injury } else { Setback::MemberUnavailable });
            trip.phase = Phase::TurnedBack;
            return;
        }
        if body.is_some_and(|body| finishing(world, body)) {
            return;
        }
        trip.phase = Phase::Preparing;
        trip.deadline = minute;
    }
    if trip.phase == Phase::Preparing {
        if injury || missing {
            trip.setback = Some(if injury { Setback::Injury } else { Setback::MemberUnavailable });
            trip.phase = Phase::TurnedBack;
            return;
        }
        if minute < trip.deadline {
            return;
        }
        let ready: Option<Vec<_>> = party.iter().map(|(member, id, here)| {
            let here = here.as_ref().filter(|here| here.available)?;
            let destination = room_of(rooms, member.first_stop()).filter(|dest| route_exists(rooms, &here.room, dest))?;
            Some((id, here, destination, member))
        }).collect();
        let Some(ready) = ready else {
            trip.setback = Some(Setback::MemberUnavailable);
            trip.phase = Phase::TurnedBack;
            return;
        };
        for (id, here, room, member) in ready {
            send(world, id.clone(), here, assigned_journey(name, room, member.first_stop(), &trip.brain));
        }
        trip.phase = if trip.party.iter().any(|m| m.rally.is_some()) { Phase::Approach } else { Phase::Outbound };
        trip.deadline = minute + leg_minutes;
        return;
    }
    if matches!(trip.phase, Phase::Approach | Phase::Gathering | Phase::Outbound | Phase::AtSite) && (injury || missing) {
        trip.setback = Some(if injury { Setback::Injury } else { Setback::MemberUnavailable });
        trip.phase = Phase::Returning;
        trip.deadline = minute + leg_minutes;
    }
    if trip.phase != Phase::Returning {
        let mut meeting = matches!(trip.phase, Phase::Approach | Phase::Gathering);
        if meeting && accompanied && trip.companions.iter().any(|guest| {
            let Some(here) = traveler(world, rooms, live, &SimId::from_snapshot(guest.clone())) else { return false };
            // The room before the site is past the meeting place, also when the
            // way home makes that place no farther from the site.
            if spec.and_then(|spec| room_of(rooms, spec.outbound_via.as_deref()?)).is_some_and(|room| room == here.room) {
                return true;
            }
            party.iter().any(|(member, _, _)| {
                let Some(mark) = member.rally.as_deref() else { return false };
                let Some(room) = room_of(rooms, mark) else { return false };
                if here.room == room {
                    return rooms.definition_by_id(room).and_then(|r| place_feet(r.spec(), mark, here.feet))
                        .is_some_and(|at| at.distance(here.feet) <= 480.0);
                }
                let distance = |from: &str| {
                    let to = room_of(rooms, &member.site)?;
                    rooms.route(rooms.room_index_by_id(from)?, rooms.room_index_by_id(to)?).map(|path| path.len())
                };
                matches!((distance(&here.room), distance(room)), (Some(a), Some(b)) if a < b)
            })
        }) {
            meeting = false;
            trip.phase = Phase::Outbound;
            trip.deadline = minute + leg_minutes;
            trip.site_ready_since = None;
        }
        let on_the_road = !meeting && trip.phase == Phase::Outbound;
        // A party that nobody sees passes the place of the fight: there is no
        // fight without a live room. With a guest it waits there for them.
        let fight = spec.filter(|_| on_the_road).and_then(|spec| spec.clears.as_ref())
            .filter(|fight| !holds(world, &fight.until))
            .filter(|fight| accompanied || fight.marks.values().next().and_then(|mark| room_of(rooms, mark))
                .is_some_and(|room| live.values().any(|body| live_room_spec_of(world, *body).is_some_and(|spec| spec.id == room))));
        let task = spec.and_then(|spec| road_task(world, rooms, live, trip, spec));
        // While the road is shut the others stand at the approach, clear of the
        // chest and of the door.
        let shut = spec.filter(|_| on_the_road)
            .and_then(|spec| Some((spec.outbound_via.as_ref()?, spec.next_road_task(world)?)))
            .and_then(|(wait_at, task)| Some((wait_at, room_of(rooms, &task.at)?)));
        // A guest in the room of the fight or at the site is past the approach.
        // The members then go straight to their marks: a leg to the approach
        // would end behind the guest, and out of sight they wait at its end.
        let guest_is_past = trip.companions.iter()
            .filter_map(|guest| traveler(world, rooms, live, &SimId::from_snapshot(guest.clone())))
            .any(|here| trip.party.iter().map(|member| &member.site)
                .chain(spec.and_then(|spec| spec.clears.as_ref()).into_iter().flat_map(|fight| fight.marks.values()))
                .any(|mark| room_of(rooms, mark) == Some(here.room.as_str())));
        let mut arrived = 0;
        let mut needed = 0;
        for (member, id, here) in &party {
            let own_task = task.as_ref().filter(|(_, who, _)| *who == member.resident).map(|(task, ..)| *task);
            let in_the_fight = fight
                .filter(|_| here.as_ref().is_none_or(|here| room_of(rooms, &member.site) != Some(here.room.as_str())))
                .and_then(|fight| fight.marks.get(&member.resident));
            let waits = shut.filter(|(_, room)| here.as_ref().is_some_and(|here| here.room == *room && (accompanied || here.body.is_some())))
                .filter(|_| own_task.is_none()).map(|(wait_at, _)| wait_at);
            let target = if meeting { member.first_stop() }
                else if let Some(wait_at) = waits { wait_at }
                else if let Some(task) = own_task { &task.at }
                else { in_the_fight.unwrap_or(&member.site) };
            let required = meeting || spec.is_none_or(|s| s.needs_at_site.is_empty() || s.needs_at_site.contains(&member.resident));
            if required { needed += 1; }
            let Some(here) = here.as_ref().filter(|here| here.available) else { continue };
            if world.resource::<Journeys>().records.get(id).is_some_and(|j| {
                j.commitment.as_deref() != Some(name) || j.place == target
            }) { continue; }
            // Keep a journey to the site once the member has passed the
            // approach. Each member can reach that room at a different time.
            let approach = spec.and_then(|s| s.outbound_via.as_deref())
                .filter(|_| !meeting && !guest_is_past && room_of(rooms, target) != Some(here.room.as_str()))
                .filter(|mark| room_of(rooms, mark) != Some(here.room.as_str()))
                // The room of the fight is past the approach.
                .filter(|_| !spec.and_then(|s| s.clears.as_ref()).is_some_and(|fight| {
                    fight.marks.values().any(|mark| room_of(rooms, mark) == Some(here.room.as_str()))
                }));
            if let Some(mark) = approach {
                if world.resource::<Journeys>().records.get(id).is_some_and(|j| j.place == mark) {
                    continue;
                }
                if let Some(room) = room_of(rooms, mark) {
                    send(world, id.clone(), here, assigned_journey(name, room, mark, &trip.brain));
                }
            } else if reached(rooms, here, target) {
                // `do_road_tasks` does the work of one who is at a task.
                if required && (meeting || *target == member.site) { arrived += 1; }
            } else if waits.is_some() && near(rooms, here, target, WAITING_ROOM) {
                // Five bodies do not stand on one mark.
            } else if let Some(room) = room_of(rooms, target).filter(|room| route_exists(rooms, &here.room, room)) {
                send(world, id.clone(), here, assigned_journey(name, room, target, &trip.brain));
            }
        }
        if trip.phase == Phase::Approach && arrived > 0 {
            trip.phase = Phase::Gathering;
            trip.deadline = minute + RALLY_WAIT_MINUTES;
        }
        if meeting && accompanied { return; }
        let late = trip.phase == Phase::Gathering && minute >= trip.deadline;
        if arrived == needed || late {
            let since = *trip.site_ready_since.get_or_insert(minute);
            if meeting {
                if late || minute >= since + RALLY_PAUSE_MINUTES {
                    trip.site_ready_since = None;
                    // From the stop on the open road, go on to the rally places.
                    if let Some((spec, road)) = spec.and_then(|spec| Some((spec, spec.open_road.as_ref()?))) {
                        let mut went_by_it = false;
                        for member in &mut trip.party {
                            if member.rally.is_some() && member.rally.as_ref() == road.stop.get(&member.resident) {
                                member.rally = spec.rally.get(&member.resident).cloned();
                                went_by_it = true;
                            }
                        }
                        if went_by_it && trip.party.iter().any(|member| member.rally.is_some()) {
                            trip.phase = Phase::Approach;
                            trip.deadline = minute + leg_minutes;
                            return;
                        }
                    }
                    trip.phase = Phase::Outbound;
                    trip.deadline = minute + leg_minutes;
                    trip.site_ready_since = None;
                }
                return;
            }
            if trip.phase == Phase::Outbound {
                trip.phase = Phase::AtSite;
                trip.deadline = minute + 2 * site_minutes;
            }
            trip.surveyed = minute >= since + site_minutes;
        } else {
            trip.site_ready_since = None;
        }
        if !trip.surveyed && (accompanied || minute < trip.deadline) {
            return;
        }
        if !trip.surveyed {
            trip.setback = Some(if trip.phase == Phase::AtSite {
                Setback::InterruptedSurvey
            } else {
                Setback::Route
            });
        }
        trip.phase = Phase::Returning;
        trip.deadline = minute + leg_minutes;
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
        let redirect = pending.is_none_or(|record| {
            record.commitment.as_deref() == Some(name) && record.place != member.home
        });
        if here.available && redirect {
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
    if all_home || (!accompanied && minute >= trip.deadline) {
        if !all_home && trip.setback.is_none() {
            trip.setback = Some(Setback::Route);
        }
        trip.phase = if all_home && trip.surveyed && trip.setback.is_none() {
            Phase::Returned
        } else {
            Phase::TurnedBack
        };
    }
}

const TRIP_INTERVAL: u32 = 15;

fn blocked_residents(
    residents: Query<(Entity, &SimId, &Journey), With<crate::life::Life>>,
    book: Res<LifeBook>,
    specs: ambition_platformer2d_world::rooms::LiveRoomSpecs,
) -> Vec<(SimId, Entity, String)> {
    let mut asks = Vec::new();
    for (body, id, journey) in &residents {
        if !journey.is_blocked() || journey.commitment.is_some() || !(1..=TRIP_INTERVAL).contains(&journey.wait) {
            continue;
        }
        let Some(here) = specs.spec_of(body) else { continue };
        if let Some((name, _)) = book.expeditions.iter().find(|(_, spec)| {
            spec.departure == Departure::GuardRequest && spec.helps_blocked_to.contains(&journey.place)
                && room_of(specs.rooms(), &spec.rendezvous) == Some(here.id.as_str())
        }) {
            asks.push((id.clone(), body, name.clone()));
        }
    }
    asks.sort_by(|a, b| a.0.cmp(&b.0));
    asks
}

/// Ask once in the last interval of a blocked leg. A trip with a party
/// already has a leader who decides when to turn back.
fn ask_on_the_road(world: &mut World) {
    use ambition_platformer2d_actor::body::journey::{JourneyOutcome, JourneyRefusal};
    let Ok(asks) = world.run_system_cached(blocked_residents) else { return };
    for (id, body, name) in asks {
        if world.resource::<LifeLedger>().companions_of(&id).next().is_some() {
            continue;
        }
        if matches!(request(world, &name, Some(&id)), CommandOutcome::Done) {
            let mut ledger = world.resource_mut::<LifeLedger>();
            ledger.expeditions.0.get_mut(&name).expect("admitted guard").traveler = Some(id.as_str().into());
        } else if let Some(mut journey) = world.get_mut::<Journey>(body) {
            journey.outcome = JourneyOutcome::Refused(JourneyRefusal::NoEscort);
        }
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
    if tick.0 % u64::from(TRIP_INTERVAL) != 0 || clock.day == 0 || cycle.day_length_s <= 0.0 {
        return;
    }
    let tick_now = tick.0;
    let day = clock.day;
    let hour = clock.hour(cycle);
    let minute = u64::from(day) * 1440 + (hour * 60.0) as u64;
    let active: Vec<_> = ledger
        .expeditions
        .0
        .iter()
        .filter(|(_, trip)| trip.active())
        .map(|(name, trip)| {
            let spec = book.expeditions.get(name);
            let (leg, site) = spec.map_or((120, 8), |spec| {
                (u64::from(spec.leg_minutes), u64::from(spec.site_minutes))
            });
            (name.clone(), trip.clone(), leg, site, spec.cloned())
        })
        .collect();
    let open: Vec<_> = book
        .expeditions
        .iter()
        .filter(|(name, spec)| {
            matches!(spec.departure, Departure::EveryDays(n) if n > 0 && day % n == 0)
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
    if world.get_resource::<Journeys>().is_some_and(|j| !j.records.is_empty()) {
        ask_on_the_road(world);
    }
    if active.is_empty() && open.is_empty() {
        return;
    }
    let Some(rooms) = session_world_component::<RoomSet>(world).cloned() else {
        return;
    };
    let live = live_bodies(world);
    let mends = tick_now % MEND_TICKS == 0;
    for (name, mut trip, leg_minutes, site_minutes, spec) in active {
        step(world, &rooms, &live, &name, &mut trip, minute, leg_minutes, site_minutes, spec.as_ref());
        set_company(world, &live, &trip, spec.as_ref());
        if trip.active() && trip.phase != Phase::Finishing && spec.as_ref().is_some_and(|spec| spec.clears_the_road) {
            let members: Vec<_> = trip.party.iter().filter_map(|m| live.get(&SimId::from_snapshot(m.occurrence.clone())).copied()).collect();
            let companions: Vec<_> = trip.companions.iter().filter_map(|id| live.get(&SimId::from_snapshot(id.clone())).copied()).collect();
            for &body in &members {
                ambition_platformer2d_actor::body::rally::keep_clearing_the_road(world, body, &members, &companions);
                if mends && !world.entity(body).contains::<Fighting>() {
                    if let Some(mut health) = world.get_mut::<BodyHealth>(body).filter(|h| h.alive() && h.current() < h.max()) {
                        health.heal(1);
                    }
                }
            }
        }
        let mut ledger = world.resource_mut::<LifeLedger>();
        if ledger.expeditions.0.get(&name) != Some(&trip) {
            ledger.expeditions.0.insert(name, trip);
        }
    }
    for (name, spec) in open {
        if let Some(trip) = admit(world, &rooms, &live, &name, &spec, day, minute, None) {
            renew_route(world, &spec);
            world
                .resource_mut::<LifeLedger>()
                .expeditions
                .0
                .insert(name, trip);
        }
    }
}
