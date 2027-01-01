//! What the author moved and took out, and has not saved.
//!
//! The game shows a draft at once, on the objects that are in the room, and no
//! file changes. So an author arranges many things, looks at the result from
//! any place, compares it with the room as it was, and then saves all of it as
//! one revision or throws it away.
use super::*;
use ambition_platformer2d::render::rendering::spatial_scenery::{SceneryBatch, SceneryBatched};
use ambition_platformer2d::render::rendering::FeatureVisual;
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

pub(super) type Changes = BTreeMap<Key, Change>;

/// An object as it was when the author first touched it.
struct Home {
    object: Object,
    /// What this is a copy of.
    of: Option<Key>,
    /// The painted ground that goes with it.
    ground: Vec<layers::Run>,
    /// It rested on a floor.
    stood: bool,
    /// The picture that shows it, and where that was.
    picture: Option<Picture>,
    shown: Change,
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

    pub(super) fn now(&self) -> Changes {
        self.now.clone()
    }

    /// Put back what the screen shows. The pictures follow in [`show`].
    pub(super) fn discard(&mut self) {
        self.now.clear();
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
        // A copy that is taken back, or not yet made in the room as saved.
        let absent = Change { gone: self.is_copy(key), ..default() };
        change.unwrap_or(absent)
    }

    pub(super) fn gone(&self, kind: Kind, id: &str) -> bool {
        !self.homes.is_empty() && self.shown(&(kind, id.to_owned())).gone
    }

    pub(super) fn is_copy(&self, key: &Key) -> bool {
        self.homes.get(key).is_some_and(|home| home.of.is_some())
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
        let copied = self.now.values().filter(|change| change.born).count();
        let moved = self.now.len() - gone - copied;
        [(moved, "moved"), (copied, "copied"), (gone, "removed"), (self.words.len(), "reworded")].iter().filter(|(count, _)| *count > 0).map(|(count, what)| format!("{count} {what}")).collect::<Vec<_>>().join(", ")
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
        key.0 != Kind::Source || self.can_move(&key.1)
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

    fn remember(&mut self, key: &Key) -> bool {
        if self.draft.homes.contains_key(key) {
            return true;
        }
        let Some(object) = self.find(key).cloned() else { return false };
        let ground = if key.0 == Kind::Prop { self.ground(&key.1) } else { Vec::new() };
        let (top_left, size) = self.box_of(&object);
        let stood = matches!(key.0, Kind::Prop | Kind::Placement) && ground.is_empty()
            && self.layers.floor(top_left, size).is_some_and(|top| (top - top_left.y).abs() <= 4.0);
        self.draft.homes.insert(key.clone(), Home { object, of: None, ground, stood, picture: None, shown: Change::default() });
        true
    }

    /// The box of an object of the play plane in the room: top left, and size.
    fn box_of(&self, object: &Object) -> (Vec2, Vec2) {
        (self.room_point(Vec2::new(object.rect.min.x, object.rect.max.y)), object.rect.size())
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
            .flat_map(|key| { let along = self.along(key); (!along.is_empty()).then(|| key.clone()).into_iter().chain(along) }).collect();
        for key in keys {
            if !(self.draftable(key) || linked.contains(key)) || !self.remember(key) {
                continue;
            }
            let mut change = from.get(key).copied().unwrap_or_default();
            change.by += delta;
            change.by = if key.0 == Kind::Card { (change.by * 10.0).round() / 10.0 } else { change.by.round().with_z(0.0) };
            let home = &self.draft.homes[key];
            if home.stood && self.snap_props && !linked.contains(key) {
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
        self.shift(&keys, &was, delta);
        self.draft.step(was);
        self.tell_draft();
    }

    /// Take out what is selected, or put it back when all of it is out.
    pub(super) fn drop_or_restore(&mut self) {
        let mut keys = self.chosen();
        // A card is hidden by its name in the recipe, so with all its copies.
        let copies: Vec<Key> = keys.iter().filter(|(kind, _)| *kind == Kind::Card).flat_map(|(_, id)| {
            self.objects.iter().filter(move |o| o.kind == Kind::Card && recipe_id(&o.id) == recipe_id(id) && level_of(&o.id) == level_of(id))
        }).map(|o| (o.kind, o.id.clone())).collect();
        keys.extend(copies);
        keys.sort();
        keys.dedup();
        let (all, was) = (keys.len(), self.draft.now());
        keys.retain(|(kind, id)| matches!(kind, Kind::Card | Kind::Prop) || (*kind == Kind::Source && self.can_copy(id)));
        let back = !keys.is_empty() && keys.iter().all(|key| self.draft.is_removed(key));
        for key in &keys {
            if self.draft.is_copy(key) {
                self.draft.now.remove(key);
            } else if self.remember(key) {
                self.draft.now.entry(key.clone()).or_default().gone = !back;
            }
        }
        self.draft.step(was);
        self.tell_draft();
        if keys.len() < all {
            self.status = format!("{} of them stay: remove a door, a resident or a linked object in LDtk.", all - keys.len());
        }
    }

    /// Copy all that is selected, a little to the right, and select the copies.
    pub(super) fn copy(&mut self) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs() % 10_000_000);
        let (keys, was) = (self.chosen(), self.draft.now());
        let mut copies = Vec::new();
        for key in &keys {
            let may = matches!(key.0, Kind::Card | Kind::Prop) || (key.0 == Kind::Source && self.can_copy(&key.1));
            if !may || self.draft.is_removed(key) || !self.remember(key) {
                continue;
            }
            let from = &self.draft.homes[key];
            let id = format!("{}-{stamp}{}", from.object.art, NEXT.fetch_add(1, Ordering::Relaxed));
            let copy = (key.0, id.clone());
            let object = Object { label: format!("{id} · a copy, not saved"), id, entity: None, ..from.object.clone() };
            let home = Home {
                object, of: Some(from.of.clone().unwrap_or_else(|| key.clone())), ground: from.ground.clone(), stood: from.stood,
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
            self.status = format!("{} of them have no copy: copy a door or a resident in LDtk.", keys.len() - copies.len());
        }
        self.select(None);
        self.add(copies);
    }

    pub(super) fn tell_draft(&mut self) {
        // A copy that was taken back can not stay selected.
        let kept: Vec<Key> = self.selected.iter().chain(&self.also)
            .filter(|key| !self.draft.is_copy(key) || self.draft.now.contains_key(*key)).cloned().collect();
        self.select(None);
        self.add(kept);
        self.status = if self.draft.is_empty() { "As saved.".into() } else { format!("{}, not saved. Hold B to see it as it was.", self.draft.summary()) };
    }

    /// The operations that write the draft.
    pub(super) fn draft_ops(&self) -> Vec<serde_json::Value> {
        use serde_json::json;
        let mut ops: Vec<serde_json::Value> = Vec::new();
        let mut ground = Vec::new();
        let mut hidden = std::collections::BTreeSet::new();
        for (key, change) in &self.draft.now {
            let Some(home) = self.draft.homes.get(key) else { continue };
            let (kind, id) = (key.0, key.1.as_str());
            let [dx, dy, dz] = change.by.to_array();
            let of = home.of.as_ref().map(|(_, of)| of.as_str());
            let mut op = match kind {
                Kind::Card if of.is_some() => self.card_op("copy_card", of.unwrap_or_default(), json!({"new_id": id, "dx": tenth(dx), "dy": tenth(dy), "dz": tenth(dz)})),
                _ if of.is_some() => json!({"op": "copy_prop", "iid": of, "dx": dx as i64, "dy": dy as i64}),
                Kind::Card if change.gone => self.card_op("hide_card", id, json!({})),
                Kind::Card => self.card_op("move_local_card", id, json!({"dx": tenth(dx), "dy": tenth(dy), "dz": tenth(dz)})),
                _ if change.gone => json!({"op": "remove_prop", "iid": id, "check_links": true}),
                Kind::Door if home.object.art == EDGE_EXIT => json!({"op": "move_exit", "id": id, "dx": dx as i64, "dy": dy as i64}),
                _ => json!({"op": "move_prop", "iid": id, "dx": dx as i64, "dy": dy as i64}),
            };
            if kind == Kind::Card {
                // The writer finds the card where the file has it.
                let at = home.object.at.round();
                op["at"] = json!([at.x, at.y]);
            } else if change.by.truncate() != Vec2::ZERO || change.gone {
                let to = (!change.gone).then_some([dx as i64, dy as i64]);
                ground.extend(home.ground.iter().map(|run| layers::Carry { run: *run, leaves: of.is_none(), to }));
            }
            // The copies of a card in one level are hidden by one name.
            let copy = kind == Kind::Card && change.gone && !hidden.insert((recipe_id(id), level_of(id)));
            if !copy {
                ops.push(op);
            }
        }
        // A copy is of the thing where the file has it, so before that moves.
        ops.sort_by_key(|op| !op["op"].as_str().is_some_and(|name| name.starts_with("copy_")));
        ops.extend(self.layers.carry(&ground));
        ops.extend(self.word_ops());
        ops
    }
}

/// The mark that [`name_each_card`] gives a card of another level.
fn level_of(id: &str) -> Option<&str> {
    id.split_once("@#").map(|(_, level)| level)
}

fn tenth(value: f32) -> f64 {
    (f64::from(value) * 10.0).round() / 10.0
}

/// The survey reads the room as the files have it. Put its boxes where the
/// draft has them. A card's box already follows its picture.
pub(super) fn place(mut editor: ResMut<RoomEditor>) {
    if editor.draft.homes.is_empty() {
        return;
    }
    let editor = &mut *editor;
    // The survey finds the picture of a copied card. The rest have no source yet.
    let draft = &editor.draft;
    editor.objects.retain(|object| !draft.gone(object.kind, &object.id) || draft.now.contains_key(&(object.kind, object.id.clone())));
    if draft.before {
        return;
    }
    let copies = draft.now.iter().filter(|(key, change)| change.born && key.0 != Kind::Card).filter_map(|(key, _)| Some(draft.homes.get(key)?.object.clone()));
    editor.objects.splice(0..0, copies);
    for object in editor.objects.iter_mut().filter(|object| object.kind != Kind::Card) {
        if let Some(change) = editor.draft.now.get(&(object.kind, object.id.clone())) {
            object.rect = Rect::from_center_size(object.rect.center() + change.by.truncate() * Vec2::new(1.0, -1.0), object.rect.size());
        }
    }
}

/// Show the draft on the pictures of the room.
pub(super) fn show(
    mut commands: Commands,
    mut editor: ResMut<RoomEditor>,
    mut cards: Query<&mut SpatialSceneryCard>,
    mut props: Query<(&mut Transform, &mut Visibility, &PropVisual), Without<SpatialSceneryCard>>,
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
                                commands.entity(entity).insert((PropVisual { id: key.1.clone(), ..prop.clone() }, Transform::from_translation(at), Visibility::Inherited));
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
        let entity = if home.of.is_some() { home.picture.map(|picture| picture.entity()) } else {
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

/// Show the draft on the residents, pots and pickups. The simulation places
/// their pictures, some of them each frame, so the move is added to what it
/// wrote last.
pub(super) fn show_placements(
    editor: Res<RoomEditor>,
    mut pictures: Query<(Entity, &FeatureVisual, &mut Transform)>,
    mut moved: Local<std::collections::HashMap<Entity, (Vec3, Vec3)>>,
) {
    if moved.is_empty() && !editor.draft.now.keys().any(|key| key.0 == Kind::Placement) {
        return;
    }
    let mut next = std::collections::HashMap::new();
    for (entity, picture, mut transform) in &mut pictures {
        let by = editor.draft.shown(&(Kind::Placement, picture.id.clone())).by;
        let was = moved.get(&entity).filter(|(_, written)| *written == transform.translation).map(|(home, _)| *home);
        if by == Vec3::ZERO && was.is_none() {
            continue;
        }
        let home = was.unwrap_or(transform.translation);
        let to = home + Vec3::new(by.x, -by.y, 0.0);
        if transform.translation != to { transform.translation = to; }
        if by != Vec3::ZERO { next.insert(entity, (home, to)); }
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
            scale: 1.0, cover: Vec::new(), flip: false, entity: None, at: Vec2::new(x + 200.0, 200.0), art: String::new(), depth: 0.0,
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
