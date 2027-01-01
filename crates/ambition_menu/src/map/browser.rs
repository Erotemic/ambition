//! Map hierarchy and navigation for menu renderers.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;
use ambition_platformer2d_world::world_manifest::WorldMapPlace;

use super::{
    view::{title_from_id, MapPin, MapPinKind},
    MapRoomNode, MAP_ZOOM_MIN, MAP_ZOOM_STEP,
};

/// Optional names and room groups supplied by a game. Group paths are relative to a world.
#[derive(Resource, Default)]
pub struct MapHierarchy {
    pub world_places: BTreeMap<String, WorldMapPlace>,
    pub found_worlds: BTreeSet<String>,
    pub cards: Vec<String>,
    pub root_title: Option<String>,
    pub world_titles: BTreeMap<String, String>,
    /// The start of the asset paths of the pictures of a world:
    /// `<art>_emblem.png` for its card, and `<art>_land.png` behind its rooms.
    pub world_art: BTreeMap<String, String>,
    /// Group path for each playable room ID.
    pub room_groups: BTreeMap<String, Vec<String>>,
}

/// The discovery and travel rules for the menu owner.
#[derive(Clone, Copy)]
pub struct MapAccess<'a> {
    pub current_room: Option<&'a str>,
    pub visited: &'a BTreeSet<String>,
    pub reveal_all: bool,
    pub can_travel: bool,
}

/// The identity of an entry in the current atlas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd)]
pub struct MapEntryId(usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapCardChoice {
    Travel,
    LookInside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapAction {
    Open(MapEntryId),
    Move(i8, i8),
    Confirm,
    Up,
    Browse(i8),
    Zoom(i8),
    Pan(i8, i8),
    Fit,
    Travel,
    Canvas,
    Home,
    StepZoom(i8),
    Roam { x: i16, y: i16, dx: i8, dy: i8 },
    RepeatList(i8),
    Places,
    HoldPlaces(u16),
    Place(usize),
    Search,
    Type(char),
    Erase,
    Star,
}

#[derive(Debug, PartialEq, Eq)]
pub enum MapOutcome<'a> {
    Stay,
    Close,
    ToggleStar(&'a str),
    TravelTo(&'a str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapEntryKind {
    Group,
    Landmark,
    Room,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapEntryView {
    pub id: MapEntryId,
    pub kind: MapEntryKind,
    pub title: String,
    /// The playable room id. None for a group.
    pub room: Option<String>,
    /// The asset path of the emblem of a dimension. None for other places.
    pub emblem: Option<String>,
    /// The drawing of the place, and its area. The host sets them
    /// ([`MapBrowserView::dress`]).
    pub look: MapEntryLook,
    /// Visible pieces in viewport fractions, with Y down.
    pub pieces: Vec<Rect>,
    /// The part of the room that each piece shows, in fractions of the room.
    /// `None` for a marker of a group.
    pub parts: Vec<Option<Rect>>,
    pub here: bool,
    pub visited: bool,
    pub selected: bool,
}

/// What a game adds to the tile of a place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapEntryLook {
    /// A small drawing of the terrain of the room, and its size in pixels.
    pub chart: Option<(Handle<Image>, Vec2)>,
    /// The area that the room is in. The map names an area when the names of
    /// its rooms do not fit.
    pub area: Option<String>,
}

impl MapBrowserView {
    /// Put the load path of each published picture in place of its name. A
    /// picture with no path is taken out: its card or its map is then plain.
    pub fn resolve_pictures(&mut self, path: impl Fn(&str) -> Option<String>) {
        for entry in &mut self.entries {
            entry.emblem = entry.emblem.take().and_then(|emblem| path(&emblem));
        }
        self.land = self.land.take().and_then(|(land, part)| Some((path(&land)?, part)));
    }

    /// Give each room that the player has seen its look. A place not visited
    /// yet keeps a plain tile: its drawing would tell what is there.
    pub fn dress(&mut self, look: impl Fn(&str) -> Option<MapEntryLook>) {
        for entry in self.entries.iter_mut().filter(|entry| entry.visited) {
            if let Some(look) = entry.room.as_deref().and_then(&look) {
                entry.look = look;
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapBrowserView {
    /// Width over height of the frame that the fractions are of.
    pub aspect: f32,
    pub shortcuts: String,
    pub title: String,
    pub parent_title: Option<String>,
    pub entries: Vec<MapEntryView>,
    /// The picture of the country behind the rooms, and the part of it in
    /// view, in fractions of the picture.
    pub land: Option<(String, Rect)>,
    pub room_detail: bool,
    pub card: Option<MapCardChoice>,
    pub places: Option<Vec<PlaceRow>>,
    pub query: Option<String>,
    pub ring: Option<Vec2>,
    pub pile: Vec<MapEntryId>,
    pub travel_block: Option<&'static str>,
    pub tools: Vec<MapAction>,
    pub doors: Vec<Vec2>,
    /// Passages between visible rooms, in viewport coordinates.
    pub links: Vec<[Vec2; 2]>,
    pub pins: Vec<MapPin>,
    /// The day and time to show, in a game that has days. The host sets it.
    pub time: Option<MapTime>,
}

/// The game's day (from 1) and time, to the ten minutes. A finer time would
/// build the page again each minute while the game runs behind the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapTime {
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

impl MapTime {
    /// The time at `hour` (0 to 24) of `day`.
    pub fn at(day: u32, hour: f32) -> Self {
        let tens = (hour.max(0.0) * 6.0) as u32 % (24 * 6);
        Self { day, hour: tens / 6, minute: tens % 6 * 10 }
    }
}

struct Entry<'a> {
    parent: MapEntryId,
    children: Vec<MapEntryId>,
    title: String,
    pieces: Vec<&'a MapRoomNode>,
    entrances: Vec<Entrance<'a>>,
    key: Vec<&'a str>,
}

struct Entrance<'a> {
    outside: &'a MapRoomNode,
    destination: MapEntryId,
    at: Vec2,
}

impl<'a> Entry<'a> {
    fn room(&self) -> Option<&'a MapRoomNode> {
        self.pieces.first().copied()
    }

    fn room_bounds(&self) -> Option<Rect> {
        self.pieces
            .iter()
            .map(|room| room_rect(room))
            .reduce(|a, b| a.union(b))
    }
}

fn room_id(room: &MapRoomNode) -> &str {
    if room.area.is_empty() {
        &room.id
    } else {
        &room.area
    }
}

/// Build the map from room definitions. A game can supply any number of group levels.
pub struct MapAtlas<'a> {
    entries: Vec<Entry<'a>>,
    cards: BTreeMap<MapEntryId, usize>,
    art: BTreeMap<MapEntryId, &'a str>,
    hidden: BTreeSet<MapEntryId>,
    recent: Vec<MapEntryId>,
    room_ids: BTreeMap<&'a str, MapEntryId>,
    piece_ids: BTreeMap<&'a str, MapEntryId>,
}

const ROOT: MapEntryId = MapEntryId(0);
const MAP_BROWSER_ZOOM_MAX: f32 = 16.0;
const OPENING_ZOOM_MAX: f32 = 6.0;
const ROOM_CONTEXT: f32 = 2.5;

impl<'a> MapAtlas<'a> {
    pub fn new(
        rooms: impl IntoIterator<Item = &'a MapRoomNode>,
        hierarchy: Option<&'a MapHierarchy>,
    ) -> Self {
        let mut atlas = Self {
            entries: vec![Entry {
                parent: ROOT,
                children: Vec::new(),
                title: hierarchy
                    .and_then(|h| h.root_title.clone())
                    .unwrap_or_else(|| "Dimensions".into()),
                pieces: Vec::new(),
                entrances: Vec::new(),
                key: Vec::new(),
            }],
            cards: BTreeMap::new(),
            art: BTreeMap::new(),
            hidden: BTreeSet::new(),
            recent: Vec::new(),
            room_ids: BTreeMap::new(),
            piece_ids: BTreeMap::new(),
        };
        let mut groups = BTreeMap::new();
        for room in rooms {
            let room_id = room_id(room);
            if let Some(id) = atlas.room_ids.get(room_id) {
                atlas.entries[id.0].pieces.push(room);
                atlas.piece_ids.insert(&room.id, *id);
                continue;
            }
            let (mut key, mut parent) = atlas.world_group(&room.world, hierarchy, &mut groups);
            let path = hierarchy
                .and_then(|h| h.room_groups.get(room_id))
                .unwrap_or(&room.group_path);
            for group in path {
                key.push(group);
                parent = *groups
                    .entry(key.clone())
                    .or_insert_with(|| atlas.insert(parent, group.clone(), None, key.clone()));
            }
            key.push(room_id);
            let id = atlas.insert(parent, room.title.clone(), Some(room), key);
            atlas.room_ids.insert(room_id, id);
            atlas.piece_ids.insert(&room.id, id);
        }
        atlas.entries[ROOT.0].children.sort_by_key(|id| {
            atlas.cards.get(id).map(|rank| (true, *rank)).unwrap_or_default()
        });
        atlas.place_entrances();
        atlas
    }

    fn world_group(
        &mut self,
        world: &'a str,
        hierarchy: Option<&'a MapHierarchy>,
        groups: &mut BTreeMap<Vec<&'a str>, MapEntryId>,
    ) -> (Vec<&'a str>, MapEntryId) {
        let mut path = vec![world];
        let mut parent = ROOT;
        while let Some(place) = hierarchy.and_then(|h| h.world_places.get(*path.last()?)) {
            match place {
                WorldMapPlace::In(id) if !path.contains(&id.as_str()) => path.push(id.as_str()),
                WorldMapPlace::In(_) => break,
                WorldMapPlace::Under(title) => {
                    let key = vec![title.as_str()];
                    parent = *groups.entry(key.clone()).or_insert_with(|| self.insert(ROOT, title.clone(), None, key));
                    let rank = hierarchy.and_then(|h| h.cards.iter().position(|name| name == title));
                    self.cards.insert(parent, rank.unwrap_or(usize::MAX));
                    break;
                }
            }
        }
        let mut key = self.entries[parent.0].key.clone();
        for id in path.into_iter().rev() {
            key.push(id);
            parent = *groups.entry(key.clone()).or_insert_with(|| {
                let title = hierarchy.and_then(|h| h.world_titles.get(id)).cloned().unwrap_or_else(|| world_title(id));
                self.insert(parent, title, None, key.clone())
            });
            if let Some(art) = hierarchy.and_then(|h| h.world_art.get(id)) {
                self.art.insert(parent, art);
                // A card that holds worlds has the picture of the first one.
                let card = self.entries[parent.0].parent;
                if card != ROOT {
                    self.art.entry(card).or_insert(art);
                }
            }
            if hierarchy.is_some_and(|h| h.found_worlds.contains(id)) {
                self.hidden.insert(parent);
            }
        }
        (key, parent)
    }

    fn on_map(&self, id: MapEntryId, access: MapAccess, current: Option<MapEntryId>) -> bool {
        if access.reveal_all { return true; }
        if self.cards.contains_key(&id) {
            return self.entries[id.0].children.iter().any(|&child| self.on_map(child, access, current));
        }
        let mut group = id;
        while group != ROOT {
            if self.hidden.contains(&group) {
                return self.is_here(group, current)
                    || access.visited.iter().any(|key| self.is_here(group, self.find_room(key)));
            }
            group = self.entries[group.0].parent;
        }
        true
    }

    /// The art of the nearest group around `id` that has some.
    fn art_around(&self, mut id: MapEntryId) -> Option<&'a str> {
        while id != ROOT {
            if let Some(art) = self.art.get(&id) { return Some(*art); }
            id = self.entries[id.0].parent;
        }
        None
    }

    fn place_entrances(&mut self) {
        let mut entrances = Vec::new();
        for (&id, entry) in self.room_ids.values().map(|id| (id, &self.entries[id.0])) {
            for &room in &entry.pieces {
                for door in &room.doors {
                    if let Some(destination) = self.find_room(&door.target_room) {
                        if let Some(group) = self.entered_group(id, destination) {
                            entrances.push((group, Entrance { outside: room, destination, at: room.world_min + door.at }));
                        }
                    }
                }
            }
        }
        for (group, entrance) in entrances {
            self.entries[group.0].entrances.push(entrance);
        }
    }

    fn entered_group(&self, outside: MapEntryId, target: MapEntryId) -> Option<MapEntryId> {
        let parent = self.entries[outside.0].parent;
        let mut child = self.entries[target.0].parent;
        while child != ROOT && child != parent {
            let ancestor = self.entries[child.0].parent;
            if ancestor == parent {
                return Some(child);
            }
            child = ancestor;
        }
        None
    }

    fn insert(
        &mut self,
        parent: MapEntryId,
        title: String,
        room: Option<&'a MapRoomNode>,
        key: Vec<&'a str>,
    ) -> MapEntryId {
        let id = MapEntryId(self.entries.len());
        self.entries.push(Entry {
            parent,
            children: Vec::new(),
            title,
            pieces: room.into_iter().collect(),
            entrances: Vec::new(),
            key,
        });
        self.entries[parent.0].children.push(id);
        id
    }

    fn is_here(&self, id: MapEntryId, current: Option<MapEntryId>) -> bool {
        let Some(mut current) = current else {
            return false;
        };
        loop {
            if id == current {
                return true;
            }
            if current == ROOT {
                return false;
            }
            current = self.entries[current.0].parent;
        }
    }

    pub fn with_recent(mut self, recent: &[String]) -> Self {
        for key in recent {
            if let Some(id) = self.find_room(key) {
                if !self.recent.contains(&id) { self.recent.push(id); }
            }
        }
        self
    }

    fn find_room(&self, id: &str) -> Option<MapEntryId> {
        self.room_ids.get(id).or_else(|| self.piece_ids.get(id)).copied()
    }
}

fn world_title(id: &str) -> String {
    let id = id.strip_prefix("world.").unwrap_or(id);
    if id.is_empty() {
        return "World".into();
    }
    title_from_id(id.strip_suffix("_ldtk").unwrap_or(id))
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlaceRow {
    pub label: String,
    pub index: usize,
    pub selected: bool,
    pub recent: bool,
}

#[derive(Default)]
struct PlaceList {
    cursor: usize,
    query: Option<String>,
    expanded: BTreeSet<Vec<String>>,
}

impl PlaceList {
    fn rows(&self, atlas: &MapAtlas, access: MapAccess, stars: &BTreeSet<String>) -> Vec<(MapEntryId, bool)> {
        let current = access.current_room.and_then(|key| atlas.find_room(key));
        let known = |id: MapEntryId| {
            let entry = &atlas.entries[id.0];
            entry.room().is_some() && atlas.on_map(id, access, current) && (access.reveal_all || Some(id) == current ||
                entry.pieces.iter().any(|piece| piece.charted || access.visited.contains(&piece.id) || access.visited.contains(&piece.area)))
        };
        if let Some(query) = &self.query {
            let needle = query.to_lowercase();
            return atlas.entries.iter().enumerate().filter_map(|(i, entry)| {
                let id = MapEntryId(i);
                (known(id) && entry.title.to_lowercase().contains(&needle)).then_some((id, false))
            }).collect();
        }
        let mut rows: Vec<_> = stars.iter().filter_map(|key| atlas.find_room(key))
            .filter(|id| known(*id)).map(|id| (id, false)).collect();
        rows.extend(atlas.recent.iter().copied().filter(|id| Some(*id) != current && known(*id))
            .take(6).map(|id| (id, true)));
        let mut roots = atlas.entries[ROOT.0].children.clone();
        roots.sort_by_key(|id| !atlas.is_here(*id, current));
        let mut stack: Vec<_> = roots.into_iter().rev().collect();
        while let Some(id) = stack.pop() {
            let entry = &atlas.entries[id.0];
            if !atlas.on_map(id, access, current) || (entry.room().is_some() && !known(id)) {
                continue;
            }
            rows.push((id, false));
            if self.expanded.contains(&Location::of(entry).key) {
                stack.extend(entry.children.iter().rev().copied());
            }
        }
        rows
    }

    fn visible(&self, atlas: &MapAtlas, access: MapAccess, stars: &BTreeSet<String>) -> Vec<PlaceRow> {
        let rows = self.rows(atlas, access, stars);
        let first = self.cursor.saturating_sub(4).min(rows.len().saturating_sub(9));
        rows.into_iter().enumerate().skip(first).take(9).map(|(index, (id, recent))| {
            let entry = &atlas.entries[id.0];
            let prefix = if entry.room().is_some_and(|room| stars.contains(room_id(room))) { "★ " } else if recent { "↶ " } else if entry.room().is_some() { "    " }
                else if self.expanded.contains(&Location::of(entry).key) { "− " } else { "+ " };
            PlaceRow { index, selected: self.cursor == index, recent, label: format!("{prefix}{}", entry.title) }
        }).collect()
    }
}

/// Camera, location, and selection for one menu. A new browser centers on the owner's room.
#[derive(Component, Default)]
pub struct MapBrowser {
    pub shortcuts: String,
    location: Option<Location>,
    selected: Option<Location>,
    card: Option<(Location, MapCardChoice)>,
    pointer: bool,
    reverse: Option<(Location, i8, i8)>,
    pile: bool,
    ring: Option<Vec2>,
    places: Option<PlaceList>,
    stars: BTreeSet<String>,
    hold: Option<(Location, u16)>,
    viewport: Viewport,
}

#[derive(Default)]
enum Viewport {
    #[default]
    FollowRoom,
    Fit,
    Manual {
        centre: Vec2,
        zoom: f32,
    },
}

struct Frame {
    rect: Rect,
    zoom: f32,
}

struct Location {
    key: Vec<String>,
    is_room: bool,
}

impl Location {
    fn of(entry: &Entry) -> Self {
        Self {
            key: entry.key.iter().map(|part| (*part).to_owned()).collect(),
            is_room: entry.room().is_some(),
        }
    }

    fn matches(&self, entry: &Entry) -> bool {
        entry.room().is_some() == self.is_room && entry.key == self.key
    }
}

struct Level<'a> {
    id: MapEntryId,
    bounds: Rect,
    entries: Vec<PlacedEntry>,
    current: Option<MapEntryId>,
    atlas: &'a MapAtlas<'a>,
}

struct PlacedEntry {
    id: MapEntryId,
    bounds: Rect,
    visited: bool,
    markers: Vec<Rect>,
}

impl PlacedEntry {
    fn room(id: MapEntryId, bounds: Rect, visited: bool) -> Self {
        Self { id, bounds, visited, markers: Vec::new() }
    }
}

/// The part of the land that `frame` shows, in fractions of the picture. The
/// land is far behind the rooms: it moves and grows less than they do, so it
/// keeps its shapes when the map is near.
fn land_part(bounds: Rect, frame: Rect, aspect: f32) -> Rect {
    let aspect = aspect.clamp(0.1, 10.0);
    let high = fit_height(bounds, aspect) / MAP_ZOOM_MIN.min(1.0);
    let whole = Rect::from_center_size(bounds.center(), Vec2::new(high * aspect, high));
    let size = (frame.size() / whole.size()).clamp(Vec2::splat(0.01), Vec2::ONE);
    let size = Vec2::new(size.x.sqrt(), size.y.sqrt());
    let at = (frame.center() - whole.min) / whole.size();
    Rect::from_center_size(Vec2::splat(0.5) + (at - 0.5).clamp(Vec2::splat(-0.5), Vec2::splat(0.5)) * (1.0 - size), size)
}

fn entrance_marker(entrance: &Entrance) -> Rect {
    let width = (entrance.outside.world_size.x * 0.32).clamp(260.0, 800.0);
    let height = (entrance.outside.world_size.y * 0.30).clamp(120.0, 280.0);
    Rect::from_center_size(entrance.at - Vec2::Y * height, Vec2::new(width, height))
}

impl MapBrowser {
    pub fn set_stars(&mut self, stars: &BTreeSet<String>) { self.stars.clone_from(stars); }

    pub fn searching(&self) -> bool {
        self.card.is_none() && self.places.as_ref().is_some_and(|list| list.query.is_some())
    }

    pub fn use_pointer(&mut self) {
        self.ring = None;
        self.pointer = true;
    }

    pub fn uses_pointer(&self) -> bool {
        self.pointer
    }

    fn level<'a>(&self, atlas: &'a MapAtlas<'a>, access: MapAccess<'_>) -> Level<'a> {
        let current = access.current_room.and_then(|room| atlas.find_room(room));
        let id = match &self.location {
            Some(location) => atlas
                .entries
                .iter()
                .position(|entry| location.matches(entry))
                .map(MapEntryId),
            None => current.map(|room| atlas.entries[room.0].parent),
        }
        .unwrap_or(ROOT);
        let level = &atlas.entries[id.0];
        let visited = |room: &MapRoomNode| {
            access.reveal_all
                || current == atlas.room_ids.get(room_id(room)).copied()
                || access.visited.contains(&room.id)
                || access.visited.contains(&room.area)
        };
        let visible = |room: &MapRoomNode| {
            visited(room) || room.charted
                || atlas
                    .entries
                    .iter()
                    .flat_map(|entry| entry.pieces.iter().copied())
                    .any(|other| {
                        other.world == room.world
                            && visited(other)
                            && (super::view::open_edge(other, room)
                                || super::view::open_edge(room, other)
                                || (!level.key.is_empty()
                                    && level.parent != ROOT
                                    && atlas.entries[atlas.room_ids[room_id(other)].0].parent == id
                                    && other.doors.iter().any(|door| atlas.find_room(&door.target_room)
                                        == atlas.room_ids.get(room_id(room)).copied())))
                    })
        };
        let mut entries = Vec::new();
        let mut bounds: Option<Rect> = None;
        if let Some(rect) = level.room_bounds() {
            entries.push(PlacedEntry::room(id, rect, level.pieces.iter().any(|piece| visited(piece))));
            bounds = Some(rect);
        }
        for &child in &level.children {
            let item = &atlas.entries[child.0];
            if item.pieces.iter().any(|piece| visible(piece))
                || level.entrances.iter().any(|entrance| entrance.destination == child && visited(entrance.outside))
            {
                let rect = item.room_bounds().expect("a visible room has a piece");
                entries.push(PlacedEntry::room(child, rect, item.pieces.iter().any(|piece| visited(piece))));
                bounds = Some(bounds.map_or(rect, |b| b.union(rect)));
            }
        }
        // Give each group a card in its parent's coordinate space.
        let card_origin = bounds.map_or(Vec2::ZERO, |b| Vec2::new(b.min.x, b.min.y - 480.0));
        let card_size = bounds.map_or(200.0, |b| (b.width() / 4.0).clamp(200.0, 1400.0));
        let cards: Vec<_> = level
            .children
            .iter()
            .copied()
            .filter(|child| {
                let group = &atlas.entries[child.0];
                group.pieces.is_empty() && group.entrances.is_empty() && atlas.on_map(*child, access, current)
            })
            .collect();
        // A page of cards only is a grid twice as wide as it is high, which is
        // near the shape of the map's frame.
        let (columns, card_height, down) = if bounds.is_none() {
            ((cards.len() as f32 * 2.0).sqrt().ceil().max(1.0) as usize, 190.0, 204.0)
        } else {
            (4, 100.0, -116.0)
        };
        for (i, child) in cards.into_iter().enumerate() {
            let spacing = Vec2::new(if bounds.is_none() { card_size + 14.0 } else { card_size * 1.08 }, down);
            let min = card_origin + Vec2::new((i % columns) as f32, (i / columns) as f32) * spacing;
            let rect = Rect::from_corners(min, min + Vec2::new(card_size, card_height));
            entries.push(PlacedEntry { id: child, bounds: rect, visited: true, markers: vec![rect] });
        }
        for &child in &level.children {
            let group = &atlas.entries[child.0];
            if !atlas.on_map(child, access, current) { continue; }
            let here = atlas.is_here(child, current);
            let mut markers: Vec<_> = group.entrances.iter()
                .filter(|entrance| visited(entrance.outside)
                    || atlas.entries[entrance.destination.0].pieces.iter().any(|piece| visited(piece)))
                .map(entrance_marker)
                .collect();
            if markers.is_empty() && here {
                markers.extend(group.entrances.first().map(entrance_marker));
            }
            if let Some(bounds) = markers.iter().copied().reduce(|a, b| a.union(b)) {
                entries.push(PlacedEntry { id: child, bounds, visited: true, markers });
            }
        }
        let bounds = entries
            .iter()
            .map(|entry| entry.bounds)
            .reduce(|a, b| a.union(b))
            .unwrap_or(Rect::from_corners(Vec2::ZERO, Vec2::ONE));
        Level {
            id,
            bounds,
            entries,
            current,
            atlas,
        }
    }

    fn card_choice(&self, level: &Level, travel: bool) -> Option<MapCardChoice> {
        let (location, choice) = self.card.as_ref()?;
        let selected = self.selected(level)?;
        location.matches(&level.atlas.entries[selected.0]).then_some(
            if travel { *choice } else { MapCardChoice::LookInside }
        )
    }

    fn selected(&self, level: &Level) -> Option<MapEntryId> {
        self.selected
            .as_ref()
            .and_then(|location| {
                level
                    .entries
                    .iter()
                    .find(|entry| location.matches(&level.atlas.entries[entry.id.0]))
                    .map(|entry| entry.id)
            })
            .or_else(|| {
                level
                    .entries
                    .iter()
                    .find(|entry| level.atlas.is_here(entry.id, level.current))
                    .map(|entry| entry.id)
            })
            .or_else(|| level.entries.first().map(|entry| entry.id))
    }

    fn frame(&self, level: &Level, aspect: f32) -> Frame {
        let aspect = if aspect.is_finite() {
            aspect.clamp(0.1, 10.0)
        } else {
            1.0
        };
        let bounds = level.bounds;
        let level_height = fit_height(bounds, aspect);
        let fitted = (bounds.center(), 1.0);
        let (centre, zoom) = match self.viewport {
            Viewport::Fit => fitted,
            Viewport::FollowRoom => {
                level
                    .current
                    .and_then(|id| level.entry_bounds(id))
                    .map_or(fitted, |room| room_context(bounds, room, aspect))
            }
            Viewport::Manual { centre, zoom } => (centre, zoom),
        };
        let extent = Vec2::new(level_height * aspect, level_height) / zoom;
        Frame {
            rect: Rect::from_center_size(clamp_centre(bounds, centre, extent), extent),
            zoom,
        }
    }

    fn tools(&self, level: &Level, travel_allowed: bool) -> Vec<MapAction> {
        let mut tools = Vec::new();
        if level.id != ROOT {
            tools.push(MapAction::Up);
        }
        tools.extend([
            MapAction::Zoom(-1),
            MapAction::Fit,
            MapAction::Zoom(1),
            MapAction::Pan(-1, 0),
            MapAction::Pan(0, -1),
            MapAction::Pan(0, 1),
            MapAction::Pan(1, 0),
        ]);
        if level.entries.len() > 1 {
            tools.extend([MapAction::Browse(-1), MapAction::Browse(1)]);
        }
        if travel_allowed && level.atlas.entries[level.id.0].room().is_some() {
            tools.push(MapAction::Travel);
        }
        tools
    }

    /// Project this level to a viewport with the specified aspect ratio.
    pub fn view(&self, atlas: &MapAtlas, access: MapAccess<'_>, aspect: f32) -> MapBrowserView {
        let level = self.level(atlas, access);
        let entry = &atlas.entries[level.id.0];
        let frame = self.frame(&level, aspect).rect;
        let point = |p| (p - frame.min) / frame.size();
        let selected = self.selected(&level);
        let tools = self.tools(&level, access.can_travel);
        let mut doors = Vec::new();
        let mut pins = Vec::new();
        let links = if level.id != ROOT && entry.room().is_none() {
            level.links(selected).map(|[from, to]| [point(from), point(to)]).collect()
        } else {
            Vec::new()
        };
        let land = atlas.art_around(level.id).map(|art| {
            (format!("{art}_land.png"), land_part(level.bounds, frame, aspect))
        });
        let entries = level
            .entries
            .iter()
            .map(|placed| {
                let id = placed.id;
                let visited = placed.visited;
                let item = &atlas.entries[id.0];
                let project = |rect: Rect| {
                    let clip = rect.intersect(frame);
                    (!clip.is_empty()).then(|| Rect::from_corners(point(clip.min), point(clip.max)))
                };
                let mut pieces: Vec<_> = placed.markers.iter().copied().filter_map(project).collect();
                let mut parts = vec![None; pieces.len()];
                let whole = item.room_bounds().unwrap_or_default();
                for room in &item.pieces {
                    let Some(piece) = project(room_rect(room)) else {
                        continue;
                    };
                    pieces.push(piece);
                    let clip = room_rect(room).intersect(frame);
                    let of_room = |p: Vec2| (p - whole.min) / whole.size().max(Vec2::ONE);
                    parts.push(Some(Rect::from_corners(of_room(clip.min), of_room(clip.max))));
                    // Leave space between markers at the scale of the visible piece.
                    let show_details = visited && piece.size().cmpge(Vec2::new(0.035, 0.045)).all();
                    if show_details {
                        doors.extend(
                            room.doors
                                .iter()
                                .filter(|door| atlas.find_room(&door.target_room)
                                    .is_none_or(|target| atlas.entered_group(id, target).is_none()))
                                .map(|door| room.world_min + door.at)
                                .filter(|&at| frame.contains(at))
                                .map(point),
                        );
                    }
                    // A survey can mark a destination before the first visit.
                    // Keep it in view even when the other markers would crowd the map.
                    pins.extend(room.pins.iter().filter_map(|pin| {
                        if !matches!(pin.kind, MapPinKind::Survey | MapPinKind::Companion) && !show_details {
                            return None;
                        }
                        let at = room.world_min + pin.at;
                        frame.contains(at).then(|| MapPin { at: point(at), kind: pin.kind })
                    }));
                }
                MapEntryView {
                    id,
                    kind: if item.room().is_some() {
                        MapEntryKind::Room
                    } else if !item.entrances.is_empty() {
                        MapEntryKind::Landmark
                    } else {
                        MapEntryKind::Group
                    },
                    title: item.title.clone(),
                    room: item.room().map(|room| room_id(room).to_owned()),
                    emblem: atlas.art.get(&id).map(|art| format!("{art}_emblem.png")),
                    look: MapEntryLook::default(),
                    pieces,
                    parts,
                    here: atlas.is_here(id, level.current),
                    visited,
                    selected: selected == Some(id),
                }
            })
            .collect();
        MapBrowserView {
            aspect,
            shortcuts: self.shortcuts.clone(),
            title: entry.title.clone(),
            parent_title: (level.id != ROOT).then(|| atlas.entries[entry.parent.0].title.clone()),
            entries,
            land,
            room_detail: entry.room().is_some(),
            query: self.places.as_ref().and_then(|list| list.query.clone()),
            places: self.places.as_ref().map(|list| list.visible(atlas, access, &self.stars)),
            ring: self.ring,
            pile: if self.pile { level.pile(selected) } else { Vec::new() },
            card: self.card_choice(&level, access.can_travel),
            travel_block: (!access.can_travel).then_some("menu.map.travel_unavailable"),
            tools: if self.pointer { tools } else { Vec::new() },
            doors,
            links,
            pins,
            time: None,
        }
    }

    /// Pan by fractions of the viewport and zoom by steps. A step can be fractional.
    pub fn adjust_viewport(
        &mut self,
        atlas: &MapAtlas,
        access: MapAccess<'_>,
        aspect: f32,
        pan: Vec2,
        zoom_steps: f32,
    ) {
        let level = self.level(atlas, access);
        if zoom_steps.is_finite() && zoom_steps != 0.0 {
            self.zoom_level(&level, aspect, zoom_steps);
        }
        if pan.is_finite() && pan != Vec2::ZERO {
            self.pan_level(&level, aspect, pan);
        }
    }

    /// Scale the viewport by the change in distance between two touch points.
    /// Keep the map point at `from` under `to`. Both positions are viewport fractions.
    pub fn pinch_viewport(
        &mut self,
        atlas: &MapAtlas,
        access: MapAccess<'_>,
        aspect: f32,
        from: Vec2,
        to: Vec2,
        scale: f32,
    ) {
        if !from.is_finite()
            || !to.is_finite()
            || !scale.is_finite()
            || scale <= 0.0
            || (from == to && scale == 1.0)
        {
            return;
        }
        let level = self.level(atlas, access);
        let Frame { rect, zoom } = self.frame(&level, aspect);
        let new_zoom = (zoom * scale).clamp(MAP_ZOOM_MIN, MAP_BROWSER_ZOOM_MAX);
        let extent = rect.size() * (zoom / new_zoom);
        let anchor = rect.min + rect.size() * from;
        let centre = clamp_centre(
            level.bounds,
            anchor - extent * (to - Vec2::splat(0.5)),
            extent,
        );
        self.set_viewport(
            &level,
            Viewport::Manual {
                centre,
                zoom: new_zoom,
            },
        );
    }

    fn zoom_level(&mut self, level: &Level, aspect: f32, steps: f32) {
        let Frame { rect, zoom } = self.frame(level, aspect);
        let centre =
            if steps > 0.0 && zoom == 1.0 && !matches!(self.viewport, Viewport::Manual { .. }) {
                self.selected(level)
                    .and_then(|id| level.entry_bounds(id))
                    .map_or(rect.center(), |bounds| bounds.center())
            } else {
                rect.center()
            };
        let next = (zoom * MAP_ZOOM_STEP.powf(steps)).clamp(MAP_ZOOM_MIN, MAP_BROWSER_ZOOM_MAX);
        // A wider view shows more of the map, and not the space beside it.
        let centre = if steps < 0.0 {
            fill_centre(level.bounds, centre, rect.size() * (zoom / next))
        } else {
            centre
        };
        self.set_viewport(level, Viewport::Manual { centre, zoom: next });
    }

    fn pan_level(&mut self, level: &Level, aspect: f32, delta: Vec2) {
        let Frame { rect, zoom } = self.frame(level, aspect);
        let centre = clamp_centre(
            level.bounds,
            rect.center() + rect.size() * delta,
            rect.size(),
        );
        self.set_viewport(level, Viewport::Manual { centre, zoom });
    }

    fn set_viewport(&mut self, level: &Level, viewport: Viewport) {
        self.location
            .get_or_insert_with(|| Location::of(&level.atlas.entries[level.id.0]));
        self.viewport = viewport;
    }

    /// Apply one input. The host owns the effect of an accepted travel request.
    pub fn apply<'a>(
        &mut self,
        atlas: &MapAtlas<'a>,
        access: MapAccess<'_>,
        aspect: f32,
        action: MapAction,
    ) -> MapOutcome<'a> {
        let list_open = self.places.is_some() || self.pile || self.card.is_some();
        let action = match action {
            MapAction::Roam { dx, dy, .. } if list_open => {
                if dx == 0 && dy == 0 { return MapOutcome::Stay; }
                MapAction::Move(dx, dy)
            }
            MapAction::RepeatList(dy) if self.places.is_some() && self.card.is_none() => MapAction::Move(0, dy),
            MapAction::RepeatList(_) => return MapOutcome::Stay,
            other => other,
        };
        if action == MapAction::Home {
            *self = Self { shortcuts: std::mem::take(&mut self.shortcuts),
            stars: std::mem::take(&mut self.stars), ..default() };
            return MapOutcome::Stay;
        }
        if let MapAction::HoldPlaces(ms) = action {
            if let Some((key, elapsed)) = self.hold.as_mut() {
                *elapsed = elapsed.saturating_add(ms);
                if *elapsed >= 450 {
                    let target = atlas.entries.iter().find(|entry| key.matches(entry)).and_then(Entry::room);
                    self.hold = None;
                    self.places = None;
                    if let Some(room) = target { return MapOutcome::ToggleStar(room_id(room)); }
                }
            }
            return MapOutcome::Stay;
        }
        self.hold = None;
        if action == MapAction::Places {
            let level = self.level(atlas, access);
            self.hold = self.selected(&level).map(|id| (Location::of(&atlas.entries[id.0]), 0));
        }
        if action == MapAction::Star {
            let level = self.level(atlas, access);
            if let Some(room) = self.selected(&level).and_then(|id| atlas.entries[id.0].room()) {
                return MapOutcome::ToggleStar(room_id(room));
            }
            return MapOutcome::Stay;
        }
        if action == MapAction::Search {
            self.card = None;
            self.pile = false;
            self.places = Some(PlaceList { query: Some(String::new()), ..default() });
        }
        if action == MapAction::Places {
            self.pointer = false;
            self.card = None;
            self.pile = false;
            self.ring = None;
            if self.places.take().is_some() { return MapOutcome::Stay; }
            let mut list = PlaceList::default();
            if let Some(id) = access.current_room.and_then(|key| atlas.find_room(key)) {
                let mut group = atlas.entries[id.0].parent;
                while group != ROOT {
                    list.expanded.insert(Location::of(&atlas.entries[group.0]).key);
                    group = atlas.entries[group.0].parent;
                }
            }
            self.places = Some(list);
        }
        if self.places.is_some() && self.card.is_none() {
            return self.browse_places(atlas, access, aspect, action);
        }
        let level = self.level(atlas, access);
        if matches!(action, MapAction::Move(..) | MapAction::Confirm | MapAction::StepZoom(_)) {
            self.pointer = false;
        }
        let selected = self.selected(&level);
        let detail = atlas.entries[level.id.0].room();
        let action = match action {
            MapAction::StepZoom(n) if n > 0 && self.card.is_some() => {
                selected.map(MapAction::Open).unwrap_or(MapAction::Zoom(n))
            }
            MapAction::StepZoom(n) if n < 0 && level.id != ROOT && self.frame(&level, aspect).zoom <= 1. => MapAction::Up,
            MapAction::StepZoom(n) => MapAction::Zoom(n),
            other => other,
        };
        if let MapAction::Roam { x, y, .. } = action {
            self.pointer = false;
            self.reverse = None;
            let frame = self.frame(&level, aspect).rect;
            let start = self.ring.unwrap_or_else(|| selected.and_then(|id| level.entry_bounds(id))
                .map_or(Vec2::splat(0.5), |bounds| (bounds.center() - frame.min) / frame.size()));
            let scale = Vec2::new(aspect.max(0.1), 1.);
            let point = (start + Vec2::new(x as f32, y as f32) / 32767. / scale)
                .clamp(Vec2::splat(0.01), Vec2::splat(0.99));
            self.ring = Some(point);
            let world = frame.min + frame.size()*point;
            let near = level.entries.iter().filter_map(|row| {
                let area = level.entry_bounds(row.id)?;
                let gap = (world - world.clamp(area.min, area.max)) / frame.size() * scale;
                (gap.length() <= 40./600.).then_some((row.id, gap.length_squared()))
            }).min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((id, _)) = near {
                self.selected = Some(Location::of(&atlas.entries[id.0]));
            }
            return MapOutcome::Stay;
        }
        self.ring = None;
        let reverse = self.reverse.take();
        if self.pile {
            let ids = level.pile(selected);
            match action {
                MapAction::Up => { self.pile = false; return MapOutcome::Stay; }
                MapAction::Move(x, y) if !ids.is_empty() => {
                    let index = ids.iter().position(|id| Some(*id) == selected).unwrap_or(0);
                    let delta = if y == 0 { x } else { y };
                    let index = (index as i32 + i32::from(delta)).rem_euclid(ids.len() as i32);
                    self.reveal(&level, ids[index as usize], aspect);
                    return MapOutcome::Stay;
                }
                _ => self.pile = false,
            }
        } else if action == MapAction::Confirm && self.card.is_none() && level.pile(selected).len() > 1 {
            self.pile = true;
            return MapOutcome::Stay;
        }
        if let Some(choice) = self.card_choice(&level, access.can_travel) {
            let id = selected.expect("a card has a selected room");
            match action {
                MapAction::Up => { self.card = None; return MapOutcome::Stay; }
                MapAction::Move(dx, dy) => {
                    if access.can_travel {
                        let next = if dx > 0 || dy > 0 { MapCardChoice::LookInside } else { MapCardChoice::Travel };
                        self.card = Some((Location::of(&atlas.entries[id.0]), next));
                    }
                    return MapOutcome::Stay;
                }
                MapAction::Confirm if choice == MapCardChoice::LookInside => {
                    self.open(atlas, id);
                    return MapOutcome::Stay;
                }
                MapAction::Travel | MapAction::Confirm => {
                    if let Some(room) = atlas.entries[id.0].room().filter(|_| access.can_travel) {
                        self.card = None;
                        return MapOutcome::TravelTo(room_id(room));
                    }
                    return MapOutcome::Stay;
                }
                _ => (),
            }
        }
        self.card = None;
        if let Some(id) = selected.filter(|id| action == MapAction::Confirm && detail.is_none() && atlas.entries[id.0].room().is_some())
        {
            let choice = if access.can_travel { MapCardChoice::Travel } else { MapCardChoice::LookInside };
            self.card = Some((Location::of(&atlas.entries[id.0]), choice));
            return MapOutcome::Stay;
        }
        let action = match action {
            MapAction::Confirm => match selected.filter(|_| detail.is_none()).map(MapAction::Open)
            {
                Some(action) => action,
                None => return MapOutcome::Stay,
            },
            action => action,
        };
        match action {
            MapAction::Up if level.id == ROOT => return MapOutcome::Close,
            MapAction::Up => {
                let current = &atlas.entries[level.id.0];
                self.open(atlas, current.parent);
                let parent = self.level(atlas, access);
                self.reveal(&parent, level.id, aspect);
                let entrance = current.entrances.iter()
                    .find(|entrance| Some(entrance.destination) == level.current)
                    .or_else(|| current.entrances.first());
                if let Some(entrance) = entrance {
                    let (centre, zoom) = room_context(parent.bounds, room_rect(entrance.outside), aspect);
                    self.set_viewport(&parent, Viewport::Manual { centre, zoom });
                }
            }
            MapAction::Open(id)
                if detail.is_none() && level.entries.iter().any(|entry| entry.id == id) =>
            {
                self.open(atlas, id);
            }
            MapAction::Move(dx, dy) => {
                let direction = Vec2::new(f32::from(dx), f32::from(dy));
                let back = reverse.as_ref()
                    .filter(|(_, x, y)| dx == -*x && dy == -*y)
                    .and_then(|(from, ..)| level.entries.iter()
                        .find(|row| from.matches(&atlas.entries[row.id.0])).map(|row| row.id));
                if let Some(next) = back.or_else(|| level.directional(selected, direction)) {
                    self.reverse = selected.map(|id| (Location::of(&atlas.entries[id.0]), dx, dy));
                    self.reveal(&level, next, aspect);
                }
            }
            MapAction::Browse(step) if !level.entries.is_empty() => {
                let index = level
                    .entries
                    .iter()
                    .position(|entry| Some(entry.id) == selected)
                    .unwrap_or(0);
                let index = (index as i32 + i32::from(step)).rem_euclid(level.entries.len() as i32);
                self.reveal(&level, level.entries[index as usize].id, aspect);
            }
            MapAction::Zoom(step) => self.zoom_level(&level, aspect, f32::from(step)),
            MapAction::Pan(x, y) => {
                self.pan_level(&level, aspect, Vec2::new(f32::from(x), f32::from(y)) * 0.18)
            }
            MapAction::Fit => self.set_viewport(&level, Viewport::Fit),
            MapAction::Travel if access.can_travel => {
                if let Some(room) = detail {
                    return MapOutcome::TravelTo(room_id(room));
                }
            }
            _ => {}
        }
        MapOutcome::Stay
    }

    fn browse_places<'a>(&mut self, atlas: &MapAtlas<'a>, access: MapAccess<'_>, aspect: f32, action: MapAction) -> MapOutcome<'a> {
        let list = self.places.as_mut().unwrap();
        if let Some(query) = &mut list.query {
            match action {
                MapAction::Type(c) => { if query.len() < 96 { query.push(c); } list.cursor = 0; }
                MapAction::Erase => { query.pop(); list.cursor = 0; }
                MapAction::Up => { list.query = None; list.cursor = 0; }
                _ => (),
            }
        } else if action == MapAction::Up {
            self.places = None;
            return MapOutcome::Stay;
        }
        let rows = list.rows(atlas, access, &self.stars);
        if rows.is_empty() { return MapOutcome::Stay; }
        match action {
            MapAction::Move(_, dy) if dy != 0 => {
                list.cursor = (list.cursor as i32 + i32::from(dy)).rem_euclid(rows.len() as i32) as usize;
            }
            MapAction::Place(i) => list.cursor = i,
            _ => (),
        }
        list.cursor = list.cursor.min(rows.len()-1);
        let id = rows[list.cursor].0;
        let entry = &atlas.entries[id.0];
        let choose = matches!(action, MapAction::Confirm | MapAction::Place(_));
        if entry.room().is_none() {
            let key = Location::of(entry).key;
            if action == MapAction::Move(-1, 0) || (choose && list.expanded.contains(&key)) {
                list.expanded.remove(&key);
            } else if choose || action == MapAction::Move(1, 0) {
                list.expanded.insert(key);
            }
        } else if choose {
            let choice = if access.can_travel { MapCardChoice::Travel } else { MapCardChoice::LookInside };
            self.card = Some((Location::of(entry), choice));
        }
        self.location = Some(Location::of(&atlas.entries[entry.parent.0]));
        self.viewport = Viewport::Fit;
        let level = self.level(atlas, access);
        self.reveal(&level, id, aspect);
        MapOutcome::Stay
    }

    fn open(&mut self, atlas: &MapAtlas, id: MapEntryId) {
        let entry = &atlas.entries[id.0];
        *self = Self {
            shortcuts: std::mem::take(&mut self.shortcuts),
            stars: std::mem::take(&mut self.stars),
            pointer: self.pointer,
            location: Some(Location::of(entry)),
            viewport: Viewport::Fit,
            ..Self::default()
        };
    }

    fn reveal(&mut self, level: &Level, id: MapEntryId, aspect: f32) {
        self.selected = Some(Location::of(&level.atlas.entries[id.0]));
        let Some(bounds) = level.entry_bounds(id) else {
            return;
        };
        let Frame { rect, zoom } = self.frame(level, aspect);
        let centre = bounds.center();
        if !rect.contains(centre) {
            self.set_viewport(level, Viewport::Manual { centre, zoom });
        } else if self.location.is_none() {
            self.set_viewport(
                level,
                Viewport::Manual {
                    centre: rect.center(),
                    zoom,
                },
            );
        }
    }
}

impl Level<'_> {
    fn links(&self, selected: Option<MapEntryId>) -> impl Iterator<Item = [Vec2; 2]> + '_ {
        let rooms: BTreeSet<_> = self.entries.iter()
            .filter(|entry| entry.markers.is_empty())
            .map(|entry| entry.id.0)
            .collect();
        let mut linked = BTreeSet::new();
        let mut links = Vec::new();
        for visible in self.entries.iter().filter(|entry| entry.visited) {
            let source = &self.atlas.entries[visible.id.0];
            for room in &source.pieces {
                // On the world map a door marks a building. Its interior
                // can occupy a distant part of the editor canvas, so only the
                // doors of the selected place have a line there.
                let interior = self.atlas.entries[self.id.0].parent != ROOT;
                let door = |exit: &&super::view::MapDoor| interior || selected.is_some_and(|id| {
                    id == visible.id || self.atlas.find_room(&exit.target_room) == Some(id)
                });
                for exit in room.doors.iter().filter(door).chain(&room.edge_exits) {
                    let Some(target) = self.atlas.find_room(&exit.target_room) else { continue };
                    if visible.id == target || !rooms.contains(&target.0)
                        || (exit.secret && !self.entries.iter().any(|entry| entry.id == target && entry.visited))
                    {
                        continue;
                    }
                    let other = &self.atlas.entries[target.0];
                    let from = room.world_min + exit.at;
                    // Two rooms can have several passages at different heights.
                    // Prefer the named landing even if another return is closer.
                    let to = other.pieces.iter().flat_map(|piece| {
                        piece.doors.iter().chain(&piece.edge_exits).filter_map(|back| {
                            let exact = !exit.target_zone.is_empty() && back.zone == exit.target_zone;
                            (exact || self.atlas.find_room(&back.target_room) == Some(visible.id))
                                .then_some((!exact, piece.world_min + back.at))
                        })
                    }).min_by(|(a, p), (b, q)| a.cmp(b).then_with(|| p.distance_squared(from).total_cmp(&q.distance_squared(from))))
                        .map(|(_, point)| point)
                        .or_else(|| other.room_bounds().map(|rect| rect.center()));
                    if let Some(to) = to {
                        let mut ends = [(visible.id.0, from.x.to_bits(), from.y.to_bits()),
                                        (target.0, to.x.to_bits(), to.y.to_bits())];
                        ends.sort_unstable();
                        if linked.insert(ends) {
                            links.push([from, to]);
                        }
                    }
                }
            }
        }
        links.into_iter()
    }

    fn entry_bounds(&self, id: MapEntryId) -> Option<Rect> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| entry.markers.first().copied().unwrap_or(entry.bounds))
    }

    fn pile(&self, selected: Option<MapEntryId>) -> Vec<MapEntryId> {
        let Some(origin) = selected.and_then(|id| self.entry_bounds(id)) else { return Vec::new() };
        self.entries.iter().filter(|item| {
            self.atlas.entries[item.id.0].room().is_some()
                && item.bounds.contains(origin.center()) && origin.contains(item.bounds.center())
        }).map(|item| item.id).collect()
    }

    fn directional(&self, selected: Option<MapEntryId>, direction: Vec2) -> Option<MapEntryId> {
        let selected = selected?;
        let origin = self.entry_bounds(selected)?;
        // A door can join rooms that are far apart on the editor grid.
        let neighbours: BTreeSet<_> = self.atlas.entries[selected.0].pieces.iter()
            .flat_map(|room| room.doors.iter().chain(&room.edge_exits))
            .filter(|exit| !exit.secret)
            .filter_map(|exit| self.atlas.find_room(&exit.target_room))
            .collect();
        let direction = direction.normalize_or_zero();
        let across = direction.perp();
        self.entries.iter().filter_map(|entry| {
            let target = entry.markers.first().copied().unwrap_or(entry.bounds);
            let delta = target.center() - origin.center();
            if delta.dot(direction) <= 0. { return None; }
            let extent = (target.size() + origin.size()) * 0.5;
            let gap = (delta.abs() - extent).max(Vec2::ZERO) * delta.signum();
            let forward = gap.dot(direction);
            let side = gap.dot(across).abs();
            if forward < 0. || side > 3.0_f32.sqrt() * forward { return None; }
            let linked = neighbours.contains(&entry.id)
                && delta.dot(across).abs() <= 3.0_f32.sqrt() * delta.dot(direction);
            Some((entry.id, !linked, forward + 2.5 * side, delta.dot(across).abs(), delta.length_squared()))
        }).min_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.total_cmp(&b.2)).then_with(|| a.3.total_cmp(&b.3)).then_with(|| a.4.total_cmp(&b.4)))
          .map(|(id, ..)| id)
    }
}

fn fit_height(bounds: Rect, aspect: f32) -> f32 {
    let size = bounds.size().max(Vec2::ONE);
    size.y.max(size.x / aspect) * 1.10
}

fn room_context(bounds: Rect, room: Rect, aspect: f32) -> (Vec2, f32) {
    let viewport = if aspect.is_finite() { aspect.clamp(0.1, 10.0) } else { 1.0 };
    let room_height = fit_height(room, viewport) * ROOM_CONTEXT;
    let zoom = (fit_height(bounds, viewport) / room_height).clamp(1.0, OPENING_ZOOM_MAX);
    let centre = if zoom > 1.0 { room.center() } else { bounds.center() };
    (centre, zoom)
}

/// The centre nearest to `centre` with which the view is full of the map, with
/// a small margin. On an axis that the view is wider than, the middle.
fn fill_centre(bounds: Rect, centre: Vec2, extent: Vec2) -> Vec2 {
    let inset = extent * 0.44;
    let (low, high) = (bounds.min + inset, bounds.max - inset);
    Vec2::new(
        if low.x < high.x { centre.x.clamp(low.x, high.x) } else { bounds.center().x },
        if low.y < high.y { centre.y.clamp(low.y, high.y) } else { bounds.center().y },
    )
}

fn clamp_centre(bounds: Rect, centre: Vec2, extent: Vec2) -> Vec2 {
    let overscroll = extent * 0.25;
    centre.clamp(bounds.min - overscroll, bounds.max + overscroll)
}

fn room_rect(room: &MapRoomNode) -> Rect {
    Rect::from_corners(
        room.world_min,
        room.world_min + room.world_size.abs().max(Vec2::ONE),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapMenuState;

    fn room(id: &str, world: &str, min: Vec2) -> MapRoomNode {
        MapRoomNode {
            id: id.into(),
            title: id.into(),
            world: world.into(),
            world_min: min,
            world_size: Vec2::splat(300.0),
            ..Default::default()
        }
    }

    #[test]
    fn a_visit_reveals_the_world_and_its_parent_card() {
        let rooms = [room("town", "frontier", Vec2::ZERO), room("crater", "moon", Vec2::ZERO)];
        let hierarchy = MapHierarchy {
            world_places: BTreeMap::from([
                ("moon".into(), WorldMapPlace::In("frontier".into())),
                ("frontier".into(), WorldMapPlace::Under("Places".into())),
            ]),
            found_worlds: BTreeSet::from(["frontier".into(), "moon".into()]),
            ..default()
        };
        let atlas = MapAtlas::new(&rooms, Some(&hierarchy));
        let mut browser = MapBrowser::default();
        let visits = BTreeSet::new();
        let unseen = MapAccess { current_room: None, visited: &visits, reveal_all: false, can_travel: false };
        assert!(browser.view(&atlas, unseen, 1.7).entries.is_empty());
        let visits = BTreeSet::from(["crater".into()]);
        let seen = MapAccess { visited: &visits, ..unseen };
        assert_eq!(browser.view(&atlas, seen, 1.7).entries[0].title, "Places");
        let here = MapAccess { current_room: Some("crater"), ..unseen };
        assert_eq!(browser.view(&atlas, here, 1.7).title, "Moon");
        for (parent, child) in [("Frontier", "Moon"), ("Places", "Frontier"), ("Dimensions", "Places")] {
            browser.apply(&atlas, here, 1.7, MapAction::Up);
            let view = browser.view(&atlas, here, 1.7);
            assert_eq!(view.title, parent);
            assert!(view.entries.iter().any(|entry| entry.here && entry.title == child));
        }
    }

    #[test]
    fn a_dimension_has_its_emblem_on_its_card_and_its_land_behind_its_rooms() {
        let rooms = [room("town", "frontier", Vec2::ZERO), room("crater", "moon", Vec2::ZERO), room("plain", "sea", Vec2::ZERO)];
        let hierarchy = MapHierarchy {
            world_places: BTreeMap::from([
                ("moon".into(), WorldMapPlace::In("frontier".into())),
                ("frontier".into(), WorldMapPlace::Under("Places".into())),
            ]),
            world_art: BTreeMap::from([("frontier".into(), "map/frontier".into())]),
            ..default()
        };
        let atlas = MapAtlas::new(&rooms, Some(&hierarchy));
        let visits = BTreeSet::new();
        let access = MapAccess { current_room: Some("crater"), visited: &visits, reveal_all: true, can_travel: false };
        let mut browser = MapBrowser::default();
        // The moon has no art of its own: it is in the country of its parent.
        let (land, part) = browser.view(&atlas, access, 2.0).land.expect("a land");
        assert_eq!(land, "map/frontier_land.png");
        assert!(part.min.cmpge(Vec2::ZERO).all() && part.max.cmple(Vec2::ONE).all() && !part.is_empty(), "{part:?}");
        while browser.view(&atlas, access, 2.0).title != "Dimensions" {
            browser.apply(&atlas, access, 2.0, MapAction::Up);
        }
        let view = browser.view(&atlas, access, 2.0);
        assert_eq!(view.land, None);
        let emblem = |title: &str| view.entries.iter().find(|entry| entry.title == title).unwrap().emblem.as_deref();
        assert_eq!(emblem("Places"), Some("map/frontier_emblem.png"));
        assert_eq!(emblem("Sea"), None);
        let mut view = view.clone();
        view.resolve_pictures(|_| None);
        assert!(view.entries.iter().all(|entry| entry.emblem.is_none()), "a missing picture leaves a plain card");
    }

    #[test]
    fn the_card_uses_the_room_under_the_cursor_or_in_the_list() {
        use MapAction::*;
        let rooms = [
            room("home", "frontier", Vec2::ZERO),
            room("near", "frontier", Vec2::new(350., 0.)),
            room("harbour", "sea", Vec2::ZERO),
        ];
        let atlas = MapAtlas::new(&rooms, None).with_recent(&["home".into(), "harbour".into()]);
        let visits = BTreeSet::new();
        let access = MapAccess {
            current_room: Some("home"),
            visited: &visits,
            reveal_all: true,
            can_travel: true,
        };
        let run = |steps: &[MapAction]| {
            let mut browser = MapBrowser::default();
            let mut outcome = MapOutcome::Stay;
            for &step in steps {
                assert_eq!(outcome, MapOutcome::Stay);
                outcome = browser.apply(&atlas, access, 1.6, step);
            }
            outcome
        };
        let right = Move(1, 0);
        assert_eq!(run(&[right, Confirm, Confirm]), MapOutcome::TravelTo("near"));
        assert_eq!(run(&[right, Move(-1, 0), Confirm, Confirm]), MapOutcome::TravelTo("home"));
        assert_eq!(run(&[Places, Confirm, Confirm]), MapOutcome::TravelTo("harbour"));
        assert_eq!(run(&[Search, Type('N'), Type('e'), Confirm, Confirm]), MapOutcome::TravelTo("near"));
        assert_eq!(run(&[right, Places, HoldPlaces(600)]), MapOutcome::ToggleStar("near"));
    }

    #[test]
    fn two_passages_on_one_side_keep_their_own_landings() {
        use crate::map::view::MapDoor;
        let mut west = room("west", "valley", Vec2::ZERO);
        let mut east = room("east", "valley", Vec2::new(300.0, 0.0));
        for (id, y) in [("ridge", 50.0), ("mine", 250.0)] {
            west.edge_exits.push(MapDoor {
                zone: format!("west_{id}"), target_zone: format!("east_{id}"),
                target_room: east.id.clone(), at: Vec2::new(292.0, y), secret: false,
            });
            east.edge_exits.push(MapDoor {
                zone: format!("east_{id}"), target_zone: format!("west_{id}"),
                target_room: west.id.clone(), at: Vec2::new(8.0, y), secret: false,
            });
        }
        let rooms = [west, east, room("hub", "sandbox", Vec2::ZERO)];
        let atlas = MapAtlas::new(&rooms, None);
        let access = MapAccess {
            current_room: Some("west"), visited: &BTreeSet::new(), reveal_all: true, can_travel: false,
        };
        let map = MapBrowser::default().view(&atlas, access, 1.7);
        assert_eq!(map.links.len(), 2);
        assert_ne!(map.links[0][0].y, map.links[1][0].y);
        for [from, to] in map.links {
            assert_eq!(from.y, to.y);
        }
    }

    #[test]
    fn nested_groups_keep_overlapping_rooms_accessible() {
        let state = MapMenuState {
            rooms: vec![
                room("home", "world.sandbox_ldtk", Vec2::ZERO),
                room("entrance", "world.art_ldtk", Vec2::ZERO),
                room("crypt", "world.art_ldtk", Vec2::ZERO),
            ],
            reveal_all: true,
            ..Default::default()
        };
        let hierarchy = MapHierarchy {
            room_groups: BTreeMap::from([
                (
                    "entrance".into(),
                    vec!["Overworld".into(), "Dungeon".into()],
                ),
                ("crypt".into(), vec!["Overworld".into(), "Dungeon".into()]),
            ]),
            ..Default::default()
        };
        let atlas = MapAtlas::new(&state.rooms, Some(&hierarchy));
        let mut browser = MapBrowser::default();
        let access = MapAccess {
            current_room: Some("home"),
            visited: &state.visited,
            reveal_all: true,
            can_travel: true,
        };
        let view = |browser: &MapBrowser| browser.view(&atlas, access, 1.7);
        let apply = |browser: &mut MapBrowser, action| browser.apply(&atlas, access, 1.7, action);
        let initial = view(&browser);
        assert_eq!(initial.title, "Sandbox");
        assert!(initial.entries[0].selected && initial.entries[0].here);
        assert_eq!(apply(&mut browser, MapAction::Up), MapOutcome::Stay);
        assert_eq!(
            view(&browser)
                .entries
                .iter()
                .map(|item| (item.title.as_str(), item.here))
                .collect::<Vec<_>>(),
            [("Sandbox", true), ("Art", false)]
        );
        assert_eq!(apply(&mut browser, MapAction::Move(1, 0)), MapOutcome::Stay);
        for title in ["Art", "Overworld", "Dungeon"] {
            assert_eq!(apply(&mut browser, MapAction::Confirm), MapOutcome::Stay);
            assert_eq!(view(&browser).title, title);
        }
        assert_eq!(
            view(&browser).entries[0].pieces,
            view(&browser).entries[1].pieces
        );
        apply(&mut browser, MapAction::Browse(1));
        apply(&mut browser, MapAction::Confirm);
        assert_eq!(view(&browser).pile.len(), 2);
        apply(&mut browser, MapAction::Confirm);
        assert_eq!(view(&browser).card, Some(MapCardChoice::Travel));
        assert_eq!(apply(&mut browser, MapAction::Confirm), MapOutcome::TravelTo("crypt"));
        apply(&mut browser, MapAction::Confirm);
        apply(&mut browser, MapAction::Confirm);
        apply(&mut browser, MapAction::Move(0, 1));
        apply(&mut browser, MapAction::Confirm);
        assert_eq!(view(&browser).title, "crypt");
        assert_eq!(
            browser.apply(
                &atlas,
                MapAccess {
                    can_travel: false,
                    ..access
                },
                1.7,
                MapAction::Travel
            ),
            MapOutcome::Stay
        );
        assert_eq!(
            apply(&mut browser, MapAction::Travel),
            MapOutcome::TravelTo("crypt")
        );
        apply(&mut browser, MapAction::Up);
        assert_eq!(
            view(&browser)
                .entries
                .iter()
                .find(|item| item.selected)
                .unwrap()
                .title,
            "crypt"
        );
    }

    #[test]
    fn a_dungeon_chart_opens_at_its_entrance_and_owns_its_rooms() {
        use crate::map::view::MapDoor;
        let mut moor = room("Moor", "Country", Vec2::ZERO);
        moor.doors.push(MapDoor { at: Vec2::new(172.0, 205.0), target_room: "Vestibule".into(), ..default() });
        let mut vestibule = room("Vestibule", "Country", Vec2::new(9000.0, 500.0));
        vestibule.group_path = vec!["Barrows".into()];
        vestibule.doors.push(MapDoor { at: Vec2::new(200.0, 210.0), target_room: "Crypt".into(), ..default() });
        let mut crypt = room("Crypt", "Country", Vec2::new(9400.0, 950.0));
        crypt.group_path = vestibule.group_path.clone();
        let rooms = [moor, vestibule, crypt, room("Hub", "Sandbox", Vec2::ZERO)];
        let atlas = MapAtlas::new(&rooms, None);
        let visited = BTreeSet::new();
        let outside = MapAccess { current_room: Some("Moor"), visited: &visited, reveal_all: false, can_travel: false };
        let mut browser = MapBrowser::default();
        let world = browser.view(&atlas, outside, 1.7);
        assert_eq!(world.title, "Country");
        assert_eq!(world.entries.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["Moor", "Barrows"]);
        let barrows = &world.entries[1];
        assert_eq!(barrows.kind, MapEntryKind::Landmark);
        assert!(!barrows.pieces[0].intersect(world.entries[0].pieces[0]).is_empty());
        assert!(world.doors.is_empty());

        browser.apply(&atlas, outside, 1.7, MapAction::Open(barrows.id));
        let map = browser.view(&atlas, outside, 1.7);
        assert_eq!(map.title, "Barrows");
        assert_eq!(map.parent_title.as_deref(), Some("Country"));
        assert_eq!(map.entries.len(), 1);
        assert_eq!(map.entries[0].title, "Vestibule");
        assert!(!map.entries[0].visited);

        let inside = MapAccess { current_room: Some("Vestibule"), ..outside };
        let mut browser = MapBrowser::default();
        let map = browser.view(&atlas, inside, 1.7);
        assert!(map.entries[0].here && map.entries[0].selected);
        assert_eq!(map.entries[1].title, "Crypt");
        assert_eq!(map.links.len(), 1);
        browser.apply(&atlas, inside, 1.7, MapAction::Up);
        assert!(browser.view(&atlas, inside, 1.7).entries.iter().any(|e| e.id == barrows.id && e.here));
        browser.apply(&atlas, inside, 1.7, MapAction::Up);
        let root = browser.view(&atlas, inside, 1.7);
        assert_eq!(root.title, "Dimensions");
        assert_eq!(root.entries.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["Country", "Sandbox"]);
    }

    #[test]
    fn stitched_pieces_share_one_selection_and_travel_destination() {
        let mut lobby = room("hub_lobby", "sandbox", Vec2::ZERO);
        let mut basement = room("hub_basement", "sandbox", Vec2::new(0.0, 300.0));
        lobby.area = "hub".into();
        basement.area = lobby.area.clone();
        let rooms = [lobby, basement];
        let atlas = MapAtlas::new(&rooms, None);
        let mut browser = MapBrowser::default();
        let visits = BTreeSet::new();
        let access = MapAccess {
            current_room: Some("hub_basement"),
            visited: &visits,
            reveal_all: false,
            can_travel: true,
        };
        let world = browser.view(&atlas, access, 1.7);
        assert!(!world.room_detail);
        assert_eq!(world.entries.len(), 1);
        assert!(world.entries[0].here);
        assert_eq!(world.entries[0].pieces.len(), 2);
        browser.apply(&atlas, access, 1.7, MapAction::Open(world.entries[0].id));
        assert!(browser.view(&atlas, access, 1.7).room_detail);
        assert_eq!(
            browser.apply(&atlas, access, 1.7, MapAction::Travel),
            MapOutcome::TravelTo("hub")
        );
    }

    #[test]
    fn zoom_and_pan_use_each_levels_bounds() {
        let state = MapMenuState {
            rooms: vec![
                room("home", "sandbox", Vec2::ZERO),
                room("away", "sandbox", Vec2::new(2050.0, 500.0)),
                room("start", "another", Vec2::ZERO),
            ],
            reveal_all: true,
            ..Default::default()
        };
        let atlas = MapAtlas::new(&state.rooms, None);
        let mut browser = MapBrowser::default();
        let access = MapAccess {
            current_room: Some("home"),
            visited: &state.visited,
            reveal_all: true,
            can_travel: false,
        };
        let view = |browser: &MapBrowser| browser.view(&atlas, access, 1.7);
        browser.apply(&atlas, access, 1.7, MapAction::Confirm);
        assert_eq!(view(&browser).card, Some(MapCardChoice::LookInside));
        browser.apply(&atlas, access, 1.7, MapAction::Confirm);
        for title in ["home", "Sandbox", "Dimensions"] {
            let fitted = view(&browser);
            assert_eq!(fitted.title, title);
            browser.apply(&atlas, access, 1.7, MapAction::Zoom(4));
            assert_ne!(fitted.entries, view(&browser).entries);
            let zoomed = view(&browser);
            browser.adjust_viewport(&atlas, access, 1.7, Vec2::new(0.35, 0.2), 0.0);
            assert_ne!(zoomed.entries, view(&browser).entries);
            browser.apply(&atlas, access, 1.7, MapAction::Fit);
            assert_eq!(fitted, view(&browser));
            browser.apply(&atlas, access, 1.7, MapAction::Up);
        }
    }

    #[test]
    fn pinch_tracks_its_midpoint_and_clamps_zoom() {
        let rooms = [
            room("home", "sandbox", Vec2::ZERO),
            room("away", "sandbox", Vec2::new(2050.0, 500.0)),
        ];
        let atlas = MapAtlas::new(&rooms, None);
        let visits = BTreeSet::new();
        let access = MapAccess {
            current_room: None,
            visited: &visits,
            reveal_all: true,
            can_travel: false,
        };
        let mut browser = MapBrowser::default();
        assert_eq!(browser.view(&atlas, access, 1.7).title, "Dimensions");
        let access = MapAccess {
            current_room: Some("home"),
            ..access
        };
        let frame = |browser: &MapBrowser| browser.frame(&browser.level(&atlas, access), 1.7).rect;
        let zoom = |browser: &MapBrowser| browser.frame(&browser.level(&atlas, access), 1.7).zoom;
        let from = Vec2::new(0.4, 0.55);
        let to = Vec2::new(0.65, 0.7);
        let point = |frame: Rect, at: Vec2| frame.min + frame.size() * at;
        let initial = frame(&browser);
        let anchor = point(initial, from);

        browser.pinch_viewport(&atlas, access, 1.7, from, to, 2.0);
        let zoomed = frame(&browser);
        assert!((point(zoomed, to) - anchor).length() < 0.01);
        assert!((zoomed.size() * 2.0 - initial.size()).length() < 0.01);

        browser.pinch_viewport(&atlas, access, 1.7, to, from, 0.5);
        assert!((frame(&browser).min - initial.min).length() < 0.01);
        browser.pinch_viewport(&atlas, access, 1.7, from, from, 100.0);
        assert_eq!(zoom(&browser), MAP_BROWSER_ZOOM_MAX);
        browser.pinch_viewport(&atlas, access, 1.7, from, from, 0.001);
        assert_eq!(zoom(&browser), MAP_ZOOM_MIN);
    }

    #[test]
    fn new_map_centres_on_the_room_in_its_group_and_zoom_out_shows_more() {
        let rooms = [
            room("home", "frontier", Vec2::ZERO),
            room("near", "frontier", Vec2::new(350.0, 0.0)),
            room("away", "frontier", Vec2::new(4600.0, 0.0)),
        ];
        let hierarchy = MapHierarchy {
            room_groups: rooms
                .iter()
                .map(|room| (room.id.clone(), vec!["Railway".into()]))
                .collect(),
            ..Default::default()
        };
        let atlas = MapAtlas::new(&rooms, Some(&hierarchy));
        let visits = BTreeSet::new();
        let access = MapAccess {
            current_room: Some("home"),
            visited: &visits,
            reveal_all: true,
            can_travel: false,
        };
        for aspect in [1.2, 2.0] {
            let mut browser = MapBrowser::default();
            let view = |browser: &MapBrowser| browser.view(&atlas, access, aspect);
            let local = view(&browser);
            assert_eq!(local.title, "Railway");
            assert_eq!(local.parent_title.as_deref(), Some("Frontier"));
            assert!(!local.room_detail);
            let home = &local.entries[0];
            assert!(home.here && home.selected);
            assert!((home.pieces[0].center() - Vec2::splat(0.5)).length() < 0.001);
            assert!(!local.entries[1].pieces.is_empty());
            assert!(local.entries[2].pieces.is_empty());

            browser.apply(&atlas, access, aspect, MapAction::Zoom(-1));
            let zoomed_out = view(&browser);
            assert!(zoomed_out.entries[0].pieces[0].width() < home.pieces[0].width());
            assert!(zoomed_out.entries[1].pieces[0].max.x < local.entries[1].pieces[0].max.x);

            let mut browser = MapBrowser::default();
            browser.apply(&atlas, access, aspect, MapAction::Fit);
            let fitted = view(&browser);
            assert!(fitted.entries.iter().all(|entry| !entry.pieces.is_empty()));
            assert!(fitted.entries[0].selected);
        }
    }
}
