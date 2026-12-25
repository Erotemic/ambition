//! What the run is worth, beside the track: the multiplier and the score at
//! the left, the crowd at the right, and the song above it.

use ambition_platformer2d::render::ui_fonts::{UiFontWeight, UiFonts};
use ambition_platformer2d::input::VerbReader;
use bevy::prelude::*;
use bevy_note_highway::{Highway, HighwayClock};

use crate::controls::{LANES, PLAYER, STAR as STAR_POWER};
use crate::menu::{Choices, Row};
use crate::songs::Songs;
use crate::stage::StageCamera;
use crate::{Player, RhythmOwned, Show, Stage};

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Word {
    Multiplier,
    Streak,
    Score,
    Title,
    Band,
    Section,
    Message,
    /// The quasar power's name, as it starts.
    Star,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bar {
    /// Toward the next multiplier.
    Multiplier,
    Star,
    /// The crowd's needle.
    Crowd,
    Loading,
}

const PANEL: Color = Color::srgba(0.03, 0.02, 0.07, 0.78);
const EDGE: Color = Color::srgb(0.85, 0.25, 0.75);
const STAR: Color = Color::srgb(0.35, 0.95, 1.0);
const QUIET: Color = Color::srgb(0.72, 0.72, 0.85);
/// The colour of each multiplier, from 1.
const MULTIPLIERS: [Color; 4] = [Color::srgb(0.75, 0.75, 0.85), Color::srgb(1.0, 0.82, 0.2), Color::srgb(0.3, 0.95, 0.4), Color::srgb(0.95, 0.35, 1.0)];

/// A panel whose edge takes the quasar power's colour.
#[derive(Component)]
pub(crate) struct Framed;

fn panel(left: Val, right: Val) -> impl Bundle {
    (
        Framed,
        Node {
            position_type: PositionType::Absolute,
            left,
            right,
            bottom: vh(6),
            width: vh(27.0),
            flex_direction: FlexDirection::Column,
            row_gap: vh(0.8),
            padding: UiRect::all(vh(1.6)),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(vh(1.4)),
            ..default()
        },
        BackgroundColor(PANEL),
        BorderColor::all(EDGE),
    )
}

pub(crate) fn build(commands: &mut Commands, camera: Entity, fonts: Option<&UiFonts>) {
    let font = |size: f32| {
        let size = FontSize::Vh(size);
        fonts.map_or_else(|| TextFont { font_size: size, ..default() }, |fonts| fonts.text_font(size, UiFontWeight::Semibold))
    };
    let word = |word: Word, size: f32, color: Color| (word, Text::default(), font(size), TextColor(color));
    let label = |text: &str, size: f32| (Text::new(text), font(size), TextColor(QUIET));
    let track = |height: f32| Node { width: percent(100), height: vh(height), border_radius: BorderRadius::all(vh(0.6)), overflow: Overflow::clip(), ..default() };
    let fill = |bar: Bar, color: Color| (bar, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(color));
    let trough = BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12));
    commands
        .spawn((
            RhythmOwned,
            Name::new("rhythm hud"),
            Node { width: percent(100), height: percent(100), ..default() },
            UiTargetCamera(camera),
        ))
        .with_children(|root| {
            root.spawn(panel(vw(3), auto())).with_children(|panel| {
                panel.spawn(word(Word::Multiplier, 9.0, Color::WHITE));
                panel.spawn((track(1.2), trough)).with_child(fill(Bar::Multiplier, EDGE));
                panel.spawn(word(Word::Streak, 2.4, QUIET));
                panel.spawn(word(Word::Score, 4.2, Color::WHITE));
            });
            root.spawn(panel(auto(), vw(3))).with_children(|panel| {
                panel.spawn(label("CROWD", 2.4));
                panel.spawn((track(3.0), trough)).with_children(|meter| {
                    for color in [Color::srgb(0.75, 0.12, 0.15), Color::srgb(0.85, 0.68, 0.1), Color::srgb(0.12, 0.7, 0.25)] {
                        meter.spawn((Node { width: percent(33.4), height: percent(100), ..default() }, BackgroundColor(color)));
                    }
                    meter.spawn((
                        Bar::Crowd,
                        Node { position_type: PositionType::Absolute, width: vh(0.7), height: percent(100), ..default() },
                        BackgroundColor(Color::WHITE),
                    ));
                });
                panel.spawn(label("QUASAR POWER", 2.4));
                panel.spawn((track(1.8), trough)).with_child(fill(Bar::Star, STAR));
            });
            root.spawn(Node { position_type: PositionType::Absolute, top: vh(3), right: vw(3), align_items: AlignItems::End, flex_direction: FlexDirection::Column, padding: UiRect::axes(vh(1.6), vh(0.8)), border_radius: BorderRadius::all(vh(1.4)), ..default() })
                .insert(BackgroundColor(PANEL))
                .with_children(|top| {
                    top.spawn(word(Word::Title, 4.2, Color::WHITE));
                    top.spawn(word(Word::Band, 2.6, QUIET));
                    top.spawn(word(Word::Section, 2.6, EDGE));
                });
            for lane in 0..LANES.len() {
                root.spawn((LaneKey(lane), Node { position_type: PositionType::Absolute, width: vh(LANE_KEY), height: vh(LANE_KEY), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, Visibility::Hidden))
                    .with_child((LaneKeyWord(lane), Text::default(), font(3.2), TextColor(Color::WHITE)));
            }
            // Over the stadium, clear of the notes.
            root.spawn(Node { position_type: PositionType::Absolute, width: percent(100), top: vh(9), justify_content: JustifyContent::Center, ..default() })
                .with_child(word(Word::Star, 11.0, STAR));
            root.spawn(Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                top: vh(28),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: vh(2.0),
                ..default()
            })
            .with_children(|middle| {
                middle
                    .spawn((
                        MessageBox,
                        Node { padding: UiRect::axes(vh(5.0), vh(2.5)), border: UiRect::all(px(2)), border_radius: BorderRadius::all(vh(1.4)), ..default() },
                        BackgroundColor(PANEL.with_alpha(0.92)),
                        BorderColor::all(EDGE),
                    ))
                    .with_child((word(Word::Message, 4.0, Color::WHITE), TextLayout::justify(Justify::Center)));
                middle.spawn((Node { width: vh(44.0), ..track(1.4) }, trough, LoadingTrough)).with_child(fill(Bar::Loading, EDGE));
            });
        });
}

/// The name of a lane's button, on its fret target.
#[derive(Component)]
pub(crate) struct LaneKey(usize);

#[derive(Component)]
pub(crate) struct LaneKeyWord(usize);

/// The most rows of a menu that the message box shows. A longer menu moves
/// with the row that the player is on.
const ROWS_SHOWN: usize = 7;

/// The first row of a menu that is shown, with the player's row near the middle.
fn first_row(rows: usize, row: usize) -> usize {
    row.saturating_sub(ROWS_SHOWN / 2).min(rows.saturating_sub(ROWS_SHOWN))
}

/// The size of a lane's key, in hundredths of the window's height.
const LANE_KEY: f32 = 6.0;

/// Put each lane's name on its button while a player plays.
pub(crate) fn name_the_lanes(
    show: Res<Show>,
    cameras: Query<(&Camera, &GlobalTransform), With<StageCamera>>,
    highways: Query<&Highway>,
    mut keys: Query<(&LaneKey, &mut Node, &mut Visibility)>,
    mut words: Query<(&LaneKeyWord, &mut Text)>,
    verbs: VerbReader,
) {
    let playing = show.player == Player::Hands && matches!(show.stage, Stage::Playing) && !show.paused;
    let place = cameras.single().ok().zip(highways.single().ok()).filter(|_| playing);
    for (key, mut node, mut visibility) in &mut keys {
        let at = place.and_then(|((camera, eye), highway)| {
            let x = key.0 as f32 - (highway.run.chart().lanes as f32 - 1.0) * 0.5;
            let half = camera.logical_viewport_size()?.y * LANE_KEY / 200.0;
            Some(camera.world_to_viewport(eye, Vec3::new(x, 0.2, 0.05)).ok()? - half)
        });
        visibility.set_if_neq(if at.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(at) = at.filter(|at| node.left != px(at.x) || node.top != px(at.y)) {
            (node.left, node.top) = (px(at.x), px(at.y));
        }
    }
    for (word, mut text) in &mut words {
        let name = verbs.name(PLAYER, LANES[word.0]);
        if text.0 != name {
            text.0 = name;
        }
    }
}

#[derive(Component)]
pub(crate) struct LoadingTrough;

/// The panel in the middle: the loading, the pause and the results.
#[derive(Component)]
pub(crate) struct MessageBox;

fn grouped(score: u64) -> String {
    let digits = score.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn show(
    show: Res<Show>,
    choices: Res<Choices>,
    songs: Res<Songs>,
    highways: Query<(&Highway, &HighwayClock)>,
    mut words: Query<(&Word, &mut Text, &mut TextColor, &mut UiTransform)>,
    mut edges: Query<&mut BorderColor, With<Framed>>,
    mut panels: Query<&mut Visibility, With<Framed>>,
    mut pop: Local<(u32, f32)>,
    time: Res<Time>,
    mut bars: Query<(&Bar, &mut Node), (Without<LoadingTrough>, Without<MessageBox>)>,
    mut messages: Query<&mut Node, (With<MessageBox>, Without<LoadingTrough>)>,
    mut trough: Query<&mut Node, With<LoadingTrough>>,
    verbs: VerbReader,
) {
    let track = highways.single().ok();
    let loading = match &show.stage {
        Stage::Loading(load) => Some(load.progress()),
        _ => None,
    };
    let lit = if track.is_some() { Visibility::Inherited } else { Visibility::Hidden };
    for mut visibility in &mut panels {
        visibility.set_if_neq(lit);
    }
    let mut lines = Vec::new();
    // In the song menu, the panel names the song that the row is on.
    let rows = show.rows();
    let shown = match (&show.stage, rows.get(show.row)) {
        (Stage::Choosing, Some(Row::Song(song))) => *song,
        _ => show.song,
    };
    let (song, chart) = &songs.0[shown];
    match (&show.stage, track) {
        (Stage::Choosing, _) => lines.push(format!("CHOOSE A SONG  ({} of {})", (show.row + 1).min(songs.0.len()), songs.0.len())),
        (Stage::Loading(_), _) => lines.push("Tuning up".to_string()),
        (Stage::Done, Some((highway, _))) => {
            let run = &highway.run;
            let all = (run.hits() + run.misses()).max(1);
            lines.push(if show.record { format!("{}, your best!", grouped(run.score())) } else { grouped(run.score()) });
            lines.push(format!("{}% of the notes, best streak {}", run.hits() * 100 / all, run.best_streak()));
        }
        (Stage::Playing, _) if show.paused => lines.push("PAUSED".to_string()),
        _ => {}
    }
    lines.extend(rows.iter().enumerate().skip(first_row(rows.len(), show.row)).take(ROWS_SHOWN).map(|(row, words)| {
        let words = words.words(&choices, &songs);
        if row == show.row { format!("> {words} <") } else { words }
    }));
    // How to play, and how the last hits were timed.
    match (&show.stage, track.and_then(|(highway, _)| highway.run.mean_lateness())) {
        (Stage::Choosing, _) => {
            let level = choices.level.name();
            lines.push(choices.best(&song.cue).map_or_else(|| format!("No score on {level} yet"), |best| format!("Best on {level}: {}", grouped(best))));
        }
        (Stage::Ready, _) => {
            let (names, star) = (LANES.map(|lane| verbs.name(PLAYER, lane)).join("  "), verbs.name(PLAYER, STAR_POWER));
            lines.push(format!("{names}  play the lanes, {star} is quasar power"));
        }
        (_, Some(late)) if !rows.is_empty() => {
            let ms = (late * 1000.0).round() as i32;
            lines.push(match ms {
                -7..=7 => "Your timing is on the beat".to_string(),
                _ => format!("You play {} ms {}. Move the timing by {ms:+}", ms.abs(), if ms > 0 { "late" } else { "early" }),
            });
        }
        _ => {}
    }
    let message = lines.join("\n");
    for mut node in &mut messages {
        let display = if message.is_empty() { Display::None } else { Display::Flex };
        if node.display != display {
            node.display = display;
        }
    }
    // The multiplier jumps when it goes up.
    let multiplier = track.map_or(0, |(highway, _)| highway.run.multiplier());
    pop.1 = if multiplier > pop.0 { 1.0 } else { (pop.1 - time.delta_secs() * 4.0).max(0.0) };
    pop.0 = multiplier;
    let edge = BorderColor::all(EDGE.mix(&STAR, show.power));
    for mut border in &mut edges {
        border.set_if_neq(edge);
    }
    for (word, mut text, mut color, mut place) in &mut words {
        // The quasar power's name lands from a larger size.
        let scale = match word {
            Word::Multiplier => 1.0 + 0.25 * pop.1 * pop.1,
            Word::Star => 1.0 + 0.7 * ((show.surge - 0.88) / 0.12).clamp(0.0, 1.0).powi(2),
            _ => 1.0,
        };
        if place.scale != Vec2::splat(scale) {
            place.scale = Vec2::splat(scale);
            // The multiplier grows from its left edge, and stays in its panel.
            if *word == Word::Multiplier {
                place.translation = Val2::percent(50.0 * (scale - 1.0), 0.0);
            }
        }
        let next = match (word, track) {
            (Word::Message, _) => message.clone(),
            (Word::Star, _) => {
                // White as it comes, and gone before the notes need the view.
                let left = ((show.surge - 0.25) / 0.35).clamp(0.0, 1.0);
                color.set_if_neq(TextColor(Color::WHITE.mix(&STAR, 1.0 - show.surge.powi(4)).with_alpha(left)));
                if left > 0.0 { "QUASAR POWER".into() } else { String::new() }
            }
            (Word::Title, _) => chart.title.clone(),
            (Word::Band, _) => song.band.clone(),
            (_, None) => String::new(),
            (Word::Multiplier, Some((highway, _))) => {
                let run = &highway.run;
                let next = if run.star_active() { STAR } else { MULTIPLIERS[run.streak_multiplier() as usize - 1] };
                color.set_if_neq(TextColor(next));
                format!("{}x", run.multiplier())
            }
            (Word::Streak, Some((highway, _))) => format!("{} note streak", highway.run.streak()),
            (Word::Score, Some((highway, _))) => grouped(highway.run.score()),
            (Word::Section, Some((highway, clock))) => highway.run.chart().section_at(clock.0).map(|section| section.name.clone()).unwrap_or_default(),
        };
        text.set_if_neq(Text(next));
    }
    for (bar, mut node) in &mut bars {
        let full = match (bar, track) {
            (Bar::Loading, _) => loading.unwrap_or(0.0),
            // The needle keeps its width.
            (Bar::Crowd, None) => continue,
            (_, None) => 0.0,
            (Bar::Multiplier, Some((highway, _))) => highway.run.multiplier_progress(),
            (Bar::Star, Some((highway, _))) => highway.run.star(),
            (Bar::Crowd, Some((highway, _))) => {
                let left = percent(highway.run.crowd() * 97.0);
                if node.left != left {
                    node.left = left;
                }
                continue;
            }
        };
        let width = percent(full * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
    let display = if loading.is_some() { Display::Flex } else { Display::None };
    for mut node in &mut trough {
        if node.display != display {
            node.display = display;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_menu_always_shows_the_row_that_the_player_is_on() {
        for rows in 1..30 {
            for row in 0..rows {
                let first = first_row(rows, row);
                assert!((first..first + ROWS_SHOWN).contains(&row), "row {row} of {rows} starts at {first}");
                assert!(first + ROWS_SHOWN <= rows.max(ROWS_SHOWN), "{rows} rows leave a gap at row {row}");
            }
        }
    }
}
