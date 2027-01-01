//! The words of the room: on a sign, or free.
//!
//! The words of a sign are `DebugLabel`s inside its box. They go with the sign,
//! and the panel of the sign changes them. Free words are objects of the scene.
use super::*;
use ambition_platformer2d::render::rendering::label_layout::{WorldLabel, WorldLabelFamily};
use ambition_platformer2d::render::rendering::per_view::ViewCopy;

/// A prop no larger than this takes its words along when it is removed
/// (`SIGN_AREA` of `sign_text.py`).
const SIGN_AREA: f32 = 400.0 * 240.0;

impl RoomEditor {
    /// Words that no prop holds are selected as they are.
    pub(super) fn free_words(&mut self) {
        let half = self.room_size * 0.5;
        self.objects.extend(self.instances.iter().filter(|i| !i.text.is_empty() && i.sign.is_empty()).map(|i| i.object(half)));
    }

    /// What the draft does to these words: how far they moved, and whether they are gone.
    fn words_shown(&self, i: &source::Instance) -> (Vec2, bool) {
        let own = self.draft.shown(&(Kind::Source, i.iid.clone()));
        if own != default() || i.sign.is_empty() { return (own.by.truncate(), own.gone); }
        let sign = self.draft.shown(&(Kind::Prop, i.sign.clone()));
        let small = self.objects.iter().any(|o| o.id == i.sign && o.kind == Kind::Prop && o.rect.width() * o.rect.height() <= SIGN_AREA);
        (sign.by.truncate(), sign.gone && small)
    }

    pub(super) fn word_ops(&self) -> Vec<serde_json::Value> {
        self.draft.words.iter()
            .filter(|(iid, _)| !self.instances.iter().any(|i| i.iid == **iid && self.words_shown(i).1))
            .map(|(iid, text)| if text.trim().is_empty() {
                serde_json::json!({"op": "remove_prop", "iid": iid, "check_links": true})
            } else {
                serde_json::json!({"op": "set_prop", "iid": iid, "fields": {"text": text}})
            }).collect()
    }
}

/// Show the draft on the words of the room.
pub(super) fn show(
    editor: Res<RoomEditor>,
    mut labels: Query<(Entity, &mut WorldLabel, &mut Text2d), Without<ViewCopy>>,
    mut homes: Local<std::collections::HashMap<Entity, (Vec3, String, f32)>>,
) {
    if homes.is_empty() && !editor.draft.is_shown() { return; }
    homes.retain(|entity, _| labels.contains(*entity));
    for (entity, mut label, mut text) in &mut labels {
        if label.family != WorldLabelFamily::Signage { continue; }
        let Some(i) = label.owner_id.splitn(3, ':').nth(2).and_then(|iid| editor.instances.iter().find(|i| i.iid == iid)) else { continue };
        let (by, gone) = editor.words_shown(i);
        let words = editor.draft.words.get(&i.iid).filter(|_| !editor.draft.before);
        if by == Vec2::ZERO && !gone && words.is_none() && !homes.contains_key(&entity) { continue; }
        let (anchor, was, opacity) = homes.entry(entity).or_insert_with(|| (label.anchor, text.0.clone(), label.owner_opacity));
        let to = *anchor + Vec3::new(by.x, -by.y, 0.0);
        let opacity = if gone { 0.0 } else { *opacity };
        if label.anchor != to { label.anchor = to; }
        if label.owner_opacity != opacity { label.owner_opacity = opacity; }
        let words = words.unwrap_or(was);
        if text.0 != *words { text.0.clone_from(words); }
        if by == Vec2::ZERO && !gone && !editor.draft.words.contains_key(&i.iid) { homes.remove(&entity); }
    }
}

/// The words of what is selected.
pub(super) fn panel(ui: &mut egui::Ui, editor: &mut RoomEditor, object: &Object) {
    if !matches!(object.kind, Kind::Prop | Kind::Source) { return; }
    let lines: Vec<(String, String)> = editor.instances.iter()
        .filter(|i| !i.text.is_empty() && (i.iid == object.id || (object.kind == Kind::Prop && i.sign == object.id)))
        .map(|i| (i.iid.clone(), i.text.clone())).collect();
    if lines.is_empty() {
        if object.kind == Kind::Prop && !editor.draft.is_copy(&(object.kind, object.id.clone()))
            && ui.add_enabled(!editor.locked(), egui::Button::new("Write on it")).on_hover_text("Adds a text in the middle of it").clicked()
        {
            let middle = editor.room_point(object.rect.center());
            let wide = (object.rect.width() - 20.0).max(40.0).round();
            editor.send("apply", serde_json::json!([{"op": "add_prop", "entity": {"type": "DebugLabel",
                "px": [(middle.x - wide * 0.5).round(), (middle.y - 12.0).round()], "size": [wide, 24],
                "fields": {"name": format!("{}_text", object.art), "text": "TEXT", "category": "Custom"}}}]));
        }
        return;
    }
    ui.label("Text");
    for (iid, was) in lines {
        let mut text = editor.draft.words.get(&iid).cloned().unwrap_or_else(|| was.clone());
        if ui.add_enabled(!editor.locked(), egui::TextEdit::singleline(&mut text).desired_width(f32::INFINITY).hint_text("no text: it is removed when you save")).changed() {
            if text == was { editor.draft.words.remove(&iid); } else { editor.draft.words.insert(iid, text); }
            editor.tell_draft();
        }
    }
}
