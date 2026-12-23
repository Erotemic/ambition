//! The show's menus: the songs, before the song, in its pause, and after it.

use std::collections::BTreeMap;

use bevy::prelude::*;
use bevy_note_highway::core::Level;
use bevy_note_highway::{HighwayLook, NoteStyle};
use serde::{Deserialize, Serialize};

use crate::songs::Songs;
use crate::{Show, Stage};

/// One step of the timing row, and its limit, in milliseconds.
const TIMING_STEP: i32 = 5;
const TIMING_LIMIT: i32 = 300;

/// How the notes and the track look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Look {
    #[default]
    Prism,
    Classic,
}

impl Look {
    const ALL: [Self; 2] = [Self::Prism, Self::Classic];

    pub fn name(self) -> &'static str {
        match self {
            Self::Prism => "Prism",
            Self::Classic => "Classic",
        }
    }

    pub fn highway(self) -> HighwayLook {
        match self {
            Self::Prism => HighwayLook { style: NoteStyle::Prism, ..default() },
            Self::Classic => HighwayLook::classic(),
        }
    }
}

/// What a player keeps between songs, in `rhythm.ron` beside the settings.
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Choices {
    pub level: Level,
    pub look: Look,
    /// Milliseconds between the game's sound and the player's ear. The track
    /// waits this long, so that what is seen agrees with what is heard.
    pub timing: i32,
    /// The best score of each song at each level.
    pub best: BTreeMap<String, u64>,
}

impl Choices {
    fn path() -> std::path::PathBuf {
        ambition_platformer2d::persistence::settings::platform_paths::data_dir_root().join("rhythm.ron")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path()).ok().and_then(|text| ron::from_str(&text).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        let path = Self::path();
        let written = ron::to_string(self).map_err(|error| error.to_string()).and_then(|text| {
            path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&path, text)).map_err(|error| error.to_string())
        });
        if let Err(error) = written {
            warn!("rhythm: the choices are not saved: {error}");
        }
    }

    fn best_key(cue: &str, level: Level) -> String {
        format!("{cue} {}", level.name())
    }

    pub fn best(&self, cue: &str) -> Option<u64> {
        self.best.get(&Self::best_key(cue, self.level)).copied()
    }

    /// Keep a score when it is the best of its song and level.
    pub fn scored(&mut self, cue: &str, score: u64) -> bool {
        let best = self.best.entry(Self::best_key(cue, self.level)).or_default();
        let better = score > *best;
        *best = score.max(*best);
        better
    }

    /// Move the level or the timing by one step. False for a row with no steps.
    pub fn step(&mut self, row: Row, by: i32) -> bool {
        match row {
            Row::Level => {
                let place = Level::ALL.iter().position(|level| *level == self.level).unwrap_or(0) as i32;
                self.level = Level::ALL[(place + by).rem_euclid(Level::ALL.len() as i32) as usize];
            }
            Row::Look => {
                let place = Look::ALL.iter().position(|look| *look == self.look).unwrap_or(0) as i32;
                self.look = Look::ALL[(place + by).rem_euclid(Look::ALL.len() as i32) as usize];
            }
            Row::Timing => self.timing = (self.timing + by * TIMING_STEP).clamp(-TIMING_LIMIT, TIMING_LIMIT),
            _ => return false,
        }
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Row {
    /// A place in [`Songs`].
    Song(usize),
    Play,
    Level,
    Look,
    Timing,
    /// The band plays the song itself.
    Watch,
    Resume,
    /// The same song again, from its start.
    Again,
    /// Back to the rows before the song.
    Change,
    /// Back to the songs.
    Songs,
    Leave,
}

impl Row {
    pub fn words(self, choices: &Choices, songs: &Songs) -> String {
        match self {
            Self::Song(place) => {
                let (_, chart) = &songs.0[place];
                let seconds = chart.duration as u32;
                format!("{}  {}:{:02}", chart.title, seconds / 60, seconds % 60)
            }
            Self::Play => "Play".into(),
            Self::Level => format!("Level:  < {} >", choices.level.name()),
            Self::Look => format!("Look:  < {} >", choices.look.name()),
            Self::Timing => format!("Timing:  < {:+} ms >", choices.timing),
            Self::Watch => "Watch the band".into(),
            Self::Resume => "Play on".into(),
            Self::Again => "Start again".into(),
            Self::Change => "Change the level".into(),
            Self::Songs => "Choose a song".into(),
            Self::Leave => "Leave the stage".into(),
        }
    }
}

impl Show {
    /// The rows of the menu that is open.
    pub fn rows(&self) -> Vec<Row> {
        match self.stage {
            Stage::Choosing => (0..self.songs).map(Row::Song).chain([Row::Leave]).collect(),
            Stage::Loading(_) => vec![],
            Stage::Ready => vec![Row::Play, Row::Level, Row::Look, Row::Timing, Row::Watch, Row::Songs],
            Stage::Playing if self.paused => vec![Row::Resume, Row::Again, Row::Timing, Row::Change, Row::Songs, Row::Leave],
            Stage::Playing => vec![],
            Stage::Done => vec![Row::Again, Row::Change, Row::Songs, Row::Leave],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_go_round_the_levels_and_stop_at_the_timing_limit() {
        let mut choices = Choices::default();
        assert!(choices.step(Row::Level, -1));
        assert_eq!(choices.level, Level::Expert);
        assert!(choices.step(Row::Level, 1));
        assert_eq!(choices.level, Level::Easy);
        assert_eq!(choices.look, Look::Prism);
        assert!(choices.step(Row::Look, 1));
        assert_eq!(choices.look, Look::Classic);
        // A file from before the looks has the first one.
        assert_eq!(ron::from_str::<Choices>("(level:Hard,timing:5)").unwrap().look, Look::Prism);
        for _ in 0..100 {
            choices.step(Row::Timing, 1);
        }
        assert_eq!(choices.timing, TIMING_LIMIT);
        assert!(!choices.step(Row::Play, 1));
        assert!(choices.scored("a", 500) && !choices.scored("a", 400));
        assert_eq!((choices.best("a"), choices.best("b")), (Some(500), None));
        choices.step(Row::Level, 1);
        assert_eq!(choices.best("a"), None);
        assert_eq!(ron::from_str::<Choices>(&ron::to_string(&choices).unwrap()).unwrap(), choices);
    }
}
