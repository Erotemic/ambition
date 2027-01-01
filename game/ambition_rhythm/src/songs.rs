//! The songs: `assets/data/songs.ron`, and a chart for each.

use std::sync::Arc;

use bevy::prelude::*;
use bevy_note_highway::core::Chart;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pulse {
    pub target: String,
    pub tracks: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Song {
    #[serde(default)]
    pub pulse: Option<Pulse>,
    /// The music cue whose rendered layers are the song.
    pub cue: String,
    pub band: String,
    pub sections: Vec<(String, f64)>,
    pub part: Vec<String>,
    pub backing: Vec<String>,
    pub gain: f32,
    #[serde(default)]
    pub mistakes: Vec<(f64, f64)>,
}

/// Each song and its chart.
#[derive(Resource, Clone)]
pub struct Songs(pub Vec<(Song, Arc<Chart>)>);

fn chart_text(cue: &str) -> Option<&'static str> {
    match cue {
        "make_no_mistakes" => Some(include_str!("../assets/charts/make_no_mistakes.chart.ron")),
        "carry_the_one" => Some(include_str!("../assets/charts/carry_the_one.chart.ron")),
        "glider_gun" => Some(include_str!("../assets/charts/glider_gun.chart.ron")),
        "iron_toccata" => Some(include_str!("../assets/charts/iron_toccata.chart.ron")),
        "prints_itself" => Some(include_str!("../assets/charts/prints_itself.chart.ron")),
        "velvet_thunder" => Some(include_str!("../assets/charts/velvet_thunder.chart.ron")),
        "champagne_alibi" => Some(include_str!("../assets/charts/champagne_alibi.chart.ron")),
        "nobody_leaves_the_floor" => Some(include_str!("../assets/charts/nobody_leaves_the_floor.chart.ron")),
        "every_light_in_the_house" => Some(include_str!("../assets/charts/every_light_in_the_house.chart.ron")),
        "jenny_moved_up_one" => Some(include_str!("../assets/charts/jenny_moved_up_one.chart.ron")),
        "standing_on_shoulders_v2_adaptive" => Some(include_str!("../assets/charts/standing_on_shoulders_v2_adaptive.chart.ron")),
        _ => None,
    }
}

impl Songs {
    pub fn load() -> Result<Self, String> {
        let songs: Vec<Song> = ron::from_str(include_str!("../assets/data/songs.ron")).map_err(|error| format!("songs.ron: {error}"))?;
        let songs = songs.into_iter().map(|song| {
            let text = chart_text(&song.cue).ok_or_else(|| format!("{} has no chart", song.cue))?;
            let chart: Chart = ron::from_str(text).map_err(|error| format!("the chart of {}: {error}", song.cue))?;
            chart.validate().map_err(|error| format!("the chart of {}: {error}", song.cue))?;
            Ok((song, Arc::new(chart)))
        });
        Ok(Self(songs.collect::<Result<_, String>>()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_note_highway::core::Level;

    #[test]
    fn every_song_has_a_chart_that_can_be_played() {
        let songs = Songs::load().unwrap();
        for (song, chart) in &songs.0 {
            assert!(chart.notes.len() > 100, "{}", song.cue);
            let counts = Level::ALL.map(|level| {
                let eased = chart.at_level(level);
                eased.validate().unwrap();
                eased.notes.len()
            });
            println!("{}: {counts:?}", song.cue);
            assert!(counts.windows(2).all(|pair| pair[0] < pair[1]), "{}: {counts:?}", song.cue);
            assert!(song.sections.windows(2).all(|pair| pair[0].1 < pair[1].1), "{}", song.cue);
            assert!(song.part.iter().all(|layer| !song.backing.contains(layer)), "{}", song.cue);
        }
    }
}
