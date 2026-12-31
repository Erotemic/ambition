//! What the author moved and took out, and has not saved.
//!
//! The game shows a draft at once, on the objects that are in the room, and no
//! file changes. So an author arranges many things, looks at the result from
//! any place, compares it with the room as it was, and then saves all of it as
//! one revision or throws it away.
use super::*;
use std::collections::BTreeMap;

pub(super) type Key = (Kind, String);

/// How an object differs from the room as saved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Change {
    /// Room pixels, y down. z is the depth of a card.
    pub by: Vec3,
    pub gone: bool,
}

pub(super) type Changes = BTreeMap<Key, Change>;

/// An object as it was when the author first touched it.
struct Home {
    object: Object,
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
    past: Vec<Changes>,
    future: Vec<Changes>,
    /// Show the room as saved, while the author holds B or the button.
    pub before: bool,
    pub before_button: bool,
}

impl Draft {
    pub(super) fn is_empty(&self) -> bool {
        self.now.is_empty()
    }

    pub(super) fn now(&self) -> Changes {
        self.now.clone()
    }

    /// Put back what the screen shows. The pictures follow in [`show`].
    pub(super) fn discard(&mut self) {
        self.now.clear();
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
    fn shown(&self, key: &Key) -> Change {
        if self.before { Change::default() } else { self.now.get(key).copied().unwrap_or_default() }
    }

    pub(super) fn gone(&self, kind: Kind, id: &str) -> bool {
        !self.now.is_empty() && self.shown(&(kind, id.to_owned())).gone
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
        let moved = self.now.len() - gone;
        [(moved, "moved"), (gone, "removed")].iter().filter(|(count, _)| *count > 0).map(|(count, what)| format!("{count} {what}")).collect::<Vec<_>>().join(", ")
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

    fn remember(&mut self, key: &Key) -> bool {
        if self.draft.homes.contains_key(key) {
            return true;
        }
        let Some(object) = self.find(key).cloned() else { return false };
        let ground = if key.0 == Kind::Prop { self.ground(&key.1) } else { Vec::new() };
        let (top_left, size) = self.box_of(&object);
        let stood = key.0 == Kind::Prop && ground.is_empty()
            && self.layers.floor(top_left, size).is_some_and(|top| (top - top_left.y).abs() <= 4.0);
        self.draft.homes.insert(key.clone(), Home { object, ground, stood, picture: None, shown: Change::default() });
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
        for key in keys {
            if !self.draftable(key) || !self.remember(key) {
                continue;
            }
            let mut change = from.get(key).copied().unwrap_or_default();
            change.by += delta;
            change.by = if key.0 == Kind::Card { (change.by * 10.0).round() / 10.0 } else { change.by.round().with_z(0.0) };
            let home = &self.draft.homes[key];
            if home.stood && self.snap_props {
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
        let (keys, was) = (self.chosen(), self.draft.now());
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
            if self.remember(key) {
                self.draft.now.entry(key.clone()).or_default().gone = !back;
            }
        }
        self.draft.step(was);
        self.tell_draft();
        if keys.len() < all {
            self.status = format!("{} of them stay: remove a door, a resident or a linked object in LDtk.", all - keys.len());
        }
    }

    pub(super) fn tell_draft(&mut self) {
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
            let mut op = match kind {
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
                ground.extend(home.ground.iter().map(|run| (*run, to)));
            }
            // The copies of a card in one level are hidden by one name.
            let copy = kind == Kind::Card && change.gone && !hidden.insert((recipe_id(id), level_of(id)));
            if !copy {
                ops.push(op);
            }
        }
        ops.extend(self.layers.carry(&ground));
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
    if editor.draft.now.is_empty() || editor.draft.before {
        return;
    }
    let editor = &mut *editor;
    for object in editor.objects.iter_mut().filter(|object| object.kind != Kind::Card) {
        if let Some(change) = editor.draft.now.get(&(object.kind, object.id.clone())) {
            object.rect = Rect::from_center_size(object.rect.center() + change.by.truncate() * Vec2::new(1.0, -1.0), object.rect.size());
        }
    }
}

/// Show the draft on the pictures of the room.
pub(super) fn show(
    mut editor: ResMut<RoomEditor>,
    mut cards: Query<&mut SpatialSceneryCard>,
    mut props: Query<(&mut Transform, &mut Visibility), (With<PropVisual>, Without<SpatialSceneryCard>)>,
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
        let home = editor.draft.homes.get_mut(&key).expect("a key of the map");
        let entity = entities.get(&key).copied();
        if home.picture.map(|picture| picture.entity()) != entity {
            // New, or drawn again by a reload: it stands where the file has it.
            home.shown = Change::default();
            home.picture = entity.and_then(|entity| {
                if let Ok(card) = cards.get(entity) {
                    return Some(Picture::Card(entity, card.spec.min, card.spec.depth));
                }
                props.get(entity).ok().map(|(at, _)| Picture::Prop(entity, at.translation))
            });
        }
        if home.shown != want {
            match home.picture {
                Some(Picture::Card(entity, min, depth)) => if let Ok(mut card) = cards.get_mut(entity) {
                    card.spec.min = ae::Vec2::new(min.x + want.by.x, min.y + want.by.y);
                    card.spec.depth = depth + want.by.z;
                },
                Some(Picture::Prop(entity, at)) => if let Ok((mut transform, mut visibility)) = props.get_mut(entity) {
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
