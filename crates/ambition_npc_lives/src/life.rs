//! A life: a body that follows an authored plan (RADIANT-NPC-HTN).
//!
//! The executor of `docs/planning/engine/radiant-npc-planning.md`. A body
//! whose character has a row in the game's [`LifeBook`] gets a [`Life`]: its
//! domain's name and its own facts. The executor plans from those facts
//! through the planning contract (`ambition_life_planning::LifePlanner`; the
//! game's domains are `ambition_htn` ones, and the planner reads nothing
//! else), then carries the plan's steps out one at a time:
//!
//! - `go_to <place>` is a [`Visit`] to the place named in the body's room, and
//!   is done when the visit arrives. The room's own name is the room: a body
//!   already in it is there. `go_to <room>:<place>` names a place in a room;
//!   in another room it is a journey (`body/journey.rs`): the life holds while
//!   the journey is under way and plans again when it ends, and the same step
//!   is then a visit in the room the journey came to. A refused journey is a
//!   failed step (`unreachable:<room>:<place>`).
//! - `claim <thing>` takes the thing for this body alone, in its live room. A
//!   thing another body holds is a lost claim: the body lets go of what it
//!   held and plans again at once, from what it now sees.
//! - `release <thing>` lets go of it.
//! - `sit` uses the claimed seat at the body's feet. Face the seat's named
//!   focus and keep the claim until the body gets up or leaves the seat.
//! - `say <topic>` speaks the line the life authors for the topic (a speech
//!   bubble over the body). A topic with no line stops the plan.
//! - a verb the book declares in `holds` (`use`, `rest`) holds the body at
//!   its task for that many hours (0: done the tick it starts). It is a
//!   timed task, not an interaction with a world object.
//! - any other verb stops the plan (`LifeStop::Unsupported`): it is never
//!   counted as done. Content validation refuses such a domain first.
//!
//! **When it plans.** On each new hour of the day; at once after a lost
//! claim; and when its plan is spent and something it observes has changed
//! since it planned (the bench it found taken is free again). A plan replaced
//! lets go of what the body held.
//!
//! **Interrupts.** A body a conversation holds stops its plan (it lets go of
//! its claim and its walk) and plans again when the conversation ends. A step
//! that fails (no route to its place, a place the room no longer names) plans
//! again at once, and the failure becomes a fact the domain can read:
//! `unreachable:<place>` or `absent:<place>`, kept until the next hour. The
//! reason is the life's `because`. The same failure twice in a row waits for
//! the next hour, so a domain that ignores the fact does not plan every tick.
//!
//! **What it knows.** Its own facts; the facts its author owns (its hours),
//! read from the book each time it plans and never kept as the body's own, so
//! no fact a body carries holds an hour the book no longer states; and the
//! facts its row says it observes in the world, read when it plans: whether a thing is free (no other body
//! in the room holds it) and whether a character is present (in the room).
//! When a step is done its effects become the body's facts, so the next plan
//! starts from what the body did, not from what it planned. A step that
//! cannot be carried out (a place the room does not name, a place no route
//! gets to) stops the plan with the reason.
//!
//! Bodies are looked at in the order of their character ids, so which of two
//! bodies takes a thing first is a fact of the cast, not of query order.
//!
//! **Offscreen.** A body in a room that is not live is not simulated. The
//! [`LifeLedger`] keeps each character's facts and the hour it last planned
//! while its body is live. When the body returns, each missed hour can
//! complete local placement and timed steps within that hour's capacity.
//!
//! Rollback state: the plan, how far it is, the facts and the claim. The
//! planner is not: it runs on the tick a plan is asked for, from the restored
//! facts, so a replay plans the same steps.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ambition_characters::actor::CharacterForm;
use ambition_life_planning::{Facts, Refusal, Step};
use ambition_persistence::save::AmbitionGameSave;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRooms};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_platformer2d_world::rooms::{LiveRoomSpecs, RoomSet, RoomSpec};
use bevy::ecs::change_detection::DetectChanges as _;
use bevy::prelude::{Commands, Component, Entity, In, Local, Query, Res, ResMut, Resource, Without, World};

use ambition_platformer2d_actor::body::visit::{Visit, VisitOutcome, VisitOwner};
use ambition_platformer2d_actor::body::prop_contacts::{PropContacts, face_point, in_reach};
use crate::seating::{self, FurnitureUse, FurnitureBody, Posture};

/// The planning contract's types, so a reader of a [`Life`] or a game
/// publishing a [`LifeBook`] needs no second crate. The executor names no
/// planning algorithm: a domain is any [`LifePlanner`] (an HTN is one).
pub use ambition_life_planning::{LifePlanner, Value};

/// The verb that sends a body to a place.
pub const GO_TO: &str = "go_to";
/// The verb that takes a thing for one body alone.
pub const CLAIM: &str = "claim";
/// The verb that lets a claimed thing go.
pub const RELEASE: &str = "release";
/// The verb that speaks a line the life authors.
pub const SAY: &str = "say";
/// The verb that seats a body at its claimed place.
pub const SIT: &str = "sit";
/// The verb that lies down at a claimed bed.
const SLEEP: &str = "sleep";
/// The verb that uses a work contact on a claimed prop.
const WORK: &str = "work";
pub(crate) const PLAY: &str = "play";
/// The verbs the executor carries out itself; any other must be a declared
/// hold.
pub const ENGINE_VERBS: [&str; 4] = [GO_TO, CLAIM, RELEASE, SAY];

/// Every authored life, published by the game from its content outside the
/// tick. Lives are keyed by the character id of the body that lives them.
#[derive(Resource, Clone, Debug, Default)]
pub struct LifeBook {
    /// The members and the duration in hours of each request.
    pub calls: BTreeMap<String, (BTreeSet<String>, u32)>,
    /// The speed for a resident with time to walk to the next task.
    pub stroll: Option<f32>,
    /// The planners lives plan with, by domain name.
    pub domains: BTreeMap<String, Arc<dyn LifePlanner>>,
    pub lives: BTreeMap<String, LifeSpec>,
    /// Brain presets for residents that can start a journey while dormant.
    pub dormant_brains: BTreeMap<String, String>,
    pub expeditions: BTreeMap<String, crate::expedition::Expedition>,
    pub gatherings: BTreeMap<String, crate::gathering::Gathering>,
    pub offices: BTreeMap<String, crate::office::Office>,
    /// How long a verb holds a body at its task (hours of the day).
    pub holds: BTreeMap<String, f32>,
    /// The rows that are gestures. Every other row is a state, and loops.
    pub gestures: BTreeMap<String, Gesture>,
    /// Room names, seat points, and the focus point for each seat.
    pub seats: BTreeMap<String, BTreeMap<String, String>>,
    pub instruments: BTreeMap<String, crate::performance::Instrument>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LifeSpec {
    pub domain: String,
    pub active_after_flag: Option<String>,
    /// The life waits while the save holds the first flag and not the second:
    /// the story has the person somewhere.
    pub away_between: Option<(String, String)>,
    /// The domain can complete supported past activities on re-entry.
    pub retrospective: bool,
    /// Allow missed hours to use current presence in the room.
    pub reconstruct_presence: bool,
    /// The facts a body starts with (what it has done: `ate`).
    pub facts: Facts,
    /// The facts the author owns (its hours): written into the body's facts
    /// each time it plans, from the book as it is then.
    pub authored: Facts,
    /// The body's own facts that each day starts from again: on the first
    /// plan of a new day each takes this value (`ate` is false at breakfast).
    pub daily: Facts,
    /// What the body says for each `say` topic.
    pub lines: BTreeMap<String, String>,
    /// Facts read from the world when the body plans, by fact name.
    pub observes: BTreeMap<String, Observation>,
    /// Animation rows for this body's timed activities, by task or by verb. The
    /// row of the task is used first.
    pub activity_rows: BTreeMap<String, String>,
    /// The end hour for tasks that must finish at the close of their window.
    pub activity_ends: BTreeMap<String, i64>,
    pub activity_calls: BTreeMap<String, String>,
    /// The look the resident wears (a catalog row that is a form of the
    /// character). `None` keeps the character's own look.
    pub wears: Option<String>,
}

impl LifeBook {
    /// What the current activity looks like. The row `idle` is no pose: the
    /// body stands as a body with nothing to do stands.
    pub(crate) fn activity_pose<'a>(
        &'a self,
        character: &str,
        life: &Life,
        clock: &ambition_time::DayClock,
        cycle: &ambition_time::DayCycle,
    ) -> Option<ActivityPose<'a>> {
        let step = life.steps.first()?;
        let verb = &step.action.verb;
        let spec = self.lives.get(character)?;
        let row = spec.activity_rows.get(&step.task).or_else(|| spec.activity_rows.get(verb))?;
        let now = day_seconds(clock, cycle);
        match life.doing {
            Doing::Holding { until } if now < until => {
                // A task that lasts to the end of its window has no length of
                // its own: its row loops from the same time a day before.
                let length = if spec.activity_ends.contains_key(&step.task) {
                    f64::from(cycle.day_length_s)
                } else {
                    hold_seconds(*self.holds.get(verb)?, cycle)
                };
                self.pose_at(row, (now - until + length).max(0.0) as f32)
            }
            _ => None,
        }
    }

    /// `row`, `elapsed` seconds into the activity.
    pub(crate) fn pose_at<'a>(&self, row: &'a str, elapsed: f32) -> Option<ActivityPose<'a>> {
        if row == IDLE {
            return None;
        }
        let Some(gesture) = self.gestures.get(row) else {
            return Some(ActivityPose { row, playing: Some((elapsed, true)), company: false });
        };
        let since = elapsed - GESTURE_AFTER;
        let into = since.rem_euclid(gesture.every);
        Some(ActivityPose {
            row,
            playing: (since >= 0.0 && into < gesture.lasts).then_some((into, gesture.loops)),
            company: gesture.company,
        })
    }
}

/// The row of a body with nothing to do.
const IDLE: &str = "idle";
/// How long a body stands at a place before its first gesture (s).
const GESTURE_AFTER: f32 = 0.8;

/// A row that is a gesture and not a state: the body makes it, stands, and
/// makes it again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gesture {
    /// How long one gesture is (s).
    pub lasts: f32,
    /// From the start of one to the start of the next (s).
    pub every: f32,
    /// The row goes round for as long as the gesture is. If not, it holds its end.
    pub loops: bool,
    /// It is made to somebody. A body alone does not make it.
    pub company: bool,
}

/// How an activity looks now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ActivityPose<'a> {
    pub row: &'a str,
    /// The time in the row, and if it loops. `None`: the body stands between
    /// two gestures.
    pub playing: Option<(f32, bool)>,
    pub company: bool,
}

/// A fact the world states, read when a body plans.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Observation {
    /// No other body in the room holds a claim on this thing.
    Free(String),
    /// A body of this character is in the room.
    Present(String),
    /// This body is in the named room.
    InRoom(String),
    /// This body is in the room of the named anchor.
    AtPlace(String),
    /// The resident starts with this fact.
    Knows(String),
    /// The resident saw this person take harm.
    WitnessedHarm(String),
    /// It rains in this climate in the hour that the body plans.
    Raining(String),
    Called(String),
}

/// Whether it rains in `climate` in the hour `at` (day * 24 + hour). Rain
/// begins and ends on the hour, so the middle of the hour answers for it.
fn raining(
    climates: Option<&ambition_time::weather::Climates>,
    cycle: &ambition_time::DayCycle,
    save: Option<&AmbitionGameSave>,
    climate: &str,
    at: i64,
) -> bool {
    let (Some(climates), Ok(day)) = (climates, u32::try_from(at.div_euclid(24))) else { return false };
    if !climates.0.contains_key(climate) {
        bevy::log::warn_once!("a life plans for the rain of `{climate}`, which is no climate of this game");
        return false;
    }
    let clock = ambition_time::DayClock { day, ..ambition_time::DayClock::at_hour(cycle, at.rem_euclid(24) as f32 + 0.5) };
    let flags = save.into_iter().flat_map(|save| save.data().active_flags());
    climates.sample(climate, &clock, cycle, None, flags).0.rain > 0.0
}

/// Each character's life as its body last lived it: what it knows, and the
/// hour it last planned in. Session state, and rollback state.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct LifeLedger {
    pub calls: crate::performance::Calls,
    pub(crate) musicians: BTreeSet<String>,
    pub(crate) on_stage: BTreeSet<String>,
    pub rows: BTreeMap<String, LedgerRow>,
    pub(crate) dormant_hour: Option<(u32, i64)>,
    /// Residents that were still traveling when this hour started.
    dormant_deferred: BTreeMap<String, SimId>,
    /// The residents that the story took away and has not given back a life.
    away: std::collections::BTreeSet<String>,
    pub(crate) expeditions: crate::expedition::ExpeditionLog,
    pub(crate) gatherings: crate::gathering::GatheringLog,
    pub(crate) offices: crate::office::OfficeLog,
    /// The hours offscreen catch-ups have booked each thing for, by (room
    /// definition id, thing, day * 24 + hour): a body that comes back on a
    /// later tick, or into a room built again, books against what the bodies
    /// before it booked (`plan_an_hour_away`). By the room's definition,
    /// not its live instance, which a rebuild changes. Hours older than the
    /// longest catch-up are forgotten. In the save (v8,
    /// `PersistedBooking`). A live body's hold books here too, for the time
    /// held (`book_the_hold`).
    pub bookings: BTreeMap<(String, String, i64), f32>,
    /// Each booking a body made from a live room within the rewind horizon:
    /// the room and tick, the key, the hours added (SIMULATION-ISLANDS
    /// ISL-2c). The bookings are shared by rooms, so a rewind of one room
    /// subtracts only what its bodies added after the saved tick, and its
    /// replay books again what it books again
    /// ([`retract_room_bookings`]).
    pub room_bookings: Vec<(ambition_platformer2d_shared_tangle::lifecycle::RoomWrite, (String, String, i64), f32)>,
}

impl LifeLedger {
    /// A value checksum of the ledger, by its text as [`Life::probe`] is.
    pub fn probe(&self) -> u64 {
        let text = format!("{self:?}");
        ambition_platformer2d_core::snapshot::checksum_bytes(text.as_bytes())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LedgerRow {
    pub facts: Facts,
    pub planned_in: Option<(u32, i64)>,
}

/// The most hours one catch-up plans: a week. A longer absence plans its last
/// week; what the days before it would have set is not known.
const CATCH_UP_HOURS: i64 = 24 * 7;

/// What a body is doing with its life. Serializable for a networked guest,
/// which is sent the host's (`ambition_hosted_world`).
#[derive(Component, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Life {
    pub domain: String,
    pub facts: Facts,
    /// The (day, hour) the plan was made in. A new hour is a new plan.
    pub planned_in: Option<(u32, i64)>,
    /// The plan's steps still to do; the first is under way.
    pub steps: Vec<Step>,
    pub doing: Doing,
    /// The thing this body holds a claim on, in its live room.
    pub claim: Option<String>,
    /// How many plans this body has made.
    pub revision: u32,
    /// Why the last plan stopped short of its end, for an inspector and a
    /// line of dialogue. `None` while it runs, and once it ends.
    pub stopped: Option<LifeStop>,
    /// Why this plan was made when the clock did not ask for one: the stop
    /// that cut the last plan short ("the bench was taken"). `None` for a
    /// plan of a new hour, or one made because something seen changed.
    pub because: Option<LifeStop>,
    /// The body came with its room: the hour it is in, and the hours away,
    /// are not yet caught up.
    pub returning: bool,
    /// Where the body is to be put, once (the last place its schedule sent it
    /// while it was away).
    pub put_at: Option<ae::Vec2>,
    /// The thing this body has held since when (seconds of the clock since
    /// day 0), not yet booked: the time is booked when the hold ends, and at
    /// each turn of the hour, so a body catching up an hour away finds it
    /// taken for as long as this one held it (`book_the_hold`).
    pub held: Option<(String, f64)>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Doing {
    /// Between plans, or the plan is spent.
    Idle,
    /// The first step starts on the next look.
    Starting,
    /// Walking to this place on a visit.
    GoingTo(ae::Vec2),
    /// At the task until this time (seconds of the clock since day 0).
    Holding { until: f64 },
    /// Using furniture from entry to exit.
    Sitting,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LifeStop {
    /// The book has no domain of this name.
    NoDomain(String),
    /// No decomposition of the domain's root holds for these facts.
    NoPlan,
    OverBudget,
    /// The room names no place of this name.
    NoPlace(String),
    /// No route gets the body to this place.
    NoRoute(String),
    /// The body could not complete the route after its permitted retries.
    ExecutionFailed(String),
    /// Another body holds this thing.
    Taken(String),
    /// Something outside the plan stopped it (a conversation).
    Interrupted(String),
    /// A step's verb is not one the executor carries out or the book holds.
    Unsupported(String),
    /// A `say` topic the life authors no line for.
    NothingToSay(String),
    /// The body cannot use this slot.
    FurnitureUnavailable(String),
}

impl LifeStop {
    /// A stop that plans again at once, rather than at the next hour.
    fn replans(&self) -> bool {
        matches!(self, Self::NoRoute(_) | Self::ExecutionFailed(_) | Self::NoPlace(_) | Self::FurnitureUnavailable(_) | Self::Interrupted(_))
    }

    /// The fact a failed step leaves for the next plan.
    fn fact(&self) -> Option<String> {
        match self {
            Self::NoRoute(place) | Self::ExecutionFailed(place) | Self::FurnitureUnavailable(place) => Some(format!("{UNREACHABLE}{place}")),
            Self::NoPlace(place) => Some(format!("{ABSENT}{place}")),
            _ => None,
        }
    }
}

/// The fact a place no route got to leaves (`unreachable:<place>`).
pub const UNREACHABLE: &str = "unreachable:";
/// The fact a place the room no longer names leaves (`absent:<place>`).
pub const ABSENT: &str = "absent:";
/// The reason a conversation gives an interrupted plan.
pub const CONVERSATION: &str = "conversation";

impl Life {
    pub(crate) fn uses_slot(&self, verb: &str, slot: &str) -> bool {
        self.claim.as_deref() == Some(slot) && self.steps.first().is_some_and(|step| {
            step.action.verb == verb && step.action.target.as_deref() == Some(slot)
        })
    }


    pub fn new(spec: &LifeSpec) -> Self {
        Self {
            domain: spec.domain.clone(),
            facts: spec
                .facts
                .iter()
                .chain(&spec.daily)
                .chain(&spec.authored)
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
            planned_in: None,
            steps: Vec::new(),
            doing: Doing::Idle,
            claim: None,
            revision: 0,
            stopped: None,
            because: None,
            returning: false,
            put_at: None,
            held: None,
        }
    }

    /// The life of a body built again, from its row in the ledger.
    pub fn returning(spec: &LifeSpec, row: &LedgerRow) -> Self {
        let mut life = Self::new(spec);
        life.facts = row.facts.clone();
        life.facts.extend(spec.authored.iter().map(|(name, value)| (name.clone(), value.clone())));
        life.planned_in = row.planned_in;
        life.returning = true;
        life
    }

    /// The task under way, if any.
    pub fn task(&self) -> Option<&Step> {
        self.steps.first()
    }

    /// One number for the life, for the rollback probe. Each part is printed
    /// by a derive over ordered maps and vectors, so the text, and the
    /// number, are the same on every peer.
    pub fn probe(&self) -> u64 {
        let text = format!("{self:?}");
        ambition_platformer2d_core::snapshot::checksum_bytes(text.as_bytes())
    }
}

/// Give each resident whose character has a life in the book its life, and the
/// look it wears. A resident is a body placed in the world: a body that the
/// simulation made (a boss's minion) can be the same character, and it has no
/// hours to keep. Inside the timeline: a function of the world, so a replay
/// gives it on the same tick.
pub fn attach_lives(
    mut commands: Commands,
    book: Res<LifeBook>,
    mut ledger: ResMut<LifeLedger>,
    save: Option<Res<AmbitionGameSave>>,
    specs: LiveRoomSpecs,
    bodies: Query<
        (Entity, &CharacterForm, Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>),
        // The match owns the schedule and costume of each seat.
        (Without<Life>, Without<ambition_platformer2d_shared_tangle::markers::MatchSeat>),
    >,
    living: Query<(Entity, &CharacterForm), bevy::prelude::With<Life>>,
) {
    use ambition_platformer2d_shared_tangle::construction::SpawnOrigin;
    // The story takes a person away from a routine; the ledger keeps the row.
    for (name, spec) in book.lives.iter().filter(|(_, spec)| spec.away_between.is_some()) {
        if !ledger.away.contains(name) && !life_is_active(spec, save.as_deref()) {
            ledger.away.insert(name.clone());
        }
    }
    for (body, worn) in &living {
        if book.lives.get(worn.id()).is_some_and(|spec| spec.away_between.is_some() && !life_is_active(spec, save.as_deref())) {
            // The errand of the life goes with it. A scene's errand stays.
            commands.entity(body).queue(|mut body: bevy::prelude::EntityWorldMut| {
                body.remove::<Life>();
                if body.get::<Visit>().is_some_and(|visit| matches!(visit.owner, VisitOwner::Life { .. })) {
                    body.remove::<Visit>();
                }
            });
        }
    }
    for (body, worn, origin) in &bodies {
        if matches!(origin, Some(SpawnOrigin::Dynamic { .. })) {
            continue;
        }
        if let Some(spec) = book.lives.get(worn.id()) {
            if !life_is_active(spec, save.as_deref()) || specs.spec_of(body).is_some_and(|room| room.metadata.gallery) {
                continue;
            }
            let gives_back = ledger.away.contains(worn.id()) && ledger.away.remove(worn.id());
            let row = ledger.rows.get(worn.id());
            let mut life = row.map_or_else(|| Life::new(spec), |row| Life::returning(spec, row));
            // A room that opens has its residents where their hour has them.
            // A life that a story flag turns on can start in a live room:
            // that body walks.
            let story_starts_it = gives_back || (spec.active_after_flag.is_some() && row.is_none());
            life.returning = !story_starts_it || (row.is_some() && spec.retrospective);
            if !life.returning {
                // It plans on its first look, whatever hour it last planned in.
                life.stopped = Some(LifeStop::Interrupted(DIRECTION.into()));
            }
            commands.entity(body).insert(life);
            if let Some(look) = &spec.wears {
                commands.entity(body).insert(ambition_characters::actor::WornSkin(look.as_str().into()));
            }
        }
    }
}

fn life_is_active(spec: &LifeSpec, save: Option<&AmbitionGameSave>) -> bool {
    let holds = |flag: &str| save.is_some_and(|save| save.data().flag(flag));
    spec.active_after_flag.as_deref().is_none_or(holds)
        && spec.away_between.as_ref().is_none_or(|(left, back)| !holds(left) || holds(back))
}

/// Keep each living body's facts and plan hour in the ledger.
pub fn keep_life_ledger(mut ledger: ResMut<LifeLedger>, bodies: Query<(&Life, &CharacterForm)>) {
    for (life, worn) in &bodies {
        if life.returning {
            continue;
        }
        // Compared in place: a row is cloned, and the ledger written (so
        // marked changed), only on a tick its life changed.
        let same = ledger
            .rows
            .get(worn.id())
            .is_some_and(|row| row.planned_in == life.planned_in && row.facts == life.facts);
        if !same {
            ledger
                .rows
                .insert(worn.id().to_string(), LedgerRow { facts: life.facts.clone(), planned_in: life.planned_in });
        }
    }
}

/// Put each body that came back at the last place its schedule sent it.
pub fn put_returning_lives(
    mut bodies: Query<(&mut Life, ae::BodyClusterQueryData, &mut ae::movement::MotionModel)>,
) {
    for (mut life, mut cluster, mut model) in &mut bodies {
        let Some(place) = life.put_at.take() else { continue };
        let mut clusters = cluster.as_clusters_mut();
        // The place is a point over the floor; the body stands on it.
        let half = clusters.kinematics.size().y * 0.5;
        let center = ae::Vec2::new(place.x, place.y - half);
        ae::movement::transit_body(&mut model, &mut clusters, center, ae::movement::TransitVelocity::Zero);
    }
}

/// Who holds what, and who is where, as the executor reads it this tick. It
/// is updated as each body claims or lets go, so a later body sees an earlier
/// one's claim on the same tick.
struct RoomFacts<'a> {
    called: &'a dyn Fn(&str, i64) -> Option<i64>,
    claims: BTreeMap<(Option<LiveRoomInstance>, String), Entity>,
    present: &'a dyn Fn(Option<LiveRoomInstance>, &str) -> bool,
    /// Whether it rains in a climate in an hour (day * 24 + hour).
    raining: &'a dyn Fn(&str, i64) -> bool,
    /// The hour it is (day * 24 + hour).
    hour: i64,
    /// Lines spoken this tick: the room, where the bubble goes, the line.
    said: Vec<(Option<LiveRoomInstance>, Entity, ae::Vec2, String)>,
    /// The hours an hour away (day * 24 + hour) already has each thing held,
    /// by the bodies that caught up before this one, on this tick or an
    /// earlier one ([`LifeLedger::bookings`]), by the room's definition id.
    booked: BTreeMap<(Option<String>, String, i64), f32>,
    /// What this tick added to `booked`, and from which live room: the
    /// ledger logs it, so a rewind of that room can take it back.
    added: Vec<(Option<LiveRoomInstance>, (Option<String>, String, i64), f32)>,
}

/// A tick's bookings, from the ledger's.
fn booked_from(bookings: &BTreeMap<(String, String, i64), f32>) -> BTreeMap<(Option<String>, String, i64), f32> {
    bookings.iter().map(|((place, thing, at), hours)| ((Some(place.clone()), thing.clone(), *at), *hours)).collect()
}

/// Book the time a live body has held a thing: `held` is what it held and
/// since when, `claim` what it holds now, `now` the clock (seconds since day
/// 0). The time is booked when the hold ends (the claim let go or changed),
/// and up to the hour's start when the hour turns, so the ledger is written
/// at those moments and not every tick. A body catching up an hour away then
/// finds the thing taken for as long as this one held it, not for the whole
/// hour.
fn book_the_hold(
    held: &mut Option<(String, f64)>,
    claim: Option<&str>,
    place: Option<&str>,
    now: f64,
    day_length_s: f64,
    booked: &mut BTreeMap<(Option<String>, String, i64), f32>,
) -> Vec<((Option<String>, String, i64), f32)> {
    let mut added = Vec::new();
    if day_length_s <= 0.0 {
        return added;
    }
    let hour_s = day_length_s / 24.0;
    let hour_of = |at: f64| (at / hour_s).floor() as i64;
    if let Some((thing, since)) = held.clone() {
        let ended = claim != Some(thing.as_str());
        if ended || hour_of(since) < hour_of(now) {
            let until = if ended { now } else { hour_of(now) as f64 * hour_s };
            if let Some(place) = place {
                let mut hour = hour_of(since);
                while (hour as f64) * hour_s < until {
                    let from = since.max(hour as f64 * hour_s);
                    let to = until.min((hour + 1) as f64 * hour_s);
                    if to > from {
                        let key = (Some(place.to_string()), thing.clone(), hour);
                        let hours = ((to - from) / hour_s) as f32;
                        *booked.entry(key.clone()).or_insert(0.0) += hours;
                        added.push((key, hours));
                    }
                    hour += 1;
                }
            }
            *held = (!ended).then(|| (thing, until));
        }
    }
    if held.is_none() {
        *held = claim.map(|thing| (thing.to_string(), now));
    }
    added
}

/// The bookings the ledger keeps after a tick at hour `now` (day * 24 +
/// hour): those of a place, and of an hour a catch-up can still reach.
fn bookings_to_keep(facts: &RoomFacts, now: i64) -> BTreeMap<(String, String, i64), f32> {
    let oldest = now - CATCH_UP_HOURS - 1;
    facts
        .booked
        .iter()
        .filter(|((_, _, at), _)| *at >= oldest)
        .filter_map(|((place, thing, at), hours)| Some(((place.clone()?, thing.clone(), *at), *hours)))
        .collect()
}

impl RoomFacts<'_> {
    fn observe(&self, look: &Look, observation: &Observation) -> Value {
        match observation {
            Observation::Free(thing) => {
                Value::Bool(self.claims.get(&(look.room, thing.clone())).is_none_or(|holder| *holder == look.body))
            }
            Observation::Present(character) => Value::Bool((self.present)(look.room, character)),
            Observation::InRoom(place) => Value::Bool(look.place.as_ref() == Some(place)),
            Observation::AtPlace(anchor) => Value::Bool(look.rooms.and_then(|rooms| rooms.anchor_room(anchor))
                .is_some_and(|room| look.place.as_deref() == Some(room))),
            Observation::Knows(fact) => Value::Bool(look.social.is_some_and(|(book, _, resident)| book.knows(resident, fact))),
            Observation::WitnessedHarm(person) => Value::Bool(look.social.is_some_and(|(_, memory, resident)| memory.witnessed(resident, person, false))),
            Observation::Called(stage) => Value::Bool((self.called)(stage, self.hour).is_some()),
            Observation::Raining(climate) => Value::Bool((self.raining)(climate, self.hour)),
        }
    }

    fn booked(&self, place: Option<&str>, thing: &str, at: i64) -> f32 {
        self.booked.get(&(place.map(str::to_string), thing.to_string(), at)).copied().unwrap_or(0.0)
    }

    fn release(&mut self, body: Entity, room: Option<LiveRoomInstance>, life: &mut Life) {
        if let Some(thing) = life.claim.take() {
            let key = (room, thing);
            if self.claims.get(&key) == Some(&body) {
                self.claims.remove(&key);
            }
        }
    }
}

/// Start cross-room travel from a dormant resident's current plan.
/// A live body executes the rest of the plan when its room opens.
pub fn start_dormant_lives(world: &mut World) {
    use ambition_platformer2d_actor::body::journey::{canonical_occurrence, send_unseen, whereabouts_of, Journeys, Whereabouts};
    use ambition_platformer2d_shared_tangle::lifecycle::{session_world_component, AuthoredOccurrences};
    use bevy::prelude::With;

    let Some(book) = world.get_resource::<LifeBook>() else { return };
    if book.dormant_brains.is_empty() {
        return;
    }
    let (Some(clock), Some(cycle), Some(ledger)) = (
        world.get_resource::<ambition_time::DayClock>(),
        world.get_resource::<ambition_time::DayCycle>(),
        world.get_resource::<LifeLedger>(),
    ) else { return };
    if clock.day == 0 || cycle.day_length_s <= 0.0 {
        return;
    }
    let hour = clock.hour(cycle).floor() as i64;
    let minute = crate::performance::minute(clock, cycle);
    let now = (clock.day, hour);
    let new_hour = ledger.dormant_hour != Some(now);
    let candidates: Vec<_> = if new_hour {
        let names: Vec<_> = book.dormant_brains.keys().cloned().collect();
        let mut ledger = world.resource_mut::<LifeLedger>();
        ledger.dormant_hour = Some(now);
        ledger.dormant_deferred.clear();
        names.into_iter().filter_map(|name| {
            let id = canonical_occurrence(world, &name).ok()?;
            Some((name, id))
        }).collect()
    } else {
        let journeys = world.resource::<Journeys>();
        ledger.dormant_deferred.iter()
            .filter(|(_, id)| !journeys.records.contains_key(*id))
            .map(|(name, id)| (name.clone(), id.clone())).collect()
    };
    if candidates.is_empty() {
        return;
    }
    let mut live_bodies = world.query_filtered::<&SimId, With<ae::BodyKinematics>>();
    let live = live_bodies.iter(world).cloned().collect::<BTreeSet<_>>();
    for (name, id) in candidates {
        if !new_hour {
            world.resource_mut::<LifeLedger>().dormant_deferred.remove(&name);
        }
        if live.contains(&id) {
            // A live body plans for itself. One that walks out of its room on a
            // journey plans here, when it gets there.
            if world.resource::<Journeys>().records.contains_key(&id) {
                world.resource_mut::<LifeLedger>().dormant_deferred.insert(name, id);
            }
            continue;
        }
        if world.resource::<Journeys>().records.contains_key(&id) {
            world.resource_mut::<LifeLedger>().dormant_deferred.insert(name, id);
            continue;
        }
        let Some(rooms) = session_world_component::<RoomSet>(world) else { continue };
        let Some(occurrences) = world.get_resource::<AuthoredOccurrences>() else { continue };
        let Whereabouts::At { room, .. } = whereabouts_of(occurrences, rooms, &id) else { continue };
        let book = world.resource::<LifeBook>();
        let Some(spec) = book.lives.get(&name) else { continue };
        if !life_is_active(spec, world.get_resource::<AmbitionGameSave>()) {
            continue;
        }
        let ledger = world.resource::<LifeLedger>();
        if ledger.expeditions.commits(&name) {
            continue;
        }
        let prior = ledger.rows.get(&name);
        let mut facts = prior.map_or_else(|| spec.facts.clone(), |prior| prior.facts.clone());
        if prior.and_then(|prior| prior.planned_in).is_none_or(|(day, _)| day != now.0) {
            facts.extend(spec.daily.clone());
        }
        facts.retain(|name, _| !name.starts_with(ABSENT) && !name.starts_with(UNREACHABLE));
        facts.extend(spec.authored.clone());
        facts.insert("hour".into(), Value::Int(hour));
        facts.insert(WEEKDAY.into(), weekday(now.0.into()));
        let social = world.get_resource::<crate::social::SocialBook>();
        for (key, observation) in &spec.observes {
            let known = match observation {
                Observation::InRoom(place) => &room == place,
                Observation::AtPlace(anchor) => rooms.anchor_room(anchor) == Some(room.as_str()),
                Observation::Knows(fact) => social.is_some_and(|book| book.knows(&name, fact)),
                Observation::WitnessedHarm(person) => world
                    .get_resource::<ambition_platformer2d_actor::body::witnesses::ResidentWitnesses>()
                    .is_some_and(|witnesses| witnesses.witnessed(&name, person, false)),
                Observation::Called(stage) => world.resource::<LifeLedger>().calls.get(stage).is_some_and(|call| call.active(minute)),
                Observation::Raining(climate) => raining(
                    world.get_resource(), world.resource(), world.get_resource(), climate, i64::from(now.0) * 24 + hour,
                ),
                Observation::Free(_) | Observation::Present(_) => {
                    facts.remove(key);
                    continue;
                }
            };
            facts.insert(key.clone(), Value::Bool(known));
        }
        let Some(planner) = book.domains.get(&spec.domain) else { continue };
        let Ok(plan) = planner.plan(&facts) else { continue };
        let Some(step) = plan.first().filter(|step| step.action.verb == GO_TO) else { continue };
        let Some(place) = step.action.target.as_deref() else { continue };
        let destination = if let Some(anchor) = place.strip_prefix('@') {
            let Some(destination) = rooms.anchor_room(anchor) else {
                bevy::log::warn!("routine of `{name}` waits in `{room}`: destination `{place}` is missing or ambiguous");
                continue;
            };
            (destination != room).then_some((destination, place))
        } else {
            elsewhere(place, Some(&room))
        };
        let Some((destination, place)) = destination else { continue };
        let Some(brain) = book.dormant_brains.get(&name).cloned() else { continue };
        let (destination, place) = (destination.to_owned(), place.to_owned());
        let _ = send_unseen(world, id, &destination, &place, &brain, None);
    }
}

/// What one body is looked at with this tick.
struct Look<'a> {
    body: Entity,
    room: Option<LiveRoomInstance>,
    /// The id of the room's definition: the place an offscreen booking is
    /// kept under.
    place: Option<String>,
    rooms: Option<&'a RoomSet>,
    social: Option<(&'a crate::social::SocialBook, &'a ambition_platformer2d_actor::body::witnesses::ResidentWitnesses, &'a str)>,
    here: ae::Vec2,
    /// The feet of a body that can use a prop, and whether the body is still.
    ready: Option<(ae::Vec2, bool)>,
    /// The body is off the floor: it was just put at its place.
    falls: bool,
    chair: Option<&'a FurnitureUse>,
    playing: Option<&'a crate::performance::PlayingItem>,
    /// Where a speech bubble over the body goes.
    speaks_at: ae::Vec2,
    visit: Option<&'a Visit>,
    spec: Option<&'a LifeSpec>,
    /// The body's journey, if it has one (under way or ended).
    journey: Option<&'a ambition_platformer2d_actor::body::journey::Journey>,
    /// The brain preset the body walks with now: a journey keeps it.
    brain: Option<String>,
}

/// The room and the place of a `go_to` target that names a place in a room
/// other than `here` (`room:place`).
fn elsewhere<'t>(target: &'t str, here: Option<&str>) -> Option<(&'t str, &'t str)> {
    target.split_once(':').filter(|(room, _)| Some(*room) != here)
}

/// How often a body that stands on another one looks for a free place (ticks).
const STEPS_ASIDE_EVERY: u64 = 30;

/// Plan when a plan is due, and carry the plan out one step at a time.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn live_lives(
    mut commands: Commands,
    book: Res<LifeBook>,
    (clock, cycle, climates, save): (
        Res<ambition_time::DayClock>,
        Option<Res<ambition_time::DayCycle>>,
        Option<Res<ambition_time::weather::Climates>>,
        Option<Res<AmbitionGameSave>>,
    ),
    specs: LiveRoomSpecs,
    rooms: LiveRooms,
    #[cfg(feature = "dialogue")] conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    characters: Query<(Entity, &CharacterForm)>,
    mut bodies: Query<(
        Entity,
        &mut Life,
        &CharacterForm,
        &ae::BodyKinematics,
        Option<&Visit>,
        bevy::prelude::Has<ambition_platformer2d_actor::body::errand::Errand>,
        // A scene's pose or departure holds the body as its walk does; so
        // does a journey under way.
        (
            bevy::prelude::Has<ambition_platformer2d_actor::body::direction::Posed>,
            bevy::prelude::Has<ambition_platformer2d_actor::body::direction::Leaving>,
            Option<&ambition_platformer2d_actor::body::journey::Journey>,
            Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
            Option<&ambition_characters::control::brain_binding::BrainBinding>,
            bevy::prelude::Has<ambition_characters::control::DrivingParticipant>,
        ),
        Option<FurnitureBody>,
        (Option<&FurnitureUse>, Option<&crate::performance::PlayingItem>),
    )>,
    (chairs, sitters): (Query<(Entity, &FurnitureUse)>, Query<(Entity, &crate::performance::SittingIn)>),
    journeys: Option<Res<ambition_platformer2d_actor::body::journey::Journeys>>,
    mut vfx: ambition_vfx::vfx::VfxWriter,
    mut ledger: ResMut<LifeLedger>,
    tick: Option<Res<ambition_time::SimTick>>,
    mut observed_characters: Local<BTreeSet<String>>,
    (contacts, landmarks, social, witnesses, mut instruments): (
        PropContacts,
        Option<ambition_combat::body_landmarks::BodyLandmarks>,
        Option<Res<crate::social::SocialBook>>,
        Res<ambition_platformer2d_actor::body::witnesses::ResidentWitnesses>,
        crate::performance::PortableInstruments,
    ),
) {
    if book.is_changed() {
        observed_characters.clear();
        observed_characters.extend(
            book.lives.values().flat_map(|spec| spec.observes.values()).filter_map(|observation| {
                match observation {
                    Observation::Present(character) => Some(character.clone()),
                    Observation::Free(_) | Observation::InRoom(_) | Observation::AtPlace(_)
                    | Observation::Knows(_) | Observation::WitnessedHarm(_) | Observation::Raining(_) | Observation::Called(_) => None,
                }
            }),
        );
    }
    // No day, no hours to live by.
    let Some(cycle) = cycle else { return };
    if clock.day == 0 || cycle.day_length_s <= 0.0
        || (bodies.is_empty() && ledger.bookings.is_empty() && ledger.room_bookings.is_empty())
    {
        return;
    }
    let hour = clock.hour(&cycle).floor() as i64;
    let now = day_seconds(&clock, &cycle);
    // Build the presence lookup on the first observation that needs it.
    let presence = std::cell::OnceCell::new();
    let present = |room, character: &str| {
        presence
            .get_or_init(|| {
                characters
                    .iter()
                    .filter(|(_, worn)| observed_characters.contains(worn.id()))
                    .map(|(body, worn)| (rooms.of(body), worn.id()))
                    .collect::<BTreeSet<_>>()
            })
            .contains(&(room, character))
    };
    let raining = |climate: &str, at: i64| raining(climates.as_deref(), &cycle, save.as_deref(), climate, at);
    let minute = crate::performance::minute(&clock, &cycle);
    // Hold a request across its deadline only for a song already in progress.
    if ledger.calls.values().any(|call| call.until <= minute) {
        ledger.calls.retain(|stage, call| {
            call.until > minute || sitters.iter().any(|(_, part)| part.stage.as_ref() == Some(stage))
        });
    }
    let calls = ledger.calls.clone();
    let called = |stage: &str, at: i64| {
        let when = if at == minute.div_euclid(60) { minute } else { at * 60 };
        calls.get(stage).filter(|call| call.active(when) || (when == minute && call.until <= minute))
            .map(|call| call.until)
    };
    let mut musicians = BTreeSet::new();
    let mut on_stage = BTreeSet::new();
    let mut facts = RoomFacts {
        called: &called,
        raining: &raining,
        hour: i64::from(clock.day) * 24 + hour,
        claims: chairs.iter().map(|(body, chair)| ((Some(chair.room), chair.slot.clone()), body))
            .chain(bodies.iter().filter_map(|(body, life, ..)| life.claim.clone().map(|thing| ((rooms.of(body), thing), body))))
            // A player's part is before that of a resident.
            .chain(sitters.iter().map(|(body, part)| ((Some(part.room), part.slot.clone()), body)))
            .collect(),
        present: &present,
        said: Vec::new(),
        booked: booked_from(&ledger.bookings),
        added: Vec::new(),
    };
    let mut order: Vec<(String, Entity)> =
        bodies.iter().map(|(body, _, worn, ..)| (worn.id().to_string(), body)).collect();
    order.sort();
    let crowds = tick.as_ref().is_some_and(|tick| tick.0 % STEPS_ASIDE_EVERY == 0);
    let mut standing: Vec<(Option<LiveRoomInstance>, ae::Aabb)> = Vec::new();
    for (character, body) in order {
        let Ok((_, mut life, _, kinematics, visit, errand, (posed, leaving, journey, sim_id, binding, driven),
            seat_body, (chair, playing))) = bodies.get_mut(body) else { continue };
        // A journey under way owns where the body is and where it goes: a
        // body a room just built with a journey record has it before its
        // `Journey` component is back (`resume_journeys`).
        let journeying = journey.is_some_and(|journey| journey.outcome == ambition_platformer2d_actor::body::journey::JourneyOutcome::Pending)
            || sim_id.zip(journeys.as_ref()).is_some_and(|(id, journeys)| journeys.records.contains_key(id));
        let committed = ledger.expeditions.commits(&character);
        let falls = seat_body.as_ref().is_some_and(|seat| seat.falls());
        let ready = seat_body.and_then(|seat| seat.routine_ready());
        let look = Look {
            body,
            room: rooms.of(body),
            place: specs.spec_of(body).map(|room| room.id.clone()),
            rooms: Some(specs.rooms()),
            social: social.as_deref().map(|book| (book, &*witnesses, character.as_str())),
            here: kinematics.pos,
            ready,
            falls,
            chair,
            playing,
            speaks_at: kinematics.pos + ae::Vec2::new(0.0, -kinematics.size().y * 0.72 - 16.0),
            visit,
            spec: book.lives.get(&character),
            journey,
            brain: binding.and_then(|binding| binding.active_preset()).map(|preset| preset.0.clone()),
        };
        // What this body held since its last turn, booked for the bodies
        // that catch up an hour away.
        let claim = life.claim.clone();
        for (key, hours) in
            book_the_hold(&mut life.held, claim.as_deref(), look.place.as_deref(), now, f64::from(cycle.day_length_s), &mut facts.booked)
        {
            facts.added.push((look.room, key, hours));
        }
        // A body that comes back on a journey is not placed by its schedule:
        // the journey put it where it is.
        if life.returning && (journeying || committed) {
            life.returning = false;
            stop(&mut life, LifeStop::Interrupted(JOURNEY.into()));
        }
        if life.returning {
            catch_up(&mut commands, &mut life, &book, &mut facts, &look, &specs, &contacts, clock.day, hour);
            life.returning = false;
            life.planned_in = Some((clock.day, hour));
            // Its next step is done from the place it is put at.
            if life.put_at.is_some() {
                continue;
            }
        }
        if playing.is_some_and(|item| item.started.is_some()) || chair.is_some_and(|chair| chair.performance_row.is_some()) {
            on_stage.insert(character.clone());
        }
        // A participant can move a resident away from a completed post.
        // Plan again after control returns, even in the same hour.
        if driven || binding.is_some_and(|binding| binding.is_provoked()) {
            let reason = if driven { "control" } else { "danger" };
            if !life.steps.is_empty() || life.claim.is_some()
                || (driven && !matches!(&life.stopped, Some(LifeStop::Interrupted(why)) if why == reason))
            {
                facts.release(body, look.room, &mut life);
                if visit.is_some_and(|visit| matches!(visit.owner, VisitOwner::Life { .. })) {
                    commands.entity(body).remove::<Visit>();
                }
                stop(&mut life, LifeStop::Interrupted(reason.into()));
            }
            continue;
        }
        // A scene directs the body (`yield_to_direction` stopped its plan):
        // it waits, and neither writes nor removes the scene's work. It plans
        // again, through its interruption, once `actor.release` ends it.
        if directed(visit, errand || posed || leaving || journeying || committed) {
            continue;
        }
        if !chair.is_some_and(|seat| seat.posture == Posture::Bed) && !falls
            && look.spec.is_some_and(|spec| !spec.activity_calls.is_empty())
        {
            musicians.insert(character.clone());
        }
        // A conversation holds the body (`interrupt_talked_to_lives` stopped
        // its plan): it waits.
        #[cfg(feature = "dialogue")]
        if conversation.as_ref().is_some_and(|conversation| conversation.holds(body)) {
            continue;
        }
        // A request can start or end between two changes of the hour.
        let changed = look.spec.is_some_and(|spec| !spec.activity_calls.is_empty() &&
            spec.observes.iter().any(|(name, observation)| {
                matches!(observation, Observation::Called(_))
                    && life.facts.get(name).is_some_and(|value| *value != facts.observe(&look, observation))
            }));
        if changed && musicians.contains(&character) {
            facts.release(body, look.room, &mut life);
            if visit.is_some_and(|visit| matches!(visit.owner, VisitOwner::Life { .. })) {
                commands.entity(body).remove::<Visit>();
            }
            if chair.is_some_and(|chair| chair.performance_row.is_some()) {
                commands.entity(body).remove::<FurnitureUse>();
            }
            stop(&mut life, LifeStop::Interrupted("called".into()));
        }
        // A player sits in at the instrument this body has: the body gives it
        // up, and plans again from what is free.
        let gives_up = life.claim.as_ref().is_some_and(|slot| {
            sitters.iter().any(|(_, part)| Some(part.room) == look.room && part.slot == *slot)
        });
        if gives_up {
            let slot = life.claim.clone().unwrap_or_default();
            facts.release(body, look.room, &mut life);
            if visit.is_some_and(|visit| matches!(visit.owner, VisitOwner::Life { .. })) {
                commands.entity(body).remove::<Visit>();
            }
            stop(&mut life, LifeStop::Taken(slot));
        }
        let domain_changed = look.spec.is_some_and(|spec| spec.domain != life.domain);
        let new_hour = (life.planned_in != Some((clock.day, hour)) || domain_changed) && life.doing != Doing::Sitting && playing.is_none()
            && !finishes_first(&life, &book, look.spec, now);
        let seen_change = life.doing == Doing::Idle
            && look.spec.is_some_and(|spec| {
                spec.observes
                    .iter()
                    .any(|(name, observation)| life.facts.get(name) != Some(&facts.observe(&look, observation)))
            });
        let failed = life
            .stopped
            .clone()
            // An interrupt does not repeat by itself; a failure can, and the
            // same one twice waits for the next hour.
            .filter(|why| {
                life.doing == Doing::Idle
                    && why.replans()
                    && (matches!(why, LifeStop::Interrupted(_)) || life.because.as_ref() != Some(why))
            });
        if new_hour || seen_change || gives_up {
            if new_hour {
                if matches!(life.doing, Doing::Holding { until } if until <= now)
                    && life.steps.first().is_some_and(|step| {
                        if step.action.verb != WORK {
                            return true;
                        }
                        let target = step.action.target.as_deref().unwrap_or_default();
                        life.claim.as_deref() == Some(target)
                            && work_points(&contacts, specs.spec_of(body), target).zip(look.ready)
                                .is_some_and(|((floor, _), (feet, still))| still && in_reach(feet, floor))
                    })
                {
                    finish_step(&mut life, &book);
                }
                // What failed last hour may not fail now.
                life.facts.retain(|name, _| !name.starts_with(UNREACHABLE) && !name.starts_with(ABSENT));
                if life.planned_in.is_some_and(|(day, _)| day != clock.day) {
                    begin_day(&mut life, look.spec);
                }
            }
            // What he saw while something held him does not hide that it held him.
            life.because = failed.filter(|why| !new_hour && matches!(why, LifeStop::Interrupted(_)));
            replan(&mut commands, &mut life, &book, &mut facts, &look, clock.day.into(), hour);
            if !gives_up || new_hour {
                life.planned_in = Some((clock.day, hour));
            }
        } else if let Some(why) = failed {
            if let Some(fact) = why.fact() {
                life.facts.insert(fact, Value::Bool(true));
            }
            life.because = Some(why);
            replan(&mut commands, &mut life, &book, &mut facts, &look, clock.day.into(), hour);
        }
        let pose = (character.as_str(), landmarks.as_ref());
        if carry_out(&mut commands, &mut life, &book, &cycle, now, &specs, &mut facts, &look, &contacts, pose, kinematics, &mut instruments) == Carried::LostClaim {
            // Plan again at once, from what the body now sees; once a tick.
            life.because = life.stopped.clone();
            replan(&mut commands, &mut life, &book, &mut facts, &look, clock.day.into(), hour);
            let _ = carry_out(&mut commands, &mut life, &book, &cycle, now, &specs, &mut facts, &look, &contacts, pose, kinematics, &mut instruments);
        }
        // Two who stand on each other: the second steps aside, and goes on
        // with what it does. The walk is not a step of its plan.
        let still = ready.is_some_and(|(_, still)| still) && !matches!(life.doing, Doing::GoingTo(_));
        let mine = visit.is_some_and(|visit| matches!(visit.owner, VisitOwner::Life { .. }));
        if still && mine && visit.is_some_and(|visit| visit.outcome != VisitOutcome::Pending) {
            commands.entity(body).remove::<Visit>();
        } else if crowds && still && visit.is_none() {
            let on = kinematics.aabb();
            let free = life.claim.is_none() && chair.is_none() && playing.is_none();
            let on_another = standing.iter().any(|(room, other)| *room == look.room && ambition_platformer2d_core::AabbExt::strict_intersects(*other, on));
            if free && on_another {
                commands.entity(body).insert(Visit::owned(look.here, VisitOwner::Life { revision: life.revision }).shared());
            } else {
                standing.push((look.room, on));
            }
        }
    }
    // The bookings this tick's catch-ups made, kept for the bodies that come
    // back later; hours no catch-up can reach any longer are forgotten.
    let bookings = bookings_to_keep(&facts, i64::from(clock.day) * 24 + hour);
    if ledger.musicians != musicians { ledger.musicians = musicians; }
    if ledger.on_stage != on_stage { ledger.on_stage = on_stage; }
    if ledger.bookings != bookings {
        ledger.bookings = bookings;
    }
    // Who booked what from which live room, so a rewind of the room takes
    // it back (ISL-2c); kept within the rewind horizon.
    if let Some(tick) = tick {
        let fresh: Vec<_> = facts
            .added
            .into_iter()
            .filter_map(|(room, (place, thing, at), hours)| {
                Some((ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room: room?, tick: tick.0 }, (place?, thing, at), hours))
            })
            .collect();
        let stale = ledger.room_bookings.iter().any(|(written, ..)| written.beyond_the_horizon(tick.0));
        if stale {
            ledger.room_bookings.retain(|(written, ..)| !written.beyond_the_horizon(tick.0));
        }
        if !fresh.is_empty() {
            ledger.room_bookings.extend(fresh);
        }
    }
    // What was said: a speech bubble over the speaker, in its room.
    for (room, speaker, at, line) in facts.said {
        vfx.write_in(room, ambition_vfx::vfx::VfxMessage::SpeechBubble { mood: None, speaker: Some(speaker), pos: at, text: line });
    }
}

/// Stop the plan of a body a conversation holds: it lets go of its claim and
/// its walk, and plans again when the conversation ends (`live_lives`).
///
/// Outside the gameplay gate: a conversation puts the game in dialogue, which
/// stops gated systems, so a gated reader would never see the conversation
/// open. `ActiveConversation` is the rollback authority it reads.
#[cfg(feature = "dialogue")]
pub fn interrupt_talked_to_lives(
    mut commands: Commands,
    conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    mut bodies: Query<(&mut Life, Option<&Visit>, Option<&FurnitureUse>)>,
) {
    let Some(conversation) = conversation else {
        return;
    };
    // Every body the conversation holds: the one talked to, and each that
    // joined.
    for held in conversation.held() {
        let Ok((mut life, visit, seat)) = bodies.get_mut(held) else {
            continue;
        };
        if life.steps.is_empty() && life.claim.is_none() {
            continue;
        }
        // A performer can talk and keep the instrument until the song ends.
        if matches!(life.doing, Doing::Sitting | Doing::Holding { .. })
            && life.steps.first().is_some_and(|step| step.action.verb == PLAY)
        {
            continue;
        }
        // A seated body talks from its seat. One that a press woke is up.
        if life.doing == Doing::Sitting && seat.is_some_and(|seat| seat.woken.is_none()) {
            continue;
        }
        // The claim is the life's own field: other bodies read it from there on
        // their next look.
        life.claim = None;
        if visit.is_some_and(|visit| matches!(visit.owner, VisitOwner::Life { .. })) {
            commands.entity(held).remove::<Visit>();
        }
        stop(&mut life, LifeStop::Interrupted(CONVERSATION.into()));
    }
}

/// The day of the week (0 to 6), as a plan reads it. Day 1 is weekday 1.
const WEEKDAY: &str = "weekday";

fn weekday(day: i64) -> Value {
    Value::Int(day.rem_euclid(7))
}

/// Write what a plan at `hour` of `day` reads besides the body's own facts: the
/// hour and the weekday, the authored facts, and what the body observes. An hour away (`offscreen`,
/// day * 24 + hour) sees a thing free while that hour has time left on it:
/// what the bodies that caught up before this one booked, not who holds it now.
fn facts_to_plan_by(life: &mut Life, facts: &RoomFacts, look: &Look, day: i64, hour: i64, offscreen: Option<i64>) {
    life.facts.insert("hour".into(), Value::Int(hour));
    life.facts.insert(WEEKDAY.into(), weekday(day));
    if let Some(spec) = look.spec {
        for (name, value) in &spec.authored {
            life.facts.insert(name.clone(), value.clone());
        }
        for (name, observation) in &spec.observes {
            let seen = match (observation, offscreen) {
                (Observation::Free(thing), Some(at)) => Value::Bool(facts.booked(look.place.as_deref(), thing, at) < 1.0),
                (Observation::Raining(climate), _) => Value::Bool((facts.raining)(climate, day * 24 + hour)),
                (observation, _) => facts.observe(look, observation),
            };
            life.facts.insert(name.clone(), seen);
        }
    }
}

/// A new day: each fact the body starts every day from takes its value again.
fn begin_day(life: &mut Life, spec: Option<&LifeSpec>) {
    if let Some(spec) = spec {
        for (name, value) in &spec.daily {
            life.facts.insert(name.clone(), value.clone());
        }
    }
}

/// Complete supported steps from each missed hour. Place the body at the
/// last valid local destination its schedule reached.
#[allow(clippy::too_many_arguments)]
fn catch_up(
    commands: &mut Commands,
    life: &mut Life,
    book: &LifeBook,
    facts: &mut RoomFacts,
    look: &Look,
    specs: &LiveRoomSpecs,
    contacts: &PropContacts,
    day: u32,
    hour: i64,
) {
    if look.spec.is_some_and(|spec| !spec.retrospective) {
        if life.planned_in.is_some_and(|(prior_day, _)| prior_day != day) {
            begin_day(life, look.spec);
        }
        replan(commands, life, book, facts, look, day.into(), hour);
        // The hour was under way before the room opened: the body is where
        // its walks in this room end. The claim and the seat follow on the
        // next ticks, behind the room's fade.
        let mut reached = None;
        while let Some(place) = life.steps.first().filter(|step| step.action.verb == GO_TO)
            .and_then(|step| step.action.target.as_deref())
            .filter(|target| match target.strip_prefix('@') {
                Some(anchor) => look.rooms.and_then(|rooms| rooms.anchor_room(anchor)) == look.place.as_deref(),
                None => elsewhere(target, look.place.as_deref()).is_none(),
            })
            .and_then(|target| place_to_stand(contacts, specs.spec_of(look.body)?, target, look.here))
        {
            reached = Some(place);
            finish_step(life, book);
        }
        life.put_at = reached.filter(|place| *place != look.here);
        return;
    }
    let Some(domain) = book.domains.get(&life.domain).cloned() else { return };
    let (from_day, from_hour) = life.planned_in.unwrap_or((day, hour));
    let missed = ((i64::from(day) - i64::from(from_day)) * 24 + (hour - from_hour) - 1).clamp(0, CATCH_UP_HOURS);
    let mut last_place = None;
    let room = specs.spec_of(look.body);
    // The day of the hour last planned; each midnight crossed begins a day.
    let mut planned_day = i64::from(from_day);
    let now = i64::from(day) * 24 + hour;
    for back in (1..=missed).rev() {
        let this_day = (now - back).div_euclid(24);
        if this_day != planned_day {
            begin_day(life, look.spec);
            planned_day = this_day;
        }
        let Some(plan) = plan_an_hour_away(domain.as_ref(), life, book, facts, look, now - back) else { continue };
        for step in &plan {
            if step.action.verb == GO_TO {
                last_place = step.action.target.clone();
            }
            domain.step_done(&step.task, &mut life.facts);
        }
    }
    if i64::from(day) != planned_day {
        begin_day(life, look.spec);
    }
    life.because = None;
    replan(commands, life, book, facts, look, day.into(), hour);
    while let Some(target) = life.steps.first().filter(|step| step.action.verb == GO_TO)
        .and_then(|step| step.action.target.as_deref())
    {
        if target.starts_with('@') || elsewhere(target, look.place.as_deref()).is_some()
            || look.place.as_ref().and_then(|room| book.seats.get(room)).is_some_and(|seats| seats.contains_key(target))
            || life.steps.iter().any(|step| matches!(step.action.verb.as_str(), WORK | SLEEP | PLAY) && step.action.target.as_deref() == Some(target))
            || room.and_then(|room| ambition_platformer2d_actor::body::place::place_named(room, target, look.here)).is_none()
        {
            break;
        }
        last_place = Some(target.to_owned());
        finish_step(life, book);
    }
    life.put_at = last_place
        .and_then(|name| specs.spec_of(look.body).and_then(|room| ambition_platformer2d_actor::body::place::place_named(room, &name, look.here)))
        .filter(|place| *place != look.here);
}

/// Select one plan for a missed hour and book the time it uses. If its first
/// timed step cannot fit the object's capacity, let the planner try another
/// activity before the body spends time.
fn plan_an_hour_away(
    domain: &dyn LifePlanner,
    life: &mut Life,
    book: &LifeBook,
    facts: &mut RoomFacts,
    look: &Look,
    at: i64,
) -> Option<Vec<Step>> {
    let spec = look.spec?;
    if spec.observes.values().any(|observation| match observation {
        Observation::Present(_) => !spec.reconstruct_presence,
        Observation::WitnessedHarm(_) => true,
        _ => false,
    }) {
        return None;
    }
    let room = look.rooms.zip(look.place.as_deref()).and_then(|(rooms, place)| {
        rooms.spec_at(rooms.room_index_by_id(place)?)
    });
    facts_to_plan_by(life, facts, look, at.div_euclid(24), at.rem_euclid(24), Some(at));
    loop {
        let mut plan = domain.plan(&life.facts).ok()?;
        let completed = match admit_past_hour(&plan, book, room, look.here, |thing| {
            facts.booked(look.place.as_deref(), thing, at)
        }) {
            PastHour::Completed { steps, bookings } => {
                for (thing, hours) in bookings {
                    let key = (look.place.clone(), thing, at);
                    *facts.booked.entry(key.clone()).or_default() += hours;
                    facts.added.push((look.room, key, hours));
                }
                steps
            }
            PastHour::Taken(thing) => {
                let mut changed = false;
                for (name, observation) in &spec.observes {
                    if matches!(observation, Observation::Free(slot) if slot == thing)
                        && life.facts.get(name) != Some(&Value::Bool(false))
                    {
                        life.facts.insert(name.clone(), Value::Bool(false));
                        changed = true;
                    }
                }
                if !changed {
                    return None;
                }
                continue;
            }
        };
        plan.truncate(completed);
        return Some(plan);
    }
}

enum PastHour<'a> {
    Completed { steps: usize, bookings: BTreeMap<String, f32> },
    Taken(&'a str),
}

/// A missed hour has one body-hour and one hour per claim. Book the time
/// spent on a partial step without settling its effects.
fn admit_past_hour<'a>(
    plan: &'a [Step], book: &LifeBook, room: Option<&RoomSpec>, here: ae::Vec2,
    booked: impl Fn(&str) -> f32,
) -> PastHour<'a> {
    let mut steps = 0;
    let mut bookings = BTreeMap::new();
    let mut claim = None;
    let mut remaining = 1.0_f32;
    for step in plan {
        let verb = step.action.verb.as_str();
        let target = step.action.target.as_deref().unwrap_or_default();
        if remaining <= f32::EPSILON && verb != RELEASE {
            break;
        }
        match verb {
            GO_TO if !target.starts_with('@') && room.and_then(|room| ambition_platformer2d_actor::body::place::place_named(room, target, here)).is_some() => {}
            CLAIM => claim = Some(target),
            RELEASE => {
                if claim == Some(target) {
                    claim = None;
                }
            }
            GO_TO | SIT | SLEEP | WORK | PLAY | SAY => break,
            _ => {
                let Some(hours) = book.holds.get(verb).copied().filter(|hours| hours.is_finite() && *hours >= 0.0) else {
                    break;
                };
                let wanted = hours.min(remaining);
                let capacity = claim.map_or(remaining, |slot| {
                    (1.0 - booked(slot) - bookings.get(slot).copied().unwrap_or(0.0)).max(0.0)
                });
                if let Some(slot) = claim.filter(|_| capacity + f32::EPSILON < wanted && remaining == 1.0) {
                    return PastHour::Taken(slot);
                }
                let spent = wanted.min(capacity);
                if let Some(slot) = claim.filter(|_| spent > 0.0) {
                    *bookings.entry(slot.to_owned()).or_default() += spent;
                }
                remaining -= spent;
                if spent + f32::EPSILON < hours {
                    break;
                }
            }
        }
        steps += 1;
    }
    PastHour::Completed { steps, bookings }
}

fn replan(commands: &mut Commands, life: &mut Life, book: &LifeBook, facts: &mut RoomFacts, look: &Look, day: i64, hour: i64) {
    // What the last plan held and where it walked are not this plan's.
    facts.release(look.body, look.room, life);
    if look.visit.is_some_and(|visit| matches!(visit.owner, VisitOwner::Life { .. })) {
        commands.entity(look.body).remove::<Visit>();
    }
    if let Some(spec) = look.spec.filter(|spec| spec.domain != life.domain) {
        life.domain.clone_from(&spec.domain);
    }
    facts_to_plan_by(life, facts, look, day, hour, None);
    life.revision = life.revision.wrapping_add(1);
    let Some(domain) = book.domains.get(&life.domain) else {
        stop(life, LifeStop::NoDomain(life.domain.clone()));
        return;
    };
    match domain.plan(&life.facts) {
        Ok(steps) => {
            life.steps = steps;
            life.stopped = None;
            life.doing = if life.steps.is_empty() { Doing::Idle } else { Doing::Starting };
        }
        Err(Refusal::NoPlan(_)) => stop(life, LifeStop::NoPlan),
        Err(Refusal::OverBudget) => stop(life, LifeStop::OverBudget),
    }
}

/// The reason a scene's direction gives a life it took the body from.
pub const DIRECTION: &str = "direction";

/// The reason a life gives for a plan its own journey stopped: it plans
/// again when the journey ends.
pub const JOURNEY: &str = "journey";

/// A scene's work holds the body: a walk sent by direction, or an errand
/// (only direction sends one).
/// Whether a scene holds the body: its walk, or `held` (an errand, a pose,
/// a departure).
fn directed(visit: Option<&Visit>, held: bool) -> bool {
    held || visit.is_some_and(|visit| matches!(visit.owner, VisitOwner::Direction | VisitOwner::Journey))
}

/// Direction takes the body over: the life lets go of its claim and stops
/// its plan, which it makes again from what it then sees when the direction
/// ends. The life's own walk is replaced by the direction's, not removed
/// here.
pub(crate) fn yield_when_taken_over(
    taken: bevy::prelude::On<ambition_platformer2d_actor::body::direction::TakenOver>,
    mut lives: Query<&mut Life>,
) {
    if let Ok(mut life) = lives.get_mut(taken.event().entity) {
        yield_to_direction(&mut life);
    }
}

pub(crate) fn yield_to_direction(life: &mut Life) {
    if life.steps.is_empty() && life.claim.is_none() {
        return;
    }
    life.claim = None;
    stop(life, LifeStop::Interrupted(DIRECTION.into()));
}

impl Life {
    /// Its sleep was broken: it lets go of its bed, and plans again.
    pub(crate) fn wake(&mut self) {
        self.claim = None;
        stop(self, LifeStop::Interrupted(SLEEP.into()));
    }
}

fn stop(life: &mut Life, why: LifeStop) {
    life.steps.clear();
    life.doing = Doing::Idle;
    life.stopped = Some(why);
}

/// Make the first step done: its effects become the body's facts.
fn finish_step(life: &mut Life, book: &LifeBook) {
    if life.steps.is_empty() {
        return;
    }
    let step = life.steps.remove(0);
    if let Some(domain) = book.domains.get(&life.domain) {
        domain.step_done(&step.task, &mut life.facts);
    }
    life.doing = if life.steps.is_empty() { Doing::Idle } else { Doing::Starting };
}

/// Where a body that is sent to `target` in `room` stands: the approach of a
/// seat or of a prop, or the place of that name.
fn place_to_stand(contacts: &PropContacts, room: &RoomSpec, target: &str, here: ae::Vec2) -> Option<ae::Vec2> {
    contacts.named(room, target).and_then(|prop| prop.point("contact:approach"))
        .or_else(|| ambition_platformer2d_actor::body::place::place_named(room, target, here))
}

fn work_points(contacts: &PropContacts, room: Option<&RoomSpec>, target: &str) -> Option<(ae::Vec2, ae::Vec2)> {
    let prop = contacts.named(room?, target)?;
    Some((prop.point("contact:approach")?, prop.point("contact:work")?))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Carried {
    /// The body waits on its step, or its plan is spent or stopped.
    Waits,
    /// A claim was lost: the caller plans again.
    LostClaim,
}

#[allow(clippy::too_many_arguments)]
fn carry_out(
    commands: &mut Commands,
    life: &mut Life,
    book: &LifeBook,
    cycle: &ambition_time::DayCycle,
    now: f64,
    specs: &LiveRoomSpecs,
    facts: &mut RoomFacts,
    look: &Look,
    contacts: &PropContacts,
    pose: (&str, Option<&ambition_combat::body_landmarks::BodyLandmarks>),
    kin: &ae::BodyKinematics,
    instruments: &mut crate::performance::PortableInstruments,
) -> Carried {
    let body = look.body;
    // Each pass either waits (return) or finishes a step; a plan's steps are
    // bounded, so this ends.
    for _ in 0..=life.steps.len() {
        let Some(step) = life.steps.first() else {
            return Carried::Waits;
        };
        let target = step.action.target.clone().unwrap_or_default();
        let journey_target = if step.action.verb == GO_TO && life.doing == Doing::Starting {
            if let Some(anchor) = target.strip_prefix('@') {
                let Some(room) = specs.rooms().anchor_room(anchor) else {
                    stop(life, LifeStop::NoPlace(target));
                    return Carried::Waits;
                };
                (Some(room) != look.place.as_deref()).then_some((room, target.as_str()))
            } else {
                elsewhere(&target, look.place.as_deref())
            }
        } else {
            None
        };
        match life.doing.clone() {
            Doing::Idle => return Carried::Waits,
            Doing::Starting if look.falls && matches!(step.action.verb.as_str(), SIT | SLEEP | PLAY | WORK) => return Carried::Waits,
            Doing::Starting if journey_target.is_some() => {
                let Some((room, place)) = journey_target else { return Carried::Waits };
                // The journey there was refused: a failed step. The journey
                // goes, so the next plan tries again.
                if look.journey.is_some_and(|journey| {
                    journey.room == room && journey.place == place && matches!(journey.outcome, ambition_platformer2d_actor::body::journey::JourneyOutcome::Refused(_))
                }) {
                    commands.entity(body).remove::<ambition_platformer2d_actor::body::journey::Journey>();
                    stop(life, LifeStop::NoRoute(target));
                    return Carried::Waits;
                }
                let Some(brain) = look.brain.clone() else {
                    stop(life, LifeStop::NoRoute(target));
                    return Carried::Waits;
                };
                commands.entity(body).remove::<Visit>().insert((
                    ambition_platformer2d_actor::body::journey::Journey::to(room, place, brain),
                    ambition_platformer2d_shared_tangle::lifecycle::KeepsItsWhereabouts,
                ));
                facts.release(body, look.room, life);
                stop(life, LifeStop::Interrupted(JOURNEY.into()));
                return Carried::Waits;
            }
            Doing::Starting if step.action.verb == GO_TO => {
                let Some(place) = specs.spec_of(body).and_then(|room| place_to_stand(contacts, room, &target, look.here)) else {
                    stop(life, LifeStop::NoPlace(target));
                    return Carried::Waits;
                };
                if place == look.here {
                    finish_step(life, book);
                    continue;
                }
                let mut visit = Visit::owned(place, VisitOwner::Life { revision: life.revision });
                // The plan changes on the hour. Leave time for the approach
                // to the place and for the action that follows the walk.
                let hour = hold_seconds(1.0, cycle);
                let left = hour - now.rem_euclid(hour);
                visit.walk_limit = book.stroll.filter(|speed| {
                    *speed > 0.0 && f64::from(1.3 * look.here.distance(place) / speed) <= left
                });
                // What it claimed is for it alone.
                let alone = life.claim.as_deref() == Some(target.as_str());
                commands.entity(body).insert(if alone { visit } else { visit.shared() });
                life.doing = Doing::GoingTo(place);
                return Carried::Waits;
            }
            Doing::Starting if step.action.verb == CLAIM => {
                let key = (look.room, target.clone());
                if facts.claims.get(&key).is_some_and(|holder| *holder != body) {
                    stop(life, LifeStop::Taken(target));
                    facts.release(body, look.room, life);
                    return Carried::LostClaim;
                }
                // One claim per body: a second lets the first go.
                facts.release(body, look.room, life);
                facts.claims.insert(key, body);
                life.claim = Some(target);
                finish_step(life, book);
            }
            Doing::Starting if step.action.verb == RELEASE => {
                if life.claim.as_deref() == Some(target.as_str()) {
                    facts.release(body, look.room, life);
                }
                finish_step(life, book);
            }
            Doing::Starting if step.action.verb == SAY => {
                let Some(line) = look.spec.and_then(|spec| spec.lines.get(&target)) else {
                    stop(life, LifeStop::NothingToSay(target));
                    return Carried::Waits;
                };
                facts.said.push((look.room, look.body, look.speaks_at, line.clone()));
                if hold(life, book, cycle, now, SAY) {
                    return Carried::Waits;
                }
                finish_step(life, book);
            }
            Doing::Starting | Doing::Holding { .. } if step.action.verb == PLAY
                && matches!(book.instruments.get(&target), Some(crate::performance::Instrument::Portable { .. })) =>
            {
                let Some(crate::performance::Instrument::Portable { item, row }) = book.instruments.get(&target) else {
                    unreachable!();
                };
                let floor = specs.spec_of(body).and_then(|room| ambition_platformer2d_actor::body::place::place_named(room, &target, look.here));
                let ready = floor.zip(look.ready).filter(|(floor, (feet, _))| in_reach(*feet, *floor));
                if let Doing::Holding { until } = life.doing {
                    if life.uses_slot(PLAY, &target) && ready.is_some_and(|(_, (_, still))| still)
                        && look.playing.is_some_and(|play| instruments.has(body, &play.item))
                    {
                        if now < until || look.spec.is_some_and(|spec| spec.activity_calls.contains_key(&step.task)) {
                            return Carried::Waits;
                        }
                        finish_step(life, book);
                        return Carried::Waits;
                    }
                } else if let Some((_, (_, still))) = ready.filter(|_| life.uses_slot(PLAY, &target)) {
                    if !still {
                        return Carried::Waits;
                    }
                    let supported = pose.1.is_some_and(|landmarks| {
                        landmarks.in_rig_space(body, ambition_characters::actor::Landmark::HandNear,
                            ambition_combat::body_landmarks::LandmarkPose::Row { chain: &[row], elapsed_s: 0.0, looping: true })
                            .is_some()
                    });
                    let length = activity_length(book, cycle, now, facts, look, &step.task, PLAY);
                    if let Some((room, length)) = look.room.zip(length).filter(|_| supported) {
                        let carried = look.playing.filter(|play| play.started.is_none() && instruments.has(body, &play.item));
                        let item = match (carried, look.playing) {
                            (Some(play), _) => Some(play.item.clone()),
                            (None, None) => instruments.take(commands, body, kin, room, item),
                            (None, Some(_)) => None,
                        };
                        if let Some(item) = item {
                            commands.entity(body).insert(crate::performance::PlayingItem {
                                item, room, slot: target, row: row.clone(), started: Some(now),
                            });
                            life.doing = Doing::Holding { until: now + length };
                            return Carried::Waits;
                        }
                    }
                }
                // The item can lie away from its station: a player dropped it,
                // or a blow moved the performer. Its place there is saved, so
                // the performer walks to it and carries it back.
                if let Some((room, floor)) = look.room.zip(floor)
                    .filter(|_| life.doing == Doing::Starting && life.uses_slot(PLAY, &target))
                {
                    let walk = match look.playing {
                        Some(play) => (play.started.is_none() && instruments.has(body, &play.item)
                            && !in_reach(ae::Vec2::new(kin.pos.x, kin.aabb().max.y), floor)).then_some(floor),
                        None => instruments.lies_away(kin, Some(room), item).or_else(|| {
                            let item = instruments.take(commands, body, kin, room, item)?;
                            commands.entity(body).insert(crate::performance::PlayingItem {
                                item, room, slot: target.clone(), row: row.clone(), started: None,
                            });
                            Some(floor)
                        }),
                    };
                    if let Some(place) = walk {
                        commands.entity(body).insert(Visit::owned(place, VisitOwner::Life { revision: life.revision }));
                        life.doing = Doing::GoingTo(place);
                        return Carried::Waits;
                    }
                }
                facts.release(body, look.room, life);
                stop(life, LifeStop::FurnitureUnavailable(target));
                return Carried::Waits;
            }
            Doing::Starting if matches!(step.action.verb.as_str(), SIT | SLEEP | PLAY) => {
                let verb = step.action.verb.as_str();
                let posture = if verb == SLEEP { Posture::Bed } else { Posture::Chair };
                let performance = match book.instruments.get(&target) {
                    Some(crate::performance::Instrument::Seated { row, .. }) if verb == PLAY => Some(row),
                    _ => None,
                };
                let supported = pose.1
                    .is_some_and(|landmarks| posture.supported(landmarks, body, posture.idle())
                        && performance.is_none_or(|row| posture.contact(landmarks, body, row).is_some()));
                let seat = life.claim.as_deref();
                let points = seat.zip(specs.spec_of(body)).and_then(|(seat, room)| {
                    if verb == PLAY {
                        performance?;
                        crate::performance::seated_place(contacts, room, seat)
                    } else if posture == Posture::Chair {
                        seating::seat_place(contacts, &book.seats, room, seat)
                    } else {
                        seating::bed_place(contacts, room, seat)
                    }
                });
                let length = activity_length(book, cycle, now, facts, look, &step.task, verb);
                let contact = points.zip(look.ready)
                    .filter(|(seat, (feet, _))| supported && in_reach(*feet, seat.floor));
                let (Some((points, (_, still))), Some(room), Some(seat), Some(length)) = (contact, look.room, seat, length) else {
                    let name = life.claim.clone().unwrap_or(target);
                    facts.release(body, look.room, life);
                    stop(life, LifeStop::FurnitureUnavailable(name));
                    return Carried::Waits;
                };
                if !still {
                    return Carried::Waits;
                }
                // A change of the call releases all parts together, including a song extension.
                let duration = (!look.spec.is_some_and(|spec| spec.activity_calls.contains_key(&step.task)))
                    .then_some(length as f32);
                seating::begin(commands, body, room, seat, posture, points, seating::Holder::Routine, duration, performance.cloned());
                life.doing = Doing::Sitting;
                return Carried::Waits;
            }
            Doing::Starting | Doing::Holding { .. } if step.action.verb == WORK => {
                if !book.holds.contains_key(WORK) {
                    facts.release(body, look.room, life);
                    stop(life, LifeStop::Unsupported(WORK.into()));
                    return Carried::Waits;
                }
                let points = work_points(contacts, specs.spec_of(body), &target);
                let Some((floor, work)) = points else {
                    facts.release(body, look.room, life);
                    stop(life, LifeStop::NoPlace(target));
                    return Carried::Waits;
                };
                let still = look.ready.filter(|(feet, _)| in_reach(*feet, floor)).map(|(_, still)| still);
                if life.claim.as_deref() != Some(target.as_str()) || still.is_none()
                    || (matches!(life.doing, Doing::Holding { .. }) && still == Some(false))
                {
                    facts.release(body, look.room, life);
                    stop(life, LifeStop::ExecutionFailed(target));
                    return Carried::Waits;
                }
                if still == Some(false) {
                    return Carried::Waits;
                }
                if let Doing::Holding { until } = life.doing {
                    if now < until {
                        return Carried::Waits;
                    }
                } else {
                    face_point(commands, body, floor, work);
                    if let Some(length) = activity_length(book, cycle, now, facts, look, &step.task, WORK).filter(|length| *length > 0.0) {
                        life.doing = Doing::Holding { until: now + length };
                        return Carried::Waits;
                    }
                }
                finish_step(life, book);
            }
            Doing::Starting => {
                if !book.holds.contains_key(&step.action.verb) {
                    let verb = step.action.verb.clone();
                    stop(life, LifeStop::Unsupported(verb));
                    return Carried::Waits;
                }
                let verb = step.action.verb.clone();
                if hold(life, book, cycle, now, &verb) {
                    // At a prop it turns to the thing that it works on.
                    if let Some((floor, work)) = work_points(contacts, specs.spec_of(body), &target)
                        .filter(|(floor, _)| look.ready.is_some_and(|(feet, _)| in_reach(feet, *floor)))
                    {
                        face_point(commands, body, floor, work);
                    }
                    return Carried::Waits;
                }
                finish_step(life, book);
            }
            Doing::GoingTo(place) => {
                // The visit is inserted by command: until it lands, for
                // another place, or sent by another owner (a scene's walk to
                // the same place is not this step), it says nothing about this
                // step.
                let mine = VisitOwner::Life { revision: life.revision };
                match look.visit.filter(|visit| visit.place == place && visit.owner == mine).map(|visit| visit.outcome) {
                    Some(VisitOutcome::Arrived) => {
                        commands.entity(body).remove::<Visit>();
                        if step.action.verb == PLAY {
                            // A walk for the instrument, or back with it.
                            life.doing = Doing::Starting;
                            return Carried::Waits;
                        }
                        finish_step(life, book);
                        // The rest of the plan starts on the next tick, when
                        // the removal has landed.
                        return Carried::Waits;
                    }
                    Some(VisitOutcome::NoRoute) => {
                        commands.entity(body).remove::<Visit>();
                        stop(life, LifeStop::NoRoute(target));
                        return Carried::Waits;
                    }
                    Some(VisitOutcome::ExecutionFailed) => {
                        commands.entity(body).remove::<Visit>();
                        stop(life, LifeStop::ExecutionFailed(target));
                        return Carried::Waits;
                    }
                    _ => return Carried::Waits,
                }
            }
            Doing::Holding { until } => {
                if now < until {
                    return Carried::Waits;
                }
                finish_step(life, book);
            }
            Doing::Sitting => {
                let Some(chair) = look.chair else {
                    let verb = step.action.verb.clone();
                    facts.release(body, look.room, life);
                    stop(life, LifeStop::Interrupted(verb));
                    return Carried::Waits;
                };
                if !chair.complete() || chair.woken.is_some() {
                    return Carried::Waits;
                }
                commands.entity(body).remove::<FurnitureUse>();
                facts.release(body, look.room, life);
                finish_step(life, book);
            }
        }
    }
    Carried::Waits
}

/// How long a task lasts: to the end of its window if it has one, or for the
/// hours that the book gives the verb.
fn activity_length(
    book: &LifeBook, cycle: &ambition_time::DayCycle, now: f64, facts: &RoomFacts, look: &Look, task: &str, verb: &str,
) -> Option<f64> {
    let hours = book.holds.get(verb).copied().filter(|length| length.is_finite() && *length > 0.0)?;
    if let Some(stage) = look.spec.and_then(|spec| spec.activity_calls.get(task)) {
        let end = (facts.called)(stage, facts.hour)?;
        return Some((end as f64 * f64::from(cycle.day_length_s) / 1440.0 - now).max(0.0));
    }
    let Some(end) = look.spec.and_then(|spec| spec.activity_ends.get(task)) else { return Some(hold_seconds(hours, cycle)) };
    let day = f64::from(cycle.day_length_s);
    Some((hold_seconds(*end as f32, cycle) - now.rem_euclid(day)).rem_euclid(day))
}

/// Hold the body at its task for the hours the book gives `verb`. False when
/// the hold is none (the step is done now).
fn hold(life: &mut Life, book: &LifeBook, cycle: &ambition_time::DayCycle, now: f64, verb: &str) -> bool {
    let hours = book.holds.get(verb).copied().unwrap_or(0.0);
    if hours <= 0.0 {
        return false;
    }
    life.doing = Doing::Holding { until: now + hold_seconds(hours, cycle) };
    true
}

/// The longest hold (hours) that a new hour lets a body finish.
const SHORT_HOLD_H: f32 = 0.5;

/// A new hour does not cut a short task: the greeting and the use at the end of
/// a visit are one act, and its fact is set by the last of them. A task that
/// has the end of its window (`activity_ends`) keeps its own time too.
fn finishes_first(life: &Life, book: &LifeBook, spec: Option<&LifeSpec>, now: f64) -> bool {
    let short = |step: Option<&Step>| step.is_some_and(|step| {
        book.holds.get(&step.action.verb).is_some_and(|hours| *hours > 0.0 && *hours <= SHORT_HOLD_H)
    });
    match life.doing {
        Doing::Holding { until } if now < until => short(life.steps.first())
            || life.steps.first().is_some_and(|step| spec.is_some_and(|spec| spec.activity_ends.contains_key(&step.task))),
        Doing::Holding { .. } => short(life.steps.get(1)),
        Doing::Starting => short(life.steps.first()),
        _ => false,
    }
}

fn hold_seconds(hours: f32, cycle: &ambition_time::DayCycle) -> f64 {
    f64::from(hours) / 24.0 * f64::from(cycle.day_length_s)
}

pub(crate) fn day_seconds(clock: &ambition_time::DayClock, cycle: &ambition_time::DayCycle) -> f64 {
    f64::from(clock.day) * f64::from(cycle.day_length_s) + f64::from(clock.seconds)
}

/// The ledger as the save keeps it: each row's facts as RON text.
fn persisted_lives(ledger: &LifeLedger) -> Vec<ambition_persistence::save_data::PersistedLife> {
    ledger
        .rows
        .iter()
        .filter_map(|(character, row)| {
            let facts = ron::to_string(&row.facts).ok()?;
            Some(ambition_persistence::save_data::PersistedLife { character: character.clone(), facts, planned_in: row.planned_in })
        })
        .collect()
}

/// The ledger's bookings as the save keeps them, in key order.
fn persisted_bookings(ledger: &LifeLedger) -> Vec<ambition_persistence::save_data::PersistedBooking> {
    ledger
        .bookings
        .iter()
        .map(|((place, thing, hour), taken)| ambition_persistence::save_data::PersistedBooking {
            place: place.clone(),
            thing: thing.clone(),
            hour: *hour,
            taken_thousandths: (taken * 1000.0).round().max(0.0) as u32,
        })
        .collect()
}

/// The saved bookings, as the ledger keeps them.
fn bookings_from_save(saved: &[ambition_persistence::save_data::PersistedBooking]) -> BTreeMap<(String, String, i64), f32> {
    saved
        .iter()
        .map(|booking| ((booking.place.clone(), booking.thing.clone(), booking.hour), booking.taken_thousandths as f32 / 1000.0))
        .collect()
}

/// Mirror the ledger into the save when they differ, once the loaded save
/// has been applied. (sim, the durable mirror; a composition with no save
/// has nothing to mirror into)
///
/// It serializes only on a tick the ledger was written (by a life that
/// changed, a restore or a rewind) or the save was just applied: a world of
/// NPCs that did nothing new writes no RON.
pub fn persist_lives_to_save(
    restored: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::SaveRestored>>,
    ledger: Res<LifeLedger>,
    save: Option<ResMut<ambition_persistence::save::AmbitionGameSave>>,
) {
    let (Some(restored), Some(mut save)) = (restored, save) else { return };
    if !restored.0 || !(ledger.is_changed() || restored.is_changed()) {
        return;
    }
    let lives = persisted_lives(&ledger);
    let bookings = persisted_bookings(&ledger);
    if save.data().lives() == lives.as_slice() && save.data().bookings() == bookings.as_slice() {
        return;
    }
    // `data_mut` only past the guard: it marks the save changed.
    save.data_mut().set_lives(lives);
    save.data_mut().set_bookings(bookings);
}

/// Put the saved lives into the ledger on the tick the loaded save is
/// applied, and give each life already attached its saved row: a body built
/// before the restore would otherwise keep a fresh life and write it over the
/// saved one. (sim, the durable restore)
pub fn restore_lives_from_save(
    restored: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::SaveRestored>>,
    ready: Query<(), ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly>,
    save: Option<Res<ambition_persistence::save::AmbitionGameSave>>,
    book: Res<LifeBook>,
    mut ledger: ResMut<LifeLedger>,
    mut lives: Query<(&mut Life, &CharacterForm)>,
) {
    let (Some(restored), Some(save)) = (restored, save) else { return };
    if restored.0 || ready.single().is_err() || (save.data().lives().is_empty() && save.data().bookings().is_empty()) {
        return;
    }
    // The hours the saved lives booked: a body that catches up after the
    // load books against them.
    let bookings = bookings_from_save(save.data().bookings());
    if ledger.bookings != bookings {
        ledger.bookings = bookings;
    }
    let rows: BTreeMap<String, LedgerRow> = save
        .data()
        .lives()
        .iter()
        .filter_map(|saved| {
            let facts: Facts = ron::from_str(&saved.facts).ok()?;
            Some((saved.character.clone(), LedgerRow { facts, planned_in: saved.planned_in }))
        })
        .collect();
    if ledger.rows == rows {
        return;
    }
    for (mut life, worn) in &mut lives {
        if let (Some(spec), Some(row)) = (book.lives.get(worn.id()), rows.get(worn.id())) {
            *life = Life::returning(spec, row);
        }
    }
    ledger.rows = rows;
    ledger.dormant_hour = None;
    ledger.dormant_deferred.clear();
}

/// The day clock's durable section: the day, from 1, and the whole sim
/// seconds since its midnight. Whole seconds keep the save's `Eq`, and the
/// clock is written once an hour, not every tick.
pub struct DayClockSection;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedDayClock {
    pub day: u32,
    pub seconds: u32,
}
ambition_persistence::canonical_encoding!(SavedDayClock { day, seconds });

impl ambition_persistence::save_data::DurableSection for DayClockSection {
    const KEY: &'static str = "time.day_clock";
    type Value = SavedDayClock;
}

/// Save the clock each game hour. During an expedition, save it each game
/// minute so a load keeps the time left in the current phase.
pub fn mirror_day_clock(
    In(saved): In<Option<SavedDayClock>>,
    cycle: Option<Res<ambition_time::DayCycle>>,
    clock: Res<ambition_time::DayClock>,
    ledger: Option<Res<LifeLedger>>,
) -> Option<SavedDayClock> {
    let cycle = cycle?;
    if clock.day == 0 || cycle.day_length_s <= 0.0 {
        return None;
    }
    let periods = if ledger.as_ref().is_some_and(|ledger| ledger.expeditions.has_active()) { 1440.0 } else { 24.0 };
    let period_of = |day: u32, seconds: f32| (day, (seconds / cycle.day_length_s * periods).floor() as i64);
    if saved.is_some_and(|saved| period_of(saved.day, saved.seconds as f32) == period_of(clock.day, clock.seconds)) {
        return None;
    }
    Some(SavedDayClock { day: clock.day, seconds: clock.seconds.max(0.0) as u32 })
}

/// Put the saved day clock back on the tick the loaded save is applied,
/// before the lives plan from it. (sim, the durable restore of [`DayClockSection`])
pub fn restore_day_clock(
    In(saved): In<ambition_persistence::save_data::SectionRead<SavedDayClock>>,
    mut clock: ResMut<ambition_time::DayClock>,
) {
    let ambition_persistence::save_data::SectionRead::Read(saved) = saved else { return };
    let saved = ambition_time::DayClock { day: saved.day, seconds: saved.seconds as f32 };
    if *clock != saved {
        *clock = saved;
    }
}

/// A New Game starts every life from the book. (fresh-run reducer)
pub fn start_lives_fresh(
    fresh: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::FreshRunRestore>>,
    mut ledger: ResMut<LifeLedger>,
    mut witnesses: ResMut<ambition_platformer2d_actor::body::witnesses::ResidentWitnesses>,
) {
    if fresh.is_some() {
        *ledger = LifeLedger::default();
        *witnesses = Default::default();
    }
}

/// `room` rewinds to `saved_at`: subtract the bookings its bodies added
/// after that tick (ISL-2c). The room's lives rewound with it, so the
/// replay books again what it books again; another room's bookings stay.
pub fn retract_room_bookings(world: &mut World, room: LiveRoomInstance, saved_at: u64) {
    let Some(mut ledger) = world.get_resource_mut::<LifeLedger>() else { return };
    if !ledger.room_bookings.iter().any(|(written, ..)| written.retracted_by(room, saved_at)) {
        return;
    }
    let (taken, kept): (Vec<_>, Vec<_>) =
        std::mem::take(&mut ledger.room_bookings).into_iter().partition(|(written, ..)| written.retracted_by(room, saved_at));
    ledger.room_bookings = kept;
    for (_, key, hours) in taken {
        if let Some(booked) = ledger.bookings.get_mut(&key) {
            *booked -= hours;
            if *booked <= 1e-6 {
                ledger.bookings.remove(&key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_life_planning::Action;

    /// Claims the bench, uses it and lets it go while `bench_free`; reads
    /// notes otherwise.
    #[derive(Debug)]
    struct Bench;

    impl LifePlanner for Bench {
        fn plan(&self, facts: &Facts) -> Result<Vec<Step>, Refusal> {
            let step = |task: &str, verb: &str| Step {
                task: task.into(),
                action: Action { verb: verb.into(), target: Some("bench".into()) },
                because: Vec::new(),
            };
            Ok(if facts.get("bench_free") == Some(&Value::Bool(true)) {
                vec![step("claim", CLAIM), step("experiment", "use"), step("release", RELEASE)]
            } else {
                vec![step("read", "read")]
            })
        }

        fn step_done(&self, _: &str, _: &mut Facts) {}
    }

    fn spec() -> LifeSpec {
        LifeSpec {
            domain: "bench".into(),
            active_after_flag: None,
            away_between: None,
            retrospective: true,
            reconstruct_presence: false,
            facts: Facts::new(),
            authored: Facts::new(),
            daily: Facts::new(),
            lines: BTreeMap::new(),
            observes: [("bench_free".to_string(), Observation::Free("bench".into()))].into(),
            activity_rows: BTreeMap::new(),
            activity_ends: BTreeMap::new(),
            activity_calls: BTreeMap::new(),
            wears: None,
        }
    }

    /// The story takes a person away: the errand of the life ends with the
    /// life. An errand that a scene gave goes on.
    #[test]
    fn a_person_who_is_away_keeps_only_the_errand_of_a_scene() {
        use bevy::prelude::{App, Update};
        let mut spec = spec();
        spec.away_between = Some(("left".into(), "back".into()));
        let mut book = LifeBook::default();
        book.lives.insert("walker".into(), spec.clone());
        let mut app = App::new();
        app.insert_resource(book).init_resource::<LifeLedger>().init_resource::<AmbitionGameSave>().add_systems(Update, attach_lives);
        let room = RoomSpec::new("room", ae::World::new("room", ae::Vec2::splat(1000.0), ae::Vec2::ZERO, Vec::new()));
        ambition_platformer2d_world::rooms::insert_room_set(app.world_mut(),
            ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic("room", vec![room], Vec::new()));
        let mut walker = |owner| {
            let visit = Visit::owned(ae::Vec2::new(300.0, 0.0), owner);
            app.world_mut().spawn((CharacterForm::new("walker"), Life::new(&spec), visit)).id()
        };
        let bodies = [walker(VisitOwner::Life { revision: 1 }), walker(VisitOwner::Direction)];
        let state = |app: &App| bodies.map(|body| (app.world().get::<Life>(body).is_some(), app.world().get::<Visit>(body).is_some()));
        app.update();
        assert_eq!(state(&app), [(true, true); 2]);
        app.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag("left", true);
        app.update();
        assert_eq!(state(&app), [(false, false), (false, true)]);
        // It gives the person back once: that body walks. A later one is put where its
        // hour has it.
        app.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag("back", true);
        app.world_mut().despawn(bodies[1]);
        app.update();
        let later = app.world_mut().spawn(CharacterForm::new("walker")).id();
        app.update();
        let returning = [bodies[0], later].map(|body| app.world().get::<Life>(body).unwrap().returning);
        assert_eq!(returning, [false, true]);
    }

    #[test]
    fn an_idle_plan_observes_a_character_arriving_in_its_live_room() {
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, spawn_live_room};
        use ambition_platformer2d_world::rooms::{RoomSet, insert_room_set};
        use bevy::prelude::{App, Update};

        let mut app = App::new();
        let cycle = ambition_time::DayCycle {
            day_length_s: 240.0,
            morning_at: 6.0,
            day_at: 9.0,
            evening_at: 18.0,
            night_at: 21.0,
            start_hour: 10.0,
        };
        let mut spec = spec();
        spec.observes = [("visitor_here".into(), Observation::Present("visitor".into()))].into();
        let life = Life::new(&spec);
        let mut book = LifeBook::default();
        book.lives.insert("observer".into(), spec);
        app.insert_resource(book)
            .insert_resource(cycle)
            .insert_resource(ambition_time::DayClock::at_hour(&cycle, cycle.start_hour))
            .init_resource::<LifeLedger>()
            .init_resource::<ambition_platformer2d_actor::body::witnesses::ResidentWitnesses>()
            .add_message::<ambition_vfx::vfx::VfxInRoom>()
            .add_systems(Update, live_lives);
        let room = |id| RoomSpec::new(id, ae::World::new(id, ae::Vec2::splat(1000.0), ae::Vec2::ZERO, Vec::new()));
        let world = app.world_mut();
        insert_room_set(world, RoomSet::from_parts_or_panic("first", vec![room("first"), room("second")], Vec::new()));
        let first = LiveRoomInstance::ACTIVATION;
        let second = first.next();
        { let definition = ambition_platformer2d_world::rooms::session_catalog_definition(&*world, 1).expect("the set has room 1"); spawn_live_room(world, second, definition) };
        let observer = world.spawn((InRoomInstance(first), CharacterForm::new("observer"), ae::BodyKinematics::default(), life)).id();
        let visitor = world.spawn((InRoomInstance(second), CharacterForm::new("visitor"))).id();

        let observed = |app: &App| app.world().get::<Life>(observer).unwrap().facts["visitor_here"].clone();
        app.update();
        assert_eq!(observed(&app), Value::Bool(false));
        app.world_mut().entity_mut(visitor).insert(InRoomInstance(first));
        app.update();
        assert_eq!(observed(&app), Value::Bool(true));

        let mut book = app.world().resource::<LifeBook>().clone();
        book.lives.get_mut("observer").unwrap().observes.insert(
            "visitor_here".into(),
            Observation::Present("other_visitor".into()),
        );
        app.world_mut().spawn((InRoomInstance(first), CharacterForm::new("other_visitor")));
        app.world_mut().entity_mut(visitor).insert(InRoomInstance(second));
        app.world_mut().insert_resource(book);
        app.world_mut().get_mut::<Life>(observer).unwrap()
            .facts.insert("visitor_here".into(), Value::Bool(false));
        app.update();
        assert_eq!(observed(&app), Value::Bool(true));
    }

    /// What each of three bodies catching up one hour does, when a use of
    /// the bench takes `use_hours`.
    fn three_catch_up(use_hours: f32) -> Vec<String> {
        let book = LifeBook { holds: [("use".to_string(), use_hours), ("read".to_string(), 0.25)].into(), ..Default::default() };
        let spec = spec();
        let mut facts =
            RoomFacts { called: &|_, _| None, claims: BTreeMap::new(), present: &|_, _| false, raining: &|_, _| false, hour: 0, said: Vec::new(), booked: BTreeMap::new(), added: Vec::new() };
        let look = Look {
            body: Entity::PLACEHOLDER,
            room: None,
            place: None,
            rooms: None,
            social: None,
            here: ae::Vec2::ZERO,
            ready: None,
            falls: false,
            chair: None, playing: None,
            speaks_at: ae::Vec2::ZERO,
            visit: None,
            spec: Some(&spec),
            journey: None,
            brain: None,
        };
        (0..3)
            .map(|_| {
                let mut life = Life::new(&spec);
                let plan = plan_an_hour_away(&Bench, &mut life, &book, &mut facts, &look, 24 + 9).expect("a plan");
                plan[0].task.clone()
            })
            .collect()
    }

    #[test]
    fn a_gesture_is_made_now_and_then_and_a_state_is_held() {
        let gesture = |loops, company| Gesture { lasts: 1.0, every: 5.0, loops, company };
        let book = LifeBook {
            gestures: [("interact".to_string(), gesture(false, false)), ("talk".to_string(), gesture(true, true))].into(),
            ..Default::default()
        };
        let playing = |row: &str, at| book.pose_at(row, at).and_then(|pose| pose.playing);
        let made = |row: &str| (0..700).filter(|tick| playing(row, *tick as f32 / 60.0).is_some()).count();
        // 11.7 s at a place: a gesture at 0.8 s, 5.8 s and 10.8 s.
        assert!((170..=180).contains(&made("interact")), "{}", made("interact"));
        assert_eq!((playing("interact", 0.5), playing("interact", 3.0)), (None, None));
        assert!(book.pose_at("talk", 1.0).is_some_and(|pose| pose.company && pose.playing.is_some_and(|(_, loops)| loops)));
        assert_eq!(playing("idle_back", 3.0), Some((3.0, true)), "a state");
        assert_eq!(book.pose_at("idle", 1.0), None);
    }

    #[test]
    fn bodies_away_share_a_thing_by_the_hours_it_has() {
        // A use that takes the whole hour: the first body has the bench, the
        // others find it taken.
        assert_eq!(three_catch_up(1.0), ["claim", "read", "read"]);
        // Half an hour each: two uses fit in the hour, the third does not.
        assert_eq!(three_catch_up(0.5), ["claim", "claim", "read"]);
        // Three quarters: the hour has a quarter left, which a second use
        // would overrun, so the second body plans again with the bench taken.
        assert_eq!(three_catch_up(0.75), ["claim", "read", "read"]);
    }

    #[test]
    fn a_missed_hour_books_the_partial_step_without_finishing_it() {
        let book = LifeBook { holds: [("use".to_string(), 0.75)].into(), ..Default::default() };
        let step = |verb: &str, target: &str| Step {
            task: verb.into(),
            action: Action { verb: verb.into(), target: Some(target.into()) },
            because: Vec::new(),
        };
        let plan = [step(CLAIM, "bench"), step("use", "bench"), step(CLAIM, "desk"), step("use", "desk")];
        let PastHour::Completed { steps, bookings } = admit_past_hour(&plan, &book, None, ae::Vec2::ZERO, |_| 0.0)
            else { panic!("the bench is available"); };
        assert_eq!(steps, 3);
        assert_eq!(bookings, [("bench".to_string(), 0.75), ("desk".to_string(), 0.25)].into());

        let blocked = [step(GO_TO, "missing_room:bench"), step(CLAIM, "bench"), step("use", "bench")];
        let PastHour::Completed { steps, bookings } = admit_past_hour(&blocked, &book, None, ae::Vec2::ZERO, |_| 0.0)
            else { panic!("a missing place stops the plan before the claim"); };
        assert_eq!(steps, 0);
        assert!(bookings.is_empty());
    }

    /// A planner that claims the bench whatever it is told.
    #[derive(Debug)]
    struct Greedy;

    impl LifePlanner for Greedy {
        fn plan(&self, facts: &Facts) -> Result<Vec<Step>, Refusal> {
            let mut told = facts.clone();
            told.insert("bench_free".into(), Value::Bool(true));
            Bench.plan(&told)
        }

        fn step_done(&self, _: &str, _: &mut Facts) {}
    }

    #[test]
    fn a_plan_that_would_overrun_a_thing_is_never_booked() {
        let book = LifeBook { holds: [("use".to_string(), 1.0)].into(), ..Default::default() };
        let mut facts =
            RoomFacts { called: &|_, _| None, claims: BTreeMap::new(), present: &|_, _| false, raining: &|_, _| false, hour: 0, said: Vec::new(), booked: BTreeMap::new(), added: Vec::new() };
        let observing = spec();
        let blind = LifeSpec { observes: BTreeMap::new(), ..spec() };
        fn plan(planner: &dyn LifePlanner, spec: &LifeSpec, book: &LifeBook, facts: &mut RoomFacts) -> Option<String> {
            let look = Look {
                body: Entity::PLACEHOLDER,
                room: None,
                place: None,
                rooms: None,
                social: None,
                here: ae::Vec2::ZERO,
                ready: None,
                falls: false,
                chair: None, playing: None,
                speaks_at: ae::Vec2::ZERO,
                visit: None,
                spec: Some(spec),
                journey: None,
                brain: None,
            };
            plan_an_hour_away(planner, &mut Life::new(spec), book, facts, &look, 9).map(|plan| plan[0].task.clone())
        }
        let needs_company = LifeSpec {
            observes: [("company".into(), Observation::Present("friend".into()))].into(),
            ..spec()
        };
        assert_eq!(plan(&Greedy, &needs_company, &book, &mut facts), None);
        assert!(facts.booked.is_empty());
        assert_eq!(plan(&Bench, &observing, &book, &mut facts).as_deref(), Some("claim"), "premise: the first body has the hour");
        // No `Free` of the bench to tell it: no plan, and the hour stays booked once.
        assert_eq!(plan(&Greedy, &blind, &book, &mut facts), None);
        // Told, and it claims anyway: no plan.
        assert_eq!(plan(&Greedy, &observing, &book, &mut facts), None);
        assert_eq!(facts.booked(None, "bench", 9), 1.0);
    }

    /// A rewind of a room subtracts the bookings its bodies added after the
    /// saved tick, and keeps those of another room and those before the save.
    #[test]
    fn a_rewound_room_takes_back_the_bookings_its_bodies_made() {
        use ambition_platformer2d_shared_tangle::lifecycle::RoomWrite;
        let (alice, bob) = (LiveRoomInstance::from_ordinal(1), LiveRoomInstance::from_ordinal(2));
        let key = |thing: &str| ("tavern".to_string(), thing.to_string(), 33);
        let mut ledger = LifeLedger::default();
        ledger.bookings.insert(key("bench"), 1.0);
        ledger.bookings.insert(key("stool"), 0.5);
        ledger.room_bookings = vec![
            (RoomWrite { room: alice, tick: 5 }, key("bench"), 0.25),
            (RoomWrite { room: alice, tick: 12 }, key("bench"), 0.5),
            (RoomWrite { room: bob, tick: 13 }, key("bench"), 0.25),
            (RoomWrite { room: alice, tick: 14 }, key("stool"), 0.5),
        ];
        let mut world = World::new();
        world.insert_resource(ledger);
        retract_room_bookings(&mut world, alice, 10);
        let ledger = world.resource::<LifeLedger>();
        assert_eq!(ledger.bookings.get(&key("bench")).copied(), Some(0.5), "the window's half hour leaves");
        assert_eq!(ledger.bookings.get(&key("stool")), None, "a booking taken back whole leaves the ledger");
        assert_eq!(ledger.room_bookings.len(), 2, "the save's and Bob's stay logged");
    }

    /// A live hold is booked for the time held: at the end of the hold, and
    /// up to the hour's start when the hour turns, never twice; a hold with
    /// no place is not booked; a change of claim books the first thing and
    /// starts the second.
    #[test]
    fn a_live_hold_is_booked_for_the_time_it_held() {
        // A day of 2400 s: an hour is 100 s.
        let day = 2400.0;
        let mut booked = BTreeMap::new();
        let mut held = None;
        book_the_hold(&mut held, Some("bench"), Some("tavern"), 925.0, day, &mut booked);
        assert_eq!(held, Some(("bench".to_string(), 925.0)), "a claim starts a hold");
        book_the_hold(&mut held, Some("bench"), Some("tavern"), 980.0, day, &mut booked);
        assert!(booked.is_empty(), "nothing is booked inside the hour");
        book_the_hold(&mut held, Some("bench"), Some("tavern"), 1030.0, day, &mut booked);
        let key = |hour: i64| (Some("tavern".to_string()), "bench".to_string(), hour);
        assert_eq!(booked.get(&key(9)).copied(), Some(0.75), "the turn books the hour's held part");
        assert_eq!(held, Some(("bench".to_string(), 1000.0)), "and the hold goes on from the hour's start");
        book_the_hold(&mut held, Some("stool"), Some("tavern"), 1050.0, day, &mut booked);
        assert_eq!(booked.get(&key(10)).copied(), Some(0.5), "a change of claim books the first thing");
        assert_eq!(held, Some(("stool".to_string(), 1050.0)), "and starts the second");
        book_the_hold(&mut held, None, Some("tavern"), 1060.0, day, &mut booked);
        assert!(held.is_none());
        let stool = booked.get(&(Some("tavern".to_string()), "stool".to_string(), 10)).copied().unwrap_or(0.0);
        assert!((stool - 0.1).abs() < 1e-5, "the end of the hold books it: {stool}");
        let mut nowhere = BTreeMap::new();
        let mut held = Some(("bench".to_string(), 0.0));
        book_the_hold(&mut held, None, None, 50.0, day, &mut nowhere);
        assert!(nowhere.is_empty() && held.is_none(), "a hold with no place is let go unbooked");
    }

    /// The bookings go to the save and come back as they were: a body that
    /// catches up after a load books against the hours the saved lives took.
    #[test]
    fn the_bookings_come_back_from_the_save_as_they_went() {
        let mut ledger = LifeLedger::default();
        ledger.bookings.insert(("tavern".into(), "bench".into(), 33), 0.25);
        ledger.bookings.insert(("tavern".into(), "bench".into(), 34), 1.0);
        ledger.bookings.insert(("forge".into(), "anvil".into(), 33), 0.75);
        let saved = persisted_bookings(&ledger);
        assert_eq!(saved.iter().map(|booking| booking.taken_thousandths).collect::<Vec<_>>(), vec![750, 250, 1000]);
        assert_eq!(bookings_from_save(&saved), ledger.bookings);
    }

    /// RADIANT: a body that comes back on a later tick books against what
    /// the bodies before it booked. The first catches up the bench's nine
    /// o'clock on one tick; the ledger keeps the booking; the second, on a
    /// later tick, finds the bench taken. The control, with no ledger, is
    /// the double booking this prevents.
    #[test]
    fn a_body_back_on_a_later_tick_books_against_the_earlier_ones() {
        let book = LifeBook { holds: [("use".to_string(), 1.0), ("read".to_string(), 0.25)].into(), ..Default::default() };
        let spec = spec();
        let look = Look {
            body: Entity::PLACEHOLDER,
            room: None,
            place: Some("coil_lab".into()),
            rooms: None,
            social: None,
            here: ae::Vec2::ZERO,
            ready: None,
            falls: false,
            chair: None, playing: None,
            speaks_at: ae::Vec2::ZERO,
            visit: None,
            spec: Some(&spec),
            journey: None,
            brain: None,
        };
        let at = 24 + 9;
        let catch_up_on_a_tick = |bookings: &BTreeMap<(String, String, i64), f32>| {
            let mut facts =
                RoomFacts { called: &|_, _| None, claims: BTreeMap::new(), present: &|_, _| false, raining: &|_, _| false, hour: 0, said: Vec::new(), booked: booked_from(bookings), added: Vec::new() };
            let plan = plan_an_hour_away(&Bench, &mut Life::new(&spec), &book, &mut facts, &look, at).expect("a plan");
            (plan[0].task.clone(), bookings_to_keep(&facts, at + 1))
        };
        let (first, kept) = catch_up_on_a_tick(&BTreeMap::new());
        assert_eq!(first, "claim", "premise: the first body has the bench");
        assert_eq!(kept.get(&("coil_lab".to_string(), "bench".to_string(), at)), Some(&1.0), "the ledger keeps the booking");
        let (second, _) = catch_up_on_a_tick(&kept);
        assert_eq!(second, "read", "the body back later claimed a bench its hour had given away");
        let (control, _) = catch_up_on_a_tick(&BTreeMap::new());
        assert_eq!(control, "claim", "control: with no ledger the second body double-books");
        // An hour no catch-up can reach is forgotten.
        assert!(bookings_to_keep(
            &RoomFacts { called: &|_, _| None, claims: BTreeMap::new(), present: &|_, _| false, raining: &|_, _| false, hour: 0, said: Vec::new(), booked: booked_from(&kept), added: Vec::new() },
            at + CATCH_UP_HOURS + 2
        )
        .is_empty());
    }
}
