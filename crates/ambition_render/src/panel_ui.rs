//! The engine's drawer of open panels (`ambition_platformer2d_world::panels`).
//!
//! It reads [`PanelViews`] and presses with [`PanelPress`], and knows nothing
//! else about a panel, so a game can put its own drawer in its place. Each
//! panel stands in the part of the screen of its player, and the world goes on
//! behind it. The colours are those of the game's theme.

use ambition_characters::actor::character_catalog::CharacterCatalog;
use ambition_characters::control::{PlayerSlot, SeatActivityPresses};
use ambition_input::ParticipantId;
use ambition_platformer2d_world::panels::{PanelKind, PanelPress, PanelRowState, PanelRowView, PanelView, PanelViews};
use ambition_platformer2d_world::game_look::{EnginePart, EngineParts};
use ambition_platformer2d_world::ui_theme::{Ink, UiColors, UiThemes};
use bevy::prelude::*;

use crate::hud::pictures::EngineHudPictures;
use crate::ui_fonts::{UiFontWeight, UiFonts};
use crate::ui_surface::ParticipantSurface;

/// The most lines of rows that a panel shows; the others scroll.
const MOST_LINES: usize = 6;

/// The root of the panel of one player, by the number of its seat.
#[derive(Component)]
pub struct PanelRoot(pub u8);

/// A row of a drawn panel: a press on it takes it.
#[derive(Component)]
pub struct PanelRowButton {
    /// A shell menu has no seat. Its route takes the press.
    pub seat: Option<u8>,
    pub number: u16,
}

/// What the tree of one player was drawn from.
#[derive(Component, Clone, PartialEq)]
struct Drawn {
    view: PanelView,
    colors: UiColors,
    rect: Rect,
    /// The first line of rows that is shown.
    from: usize,
}

/// Who draws the open panels.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelDrawer {
    #[default]
    Engine,
    /// A plugin of the game, from [`PanelViews`].
    Game,
}

/// Draws each open panel. See [the module](self).
pub struct DefaultPanelPlugin;

impl Plugin for DefaultPanelPlugin {
    fn build(&self, app: &mut App) {
        crate::themed::picture_the_boxes::<PanelBox>(app);
        app.init_resource::<PanelViews>().init_resource::<PanelDrawer>().init_resource::<EngineHudPictures>().add_systems(
            Update,
            (press_the_rows, draw_panels)
                .chain()
                .after(ambition_input::InputSet::Consume)
                .run_if(|drawer: Res<PanelDrawer>| *drawer == PanelDrawer::Engine)
                .run_if(|views: Res<PanelViews>, roots: Query<(), With<PanelRoot>>| !views.0.is_empty() || !roots.is_empty()),
        );
    }
}

fn press_the_rows(rows: Query<(&PanelRowButton, &Interaction), Changed<Interaction>>, presses: Option<ResMut<SeatActivityPresses>>) {
    let Some(mut presses) = presses else { return };
    for (row, _) in rows.iter().filter(|(_, interaction)| **interaction == Interaction::Pressed) {
        if let Some(seat) = row.seat {
            presses.press(PlayerSlot(seat), PanelPress::Pick(row.number).press());
        }
    }
}

fn ink([r, g, b, a]: Ink) -> Color {
    Color::srgba(r, g, b, a)
}

/// The first line to show, so that the cursor's line is one of `shown`.
fn first_line(from: usize, cursor: usize, lines: usize, shown: usize) -> usize {
    let from = from.min(lines.saturating_sub(shown));
    if cursor < from { cursor } else if cursor >= from + shown { cursor + 1 - shown } else { from }
}

/// The space for the picture at the top of a card, in logical pixels.
pub type CardPainter<'a> = dyn Fn(&mut ChildSpawnerCommands, &PanelRowView, f32) + 'a;

/// Draw a panel on a gameplay surface or a menu camera.
#[derive(bevy::ecs::system::SystemParam)]
pub struct PanelPainter<'w, 's> {
    themes: UiThemes<'w, 's>,
    fonts: Option<Res<'w, UiFonts>>,
    engine: Option<Res<'w, EngineHudPictures>>,
    assets: Option<Res<'w, AssetServer>>,
    content: Option<Res<'w, ambition_sprite_sheet::SpriteContent>>,
}

impl PanelPainter<'_, '_> {
    fn brush(&self, colors: UiColors, size: f32) -> Brush<'_> {
        Brush { colors, size, fonts: self.fonts.as_deref(), engine: self.engine.as_deref(),
            assets: self.assets.as_deref(), content: self.content.as_deref(), cards: None, exit: None }
    }

    /// Put a list row in a menu that owns its scroll window and controls.
    /// The caller can put a symbol after the words, in the same ink.
    pub fn list_row(
        &self, parent: &mut ChildSpawnerCommands, row: &PanelRowView, height: f32,
        selected: bool, hovered: bool, button: impl Bundle,
        badge: impl FnOnce(&mut ChildSpawnerCommands, Color),
    ) {
        let mut colors = self.themes.here().colors;
        if hovered && !selected {
            colors.row = std::array::from_fn(|i| colors.row[i] * 0.75 + colors.cursor[i] * 0.25);
        }
        let brush = self.brush(colors, height / 3.25);
        parent.spawn(Node { min_height: Val::Px(height), flex_shrink: 0., ..default() }).with_children(|line| {
            draw_row(line, button, PanelKind::List, row, selected, &brush, badge);
        });
    }

    /// The route owns its camera and reads [`PanelRowButton`] with no seat.
    /// A game can paint the cards with parts from its own atlas.
    pub fn menu(&self, parent: &mut ChildSpawnerCommands, size: Vec2, view: &PanelView, exit: Option<&str>, cards: Option<&CardPainter<'_>>) {
        let em = (size.y / 23.).min(size.x / 35.).max(1.);
        let brush = Brush { cards, exit, ..self.brush(self.themes.host().colors, em) };
        let columns = view.kind.columns(view.rows.len());
        let from = first_line(0, view.cursor / columns, view.rows.len().div_ceil(columns), lines_shown(view.kind));
        draw_box(parent, None, view, from, &brush);
    }
}

/// What the words and pictures of a panel are drawn with.
struct Brush<'a> {
    colors: UiColors,
    /// The size of plain words.
    size: f32,
    fonts: Option<&'a UiFonts>,
    engine: Option<&'a EngineHudPictures>,
    cards: Option<&'a CardPainter<'a>>,
    exit: Option<&'a str>,
    assets: Option<&'a AssetServer>,
    content: Option<&'a ambition_sprite_sheet::SpriteContent>,
}

impl Brush<'_> {
    fn words(&self, text: impl Into<String>, scale: f32, weight: UiFontWeight, color: Ink) -> impl Bundle {
        let size = self.size * scale;
        let font = self.fonts.map_or_else(|| TextFont { font_size: FontSize::Px(size), ..default() }, |fonts| fonts.text_font(size, weight));
        (Text::new(text), font, TextColor(ink(color)), Pickable::IGNORE)
    }

    fn picture(&self, name: &str) -> Option<Handle<Image>> {
        self.engine.and_then(|engine| engine.get(name)).or_else(|| {
            let path = match self.content {
                Some(content) => ambition_sprite_sheet::baked_sheet_rons::current(content).image_path(name).unwrap_or(name).to_owned(),
                None => name.to_owned(),
            };
            Some(self.assets?.load(path))
        })
    }

    fn coins(&self, into: &mut ChildSpawnerCommands, count: String, scale: f32, color: Ink) {
        into.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(self.size * 0.3), flex_shrink: 0.0, ..default() }).with_children(|price| {
            if let Some(image) = self.picture("engine.coin") {
                let side = Val::Px(self.size * scale);
                price.spawn((Node { width: side, height: side, ..default() }, ImageNode::new(image), Pickable::IGNORE));
            }
            price.spawn(self.words(count, scale, UiFontWeight::Semibold, color));
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_panels(
    mut commands: Commands,
    views: Res<PanelViews>,
    parts: EngineParts,
    roots: Query<(Entity, &PanelRoot, &Drawn)>,
    surface: ParticipantSurface,
    painter: PanelPainter,
    catalog: Res<CharacterCatalog>,
) {
    let drawn = parts.draws_here(EnginePart::Panels);
    for (root, seat, _) in &roots {
        if !drawn || !views.0.iter().any(|(other, _)| *other == seat.0) {
            commands.entity(root).despawn();
        }
    }
    if !drawn {
        return;
    }
    let colors = painter.themes.here().colors;
    let peers: Vec<ParticipantId> = views.0.iter().map(|(seat, _)| ParticipantId(*seat)).collect();
    let fonts_changed = painter.fonts.as_ref().is_some_and(|fonts| fonts.is_changed());
    for (seat, view) in &views.0 {
        let before = roots.iter().find(|(_, root, _)| root.0 == *seat);
        // A player of another machine has no place on this screen.
        let Some(rect) = surface.menu_rect(ParticipantId(*seat), &peers) else {
            if let Some((root, ..)) = before {
                commands.entity(root).despawn();
            }
            continue;
        };
        let columns = view.kind.columns(view.rows.len());
        let lines = view.rows.len().div_ceil(columns);
        let from = before.map_or(0, |(_, _, drawn)| drawn.from);
        let now = Drawn { view: view.clone(), colors, rect, from: first_line(from, view.cursor / columns, lines, lines_shown(view.kind)) };
        if before.is_some_and(|(_, _, drawn)| *drawn == now) && !fonts_changed {
            continue;
        }
        if let Some((root, ..)) = before {
            commands.entity(root).despawn();
        }
        // The same share of a split view as of a whole one.
        let size = (rect.height() / 32.0).min(rect.width() / 44.0).clamp(9.0, 30.0);
        let brush = painter.brush(colors, size);
        let portrait = view.portrait.as_deref().and_then(|id| portrait_of(id, &catalog, &brush));
        draw_one(&mut commands, *seat, now, &surface, &brush, portrait);
    }
}

fn lines_shown(kind: PanelKind) -> usize {
    match kind {
        PanelKind::Cards => 2,
        PanelKind::List | PanelKind::Ask | PanelKind::Grid { .. } => MOST_LINES,
    }
}

/// The portrait of a character, and the part of its sheet.
fn portrait_of(id: &str, catalog: &CharacterCatalog, brush: &Brush) -> Option<ImageNode> {
    let portrait = catalog.portrait_ref(id)?;
    let sheets = ambition_sprite_sheet::baked_sheet_rons::current(brush.content?);
    let (_, frame) = sheets.portraits().resolve_still(&portrait.manifest, None, Some(&portrait.still_clip))?;
    let image = brush.assets?.load(sheets.image_path(&portrait.image)?.to_owned());
    Some(ImageNode { image, rect: Some(frame.into()), ..default() })
}

fn draw_one(commands: &mut Commands, seat: u8, drawn: Drawn, surface: &ParticipantSurface, brush: &Brush, portrait: Option<ImageNode>) {
    let (view, em) = (drawn.view.clone(), brush.size);
    let mut place = Node { align_items: AlignItems::Center, justify_content: JustifyContent::Center, column_gap: Val::Px(em), ..default() };
    surface.place(&mut place, drawn.rect);
    let from = drawn.from;
    let mut root = commands.spawn((
        PanelRoot(seat),
        Name::new(format!("panel {} of player {}", view.panel, seat + 1)),
        place,
        // Over the readouts, and under the dialogue box and the menus.
        ZIndex(44),
        Pickable::IGNORE,
        drawn,
    ));
    root.with_children(|root| {
        if let Some(portrait) = portrait {
            root.spawn((Node { height: Val::Px(em * 16.0), flex_shrink: 0.0, ..default() }, portrait, Pickable::IGNORE));
        }
        draw_box(root, Some(seat), &view, from, brush);
    });
}

/// The box of a panel, which the theme's picture goes on.
#[derive(Component)]
struct PanelBox;

fn draw_box(root: &mut ChildSpawnerCommands, seat: Option<u8>, view: &PanelView, from: usize, brush: &Brush) {
    let (colors, em) = (brush.colors, brush.size);
    let wide = !matches!(view.kind, PanelKind::List | PanelKind::Ask);
    root.spawn((
        Name::new("panel box"),
        PanelBox,
        Node {
            width: Val::Px(em * if wide { 32.0 } else { 26.0 }),
            max_width: Val::Percent(94.0),
            padding: UiRect::all(Val::Px(em * 0.9)),
            border: UiRect::all(Val::Px((em * 0.16).max(1.5))),
            border_radius: BorderRadius::all(Val::Px(em * 0.6)),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(em * 0.5),
            ..default()
        },
        BackgroundColor(ink(colors.panel)),
        BorderColor::all(ink(colors.panel_edge)),
    ))
    .with_children(|panel| fill_the_box(panel, seat, view, from, brush));
}

fn fill_the_box(panel: &mut ChildSpawnerCommands, seat: Option<u8>, view: &PanelView, from: usize, brush: &Brush) {
    let (colors, em) = (brush.colors, brush.size);
    let line = |gap: f32| Node { align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, column_gap: Val::Px(gap), ..default() };
    panel.spawn(line(em)).with_children(|head| {
        head.spawn(brush.words(view.title.clone(), 1.35, UiFontWeight::Semibold, colors.title));
        if let Some(purse) = view.purse {
            brush.coins(head, purse.to_string(), 1.1, colors.title);
        }
    });
    if !view.text.is_empty() {
        panel.spawn(brush.words(view.text.clone(), 1.0, UiFontWeight::Regular, colors.text));
    }
    let columns = view.kind.columns(view.rows.len());
    let shown = lines_shown(view.kind);
    let lines = view.rows.len().div_ceil(columns);
    for (index, rows) in view.rows.chunks(columns).enumerate().skip(from).take(shown) {
        panel.spawn(Node { column_gap: Val::Px(em * 0.5), ..default() }).with_children(|line| {
            for (at, row) in rows.iter().enumerate() {
                let button = PanelRowButton { seat, number: row.number };
                draw_row(line, button, view.kind, row, index * columns + at == view.cursor, brush, |_, _| {});
            }
            // The cells of a short last line keep their size.
            if !matches!(view.kind, PanelKind::Ask) {
                for _ in rows.len()..columns {
                    line.spawn(Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), ..default() });
                }
            }
        });
    }
    if let Some(exit) = brush.exit {
        let number = view.rows.len();
        let selected = view.cursor == number;
        let fill = if selected { colors.cursor } else { colors.row };
        let ink_color = if selected { colors.text_on_cursor } else { colors.text };
        panel.spawn((
            PanelRowButton { seat, number: number as u16 },
            Button,
            Node {
                align_self: AlignSelf::Center,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                min_width: Val::Px(6.0 * em),
                min_height: Val::Px((1.9 * em).max(44.0)),
                border_radius: BorderRadius::all(Val::Px(0.3 * em)),
                ..default()
            },
            BackgroundColor(ink(fill)),
        )).with_children(|button| {
            button.spawn(brush.words(exit.to_owned(), 0.94, UiFontWeight::Semibold, ink_color));
        });
        return;
    }
    // What the player reads about the row under the cursor, in a line that is
    // always there, so that the rows do not move.
    let current = view.rows.get(view.cursor);
    let (words, color) = match current.map(|row| (&row.state, row)) {
        Some((PanelRowState::Off(why), _)) => (why.clone(), colors.text_dim),
        Some((_, row)) if !matches!(view.kind, PanelKind::List | PanelKind::Cards) => (row.detail.clone(), colors.text_dim),
        _ => (String::new(), colors.text_dim),
    };
    let more = if lines > shown { format!("{} / {}", view.cursor + 1, view.rows.len()) } else { String::new() };
    panel.spawn(Node { min_height: Val::Px(em * 1.2), ..line(em) }).with_children(|foot| {
        foot.spawn(brush.words(words, 0.9, UiFontWeight::Regular, color));
        foot.spawn(brush.words(more, 0.9, UiFontWeight::Regular, colors.text_dim));
    });
}

fn draw_row(
    line: &mut ChildSpawnerCommands, button: impl Bundle, kind: PanelKind, row: &PanelRowView,
    cursor: bool, brush: &Brush, badge: impl FnOnce(&mut ChildSpawnerCommands, Color),
) {
    let (colors, em) = (brush.colors, brush.size);
    let off = row.state != PanelRowState::Open;
    let fill = if cursor { colors.cursor } else if off { colors.row_off } else { colors.row };
    let words = if cursor { colors.text_on_cursor } else if off { colors.text_dim } else { colors.text };
    let low = |mut color: Ink| {
        color[3] *= 0.8;
        color
    };
    let list = kind == PanelKind::List;
    let picture = match kind {
        PanelKind::List => 1.9,
        PanelKind::Ask => 0.0,
        PanelKind::Grid { .. } => 3.0,
        PanelKind::Cards => 6.5,
    };
    line.spawn((
        button,
        Button,
        Name::new(format!("panel row {}", row.key)),
        Node {
            flex_grow: 1.0,
            flex_basis: Val::Px(0.0),
            min_height: Val::Px(em * 2.4),
            padding: UiRect::axes(Val::Px(em * 0.7), Val::Px(em * 0.35)),
            border: UiRect::all(Val::Px((em * 0.12).max(1.0))),
            border_radius: BorderRadius::all(Val::Px(em * 0.35)),
            flex_direction: if list { FlexDirection::Row } else { FlexDirection::Column },
            align_items: AlignItems::Center,
            justify_content: if list { JustifyContent::FlexStart } else { JustifyContent::Center },
            column_gap: Val::Px(em * 0.6),
            row_gap: Val::Px(em * 0.2),
            ..default()
        },
        BackgroundColor(ink(fill)),
        BorderColor::all(ink(if cursor { colors.cursor_bright } else { fill })),
    ))
    .with_children(|cell| {
        if let Some(paint) = brush.cards.filter(|_| kind == PanelKind::Cards) {
            let height = em * picture;
            cell.spawn((Node { width: Val::Percent(100.), height: Val::Px(height), flex_shrink: 0., ..default() }, Pickable::IGNORE))
                .with_children(|picture| paint(picture, row, height));
        } else if let Some(image) = row.icon.as_deref().filter(|_| picture > 0.0).and_then(|icon| brush.picture(icon)) {
            let mut image = ImageNode::new(image);
            image.color = Color::WHITE.with_alpha(if off { 0.45 } else { 1.0 });
            // The height is set, and the picture keeps its shape.
            cell.spawn((Node { height: Val::Px(em * picture), max_width: Val::Px(em * picture * 1.4), flex_shrink: 0.0, ..default() }, image, Pickable::IGNORE));
        }
        cell.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                flex_grow: if list { 1.0 } else { 0.0 },
                flex_basis: if list { Val::Px(0.0) } else { Val::Auto },
                align_items: if list { AlignItems::FlexStart } else { AlignItems::Center },
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|text| {
            text.spawn((brush.words(row.text.clone(), 1.0, UiFontWeight::Semibold, words), TextLayout::justify(if list { Justify::Left } else { Justify::Center })));
            if (list || kind == PanelKind::Cards) && !row.detail.is_empty() {
                text.spawn((brush.words(row.detail.clone(), 0.8, UiFontWeight::Regular, low(words)), TextLayout::justify(if list { Justify::Left } else { Justify::Center })));
            }
        });
        if let Some(left) = row.left.filter(|left| *left > 1) {
            cell.spawn(brush.words(format!("x{left}"), 0.85, UiFontWeight::Regular, low(words)));
        }
        if row.price != 0 {
            // A `+` is what the player gets.
            let coins = if row.price < 0 { format!("+{}", row.price.unsigned_abs()) } else { row.price.to_string() };
            brush.coins(cell, coins, 1.0, words);
        }
        badge(cell, ink(words));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_scroll_only_as_far_as_the_cursor_needs() {
        assert_eq!(first_line(0, 5, 10, 6), 0);
        assert_eq!(first_line(0, 6, 10, 6), 1);
        assert_eq!(first_line(3, 2, 10, 6), 2);
        assert_eq!(first_line(4, 9, 10, 6), 4);
        assert_eq!(first_line(9, 0, 3, 6), 0, "a short list has no window");
    }
}
