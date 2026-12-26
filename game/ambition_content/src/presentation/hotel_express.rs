//! The lift's panel: draws [`HotelExpress`] as a Bevy UI panel, with the
//! lift's state ([`HotelLift`]): the floor it stands at, and whether it is
//! ready, moving or arriving.
//!
//! The panel shows the number entered, every digit, in lines of
//! [`DIGITS_PER_LINE`] with the position of each line's first digit; a long
//! number scrolls (the page buttons, a mouse wheel), so a small screen shows
//! all of it a few lines at a time. The keys are buttons for a mouse or a
//! finger (Bevy picking presses); the menu keys move the lit key. The Notes
//! key shows the notes as a list, a page at a time. The model and the input
//! roads are in `hotel::express`.
//!
//! The keys are as large as the screen lets them be ([`Fit`]): on a phone the
//! panel fills the height between the safe-area insets.
//!
//! Once the lift takes the request (its answer is a departure), the panel
//! folds to one bar at the top of the screen: where the lift goes and, for a
//! room, which door. The cabin, its doors and the journey stay in view.

use ambition_render::ui_fonts::{UiFontWeight, UiFonts};
use bevy::prelude::*;

use ambition_platformer2d::presentation::gameplay_presentation::DisplaySafeAreaInsets;

use crate::hotel::express::{
    drive_hotel_express, ExpressDisplayLines, ExpressKey, ExpressKeypad, ExpressPresses, HotelExpress, OpenExpress, PanelMode,
    PanelView, COLUMNS, DIGITS_PER_LINE, NOTES_A_PAGE, NOTE_COLUMNS, ROWS,
};
use crate::hotel::lift::{HotelLift, LiftPhase};
use crate::hotel::number::abbreviate;

const PANEL: Color = Color::srgb(0.11, 0.08, 0.06);
const PANEL_EDGE: Color = Color::srgb(0.62, 0.48, 0.24);
const DISPLAY: Color = Color::srgb(0.03, 0.05, 0.04);
const DIGITS: Color = Color::srgb(0.98, 0.80, 0.42);
const INK: Color = Color::srgb(0.95, 0.92, 0.86);
const DIM_INK: Color = Color::srgb(0.62, 0.58, 0.52);
const REFUSED: Color = Color::srgb(1.0, 0.48, 0.42);
const KEY: Color = Color::srgb(0.22, 0.17, 0.12);
const KEY_LIT: Color = Color::srgb(0.55, 0.40, 0.18);
const KEY_GO: Color = Color::srgb(0.16, 0.34, 0.20);

const TAB_ON: Color = Color::srgb(0.42, 0.31, 0.15);

const GAP: f32 = 8.0;
const PADDING: f32 = 10.0;
const BORDER: f32 = 3.0;

/// The panel's sizes on a screen, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    /// The screen's edges that the panel stays away from.
    insets: UiRect,
    /// A tall screen puts the keys under the display.
    stacked: bool,
    key: Vec2,
    /// The width of the display beside (or over) the keys.
    side: f32,
    /// The lines of the number shown.
    lines: usize,
}

impl Fit {
    /// Fit the panel to a screen of `size`, with `insets` for the platform's
    /// bars and notches.
    fn new(size: Vec2, insets: UiRect, inset_total: Vec2) -> Self {
        let frame = 2.0 * (PADDING + BORDER);
        let free = (size - inset_total - Vec2::splat(12.0) - Vec2::splat(frame)).max(Vec2::splat(120.0));
        let stacked = free.y > free.x;
        let (rows, columns) = (ROWS as f32, COLUMNS as f32);
        let gaps = |n: f32| (n - 1.0) * GAP;
        if stacked {
            let width = ((free.x - gaps(columns)) / columns).min(110.0);
            let height = ((free.y * 0.6 - gaps(rows)) / rows).min(80.0);
            let side = width * columns + gaps(columns);
            return Self { insets, stacked, key: Vec2::new(width, height), side, lines: 4 };
        }
        let height = ((free.y - gaps(rows)) / rows).min(76.0);
        let width = (height * 1.3).min((free.x * 0.56 - gaps(columns)) / columns);
        let side = (free.x - 2.0 * GAP - width * columns - gaps(columns)).min(460.0);
        Self { insets, stacked, key: Vec2::new(width, height), side, lines: if size.y < 560.0 { 3 } else { 6 } }
    }

    fn keys_width(&self) -> f32 {
        self.key.x * COLUMNS as f32 + GAP * (COLUMNS as f32 - 1.0)
    }

    /// The inside of the panel.
    fn width(&self) -> f32 {
        if self.stacked { self.side } else { self.side + 2.0 * GAP + self.keys_width() }
    }
}

#[derive(Component)]
struct HotelExpressRoot;

#[derive(Component, Clone, Copy)]
struct ExpressKeyButton(ExpressKey);

/// Install the keypad panel. Visible builds only.
pub(super) fn install(app: &mut App) {
    app.add_observer(press_express_key);
    app.add_systems(
        Update,
        (
            press_express_buttons.before(drive_hotel_express),
            draw_hotel_express.after(drive_hotel_express),
        )
            .run_if(crate::hotel::express::hotel_express_is_or_was_open),
    );
}

/// Queue the key a mouse or a finger presses, through Bevy picking: a
/// window's mouse and touches and a capture's pointer all reach it. The press
/// is the key, not the release: each key draws the panel again, so with two
/// thumbs the second key's release would find its button gone.
fn press_express_key(
    click: On<Pointer<Press>>,
    keys: Query<&ExpressKeyButton>,
    express: Res<HotelExpress>,
    mut presses: ResMut<ExpressPresses>,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    if let (Ok(key), Some(_)) = (keys.get(click.entity), express.open.as_ref()) {
        presses.keys.push(key.0);
    }
}

/// Queue the mouse wheel's scroll of the number display.
fn press_express_buttons(
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    express: Res<HotelExpress>,
    mut presses: ResMut<ExpressPresses>,
) {
    let scroll: i32 = wheel.read().map(|wheel| if wheel.y == 0.0 { 0 } else { -wheel.y.signum() as i32 }).sum();
    if express.open.is_some() {
        presses.scroll += scroll;
    }
}

/// The line that says where the lift is and what it does.
fn lift_status(lift: &HotelLift) -> String {
    let floor = |floor: &crate::hotel::number::FloorIndex| {
        if floor.is_ground() { "the lobby (floor 0)".to_string() } else { format!("floor {}", abbreviate(&floor.digits(), 24)) }
    };
    match &lift.journey {
        None => format!("At {} · doors open", floor(&lift.stop)),
        Some(journey) => match journey.phase {
            LiftPhase::Closing => format!("At {} · doors closing", floor(&journey.from)),
            LiftPhase::Moving => format!("{} to {}", if journey.going_up() { "\u{25B2} Going up" } else { "\u{25BC} Going down" }, floor(&journey.to)),
            LiftPhase::Arriving => format!("Arriving at {}", floor(&journey.to)),
            LiftPhase::Opening => format!("At {} · doors opening", floor(&journey.to)),
        },
    }
}

/// Draw the panel, rebuilt only when the keypad, the lift's state line or
/// the screen changed.
#[allow(clippy::too_many_arguments)]
fn draw_hotel_express(
    mut commands: Commands,
    express: Res<HotelExpress>,
    lift: Option<Res<HotelLift>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    roots: Query<(Entity, &ComputedNode), With<HotelExpressRoot>>,
    safe_area: Option<Res<DisplaySafeAreaInsets>>,
    fonts: Option<Res<UiFonts>>,
    mut lines: ResMut<ExpressDisplayLines>,
    mut shown: Local<Option<(OpenExpress, Fit, String, bool)>>,
) {
    // The screen is the size the root was laid out at (it fills the
    // screen); an offscreen target or a UI scale does not share the
    // window's. Before the first layout, the window's.
    let window = windows.single().ok();
    let size = roots
        .iter()
        .map(|(_, node)| node.size() * node.inverse_scale_factor())
        .find(|size| size.min_element() > 0.0)
        .or_else(|| window.map(|window| window.size()))
        .unwrap_or(Vec2::new(1280.0, 720.0));
    let scale = window.map_or(1.0, |window| window.scale_factor());
    let insets = safe_area.map_or(Default::default(), |area| area.0);
    let [left, right, top, bottom] = [insets.left, insets.right, insets.top, insets.bottom].map(|inset| inset / scale);
    let fit = Fit::new(
        size,
        UiRect::new(Val::Px(left), Val::Px(right), Val::Px(top), Val::Px(bottom)),
        Vec2::new(left + right, top + bottom),
    );
    let status = lift.as_deref().map(lift_status).unwrap_or_default();
    // Folded: the lift took this keypad's request and is under way.
    let folded = |open: &OpenExpress| lift.as_deref().is_some_and(|lift| open.folded(lift));
    let wanted = express.open.clone().map(|open| {
        let folded = folded(&open);
        (open, fit, status, folded)
    });
    if *shown == wanted {
        return;
    }
    for (root, _) in &roots {
        commands.entity(root).despawn();
    }
    *shown = wanted.clone();
    let Some((open, fit, status, folded)) = wanted else {
        lines.0 = 0;
        return;
    };
    if folded {
        lines.0 = 0;
        let font = |size: f32| {
            fonts.as_deref().map(|fonts| fonts.text_font(size, UiFontWeight::Semibold)).unwrap_or(TextFont {
                font_size: FontSize::Px(size),
                ..default()
            })
        };
        let place = match open.keypad.mode {
            PanelMode::Room => open.keypad.summary(),
            PanelMode::Floor => String::new(),
        };
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(10.0 + top),
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                GlobalZIndex(46),
                HotelExpressRoot,
                Name::new("Hotel Express Root"),
            ))
            .with_children(|root| {
                root.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        max_width: Val::Percent(96.0),
                        ..default()
                    },
                    BackgroundColor(PANEL.with_alpha(0.88)),
                    BorderColor::all(PANEL_EDGE),
                    Name::new("Hotel Express Travel Bar"),
                ))
                .with_children(|bar| {
                    bar.spawn((Text::new(status), font(15.0), TextColor(DIGITS)));
                    if !place.is_empty() {
                        bar.spawn((Text::new(place), font(12.0), TextColor(INK)));
                    }
                });
            });
        return;
    }
    lines.0 = fit.lines;
    let font = |size: f32, weight: UiFontWeight| {
        fonts.as_deref().map(|fonts| fonts.text_font(size, weight)).unwrap_or(TextFont {
            font_size: FontSize::Px(size),
            ..default()
        })
    };
    let paint = Paint { fit, font: &font };
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                padding: fit.insets,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
            GlobalZIndex(46),
            HotelExpressRoot,
            Name::new("Hotel Express Root"),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    padding: UiRect::all(Val::Px(PADDING)),
                    flex_direction: if fit.stacked || open.keypad.view != PanelView::Keys { FlexDirection::Column } else { FlexDirection::Row },
                    row_gap: Val::Px(GAP),
                    column_gap: Val::Px(2.0 * GAP),
                    border: UiRect::all(Val::Px(BORDER)),
                    border_radius: BorderRadius::all(Val::Px(10.0)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor::all(PANEL_EDGE),
                Name::new("Hotel Express Panel"),
            ))
            .with_children(|panel| match open.keypad.view {
                PanelView::Keys => {
                    paint.display(panel, &open.keypad, &status);
                    paint.keys(panel, &open.keypad);
                }
                PanelView::Notes { at } => paint.notes(panel, &open.keypad, at),
            });
        });
}

/// Draws the parts of the open panel.
struct Paint<'a> {
    fit: Fit,
    font: &'a dyn Fn(f32, UiFontWeight) -> TextFont,
}

impl Paint<'_> {
    fn text(&self, parent: &mut ChildSpawnerCommands, words: impl Into<String>, size: f32, color: Color) {
        parent.spawn((Text::new(words), (self.font)(size, UiFontWeight::Semibold), TextColor(color)));
    }

    /// One key: `size` wide and high, lit under the cursor.
    fn key(&self, parent: &mut ChildSpawnerCommands, key: ExpressKey, size: Vec2, face: Color, lit: bool, words: &[(String, f32, Color)]) {
        parent
            .spawn((
                Button,
                Node {
                    width: Val::Px(size.x),
                    height: Val::Px(size.y),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(if lit { KEY_LIT } else { face }),
                BorderColor::all(if lit { DIGITS } else { PANEL_EDGE }),
                ExpressKeyButton(key),
            ))
            .with_children(|button| {
                for (words, size, color) in words {
                    // A press on the words is a press on the key.
                    button.spawn((
                        Text::new(words.clone()),
                        (self.font)(*size, UiFontWeight::Semibold),
                        TextColor(*color),
                        Pickable::IGNORE,
                    ));
                }
            });
    }

    /// Where the lift is, the number entered and what it names.
    fn display(&self, panel: &mut ChildSpawnerCommands, keypad: &ExpressKeypad, status: &str) {
        let shown = self.fit.lines;
        let all = keypad.lines();
        let first = keypad.first_line(shown);
        let column = |gap: f32| Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(gap), ..default() };
        panel.spawn(Node { width: Val::Px(self.fit.side), ..column(GAP) }).with_children(|side| {
            self.text(side, status, 15.0, DIGITS);
            side.spawn((
                Node {
                    padding: UiRect::all(Val::Px(10.0)),
                    min_height: Val::Px(64.0),
                    justify_content: JustifyContent::Center,
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..column(2.0)
                },
                BackgroundColor(DISPLAY),
            ))
            .with_children(|display| {
                if first > 0 {
                    self.text(display, format!("\u{25B2} {first} more lines"), 12.0, DIM_INK);
                }
                if all.is_empty() {
                    let hint = match keypad.mode {
                        PanelMode::Floor => "Which floor?",
                        PanelMode::Room => "Which room?",
                    };
                    self.text(display, hint, 24.0, DIM_INK);
                }
                // A number of one line needs no line positions, and is larger.
                let single = all.len() == 1;
                let digits = match all.first().map_or(0, String::len) {
                    _ if !single => 17.0,
                    0..=12 => 34.0,
                    13..=20 => 26.0,
                    _ => 20.0,
                };
                let digits = f32::min(digits, self.fit.side / 17.0);
                for (index, line) in all.iter().enumerate().skip(first).take(shown) {
                    display.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Baseline, ..default() }).with_children(|row| {
                        if !single {
                            self.text(row, format!("{:>4}", index * DIGITS_PER_LINE + 1), 12.0, DIM_INK);
                        }
                        self.text(row, line.clone(), digits, DIGITS);
                    });
                }
                let after = all.len().saturating_sub(first + shown);
                if after > 0 {
                    self.text(display, format!("\u{25BC} {after} more lines"), 12.0, DIM_INK);
                }
            });
            if !keypad.digits.is_empty() {
                self.text(side, keypad.summary(), 15.0, INK);
            }
            if let Some(message) = &keypad.message {
                self.text(side, message.clone(), 15.0, if keypad.refused { REFUSED } else { DIGITS });
            }
        });
    }

    fn keys(&self, panel: &mut ChildSpawnerCommands, keypad: &ExpressKeypad) {
        let key_size = self.fit.key;
        panel.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(GAP), ..default() }).with_children(|grid| {
            for (row_index, row) in keypad.keys().iter().enumerate() {
                grid.spawn(Node { column_gap: Val::Px(GAP), ..default() }).with_children(|row_node| {
                    for (column, key) in row.iter().enumerate() {
                        // A key named in more columns is one wide key.
                        if column > 0 && row[column - 1] == *key {
                            continue;
                        }
                        let span = row[column..].iter().take_while(|other| *other == key).count();
                        let lit = keypad.cursor.0 == row_index && (column..column + span).contains(&keypad.cursor.1);
                        let label = match key {
                            ExpressKey::Digit(digit) => digit.to_string(),
                            ExpressKey::Delete => "\u{232B}".to_string(),
                            ExpressKey::Clear => "Clear".to_string(),
                            ExpressKey::Mode(PanelMode::Floor) => "Floor".to_string(),
                            ExpressKey::Mode(PanelMode::Room) => "Room".to_string(),
                            ExpressKey::Ground => "Lobby".to_string(),
                            ExpressKey::Notes => "Notes".to_string(),
                            ExpressKey::Go => "GO".to_string(),
                            ExpressKey::Here => "Here".to_string(),
                            ExpressKey::Close => "Close".to_string(),
                            ExpressKey::PickNote(_) | ExpressKey::NotesPage(_) | ExpressKey::Keys => String::new(),
                        };
                        let large = matches!(key, ExpressKey::Digit(_) | ExpressKey::Delete | ExpressKey::Go);
                        let size = if large { key_size.y * 0.44 } else { f32::min(key_size.y * 0.3, key_size.x * 0.27) };
                        let face = match key {
                            ExpressKey::Go => KEY_GO,
                            ExpressKey::Mode(mode) if *mode == keypad.mode => TAB_ON,
                            _ => KEY,
                        };
                        let ink = match key {
                            ExpressKey::Mode(mode) if *mode != keypad.mode => DIM_INK,
                            _ => INK,
                        };
                        let width = key_size.x * span as f32 + GAP * (span as f32 - 1.0);
                        self.key(row_node, *key, Vec2::new(width, key_size.y), face, lit, &[(label, size, ink)]);
                    }
                });
            }
        });
    }

    /// The list of notes: a page of them, and the keys that turn the page.
    fn notes(&self, panel: &mut ChildSpawnerCommands, keypad: &ExpressKeypad, at: usize) {
        let (width, height) = (self.fit.width(), self.fit.key.y);
        let (page, pages) = (at / NOTES_A_PAGE, keypad.note_pages());
        let word = f32::min(height * 0.3, 18.0);
        panel
            .spawn(Node { width: Val::Px(width), column_gap: Val::Px(GAP), align_items: AlignItems::Center, ..default() })
            .with_children(|header| {
                let turn = Vec2::new(f32::min(width * 0.2, 120.0), height);
                self.key(header, ExpressKey::Keys, turn, KEY, false, &[("Back".into(), word, INK)]);
                header
                    .spawn(Node { flex_grow: 1.0, justify_content: JustifyContent::Center, ..default() })
                    .with_children(|title| {
                        let words = if pages > 1 { format!("Notes · {} of {pages}", page + 1) } else { "Notes".to_string() };
                        self.text(title, words, word + 2.0, INK);
                    });
                if pages > 1 {
                    for (step, arrow, more) in [(-1, "\u{25B2}", page > 0), (1, "\u{25BC}", page + 1 < pages)] {
                        self.key(header, ExpressKey::NotesPage(step), turn, KEY, false, &[(arrow.into(), word, if more { INK } else { DIM_INK.with_alpha(0.3) })]);
                    }
                }
            });
        let cell = Vec2::new((width - GAP * (NOTE_COLUMNS as f32 - 1.0)) / NOTE_COLUMNS as f32, height);
        let shown: Vec<_> = keypad.notes.iter().enumerate().skip(page * NOTES_A_PAGE).take(NOTES_A_PAGE).collect();
        for row in shown.chunks(NOTE_COLUMNS) {
            panel.spawn(Node { width: Val::Px(width), column_gap: Val::Px(GAP), ..default() }).with_children(|line| {
                for (index, (number, words)) in row {
                    let room = format!("Room {}", abbreviate(number, 24));
                    let mut name = words.to_string();
                    if let Some(first) = name.get(..1).map(str::to_uppercase) {
                        name.replace_range(..1, &first);
                    }
                    self.key(line, ExpressKey::PickNote(*index), cell, KEY, *index == at, &[(name, word, INK), (room, word * 0.8, DIGITS)]);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On each screen the keys are a finger's size or more, and the panel is
    /// inside the safe area.
    #[test]
    fn the_keys_are_a_fingers_size_on_a_phone_and_the_panel_fits() {
        for (size, inset) in [
            (Vec2::new(854.0, 384.0), 0.0),
            (Vec2::new(800.0, 360.0), 0.0),
            (Vec2::new(915.0, 412.0), 48.0),
            (Vec2::new(1280.0, 720.0), 0.0),
            (Vec2::new(1024.0, 768.0), 0.0),
            (Vec2::new(412.0, 915.0), 0.0),
        ] {
            let fit = Fit::new(size, UiRect::left(Val::Px(inset)), Vec2::new(inset, 0.0));
            assert!(fit.key.min_element() >= 48.0, "{size}: keys of {}", fit.key);
            let frame = 2.0 * (PADDING + BORDER);
            assert!(fit.width() + frame <= size.x - inset, "{size}: {} wide", fit.width() + frame);
            let keys = fit.key.y * ROWS as f32 + GAP * (ROWS as f32 - 1.0);
            assert!(keys + frame <= size.y, "{size}: {} high", keys + frame);
            assert!(fit.side >= 200.0, "{size}: a display {} wide", fit.side);
        }
    }
}
