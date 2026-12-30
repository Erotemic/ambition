//! A shared activity for bodies seated at the same table.

use std::collections::{BTreeMap, BTreeSet};

use ambition_characters::{actor::CharacterForm, control::DrivingParticipant};
use ambition_persistence::save_data::{DurableSection, SectionRead};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{take_rewound, LiveRoomInstance, RoomWrite};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use ambition_time::{DayClock, DayCycle, SimStepPeriod, SimTick};
use ambition_vfx::vfx::{VfxMessage, VfxWriter};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use ambition_platformer2d_actor::body::attention::{AttentionClaims, AttentionSource};
use ambition_platformer2d_actor::body::VoiceHeld;
use crate::life::{LifeBook, LifeLedger};
use crate::seating::FurnitureUse;

#[derive(Clone, Debug)]
pub struct Gathering {
    pub table: String,
    pub hours: (u8, u8),
    pub members: BTreeSet<String>,
    pub minimum: usize,
    pub wait_seconds: f32,
    pub cue_seconds: f32,
    /// Scenes in rotation order. Each turn has alternatives in preference order.
    pub scenes: Vec<Vec<Vec<Cue>>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Attendance {
    #[default]
    Any,
    Full,
    Missing,
}

impl Attendance {
    fn matches(self, full: bool) -> bool {
        match self {
            Self::Any => true,
            Self::Full => full,
            Self::Missing => !full,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Cue {
    pub speaker: String,
    pub attendance: Attendance,
    pub with: Option<String>,
    pub text: Option<String>,
    pub pose: Option<(String, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Progress {
    day: u32,
    next_turn: usize,
    #[serde(default)]
    requested: Option<usize>,
}

ambition_persistence::canonical_encoding!(Progress { day, next_turn, requested });

#[derive(Clone, Debug, PartialEq, Eq)]
struct Running {
    progress: Progress,
    /// The room stays the owner until it retires or the scene ends.
    room: Option<LiveRoomInstance>,
    next_tick: u64,
    /// Who has the cue until then.
    speaker: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct GatheringLog {
    runs: BTreeMap<String, Running>,
    writes: Vec<(RoomWrite, String, Option<Running>)>,
}

impl GatheringLog {
    fn write(&mut self, name: &str, run: Running, at: RoomWrite) {
        let before = self.runs.insert(name.to_owned(), run);
        self.writes.push((at, name.to_owned(), before));
    }

    /// The last tick a scene at `table` in `room` holds `resident`'s voice.
    fn voice_held_through(
        &self,
        book: &LifeBook,
        room: LiveRoomInstance,
        table: &str,
        resident: &str,
    ) -> Option<u64> {
        self.runs
            .iter()
            .filter(|(name, run)| {
                run.room == Some(room)
                    && book
                        .gatherings
                        .get(*name)
                        .is_some_and(|scene| scene.table == table && scene.members.contains(resident))
            })
            .map(|(_, run)| run.next_tick)
            .max()
    }
}

/// Write each seated resident's [`VoiceHeld`] from the scenes at its table,
/// and clear it on a body that stood up.
///
/// It runs in `WorldPrep` just before the ambient bark reads it. No system
/// changes the scenes, the chairs or the book in `WorldPrep`, so the value is
/// the one the bark would compute from them.
pub(crate) fn hold_voices(
    book: Option<Res<LifeBook>>,
    ledger: Option<Res<LifeLedger>>,
    rooms: Option<LiveRoomSpecs>,
    mut seated: Query<(Entity, &FurnitureUse, Option<&ambition_combat::components::ActorInteraction>, &mut VoiceHeld)>,
    mut standing: Query<&mut VoiceHeld, Without<FurnitureUse>>,
) {
    for mut held in &mut standing {
        held.set_if_neq(VoiceHeld(None));
    }
    for (entity, chair, interaction, mut held) in &mut seated {
        let through = (|| {
            let (book, ledger, rooms) = (book.as_deref()?, ledger.as_deref()?, rooms.as_ref()?);
            let table = rooms
                .spec_of(entity)
                .and_then(|room| book.seats.get(&room.id))
                .and_then(|slots| slots.get(&chair.slot))?;
            let resident = ambition_platformer2d_actor::body::npcs::npc_character_id(&interaction?.interactable)?;
            ledger.gatherings.voice_held_through(book, chair.room, table, resident)
        })();
        held.set_if_neq(VoiceHeld(through));
    }
}

/// The others at a table attend to the one who has the cue.
pub(crate) fn attend_to_the_cue(
    book: Option<Res<LifeBook>>,
    ledger: Option<Res<LifeLedger>>,
    rooms: Option<LiveRoomSpecs>,
    tick: Res<SimTick>,
    seated: Query<(Entity, &CharacterForm, &ae::BodyKinematics, &FurnitureUse)>,
    mut claims: ResMut<AttentionClaims>,
) {
    let (Some(book), Some(ledger), Some(rooms)) = (book, ledger, rooms) else { return };
    for (name, run) in ledger.gatherings.runs.iter().filter(|(_, run)| run.next_tick > tick.0) {
        let (Some(scene), Some(room), Some(speaker)) = (book.gatherings.get(name), run.room, run.speaker.as_ref()) else { continue };
        let Some(seats) = rooms.definition_in(room).and_then(|definition| book.seats.get(&definition.spec().id)) else { continue };
        let here = || seated.iter().filter(|(_, form, _, chair)| {
            chair.room == room && scene.members.contains(form.id()) && seats.get(&chair.slot) == Some(&scene.table)
        });
        let Some((who, _, at, _)) = here().find(|(_, form, ..)| form.id() == speaker) else { continue };
        for (listener, ..) in here() {
            claims.claim(listener, who, at.pos, AttentionSource::Gathering);
        }
    }
}

pub(crate) struct GatheringsSection;

impl DurableSection for GatheringsSection {
    const KEY: &'static str = "actor.gatherings";
    type Value = BTreeMap<String, Progress>;
}

pub(crate) fn mirror(
    In(saved): In<Option<BTreeMap<String, Progress>>>,
    ledger: Res<LifeLedger>,
) -> Option<BTreeMap<String, Progress>> {
    let runs = &ledger.gatherings.runs;
    if !ledger.is_changed() || (saved.is_none() && runs.is_empty()) {
        return None;
    }
    let now = runs
        .iter()
        .map(|(name, run)| (name.clone(), run.progress))
        .collect();
    (saved.as_ref() != Some(&now)).then_some(now)
}

pub(crate) fn restore(
    In(saved): In<SectionRead<BTreeMap<String, Progress>>>,
    mut ledger: ResMut<LifeLedger>,
) {
    let runs = match saved {
        SectionRead::Read(runs) => runs
            .into_iter()
            .map(|(name, progress)| {
                (
                    name,
                    Running {
                        progress,
                        next_tick: 0,
                        room: None,
                        speaker: None,
                    },
                )
            })
            .collect(),
        _ => BTreeMap::new(),
    };
    ledger.gatherings = GatheringLog {
        runs,
        writes: Vec::new(),
    };
}

pub(crate) fn retract(world: &mut World, room: LiveRoomInstance, saved_at: u64) {
    let Some(mut ledger) = world.get_resource_mut::<LifeLedger>() else {
        return;
    };
    let log = &mut ledger.gatherings;
    for (_, name, before) in take_rewound(&mut log.writes, room, saved_at, |(at, ..)| *at) {
        if let Some(before) = before {
            log.runs.insert(name, before);
        } else {
            log.runs.remove(&name);
        }
    }
}

struct Attendee {
    body: Entity,
    autonomous: bool,
    since_seated: f32,
    speech_at: ae::Vec2,
}

fn ready(scene: &Gathering, seated: &BTreeMap<&str, Attendee>, continuing: bool) -> bool {
    if seated.len() < scene.minimum {
        return false;
    }
    continuing
        || seated.len() == scene.members.len()
        || seated
            .values()
            .filter(|person| person.since_seated >= scene.wait_seconds)
            .count()
            >= scene.minimum
}

/// Start when the table is ready. Choose each cue from the current attendance.
pub(crate) fn advance(
    book: Res<LifeBook>,
    mut ledger: ResMut<LifeLedger>,
    time: (
        Res<DayClock>,
        Option<Res<DayCycle>>,
        Res<SimTick>,
        Option<Res<SimStepPeriod>>,
    ),
    rooms: LiveRoomSpecs,
    mut chairs: Query<(
        Entity,
        &CharacterForm,
        &ae::BodyKinematics,
        &mut FurnitureUse,
        Has<DrivingParticipant>,
    )>,
    mut effects: VfxWriter,
) {
    let (clock, Some(cycle), tick, period) = time else {
        return;
    };
    if clock.day == 0 || cycle.day_length_s <= 0.0 {
        return;
    }
    let hour = clock.hour(&cycle);
    if ledger
        .gatherings
        .writes
        .iter()
        .any(|(at, ..)| at.beyond_the_horizon(tick.0))
    {
        ledger
            .gatherings
            .writes
            .retain(|(at, ..)| !at.beyond_the_horizon(tick.0));
    }
    for (name, scene) in &book.gatherings {
        let current = ledger
            .gatherings
            .runs
            .get(name)
            .filter(|run| run.progress.day == clock.day)
            .cloned();
        let requested = current.as_ref().and_then(|run| run.progress.requested);
        if requested.is_none() && !(f32::from(scene.hours.0)..f32::from(scene.hours.1)).contains(&hour) {
            continue;
        }
        let Some(index) = requested.unwrap_or((clock.day - 1) as usize).checked_rem(scene.scenes.len()) else {
            continue;
        };
        let turns = &scene.scenes[index];
        let first_turn = current.as_ref().map_or(0, |run| run.progress.next_turn);
        if first_turn >= turns.len() || current.as_ref().is_some_and(|run| run.next_tick > tick.0) {
            continue;
        }

        let mut tables = BTreeMap::<_, BTreeMap<_, Attendee>>::new();
        for (body, character, kin, chair, driven) in &chairs {
            let Some(member) = scene.members.get(character.id()) else {
                continue;
            };
            let Some(since_seated) = chair.settled_for() else {
                continue;
            };
            let Some(room) = rooms.definition_in(chair.room).map(|room| room.spec()) else {
                continue;
            };
            if at_table(&book, scene, room, chair) {
                tables
                    .entry(chair.room)
                    .or_default()
                    .entry(member.as_str())
                    .or_insert(Attendee {
                        body,
                        autonomous: !driven,
                        since_seated,
                        speech_at: kin.pos + ae::Vec2::new(0.0, -kin.size().y * 0.72 - 3.0),
                    });
            }
        }
        let current_room = current
            .and_then(|run| run.room)
            .filter(|room| rooms.definition_in(*room).is_some());
        let Some((room, seated)) = tables.iter().find(|(room, seated)| {
            current_room.is_none_or(|owner| owner == **room) && ready(scene, seated, requested.is_some() || first_turn > 0)
        }) else {
            continue;
        };
        let full = seated.len() == scene.members.len();
        let cue = turns
            .iter()
            .enumerate()
            .skip(first_turn)
            .find_map(|(turn, choices)| {
                let cue = choices.iter().find(|cue| {
                    seated
                        .get(cue.speaker.as_str())
                        .is_some_and(|speaker| speaker.autonomous)
                        && cue.attendance.matches(full)
                        && cue
                            .with
                            .as_ref()
                            .is_none_or(|other| seated.contains_key(other.as_str()))
                })?;
                Some((turn, cue))
            });
        let mut next_turn = turns.len();
        if let Some((turn, cue)) = cue {
            let speaker = &seated[cue.speaker.as_str()];
            if let Some(text) = &cue.text {
                effects.write_in(
                    Some(*room),
                    VfxMessage::SpeechBubble {
                        mood: None,
                        speaker: Some(speaker.body),
                        pos: speaker.speech_at,
                        text: text.clone(),
                    },
                );
            }
            if let Some((row, seconds)) = &cue.pose {
                if let Ok((_, _, _, mut chair, _)) = chairs.get_mut(speaker.body) {
                    chair.start_gesture(row, *seconds);
                }
            }
            next_turn = turn + 1;
        }
        let period = period.as_deref().map_or(1.0 / 60.0, |period| period.0);
        let next_tick = tick
            .0
            .saturating_add((scene.cue_seconds / period).ceil() as u64);
        ledger.gatherings.write(
            name,
            Running {
                progress: Progress {
                    day: clock.day,
                    next_turn,
                    requested,
                },
                room: Some(*room),
                next_tick,
                speaker: cue.map(|(_, cue)| cue.speaker.clone()),
            },
            RoomWrite {
                room: *room,
                tick: tick.0,
            },
        );
    }
}

fn at_table(book: &LifeBook, scene: &Gathering, room: &ambition_platformer2d_world::rooms::RoomSpec, chair: &FurnitureUse) -> bool {
    book.seats.get(&room.id).and_then(|slots| slots.get(&chair.slot)) == Some(&scene.table)
        && room.props.iter().any(|prop| prop.name == scene.table)
}

fn next_scene(world: &World, name: &str, room: Option<LiveRoomInstance>) -> Result<(RoomWrite, Progress), &'static str> {
    let book = world.get_resource::<LifeBook>().ok_or("No resident schedules.")?;
    let scene = book.gatherings.get(name).ok_or("No such gathering.")?;
    let day = world.get_resource::<DayClock>().map_or(0, |clock| clock.day);
    let tick = world.get_resource::<SimTick>().ok_or("The day has not started.")?.0;
    let ledger = world.get_resource::<LifeLedger>().ok_or("The day has not started.")?;
    if day == 0 || scene.scenes.is_empty() { return Err("No scene is ready.") }
    let mut tables = BTreeMap::<_, BTreeSet<_>>::new();
    if let Some(mut query) = world.try_query::<(Entity, &CharacterForm, &FurnitureUse)>() {
        for (body, form, chair) in query.iter(world) {
            if !scene.members.contains(form.id()) || room.is_some_and(|here| here != chair.room)
                || chair.settled_for().is_none() { continue }
            if ambition_platformer2d_world::rooms::live_room_spec_of(world, body)
                .is_some_and(|place| at_table(book, scene, place, chair)) {
                tables.entry(chair.room).or_default().insert(form.id());
            }
        }
    }
    let Some((room, _)) = tables.into_iter().find(|(_, members)| members.len() >= scene.minimum)
        else { return Err("Too few members are at the table.") };
    let last = ledger.gatherings.runs.get(name).filter(|run| run.progress.day == day);
    let index = last.map_or((day - 1) as usize, |run|
        run.progress.requested.unwrap_or((day - 1) as usize).wrapping_add(1)) % scene.scenes.len();
    Ok((RoomWrite { room, tick }, Progress { day, next_turn: 0, requested: Some(index) }))
}

pub(crate) fn publish_operations(app: &mut App) {
    use ambition_authored_logic::{CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId, ConditionOutcome, ParamKind, ParamSpec, PublishCommand, PublishCondition, WhyNot};
    const TABLE: &[ParamSpec] = &[ParamSpec { name: "gathering", kind: ParamKind::Name, summary: "the name of the gathering" }];
    let condition = ConditionDescriptor {
        id: ConditionId::new("gathering", "can_start"), params: TABLE, summary: "enough members sit together",
    };
    fn check(world: &World, name: &str, room: Option<LiveRoomInstance>) -> ConditionOutcome {
        match next_scene(world, name, room) {
            Ok(_) => ConditionOutcome::Satisfied,
            Err(why) => ConditionOutcome::NotSatisfied(WhyNot::new("gathering.can_start", name, why)),
        }
    }
    app.publish_room_condition(condition, |world, args| check(world, args[0].as_name().unwrap_or_default(), None),
        |world, room, args| check(world, args[0].as_name().unwrap_or_default(), Some(room)));
    app.publish_command(CommandDescriptor {
        id: CommandId::new("gathering", "start"), params: TABLE, summary: "start the next scene at the table",
    }, |world, args, context| {
        let name = args[0].as_name().unwrap_or_default();
        let (at, progress) = match next_scene(world, name, context.room) {
            Ok(result) => result,
            Err(why) => return CommandOutcome::refused(why),
        };
        world.resource_mut::<LifeLedger>().gatherings.write(name, Running {
            progress, room: Some(at.room), next_tick: at.tick, speaker: None,
        }, at);
        CommandOutcome::Done
    });
}
