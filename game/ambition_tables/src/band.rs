//! A band's song that players join, as simulation state.
//!
//! A player sits in by using an instrument on a stage
//! (`performance::SittingIn`: the engine seats the body, and the musician
//! gives the part up). This module gives the body its claim and plays the
//! song. One song plays on a stage at a time: a later player joins it at the
//! next bar, on any instrument, also one that another player has. Each player
//! has its own run (streak, score) of its instrument's chart, on the one song
//! clock. When a player leaves, the song goes on for the others.
//!
//! The song clock is a count of ticks, so a hit is judged the same on each
//! peer. The sound follows it; the picture and the sound decide nothing.

use std::collections::BTreeMap;
use std::sync::Arc;

use ambition_platformer2d::lives::performance::{SitInSlots, SittingIn};
use ambition_platformer2d::characters::control::DrivingParticipant;
use ambition_platformer2d::engine_core::snapshot::{checksum_bytes, put_str, put_u64};
use ambition_platformer2d::engine_core::ActivityPress;
use ambition_platformer2d::platformer::lifecycle::{LiveRoomInstance, LiveRooms};
use ambition_platformer2d::platformer::sim_id::SimId;
use ambition_platformer2d::world::rooms::LiveRoomSpecs;
use bevy::prelude::*;
use bevy_note_highway_core::{Chart, Level, Run, RunEvent};
use serde::Deserialize;

pub use bevy_note_highway_core as rules;

use crate::claim::{AtActivity, Seated};
use crate::ending::Endings;

const TICKS: f64 = 60.0;
/// Seconds before the song's first note, for the track to come in.
pub const LEAD_IN: f64 = 2.4;
/// A player who joins has this long, at the least, before the bar it joins at.
const JOIN_LEAD: f64 = 1.5;
/// Ticks that the players see their result before they get up.
const CURTAIN: u32 = 60 * 5;
/// How many of a run's events are kept for the picture.
const KEPT: usize = 24;
/// The limit of a player's timing setting, in milliseconds.
const TIMING_LIMIT: i32 = 300;

#[derive(Clone, Debug, Deserialize)]
pub struct BandDef {
    pub id: String,
    pub name: String,
    pub room: String,
    pub song: String,
    pub section: String,
    pub parts: BTreeMap<String, String>,
}

/// Every stage, and the chart of each part at each level.
#[derive(Resource, Clone)]
pub struct Bands {
    pub defs: Vec<BandDef>,
    charts: BTreeMap<(String, String), Vec<Arc<Chart>>>,
}

fn chart_text(song: &str, layer: &str) -> Option<&'static str> {
    Some(match (song, layer) {
        ("shoulders_at_rest", "tune") => include_str!("../assets/charts/shoulders_at_rest.tune.chart.ron"),
        ("shoulders_at_rest", "groove") => include_str!("../assets/charts/shoulders_at_rest.groove.chart.ron"),
        ("shoulders_at_rest", "comp") => include_str!("../assets/charts/shoulders_at_rest.comp.chart.ron"),
        ("shoulders_at_rest", "bass") => include_str!("../assets/charts/shoulders_at_rest.bass.chart.ron"),
        ("shoulders_at_rest", "triangle") => include_str!("../assets/charts/shoulders_at_rest.triangle.chart.ron"),
        ("flat_since_spring", "piano") => include_str!("../assets/charts/flat_since_spring.piano.chart.ron"),
        ("flat_since_spring", "bass") => include_str!("../assets/charts/flat_since_spring.bass.chart.ron"),
        ("flat_since_spring", "drums") => include_str!("../assets/charts/flat_since_spring.drums.chart.ron"),
        _ => return None,
    })
}

impl Bands {
    pub fn load() -> Self {
        let defs: Vec<BandDef> = ron::from_str(include_str!("../assets/data/bands.ron")).expect("bands.ron parses");
        let mut charts = BTreeMap::new();
        for def in &defs {
            for layer in def.parts.values() {
                let text = chart_text(&def.song, layer).unwrap_or_else(|| panic!("{} has no chart for {layer}", def.song));
                let chart: Chart = ron::from_str(text).unwrap_or_else(|error| panic!("the {layer} chart of {}: {error}", def.song));
                chart.validate().unwrap_or_else(|error| panic!("the {layer} chart of {}: {error}", def.song));
                charts.insert((def.song.clone(), layer.clone()), Level::ALL.map(|level| Arc::new(chart.at_level(level))).to_vec());
            }
        }
        Self { defs, charts }
    }

    /// The instruments that a player can take.
    pub(crate) fn slots(&self) -> SitInSlots {
        SitInSlots(self.defs.iter().flat_map(|def| def.parts.keys().cloned()).collect())
    }

    pub fn get(&self, id: &str) -> Option<&BandDef> {
        self.defs.iter().find(|def| def.id == id)
    }

    fn chart(&self, def: &BandDef, slot: &str, level: Level) -> Option<Arc<Chart>> {
        let layer = def.parts.get(slot)?;
        let place = Level::ALL.iter().position(|each| *each == level)?;
        self.charts.get(&(def.song.clone(), layer.clone()))?.get(place).cloned()
    }
}

/// The activity a stage's song is, for a claim and for a story.
pub fn activity(band: &str) -> String {
    format!("song.{band}")
}

/// What a player at an instrument asks: the verbs of its `ActivityPress`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    /// The lanes that are down now (bit `i` is lane `i`). A lane that was up
    /// is a press.
    Hands(u8),
    /// Use the star meter; the lanes as they are.
    Star,
    /// How this player plays, before its first note: the level, and the
    /// milliseconds between the game's sound and the player's ear.
    Setup { level: Level, timing: i32 },
}

impl Ask {
    pub fn press(self) -> ActivityPress {
        match self {
            Ask::Hands(down) => ActivityPress::new(1, u32::from(down)),
            Ask::Star => ActivityPress::new(2, 0),
            Ask::Setup { level, timing } => {
                let level = Level::ALL.iter().position(|each| *each == level).unwrap_or(0) as u32;
                ActivityPress::new(3, level | ((timing.clamp(-TIMING_LIMIT, TIMING_LIMIT) + TIMING_LIMIT) as u32) << 2)
            }
        }
    }

    pub fn of(press: ActivityPress) -> Option<Self> {
        Some(match press.verb()? {
            1 => Ask::Hands(press.amount() as u8),
            2 => Ask::Star,
            3 => Ask::Setup {
                level: *Level::ALL.get((press.amount() & 3) as usize)?,
                timing: ((press.amount() >> 2) as i32 - TIMING_LIMIT).clamp(-TIMING_LIMIT, TIMING_LIMIT),
            },
            _ => return None,
        })
    }
}

/// One player's part in the song.
#[derive(Clone)]
pub struct BandPlayer {
    body: SimId,
    pub seat: u8,
    /// The instrument.
    pub slot: String,
    pub run: Run,
    pub level: Level,
    /// The song time at which this player comes in.
    pub from: f64,
    /// The lanes that are down.
    pub down: u8,
    /// Seconds that this player hears the song late.
    pub late: f64,
    /// The last events of the run, each with its place in the run.
    pub events: Vec<(u32, RunEvent)>,
    told: u32,
}

/// The song on a stage.
#[derive(Clone)]
pub struct BandSong {
    /// Ticks since the song was started, with the lead-in.
    pub ticks: u32,
    pub players: Vec<BandPlayer>,
    pub duration: f64,
    /// Ticks since the end of the song.
    pub over: Option<u32>,
    /// The result, once the song is over.
    pub result: Option<&'static str>,
}

impl BandSong {
    /// The time in the song, in seconds. Below zero in the lead-in.
    pub fn now(&self) -> f64 {
        f64::from(self.ticks) / TICKS - LEAD_IN
    }

    /// The first bar that a player who comes now can start at.
    fn next_bar(&self, chart: &Chart) -> f64 {
        if self.now() < 0.0 {
            return 0.0;
        }
        let ready = self.now() + JOIN_LEAD;
        chart.beats.iter().find(|beat| beat.bar && beat.time >= ready).map_or(chart.duration, |beat| beat.time)
    }

    /// The share of the notes that were hit, of the player with the best share.
    fn best_share(&self) -> f64 {
        self.players
            .iter()
            .map(|player| f64::from(player.run.hits()) / f64::from((player.run.hits() + player.run.misses()).max(1)))
            .fold(0.0, f64::max)
    }
}

/// The song on each stage of a room where a player plays, by the stage's id: a
/// component of the room's root.
#[derive(Component, Clone, Default)]
pub struct BandSongs(pub BTreeMap<String, Arc<BandSong>>);

impl BandSongs {
    pub(crate) fn checksum(&self) -> u64 {
        let mut bytes = Vec::new();
        for (id, song) in &self.0 {
            put_str(&mut bytes, id);
            put_u64(&mut bytes, u64::from(song.ticks) << 32 | u64::from(song.over.map_or(u32::MAX, |over| over)));
            for player in &song.players {
                put_str(&mut bytes, &format!("{:?}{}", player.body, player.slot));
                put_u64(&mut bytes, player.run.fingerprint());
                put_u64(&mut bytes, u64::from(player.seat) << 16 | u64::from(player.down) << 8 | player.level as u64);
                put_u64(&mut bytes, player.late.to_bits());
            }
        }
        checksum_bytes(&bytes)
    }
}

/// A player who takes an instrument starts the stage's song, or joins it. It
/// runs after [`play`], which lets go of the instrument of a body whose claim
/// ended in this tick.
pub(crate) fn join(
    mut commands: Commands,
    bands: Res<Bands>,
    mut stages: Query<(&LiveRoomInstance, &mut BandSongs)>,
    rooms: LiveRooms,
    specs: LiveRoomSpecs,
    mut sitting: Query<(Entity, &SimId, &mut SittingIn, &ambition_platformer2d::engine_core::BodyKinematics), (With<DrivingParticipant>, Without<AtActivity>)>,
) {
    let mut order: Vec<_> = sitting.iter_mut().collect();
    order.sort_by(|a, b| a.1.cmp(b.1));
    for (body, id, mut instrument, kin) in order {
        let def = specs.spec_of(body).and_then(|room| bands.defs.iter().find(|def| def.room == room.id && def.parts.contains_key(instrument.slot())));
        let Some((def, chart)) = def.and_then(|def| Some((def, bands.chart(def, instrument.slot(), Level::default())?))) else { continue };
        let room = rooms.of(body);
        let Some((_, mut songs)) = stages.iter_mut().find(|(live, _)| Some(**live) == room) else { continue };
        // The song that ended leaves the stage first.
        if songs.0.get(&def.id).is_some_and(|song| song.over.is_some()) {
            commands.entity(body).remove::<SittingIn>();
            continue;
        }
        let song = songs.0.entry(def.id.clone()).or_insert_with(|| {
            Arc::new(BandSong { ticks: 0, players: Vec::new(), duration: chart.duration, over: None, result: None })
        });
        let song = Arc::make_mut(song);
        let seat = (0..=u8::MAX).find(|seat| song.players.iter().all(|player| player.seat != *seat)).unwrap_or(u8::MAX);
        let from = song.next_bar(&chart);
        instrument.join_song(&def.id);
        song.players.push(BandPlayer {
            body: id.clone(),
            seat,
            slot: instrument.slot().to_owned(),
            run: Run::starting_at(chart, from),
            level: Level::default(),
            from,
            down: 0,
            late: 0.0,
            events: Vec::new(),
            told: 0,
        });
        commands.entity(body).insert(AtActivity::here(activity(&def.id), seat, room, kin.pos));
    }
}

/// One tick of each song.
pub(crate) fn play(
    mut commands: Commands,
    bands: Res<Bands>,
    mut stages: Query<(&LiveRoomInstance, &mut BandSongs)>,
    seated: Seated,
    bodies: Query<(Entity, &SimId)>,
    mut endings: Endings,
) {
    for (&room, mut songs) in stages.iter_mut().sort::<&LiveRoomInstance>().filter(|(_, songs)| !songs.0.is_empty()) {
        songs.0.retain(|id, song| {
            let Some(def) = bands.get(id) else { return false };
            let activity = activity(id);
            let song = Arc::make_mut(song);
            song.ticks += 1;
            let now = song.now();
            let closes = song.over.is_some_and(|over| over >= CURTAIN);
            let mut last = None;
            song.players.retain_mut(|player| {
                let at = seated.at(room, &activity, player.seat);
                let press = at.map(|(_, press)| press).unwrap_or_default();
                if closes || press == ActivityPress::LEAVE || at.is_none() {
                    let body = bodies.iter().find(|(_, id)| **id == player.body).map(|(body, _)| body);
                    if let Some(body) = body {
                        commands.entity(body).remove::<(AtActivity, SittingIn)>();
                    }
                    last = Some(body);
                    return false;
                }
                let (mut pressed, before) = (0, player.down);
                match Ask::of(press) {
                    Some(Ask::Hands(down)) => {
                        pressed = down & !before;
                        player.down = down;
                    }
                    Some(Ask::Star) => {
                        player.run.start_star();
                    }
                    // Until the first note is played or missed.
                    Some(Ask::Setup { level, timing }) if player.run.hits() + player.run.misses() == 0 => {
                        if let Some(chart) = bands.chart(def, &player.slot, level) {
                            player.run = Run::starting_at(chart, player.from);
                            player.level = level;
                            player.late = f64::from(timing) / 1000.0;
                        }
                    }
                    _ => {}
                }
                for event in player.run.play(now - player.late, pressed, player.down) {
                    player.events.push((player.told, event));
                    player.told += 1;
                }
                let old = player.events.len().saturating_sub(KEPT);
                player.events.drain(..old);
                true
            });
            if song.players.is_empty() {
                // The last player went before the end.
                if song.over.is_none() {
                    if let Some(body) = last {
                        endings.record(body, &activity, "left");
                    }
                }
                return false;
            }
            if let Some(over) = &mut song.over {
                *over += 1;
            } else if song.players.iter().all(|player| player.run.finished()) {
                song.over = Some(0);
                let share = song.best_share();
                let result = if share >= 0.9 { "great" } else if share >= 0.6 { "good" } else { "rough" };
                song.result = Some(result);
                let body = bodies.iter().find(|(_, id)| **id == song.players[0].body).map(|(body, _)| body);
                endings.record(body, &activity, result);
                endings.record(body, &format!("{activity}.players"), if song.players.len() > 1 { "more" } else { "one" });
                info!("song: {id} is over: {result}, {:.0}% of the notes", share * 100.0);
            }
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_of_every_stage_has_a_chart_at_each_level() {
        let bands = Bands::load();
        for def in &bands.defs {
            for slot in def.parts.keys() {
                let durations = Level::ALL.map(|level| bands.chart(def, slot, level).unwrap().duration);
                assert_eq!(durations, [bands.chart(def, def.parts.keys().next().unwrap(), Level::Easy).unwrap().duration; 4], "{slot}");
            }
        }
    }

    #[test]
    fn an_ask_survives_the_wire() {
        for ask in [Ask::Hands(0b10101), Ask::Star, Ask::Setup { level: Level::Hard, timing: -120 }, Ask::Setup { level: Level::Easy, timing: 300 }] {
            assert_eq!(Ask::of(ask.press()), Some(ask));
        }
    }

    /// A player who comes in the middle of the song starts at a bar, with
    /// time to look at the track.
    #[test]
    fn a_player_joins_at_the_next_bar() {
        let bands = Bands::load();
        let chart = bands.chart(&bands.defs[0], "inn_stage_piano", Level::Easy).unwrap();
        let song = |ticks| BandSong { ticks, players: Vec::new(), duration: chart.duration, over: None, result: None };
        assert_eq!(song(0).next_bar(&chart), 0.0);
        let song = song(60 * 40);
        let bar = song.next_bar(&chart);
        assert!(chart.beats.iter().any(|beat| beat.bar && beat.time == bar));
        assert!(bar >= song.now() + JOIN_LEAD && bar < song.now() + JOIN_LEAD + 2.8, "{bar} after {}", song.now());
    }
}
