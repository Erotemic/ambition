//! The overheard talks as the simulation has them: which bodies speak in each
//! live room, which line they are at, and whom each of them looks at.
//!
//! A room has one talk: two players in one tavern hear one line, so the bodies
//! can follow it. A machine shows the line of its own listener
//! ([`super::OverheardView`]).
//!
//! Everything here comes from simulation state: places, forms, story flags and
//! [`RoomTalks`], which rewinds.

use std::collections::{BTreeMap, BTreeSet};

use ambition_conversation::ActiveConversation;
use ambition_persistence::save::AmbitionGameSave;
use ambition_platformer2d::characters::actor::{BodyCombat, BodyHealth, CharacterForm};
use ambition_platformer2d::characters::brain::{Brain, StateMachineCfg};
use ambition_platformer2d::characters::control::{
    claim_control_hold, ControlHold, ControlHolds, DrivingParticipant,
};
use ambition_platformer2d::combat::components::ActorDisposition;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::sprite_sheet::character::Posture;
use ambition_platformer2d::time::{SimStepPeriod, SimTick};
use ambition_platformer2d_actor::body::attention::{AttentionClaims, AttentionSource, Stance};
use ambition_platformer2d_actor::body::{direction::Posed, journey::{Journey, JourneyOutcome}, VoiceHeld};
use ambition_platformer2d_shared_tangle::lifecycle::{take_rewound, LiveRoomInstance, RoomReplay, RoomWrite};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use bevy::prelude::*;

use super::{next_scene, reading_seconds, stands_in_front, Heard, Look, OverheardScene, OverheardScenes};

/// How near a partner stands for two people to look like a pair before anybody
/// hears them (px).
pub(crate) const GROUP_REACH: f32 = 160.0;
/// How fast the lines are spoken: the typing speed that the box begins with.
const LETTERS_PER_SECOND: f32 = 45.0;
/// A walker stands on for this long after the last line.
const PARTING_S: f32 = 1.0;
/// Each listener turns to a new speaker after its own part of this time, so that
/// three heads do not turn as one.
const NOTICES_S: (f32, f32) = (0.15, 0.4);

/// A scene that a room plays.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomTalk {
    pub listener: ambition_characters::control::PlayerSlot,
    /// Its place in [`OverheardScenes`].
    pub scene: usize,
    pub line: usize,
    /// The tick when the line began.
    pub began: u64,
    ends: u64,
    /// The body of each speaker, in the order of the scene.
    pub cast: Vec<SimId>,
}

/// The walkers who still stand after a talk, until a tick.
type Parting = (Vec<SimId>, u64);

#[derive(Clone, Debug, PartialEq)]
enum Undo {
    Playing(Option<RoomTalk>),
    Parting(Option<Parting>),
    Heard(String, Option<u64>),
    Pause(usize, Option<u64>),
}

/// The talk of each live room, and when each scene was last heard to its end.
/// Rollback state.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct RoomTalks {
    playing: BTreeMap<LiveRoomInstance, RoomTalk>,
    parting: BTreeMap<LiveRoomInstance, Parting>,
    heard: Heard,
    pauses: BTreeMap<(LiveRoomInstance, usize), u64>,
    writes: Vec<(RoomWrite, Undo)>,
}

fn put<K: Ord, V>(map: &mut BTreeMap<K, V>, key: K, value: Option<V>) -> Option<V> {
    match value {
        Some(value) => map.insert(key, value),
        None => map.remove(&key),
    }
}

impl RoomTalks {
    pub fn in_room(&self, room: LiveRoomInstance) -> Option<&RoomTalk> {
        self.playing.get(&room)
    }

    /// The talk of each room that has one.
    pub fn playing(&self) -> impl Iterator<Item = (LiveRoomInstance, &RoomTalk)> {
        self.playing.iter().map(|(room, talk)| (*room, talk))
    }

    /// Whether the scene was heard to its end in this session.
    pub fn heard(&self, scene: &str) -> bool {
        self.heard.contains_key(scene)
    }

    pub fn probe(&self) -> u64 {
        ae::snapshot::checksum_bytes(format!("{:?}{:?}{:?}{:?}", self.playing, self.parting, self.heard, self.pauses).as_bytes())
    }

    fn play(&mut self, at: RoomWrite, talk: Option<RoomTalk>) {
        let before = put(&mut self.playing, at.room, talk);
        self.writes.push((at, Undo::Playing(before)));
    }

    fn part(&mut self, at: RoomWrite, parting: Option<Parting>) {
        let before = put(&mut self.parting, at.room, parting);
        self.writes.push((at, Undo::Parting(before)));
    }

    fn paused(&mut self, at: RoomWrite, scene: usize, still: bool, ticks: u64) -> bool {
        let key = (at.room, scene);
        let before = self.pauses.get(&key).copied();
        if still != before.is_some() {
            put(&mut self.pauses, key, still.then_some(at.tick));
            self.writes.push((at, Undo::Pause(scene, before)));
        }
        still && before.is_some_and(|start| at.tick.saturating_sub(start) >= ticks)
    }

    fn was_heard(&mut self, at: RoomWrite, scene: &str) {
        let before = self.heard.insert(scene.to_owned(), at.tick);
        self.writes.push((at, Undo::Heard(scene.to_owned(), before)));
    }
}

/// `room` rewinds to `saved_at`: take back what it wrote after that.
pub(super) fn retract(world: &mut World, room: LiveRoomInstance, saved_at: u64) {
    let Some(mut talks) = world.get_resource_mut::<RoomTalks>() else { return };
    let talks = &mut *talks;
    for (at, undo) in take_rewound(&mut talks.writes, room, saved_at, |(at, _)| *at) {
        match undo {
            Undo::Playing(before) => drop(put(&mut talks.playing, at.room, before)),
            Undo::Parting(before) => drop(put(&mut talks.parting, at.room, before)),
            Undo::Pause(scene, before) => drop(put(&mut talks.pauses, (room, scene), before)),
            Undo::Heard(scene, before) => drop(put(&mut talks.heard, scene, before)),
        }
    }
}

/// A body in a room, as a talk sees it.
struct Person {
    body: Entity,
    id: SimId,
    form: String,
    pos: ae::Vec2,
    posture: Posture,
    /// It can talk: it lives, it is at peace, and no other scene has it.
    free: bool,
    hurt: bool,
}

impl Person {
    /// `name` is a character, or `@` and the name of a placement.
    fn is(&self, name: &str) -> bool {
        match name.strip_prefix('@') {
            Some(placement) => self.id == SimId::placement(placement),
            None => self.form == name,
        }
    }
}

/// The body that each speaker of `scene` is, or `None` when one is not here.
///
/// A character with more than one body here is the one nearest to the other
/// speakers, wherever a player stands.
fn cast_of(scene: &OverheardScene, people: &[Person]) -> Option<Vec<usize>> {
    let choices = |speaker: &String, not: &[Option<usize>]| -> Vec<usize> {
        (0..people.len()).filter(|at| {
            let person = &people[*at];
            person.is(speaker) && !not.contains(&Some(*at)) && person.free
                && (person.posture != Posture::Asleep || scene.posture(speaker) == Some(Posture::Asleep))
        }).collect()
    };
    let by_name: Vec<Option<usize>> = scene.speakers.iter()
        .map(|speaker| speaker.starts_with('@').then(|| choices(speaker, &[]).first().copied()).flatten()).collect();
    let choices: Vec<Vec<usize>> = scene.speakers.iter().zip(&by_name)
        .map(|(speaker, named)| named.map_or_else(|| choices(speaker, &by_name), |named| vec![named])).collect();
    let known: Vec<usize> = choices.iter().filter(|choices| choices.len() == 1).map(|choices| choices[0]).collect();
    choices.iter().map(|choices| {
        let far = |at: usize| known.iter().filter(|other| **other != at)
            .map(|other| people[*other].pos.distance(people[at].pos)).fold(f32::INFINITY, f32::min);
        choices.iter().copied().min_by(|a, b| far(*a).total_cmp(&far(*b)).then_with(|| people[*a].id.cmp(&people[*b].id)))
    }).collect()
}

/// A scene that could play here.
struct Possible {
    cast: Vec<usize>,
    /// Its people call to each other from any distance.
    far: bool,
    /// It names somebody who is here only at times.
    visitor: bool,
}

/// Whom each person of a room attends to while nobody is heard: the nearest of
/// those they have a talk with. Two scenes that share a body are one group. The
/// scene of a visitor goes first for the people it names.
fn partners(people: &[Person], scenes: &[Possible]) -> BTreeMap<usize, usize> {
    let mut group: Vec<usize> = (0..people.len()).collect();
    for scene in scenes {
        let joined: BTreeSet<usize> = scene.cast.iter().map(|at| group[*at]).collect();
        let Some(to) = joined.first().copied() else { continue };
        for member in group.iter_mut().filter(|member| joined.contains(member)) {
            *member = to;
        }
    }
    let nearest = |me: usize, among: BTreeSet<usize>| {
        among.into_iter().filter(|other| *other != me)
            .map(|other| (other, people[me].pos.distance(people[other].pos)))
            .filter(|(other, far)| *far <= GROUP_REACH
                || scenes.iter().any(|scene| scene.far && scene.cast.contains(&me) && scene.cast.contains(other)))
            .min_by(|a, b| a.1.total_cmp(&b.1).then_with(|| people[a.0].id.cmp(&people[b.0].id)))
            .map(|(other, _)| other)
    };
    let named: BTreeSet<usize> = scenes.iter().flat_map(|scene| scene.cast.iter().copied()).collect();
    named.iter().filter_map(|me| {
        let visitors = scenes.iter().filter(|scene| scene.visitor && scene.cast.contains(me))
            .flat_map(|scene| scene.cast.iter().copied()).collect();
        let partner = nearest(*me, visitors)
            .or_else(|| nearest(*me, named.iter().copied().filter(|other| group[*other] == group[*me]).collect()))?;
        Some((*me, partner))
    }).collect()
}

/// Whom `me` looks at during a line: a listener looks at the speaker once it
/// noticed the change, and the speaker at the one it answers.
fn looks_at(me: usize, speaker: usize, before: Option<usize>, next: Option<usize>, noticed: bool) -> Option<usize> {
    if me == speaker {
        before.or(next)
    } else if noticed {
        Some(speaker)
    } else {
        before.filter(|before| *before != me)
    }
}

/// How long after the first word of a line this body turns to its speaker.
fn notices_after(id: &SimId, period: f32) -> u64 {
    let part = (ae::snapshot::checksum_bytes(id.as_str().as_bytes()) % 1000) as f32 / 1000.0;
    ((NOTICES_S.0 + part * (NOTICES_S.1 - NOTICES_S.0)) / period) as u64
}

/// How long a line lasts, in ticks. The box types it at the player's own speed
/// inside that time.
fn line_ticks(scene: &OverheardScene, line: usize, period: f32) -> u64 {
    let words = &scene.lines[line].1;
    let seconds = words.chars().count() as f32 / LETTERS_PER_SECOND + reading_seconds(words) / scene.pace;
    (seconds / period).ceil() as u64
}

/// What a talk asks of a body.
type TalkBody<'a> = (
    Entity,
    &'a CharacterForm,
    &'a ae::BodyKinematics,
    &'a SimId,
    (Option<&'a BodyHealth>, Option<&'a BodyCombat>, Option<&'a ActorDisposition>),
    (Option<&'a Stance>, Option<&'a Posed>),
    Has<DrivingParticipant>,
    Option<&'a ControlHolds>,
);

/// Whether a body is on a journey, and whether it walks a round of its own.
type Walker<'a> = (Option<&'a Journey>, Option<&'a Brain>, Option<&'a ae::BodyGroundState>);

/// What the story lets be told, and by whom. Derived from the save and the
/// scenes, and made again when either changes.
#[derive(Default)]
pub(super) struct Told {
    made: bool,
    /// For each scene.
    scenes: Vec<bool>,
    characters: BTreeSet<String>,
    placed: BTreeSet<SimId>,
}

impl Told {
    fn of(scenes: &[OverheardScene], save: Option<&AmbitionGameSave>) -> Self {
        let flag = |id: &String| save.is_some_and(|save| save.data().flag(id));
        let told: Vec<bool> = scenes.iter()
            .map(|scene| !scene.lines.is_empty() && scene.requires.iter().all(flag) && !scene.unless.iter().any(flag))
            .collect();
        let speakers = || scenes.iter().zip(&told).filter(|(_, told)| **told).flat_map(|(scene, _)| &scene.speakers);
        Self {
            made: true,
            characters: speakers().cloned().collect(),
            placed: speakers().filter_map(|speaker| speaker.strip_prefix('@')).map(SimId::placement).collect(),
            scenes: told,
        }
    }
}

/// Give the speaker the same jump input as a controller. Do not spend an air jump.
pub(super) fn jump_on_cue(
    tick: Res<SimTick>,
    scenes: Res<OverheardScenes>,
    talks: Res<RoomTalks>,
    replay: Option<Res<RoomReplay>>,
    mut bodies: Query<(&SimId, &ae::BodyGroundState, &mut ambition_platformer2d::characters::control::ActorControl), Without<DrivingParticipant>>,
) {
    for (room, talk) in talks.playing() {
        let scene = &scenes.0[talk.scene];
        if talk.began != tick.0 || !scene.road.as_ref().is_some_and(|r| r.jump && (talk.line == 0 || r.one_line))
            || replay.as_ref().is_some_and(|r| !r.allows(Some(room))) { continue; }
        let speaker = scene.speakers.iter().position(|name| name == &scene.lines[talk.line].0)
            .and_then(|index| talk.cast.get(index));
        if let Some((_, ground, mut control)) = bodies.iter_mut().find(|(id, ..)| Some(*id) == speaker) {
            if ground.on_ground {
                control.0.set_jump_pressed(true);
                control.0.set_jump_held(true);
            }
        }
    }
}

/// Play the talk of each live room, line by line, and say whom each body of it
/// attends to.
///
/// A scene begins while a player who is free is within earshot of its whole cast.
/// It stops when each of them has walked away, and when a hit, a threat or a
/// conversation takes one of its bodies.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn conduct_room_talks(
    mut commands: Commands,
    (tick, period): (Res<SimTick>, Option<Res<SimStepPeriod>>),
    (save, scenes): (Option<Res<AmbitionGameSave>>, Res<OverheardScenes>),
    (rooms, replay): (Option<LiveRoomSpecs>, Option<Res<RoomReplay>>),
    conversation: Option<Res<ActiveConversation>>,
    ledger: Option<Res<ambition_platformer2d::lives::life::LifeLedger>>,
    (fighting, bosses, loose): (
        Query<(), With<ambition_platformer2d_actor::body::direction::Fighting>>,
        Query<(Entity, &ambition_boss_encounter::BossConfig, &ambition_boss_encounter::BossEncounter, &ambition_platformer2d::characters::actor::BodyHealth)>,
        Query<(Entity, &ambition_held_items::LooseProp)>,
    ),
    bodies: Query<TalkBody>,
    (walkers, drivers): (Query<Walker>, Query<&DrivingParticipant>),
    mut talks: ResMut<RoomTalks>,
    mut claims: ResMut<AttentionClaims>,
    mut voices: Query<&mut VoiceHeld>,
    // The scenes whose lying speaker was reported.
    mut noted: Local<BTreeSet<(usize, String)>>,
    mut told: Local<Told>,
) {
    let Some(rooms) = rooms else { return };
    let now = tick.0;
    let period = period.map_or(1.0 / 60.0, |period| period.0);
    let ticks = |seconds: f32| (seconds / period) as u64;
    let runs = |room: Option<LiveRoomInstance>| replay.as_deref().is_none_or(|replay| replay.allows(room));
    if talks.writes.iter().any(|(at, _)| at.beyond_the_horizon(now)) {
        talks.writes.retain(|(at, _)| !at.beyond_the_horizon(now));
    }
    if !told.made || scenes.is_changed() || save.as_ref().is_some_and(|save| save.is_changed()) {
        *told = Told::of(&scenes.0, save.as_deref());
    }
    let Told { scenes: told, characters, placed, .. } = &*told;

    // The people of each room who have something to say, and the players who hear.
    let mut in_rooms: BTreeMap<LiveRoomInstance, (Vec<Person>, Vec<(Entity, &SimId, ae::Vec2)>)> = BTreeMap::new();
    let mut still = BTreeSet::new();
    for (body, form, kin, id, (health, combat, disposition), (stance, posed), driven, holds) in &bodies {
        if !driven && !characters.contains(form.id()) && !placed.contains(id) {
            continue;
        }
        let Some(room) = rooms.live().of(body).filter(|room| runs(Some(*room))) else { continue };
        let (people, listeners) = in_rooms.entry(room).or_default();
        let taken = conversation.as_deref().is_some_and(|conversation| conversation.holds(body))
            || holds.is_some_and(|holds| holds.holds(ControlHold::Cutscene));
        if driven {
            if !taken {
                if kin.vel.length_squared() < 1.0 { still.insert((room, listeners.len())); }
                listeners.push((body, id, kin.pos));
            }
            continue;
        }
        people.push(Person {
            body, id: id.clone(), form: form.id().to_owned(), pos: kin.pos,
            posture: Stance::of(stance, posed).posture,
            hurt: health.is_some_and(|h| h.current() <= h.max() / 2),
            free: !taken && health.is_none_or(|health| health.alive())
                && !combat.is_some_and(|combat| combat.is_knocked() || combat.recently_struck())
                && !disposition.is_some_and(|disposition| disposition.is_hostile()),
        });
    }
    let stale: Vec<_> = talks.pauses.keys().copied().filter(|(room, _)| runs(Some(*room)) && !in_rooms.contains_key(room)).collect();
    for (room, index) in stale {
        talks.paused(RoomWrite { room, tick: now }, index, false, 0);
    }
    let empty: BTreeSet<LiveRoomInstance> = talks.playing.keys().chain(talks.parting.keys()).copied()
        .filter(|room| !in_rooms.contains_key(room) && runs(Some(*room))).collect();
    for room in empty {
        let at = RoomWrite { room, tick: now };
        if talks.playing.contains_key(&room) {
            talks.play(at, None);
        }
        if talks.parting.contains_key(&room) {
            talks.part(at, None);
        }
    }

    // The bodies that a talk keeps where they stand.
    let mut stand: BTreeSet<Entity> = BTreeSet::new();
    for (room, (mut people, listeners)) in in_rooms {
        people.sort_by(|a, b| a.id.cmp(&b.id));
        let at = RoomWrite { room, tick: now };
        let spec = rooms.definition_in(room).map(|definition| definition.spec());
        let gallery = spec.is_some_and(|spec| spec.metadata.gallery);
        let casts: Vec<Option<Vec<usize>>> = scenes.0.iter().zip(told).enumerate()
            .map(|(index, (scene, told))| {
                if !told { return None; }
                if let Some(road) = &scene.road {
                    if spec?.id != road.room { return None; }
                    let ledger = ledger.as_deref()?;
                    let trip = ledger.trip(&road.trip);
                    if let Some(call) = &road.battle {
                        use ambition_boss_encounter::BossEncounterPhase::{Death, Dormant};
                        let ready = trip.is_some() && bosses.iter().any(|(entity, config, boss, health)| {
                            config.id == call.boss && rooms.live().of(entity) == Some(room)
                                && !matches!(boss.encounter_phase(), Dormant | Death)
                                && health.alive()
                                && (call.at_floor_s.is_none() || health.current() == boss.health_floor)
                                && call.health.is_none_or(|(low, high)| (low..=high).contains(&health.current()))
                        }) && (call.min_hung == 0 || loose.iter()
                            .filter(|(entity, prop)| prop.hung && rooms.live().of(*entity) == Some(room))
                            .take(call.min_hung).count() == call.min_hung);
                        if let Some(window) = call.at_floor_s {
                            let expired = talks.paused(at, index, ready, ticks(window));
                            if !ready || expired { return None; }
                        } else if call.delay_s > 0.0 {
                            if !talks.paused(at, index, ready, ticks(call.delay_s)) { return None; }
                        } else if !ready { return None; }
                    }
                    if road.wait_s > 0.0 {
                        let waits = trip.is_some() && listeners.iter().enumerate().any(|(i, (_, _, pos))|
                            still.contains(&(room, i)) && (road.span.0..=road.span.1).contains(&pos.x));
                        if !talks.paused(at, index, waits, ticks(road.wait_s)) { return None; }
                    }
                    let (start, returning) = trip?;
                    if returning != road.returning
                        || road.guest.is_some_and(|guest| guest != ledger.trip_has_a_guest(&road.trip))
                        || road.after.as_ref().is_some_and(|id| talks.heard.get(id).is_none_or(|tick| *tick < start))
                        || (road.hurt && !people.iter().any(|p| p.hurt && ledger.trip_member(&road.trip, &p.id)))
                        || !listeners.iter().any(|(_, _, at)| (road.span.0..=road.span.1).contains(&at.x))
                        || road.boss.as_ref().is_some_and(|(id, cleared)| save.as_ref().is_some_and(|s| s.data().boss_is_cleared(id)) != *cleared)
                    { return None; }
                }
                let cast = cast_of(scene, &people)?;
                if let Some(road) = scene.road.as_ref().filter(|road| road.jump) {
                    let first = people.get(*cast.first()?)?;
                    if !(road.span.0..=road.span.1).contains(&first.pos.x) { return None; }
                }
                (!scene.walks_on || scene.road.as_ref().is_some_and(|road| road.battle.is_some())
                    || !cast.iter().any(|at| fighting.contains(people[*at].body))).then_some(cast)
            }).collect();
        let find = |id: &SimId| people.iter().position(|person| person.id == *id);
        let addressed = |scene: &OverheardScene, line: usize, cast: &[SimId]| {
            let speaker = scene.speakers.iter().position(|name| name == &scene.lines[line].0)?;
            let origin = people[find(cast.get(speaker)?)?].pos;
            listeners.iter().filter_map(|(body, _, pos)| {
                Some((pos.distance(origin), drivers.get(*body).ok()?.0))
            }).min_by(|a,b| a.0.total_cmp(&b.0).then(a.1.0.cmp(&b.1.0))).map(|(_, slot)| slot)
        };
        // One listener hears the whole cast.
        let heard_by_one = |cast: &[usize], reach: f32| {
            listeners.iter().any(|(_, _, me)| cast.iter().all(|at| people[*at].pos.distance(*me) <= reach))
        };

        if let Some(mut talk) = talks.playing.get(&room).cloned() {
            let scene = &scenes.0[talk.scene];
            let cast: Option<Vec<usize>> = talk.cast.iter().map(|id| find(id).filter(|at| people[*at].free)).collect();
            let goes_on = told[talk.scene] && cast.is_some_and(|cast| heard_by_one(&cast, scene.earshot * 1.5)
                && (!scene.walks_on || scene.road.as_ref().is_some_and(|road| road.battle.is_some())
                    || !cast.iter().any(|at| fighting.contains(people[*at].body))));
            let last = talk.line + 1 >= scene.lines.len() || scene.road.as_ref().is_some_and(|road| road.one_line);
            if goes_on && now >= talk.ends && !last {
                talk.line += 1;
                talk.listener = addressed(scene, talk.line, &talk.cast).unwrap_or(ambition_characters::control::PlayerSlot::PRIMARY);
                talk.began = now;
                talk.ends = now + line_ticks(scene, talk.line, period);
                talks.play(at, Some(talk));
            } else if !goes_on || now >= talk.ends {
                talks.play(at, None);
                if !scene.walks_on { talks.part(at, Some((talk.cast, now + ticks(PARTING_S)))); }
                if goes_on {
                    talks.was_heard(at, &scene.id);
                }
            }
        } else {
            let on_the_way = |at: &usize| walkers.get(people[*at].body)
                .is_ok_and(|(journey, ..)| journey.is_some_and(|journey| journey.outcome == JourneyOutcome::Pending));
            // Count the time of the last line as part of the gap between calls.
            let recent_call = scenes.0.iter().any(|scene| {
                scene.road.as_ref().is_some_and(|road| road.battle.is_some() && spec.is_some_and(|s| road.room == s.id))
                    && talks.heard.get(&scene.id).is_some_and(|end| {
                        now.saturating_sub(*end) + line_ticks(scene, 0, period) < ticks(6.0)
                    })
            });
            let next = next_scene(&scenes.0, &talks.heard, ledger.as_deref(), now, ticks, |index| {
                if recent_call && scenes.0[index].road.as_ref().is_some_and(|road| road.battle.is_some() || road.boss.is_some()) {
                    return false;
                }
                casts[index].as_ref().is_some_and(|cast| {
                    heard_by_one(cast, scenes.0[index].earshot)
                        && (scenes.0[index].walks_on || !cast.iter().any(on_the_way))
                        && (!gallery || cast.iter().any(|at| listeners.iter().any(|(_, _, me)| stands_in_front(*me, people[*at].pos))))
                })
            });
            if let Some((index, cast)) = next.and_then(|index| Some((index, casts[index].as_ref()?))) {
                let scene = &scenes.0[index];
                let ids: Vec<_> = cast.iter().map(|at| people[*at].id.clone()).collect();
                let line = scene.road.as_ref().filter(|road| road.one_line)
                    .and_then(|road| ledger.as_deref()?.trip(&road.trip))
                    .map_or(0, |(start, _)| {
                        let seed = start ^ ae::snapshot::checksum_bytes(scene.id.as_bytes());
                        (ae::navigation::mix(seed) % scene.lines.len() as u64) as usize
                    });
                talks.play(at, Some(RoomTalk {
                    listener: addressed(scene, line, &ids).unwrap_or(ambition_characters::control::PlayerSlot::PRIMARY),
                    scene: index, line, began: now, ends: now + line_ticks(scene, line, period),
                    cast: ids,
                }));
                for (speaker, member) in scene.speakers.iter().zip(cast) {
                    if people[*member].posture == Posture::Lying && scene.posture(speaker) != Some(Posture::Lying)
                        && noted.insert((index, speaker.clone()))
                    {
                        warn!("overheard scene `{}`: `{speaker}` lies down and talks in `{}`: state `posture: Lying` in its `stage`, or wake the person",
                            scene.id, spec.map_or("?", |spec| spec.id.as_str()));
                    }
                }
            }
        }

        let talk = talks.playing.get(&room);
        let cast: BTreeSet<usize> = talk.iter().flat_map(|talk| &talk.cast).filter_map(find).collect();
        let parting = talks.parting.get(&room).filter(|(_, until)| *until > now);
        stand.extend(cast.iter().copied().filter(|_| talk.is_none_or(|t| !scenes.0[t.scene].walks_on))
            .chain(parting.iter().flat_map(|(cast, _)| cast).filter_map(find))
            .filter(|at| people[*at].free).map(|at| people[at].body));
        for member in &cast {
            match voices.get_mut(people[*member].body) {
                Ok(mut voice) => {
                    let through = voice.0.unwrap_or(0).max(now);
                    voice.set_if_neq(VoiceHeld(Some(through)));
                }
                Err(_) => {
                    commands.entity(people[*member].body).insert(VoiceHeld(Some(now)));
                }
            }
        }
        // The exhibits of a gallery look out from their shelf.
        if gallery {
            continue;
        }
        let visits = |at: &usize| spec.is_some_and(|spec| spec.placements.iter()
            .any(|record| record.present_when.is_some() && SimId::placement(record.id.as_str()) == people[*at].id));
        let possible: Vec<Possible> = casts.iter().zip(&scenes.0).filter_map(|(cast, scene)| {
            let cast = cast.clone()?;
            Some(Possible { far: scene.far, visitor: cast.iter().any(visits), cast })
        }).collect();
        let mut looks = partners(&people, &possible);
        if let Some(talk) = talk {
            let scene = &scenes.0[talk.scene];
            let who = |line: &(String, String)| scene.speakers.iter().position(|name| *name == line.0).and_then(|place| find(&talk.cast[place]));
            if let Some(speaker) = who(&scene.lines[talk.line]) {
                let other = |body: &usize| *body != speaker;
                let (before, next) = if scene.road.as_ref().is_some_and(|road| road.one_line) {
                    (None, None)
                } else {
                    (scene.lines[..talk.line].iter().rev().filter_map(who).find(other),
                     scene.lines[talk.line + 1..].iter().filter_map(who).find(other))
                };
                // The others of the group listen too, when they stand by the talk.
                let by_the_talk = |me: &usize| cast.contains(me)
                    || cast.iter().any(|member| people[*member].pos.distance(people[*me].pos) <= GROUP_REACH);
                let group: BTreeSet<usize> = looks.keys().copied().chain(cast.iter().copied()).filter(by_the_talk).collect();
                for me in group {
                    let noticed = now >= talk.began + notices_after(&people[me].id, period);
                    if let Some(at) = looks_at(me, speaker, before, next, noticed) {
                        looks.insert(me, at);
                    }
                }
                if let Some(target) = scene.to.get(&talk.line) {
                    let from = &people[speaker];
                    if target == "player" {
                        if let Some((body, _, pos)) = listeners.iter().min_by(|a,b|
                            a.2.distance(from.pos).total_cmp(&b.2.distance(from.pos)).then(a.1.cmp(&b.1)))
                        {
                            looks.remove(&speaker);
                            claims.claim(from.body, *body, *pos, AttentionSource::Overheard);
                        }
                    } else if let Some(other) = scene.speakers.iter().position(|name| name == target)
                        .and_then(|place| find(&talk.cast[place]))
                    {
                        looks.insert(speaker, other);
                    }
                }
            }
        }
        for (me, partner) in looks {
            let (person, partner) = (&people[me], &people[partner]);
            let staged = talk.map(|talk| talk.scene).into_iter()
                .chain(casts.iter().enumerate().filter(|(_, cast)| cast.as_ref().is_some_and(|cast| cast.contains(&me))).map(|(scene, _)| scene))
                .find_map(|scene| scenes.0[scene].stage.iter().find(|(name, _)| person.is(name))?.1.look.as_ref());
            let at = match staged {
                None => partner.pos,
                Some(Look::Away) => person.pos * 2.0 - partner.pos,
                Some(Look::Left) => person.pos - ae::Vec2::X * GROUP_REACH,
                Some(Look::Right) => person.pos + ae::Vec2::X * GROUP_REACH,
                Some(Look::At(name)) => people.iter().find(|other| other.is(name)).map_or(partner.pos, |other| other.pos),
            };
            claims.claim(person.body, partner.body, at, AttentionSource::Overheard);
        }
    }

    // A body that walks its round stands still for the talk.
    for (body, .., holds) in &bodies {
        let held = holds.is_some_and(|holds| holds.holds(ControlHold::Talk));
        let stands = stand.contains(&body) && (held || walkers.get(body).is_ok_and(|(_, brain, ground)| {
            matches!(brain, Some(Brain::StateMachine(StateMachineCfg::Patrol { .. } | StateMachineCfg::Roam { .. })))
                && ground.is_some_and(|ground| ground.on_ground)
        }));
        if stands == held || !runs(rooms.live().of(body)) {
            continue;
        }
        if stands {
            claim_control_hold(&mut commands, body, ControlHold::Talk);
        } else {
            commands.queue(move |world: &mut World| {
                let Some(mut holds) = world.get_mut::<ControlHolds>(body) else { return };
                holds.release(ControlHold::Talk);
                if holds.is_empty() {
                    world.entity_mut(body).remove::<ControlHolds>();
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(world: &mut World, id: &str, form: &str, x: f32) -> Person {
        Person {
            body: world.spawn_empty().id(), id: SimId::placement(id), form: form.into(), pos: ae::Vec2::new(x, 0.0),
            posture: Posture::Standing, free: true, hurt: false,
        }
    }

    fn scene(speakers: &[&str]) -> OverheardScene {
        ron::from_str(&format!("(id: \"s\", speakers: {speakers:?}, lines: [])")).expect("a scene")
    }

    fn possible(cast: &[usize]) -> Possible {
        Possible { cast: cast.to_vec(), far: false, visitor: false }
    }

    /// The tavern: two scenes that share a body are one group of four, and pairs
    /// form in it by themselves. Nobody attends to one out of reach.
    #[test]
    fn a_group_makes_its_own_pairs() {
        let mut world = World::new();
        let people: Vec<Person> = [("a", 250.0), ("b", 400.0), ("c", 520.0), ("d", 610.0), ("e", 900.0)]
            .iter().map(|(id, x)| person(&mut world, id, id, *x)).collect();
        let looks = partners(&people, &[possible(&[3, 0, 1]), possible(&[3, 1, 2]), possible(&[3, 4])]);
        assert_eq!(looks, BTreeMap::from([(0, 1), (1, 2), (2, 3), (3, 2)]));
        let mut calls = possible(&[3, 4]);
        calls.far = true;
        assert_eq!(partners(&people, &[calls]), BTreeMap::from([(3, 4), (4, 3)]), "they call across the room");
    }

    /// The talk of a visitor turns the people that it names, though another
    /// partner is nearer.
    #[test]
    fn a_visitor_goes_first() {
        let mut world = World::new();
        let people: Vec<Person> = [("clause", 0.0), ("sub", 88.0), ("vance", 172.0)]
            .iter().map(|(id, x)| person(&mut world, id, id, *x)).collect();
        assert_eq!(partners(&people, &[possible(&[1, 2]), possible(&[0, 1])])[&1], 2);
        let visit = Possible { visitor: true, ..possible(&[0, 1]) };
        assert_eq!(partners(&people, &[possible(&[1, 2]), visit]), BTreeMap::from([(0, 1), (1, 0), (2, 1)]));
    }

    /// Of two bodies of one character, the one nearest to the other speakers has
    /// the line. A scene can name each of them.
    #[test]
    fn a_line_belongs_to_one_body() {
        let mut world = World::new();
        let mut people = vec![
            person(&mut world, "far", "voss", 250.0), person(&mut world, "near", "voss", 400.0), person(&mut world, "elara", "elara", 610.0),
        ];
        assert_eq!(cast_of(&scene(&["elara", "voss"]), &people), Some(vec![2, 1]));
        assert_eq!(cast_of(&scene(&["elara", "voss", "@near"]), &people), Some(vec![2, 0, 1]));
        assert_eq!(cast_of(&scene(&["elara", "clause"]), &people), None);
        // Nobody talks to a sleeper, unless the scene says that it speaks asleep.
        people[2].posture = Posture::Asleep;
        assert_eq!(cast_of(&scene(&["elara", "voss"]), &people), None);
        let mut asleep = scene(&["elara", "voss"]);
        asleep.stage = ron::from_str("{\"elara\": (posture: Asleep)}").expect("a stage");
        assert_eq!(cast_of(&asleep, &people), Some(vec![2, 1]));
    }

    /// Three people who talk form no ring that turns by itself: each one looks at
    /// the speaker, who looks at the one it answers.
    #[test]
    fn heads_turn_to_who_speaks() {
        assert_eq!(looks_at(0, 0, Some(2), Some(1), false), Some(2), "it answers the last one");
        assert_eq!(looks_at(0, 0, None, Some(1), true), Some(1), "or speaks to the next one");
        assert_eq!(looks_at(1, 0, Some(2), None, false), Some(2), "it still looks at the last one");
        assert_eq!(looks_at(1, 0, Some(2), None, true), Some(0));
        assert_eq!(looks_at(2, 0, Some(2), None, false), None, "the last one keeps its partner until it notices");
    }

    /// A room that rewinds alone takes back its lines, and no other room's.
    #[test]
    fn a_rewound_room_takes_back_its_lines() {
        let mut world = World::new();
        let (a, b) = (LiveRoomInstance::from_ordinal(1), LiveRoomInstance::from_ordinal(2));
        let talk = |line| RoomTalk { listener: ambition_characters::control::PlayerSlot::PRIMARY, scene: 0, line, began: 0, ends: 10, cast: Vec::new() };
        let mut talks = RoomTalks::default();
        talks.play(RoomWrite { room: a, tick: 5 }, Some(talk(0)));
        talks.play(RoomWrite { room: b, tick: 6 }, Some(talk(3)));
        let saved = talks.clone();
        talks.play(RoomWrite { room: a, tick: 9 }, Some(talk(1)));
        talks.play(RoomWrite { room: a, tick: 12 }, None);
        talks.was_heard(RoomWrite { room: a, tick: 12 }, "s");
        world.insert_resource(talks);
        retract(&mut world, a, 8);
        assert_eq!(*world.resource::<RoomTalks>(), saved);
    }
}
