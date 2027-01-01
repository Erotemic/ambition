//! What the author moved and took out, and has not saved.
//!
//! The game shows a draft at once, on the objects that are in the room, and no
//! file changes. So an author arranges many things, looks at the result from
//! any place, compares it with the room as it was, and then saves all of it as
//! one revision or throws it away.
use super::*;
use ambition_platformer2d::render::rendering::spatial_scenery::{SceneryBatch, SceneryBatched};
use ambition_platformer2d::render::rendering::shrine_visuals::ShrineVisual;
use ambition_platformer2d::render::rendering::{ActorNameplateVisual, FeatureVisual, LoadingZoneVisual};
use std::collections::BTreeMap;

pub(super) type Key = (Kind, String);

/// How an object differs from the room as saved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Change {
    /// Room pixels, y down. z is the depth of a card.
    pub by: Vec3,
    pub gone: bool,
    /// A copy, which no file has yet.
    pub born: bool,
}

/// All that differs from the room as saved, and so one step of the history.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Changes {
    things: BTreeMap<Key, Change>,
    /// The strokes of the brush, in order.
    strokes: Vec<layers::Stroke>,
    /// How far each point of a route was moved from its route, by the object
    /// that has the route.
    points: BTreeMap<(String, usize), Vec2>,
}

impl Changes {
    fn is_empty(&self) -> bool {
        self.things.is_empty() && self.strokes.is_empty() && self.points.is_empty()
    }
}

impl std::ops::Deref for Changes {
    type Target = BTreeMap<Key, Change>;
    fn deref(&self) -> &Self::Target { &self.things }
}

impl std::ops::DerefMut for Changes {
    fn deref_mut(&mut self) -> &mut Self::Target { &mut self.things }
}

/// What the panel says while [`RoomEditor::waits`] holds an edit.
pub(super) const READING: &str = "Reading the ground of the room…";

/// An object as it was when the author first touched it.
struct Home {
    object: Object,
    /// What this is a copy of.
    of: Option<Key>,
    /// The operation that adds it, for a thing that no file has.
    made: Option<Made>,
    /// The painted ground that goes with it, as it was after the first `after` strokes.
    ground: Vec<layers::Stroke>,
    after: usize,
    /// It rested on a floor.
    stood: bool,
    /// The picture that shows it, and where that was.
    picture: Option<Picture>,
    shown: Change,
}

/// A new thing: what the writer is asked for, and its size in the room.
#[derive(Clone, Debug)]
struct Made {
    op: serde_json::Value,
    size: Vec2,
    /// The air in front of a card: that of the room's nearest one in depth.
    haze: [f32; 4],
}

impl Made {
    /// The object of the map that it will be. A card has none.
    fn entity(&self) -> Option<&serde_json::Value> {
        self.op.get("entity")
    }

    fn op(&self, id: &str, by: Vec3) -> serde_json::Value {
        let mut op = self.op.clone();
        let shift = |at: &mut serde_json::Value| for (axis, by) in [by.x, by.y].into_iter().enumerate() {
            at[axis] = (at[axis].as_f64().unwrap_or_default() + tenth(by)).into();
        };
        if op["op"] == "add_card" {
            op["id"] = id.into();
            shift(&mut op["room_px"]);
            op["z"] = (op["z"].as_f64().unwrap_or_default() + tenth(by.z)).into();
        } else {
            let place = if op["entity"]["foot"].is_array() { "foot" } else { "px" };
            shift(&mut op["entity"][place]);
        }
        op
    }
}

#[derive(Clone, Copy)]
enum Picture {
    Card(Entity, ae::Vec2, f32),
    Prop(Entity, Vec3),
}

impl Picture {
    fn entity(&self) -> Entity {
        match self {
            Self::Card(entity, ..) | Self::Prop(entity, _) => *entity,
        }
    }
}

#[derive(Default)]
pub(super) struct Draft {
    homes: BTreeMap<Key, Home>,
    now: Changes,
    /// Painted ground that the author took in a box, where the files have it.
    boxes: Vec<Object>,
    /// New words of the texts of the room, by iid.
    pub words: BTreeMap<String, String>,
    past: Vec<Changes>,
    future: Vec<Changes>,
    /// Show the room as saved, while the author holds B or the button.
    pub before: bool,
    pub before_button: bool,
}

impl Draft {
    pub(super) fn is_empty(&self) -> bool {
        self.now.is_empty() && self.words.is_empty()
    }

    /// Whether a picture of the room can differ from the files.
    pub(super) fn is_shown(&self) -> bool {
        !self.homes.is_empty() || !self.words.is_empty()
    }

    pub(super) fn has_ground(&self) -> bool {
        !self.boxes.is_empty()
    }

    /// A piece of ground that the author took in a box.
    pub(super) fn piece(&self, id: &str) -> Option<&Object> {
        self.boxes.iter().find(|piece| piece.id == id)
    }

    pub(super) fn now(&self) -> Changes {
        self.now.clone()
    }

    /// Put back what the screen shows. The pictures follow in [`show`].
    pub(super) fn discard(&mut self) {
        self.now = Changes::default();
        self.boxes.clear();
        self.words.clear();
        self.past.clear();
        self.future.clear();
        self.before_button = false;
    }

    /// The files have it now, and the reload shows it.
    pub(super) fn saved(&mut self) {
        *self = Self::default();
    }

    /// End a step that began at `was`, so that one Undo takes it back.
    pub(super) fn step(&mut self, was: Changes) {
        self.now.retain(|_, change| *change != Change::default());
        self.now.points.retain(|_, by| *by != Vec2::ZERO);
        if was != self.now {
            self.past.push(was);
            self.future.clear();
        }
    }

    pub(super) fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub(super) fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    pub(super) fn undo(&mut self) {
        if let Some(was) = self.past.pop() {
            self.future.push(std::mem::replace(&mut self.now, was));
        }
    }

    pub(super) fn redo(&mut self) {
        if let Some(next) = self.future.pop() {
            self.past.push(std::mem::replace(&mut self.now, next));
        }
    }

    /// What the screen shows of an object now.
    pub(super) fn shown(&self, key: &Key) -> Change {
        let change = self.now.get(key).filter(|_| !self.before).copied();
        // A new thing that is taken back, or not yet made in the room as saved.
        let absent = Change { gone: self.is_new(key), ..default() };
        change.unwrap_or(absent)
    }

    pub(super) fn gone(&self, kind: Kind, id: &str) -> bool {
        !self.homes.is_empty() && self.shown(&(kind, id.to_owned())).gone
    }

    /// A copy or an addition, which no file has.
    pub(super) fn is_new(&self, key: &Key) -> bool {
        self.homes.get(key).is_some_and(|home| home.of.is_some() || home.made.is_some())
    }

    /// How far a point of a route is from its route, as the screen shows it.
    pub(super) fn point(&self, of: &str, index: usize) -> Vec2 {
        if self.before || self.now.points.is_empty() { return Vec2::ZERO; }
        self.now.points.get(&(of.to_owned(), index)).copied().unwrap_or_default()
    }

    pub(super) fn set_point(&mut self, of: &str, index: usize, by: Vec2) {
        self.now.points.insert((of.to_owned(), index), by);
    }

    pub(super) fn paint(&mut self, stroke: layers::Stroke) {
        self.now.strokes.push(stroke);
    }

    /// What a new object of the map is, and its fields as the save writes them.
    pub(super) fn new_fields(&self, key: &Key) -> Option<(String, serde_json::Map<String, serde_json::Value>)> {
        let entity = self.homes.get(key)?.made.as_ref()?.entity()?;
        Some((entity["type"].as_str()?.to_owned(), entity["fields"].as_object().cloned().unwrap_or_default()))
    }

    pub(super) fn set_new_field(&mut self, key: &Key, name: &str, value: serde_json::Value) {
        if let Some(made) = self.homes.get_mut(key).and_then(|home| home.made.as_mut()) {
            made.op["entity"]["fields"][name] = value;
        }
    }

    /// The size of a new object of the map that names one.
    pub(super) fn new_size(&self, key: &Key) -> Option<[i64; 2]> {
        serde_json::from_value(self.homes.get(key)?.made.as_ref()?.entity()?["size"].clone()).ok()
    }

    /// Resize it from its top left.
    pub(super) fn set_new_size(&mut self, key: &Key, size: [i64; 2]) {
        let Some(home) = self.homes.get_mut(key) else { return };
        let Some(made) = &mut home.made else { return };
        made.op["entity"]["size"] = size.into();
        made.size = Vec2::new(size[0] as f32, size[1] as f32);
        let top = Vec2::new(home.object.rect.min.x, home.object.rect.max.y);
        home.object.rect = Rect::from_corners(top, top + made.size * Vec2::new(1.0, -1.0));
    }

    /// The new things, and where the draft has them: key, place, and home.
    fn added(&self) -> impl Iterator<Item = (&Key, Rect, &Home)> {
        self.now.iter().filter(|(key, change)| change.born && !change.gone && !self.before && matches!(key.0, Kind::Placement | Kind::Source))
            .filter_map(|(key, change)| {
                let home = self.homes.get(key)?;
                let at = home.object.rect.center() + change.by.truncate() * Vec2::new(1.0, -1.0);
                Some((key, Rect::from_center_size(at, home.object.rect.size()), home))
            })
    }

    /// The new things that the game can draw as a body.
    pub(super) fn stills(&self) -> Vec<stills::Still> {
        self.added().filter_map(|(key, rect, home)| {
            let from = match &home.of {
                Some((_, of)) => stills::From::Copy(of.clone()),
                None => stills::From::Character(home.made.as_ref()?.entity()?["fields"]["character_id"].as_str()?.to_owned()),
            };
            Some(stills::Still { key: key.clone(), rect, from })
        }).collect()
    }

    /// What the draft does to the lights or the sounds of the map, by the name
    /// of the entity. `value` reads one from its place and its fields.
    pub(super) fn sources<T>(
        &self, art: &str, room_size: Vec2, value: impl Fn(&serde_json::Map<String, serde_json::Value>, Vec2) -> Option<T>,
    ) -> Vec<ambition_platformer2d::render::rendering::lamps::SourceDraft<T>> {
        if self.before { return Vec::new(); }
        self.now.iter().filter_map(|(key, change)| {
            let home = self.homes.get(key).filter(|home| key.0 == Kind::Source && home.object.art == art)?;
            let at = home.object.rect.center() * Vec2::new(1.0, -1.0) + room_size * 0.5 + change.by.truncate();
            Some(ambition_platformer2d::render::rendering::lamps::SourceDraft {
                id: key.1.clone(),
                of: home.of.as_ref().map(|(_, of)| of.clone()),
                by: change.by.truncate(),
                gone: change.gone,
                value: self.new_fields(key).and_then(|(_, fields)| Some((at, value(&fields, home.object.rect.size())?))),
            })
        }).collect()
    }

    pub(super) fn ledges(&self) -> Vec<Rect> {
        self.added().filter(|(.., home)| home.object.art == "OneWayPlatform").map(|(_, rect, _)| rect).collect()
    }

    /// The strokes of the brush, for the outlines of them.
    pub(super) fn painted(&self) -> &[layers::Stroke] {
        &self.now.strokes
    }

    /// Each stroke that the save writes, in order: those of the brush, and
    /// between them the ground that a thing took along at that time.
    pub(super) fn strokes(&self) -> Vec<layers::Stroke> {
        let brush = &self.now.strokes;
        let mut out = Vec::new();
        for step in 0..=brush.len() {
            let carried: Vec<layers::Carry> = self.now.iter().filter_map(|(key, change)| Some((self.homes.get(key)?, change)))
                .filter(|(home, change)| home.after.min(brush.len()) == step && (change.by.truncate() != Vec2::ZERO || change.gone))
                .flat_map(|(home, change)| {
                    let to = (!change.gone).then_some([change.by.x as i64, change.by.y as i64]);
                    home.ground.iter().map(move |run| layers::Carry { run: run.clone(), leaves: home.of.is_none(), to })
                }).collect();
            out.extend(layers::carry(&carried));
            out.extend(brush.get(step).cloned());
        }
        out
    }

    pub(super) fn is_removed(&self, key: &Key) -> bool {
        self.now.get(key).is_some_and(|change| change.gone)
    }

    /// Whether the draft hides the picture of this entity.
    pub(super) fn hides(&self, entity: Entity) -> bool {
        self.homes.values().any(|home| home.shown.gone && home.picture.is_some_and(|picture| picture.entity() == entity))
    }

    /// "3 moved, 1 removed".
    pub(super) fn summary(&self) -> String {
        let gone = self.now.values().filter(|change| change.gone).count();
        let new = self.now.iter().filter(|(_, change)| change.born);
        let (added, copied): (Vec<_>, Vec<_>) = new.partition(|(key, _)| self.homes.get(*key).is_some_and(|home| home.of.is_none()));
        let moved = self.now.len() - gone - added.len() - copied.len();
        [(moved, "moved"), (added.len(), "added"), (copied.len(), "copied"), (gone, "removed"), (self.now.strokes.len(), "painted"), (self.now.points.len(), "moved on a route"), (self.words.len(), "reworded")].iter().filter(|(count, _)| *count > 0).map(|(count, what)| format!("{count} {what}")).collect::<Vec<_>>().join(", ")
    }
}

impl RoomEditor {
    /// The objects that an edit is about: what is selected, and what goes with
    /// a selected ledge.
    pub(super) fn chosen(&self) -> Vec<Key> {
        let mut all: Vec<Key> = self.selected.iter().chain(&self.also).cloned().collect();
        if self.focus == source::Focus::Platforms {
            let carried: Vec<Key> = all.iter().flat_map(|(_, id)| self.group.members(id)).cloned().collect();
            all.extend(carried);
        }
        let mut seen = std::collections::BTreeSet::new();
        all.retain(|key| seen.insert(key.clone()));
        all
    }

    pub(super) fn is_chosen(&self, object: &Object) -> bool {
        self.selected.iter().chain(&self.also).any(|(kind, id)| *kind == object.kind && *id == object.id)
    }

    /// Whether an object of the map is selected, or differs from the files.
    pub(super) fn is_held(&self, iid: &str) -> bool {
        self.selected.iter().chain(&self.also).chain(self.draft.now.keys()).any(|(kind, id)| *kind == Kind::Source && id == iid)
    }

    /// What is inside a box. With `ground`, all that the map has there: also
    /// doors, zones and lights, and the painted cells as one piece.
    pub(super) fn select_box(&mut self, area: Rect, ground: bool) {
        // Without the ground, only what can be seen: a building takes its door along.
        let kind = |o: &Object| matches!(o.kind, Kind::Card | Kind::Prop | Kind::Placement | Kind::Source) || (ground && o.kind == Kind::Door && o.art != EDGE_EXIT);
        let mut inside: Vec<Key> = self.objects.iter()
            .filter(|o| kind(o) && !self.hidden.contains(&o.band) && area.contains(o.rect.min) && area.contains(o.rect.max))
            .map(|o| (o.kind, o.id.clone())).collect();
        if ground { inside.extend(self.unlisted_in(area)); }
        inside.retain(|key| self.draftable(key) && !self.draft.is_removed(key));
        self.status = format!("{} objects in the box.", inside.len());
        if ground && !self.layers.reading {
            let (a, b) = (self.room_point(area.min), self.room_point(area.max));
            let runs = self.layers.region(a.min(b), a.max(b));
            let corners = runs.iter().map(|run| Rect::new(run.rect[0] as f32, run.rect[1] as f32, (run.rect[0] + run.rect[2]) as f32, (run.rect[1] + run.rect[3]) as f32));
            if let Some(all) = corners.reduce(|a, b| a.union(b)) {
                let (half, id) = (self.room_size * 0.5, new_id("ground"));
                let grid = self.layers.grid() as i64;
                let cells: i64 = runs.iter().map(|run| run.rect[2] * run.rect[3]).sum::<i64>() / (grid * grid);
                self.status = format!("{} objects and {cells} cells of ground in the box.", inside.len());
                inside.push((Kind::Ground, id.clone()));
                self.draft.boxes.push(Object {
                    kind: Kind::Ground, id, label: format!("Painted ground · {cells} cells"), band: Band::Play, rank: (-1.0, 0, 0),
                    rect: Rect::from_corners((all.min - half) * Vec2::new(1.0, -1.0), (all.max - half) * Vec2::new(1.0, -1.0)),
                    scale: 1.0, cover: Vec::new(), live: None, flip: false, entity: None, at: Vec2::ZERO, art: "ground".into(), depth: 0.0,
                });
            }
        } else if ground {
            self.status = READING.into();
        }
        self.add(inside);
    }

    /// Select one object, or none.
    pub(super) fn select(&mut self, key: Option<Key>) {
        self.selected = key;
        self.also.clear();
    }

    /// Add an object to the selection, or take it out.
    pub(super) fn toggle(&mut self, key: Key) {
        if self.selected.as_ref() == Some(&key) {
            self.selected = if self.also.is_empty() { None } else { Some(self.also.remove(0)) };
        } else if let Some(at) = self.also.iter().position(|other| *other == key) {
            self.also.remove(at);
        } else if self.selected.is_none() {
            self.selected = Some(key);
        } else {
            self.also.push(key);
        }
    }

    /// Add each of `keys` that is not selected yet.
    pub(super) fn add(&mut self, keys: Vec<Key>) {
        for key in keys {
            if self.selected.as_ref() != Some(&key) && !self.also.contains(&key) {
                self.toggle(key);
            }
        }
    }

    /// Whether a move of this object can be written.
    pub(super) fn draftable(&self, key: &Key) -> bool {
        key.0 != Kind::Source || self.can_move(&key.1) || self.draft.is_new(key)
    }

    /// The selection, and what a move of it takes along.
    pub(super) fn moving(&self) -> Vec<Key> {
        let mut keys = self.chosen();
        let along: Vec<Key> = keys.iter().flat_map(|key| self.along(key)).collect();
        for key in along {
            // The picture and the source of one object are one move.
            if !keys.iter().any(|(kind, id)| *kind != Kind::Card && *id == key.1) {
                keys.push(key);
            }
        }
        keys
    }

    /// How far the draft moved the first of these that it moved, in room pixels.
    pub(super) fn draft_shift<'a>(&self, mut ids: impl Iterator<Item = &'a String>) -> Vec2 {
        if self.draft.before || self.draft.is_empty() {
            return Vec2::ZERO;
        }
        ids.find_map(|id| self.draft.now.iter().find(|((kind, key), _)| *kind != Kind::Card && key == id))
            .map_or(Vec2::ZERO, |(_, change)| change.by.truncate())
    }

    /// Whether a copy and the removal of this object can be written. The writer
    /// refuses to remove what another object names.
    pub(super) fn can_take(&self, key: &Key) -> bool {
        matches!(key.0, Kind::Card | Kind::Prop | Kind::Placement | Kind::Ground) || (key.0 == Kind::Source && self.can_copy(&key.1)) || self.draft.is_new(key)
    }

    fn remember(&mut self, key: &Key) -> bool {
        // What is where the files have it takes the ground that is there now.
        let known = self.draft.homes.contains_key(key);
        if known && (self.draft.now.contains_key(key) || self.draft.is_new(key)) {
            return true;
        }
        let Some(object) = self.find(key).cloned() else { return false };
        let ground = if matches!(key.0, Kind::Prop | Kind::Ground) { self.ground(&key.1) } else { Vec::new() };
        let (top_left, size) = self.box_of(&object);
        let stood = matches!(key.0, Kind::Prop | Kind::Placement) && ground.is_empty()
            && self.layers.floor(top_left, size).is_some_and(|top| (top - top_left.y).abs() <= 4.0);
        let after = self.draft.now.strokes.len();
        if let Some(home) = self.draft.homes.get_mut(key) {
            (home.ground, home.stood, home.after) = (ground, stood, after);
            return true;
        }
        self.draft.homes.insert(key.clone(), Home { object, of: None, made: None, ground, after, stood, picture: None, shown: Change::default() });
        true
    }

    /// What stands on `keys` and on what stands there, where the files have
    /// them: a plant on a ledge, the hut and the smoke over the hut. No file
    /// states a support, so it is by contact.
    pub(super) fn standing_on(&self, keys: &[Key]) -> Vec<Key> {
        const TOUCH: f32 = 6.0;
        // Where the files have it, and not where the draft shows it.
        let home = |key: &Key| self.draft.homes.get(key).filter(|_| self.draft.now.contains_key(key));
        let box_of = |object: &Object| {
            let key = (object.kind, object.id.clone());
            self.box_of(home(&key).map_or(object, |home| &home.object))
        };
        let (mut found, mut from) = (Vec::<Key>::new(), keys.to_vec());
        while let Some(key) = from.pop() {
            let Some(object) = self.find(&key).filter(|object| object.kind != Kind::Card && object.depth.abs() <= 1.0) else { continue };
            let ground = match home(&key) {
                Some(home) => home.ground.clone(),
                None if matches!(key.0, Kind::Prop | Kind::Ground) => self.ground(&key.1),
                None => Vec::new(),
            };
            // Each floor: its left end, its right end and its height.
            let floors: Vec<[f32; 3]> = if ground.is_empty() {
                let (at, size) = box_of(object);
                vec![[at.x, at.x + size.x, at.y]]
            } else {
                ground.iter().map(|run| [run.rect[0] as f32, (run.rect[0] + run.rect[2]) as f32, run.rect[1] as f32]).collect()
            };
            for other in &self.objects {
                let on = (other.kind, other.id.clone());
                if !matches!(other.kind, Kind::Prop | Kind::Placement | Kind::Door) || other.art == EDGE_EXIT || other.depth.abs() > 1.0
                    || keys.contains(&on) || found.contains(&on) {
                    continue;
                }
                let (at, size) = box_of(other);
                let (middle, foot) = (at.x + size.x * 0.5, at.y + size.y);
                if floors.iter().any(|[left, right, top]| (left..=right).contains(&&middle) && (foot - top).abs() <= TOUCH) {
                    found.push(on.clone());
                    from.push(on);
                }
            }
        }
        found
    }

    /// Select what stands on the selection too. When the draft moved the
    /// selection, what stands on it goes to it.
    pub(super) fn take_what_stands(&mut self) {
        let chosen = self.chosen();
        let (standing, was) = (self.standing_on(&chosen), self.draft.now());
        let by = self.selected.as_ref().map_or(Vec3::ZERO, |key| self.draft.shown(key).by);
        if by != Vec3::ZERO {
            if self.waits(&standing) { return; }
            let left: Vec<Key> = standing.iter().filter(|key| !was.contains_key(key)).cloned().collect();
            self.put(&left, &was, by, &left.iter().cloned().collect());
            self.draft.step(was);
            self.tell_draft();
        }
        self.add(standing);
    }

    /// The box of an object of the play plane in the room: top left, and size.
    fn box_of(&self, object: &Object) -> (Vec2, Vec2) {
        (self.room_point(Vec2::new(object.rect.min.x, object.rect.max.y)), object.rect.size())
    }

    /// Whether an edit of `keys` must wait: the ground that goes with them, and
    /// the floor under them, are not read yet.
    pub(super) fn waits(&mut self, keys: &[Key]) -> bool {
        let waits = self.layers.reading && keys.iter().any(|key| key.0 != Kind::Card && !self.draft.is_new(key));
        if waits { self.status = READING.into(); }
        waits
    }

    /// The step that a move of `keys` keeps to: that of the grid, when one of
    /// them takes painted ground along.
    pub(super) fn step_of(&mut self, keys: &[Key]) -> Option<f32> {
        let grounded = keys.iter().filter(|key| self.remember(key)).count() > 0
            && keys.iter().any(|key| self.draft.homes.get(key).is_some_and(|home| !home.ground.is_empty()));
        grounded.then(|| self.layers.grid())
    }

    /// Put `keys` at `delta` from where they were in `from`.
    pub(super) fn shift(&mut self, keys: &[Key], from: &Changes, delta: Vec3) {
        // What is linked keeps its place, so none of it falls to a floor.
        let linked: std::collections::BTreeSet<Key> = keys.iter()
            .flat_map(|key| { let along = self.along(key); (!along.is_empty()).then(|| key.clone()).into_iter().chain(along) })
            .chain(keys.iter().flat_map(|key| self.standing_on(std::slice::from_ref(key)))).collect();
        self.put(keys, from, delta, &linked);
    }

    /// [`Self::shift`], where `held` do not look for a floor.
    fn put(&mut self, keys: &[Key], from: &Changes, delta: Vec3, held: &std::collections::BTreeSet<Key>) {
        for key in keys {
            if !(self.draftable(key) || held.contains(key)) || !self.remember(key) {
                continue;
            }
            let mut change = from.get(key).copied().unwrap_or_default();
            change.by += delta;
            change.by = if key.0 == Kind::Card { (change.by * 10.0).round() / 10.0 } else { change.by.round().with_z(0.0) };
            let home = &self.draft.homes[key];
            if home.stood && self.snap_props && !held.contains(key) {
                let (top_left, size) = self.box_of(&home.object);
                let to = top_left + change.by.truncate();
                // The floor under it, but never one far from where it was put.
                if let Some(top) = self.layers.floor(to, size).filter(|top| (top - to.y).abs() <= size.y.max(32.0)) {
                    change.by.y = (top - top_left.y).round();
                }
            }
            self.draft.now.insert(key.clone(), change);
        }
    }

    /// Move what is selected, as one step.
    pub(super) fn nudge(&mut self, delta: Vec3) {
        let (keys, was) = (self.moving(), self.draft.now());
        if self.waits(&keys) { return; }
        self.shift(&keys, &was, delta);
        self.draft.step(was);
        self.tell_draft();
    }

    /// Take out what is selected, or put it back when all of it is out.
    pub(super) fn drop_or_restore(&mut self) {
        let mut keys = self.chosen();
        if self.waits(&keys) { return; }
        // A card is hidden by its name in the recipe, so with all its copies.
        let copies: Vec<Key> = keys.iter().filter(|(kind, _)| *kind == Kind::Card).flat_map(|(_, id)| {
            self.objects.iter().filter(move |o| o.kind == Kind::Card && recipe_id(&o.id) == recipe_id(id) && level_of(&o.id) == level_of(id))
        }).map(|o| (o.kind, o.id.clone())).collect();
        keys.extend(copies);
        keys.sort();
        keys.dedup();
        let (all, was) = (keys.len(), self.draft.now());
        keys.retain(|key| self.can_take(key));
        let back = !keys.is_empty() && keys.iter().all(|key| self.draft.is_removed(key));
        for key in &keys {
            if self.draft.is_new(key) {
                self.draft.now.remove(key);
            } else if self.remember(key) {
                self.draft.now.entry(key.clone()).or_default().gone = !back;
            }
        }
        self.draft.step(was);
        self.tell_draft();
        if keys.len() < all {
            self.status = format!("{} of them stay: remove a door or a linked object in LDtk.", all - keys.len());
        }
    }

    /// Copy all that is selected, a little to the right, and select the copies.
    pub(super) fn copy(&mut self) {
        let (keys, was) = (self.chosen(), self.draft.now());
        if self.waits(&keys) { return; }
        let mut copies = Vec::new();
        for key in &keys {
            if !self.can_take(key) || self.draft.is_removed(key) || !self.remember(key) {
                continue;
            }
            let from = &self.draft.homes[key];
            let id = new_id(&from.object.art);
            let copy = (key.0, id.clone());
            let of_what = from.object.label.split(" · ").next().unwrap_or_default();
            let object = Object { label: format!("{of_what} · a copy, not saved"), id, entity: None, live: None, ..from.object.clone() };
            let home = Home {
                object, of: from.made.is_none().then(|| from.of.clone().unwrap_or_else(|| key.clone())), made: from.made.clone(),
                ground: from.ground.clone(), after: from.after, stood: from.stood,
                picture: None, shown: Change::default(),
            };
            self.draft.homes.insert(copy.clone(), home);
            let by = was.get(key).map_or(Vec3::ZERO, |change| change.by);
            self.draft.now.insert(copy.clone(), Change { by, born: true, gone: false });
            copies.push(copy);
        }
        let step = self.step_of(&copies).map_or(32.0, |grid| (32.0 / grid).ceil() * grid);
        let from = self.draft.now();
        self.shift(&copies, &from, Vec3::new(step, 0.0, 0.0));
        self.draft.step(was);
        self.tell_draft();
        if copies.len() < keys.len() {
            self.status = format!("{} of them have no copy: copy a door or a linked object in LDtk.", keys.len() - copies.len());
        }
        self.select(None);
        self.add(copies);
    }

    /// Add a thing that the writer makes with `op`, and select it. `at` is the
    /// middle of its foot in the room, and `depth` that of a card.
    pub(super) fn make(&mut self, kind: Kind, art: &str, op: serde_json::Value, at: Vec2, size: Vec2, depth: f32, haze: [f32; 4]) {
        let id = new_id(art);
        let key = (kind, id.clone());
        let half = self.room_size * 0.5;
        let object = Object {
            kind, label: format!("{art} · new, not saved"), id, band: Band::Play, rank: (3.0, 0, 0),
            rect: Rect::from_center_size(Vec2::new(at.x - half.x, half.y - at.y + size.y * 0.5), size),
            scale: 1.0, cover: Vec::new(), live: None, flip: false, entity: None, at: at - Vec2::Y * size.y * 0.5, art: art.to_owned(), depth,
        };
        let top = at - Vec2::new(size.x * 0.5, size.y);
        // A click close to a floor is for that floor.
        let stood = matches!(kind, Kind::Prop | Kind::Placement) && self.layers.floor(top, size).is_some_and(|floor| (floor - top.y).abs() <= 24.0);
        let was = self.draft.now();
        self.draft.homes.insert(key.clone(), Home {
            object, of: None, made: Some(Made { op, size, haze }), ground: Vec::new(), after: 0, stood, picture: None, shown: Change::default(),
        });
        self.draft.now.insert(key.clone(), Change { born: true, ..default() });
        let from = self.draft.now();
        self.shift(std::slice::from_ref(&key), &from, Vec3::ZERO);
        self.draft.step(was);
        self.select(Some(key));
        self.tell_draft();
    }

    pub(super) fn tell_draft(&mut self) {
        // A copy that was taken back can not stay selected.
        let kept: Vec<Key> = self.selected.iter().chain(&self.also)
            .filter(|key| !self.draft.is_new(key) || self.draft.now.contains_key(*key)).cloned().collect();
        self.select(None);
        self.add(kept);
        self.status = if self.draft.is_empty() { "As saved.".into() } else { format!("{}, not saved. Hold B to see it as it was.", self.draft.summary()) };
    }

    /// The operations that write the draft.
    pub(super) fn draft_ops(&self) -> Vec<serde_json::Value> {
        use serde_json::json;
        let mut ops: Vec<serde_json::Value> = Vec::new();
        let mut hidden = std::collections::BTreeSet::new();
        for (key, change) in self.draft.now.iter() {
            let Some(home) = self.draft.homes.get(key) else { continue };
            let (kind, id) = (key.0, key.1.as_str());
            // Its cells are strokes.
            if kind == Kind::Ground { continue; }
            let [dx, dy, dz] = change.by.to_array();
            let of = home.of.as_ref().map(|(_, of)| of.as_str());
            let mut op = match kind {
                _ if home.made.is_some() => home.made.as_ref().map(|made| made.op(id, change.by)).unwrap_or_default(),
                Kind::Card if of.is_some() => self.card_op("copy_card", of.unwrap_or_default(), json!({"new_id": id, "local": true, "dx": tenth(dx), "dy": tenth(dy), "dz": tenth(dz)})),
                _ if of.is_some() => json!({"op": "copy_prop", "iid": of, "dx": dx as i64, "dy": dy as i64}),
                Kind::Card if change.gone => self.card_op("hide_card", id, json!({})),
                Kind::Card => self.card_op("move_local_card", id, json!({"dx": tenth(dx), "dy": tenth(dy), "dz": tenth(dz)})),
                _ if change.gone => json!({"op": "remove_prop", "iid": id, "check_links": true}),
                Kind::Door if home.object.art == EDGE_EXIT => json!({"op": "move_exit", "id": id, "dx": dx as i64, "dy": dy as i64}),
                _ => json!({"op": "move_prop", "iid": id, "dx": dx as i64, "dy": dy as i64}),
            };
            if kind == Kind::Card && home.made.is_none() {
                // The writer finds the card where the file has it.
                let at = home.object.at.round();
                op["at"] = json!([at.x, at.y]);
            }
            // The copies of a card in one level are hidden by one name.
            let copy = kind == Kind::Card && change.gone && !hidden.insert((recipe_id(id), level_of(id)));
            if !copy {
                ops.push(op);
            }
        }
        // A copy is of the thing where the file has it, so before that moves.
        ops.sort_by_key(|op| !op["op"].as_str().is_some_and(|name| name.starts_with("copy_")));
        ops.extend(self.draft.now.points.iter().map(|((of, index), by)| json!({"op": "move_point", "iid": of, "index": index, "dx": by.x as i64, "dy": by.y as i64})));
        ops.extend(self.draft.strokes().iter().map(layers::Stroke::op));
        ops.extend(self.word_ops());
        ops
    }
}

/// The mark that [`name_each_card`] gives a card of another level.
fn level_of(id: &str) -> Option<&str> {
    id.split_once("@#").map(|(_, level)| level)
}


fn new_id(art: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs() % 10_000_000);
    let art = if art.is_empty() { "copy" } else { art };
    format!("{art}-{stamp}{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

fn tenth(value: f32) -> f64 {
    (f64::from(value) * 10.0).round() / 10.0
}

/// The survey reads the room as the files have it. Put its boxes where the
/// draft has them. A card's box already follows its picture.
pub(super) fn place(mut editor: ResMut<RoomEditor>) {
    editor.settle_cells();
    if editor.draft.homes.is_empty() && !editor.draft.has_ground() && !editor.selected.iter().chain(&editor.also).any(|key| key.0 == Kind::Ground) {
        return;
    }
    let editor = &mut *editor;
    // A piece of ground is there while it is selected, or in a step of the draft.
    let chosen: Vec<Key> = editor.selected.iter().chain(&editor.also).cloned().collect();
    let kept = editor.draft.can_undo() || editor.draft.can_redo();
    editor.draft.boxes.retain(|piece| kept || chosen.iter().any(|(_, id)| *id == piece.id));
    if chosen.iter().any(|key| key.0 == Kind::Ground && editor.draft.piece(&key.1).is_none() && !editor.draft.is_new(key)) {
        let draft = &editor.draft;
        let left = chosen.into_iter().filter(|key| key.0 != Kind::Ground || draft.piece(&key.1).is_some() || draft.is_new(key)).collect();
        editor.select(None);
        editor.add(left);
    }
    // The survey finds the picture of a new card. The rest have no source yet.
    let draft = &editor.draft;
    editor.objects.retain(|object| !draft.gone(object.kind, &object.id) || draft.now.contains_key(&(object.kind, object.id.clone())));
    if draft.before {
        return;
    }
    let copies = draft.now.iter().filter(|(key, change)| change.born && key.0 != Kind::Card).filter_map(|(key, _)| Some(draft.homes.get(key)?.object.clone()));
    editor.objects.splice(0..0, copies);
    let pieces: Vec<Object> = editor.draft.boxes.iter().filter(|piece| {
        let key = (Kind::Ground, piece.id.clone());
        editor.is_chosen(piece) || editor.draft.now.contains_key(&key)
    }).cloned().collect();
    editor.objects.extend(pieces);
    for object in editor.objects.iter_mut().filter(|object| object.kind != Kind::Card) {
        if let Some(change) = editor.draft.now.get(&(object.kind, object.id.clone())) {
            let moved = |rect: Rect| Rect::from_center_size(rect.center() + change.by.truncate() * Vec2::new(1.0, -1.0), rect.size());
            (object.rect, object.live) = (moved(object.rect), object.live.map(moved));
        }
    }
}

/// Show the draft on the pictures of the room.
pub(super) fn show(
    mut commands: Commands,
    mut editor: ResMut<RoomEditor>,
    mut cards: Query<&mut SpatialSceneryCard>,
    mut props: Query<(&mut Transform, &mut Visibility, &PropVisual), Without<SpatialSceneryCard>>,
    // The game places these each frame, so `show_placements` moves them.
    features: Query<(), With<FeatureVisual>>,
    primary: PrimaryLiveRoomSpec,
    sheets: Option<Res<ambition_platformer2d::sprite_sheet::prop_sheets::PropSheets>>,
) {
    if editor.draft.homes.is_empty() {
        return;
    }
    let editor = &mut *editor;
    let entities: std::collections::HashMap<Key, Entity> = editor.objects.iter()
        .filter_map(|object| Some(((object.kind, object.id.clone()), object.entity?))).collect();
    let keys: Vec<Key> = editor.draft.homes.keys().cloned().collect();
    for key in keys {
        let want = editor.draft.shown(&key);
        let kept = editor.draft.now.contains_key(&key) || editor.draft.can_undo() || editor.draft.can_redo();
        if let Some(made) = editor.draft.homes[&key].made.clone().filter(|_| matches!(key.0, Kind::Card | Kind::Prop)) {
            let home = editor.draft.homes.get_mut(&key).expect("a key of the map");
            if !kept {
                if let Some(picture) = home.picture { commands.entity(picture.entity()).try_despawn(); }
                editor.draft.homes.remove(&key);
                continue;
            }
            if home.picture.is_none_or(|picture| !cards.contains(picture.entity()) && !props.contains(picture.entity())) {
                let Some(room) = primary.room() else { continue };
                home.picture = Some(picture_of(&mut commands, &home.object, made.size, made.haze, editor.room_size, room, sheets.as_deref()));
                home.shown = Change::default();
                continue;
            }
        }
        // The picture of a copy is a copy of the picture.
        if let Some(of) = editor.draft.homes[&key].of.clone() {
            let picture = editor.draft.homes[&key].picture;
            if !kept {
                if let Some(picture) = picture { commands.entity(picture.entity()).try_despawn(); }
                editor.draft.homes.remove(&key);
                continue;
            }
            if picture.is_none_or(|picture| !cards.contains(picture.entity()) && !props.contains(picture.entity())) {
                let original = editor.draft.homes.get(&of).and_then(|home| home.picture)
                    .filter(|original| entities.get(&of) == Some(&original.entity()));
                let made = original.map(|original| {
                    let entity = commands.entity(original.entity()).clone_and_spawn().id();
                    match original {
                        Picture::Card(from, min, depth) => {
                            if let Ok(card) = cards.get(from) {
                                let mut card = card.clone();
                                (card.spec.id, card.spec.min, card.spec.depth) = (key.1.clone(), min, depth);
                                commands.entity(entity).insert(card).remove::<(SceneryBatch, SceneryBatched)>();
                            }
                            Picture::Card(entity, min, depth)
                        }
                        Picture::Prop(from, at) => {
                            if let Ok((_, _, prop)) = props.get(from) {
                                commands.entity(entity).insert((PropVisual { id: key.1.clone(), ..prop.clone() }, Transform::from_translation(at), Visibility::Inherited)).remove::<FeatureVisual>();
                            }
                            Picture::Prop(entity, at)
                        }
                    }
                });
                let home = editor.draft.homes.get_mut(&key).expect("a key of the map");
                (home.picture, home.shown) = (made, Change::default());
                // It is in the world from the next frame.
                continue;
            }
        }
        let home = editor.draft.homes.get_mut(&key).expect("a key of the map");
        let entity = if home.of.is_some() || home.made.is_some() { home.picture.map(|picture| picture.entity()) } else {
            // A tab that lists other things does not take the picture away.
            entities.get(&key).copied().or_else(|| home.picture.map(|picture| picture.entity()).filter(|entity| cards.contains(*entity) || props.contains(*entity)))
        };
        if home.picture.map(|picture| picture.entity()) != entity {
            // New, or drawn again by a reload: it stands where the file has it.
            home.shown = Change::default();
            home.picture = entity.and_then(|entity| {
                if let Ok(card) = cards.get(entity) {
                    return Some(Picture::Card(entity, card.spec.min, card.spec.depth));
                }
                props.get(entity).ok().map(|(at, ..)| Picture::Prop(entity, at.translation))
            });
        }
        if home.shown != want {
            match home.picture {
                Some(Picture::Card(entity, min, depth)) => if let Ok(mut card) = cards.get_mut(entity) {
                    card.spec.min = ae::Vec2::new(min.x + want.by.x, min.y + want.by.y);
                    card.spec.depth = depth + want.by.z;
                },
                Some(Picture::Prop(entity, _)) if features.contains(entity) => {}
                Some(Picture::Prop(entity, at)) => if let Ok((mut transform, mut visibility, _)) = props.get_mut(entity) {
                    transform.translation = at + Vec3::new(want.by.x, -want.by.y, 0.0);
                    if home.shown.gone != want.gone {
                        *visibility = if want.gone { Visibility::Hidden } else { Visibility::Inherited };
                    }
                },
                None => {}
            }
            home.shown = want;
        }
        if !kept {
            editor.draft.homes.remove(&key);
        }
    }
}

/// Draw a thing that no file has.
fn picture_of(
    commands: &mut Commands, object: &Object, size: Vec2, haze: [f32; 4], room_size: Vec2, room: ambition_platformer2d::platformer::lifecycle::LiveRoomInstance,
    sheets: Option<&ambition_platformer2d::sprite_sheet::prop_sheets::PropSheets>,
) -> Picture {
    use ambition_platformer2d::render::rendering::{added_prop_z, spatial_scenery::added_card, RoomVisual};
    let common = (RoomVisual, InRoomInstance(room), Name::new(format!("Draft: {}", object.id)));
    if object.kind == Kind::Card {
        let min = ae::Vec2::new(object.at.x - size.x * 0.5, object.at.y - size.y * 0.5);
        let mut spec = ambition_platformer2d::world::rooms::SceneryCardSpec::new(object.id.clone(), object.art.clone(), min, ae::Vec2::new(size.x, size.y), object.depth);
        spec.haze = haze;
        return Picture::Card(commands.spawn((common, added_card(spec, room_size))).id(), min, object.depth);
    }
    let at = object.rect.center().extend(added_prop_z(&object.art, sheets));
    // The renderer gives it its sheet, as it does when a sheet loads late.
    let prop = PropVisual {
        id: object.id.clone(), kind: object.art.clone(), name: object.art.clone(), size,
        draw: ambition_platformer2d::world::rooms::PropDraw::Decoration, flip_x: false, flip_y: false,
    };
    Picture::Prop(commands.spawn((common, Transform::from_translation(at), prop)).id(), at)
}

/// Where each picture was before the draft moved it, and where it is now.
type Moved = std::collections::HashMap<Entity, (Vec3, Vec3)>;

/// Add the move of the draft to what the game wrote last, as the game places
/// some pictures each frame and others once.
fn carry(entity: Entity, transform: &mut Mut<Transform>, moved: &Moved, next: &mut Moved, change: impl FnOnce(Vec3) -> Change) {
    let was = moved.get(&entity).filter(|(_, written)| *written == transform.translation).map(|(home, _)| *home);
    let home = was.unwrap_or(transform.translation);
    let shown = change(home);
    // The simulation owns what is visible, so one that is taken out stands far away.
    let by = if shown.gone { Vec3::X * 1.0e6 } else { shown.by };
    if by == Vec3::ZERO && was.is_none() {
        return;
    }
    let to = home + Vec3::new(by.x, -by.y, 0.0);
    if transform.translation != to { transform.translation = to; }
    if by != Vec3::ZERO { next.insert(entity, (home, to)); }
}

impl RoomEditor {
    /// The draft of an entity of the map, from the list of the room or from its source.
    fn shown_entity(&self, id: &str) -> Change {
        let id = self.authored_id(id);
        [Kind::Placement, Kind::Prop, Kind::Door, Kind::Source].into_iter().map(|kind| self.draft.shown(&(kind, id.to_owned())))
            .find(|change| *change != Change::default()).unwrap_or_default()
    }

    /// The draft of the shrine whose picture the game put at `at`: it has no name there.
    fn shown_shrine(&self, at: Vec3) -> Change {
        self.draft.homes.iter()
            .find(|(key, home)| key.0 == Kind::Source && home.object.art == "ShrineSpawn" && home.object.rect.center().distance(at.truncate()) < 1.0)
            .map_or_else(Change::default, |(key, _)| self.draft.shown(key))
    }

    fn drafts_entities(&self) -> bool {
        self.draft.now.keys().any(|key| key.0 != Kind::Card)
    }
}

/// Show the draft on the residents, pots, pickups, doors and shrines.
pub(super) fn show_placements(
    editor: Res<RoomEditor>,
    mut pictures: Query<(Entity, &FeatureVisual, &mut Transform)>,
    mut shrines: Query<(Entity, &mut Transform), (With<ShrineVisual>, Without<FeatureVisual>)>,
    mut doors: Query<(Entity, &LoadingZoneVisual, &mut Transform), (Without<FeatureVisual>, Without<ShrineVisual>)>,
    mut moved: Local<Moved>,
) {
    if moved.is_empty() && !editor.drafts_entities() {
        return;
    }
    let mut next = Moved::default();
    for (entity, picture, mut transform) in &mut pictures {
        carry(entity, &mut transform, &moved, &mut next, |_| editor.shown_entity(&picture.id));
    }
    for (entity, door, mut transform) in &mut doors {
        carry(entity, &mut transform, &moved, &mut next, |_| editor.shown_entity(&door.id));
    }
    for (entity, mut transform) in &mut shrines {
        carry(entity, &mut transform, &moved, &mut next, |home| editor.shown_shrine(home));
    }
    *moved = next;
}

/// The name over a resident goes with its picture.
pub(super) fn show_names(editor: Res<RoomEditor>, mut names: Query<(Entity, &ActorNameplateVisual, &mut Transform)>, mut moved: Local<Moved>) {
    if moved.is_empty() && !editor.drafts_entities() {
        return;
    }
    let mut next = Moved::default();
    for (entity, name, mut transform) in &mut names {
        carry(entity, &mut transform, &moved, &mut next, |_| editor.shown_entity(&name.owner_id));
    }
    *moved = next;
}

/// The state of the draft and its buttons, at the top of the panel.
pub(super) fn panel(ui: &mut egui::Ui, editor: &mut RoomEditor) {
    let draft = &mut editor.draft;
    if draft.is_empty() && !draft.can_undo() && !draft.can_redo() {
        return;
    }
    let mut stepped = false;
    ui.horizontal(|ui| {
        if ui.add_enabled(draft.can_undo(), egui::Button::new("Step back")).on_hover_text("Ctrl+Z").clicked() {
            draft.undo();
            stepped = true;
        }
        if ui.add_enabled(draft.can_redo(), egui::Button::new("Step forward")).on_hover_text("Ctrl+Y").clicked() {
            draft.redo();
            stepped = true;
        }
        let hold = ui.add_enabled(!draft.is_empty(), egui::Button::new("Hold to see it as it was")).on_hover_text("B");
        draft.before_button = hold.is_pointer_button_down_on();
    });
    if stepped {
        editor.tell_draft();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing(kind: Kind, id: &str, x: f32) -> Object {
        Object {
            kind, id: id.into(), label: id.into(), band: Band::Play, rank: (0.0, 0, 0),
            rect: Rect::from_center_size(Vec2::new(x, 0.0), Vec2::splat(20.0)),
            scale: 1.0, cover: Vec::new(), live: None, flip: false, entity: None, at: Vec2::new(x + 200.0, 200.0), art: String::new(), depth: 0.0,
        }
    }

    fn editor() -> RoomEditor {
        let objects = vec![thing(Kind::Prop, "pot", 0.0), thing(Kind::Card, "tree", 50.0), thing(Kind::Card, "tree@1", 90.0)];
        RoomEditor { room_size: Vec2::splat(400.0), objects, ..Default::default() }
    }

    #[test]
    fn a_draft_is_one_batch_of_all_that_was_moved() {
        let mut editor = editor();
        editor.add(vec![(Kind::Prop, "pot".into()), (Kind::Card, "tree".into())]);
        editor.nudge(Vec3::new(16.0, -4.0, 0.0));
        editor.nudge(Vec3::new(4.0, 0.0, 0.0));
        assert_eq!(editor.draft_ops(), [
            serde_json::json!({"op": "move_local_card", "id": "tree", "dx": 20.0, "dy": -4.0, "dz": 0.0, "at": [250.0, 200.0]}),
            serde_json::json!({"op": "move_prop", "iid": "pot", "dx": 20, "dy": -4}),
        ]);
        editor.draft.undo();
        assert_eq!(editor.draft_ops()[1]["dx"], 16);
        editor.draft.redo();
        assert_eq!(editor.draft_ops()[1]["dx"], 20);
        editor.nudge(Vec3::new(-20.0, 4.0, 0.0));
        assert!(editor.draft.is_empty() && !editor.dirty(), "back where it was: there is nothing to save");
    }

    #[test]
    fn a_copy_is_made_from_the_file_and_undone_as_a_step() {
        let mut editor = editor();
        editor.select(Some((Kind::Prop, "pot".into())));
        editor.nudge(Vec3::new(8.0, 0.0, 0.0));
        editor.copy();
        let ops = editor.draft_ops();
        assert_eq!(ops[0], serde_json::json!({"op": "copy_prop", "iid": "pot", "dx": 40, "dy": 0}));
        assert_eq!(ops[1]["op"], "move_prop");
        editor.copy();
        assert_eq!(editor.draft_ops()[1]["iid"], "pot", "a copy of a copy is of the original");
        editor.draft.undo();
        editor.draft.undo();
        assert_eq!(editor.draft_ops().len(), 1);
    }

    #[test]
    fn a_new_thing_waits_in_the_draft_where_it_was_moved_to() {
        let mut editor = editor();
        let op = serde_json::json!({"op": "add_prop", "entity": {"type": "Prop", "foot": [100.0, 200.0], "fields": {"kind": "pot"}}});
        editor.make(Kind::Prop, "pot", op, Vec2::new(100.0, 200.0), Vec2::new(20.0, 30.0), 0.0, [0.0; 4]);
        editor.nudge(Vec3::new(8.0, -2.0, 0.0));
        assert_eq!(editor.draft_ops()[0]["entity"]["foot"], serde_json::json!([108.0, 198.0]));
        editor.copy();
        assert_eq!(editor.draft_ops().len(), 2, "a copy of a new thing is a new thing");
        assert!(editor.draft_ops().iter().all(|op| op["op"] == "add_prop"));
        editor.drop_or_restore();
        editor.draft.undo();
        editor.draft.undo();
        editor.draft.undo();
        editor.draft.undo();
        assert!(editor.draft.is_empty() && !editor.dirty());
    }

    #[test]
    fn a_card_goes_with_its_copies_and_comes_back() {
        let mut editor = editor();
        editor.select(Some((Kind::Card, "tree".into())));
        editor.drop_or_restore();
        assert!(editor.draft.is_removed(&(Kind::Card, "tree@1".into())));
        assert_eq!(editor.draft_ops().len(), 1);
        editor.drop_or_restore();
        assert!(editor.draft.is_empty());
    }
}
