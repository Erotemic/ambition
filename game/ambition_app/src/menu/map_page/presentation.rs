//! Chart presentation for the shared map page.

use ambition_platformer2d::menu::map::browser::{
    MapAction, MapBrowserView, MapEntryKind, MapEntryView, MapTime,
};
use ambition_platformer2d::menu::map::view::{map_label, MapPinKind};
use ambition_platformer2d::menu::{
    MenuColor, MenuControlKind, MenuImage, MenuImagePart, MenuPageModel, MenuRect, MenuTextAlign,
};
use bevy::prelude::{Rect, Vec2};

use crate::menu::model::{add_edge_buttons, line, menu_look, MapLook, MenuPage, MenuPageAction};

mod ornament;

/// Map viewport in percent of the menu page.
pub(crate) const MAP_FRAME: MenuRect = MenuRect::new(14.0, 29.0, 72.0, 53.0);
const ROOM_LABEL_SIZE: f32 = 2.0;
/// The size in pixels of the picture behind the rooms of a dimension (the
/// `map_dimensions` target of the sprite renderer).
const LAND: Vec2 = Vec2::new(1024.0, 512.0);

/// The layer of each kind of plane on the chart. The cube draws a layer
/// 0.72 thousandths of a unit per whole layer above the page, and a page that
/// turns away keeps 0.28 of that. Two planes that overlap must be at least
/// 0.05 apart, or the depth buffer cannot keep them in order and they flicker
/// while the cube turns. So each kind of plane has one layer, not one layer
/// for each room or mark: rooms do not overlap other rooms of their kind, and
/// marks of one kind overlap only marks of the same colour.
mod tier {
    pub const CANVAS: f32 = 0.10;
    pub const GRID: f32 = 0.16;
    pub const PASSAGE: f32 = 0.22;
    /// Outline, fill and detail of a room or group.
    pub const TILE: [f32; 3] = [0.28, 0.34, 0.40];
    /// The same for a landmark, the selected tile and the room you are in,
    /// which draw over their neighbours.
    pub const RAISED_TILE: [f32; 3] = [0.46, 0.52, 0.58];
    pub const END_RIM: f32 = 0.64;
    pub const END_TAB: f32 = 0.70;
    pub const DOOR: f32 = 0.76;
    pub const MARK_INK: f32 = 0.82;
    pub const RESIDENT: f32 = 0.88;
    pub const SHRINE: f32 = 0.94;
    /// The plate under the name of an area, which lies over many rooms.
    pub const AREA: f32 = 1.04;
}
/// A percent of the width of the page over a percent of its height, turned over.
const MAP_FRAME_UNIT: f32 = 1.0 / 1.5;
type MapModel = MenuPageModel<MenuPage, MenuPageAction>;

/// Build the default map page for both menu renderers.
pub fn build_map_page(view: Option<&MapBrowserView>) -> MenuPageModel<MenuPage, MenuPageAction> {
    let look = menu_look();
    let palette = look.map;
    let mut model =
        MenuPageModel::new(MenuPage::Map, line("menu.map.title"), colour(palette.paper));
    add_edge_buttons(&mut model, MenuPage::Map);
    ornament::title_plate(&mut model, &palette);
    model.text(
        50.0,
        4.0,
        1.9,
        view.and_then(|view| view.parent_title.clone())
            .unwrap_or_else(|| line("menu.map.title")),
        MenuTextAlign::Center,
        colour(palette.muted_label),
    );
    let Some(view) = view else {
        model.text(
            50.0,
            48.0,
            2.8,
            line("menu.map.unmapped"),
            MenuTextAlign::Center,
            colour(look.placeholder_body),
        );
        return model;
    };
    model.text(
        50.0,
        8.0,
        4.0,
        fit_title(&view.title, ornament::TITLE_WIDTH, 4.0),
        MenuTextAlign::Center,
        colour(palette.label),
    );

    if let Some(time) = view.time {
        // In the top right of the plate, over the end of the title. Centred: the
        // cube centres each text on its point.
        model.text(75.0, 4.0, 1.9, time_line(time), MenuTextAlign::Center, colour(palette.label));
    }

    if view.tools.is_empty() && !view.shortcuts.is_empty() {
        let size = (140. / view.shortcuts.chars().count() as f32).min(2.);
        model.text(50., 18., size, view.shortcuts.clone(), MenuTextAlign::Center, colour(palette.label));
    }
    draw_tools(&mut model, view);
    draw_chart(&mut model, &palette, view);
    draw_passages(&mut model, view, &palette);
    ornament::folio(&mut model, &palette);
    let marks = landmarks(view);
    draw_footer(&mut model, view, &palette, &marks);
    draw_entries(&mut model, view, &palette, &marks);
    let chart = chart_bounds();
    for mark in &marks {
        draw_symbol(&mut model, &palette, *mark, Some(chart));
    }
    if let Some(point) = view.ring {
        let at = chart_point(point);
        for i in 0..20 {
            let angle = std::f32::consts::TAU * i as f32 / 20.;
            let spot = at + Vec2::from_angle(angle) * 1.6;
            layer_rect(&mut model, Rect::from_center_size(spot, Vec2::splat(0.8)), colour(palette.stroke), None, 0.96);
            layer_rect(&mut model, Rect::from_center_size(spot, Vec2::splat(0.5)), colour(palette.brass), None, 0.98);
        }
    }
    // What opens over the chart covers it, with its labels and its marks.
    model.cover();
    if view.places.is_some() || !view.tools.is_empty() {
        let title = view.query.as_ref().map_or_else(|| line("menu.map.places"), |q| format!("/ {q}▏"));
        model.control(MenuRect::new(12., 6., 21., 6.), MenuControlKind::Action, title,
            None, view.query.is_some(), false, Some(MenuPageAction::Map(MapAction::Search)));
    }
    if let Some(rows) = &view.places {
        // The rows have gaps. The map must not show in them.
        model.layered_panel(MenuRect::new(12., 24., 31., rows.len() as f32 * 6.3), colour(palette.paper), None, 0.0);
        for (i, row) in rows.iter().enumerate() {
            model.control(MenuRect::new(12., 24. + i as f32 * 6.3, 31., 6.2),
                MenuControlKind::Action, &row.label, None, row.selected, false,
                Some(MenuPageAction::Map(MapAction::Place(row.index))));
        }
    }
    model.cover();
    draw_card(&mut model, view);
    model
}

fn draw_card(model: &mut MapModel, view: &MapBrowserView) {
    use ambition_platformer2d::menu::map::browser::MapCardChoice;
    if !view.pile.is_empty() {
        let at = view.entries.iter().find(|entry| entry.selected)
            .and_then(|entry| view.pile.iter().position(|id| *id == entry.id)).unwrap_or(0);
        let first = at.saturating_sub(2).min(view.pile.len().saturating_sub(5));
        for (i, id) in view.pile.iter().skip(first).take(5).enumerate() {
            let Some(item) = view.entries.iter().find(|entry| entry.id == *id) else { continue };
            model.control(MenuRect::new(32., 32. + 8.*i as f32, 36., 8.), MenuControlKind::Action,
                &item.title, None, item.selected, false, Some(MenuPageAction::Map(MapAction::Open(*id))));
        }
        return;
    }
    let Some(choice) = view.card else { return };
    let Some(entry) = view.entries.iter().find(|e| e.selected) else { return };
    let at = entry.pieces.iter().max_by(|a, b| a.area().total_cmp(&b.area()))
        .map_or(Vec2::splat(50.), |piece| chart_point(piece.center()));
    let x = (at.x - 17.).clamp(if view.places.is_some() { 44. } else { 10. }, 56.);
    let y = if at.y > 54. { at.y - 20. } else { at.y + 4. };
    model.control(
        MenuRect::new(x, y, 34., 8.), MenuControlKind::Action,
        view.travel_block.map_or_else(|| line("menu.map.travel_here"), line),
        None, choice == MapCardChoice::Travel, false,
        view.travel_block.is_none().then_some(MenuPageAction::Map(MapAction::Travel)),
    );
    model.control(
        MenuRect::new(x, y + 8., 34., 8.), MenuControlKind::Action,
        line("menu.map.look_inside"), None, choice == MapCardChoice::LookInside, false,
        Some(MenuPageAction::Map(MapAction::Open(entry.id))),
    );
}

pub(crate) fn time_line(time: MapTime) -> String {
    let clock = format!("{:02}:{:02}", time.hour, time.minute);
    crate::app::host_pack::host_text().fill("menu.map.time", &[("day", &time.day), ("time", &clock)])
}

fn draw_passages(model: &mut MapModel, view: &MapBrowserView, palette: &MapLook) {
    let chart = chart_bounds();
    for &[from, to] in &view.links {
        let a = chart_point(from);
        let b = chart_point(to);
        // Rooms side by side: the passage is an opening in the border between
        // them.
        let apart = (b - a).abs();
        if apart.x < 1.6 && apart.y < 2.4 {
            let across = apart.x / MAP_FRAME_UNIT >= apart.y;
            let size = if across { Vec2::new(apart.x + 0.5, 1.5) } else { Vec2::new(1.0, apart.y + 0.75) };
            let opening = Rect::from_center_size((a + b) * 0.5, size).intersect(chart);
            layer_rect(model, opening, colour(palette.brass), None, tier::END_TAB);
            continue;
        }
        // Other passages are a line under the tiles, with a mark at each end.
        for end in [a, b] {
            let rim = Rect::from_center_size(end, Vec2::splat(0.94)).intersect(chart);
            let tab = Rect::from_center_size(end, Vec2::splat(0.60)).intersect(chart);
            layer_rect(model, rim, colour(palette.stroke), None, tier::END_RIM);
            layer_rect(model, tab, colour(palette.brass), None, tier::END_TAB);
        }
        let middle = (a.y + b.y) * 0.5;
        let route = [a, Vec2::new(a.x, middle), Vec2::new(b.x, middle), b];
        for leg in route.windows(2) {
            let rect = Rect::from_corners(leg[0], leg[1]);
            let trace = Rect::from_corners(rect.min - Vec2::splat(0.16), rect.max + Vec2::splat(0.16));
            layer_rect(model, trace.intersect(chart), colour(palette.brass), None, tier::PASSAGE);
        }
    }
}

fn draw_chart(model: &mut MapModel, palette: &MapLook, view: &MapBrowserView) {
    let f = MAP_FRAME;
    model.layered_panel(f.inset(-0.33), colour(palette.stroke), None, 0.0);
    model.layered_panel(
        f,
        colour(palette.frame),
        Some(MenuPageAction::Map(MapAction::Canvas)),
        tier::CANVAS,
    );
    if let Some((land, part)) = &view.land {
        let part = MenuImagePart { rect: Rect::from_corners(part.min * LAND, part.max * LAND), of: LAND };
        model.layered_image(f, land.as_str().into(), Some(part), tier::GRID);
        return;
    }
    for column in 1..12 {
        let x = f.x + f.w * column as f32 / 12.0;
        model.layered_panel(
            MenuRect::new(x - 0.075, f.y, 0.15, f.h),
            colour(palette.grid),
            None,
            tier::GRID,
        );
    }
    for row in 1..6 {
        let y = f.y + f.h * row as f32 / 6.0;
        model.layered_panel(
            MenuRect::new(f.x, y - 0.095, f.w, 0.19),
            colour(palette.grid),
            None,
            tier::GRID,
        );
    }
}

struct Tile<'a> {
    entry: &'a MapEntryView,
    bounds: Rect,
    label: bool,
    /// The part of the room on this tile.
    part: Option<Rect>,
}

fn draw_entries(
    model: &mut MapModel,
    view: &MapBrowserView,
    palette: &MapLook,
    marks: &[Landmark],
) {
    let mut entries: Vec<_> = view.entries.iter().collect();
    entries.sort_by_key(|entry| (entry.kind == MapEntryKind::Landmark, entry.selected, entry.here));
    let mut tiles = Vec::new();
    for entry in entries {
        let largest = entry
            .pieces
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.area().total_cmp(&b.area()))
            .map(|(i, _)| i);
        tiles.extend(entry.pieces.iter().enumerate().map(|(i, &piece)| Tile {
            entry,
            bounds: Rect::from_corners(chart_point(piece.min), chart_point(piece.max)),
            label: Some(i) == largest,
            part: entry.parts.get(i).copied().flatten(),
        }));
    }
    // The names drawn so far, and the rooms whose own name has no space.
    let mut names: Vec<Rect> = Vec::new();
    let mut unnamed: Vec<&Tile> = Vec::new();
    for (index, tile) in tiles.iter().enumerate() {
        let entry = tile.entry;
        let landmark = entry.kind == MapEntryKind::Landmark;
        let group = entry.kind != MapEntryKind::Room;
        let fill = match (entry.here, group, entry.visited) {
            (true, _, _) => palette.room_here,
            (_, true, _) => palette.group,
            (_, _, true) => palette.room,
            _ => palette.room_unvisited,
        };
        let outline = if entry.selected && !view.room_detail {
            palette.selection
        } else if entry.here {
            palette.current
        } else {
            palette.stroke
        };
        let [edge, body, detail] = if landmark || entry.selected || entry.here {
            tier::RAISED_TILE
        } else {
            tier::TILE
        };
        let action = (!view.room_detail).then_some(MenuPageAction::Map(MapAction::Open(entry.id)));
        let tile_bounds = if landmark {
            Rect::from_center_size(tile.bounds.center(), tile.bounds.size().max(Vec2::new(3.25, 4.05)))
                .intersect(chart_bounds())
        } else {
            tile.bounds
        };
        let tile_rect = inset(tile_bounds, Vec2::new(0.10, 0.15));
        let inner = inset(
            tile_rect,
            if entry.selected {
                Vec2::new(0.33, 0.48)
            } else {
                Vec2::new(0.14, 0.21)
            },
        );
        layer_rect(model, tile_rect, colour(outline), action, edge);
        layer_rect(model, inner, colour(fill), None, body);

        if let Some(emblem) = entry.emblem.as_ref().filter(|_| group && inner.height() >= 9.0) {
            draw_card_face(model, entry, emblem, inner, palette, detail);
            continue;
        }
        if group && inner.width() >= 5.0 && inner.height() >= 3.0 {
            let accent = Rect::from_corners(inner.min, Vec2::new(inner.max.x, inner.min.y + 0.48));
            let accent_color = if entry.selected || entry.here {
                outline
            } else {
                palette.brass
            };
            layer_rect(
                model,
                accent,
                colour(accent_color),
                None,
                detail,
            );
        }
        let font = if group {
            let chars = map_label(&entry.title).chars().count().max(1) as f32;
            ((inner.width() - 0.8) / ((chars + 0.5) * 0.48)).clamp(1.8, 2.55)
        } else {
            ROOM_LABEL_SIZE
        };
        let chart = entry.look.chart.as_ref().zip(tile.part);
        if let Some(((image, size), part)) = chart {
            let part = MenuImagePart { rect: Rect::from_corners(part.min * *size, part.max * *size), of: *size };
            let at = MenuRect::new(inner.min.x, inner.min.y, inner.width(), inner.height());
            model.layered_image(at, MenuImage::Drawn(image.clone()), Some(part), body);
        } else if view.room_detail {
            ornament::room_engraving(model, palette, inner, fill, detail);
        }
        if view.room_detail || !tile.label || !entry.visited {
            continue;
        }
        let whole = map_label(&entry.title);
        let name = fit_title(&entry.title, inner.width() - 0.8, font);
        // A name cut to a few letters says less than the name of the area.
        let fits = inner.width() >= 8.5 && inner.height() >= font * 1.6
            && (entry.look.area.is_none() || name.chars().count() * 5 >= whole.chars().count() * 3);
        if !fits {
            unnamed.push(tile);
            continue;
        }
        let mut anchor = inner.center();
        if landmark {
            anchor.y = inner.min.y + (inner.height() - 1.7).max(font) * 0.45;
        } else if !group && inner.height() >= font * 3.0 {
            // At the top, in the sky of the room.
            anchor.y = inner.min.y + font * 1.26;
        }
        let label = name_box(anchor, &name, font);
        if tiles[index + 1..].iter().any(|other| !other.bounds.intersect(label).is_empty())
            || marks.iter().any(|mark| !mark.bounds().intersect(label).is_empty())
        {
            unnamed.push(tile);
            continue;
        }
        let ink = if entry.here { palette.label_here } else { palette.label };
        draw_name(model, label, font, name, if chart.is_some() { palette.label } else { ink });
        names.push(label);
    }
    draw_area_names(model, palette, &tiles, &unnamed, names, marks);
}

/// The card of a dimension: its emblem, and its name under it.
fn draw_card_face(model: &mut MapModel, entry: &MapEntryView, emblem: &str, inner: Rect, palette: &MapLook, detail: f32) {
    let name = map_label(&entry.title);
    let font = (inner.height() * 0.13).min(2.4);
    let foot = font * 1.75;
    let picture = Rect::from_corners(inner.min, Vec2::new(inner.max.x, inner.max.y - foot));
    let at = MenuRect::new(picture.min.x, picture.min.y, picture.width(), picture.height());
    model.layered_image(at, emblem.into(), None, detail);
    let wide = |text: &str, font: f32| text.chars().count() as f32 * font * 0.5;
    // A long name has two lines, divided near its middle.
    let middle = name.len() / 2;
    let cut = name.match_indices(' ').map(|(at, _)| at).min_by_key(|at| at.abs_diff(middle));
    let lines = match cut {
        Some(at) if wide(&name, font * 0.8) > inner.width() => vec![&name[..at], &name[at + 1..]],
        _ => vec![name.as_str()],
    };
    let longest = lines.iter().map(|text| wide(text, 1.0)).fold(1.0, f32::max);
    let font = font.min(inner.width() / longest).min(foot * 0.95 / lines.len() as f32);
    let ink = if entry.here { palette.label_here } else { palette.label };
    let step = foot / lines.len() as f32;
    for (row, text) in lines.iter().enumerate() {
        let top = picture.max.y + step * row as f32;
        // As in `draw_name`: between the top of the line and its middle.
        model.text(inner.center().x, top + step * 0.5 - font * 0.3 / lines.len() as f32, font, *text, MenuTextAlign::Center, colour(ink));
    }
}

/// The name of each area that has rooms without a name, over its rooms.
fn draw_area_names(
    model: &mut MapModel,
    palette: &MapLook,
    tiles: &[Tile],
    unnamed: &[&Tile],
    mut taken: Vec<Rect>,
    marks: &[Landmark],
) {
    let mut areas: std::collections::BTreeMap<&str, Vec<Rect>> = Default::default();
    for tile in unnamed {
        if let Some(area) = tile.entry.look.area.as_deref() {
            areas.entry(area).or_default().push(tile.bounds);
        }
    }
    let size = |rooms: &[Rect]| rooms.iter().map(|room| room.size().element_product()).sum::<f32>();
    let mut areas: Vec<_> = areas.into_iter().collect();
    areas.sort_by(|a, b| size(&b.1).total_cmp(&size(&a.1)));
    let chart = chart_bounds();
    for (area, mut rooms) in areas {
        rooms.sort_by(|a, b| size(&[*b]).total_cmp(&size(&[*a])));
        let name = map_label(area);
        // Try the largest rooms, and above, in and below each.
        let place = rooms.iter().take(4).flat_map(|room| {
            [room.center().y, room.min.y - 1.2, room.max.y + 1.2].map(|y| Vec2::new(room.center().x, y))
        }).map(|at| {
            let mut label = name_box(at, &name, ROOM_LABEL_SIZE);
            let into = (chart.min - label.min).max(Vec2::ZERO) - (label.max - chart.max).max(Vec2::ZERO);
            label.min += into;
            label.max += into;
            label
        }).find(|label| {
            // The name of an area must not lie on a room of another area.
            !tiles.iter().any(|tile| {
                tile.entry.look.area.as_deref() != Some(area) && !tile.bounds.intersect(*label).is_empty()
            }) && !taken.iter().any(|other| !other.intersect(*label).is_empty())
                && !marks.iter().any(|mark| !mark.bounds().intersect(*label).is_empty())
        });
        let Some(label) = place else { continue };
        layer_rect(model, label, colour(palette.frame), None, tier::AREA);
        draw_name(model, label, ROOM_LABEL_SIZE, name, palette.label);
        taken.push(label);
    }
}

/// The plate of a name whose middle is at `at`.
fn name_box(at: Vec2, name: &str, font: f32) -> Rect {
    Rect::from_center_size(at, Vec2::new((name.chars().count() as f32 + 1.0) * font * 0.48, font * 1.3))
}

fn draw_name(model: &mut MapModel, plate: Rect, font: f32, name: String, ink: [f32; 4]) {
    // The flat menu starts a line at its `y`, and the cube has its middle
    // there. This is between the two.
    let y = plate.center().y - font * 0.25;
    model.text(plate.center().x, y, font, name, MenuTextAlign::Center, colour(ink));
}

fn draw_tools(model: &mut MapModel, view: &MapBrowserView) {
    let mut x = MAP_FRAME.x;
    for &tool in &view.tools {
        let (label, width, space) = match tool {
            MapAction::Up => (line("menu.map.back"), 9.5, 0.0),
            MapAction::Zoom(-1) => ("−".into(), 5.0, if x > MAP_FRAME.x { 1.2 } else { 0.0 }),
            MapAction::Fit => (line("menu.map.fit"), 5.5, 0.0),
            MapAction::Zoom(1) => ("+".into(), 5.0, 0.0),
            MapAction::Pan(-1, 0) => ("←".into(), 5.0, 1.2),
            MapAction::Pan(0, -1) => ("↑".into(), 5.0, 0.0),
            MapAction::Pan(0, 1) => ("↓".into(), 5.0, 0.0),
            MapAction::Pan(1, 0) => ("→".into(), 5.0, 0.0),
            MapAction::Browse(-1) => (line("menu.map.previous"), 8.0, 1.2),
            MapAction::Browse(1) => (line("menu.map.next"), 8.0, 0.0),
            MapAction::Travel => (line("menu.map.travel"), 16.0, 0.0),
            _ => continue,
        };
        x = if tool == MapAction::Travel {
            MAP_FRAME.x + MAP_FRAME.w - width
        } else {
            x + space
        };
        model.control(
            MenuRect::new(x, 17.5, width, 8.0),
            MenuControlKind::Action,
            label,
            None,
            false,
            tool == MapAction::Travel,
            Some(MenuPageAction::Map(tool)),
        );
        x += width + 0.65;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Symbol {
    Door,
    Resident,
    Companion,
    Shrine,
    Survey,
}

impl Symbol {
    fn key(self) -> &'static str {
        match self {
            Self::Door => "menu.map.legend.door",
            Self::Companion => "menu.map.legend.companion",
            Self::Resident => "menu.map.legend.resident",
            Self::Shrine => "menu.map.legend.shrine",
            Self::Survey => "menu.map.legend.survey",
        }
    }

    fn color(self, palette: &MapLook) -> [f32; 4] {
        match self {
            Self::Door => palette.door,
            Self::Companion => [0.12, 0.97, 0.86, 1.0],
            Self::Resident => palette.pin_resident,
            Self::Shrine => palette.pin_shrine,
            Self::Survey => [1.0, 0.69, 0.12, 1.0],
        }
    }
}

#[derive(Clone, Copy)]
struct Landmark {
    symbol: Symbol,
    centre: Vec2,
}

impl Landmark {
    fn bounds(self) -> Rect {
        let size = match self.symbol {
            Symbol::Door => Vec2::new(1.05, 1.7),
            Symbol::Companion => Vec2::new(1.55, 2.1),
            Symbol::Resident => Vec2::new(0.85, 1.28),
            Symbol::Survey => Vec2::new(2.1, 2.9),
            Symbol::Shrine => Vec2::new(1.35, 2.0),
        };
        Rect::from_center_size(self.centre, size)
    }
}

fn landmarks(view: &MapBrowserView) -> Vec<Landmark> {
    view.doors
        .iter()
        .map(|&at| Landmark {
            symbol: Symbol::Door,
            centre: chart_point(at),
        })
        .chain(view.pins.iter().map(|pin| Landmark {
            symbol: match pin.kind {
                MapPinKind::Companion => Symbol::Companion,
                MapPinKind::Resident => Symbol::Resident,
                MapPinKind::Shrine => Symbol::Shrine,
                MapPinKind::Survey | MapPinKind::Reported => Symbol::Survey,
            },
            centre: chart_point(pin.at),
        }))
        .collect()
}

fn draw_symbol(model: &mut MapModel, palette: &MapLook, mark: Landmark, clip: Option<Rect>) {
    let bounds = mark.bounds();
    let accent = colour(mark.symbol.color(palette));
    let ink = colour(palette.frame);
    let mut draw = |rect: Rect, color, z| {
        layer_rect(
            model,
            clip.map_or(rect, |clip| rect.intersect(clip)),
            color,
            None,
            z,
        );
    };
    match mark.symbol {
        Symbol::Door => {
            let opening = inset(bounds, Vec2::new(0.23, 0.33));
            for rail in outline_strips(bounds, opening) {
                draw(rail, accent, tier::DOOR);
            }
        }
        Symbol::Resident | Symbol::Companion => {
            draw(
                Rect::from_center_size(bounds.center(), bounds.size() * 1.22),
                ink,
                tier::MARK_INK,
            );
            draw(bounds, accent, tier::RESIDENT);
        }
        Symbol::Survey => {
            let pole = Rect::from_corners(bounds.min, bounds.min + Vec2::new(0.36, bounds.height()));
            let flag = Rect::from_corners(bounds.min, bounds.max - Vec2::new(0.0, bounds.height() * 0.5));
            for part in [pole, flag] {
                draw(Rect::from_center_size(part.center(), part.size() + Vec2::splat(0.32)), ink, tier::MARK_INK);
                draw(part, accent, tier::SHRINE);
            }
        }
        Symbol::Shrine => {
            draw(
                Rect::from_center_size(bounds.center(), bounds.size() * 0.78),
                ink,
                tier::MARK_INK,
            );
            // The two bars are one colour, so they share a layer.
            draw(
                Rect::from_center_size(bounds.center(), bounds.size() * Vec2::new(1.0, 0.36)),
                accent,
                tier::SHRINE,
            );
            draw(
                Rect::from_center_size(bounds.center(), bounds.size() * Vec2::new(0.36, 1.0)),
                accent,
                tier::SHRINE,
            );
        }
    }
}

fn outline_strips(bounds: Rect, opening: Rect) -> [Rect; 4] {
    [
        Rect::from_corners(bounds.min, Vec2::new(bounds.max.x, opening.min.y)),
        Rect::from_corners(Vec2::new(bounds.min.x, opening.max.y), bounds.max),
        Rect::from_corners(
            Vec2::new(bounds.min.x, opening.min.y),
            Vec2::new(opening.min.x, opening.max.y),
        ),
        Rect::from_corners(
            Vec2::new(opening.max.x, opening.min.y),
            Vec2::new(bounds.max.x, opening.max.y),
        ),
    ]
}

fn draw_footer(model: &mut MapModel, view: &MapBrowserView, palette: &MapLook, marks: &[Landmark]) {
    let selected = view.entries.iter().find(|entry| entry.selected);
    if let Some(entry) = selected {
        let label = match (view.room_detail, entry.here) {
            (true, true) => line("menu.map.here"),
            (true, false) => String::new(),
            (false, true) => format!("{} · {}", entry.title, line("menu.map.here")),
            (false, false) => entry.title.clone(),
        };
        if !label.is_empty() {
            model.text(
                50.0,
                85.0,
                2.6,
                label,
                MenuTextAlign::Center,
                colour(if entry.here {
                    palette.current
                } else {
                    palette.label
                }),
            );
        }
    } else {
        model.text(
            50.0,
            54.0,
            2.5,
            line("menu.map.empty"),
            MenuTextAlign::Center,
            colour(palette.muted_label),
        );
    }
    let symbols: Vec<_> = [Symbol::Door, Symbol::Companion, Symbol::Resident, Symbol::Shrine, Symbol::Survey]
        .into_iter()
        .filter(|symbol| marks.iter().any(|mark| mark.symbol == *symbol))
        .collect();
    let unvisited = view
        .entries
        .iter()
        .any(|entry| !entry.visited && !entry.pieces.is_empty());
    let count = (symbols.len() + usize::from(unvisited)) as f32;
    let mut x = 50.0 - 6.0 * (count - 1.0);
    let y = 92.0;
    for symbol in symbols {
        draw_symbol(
            model,
            palette,
            Landmark {
                symbol,
                centre: Vec2::new(x - 4.0, y),
            },
            None,
        );
        model.text(
            x + 1.0,
            y,
            1.9,
            line(symbol.key()),
            MenuTextAlign::Center,
            colour(palette.muted_label),
        );
        x += 12.0;
    }
    if unvisited {
        let sample = MenuRect::new(x - 4.6, y - 0.7, 1.2, 1.4);
        model.layered_panel(sample, colour(palette.stroke), None, tier::TILE[0]);
        model.layered_panel(
            sample.inset(0.15),
            colour(palette.room_unvisited),
            None,
            tier::TILE[1],
        );
        model.text(
            x + 1.0,
            y,
            1.9,
            line("menu.map.legend.unvisited"),
            MenuTextAlign::Center,
            colour(palette.muted_label),
        );
    }
}

fn chart_point(at: Vec2) -> Vec2 {
    Vec2::new(
        MAP_FRAME.x + at.x * MAP_FRAME.w,
        MAP_FRAME.y + at.y * MAP_FRAME.h,
    )
}

fn chart_bounds() -> Rect {
    Rect::from_corners(chart_point(Vec2::ZERO), chart_point(Vec2::ONE))
}

fn inset(rect: Rect, amount: Vec2) -> Rect {
    let pad = amount.min(rect.size() * 0.18);
    Rect {
        min: rect.min + pad,
        max: rect.max - pad,
    }
}

fn layer_rect(
    model: &mut MapModel,
    rect: Rect,
    color: MenuColor,
    action: Option<MenuPageAction>,
    layer: f32,
) {
    if !rect.is_empty() {
        model.layered_panel(
            MenuRect::new(rect.min.x, rect.min.y, rect.width(), rect.height()),
            color,
            action,
            layer,
        );
    }
}

fn colour([r, g, b, a]: [f32; 4]) -> MenuColor {
    MenuColor::rgba(r, g, b, a)
}

fn fit_title(title: &str, width: f32, font: f32) -> String {
    let label = map_label(title);
    let limit = (width / (font * 0.48)).floor().max(3.0) as usize;
    if label.chars().count() <= limit {
        return label;
    }
    let cut: String = label.chars().take(limit - 1).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
pub(super) fn short_title(title: &str, width: f32) -> String {
    fit_title(title, width, ROOM_LABEL_SIZE)
}
