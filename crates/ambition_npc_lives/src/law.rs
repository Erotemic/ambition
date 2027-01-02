//! Each law keeps the debts of the bodies that witnesses could identify.
use crate::property::{PropertyBook, say};
use ambition_characters::{
    actor::{ActorFaction, BodyHealth, CharacterForm, character_catalog::CharacterCatalog},
    control::DrivingParticipant,
};
use ambition_damage::{BodyHitResolution, BodyHitResolved};
use ambition_persistence::{
    save::AmbitionGameSave,
    save_data::{DurableSection, SectionRead},
};
use ambition_platformer2d_actor::body::{
    direction::Fighting,
    watch::{eye_of, sees},
    witnesses::{BillRow, Bills},
};
use ambition_platformer2d_core::{
    BodyKinematics, RoomGeometry, Vec2, replay_messages::ReplayMessageReader,
};
use ambition_platformer2d_shared_tangle::{
    lifecycle::{BrokenCommitted, LiveRoomInstance, LiveRooms, RoomWrite, TakenCommitted},
    sim_id::SimId,
};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use ambition_time::{DayClock, DayCycle, SimTick};
use bevy::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub room: String,
    pub out: (String, String),
    pub desk: Option<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Law {
    pub rooms: BTreeSet<String>,
    pub guards: BTreeSet<String>,
    pub goods: BTreeMap<String, i32>,
    pub assault: i32,
    pub resisting: i32,
    pub escape: i32,
    pub arrest_at: i32,
    pub word_seconds: u32,
    pub forget_hours: u32,
    pub talk: String,
    pub cell: Option<Cell>,
    pub until_boss: Option<String>,
    pub excused: Vec<(String, String)>,
}

impl Law {
    fn fine(&self, thing: &str) -> Option<i32> {
        self.goods
            .iter()
            .filter(|(key, _)| thing.starts_with(key.as_str()))
            .max_by_key(|(key, _)| key.len())
            .map(|(_, worth)| *worth)
    }

    fn excused(&self, save: Option<&AmbitionGameSave>) -> bool {
        save.is_some_and(|save| {
            self.until_boss
                .as_ref()
                .is_some_and(|boss| save.data().boss_is_cleared(boss))
                || self
                    .excused
                    .iter()
                    .any(|(start, end)| save.data().flag(start) && !save.data().flag(end))
        })
    }
}

#[derive(Resource, Clone, Default)]
pub struct LawBook(pub BTreeMap<String, Law>);

type Case = (String, SimId);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Phase {
    Told,
    Wanted,
    Approach,
    Challenge,
    GuardStruck,
    Resisting,
    Arrest,
    InCell,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Pursuit {
    phase: Phase,
    since: u64,
    guard: Option<SimId>,
    room: Option<LiveRoomInstance>,
    warned: bool,
}

#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct LawLedger {
    rows: Bills<Option<i64>>,
    sentences: BTreeMap<SimId, RoomWrite>,
    pardons: BTreeSet<(String, String)>,
    pursuits: BTreeMap<Case, Pursuit>,
    rest: BTreeMap<(LiveRoomInstance, SimId), u64>,
    last: BTreeMap<(String, String), i64>,
}

impl LawLedger {
    fn last_minute(&self, key: &(String, String)) -> Option<i64> {
        self.rows.recent.iter().rev().find(|(_, row, _)| row.owner == key.0 && row.source == key.1)
            .map_or_else(|| self.last.get(key).copied(), |(_, _, minute)| *minute)
    }

    fn pardoned(&self, key: &(String, String)) -> bool {
        self.pardons.contains(key) || self.rows.recent.iter().any(|(_, row, _)| {
            row.owner == key.0 && row.source == key.1 && row.thing == "let_off"
        })
    }

    fn settle(&mut self, now: u64) {
        self.rows.settle_with(now, |row, minute| {
            apply_case_change(&mut self.last, &mut self.pardons, row, minute);
        });
    }

    pub fn serving(&self, who: &SimId) -> bool {
        self.sentences.contains_key(who)
    }

    pub fn owed(&self, law: &str, who: &SimId) -> i32 {
        self.rows.owed(law, who.as_str())
    }

    pub(crate) fn probe(&self) -> u64 {
        ambition_platformer2d_core::snapshot::checksum_bytes(format!("{self:?}").as_bytes())
    }

    pub(super) fn report(
        &mut self,
        at: RoomWrite,
        case: Case,
        law: &Law,
        kind: &str,
        save: Option<&AmbitionGameSave>,
        minute: i64,
    ) -> Result<(), &'static str> {
        if law.excused(save) {
            return Err("The law is suspended.");
        }
        let worth = match kind {
            "assault" => law.assault,
            "resisting" => law.resisting,
            "escape" => law.escape,
            other => law.fine(other).ok_or("Unknown offence.")?,
        };
        self.charge(at, case, format!("report/{kind}"), worth, true, minute);
        Ok(())
    }

    fn charge(
        &mut self,
        at: RoomWrite,
        case: Case,
        thing: String,
        worth: i32,
        seen_by_guard: bool,
        minute: i64,
    ) {
        let (law, who) = &case;
        let source = who.as_str();
        if thing.starts_with("assault/")
            && self.rows.rows().any(|row| {
                row.owner == *law
                    && row.source == source
                    && row.thing == thing
                    && row.worth > 0
                    && at.tick.saturating_sub(row.tick) < 300
            })
        {
            return;
        }
        self.rows.recent.push((
            at,
            BillRow {
                owner: law.clone(),
                source: source.into(),
                thing,
                tick: at.tick,
                worth,
            },
            Some(minute),
        ));
        let chase = self.pursuits.entry(case).or_insert(Pursuit {
            phase: Phase::Told,
            since: at.tick,
            guard: None,
            room: None,
            warned: false,
        });
        if seen_by_guard && chase.phase == Phase::Told {
            chase.phase = Phase::Wanted;
            chase.since = at.tick;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Record {
    #[serde(default)]
    in_cell: BTreeSet<(String, String)>,
    rows: Vec<BillRow>,
    pardons: BTreeSet<(String, String)>,
    last: BTreeMap<(String, String), i64>,
}

ambition_persistence::canonical_encoding!(Record {
    rows,
    pardons,
    in_cell,
    last
});
pub(crate) struct Offences;
impl DurableSection for Offences {
    const KEY: &'static str = "actor.law_offences";
    type Value = Record;
}

/// The save includes the same changes as the live balance. The settled
/// state stays intact until those room writes leave the rewind window.
fn apply_case_change(
    last: &mut BTreeMap<(String, String), i64>,
    pardons: &mut BTreeSet<(String, String)>,
    row: &BillRow,
    minute: Option<i64>,
) {
    let key = (row.owner.clone(), row.source.clone());
    if let Some(minute) = minute {
        last.insert(key, minute);
    } else {
        last.remove(&key);
        if row.thing == "let_off" {
            pardons.insert(key);
        }
    }
}

pub(crate) fn mirror(In(saved): In<Option<Record>>, ledger: Res<LawLedger>) -> Option<Record> {
    if !ledger.is_changed() {
        return None;
    }
    let mut rows = Record {
        in_cell: ledger
            .pursuits
            .iter()
            .filter(|(_, chase)| chase.phase == Phase::InCell)
            .map(|((law, who), _)| (law.clone(), who.as_str().to_owned()))
            .collect(),
        rows: ledger.rows.rows().cloned().collect(),
        pardons: ledger.pardons.clone(),
        last: ledger.last.clone(),
    };
    for (_, row, minute) in &ledger.rows.recent {
        apply_case_change(&mut rows.last, &mut rows.pardons, row, *minute);
    }
    (saved
        .as_ref()
        .map_or_else(|| rows != Record::default(), |record| record != &rows))
    .then_some(rows)
}

pub(crate) fn restore(In(saved): In<SectionRead<Record>>, mut ledger: ResMut<LawLedger>) {
    *ledger = LawLedger::default();
    if let SectionRead::Read(record) = saved {
        ledger.rows.settled = record.rows;
        ledger.last = record.last;
        ledger.pardons = record.pardons;
        resume_open_cases(&mut ledger, &record.in_cell);
    }
}

fn resume_open_cases(ledger: &mut LawLedger, in_cell: &BTreeSet<(String, String)>) {
    let unpaid: BTreeSet<_> = ledger
        .rows
        .rows()
        .map(|row| (row.owner.clone(), row.source.clone()))
        .collect();
    for key in unpaid {
        if ledger.rows.owed(&key.0, &key.1) == 0 {
            continue;
        }
        let phase = if in_cell.contains(&key) {
            Phase::InCell
        } else {
            Phase::Wanted
        };
        ledger
            .pursuits
            .entry((key.0, SimId::from_snapshot(key.1)))
            .or_insert(Pursuit {
                phase,
                since: 0,
                guard: None,
                room: None,
                warned: false,
            });
    }
}

pub(crate) fn retract(world: &mut World, room: LiveRoomInstance, saved_at: u64) {
    if let Some(mut ledger) = world.get_resource_mut::<LawLedger>() {
        let reopened = ledger
            .rows
            .recent
            .iter()
            .any(|(write, row, _)| row.worth < 0 && write.retracted_by(room, saved_at));
        ledger.rows.retract(room, saved_at);
        if reopened {
            resume_open_cases(&mut ledger, &BTreeSet::new());
        }
        ledger
            .sentences
            .retain(|_, write| !write.retracted_by(room, saved_at));
        let LawLedger {
            rows,
            pursuits,
            ..
        } = &mut *ledger;
        pursuits.retain(|(law, who), _| rows.owed(law, who.as_str()) > 0);
    }
}

struct Incident<'a> {
    room: LiveRoomInstance,
    at: Vec2,
    by: Entity,
    kind: &'static str,
    thing: &'a str,
    victim: Option<Entity>,
}

type Residents<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static CharacterForm,
        &'static SimId,
        &'static BodyKinematics,
        &'static BodyHealth,
        Option<&'static ActorFaction>,
        Option<&'static Fighting>,
    ),
    Without<DrivingParticipant>,
>;

#[allow(clippy::too_many_arguments)]
pub(crate) fn observe(
    book: Res<LawBook>,
    mut ledger: ResMut<LawLedger>,
    property: Res<PropertyBook>,
    save: Option<Res<AmbitionGameSave>>,
    catalog: Res<CharacterCatalog>,
    tick: Res<SimTick>,
    (clock, cycle): (Res<DayClock>, Option<Res<DayCycle>>),
    rooms: LiveRooms,
    specs: LiveRoomSpecs,
    geometry: Query<(&LiveRoomInstance, &RoomGeometry)>,
    players: Query<&SimId, With<DrivingParticipant>>,
    residents: Residents,
    (mut takes, mut breaks, mut hits): (
        ReplayMessageReader<TakenCommitted>,
        ReplayMessageReader<BrokenCommitted>,
        ReplayMessageReader<BodyHitResolved>,
    ),
    mut vfx: MessageWriter<ambition_vfx::vfx::VfxInRoom>,
) {
    let now = tick.0;
    let minute = crate::law::report_minute(&clock, cycle.as_deref());
    let mut investigate = |incident: Incident<'_>| {
        let Incident {
            room,
            at,
            by,
            kind,
            thing,
            victim,
        } = incident;
        let Ok(who) = players.get(by) else { return };
        if rooms.of(by) != Some(room) {
            return;
        }
        let Some(level) = specs.definition_in(room) else {
            return;
        };
        let metadata = &level.spec().metadata;
        if metadata.practice || metadata.gallery {
            return;
        }
        let place = &level.spec().id;
        let Some((name, law)) = book.0.iter().find(|(_, law)| law.rooms.contains(place)) else {
            return;
        };
        if law.excused(save.as_deref())
            || (kind == "damage"
                && property
                    .0
                    .get(place)
                    .is_some_and(|owner| owner.worth_of(thing) > 0))
        {
            return;
        }
        let Some(worth) = victim.map(|_| law.assault).or_else(|| law.fine(thing)) else {
            return;
        };
        let solids = geometry
            .iter()
            .find(|(id, _)| **id == room)
            .map(|(_, geo)| &geo.0);
        let mut guard = false;
        let witness = residents
            .iter()
            .filter(|(body, form, _, pose, health, faction, _)| {
                if rooms.of(*body) != Some(room) || faction.is_some_and(|f| f.is_hostile_side()) {
                    return false;
                }
                if Some(*body) != victim
                    && (!health.alive()
                        || !sees(
                            solids,
                            eye_of(pose.pos, pose.canonical_size),
                            pose.facing.signum(),
                            at,
                        ))
                {
                    return false;
                }
                guard |= law.guards.contains(form.id());
                true
            })
            .min_by(|a, b| {
                a.3.pos
                    .distance_squared(at)
                    .total_cmp(&b.3.pos.distance_squared(at))
                    .then(a.2.cmp(b.2))
            });
        let Some((body, form, _, pose, ..)) = witness else {
            return;
        };
        ledger.charge(
            RoomWrite { room, tick: now },
            (name.clone(), who.clone()),
            format!("{kind}/{thing}"),
            worth,
            guard,
            minute,
        );
        if victim.is_some_and(|target| {
            residents
                .get(target)
                .is_ok_and(|(_, form, ..)| law.guards.contains(form.id()))
        }) {
            if let Some(p) = ledger
                .pursuits
                .get_mut(&(name.clone(), who.clone()))
                .filter(|p| !matches!(p.phase, Phase::Resisting | Phase::Arrest | Phase::InCell))
            {
                p.phase = Phase::GuardStruck;
                p.room = Some(room);
                p.since = now;
            }
        }
        say(body, form, pose, room, "law.saw", now, &catalog, &mut vfx);
    };
    for take in takes.read() {
        if let Some(by) = take.by {
            investigate(Incident {
                room: take.room,
                at: take.at,
                by,
                kind: "theft",
                thing: &take.thing,
                victim: None,
            });
        }
    }
    for broken in breaks.read() {
        if let Some(by) = broken.by {
            investigate(Incident {
                room: broken.room,
                at: broken.at,
                by,
                kind: "damage",
                thing: &broken.thing,
                victim: None,
            });
        }
    }
    for hit in hits.read() {
        let (Some(room), Some(by)) = (hit.identity.room, hit.attacker) else {
            continue;
        };
        if hit.observed_at != now
            || !matches!(hit.resolution, BodyHitResolution::Damaged { damage, .. } if damage > 0)
        {
            continue;
        }
        let Ok((_, _, id, pose, _, faction, fight)) = residents.get(hit.body) else {
            continue;
        };
        if faction.is_some_and(|f| f.is_hostile_side())
            || fight.is_some_and(|fight| players.get(by).ok() == Some(&fight.foe))
        {
            continue;
        }
        investigate(Incident {
            room,
            at: pose.pos,
            by,
            kind: "assault",
            thing: id.as_str(),
            victim: Some(hit.body),
        });
    }
}

mod commands;
mod pursuit;
pub(crate) use commands::publish;
use pursuit::resist;
pub(crate) use pursuit::{advance, due, protect};

/// Without a day cycle, time cannot clear an offence.
pub(crate) fn report_minute(clock: &DayClock, cycle: Option<&DayCycle>) -> i64 {
    cycle.map_or(0, |cycle| crate::performance::minute(clock, cycle))
}
