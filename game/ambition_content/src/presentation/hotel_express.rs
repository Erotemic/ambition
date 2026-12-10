//! The lift's panel: draws [`HotelExpress`] as a Bevy UI panel, with the
//! lift's state ([`HotelLift`]): the floor it stands at, and whether it is
//! ready, moving or arriving.
//!
//! The panel shows the number entered, every digit, in lines of
//! [`DIGITS_PER_LINE`] with the position of each line's first digit; a long
//! number scrolls (the page buttons, a mouse wheel), so a small screen shows
//! all of it a few lines at a time. The keypad keys are buttons for a mouse
//! or a finger (Bevy picking clicks); the menu keys move the lit key. The model and the input
//! roads are in `hotel::express`.
//!
//! Once the lift takes the request (its answer is a departure), the panel
//! folds to one bar at the top of the screen: where the lift goes and, for a
//! room, which door. The cabin, its doors and the journey stay in view.

use ambition_render::ui_fonts::{UiFontWeight, UiFonts};
use bevy::prelude::*;

use crate::hotel::express::{
    drive_hotel_express, ExpressDisplayLines, ExpressKey, ExpressPresses, HotelExpress, OpenExpress, PanelMode,
    DIGITS_PER_LINE, KEYPAD,
};
use crate::hotel::lift::{HotelLift, LiftAnswer, LiftPhase};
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

/// A screen shorter than this draws the compact panel.
const COMPACT_BELOW: f32 = 560.0;

#[derive(Component)]
struct HotelExpressRoot;

#[derive(Component, Clone, Copy)]
struct ExpressKeyButton(ExpressKey);

/// Install the keypad panel. Visible builds only.
pub(super) fn install(app: &mut App) {
    app.add_observer(click_express_key);
    app.add_systems(
        Update,
        (
            press_express_buttons.before(drive_hotel_express),
            draw_hotel_express.after(drive_hotel_express),
        )
            .run_if(crate::hotel::express::hotel_express_is_or_was_open),
    );
}

/// Queue the key a mouse or a finger clicks (a press and a release on the
/// same key), through Bevy picking: a window's mouse and touches and a
/// capture's pointer all reach it.
fn click_express_key(
    click: On<Pointer<Click>>,
    keys: Query<&ExpressKeyButton>,
    express: Res<HotelExpress>,
    mut presses: ResMut<ExpressPresses>,
) {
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
    let scroll: i32 = wheel.read().map(|wheel| -wheel.y.signum() as i32).sum();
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
    fonts: Option<Res<UiFonts>>,
    mut lines: ResMut<ExpressDisplayLines>,
    mut shown: Local<Option<(OpenExpress, bool, String, bool)>>,
) {
    // The screen is the size the root was laid out at (it fills the
    // screen); an offscreen target or a UI scale does not share the
    // window's. Before the first layout, the window's.
    let height = roots
        .iter()
        .map(|(_, node)| node.size().y * node.inverse_scale_factor())
        .find(|height| *height > 0.0)
        .or_else(|| windows.single().ok().map(Window::height));
    let compact = height.is_some_and(|height| height < COMPACT_BELOW);
    let status = lift.as_deref().map(lift_status).unwrap_or_default();
    // Folded: the lift took this keypad's request and is under way.
    let folded = |open: &OpenExpress| {
        lift.as_deref().zip(open.keypad.ticket).is_some_and(|(lift, ticket)| {
            lift.journey.is_some() && matches!(lift.answer_to(&open.body, ticket), Some(LiftAnswer::Departing { .. }))
        })
    };
    let wanted = express.open.clone().map(|open| {
        let folded = folded(&open);
        (open, compact, status, folded)
    });
    if *shown == wanted {
        return;
    }
    for (root, _) in &roots {
        commands.entity(root).despawn();
    }
    *shown = wanted.clone();
    let Some((open, compact, status, folded)) = wanted else {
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
                    top: Val::Px(10.0),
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
    let shown_lines = if compact { 3 } else { 6 };
    lines.0 = shown_lines;
    let font = |size: f32, weight: UiFontWeight| {
        let size = if compact { size } else { size * 1.25 };
        fonts.as_deref().map(|fonts| fonts.text_font(size, weight)).unwrap_or(TextFont {
            font_size: FontSize::Px(size),
            ..default()
        })
    };
    let keypad = &open.keypad;
    let all = keypad.lines();
    let first = keypad.first_line(shown_lines);
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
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
                    max_width: Val::Percent(96.0),
                    max_height: Val::Percent(96.0),
                    overflow: Overflow::clip(),
                    padding: UiRect::all(Val::Px(if compact { 8.0 } else { 16.0 })),
                    flex_direction: if compact { FlexDirection::Row } else { FlexDirection::Column },
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(10.0),
                    column_gap: Val::Px(14.0),
                    border: UiRect::all(Val::Px(4.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor::all(PANEL_EDGE),
                Name::new("Hotel Express Panel"),
            ))
            .with_children(|panel| {
                panel
                    .spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), ..default() })
                    .with_children(|side| {
                        let title = match open.keypad.mode {
                            PanelMode::Floor => "The lift: which floor?",
                            PanelMode::Room => "The lift: find a room",
                        };
                        side.spawn((Text::new(title), font(18.0, UiFontWeight::Semibold), TextColor(INK)));
                        side.spawn((Text::new(status.clone()), font(13.0, UiFontWeight::Semibold), TextColor(DIGITS)));
                        side.spawn((
                            Node {
                                flex_direction: FlexDirection::Column,
                                padding: UiRect::all(Val::Px(8.0)),
                                min_width: Val::Px(if compact { 260.0 } else { 420.0 }),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(DISPLAY),
                        ))
                        .with_children(|display| {
                            if first > 0 {
                                display.spawn((Text::new(format!("\u{25B2} {first} more lines")), font(11.0, UiFontWeight::Regular), TextColor(DIM_INK)));
                            }
                            if all.is_empty() {
                                let hint = match open.keypad.mode {
                                    PanelMode::Floor => "Floor number (0: the lobby)",
                                    PanelMode::Room => "Room number",
                                };
                                display.spawn((Text::new(hint), font(18.0, UiFontWeight::Regular), TextColor(DIM_INK)));
                            }
                            for (index, line) in all.iter().enumerate().skip(first).take(shown_lines) {
                                display.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Baseline, ..default() }).with_children(|row| {
                                    row.spawn((Text::new(format!("{:>4}", index * DIGITS_PER_LINE + 1)), font(11.0, UiFontWeight::Regular), TextColor(DIM_INK)));
                                    row.spawn((Text::new(line.clone()), font(18.0, UiFontWeight::Semibold), TextColor(DIGITS)));
                                });
                            }
                            let after = all.len().saturating_sub(first + shown_lines);
                            if after > 0 {
                                display.spawn((Text::new(format!("\u{25BC} {after} more lines")), font(11.0, UiFontWeight::Regular), TextColor(DIM_INK)));
                            }
                        });
                        side.spawn((Text::new(keypad.summary()), font(13.0, UiFontWeight::Regular), TextColor(INK)));
                        if let Some(message) = &keypad.message {
                            side.spawn((
                                Text::new(message.clone()),
                                font(13.0, UiFontWeight::Semibold),
                                TextColor(if keypad.refused { REFUSED } else { INK }),
                            ));
                        }
                        if !compact {
                            side.spawn((
                                Text::new("Type or press digits · GO asks the lift · Room?/Floor? changes what you type · Here puts the lift's floor in · Back erases, then leaves · page buttons scroll"),
                                font(11.0, UiFontWeight::Regular),
                                TextColor(DIM_INK),
                            ));
                        }
                    });
                panel
                    .spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), ..default() })
                    .with_children(|grid| {
                        for (row_index, row) in KEYPAD.iter().enumerate() {
                            grid.spawn(Node { column_gap: Val::Px(6.0), ..default() }).with_children(|row_node| {
                                for (column, key) in row.iter().enumerate() {
                                    // A key named in more columns is one wide key.
                                    if column > 0 && row[column - 1] == *key {
                                        continue;
                                    }
                                    let span = row[column..].iter().take_while(|other| *other == key).count();
                                    let lit = open.keypad.cursor.0 == row_index
                                        && (column..column + span).contains(&open.keypad.cursor.1);
                                    let label = match key {
                                        ExpressKey::Digit(digit) => digit.to_string(),
                                        ExpressKey::Delete => "\u{232B}".to_string(),
                                        ExpressKey::Clear => "CLR".to_string(),
                                        ExpressKey::Mode => match open.keypad.mode {
                                            PanelMode::Floor => "Room?".to_string(),
                                            PanelMode::Room => "Floor?".to_string(),
                                        },
                                        ExpressKey::Lobby => "Lobby".to_string(),
                                        ExpressKey::Go => "GO".to_string(),
                                        ExpressKey::Here => "Here".to_string(),
                                        ExpressKey::Close => "Close".to_string(),
                                    };
                                    let size = if compact { 40.0 } else { 56.0 };
                                    row_node
                                        .spawn((
                                            Button,
                                            Node {
                                                width: Val::Px(size * span as f32 + 6.0 * (span as f32 - 1.0)),
                                                height: Val::Px(size * if row_index + 1 == KEYPAD.len() { 0.7 } else { 1.0 }),
                                                justify_content: JustifyContent::Center,
                                                align_items: AlignItems::Center,
                                                border: UiRect::all(Val::Px(2.0)),
                                                border_radius: BorderRadius::all(Val::Px(6.0)),
                                                ..default()
                                            },
                                            BackgroundColor(if lit { KEY_LIT } else if *key == ExpressKey::Go { KEY_GO } else { KEY }),
                                            BorderColor::all(if lit { DIGITS } else { PANEL_EDGE }),
                                            ExpressKeyButton(*key),
                                        ))
                                        .with_children(|button| {
                                            button.spawn((Text::new(label), font(18.0, UiFontWeight::Semibold), TextColor(INK)));
                                        });
                                }
                            });
                        }
                    });
            });
        });
}
