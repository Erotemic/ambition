//! The show's menus: before the song, in its pause, and after it.

use bevy::prelude::*;
use bevy_note_highway::core::Level;
use serde::{Deserialize, Serialize};

use crate::{Show, Stage};

/// One step of the timing row, and its limit, in milliseconds.
const TIMING_STEP: i32 = 5;
const TIMING_LIMIT: i32 = 300;

/// What a player keeps between songs, in `rhythm.ron` beside the settings.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Choices {
    pub level: Level,
    /// Milliseconds between the game's sound and the player's ear. The track
    /// waits this long, so that what is seen agrees with what is heard.
    pub timing: i32,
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

    /// Move the level or the timing by one step. False for a row with no steps.
    pub fn step(&mut self, row: Row, by: i32) -> bool {
        match row {
            Row::Level => {
                let place = Level::ALL.iter().position(|level| *level == self.level).unwrap_or(0) as i32;
                self.level = Level::ALL[(place + by).rem_euclid(Level::ALL.len() as i32) as usize];
            }
            Row::Timing => self.timing = (self.timing + by * TIMING_STEP).clamp(-TIMING_LIMIT, TIMING_LIMIT),
            _ => return false,
        }
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Row {
    Play,
    Level,
    Timing,
    /// The band plays the song itself.
    Watch,
    Resume,
    /// The same song again, from its start.
    Again,
    /// Back to the rows before the song.
    Change,
    Leave,
}

impl Row {
    pub fn words(self, choices: &Choices) -> String {
        match self {
            Self::Play => "Play".into(),
            Self::Level => format!("Level:  < {} >", choices.level.name()),
            Self::Timing => format!("Timing:  < {:+} ms >", choices.timing),
            Self::Watch => "Watch the band".into(),
            Self::Resume => "Play on".into(),
            Self::Again => "Start again".into(),
            Self::Change => "Change the level".into(),
            Self::Leave => "Leave the stage".into(),
        }
    }
}

impl Show {
    /// The rows of the menu that is open.
    pub fn rows(&self) -> &'static [Row] {
        match self.stage {
            Stage::Loading(_) => &[],
            Stage::Ready => &[Row::Play, Row::Level, Row::Timing, Row::Watch, Row::Leave],
            Stage::Playing if self.paused => &[Row::Resume, Row::Again, Row::Timing, Row::Change, Row::Leave],
            Stage::Playing => &[],
            Stage::Done => &[Row::Again, Row::Change, Row::Leave],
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
        for _ in 0..100 {
            choices.step(Row::Timing, 1);
        }
        assert_eq!(choices.timing, TIMING_LIMIT);
        assert!(!choices.step(Row::Play, 1));
        assert_eq!(ron::from_str::<Choices>(&ron::to_string(&choices).unwrap()).unwrap(), choices);
    }
}
