//! The `npc_lives` schema: authored NPC lives as data in Ambition's pack
//! (`assets/data/npc_lives.ron`).
//!
//! A life is a planning domain (`ambition_htn`) and the facts one character
//! starts with: two scientists share one domain and keep their own hours as
//! facts. `holds` says how long a verb keeps a body at its task, in hours of
//! the game's day. The executor that turns a plan's steps into goals on a
//! body is the engine's (`body::life`); which characters live, and how, is
//! this file. Design: `docs/planning/engine/radiant-npc-planning.md`.

use std::collections::{BTreeMap, BTreeSet};

use ambition_content_pack::{lowered_rules, rules_schema, PreparedContentPack, SchemaRegistration};
use ambition_htn::{Domain, Value};
use serde::Deserialize;

pub mod law;
mod schedule;
pub use schedule::{Activity, InRain, Schedule, Window};

/// The authored FILE kind.
pub const NPC_LIVES_SCHEMA: &str = "npc_lives";

/// One character's life: the domain it plans with, its own facts, and the
/// facts it reads from the world when it plans.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LifeRow {
    /// A resident can have a local shelter even on a shared schedule.
    #[serde(default)]
    pub in_rain: Option<InRain>,
    pub domain: String,
    /// Start the routine after this world fact is set.
    #[serde(default)]
    pub active_after_flag: Option<String>,
    /// Stop the routine while the first world fact is set and the second is
    /// not: the story has the character somewhere.
    #[serde(default)]
    pub away_between: Option<(String, String)>,
    /// Use current room presence when the life plans a missed hour.
    #[serde(default)]
    pub reconstruct_presence: bool,
    /// Brain preset for a journey that starts with no live body.
    #[serde(default)]
    pub dormant_brain: Option<String>,
    /// Place IDs, anchor names, or another resident's role (`$resident.role`).
    #[serde(default)]
    pub places: BTreeMap<String, String>,
    /// The facts the character starts with (what it has done).
    #[serde(default)]
    pub facts: BTreeMap<String, Value>,
    /// The facts the author owns (its hours): read from the book each time
    /// the character plans, never kept as its own.
    #[serde(default)]
    pub authored: BTreeMap<String, Value>,
    /// Facts the character keeps that every day starts from again (`ate`:
    /// false): each takes this value on the first plan of a new day.
    #[serde(default)]
    pub daily: BTreeMap<String, Value>,
    /// What the character says for each `say` topic of its domain.
    #[serde(default)]
    pub lines: BTreeMap<String, String>,
    #[serde(default)]
    pub observes: BTreeMap<String, Observation>,
    /// Animation rows for the character's timed activities.
    #[serde(default)]
    pub activity_rows: BTreeMap<String, String>,
    /// The hour that a task ends at, by the task's name. A schedule states it
    /// from its windows, and a domain written by hand states it here.
    #[serde(default)]
    pub activity_ends: BTreeMap<String, i64>,
    #[serde(skip)]
    pub activity_calls: BTreeMap<String, String>,
    /// The look the character wears while it lives this life: a catalog row
    /// that is a `form_of` the character.
    #[serde(default)]
    pub wears: Option<String>,
}

/// A fact the world states, read when a body plans.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum Observation {
    /// No other body in the room holds a claim on this thing.
    Free(String),
    /// A body of this character is in the room.
    Present(String),
    /// This body is in the named room.
    InRoom(String),
    /// This body is in the room of the named anchor.
    AtPlace(String),
    Knows(String),
    WitnessedHarm(String),
    /// It rains in this climate (`day.weather` in the game's rules).
    Raining(String),
    Called(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Relationship {
    Friend,
    Family,
    Colleague,
    Protects,
    Rival,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResidentProfile {
    #[serde(default)]
    pub knows: BTreeSet<String>,
    #[serde(default)]
    pub relationships: BTreeMap<String, Relationship>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Departure {
    EveryDays(u32),
    GuardRequest,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRoad {
    pub when: String,
    pub stop: BTreeMap<String, String>,
}

/// A fight on the road: `until` is the condition line that says it is won.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClearFirst {
    pub until: String,
    pub marks: BTreeMap<String, String>,
}

/// What a member does at `at` to open the road, until `until` holds.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadTask {
    pub at: String,
    pub until: String,
    /// Command lines. `{who}` is the member.
    pub run: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expedition {
    pub departure: Departure,
    pub hours: (u8, u8),
    /// A blocked traveler to one of these places can ask for a guard.
    #[serde(default)]
    pub helps_blocked_to: Vec<String>,
    pub rendezvous: String,
    #[serde(default)]
    pub rally: BTreeMap<String, String>,
    /// A stop on a road that a world fact opens (`when`: a condition line).
    pub open_road: Option<OpenRoad>,
    /// Pass through this room on the way to the site. The return can use a shortcut.
    pub outbound_via: Option<String>,
    /// Renew these rooms on departure.
    #[serde(default)]
    pub renews: Vec<String>,
    pub brain: String,
    pub members: BTreeMap<String, (String, String)>,
    pub leg_minutes: Option<u16>,
    pub site_minutes: Option<u16>,
    pub prep_minutes: Option<u16>,
    #[serde(default)]
    pub prep_rows: BTreeMap<String, String>,
    #[serde(default)]
    pub site_rows: BTreeMap<String, String>,
    /// The party fights the foes it meets in a dangerous room, and does not
    /// walk past them.
    #[serde(default)]
    pub clears_the_road: bool,
    #[serde(default)]
    pub formation: Vec<String>,
    #[serde(default)]
    pub needs_at_site: Vec<String>,
    /// A fight to win on the way to the site.
    pub clears: Option<ClearFirst>,
    /// What a party with no guest does, in a room that a player sees, to open
    /// its road.
    #[serde(default)]
    pub road_tasks: Vec<RoadTask>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gathering {
    pub table: String,
    pub hours: (u8, u8),
    pub members: BTreeSet<String>,
    pub minimum: usize,
    pub wait_seconds: f32,
    pub cue_seconds: f32,
    pub scenes: Vec<Vec<Vec<Cue>>>,
}

/// One who takes a turn in an office.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfficeSeat {
    pub character: String,
    /// Where they stand (`@anchor`); one name for each seat.
    pub home: String,
    /// Where one who brings the office stands (`@anchor`).
    pub guest: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum OfficeVoice {
    Giver,
    Taker,
}

/// An office that its holders pass on in person, with the gear that shows it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Office {
    /// The worn gear of the holder (`worn_gear.ron`).
    pub gear: String,
    /// The held item that it is while it changes hands (`held_item_art.ron`).
    pub item: String,
    /// The hours at which the holder sets out to the next one.
    pub hours: Vec<u8>,
    pub brain: String,
    /// The longest walk, in minutes of the day.
    pub leg_minutes: Option<u16>,
    /// They take turns in this order. The first one starts.
    pub seats: Vec<OfficeSeat>,
    #[serde(default)]
    pub lines: Vec<(OfficeVoice, String)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Attendance {
    #[default]
    Any,
    Full,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cue {
    pub speaker: String,
    #[serde(default)]
    pub attendance: Attendance,
    pub with: Option<String>,
    pub text: Option<String>,
    pub pose: Option<(String, f32)>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub arrival: String,
    #[serde(default)]
    pub workstations: Vec<String>,
    #[serde(default)]
    pub seats: Vec<String>,
    #[serde(default)]
    pub beds: Vec<String>,
    #[serde(default)]
    pub instruments: Vec<String>,
}

/// An instrument slot and its playing row.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Instrument {
    Seated {
        row: String,
        #[serde(default)]
        prop_row: Option<String>,
    },
    Portable { item: String, row: String },
}

/// The cue and the required slots for one arrangement.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerformanceScore {
    pub cue: String,
    pub state: String,
    pub requires: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BandCall {
    pub members: BTreeSet<String>,
    pub hours: u32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NpcLives {
    #[serde(default)]
    pub calls: BTreeMap<String, BandCall>,
    /// Planning domains by name.
    pub domains: BTreeMap<String, Domain>,
    #[serde(default)]
    pub schedules: BTreeMap<String, Schedule>,
    /// Stable place IDs with arrival anchors and activity slots.
    #[serde(default)]
    pub places: BTreeMap<String, Place>,
    #[serde(default)]
    pub people: BTreeMap<String, ResidentProfile>,
    /// Members of a group start as friends. A personal relation can change that.
    #[serde(default)]
    pub friend_groups: BTreeMap<String, BTreeSet<String>>,
    #[serde(default)]
    pub expeditions: BTreeMap<String, Expedition>,
    #[serde(default)]
    pub gatherings: BTreeMap<String, Gathering>,
    #[serde(default)]
    pub offices: BTreeMap<String, Office>,
    /// Lives by the character id of the body that lives them.
    pub lives: BTreeMap<String, LifeRow>,
    /// How long each verb keeps a body at its task (hours). A verb not named
    /// is done the tick it starts; `go_to` is done on arrival.
    #[serde(default)]
    pub holds: BTreeMap<String, f32>,
    /// The activity rows that are gestures: made now and then, and not for the
    /// whole of a task. Every other row is a state, and loops.
    #[serde(default)]
    pub gestures: BTreeMap<String, Gesture>,
    /// Seat points and their focus points, by room.
    #[serde(default)]
    pub seats: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    pub instruments: BTreeMap<String, Instrument>,
    #[serde(default)]
    pub performance_scores: Vec<PerformanceScore>,
    /// Whose the breakable things of a room are, by room id.
    #[serde(default)]
    pub property: BTreeMap<String, RoomProperty>,
    #[serde(default)]
    pub laws: BTreeMap<String, law::Law>,
}

/// A gesture of a body at its task (seconds).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gesture {
    pub lasts: f32,
    /// From the start of one to the start of the next.
    pub every: f32,
    /// The row goes round while the gesture lasts, and does not hold its end.
    #[serde(default)]
    pub loops: bool,
    /// It is made to somebody: a body alone does not make it.
    #[serde(default)]
    pub company: bool,
}

/// An owned room: a player who breaks its things in the owner's sight owes
/// for them.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomProperty {
    pub owner: String,
    /// Coins, by the start of a prop's name; the longest one that fits.
    pub worth: BTreeMap<String, u32>,
    /// The debt at which the owner has had enough.
    pub limit: u32,
    /// From the first flag until the second, nothing goes on the bill.
    #[serde(default)]
    pub excused: Option<(String, String)>,
    /// At this debt the owner is out of patience (`resident.out_of_patience`).
    /// What they do about it is a scene's to say.
    #[serde(default)]
    pub patience: Option<u32>,
}

impl NpcLives {
    pub fn expanded(&self) -> Self {
        self.expand(&mut Vec::new())
    }

    fn expand(&self, problems: &mut Vec<String>) -> Self {
        let mut result = self.clone();
        for (resident, life) in &mut result.lives {
            if let Some(schedule) = self.schedules.get(&life.domain) {
                let mut schedule = schedule.clone();
                let mut assigned = life.in_rain.is_some();
                if let Some(rain) = life.in_rain.take() {
                    if !(0 <= rain.hours.0 && rain.hours.0 < rain.hours.1 && rain.hours.1 <= 24) {
                        problems.push(format!("lives.{resident}.in_rain needs hours within one day"));
                    }
                    schedule.in_rain = Some(rain);
                }
                schedule.bind_places(|destination| {
                    let Some(role) = destination.strip_prefix('$') else { return };
                    assigned = true;
                    match self.arrival(resident, role) {
                        Some(arrival) => *destination = arrival,
                        None => problems.push(format!("lives.{resident}.places.{role} needs a place ID or anchor")),
                    }
                });
                schedule.bind_slots(|role, verb| {
                    assigned = true;
                    let slots = self.place_assignment(resident, role).and_then(|name| self.places.get(name))
                        .map(|place| match verb {
                            "work" => &place.workstations,
                            "sleep" => &place.beds,
                            "play" => &place.instruments,
                            _ => &place.seats,
                        });
                    if let Some(slots) = slots.filter(|slots| !slots.is_empty()) {
                        slots.clone()
                    } else {
                        problems.push(format!("lives.{resident}.places.{role} needs a place with a {verb} slot"));
                        Vec::new()
                    }
                });
                schedule.prepare_life(life);
                if assigned {
                    let domain = format!("{} [{resident}]", life.domain);
                    if self.domains.contains_key(&domain) {
                        problems.push(format!("domains.{domain} overlaps a resident schedule"));
                    }
                    life.domain = domain;
                }
                result.domains.entry(life.domain.clone()).or_insert_with(|| schedule.lower());
            } else if let Some(domain) = self.domains.get(&life.domain) {
                // A hand-written domain names the places of a resident by role too.
                let mut domain = domain.clone();
                let mut assigned = false;
                for primitive in domain.primitive.values_mut() {
                    let Some(target) = &mut primitive.action.target else { continue };
                    let Some(role) = target.strip_prefix('$') else { continue };
                    assigned = true;
                    // A bed is claimed by its own name, and not by the floor beside it.
                    let bed = matches!(primitive.action.verb.as_str(), "claim" | "sleep" | "release")
                        .then(|| self.place_assignment(resident, role).and_then(|name| self.places.get(name))?.beds.first().cloned()).flatten();
                    match bed.or_else(|| self.arrival(resident, role)) {
                        Some(arrival) => *target = arrival,
                        None => problems.push(format!("lives.{resident}.places.{role} needs a place ID or anchor")),
                    }
                }
                if assigned {
                    life.domain = format!("{} [{resident}]", life.domain);
                    result.domains.insert(life.domain.clone(), domain);
                }
            }
        }
        result
    }

    /// The anchor where `resident` arrives at the place of this role.
    fn arrival(&self, resident: &str, role: &str) -> Option<String> {
        let assignment = self.place_assignment(resident, role)?;
        if assignment.starts_with('@') {
            return (assignment.len() > 1).then(|| assignment.to_owned());
        }
        self.places.get(assignment).map(|place| place.arrival.clone())
    }

    fn place_assignment(&self, resident: &str, role: &str) -> Option<&str> {
        let mut assignment = self.lives.get(resident)?.places.get(role)?.as_str();
        let mut followed = BTreeSet::new();
        while let Some(reference) = assignment.strip_prefix('$') {
            let (resident, role) = reference.split_once('.')?;
            if !followed.insert((resident, role)) {
                return None;
            }
            assignment = self.lives.get(resident)?.places.get(role)?.as_str();
        }
        Some(assignment)
    }
}

fn problems(authored: &NpcLives) -> Vec<String> {
    let mut problems = Vec::new();
    law::check(&authored.laws, &mut problems);
    let is_anchor = |place: &str| place.starts_with('@') && place.len() > 1;
    for (name, place) in &authored.places {
        if !is_anchor(&place.arrival) {
            problems.push(format!("places.{name}.arrival needs a named anchor"));
        }
        if place.workstations.iter().chain(&place.seats).chain(&place.beds).chain(&place.instruments).any(|slot| slot.trim().is_empty()) {
            problems.push(format!("places.{name} has an empty slot name"));
        }
    }
    for score in &authored.performance_scores {
        if score.cue.trim().is_empty() || score.state.trim().is_empty()
            || score.requires.is_empty() || score.requires.iter().any(|slot| !authored.instruments.contains_key(slot))
        {
            problems.push(format!("performance score `{}/{}` needs a cue, state, and known instrument slots", score.cue, score.state));
        }
    }
    for (name, trip) in &authored.expeditions {
        if !trip.helps_blocked_to.is_empty() && (trip.departure != Departure::GuardRequest
            || trip.helps_blocked_to.iter().any(|place| !is_anchor(place))) {
            problems.push(format!("expeditions.{name}.helps_blocked_to needs a GuardRequest and destination anchors"));
        }
        if trip.departure == Departure::EveryDays(0) || trip.hours.0 >= trip.hours.1 || trip.hours.1 > 24 || trip.brain.trim().is_empty() {
            problems.push(format!("expeditions.{name} needs a cadence, a departure window, and a brain preset"));
        }
        if !trip.rally.is_empty() && (trip.rally.keys().ne(trip.members.keys())
            || trip.rally.values().any(|place| !is_anchor(place))) {
            problems.push(format!("expeditions.{name} needs one rally anchor per member"));
        }
        if trip.open_road.as_ref().is_some_and(|road| road.when.trim().is_empty() || trip.rally.is_empty()
            || road.stop.keys().ne(trip.members.keys())
            || road.stop.iter().any(|(resident, place)| !is_anchor(place) || trip.rally.get(resident) == Some(place)))
        {
            problems.push(format!("expeditions.{name}: an open road needs a condition, rally places, and one other anchor per member"));
        }
        if trip.clears.as_ref().is_some_and(|fight| fight.until.trim().is_empty()
            || fight.marks.keys().ne(trip.members.keys()) || fight.marks.values().any(|place| !is_anchor(place)))
        {
            problems.push(format!("expeditions.{name}: a fight on the road needs a condition and one anchor per member"));
        }
        if trip.road_tasks.iter().any(|task| !is_anchor(&task.at) || task.until.trim().is_empty() || task.run.is_empty()) {
            problems.push(format!("expeditions.{name}: a road task needs an anchor, a condition and a command"));
        }
        if !is_anchor(&trip.rendezvous) || trip.members.is_empty()
            || trip.members.values().any(|(site, home)| !is_anchor(site) || !is_anchor(home) || site == home)
        {
            problems.push(format!("expeditions.{name} needs a rendezvous anchor and site and return anchors for each member"));
        }
        if trip.leg_minutes == Some(0) || trip.site_minutes == Some(0)
            || trip.site_rows.iter().chain(&trip.prep_rows)
                .any(|(resident, row)| !trip.members.contains_key(resident) || row.trim().is_empty())
        {
            problems.push(format!("expeditions.{name} needs positive travel and site times and site poses for members"));
        }
    }
    for (name, gathering) in &authored.gatherings {
        if !authored.seats.values().any(|slots| slots.values().any(|focus| focus == &gathering.table))
            || gathering.hours.0 >= gathering.hours.1 || gathering.hours.1 > 24
            || !(2..=gathering.members.len()).contains(&gathering.minimum)
            || !gathering.wait_seconds.is_finite() || gathering.wait_seconds < 0.0
            || !gathering.cue_seconds.is_finite() || gathering.cue_seconds <= 0.0
        {
            problems.push(format!("gatherings.{name} needs a seat focus, valid hours, a quorum, and cue timing"));
        }
        if gathering.scenes.is_empty() || gathering.scenes.iter().any(|scene| scene.is_empty() || scene.iter().any(Vec::is_empty)) {
            problems.push(format!("gatherings.{name} needs at least one scene with cues"));
        }
        for cue in gathering.scenes.iter().flatten().flatten() {
            if !gathering.members.contains(&cue.speaker)
                || cue.with.as_ref().is_some_and(|other| !gathering.members.contains(other))
                || (cue.text.as_ref().is_none_or(|text| text.trim().is_empty()) && cue.pose.is_none())
                || cue.pose.as_ref().is_some_and(|(row, seconds)| row.trim().is_empty()
                    || !seconds.is_finite() || *seconds <= 0.0 || *seconds > gathering.cue_seconds)
            {
                problems.push(format!("gatherings.{name} needs valid cues for its members"));
            }
        }
    }
    for (name, office) in &authored.offices {
        if office.gear.trim().is_empty() || office.item.trim().is_empty() || office.brain.trim().is_empty()
            || office.hours.is_empty() || office.hours.iter().any(|hour| *hour > 23) || office.leg_minutes == Some(0)
        {
            problems.push(format!("offices.{name} needs a gear, an item, a brain preset, and hours from 0 to 23"));
        }
        let homes: BTreeSet<&String> = office.seats.iter().map(|seat| &seat.home).collect();
        if office.seats.len() < 2 || homes.len() != office.seats.len()
            || office.seats.iter().any(|seat| !is_anchor(&seat.home) || !is_anchor(&seat.guest) || seat.home == seat.guest)
        {
            problems.push(format!("offices.{name} needs two or more seats, each with its own home anchor and a guest anchor"));
        }
        if office.lines.len() > 8 || office.lines.iter().any(|(_, text)| text.trim().is_empty()) {
            problems.push(format!("offices.{name} has an empty line, or more than eight"));
        }
    }
    for (stage, call) in &authored.calls {
        if call.hours == 0 || call.members.is_empty() {
            problems.push(format!("calls.{stage} needs a duration and musicians"));
        }
        for member in &call.members {
            let schedule = authored.lives.get(member).and_then(|life| authored.schedules.get(&life.domain));
            if !schedule.is_some_and(|day| day.windows.iter().any(|w| w.when_called.as_ref() == Some(stage))) {
                problems.push(format!("calls.{stage} has no performance for {member}"));
            }
        }
    }
    for (name, schedule) in &authored.schedules {
        if authored.domains.contains_key(name) {
            problems.push(format!("`schedules.{name}` and `domains.{name}` use the same name"));
        }
        // In the day: the rows after it have the night.
        if let Some((start, end)) = schedule.in_rain.as_ref().map(|rain| rain.hours).filter(|(start, end)| !(0 <= *start && start < end && *end <= 24)) {
            problems.push(format!("`schedules.{name}.in_rain` has invalid hours ({start}, {end}): they are of one day"));
        }
        let mut ids = std::collections::BTreeSet::new();
        for window in &schedule.windows {
            if let Some(stage) = &window.when_called {
                if !matches!(&window.activity, Activity::Play(slots) if !slots.is_empty()) {
                    problems.push(format!("schedules.{name}.{} needs instruments for a call", window.id));
                }
                if !authored.calls.contains_key(stage) {
                    problems.push(format!("schedules.{name}.{} calls unknown band {stage}", window.id));
                }
                for (member, life) in &authored.lives {
                    if life.domain == *name && authored.calls.get(stage).is_some_and(|call| !call.members.contains(member)) {
                        problems.push(format!("{member} answers a call for {stage} but is not a member"));
                    }
                }
            }
            if window.id.trim().is_empty() || !ids.insert(&window.id) {
                problems.push(format!("`schedules.{name}` needs a unique id for each window"));
            }
            let (start, end) = window.hours;
            if !(0..24).contains(&start) || !(0..=24).contains(&end) || start == end {
                problems.push(format!("`schedules.{name}` has invalid hours ({start}, {end})"));
            }
            if window.weekdays.iter().any(|day| !(0..7).contains(day)) {
                problems.push(format!("`schedules.{name}` has a weekday outside 0 to 6 for `{}`", window.id));
            }
            if window.at.as_ref().is_some_and(|anchor| !(anchor.starts_with('@') || anchor.starts_with('$')) || anchor.len() == 1) {
                problems.push(format!("`schedules.{name}` needs a named anchor or a place role in `at`"));
            }
            if matches!(&window.activity, Activity::Sit(slots) if slots.is_empty()) {
                problems.push(format!("`schedules.{name}` needs a seat for `{}`", window.id));
            }
            if matches!(&window.activity, Activity::Work(slots) if slots.is_empty()) {
                problems.push(format!("`schedules.{name}` needs a workstation for `{}`", window.id));
            }
            if matches!(&window.activity, Activity::Sleep(slots) if slots.is_empty()) {
                problems.push(format!("`schedules.{name}` needs a bed for `{}`", window.id));
            }
            if let Activity::Round(stops) = &window.activity {
                if stops.is_empty() || stops.iter().any(|(place, row)| place.trim().is_empty() || row.trim().is_empty())
                    || !authored.holds.get(schedule::TEND).is_some_and(|hours| *hours > 0.0)
                {
                    problems.push(format!("`schedules.{name}` needs places, a row at each, and a `tend` hold for `{}`", window.id));
                }
                if window.then.is_some() || window.remain.is_some() {
                    problems.push(format!("`schedules.{name}`: the round `{}` has no end, so nothing comes after it", window.id));
                }
            }
            if window.lasts && !matches!(&window.activity, Activity::Work(_) | Activity::Sit(_)) {
                problems.push(format!("`schedules.{name}`: only work or a seat lasts to the end of `{}`", window.id));
            }
            if !matches!(&window.activity, Activity::Visit(_)) && (window.greeting.is_some() || window.linger.is_some()) {
                problems.push(format!("`schedules.{name}` uses a greeting or a hold outside a visit"));
            }
            if window.linger.as_ref().is_some_and(|verb| {
                matches!(verb.as_str(), "work" | "sit" | "sleep" | "go_to" | "claim" | "release" | "say")
                    || !authored.holds.get(verb).is_some_and(|hours| *hours > 0.0)
            }) {
                problems.push(format!("`schedules.{name}` needs a timed hold for `{}`", window.id));
            }
        }
    }
    let lives = authored.expand(&mut problems);
    for (name, domain) in &lives.domains {
        if let Err(error) = domain.validate() {
            problems.push(format!("`domains.{name}`: {error}"));
        }
    }
    for (character, life) in &lives.lives {
        if !lives.domains.contains_key(&life.domain) {
            problems.push(format!("`lives.{character}` plans with `{}`, which no domain is", life.domain));
        }
        for (kind, names) in [
            ("observes", life.observes.keys().collect::<Vec<_>>()),
            ("authors", life.authored.keys().collect()),
            ("starts each day with", life.daily.keys().collect()),
        ] {
            if let Some(name) = names.iter().find(|name| life.facts.contains_key(**name)) {
                problems.push(format!("`lives.{character}` both keeps and {kind} `{name}`; the {kind} value replaces the kept one"));
            }
        }
        if let Some(name) = life.observes.keys().find(|name| life.authored.contains_key(*name)) {
            problems.push(format!("`lives.{character}` both authors and observes `{name}`"));
        }
        if let Some(name) = life.daily.keys().find(|name| life.authored.contains_key(*name) || life.observes.contains_key(*name)) {
            problems.push(format!("`lives.{character}` starts each day with `{name}`, which it also authors or observes"));
        }
    }
    // The verbs the engine's executor carries out itself (`body::life`);
    // any other verb a domain uses must be a declared hold, or a step with it
    // would stop every plan it is in.
    const ENGINE_VERBS: [&str; 4] = ["go_to", "claim", "release", "say"];
    for (name, domain) in &lives.domains {
        for (task, primitive) in &domain.primitive {
            let verb = primitive.action.verb.as_str();
            if !ENGINE_VERBS.contains(&verb) && !lives.holds.contains_key(verb) {
                problems.push(format!(
                    "`domains.{name}.primitive.{task}` uses the verb `{verb}`, which the executor does not carry out; \
                     declare it in `holds` (a timed task) or use one of {ENGINE_VERBS:?}"
                ));
            }
        }
    }
    for (character, life) in &lives.lives {
        let Some(domain) = lives.domains.get(&life.domain) else { continue };
        for (key, row) in &life.activity_rows {
            // A verb, or one task of the domain (a stop of a round).
            let verb = domain.primitive.get(key).map_or(key, |task| &task.action.verb);
            let timed = lives.holds.get(verb).is_some_and(|hours| *hours > 0.0);
            let used = domain.primitive.values().any(|task| task.action.verb == *verb);
            if !timed || !used || row.trim().is_empty() {
                problems.push(format!("`lives.{character}.activity_rows.{verb}` needs a row name and a timed verb in the domain"));
            }
        }
        for (task, primitive) in &domain.primitive {
            if primitive.action.verb == "play" {
                let target = primitive.action.target.as_deref().unwrap_or_default();
                match lives.instruments.get(target) {
                    None => problems.push(format!("`lives.{character}` needs an instrument slot for `{task}`: `{target}`")),
                    Some(Instrument::Seated { row, .. }) if row.trim().is_empty() =>
                        problems.push(format!("`lives.{character}` needs a playing row for `{task}`")),
                    Some(Instrument::Portable { item, row }) if item.trim().is_empty() || row.trim().is_empty() =>
                        problems.push(format!("instrument slot `{target}` needs an item placement ID and a row")),
                    _ => {}
                }
            }
            if primitive.action.verb == "say" {
                let topic = primitive.action.target.clone().unwrap_or_default();
                if !life.lines.contains_key(&topic) {
                    problems.push(format!("`lives.{character}` has no line for `{topic}`, which `{task}` says"));
                }
            }
        }
    }
    for (verb, hours) in &lives.holds {
        if !(hours.is_finite() && *hours >= 0.0) {
            problems.push(format!("`holds.{verb}` is {hours}; a hold is hours, 0 or more"));
        }
    }
    for (row, gesture) in &lives.gestures {
        if !(gesture.lasts > 0.0 && gesture.every > gesture.lasts && gesture.every.is_finite()) {
            problems.push(format!("`gestures.{row}` lasts {} s of each {} s; it must be shorter than the time between two", gesture.lasts, gesture.every));
        }
    }
    for (room, seats) in &lives.seats {
        for (slot, focus) in seats {
            if room.trim().is_empty() || slot.trim().is_empty() || focus.trim().is_empty() {
                problems.push(format!("`seats.{room}.{slot}` needs a room, a seat point, and a focus point"));
            }
        }
    }
    problems
}

/// The schema, for Ambition's pack.
pub fn npc_lives_schema() -> SchemaRegistration {
    rules_schema::<NpcLives>(
        NPC_LIVES_SCHEMA,
        1,
        crate::AMBITION_CAPABILITY,
        "Ambition's NPC lives: planning domains, the characters that plan with \
         them and their own facts, and how long each verb holds a body.",
        problems,
    )
}

/// The lives `pack` states, if it states any.
pub fn lowered_npc_lives(pack: &PreparedContentPack) -> Option<&NpcLives> {
    lowered_rules::<NpcLives>(pack, NPC_LIVES_SCHEMA)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lives(verb: &str, lines: &str) -> NpcLives {
        ron::from_str(&format!(
            r#"(
                domains: {{ "d": (root: "day", compound: {{ "day": [(name: "talk", subtasks: ["talk"])] }},
                    primitive: {{ "talk": (action: (verb: "{verb}", target: Some("topic"))) }}) }},
                lives: {{ "someone": (domain: "d", lines: {{ {lines} }}) }},
                holds: {{ "use": 0.25 }},
            )"#
        ))
        .expect("the test lives parse")
    }

    /// A verb the executor does not carry out, and no hold declares, is
    /// refused: a step with it would never be done.
    #[test]
    fn a_verb_nothing_carries_out_is_refused() {
        assert!(problems(&lives("dance", "")).iter().any(|problem| problem.contains("the verb `dance`")));
        assert!(problems(&lives("use", "")).is_empty(), "a declared hold is carried out");
    }

    /// A `say` with no authored line for its topic is refused.
    #[test]
    fn a_line_nobody_wrote_is_refused() {
        assert!(problems(&lives("say", "")).iter().any(|problem| problem.contains("no line for `topic`")));
        assert!(problems(&lives("say", r#""topic": "hello""#)).is_empty());
    }
}
