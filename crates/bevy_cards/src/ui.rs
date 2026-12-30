//! The player's controls: the action bar, the bet sizer, the speed and skip
//! controls, and the end-of-session panel.
//!
//! The bar shows only what the table allows at the player's turn, with the
//! cost of a call and the size of a raise on the buttons themselves. Each
//! button names its key or pad button ([`crate::prompts`]).

use bevy::prelude::*;
use bevy::ui::UiTargetCamera;
use bevy_poker_core::{Chips, LegalActions, PlayerAction, SessionEnd};

use crate::hands::{HandAsk, HandPlay};
use crate::rules::RulesView;
use crate::session::{TableCommand, CardSession, TableGame, WayOut};
use crate::skin::TableSkin;
use crate::view::{amount_text, TableView};
use crate::viewer::{InView, TableViewer};
use crate::TableOwned;

/// What a viewer has set and not yet done: the raise that its bar offers, as
/// a street total, or the card that it has marked (on the viewer's entity).
#[derive(Component, Default, Clone, Copy, Debug)]
pub struct BetSize {
    pub to: Chips,
    /// The turn it was set for: reset at each new turn.
    pub turn: Option<(u32, Chips, Chips)>,
    /// Pot-sized presets round to this (the big blind).
    pub unit: Chips,
    /// The marked card of the hero's hand, in a game of hands.
    pub mark: usize,
    /// The hero is asked for a card to throw, and `mark` was set for it.
    pub(crate) marking: bool,
}

impl BetSize {
    /// Move by `steps` big blinds, inside the legal bounds.
    pub fn nudge(&mut self, legal: &LegalActions, big_blind: Chips, steps: i64) {
        let Some(r) = legal.raise else { return };
        let to = (i64::from(self.to) + steps * i64::from(big_blind)).clamp(i64::from(r.min_to), i64::from(r.max_to));
        self.to = to as Chips;
    }

    pub fn preset(&mut self, legal: &LegalActions, preset: Preset) {
        let Some(r) = legal.raise else { return };
        let call_total = legal.current_bet;
        let pot_after_call = legal.pot + legal.to_call;
        let to = match preset {
            Preset::Min => r.min_to,
            Preset::HalfPot => call_total + pot_after_call / 2,
            Preset::Pot => call_total + pot_after_call,
            Preset::Max => r.max_to,
        };
        self.to = match preset {
            Preset::Min | Preset::Max => to,
            _ => round_to(to, self.unit),
        }
        .clamp(r.min_to, r.max_to);
    }
}

/// `amount` to the nearest multiple of `unit`: sizes a person would choose.
fn round_to(amount: Chips, unit: Chips) -> Chips {
    if unit <= 1 {
        return amount;
    }
    (amount + unit / 2) / unit * unit
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Preset {
    Min,
    HalfPot,
    Pot,
    Max,
}

/// What a control does.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Control {
    Fold,
    CheckCall,
    Raise,
    AllIn,
    Less,
    More,
    Preset(Preset),
    Speed,
    Skip,
    Leave,
    Close,
    /// The human's character's face set on or off (Scout's poker face).
    Face,
    /// Look at one's own cards, where they rest face down ([`crate::peek`]).
    /// It acts while it is held, so no press gives it.
    Peek,
    /// Turn up the next card of one's own pile, in a game of piles.
    TurnUp,
    /// Draw from the stock, or take the thrown card, in a game of hands.
    DrawCard,
    TakeThrown,
    /// Throw the marked card; and lay the hand down with it.
    ThrowCard,
    LayDown,
    /// Mark the card to the left or to the right.
    MarkLeft,
    MarkRight,
    /// Go on, when the game waits for the player to have looked.
    GoOn,
    /// Ask for the host's menu.
    Menu,
    /// The open rules: a page back, a page on, and closed ([`crate::rules`]).
    PageBack,
    PageOn,
    CloseRules,
}

impl Control {
    /// Whether the control can act now: the bet controls at the player's
    /// turn, skip while the session runs, close once it is over.
    pub fn applies(self, view: &TableView) -> bool {
        let (my_turn, over, ask) = (view.hero_turn.is_some(), view.session_over.is_some(), view.hand_ask());
        match self {
            Control::TurnUp => view.hero_turns_up,
            Control::DrawCard | Control::TakeThrown => ask == Some(&HandAsk::Draw),
            Control::ThrowCard | Control::MarkLeft | Control::MarkRight => matches!(ask, Some(HandAsk::Throw { .. })),
            Control::LayDown => matches!(ask, Some(HandAsk::Throw { lay_down, .. }) if lay_down.contains(&true)),
            Control::GoOn => matches!(ask, Some(HandAsk::GoOn(_))),
            Control::Fold | Control::CheckCall | Control::Raise | Control::AllIn | Control::Less | Control::More | Control::Preset(_) => my_turn,
            Control::Skip => !over && view.hands.is_none(),
            Control::Close => over,
            Control::Speed | Control::Leave | Control::Face | Control::Menu => true,
            Control::PageBack | Control::PageOn | Control::CloseRules => true,
            Control::Peek => false,
        }
    }
}

#[derive(Component)]
pub(crate) struct ActionBar;

/// The face set's button, by the human's name plate: only for a character
/// that has a face set.
#[derive(Component)]
pub(crate) struct FaceButton;

#[derive(Component)]
pub(crate) struct SizerRow;

/// The bar's row of action buttons: a column in a narrow view.
#[derive(Component)]
pub(crate) struct ButtonRow;

/// An action button, and its width in the row.
#[derive(Component, Clone, Copy)]
pub(crate) struct BarButton(f32);

/// The amount in the bet sizer.
#[derive(Component)]
pub(crate) struct AmountBox;

/// An action button's size in the column: short, its key hint left out.
const COLUMN_BUTTON: Vec2 = Vec2::new(170.0, 44.0);
/// An action button's height in the row.
const ROW_BUTTON_HEIGHT: f32 = 64.0;
/// The bar's width as a row, with its margins, at scale 1.
const ROW_WIDTH: f32 = 130.0 + 170.0 + 190.0 + 130.0 + 4.0 * 10.0 + 24.0;

#[derive(Component)]
pub(crate) struct ResultPanel;

#[derive(Component, Clone, Copy)]
pub(crate) enum ControlText {
    Label(Control),
    Amount,
    Title,
    Detail,
}

/// A control panel that grows and shrinks with the view, as the table does,
/// and keeps its `corner` (-1 to 1 on each axis, y down) where it is.
#[derive(Component, Clone, Copy)]
pub(crate) struct ViewScaled {
    pub corner: Vec2,
}

/// A button's key or pad button: too small to read on a small screen, where
/// it is left out. [`crate::prompts`] fills it.
#[derive(Component)]
pub(crate) struct KeyHint;

/// The design view: the controls are drawn for 1280 by 720 pixels, which
/// show the 1920 by 1080 canvas.
const DESIGN_VIEW: Vec2 = Vec2::new(1280.0, 720.0);

/// Scale each viewer's controls as its table is drawn (pixels for each
/// canvas unit, against the design view's), so that the bar keeps its size
/// beside the cards, and smaller in a short view; and where the bar's row
/// does not fit beside the hero's cards, make it a column with the short
/// sizer (the presets stay on their keys).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn scale_controls(
    viewers: Query<(&TableViewer, &crate::layout::TableLayout)>,
    cameras: Query<&Camera>,
    mut panels: Query<(&ViewScaled, &mut UiTransform, &InView)>,
    mut hints: Query<(&mut Node, &InView), (With<KeyHint>, Without<ButtonRow>, Without<BarButton>, Without<Control>)>,
    mut rows: Query<(&mut Node, &InView), (With<ButtonRow>, Without<KeyHint>, Without<BarButton>, Without<Control>)>,
    mut buttons: Query<(&mut Node, &BarButton, &Control, &InView), (Without<KeyHint>, Without<ButtonRow>)>,
    mut presets: Query<(&mut Node, &Control, &InView), (Without<KeyHint>, Without<ButtonRow>, Without<BarButton>, Without<AmountBox>)>,
    mut amounts: Query<(&mut Node, &InView), (With<AmountBox>, Without<KeyHint>, Without<ButtonRow>, Without<BarButton>, Without<Control>)>,
) {
    let fit = |in_view: &InView| {
        let (viewer, layout) = viewers.get(in_view.0).ok()?;
        let view = cameras.get(viewer.camera).ok()?.logical_viewport_size()?;
        // Pixels for each unit: a fixed layout's frame may not have the
        // view's shape, and the lens then shows more on the longer side.
        let units = (view / layout.frame).min_element();
        // As the table is drawn; and in a short view, shorter, so that the
        // column stays under the far seats.
        let s = (units * crate::layout::CANVAS.x / DESIGN_VIEW.x).min(view.y / DESIGN_VIEW.y * 1.2).clamp(0.62, 1.4);
        let column = layout.room_beside_hand() * units < ROW_WIDTH * s;
        Some((s, column))
    };
    let scale = |in_view: &InView| fit(in_view).map(|(s, _)| s);
    let column = |in_view: &InView| fit(in_view).map(|(_, c)| c);
    for (mut node, in_view) in &mut rows {
        let Some(column) = column(in_view) else { continue };
        let direction = if column { FlexDirection::Column } else { FlexDirection::Row };
        if node.flex_direction != direction {
            node.flex_direction = direction;
        }
    }
    for (mut node, width, control, in_view) in &mut buttons {
        // The end panel's button is not in the bar.
        let Some(column) = column(in_view).filter(|_| *control != Control::Close) else { continue };
        let want = if column { (Val::Px(COLUMN_BUTTON.x), Val::Px(COLUMN_BUTTON.y)) } else { (Val::Px(width.0), Val::Px(ROW_BUTTON_HEIGHT)) };
        if (node.width, node.height) != want {
            (node.width, node.height) = want;
        }
    }
    // The column's sizer is as wide as the column: its presets are left out
    // and its steps and amount are narrower.
    for (mut node, control, in_view) in &mut presets {
        let Some(column) = column(in_view) else { continue };
        match control {
            Control::Leave => {
                let Some(scale) = scale(in_view) else { continue };
                let size = (Val::Px(96.0 / scale.min(1.0)), Val::Px(48.0 / scale.min(1.0)));
                if (node.min_width, node.min_height) != size {
                    (node.min_width, node.min_height) = size;
                }
            }
            Control::Preset(_) => {
                let display = if column { Display::None } else { Display::Flex };
                if node.display != display {
                    node.display = display;
                }
            }
            Control::Less | Control::More => {
                let want = Val::Px(if column { 40.0 } else { 58.0 });
                if node.min_width != want {
                    node.min_width = want;
                }
            }
            _ => {}
        }
    }
    for (mut node, in_view) in &mut amounts {
        let Some(column) = column(in_view) else { continue };
        let want = Val::Px(if column { 72.0 } else { 110.0 });
        if node.min_width != want {
            node.min_width = want;
        }
    }
    for (mut node, in_view) in &mut hints {
        let Some(s) = scale(in_view) else { continue };
        let display = if s < 0.85 { Display::None } else { Display::Flex };
        if node.display != display {
            node.display = display;
        }
    }
    for (scaled, mut transform, in_view) in &mut panels {
        let Some(s) = scale(in_view) else { continue };
        // A node scales about its centre; this shift (in its own size) puts
        // the corner back.
        let shift = scaled.corner * (1.0 - s) * 50.0;
        let want = UiTransform { scale: Vec2::splat(s), translation: Val2::percent(shift.x, shift.y), ..default() };
        if *transform != want {
            *transform = want;
        }
    }
}

/// Build each viewer's controls, drawn by its camera.
pub(crate) fn build_controls(
    mut commands: Commands,
    viewers: Query<(Entity, &TableViewer, &crate::layout::TableLayout), Added<TableViewer>>,
    session: Option<Res<CardSession>>,
    skin: Option<Res<TableSkin>>,
) {
    let (Some(skin), Some(session)) = (skin, session) else { return };
    for (viewer, seen_by, layout) in &viewers {
        build_view_controls(&mut commands, &skin, &session.spec, viewer, seen_by, layout);
    }
}

fn build_view_controls(commands: &mut Commands, skin: &TableSkin, spec: &crate::CardSessionSpec, viewer: Entity, seen_by: &TableViewer, layout: &crate::layout::TableLayout) {
    let game = &spec.game;
    let camera = seen_by.camera;
    let mine = InView(viewer);
    // The bar is on the hero's side of the table, beyond its cards.
    let right = layout.hero_corner == crate::layout::HeroCorner::NearLeft;
    let bar_x: fn(Val) -> Node = if right { |v| Node { right: v, ..default() } } else { |v| Node { left: v, ..default() } };
    let (bar_corner, bar_align) = if right { (1.0, AlignItems::FlexEnd) } else { (-1.0, AlignItems::FlexStart) };
    let face_x: fn(Val) -> Node = if right { |v| Node { left: v, ..default() } } else { |v| Node { right: v, ..default() } };
    let p = skin.palette.clone();
    let font = skin.display_font.clone();
    let text = move |s: &str, size: f32, color: Color| {
        (Text::new(s), TextFont { font: font.clone(), font_size: size.into(), ..default() }, TextColor(color))
    };
    let hint = |control: Control, size: f32| crate::prompts::hint(control, mine, text("", size, p.plate_dim), size);
    let button = |control: Control, label: &str, color: Color, width: f32| {
        (
            control,
            mine,
            Button,
            BarButton(width),
            Node {
                width: Val::Px(width),
                height: Val::Px(ROW_BUTTON_HEIGHT),
                margin: UiRect::all(Val::Px(5.0)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(color),
            BorderColor::from(p.plate_edge),
            children![
                (ControlText::Label(control), mine, text(label, 24.0, p.button_text)),
                hint(control, 14.0),
            ],
        )
    };
    let small = |control: Control, label: &str| {
        (
            control,
            mine,
            Button,
            Node {
                min_width: Val::Px(58.0),
                height: Val::Px(40.0),
                margin: UiRect::all(Val::Px(3.0)),
                padding: UiRect::horizontal(Val::Px(10.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(9.0)),
                ..default()
            },
            BackgroundColor(p.button),
            BorderColor::from(p.plate_edge.with_alpha(0.7)),
            children![(ControlText::Label(control), mine, text(label, 19.0, p.button_text))],
        )
    };

    // The bar: bottom right, above the player's cards' right side.
    let bar = || {
        (
            TableOwned,
            mine,
            UiTargetCamera(camera),
            ActionBar,
            ViewScaled { corner: Vec2::new(bar_corner, 1.0) },
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(20.0),
                flex_direction: FlexDirection::Column,
                align_items: bar_align,
                ..bar_x(Val::Px(24.0))
            },
            Visibility::Hidden,
        )
    };
    let holdem = *game == TableGame::Holdem;
    if let (TableGame::Piles { turn_up }, true) = (game, seen_by.seat.is_some()) {
        commands.spawn((
            bar(),
            children![(
                ButtonRow,
                mine,
                Node { flex_direction: FlexDirection::Row, ..default() },
                children![button(Control::TurnUp, turn_up, p.raise, 230.0)],
            )],
        ));
    }
    if seen_by.seat.is_some() && *game == TableGame::Hands {
        commands.spawn((
            bar(),
            children![(
                ButtonRow,
                mine,
                Node { flex_direction: FlexDirection::Row, ..default() },
                children![
                    button(Control::DrawCard, "Draw", p.button, 170.0),
                    button(Control::TakeThrown, "Take", p.raise, 190.0),
                    button(Control::LayDown, "Lay down", p.raise, 170.0),
                    button(Control::ThrowCard, "Throw", p.button, 180.0),
                    button(Control::GoOn, "Go on", p.button, 230.0),
                ],
            )],
        ));
    }
    if seen_by.seat.is_some() && holdem {
        commands.spawn((
            bar(),
            children![
                (
                    SizerRow,
                    mine,
                    Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, ..default() },
                    children![
                        small(Control::Preset(Preset::Min), "Min"),
                        small(Control::Preset(Preset::HalfPot), "1/2 Pot"),
                        small(Control::Preset(Preset::Pot), "Pot"),
                        small(Control::Less, "-"),
                        (
                            AmountBox,
                            mine,
                            Node {
                                min_width: Val::Px(110.0),
                                height: Val::Px(40.0),
                                margin: UiRect::all(Val::Px(3.0)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border_radius: BorderRadius::all(Val::Px(9.0)),
                                ..default()
                            },
                            BackgroundColor(p.plate),
                            children![(ControlText::Amount, mine, text("", 24.0, p.gold))],
                        ),
                        small(Control::More, "+"),
                    ],
                ),
                (
                    ButtonRow,
                    mine,
                    Node { flex_direction: FlexDirection::Row, ..default() },
                    children![
                        button(Control::Fold, "Fold", p.fold, 130.0),
                        button(Control::CheckCall, "Check", p.button, 170.0),
                        button(Control::Raise, "Raise", p.raise, 190.0),
                        button(Control::AllIn, "All In", Color::srgb(0.42, 0.22, 0.1), 130.0),
                    ],
                ),
            ],
        ));
    }
    commands.spawn((
        TableOwned,
        mine,
        UiTargetCamera(camera),
        ViewScaled { corner: Vec2::new(1.0, -1.0) },
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(16.0),
            top: Val::Px(14.0),
            flex_direction: FlexDirection::Row,
            ..default()
        },
    )).with_children(|row| {
        if spec.paced {
            row.spawn(small(Control::Speed, "1×"));
            row.spawn(small(Control::Skip, "Skip >>"));
        }
        if spec.way_out == WayOut::HostMenu {
            row.spawn(small(Control::Menu, "Menu"));
        }
        row.spawn((
            Control::Leave, mine, Button,
            Node {
                min_width: Val::Px(96.0),
                min_height: Val::Px(48.0),
                margin: UiRect::all(Val::Px(3.0)),
                padding: UiRect::horizontal(Val::Px(10.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(9.0)),
                ..default()
            },
            BackgroundColor(p.button),
            children![
                (ControlText::Label(Control::Leave), mine, text("Leave", 19.0, p.button_text)),
                hint(Control::Leave, 16.0),
            ],
        ));
    });
    // A game with no bluff has no use for a poker face.
    if holdem && seen_by.seat.is_some() {
        // In the hero's corner, beside its name plate.
        commands.spawn((
            TableOwned,
            mine,
            UiTargetCamera(camera),
            ViewScaled { corner: Vec2::new(-bar_corner, 1.0) },
            Node { position_type: PositionType::Absolute, bottom: Val::Px(8.0), ..face_x(Val::Px(10.0)) },
            children![(
                FaceButton,
                Control::Face,
                mine,
                Button,
                Node {
                    height: Val::Px(48.0),
                    padding: UiRect::horizontal(Val::Px(12.0)),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(9.0)),
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(p.button),
                BorderColor::from(p.plate_edge.with_alpha(0.7)),
                children![
                    (ControlText::Label(Control::Face), mine, text("Poker face", 19.0, p.button_text)),
                    hint(Control::Face, 12.0),
                ],
            )],
        ));
    }
    commands.spawn((
        TableOwned,
        mine,
        UiTargetCamera(camera),
        ResultPanel,
        // Where the action bar was: the characters' faces stay in view for
        // their last reactions.
        ViewScaled { corner: Vec2::new(bar_corner, 1.0) },
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(20.0),
            width: Val::Px(440.0),
            padding: UiRect::all(Val::Px(14.0)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(3.0)),
            border_radius: BorderRadius::all(Val::Px(18.0)),
            ..bar_x(Val::Px(24.0))
        },
        BackgroundColor(p.plate.with_alpha(0.96)),
        BorderColor::from(p.gold),
        Visibility::Hidden,
        children![
            (ControlText::Title, mine, text("", 34.0, p.gold)),
            (ControlText::Detail, mine, text("", 22.0, p.plate_text), Node { margin: UiRect::vertical(Val::Px(6.0)), ..default() }),
            button(Control::Close, "Leave the table", p.button, 260.0),
        ],
    ));
}

fn hands_played(n: u32) -> String {
    format!("{n} hand{} played", if n == 1 { "" } else { "s" })
}

/// Show each viewer's bar at its turn, with the right words on it.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn update_controls(
    mut viewers: Query<(Entity, &TableView, &mut BetSize, &LeaveAsked), With<TableViewer>>,
    time: Res<Time<Real>>,
    session: Option<Res<CardSession>>,
    clock: Res<crate::motion::PresentationClock>,
    director: Res<crate::director::Director>,
    mut bars: Query<(&mut Visibility, &InView), (With<ActionBar>, Without<ResultPanel>, Without<SizerRow>)>,
    mut sizers: Query<(&mut Visibility, &InView), (With<SizerRow>, Without<ActionBar>, Without<ResultPanel>)>,
    mut panels: Query<(&mut Visibility, &InView), (With<ResultPanel>, Without<ActionBar>, Without<SizerRow>)>,
    mut texts: Query<(&ControlText, &mut Text, &InView)>,
    mut buttons: Query<(&Control, &Interaction, &mut BackgroundColor, &mut Node, &InView)>,
    skin: Option<Res<TableSkin>>,
    puppets: Query<&crate::puppet::Puppet>,
    library: Option<Res<crate::puppet::PuppetLibrary>>,
) {
    let (Some(session), Some(skin)) = (session, skin) else { return };
    let p = &skin.palette;
    for (viewer, view, mut bet, leave) in &mut viewers {
        let turn = view.hero_turn;
        // The hero's character, if its sheet has a face set: is it on?
        let face = puppets.iter().find(|pp| Some(pp.seat) == view.hero).and_then(|pp| {
            let sheet = library.as_ref()?.0.get(&pp.key)?;
            (!sheet.faces.is_empty()).then_some(pp.face_wanted.is_some())
        });
        if let Some(legal) = turn {
            let key = (view.hand, legal.current_bet, legal.stack);
            if bet.turn != Some(key) {
                bet.turn = Some(key);
                // Start at a raise of about two thirds of the pot, a common size.
                let pot_after_call = legal.pot + legal.to_call;
                bet.unit = session.spec.stakes.big_blind;
                bet.to = legal
                    .raise
                    .map_or(0, |r| round_to(legal.current_bet + pot_after_call * 2 / 3, bet.unit).clamp(r.min_to, r.max_to));
                if legal.raise.is_some() && legal.raise_is_bet && legal.current_bet == 0 {
                    bet.to = bet.to.max(session.spec.stakes.big_blind);
                }
            }
        }
        let throws = matches!(view.hand_ask(), Some(HandAsk::Throw { .. }));
        if throws != bet.marking {
            bet.marking = throws;
            if let Some(HandAsk::Throw { may, .. }) = view.hand_ask() {
                // The host puts the dearest loose card last.
                bet.mark = may.iter().rposition(|may| *may).unwrap_or(0);
            }
        }
        let show = |shown: bool| if shown { Visibility::Inherited } else { Visibility::Hidden };
        for (mut v, _) in bars.iter_mut().filter(|(_, v)| v.0 == viewer) {
            *v = show(turn.is_some() || view.hero_turns_up || view.hand_ask().is_some());
        }
        for (mut v, _) in sizers.iter_mut().filter(|(_, v)| v.0 == viewer) {
            *v = show(turn.is_some_and(|l| l.raise.is_some_and(|r| r.min_to < r.max_to)));
        }
        for (mut v, _) in panels.iter_mut().filter(|(_, v)| v.0 == viewer) {
            *v = show(view.session_over.is_some() && director.idle());
        }
        for (which, mut text, _) in texts.iter_mut().filter(|(.., v)| v.0 == viewer) {
            let want = match which {
                ControlText::Label(Control::CheckCall) => match turn {
                    Some(l) if l.can_check => "Check".to_owned(),
                    Some(l) if l.to_call >= l.stack => format!("Call {} (all in)", amount_text(l.to_call)),
                    Some(l) => format!("Call {}", amount_text(l.to_call)),
                    None => continue,
                },
                ControlText::Label(Control::Raise) => match turn {
                    Some(l) if l.raise.is_some() => {
                        let word = if l.raise_is_bet { "Bet" } else { "Raise to" };
                        format!("{word} {}", amount_text(bet.to))
                    }
                    Some(_) => "Raise".to_owned(),
                    None => continue,
                },
                ControlText::Label(Control::TakeThrown) => match view.hands.as_ref().and_then(|table| table.thrown.last()) {
                    Some(card) => format!("Take {}", card.rank.face()),
                    None => continue,
                },
                ControlText::Label(Control::ThrowCard) => match view.hero_card(bet.mark) {
                    Some(card) => format!("Throw {}", card.rank.face()),
                    None => continue,
                },
                ControlText::Label(Control::GoOn) => match view.hand_ask() {
                    Some(HandAsk::GoOn(words)) => words.clone(),
                    _ => continue,
                },
                ControlText::Label(Control::Leave) => {
                    let playing = view.hero.and_then(|seat| view.seats.get(seat))
                        .is_some_and(|seat| seat.in_hand && !seat.folded);
                    if time.elapsed_secs_f64() >= leave.until || view.session_over.is_some() {
                        "Leave"
                    } else if session.spec.game == TableGame::Holdem && playing && view.pot_total() > 0 {
                        "Fold and leave? Press again"
                    } else {
                        "Leave? Press again"
                    }.to_owned()
                }
                ControlText::Label(Control::Speed) => format!("{}×", clock.speed.round() as u32),
                ControlText::Label(Control::Face) => if face == Some(true) { "Show face" } else { "Poker face" }.to_owned(),
                ControlText::Amount => amount_text(bet.to),
                ControlText::Title => match view.session_over.as_ref().map(|o| &o.end) {
                    Some(SessionEnd::LastStanding { winner }) if Some(*winner) == view.hero => "You cleaned out the table!".to_owned(),
                    Some(SessionEnd::LastStanding { winner }) => format!("{} takes the table", view.seats[*winner].name),
                    Some(SessionEnd::HeroesBusted) => "You're out of chips".to_owned(),
                    Some(SessionEnd::Left { seat }) if Some(*seat) == view.hero => "You leave the table".to_owned(),
                    Some(SessionEnd::Left { seat }) => format!("{} leaves the table", view.seats[*seat].name),
                    Some(SessionEnd::TargetReached { seat }) if Some(*seat) == view.hero => "You hit your mark".to_owned(),
                    Some(SessionEnd::TargetReached { seat }) => format!("{} hits the mark", view.seats[*seat].name),
                    Some(SessionEnd::HandLimit) => "Last hand dealt".to_owned(),
                    None => continue,
                },
                ControlText::Detail => match (&view.session_over, view.hero) {
                    (Some(outcome), Some(hero)) => {
                        let start = session.spec.seats[hero].stack;
                        let now = outcome.stacks[hero];
                        let delta = i64::from(now) - i64::from(start);
                        format!(
                            "{}.\nYou {} {} chips.",
                            hands_played(outcome.hands_played),
                            if delta >= 0 { "won" } else { "lost" },
                            amount_text(delta.unsigned_abs() as Chips)
                        )
                    }
                    (Some(outcome), None) => format!("{}.", hands_played(outcome.hands_played)),
                    _ => continue,
                },
                _ => continue,
            };
            if text.0 != want {
                text.0 = want;
            }
        }
        for (control, interaction, mut color, mut node, _) in buttons.iter_mut().filter(|(.., v)| v.0 == viewer) {
            let allowed = match (control, turn) {
                (Control::AllIn, Some(l)) => l.allows(PlayerAction::AllIn) && l.stack > l.to_call,
                (Control::Raise, Some(l)) => l.raise.is_some(),
                (Control::Fold, Some(l)) => !l.can_check,
                (Control::Face, _) => face.is_some() && view.session_over.is_none(),
                (Control::Speed | Control::Skip, _) => session.spec.paced,
                (Control::LayDown, _) => matches!(view.hand_ask(), Some(HandAsk::Throw { lay_down, .. }) if lay_down.get(bet.mark) == Some(&true)),
                (Control::DrawCard | Control::TakeThrown | Control::ThrowCard | Control::GoOn, _) => control.applies(view),
                _ => true,
            };
            node.display = if allowed { Display::Flex } else { Display::None };
            let base = match control {
                Control::Fold => p.fold,
                Control::Raise | Control::TakeThrown | Control::LayDown => p.raise,
                Control::AllIn => Color::srgb(0.42, 0.22, 0.1),
                _ => p.button,
            };
            color.0 = match interaction {
                Interaction::Pressed => base.mix(&Color::WHITE, 0.25),
                Interaction::Hovered => base.mix(&p.button_hover, 0.5).mix(&Color::WHITE, 0.08),
                Interaction::None => base,
            };
        }
    }
}

/// Clicks and taps on the controls, for the viewer each belongs to.
pub(crate) fn press_controls(
    pressed: Query<(&Control, &Interaction, &InView), Changed<Interaction>>,
    mut viewers: Query<(&TableView, &mut BetSize, &mut RulesView, &mut LeaveAsked)>,
    time: Res<Time<Real>>,
    session: Option<Res<CardSession>>,
    mut orders: MessageWriter<TableCommand>,
    mut used: MessageWriter<crate::ControlUsed>,
    clock: Res<crate::motion::PresentationClock>,
) {
    let Some(session) = session else { return };
    for (control, interaction, in_view) in &pressed {
        let Ok((view, mut bet, mut rules, mut leave)) = viewers.get_mut(in_view.0) else { continue };
        if *interaction != Interaction::Pressed || !control.applies(view) {
            continue;
        }
        // Open rules cover the table: only their own controls act.
        if rules.is_open() {
            if rules.press(*control, session.spec.rules.len()) {
                used.write(crate::ControlUsed(*control));
            }
            continue;
        }
        used.write(crate::ControlUsed(*control));
        if let Some(order) = leave.press(*control, view, &mut bet, &session.spec, clock.speed, time.elapsed_secs_f64()) {
            orders.write(order);
        }
    }
}

/// Each viewer confirms independently, even when two players share a table.
#[derive(Component, Default)]
pub(crate) struct LeaveAsked {
    until: f64,
}

impl LeaveAsked {
    pub(crate) fn press(&mut self, control: Control, view: &TableView, bet: &mut BetSize,
        spec: &crate::CardSessionSpec, speed: f32, now: f64) -> Option<TableCommand> {
        let armed = now < std::mem::take(&mut self.until);
        if !spec.paced && matches!(control, Control::Speed | Control::Skip) {
            return None;
        }
        let big_blind = spec.stakes.big_blind;
        let turn = view.hero_turn;
        let act = |l: LegalActions, action: PlayerAction| TableCommand::Act { seat: l.seat, action };
        match control {
            Control::Fold => turn.map(|l| act(l, PlayerAction::Fold)),
            Control::CheckCall => turn.map(|l| act(l, if l.can_check { PlayerAction::Check } else { PlayerAction::Call })),
            Control::Raise => turn.and_then(|l| l.clamp_raise(bet.to).map(|raise| act(l, raise))),
            Control::AllIn => turn.filter(|l| l.allows(PlayerAction::AllIn)).map(|l| act(l, PlayerAction::AllIn)),
            Control::Less => {
                if let Some(l) = turn {
                    bet.nudge(&l, big_blind, -1);
                }
                None
            }
            Control::More => {
                if let Some(l) = turn {
                    bet.nudge(&l, big_blind, 1);
                }
                None
            }
            Control::Preset(preset) => {
                if let Some(l) = turn {
                    bet.preset(&l, preset);
                }
                None
            }
            Control::Speed => Some(TableCommand::SetSpeed(match speed.round() as u32 {
                1 => 2.0,
                2 => 4.0,
                _ => 1.0,
            })),
            Control::TurnUp => view.hero.map(|seat| TableCommand::TurnUp { seat }),
            Control::DrawCard | Control::TakeThrown | Control::ThrowCard | Control::LayDown | Control::GoOn => {
                let play = match control {
                    Control::DrawCard => HandPlay::Draw,
                    Control::TakeThrown => HandPlay::TakeThrown,
                    Control::GoOn => HandPlay::GoOn,
                    _ => {
                        let Some(HandAsk::Throw { may, lay_down }) = view.hand_ask() else { return None };
                        let lay = control == Control::LayDown;
                        let allowed = if lay { lay_down } else { may };
                        let card = view.hero_card(bet.mark).filter(|_| allowed.get(bet.mark) == Some(&true))?;
                        HandPlay::Throw { card, lay_down: lay }
                    }
                };
                view.hero.map(|seat| TableCommand::Hand { seat, play })
            }
            Control::MarkLeft | Control::MarkRight => {
                if let Some(HandAsk::Throw { may, .. }) = view.hand_ask() {
                    let step = if control == Control::MarkLeft { may.len() - 1 } else { 1 };
                    bet.mark = (bet.mark + step) % may.len();
                }
                None
            }
            Control::Skip => Some(TableCommand::Skip),
            Control::Leave => {
                let seat = view.hero?;
                if view.session_over.is_some() && !spec.followed {
                    return Some(TableCommand::Close);
                }
                if view.session_over.is_none() && !armed {
                    self.until = now + 3.0;
                    return None;
                }
                Some(TableCommand::Leave { seat })
            },
            Control::Close => Some(TableCommand::Close),
            Control::Face => view.hero.map(|seat| TableCommand::ToggleFace { seat }),
            Control::Menu => view.hero.map(|seat| TableCommand::Menu { seat }),
            Control::Peek | Control::PageBack | Control::PageOn | Control::CloseRules => None,
        }
    }
}
