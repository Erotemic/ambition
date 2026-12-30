//! Edit the source that a placement names. Keep each shared definition visible.
use super::*;
use serde_json::{json, Value};

#[derive(serde::Deserialize)]
struct Field {
    kind: String,
    label: String,
    value: String,
    #[serde(skip)]
    draft: String,
}

#[derive(serde::Deserialize)]
pub(super) struct Document {
    kind: String,
    key: String,
    file: String,
    revision: String,
    shared: Vec<String>,
    fields: Vec<Field>,
}

impl Document {
    pub(super) fn load(value: Value) -> Result<Self, serde_json::Error> {
        let mut doc: Self = serde_json::from_value(value)?;
        for f in &mut doc.fields {
            f.draft.clone_from(&f.value);
        }
        Ok(doc)
    }
    pub(super) fn op(&self) -> Option<Value> {
        let changes: serde_json::Map<String, Value> = self
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| f.draft != f.value)
            .map(|(i, f)| (i.to_string(), json!(f.draft)))
            .collect();
        (!changes.is_empty()).then(||json!({"op":"edit_content","kind":self.kind,"key":self.key,"revision":self.revision,"changes":changes}))
    }
}

fn read(editor: &mut RoomEditor, kind: &str, key: &str) {
    editor.content_serial += 1;
    let serial = editor.content_serial;
    editor.content = None;
    editor.fetch(
        format!(
            "/api/room-content?kind={}&key={}",
            query_text(kind),
            query_text(key)
        ),
        move |v| Fetched::Content(serial, v),
    );
}

pub(super) fn panel(ui: &mut egui::Ui, e: &mut RoomEditor) {
    let mut request = None;
    let dirty = e.dirty();
    ui.collapsing("NPC routines · Dialogue · Encounter waves", |ui| {
        ui.add_enabled_ui(!dirty, |ui| {
            if let Some(view) = &e.fields {
                for (name, _, key) in &view.rows {
                    if key.is_empty() || key == "null" {
                        continue;
                    }
                    let (kind, label) = match (view.kind.as_str(), name.as_str()) {
                        ("NpcSpawn", "character_id") => ("routine", "Routine"),
                        ("NpcSpawn", "dialogue_id") => ("dialogue", "Dialogue"),
                        ("EncounterTrigger", "id") => ("waves", "Waves"),
                        _ => continue,
                    };
                    if ui.button(format!("{label} · {key}")).clicked() {
                        request = Some((kind, key.clone()));
                    }
                }
            }
            ui.add(
                egui::TextEdit::singleline(&mut e.content_key)
                    .hint_text("Character, Yarn node or encounter ID"),
            );
            ui.horizontal(|ui| {
                for (kind, label) in [
                    ("routine", "Routine"),
                    ("dialogue", "Dialogue"),
                    ("waves", "Waves"),
                ] {
                    if ui
                        .add_enabled(!e.content_key.trim().is_empty(), egui::Button::new(label))
                        .clicked()
                    {
                        request = Some((kind, e.content_key.trim().to_owned()));
                    }
                }
            });
        });
        let Some(doc) = e.content.as_mut() else {
            return;
        };
        ui.strong(&doc.key);
        ui.weak(&doc.file);
        ui.weak("Save changes the shared source. Enable F12 to load content changes.");
        if !doc.shared.is_empty() {
            ui.label(format!("Schedule used by {}", doc.shared.join(", ")));
        }
        egui::ScrollArea::vertical()
            .id_salt("source_content")
            .max_height(310.)
            .show(ui, |ui| {
                for (i, f) in doc.fields.iter_mut().enumerate() {
                    ui.push_id(i, |ui| match f.kind.as_str() {
                        "context" => {
                            ui.weak(&f.value);
                        }
                        "line" => {
                            ui.label(&f.label);
                            ui.add(
                                egui::TextEdit::multiline(&mut f.draft)
                                    .desired_rows(1)
                                    .desired_width(300.),
                            );
                        }
                        "jump" => {
                            ui.horizontal(|ui| {
                                ui.label("Jump");
                                ui.text_edit_singleline(&mut f.draft);
                                if ui
                                    .add_enabled(
                                        !dirty && f.draft == f.value,
                                        egui::Button::new("Follow"),
                                    )
                                    .clicked()
                                {
                                    request = Some(("dialogue", f.draft.clone()));
                                }
                            });
                        }
                        "place" => {
                            ui.horizontal(|ui| {
                                ui.label(&f.label);
                                ui.add(
                                    egui::TextEdit::singleline(&mut f.draft).desired_width(155.),
                                );
                                egui::ComboBox::from_id_salt("marks")
                                    .selected_text("Marks")
                                    .show_ui(ui, |ui| {
                                        for mark in
                                            e.instances.iter().filter_map(source::Instance::mark)
                                        {
                                            ui.selectable_value(
                                                &mut f.draft,
                                                format!("@{mark}"),
                                                mark,
                                            );
                                        }
                                    });
                            });
                        }
                        _ => {
                            ui.horizontal(|ui| {
                                ui.label(&f.label);
                                if f.kind == "hour" {
                                    let mut value = f.draft.parse::<i32>().unwrap_or_default();
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut value)
                                                .range(0..=24)
                                                .suffix(" h"),
                                        )
                                        .changed()
                                    {
                                        f.draft = value.to_string();
                                    }
                                } else if let Ok(mut value) = f.draft.parse::<f32>() {
                                    let drag = egui::DragValue::new(&mut value);
                                    let drag = if f.kind == "delay" {
                                        drag.range(0.0..=f32::MAX).speed(0.05).suffix(" s")
                                    } else {
                                        drag.suffix(" px")
                                    };
                                    if ui.add(drag).changed() {
                                        f.draft = value.to_string();
                                    }
                                }
                            });
                        }
                    });
                }
            });
        if ui
            .add_enabled(!dirty, egui::Button::new("Close source"))
            .clicked()
        {
            e.content = None;
        }
    });
    if let Some((kind, key)) = request.filter(|_| !e.dirty()) {
        read(e, kind, &key);
    }
}

pub(super) fn draw(e: &RoomEditor, g: &mut bevy::gizmos::GizmoAsset) {
    let Some(doc) = &e.content else { return };
    let half = e.room_size * 0.5;
    let color = Color::srgb(0.24, 0.86, 1.);
    for (i, f) in doc.fields.iter().enumerate() {
        if f.kind == "place" {
            let Some(name) = f.draft.strip_prefix('@') else {
                continue;
            };
            let Some(mark) = e.instances.iter().find(|i| i.mark() == Some(name)) else {
                continue;
            };
            let p = mark.center(half);
            g.line_2d(p, p + Vec2::Y * 32., color);
            if let Some(o) = e
                .selected
                .as_ref()
                .and_then(|k| e.find(k))
                .filter(|o| o.art == "NpcSpawn")
            {
                g.line_2d(o.rect.center(), p, color);
            }
        } else if f.kind == "x" {
            let Some(y) = doc.fields.get(i + 1).filter(|f| f.kind == "y") else {
                continue;
            };
            if let (Ok(x), Ok(y)) = (f.draft.parse::<f32>(), y.draft.parse::<f32>()) {
                let p = Vec2::new(x - half.x, half.y - y);
                for d in [Vec2::X, Vec2::Y] {
                    g.line_2d(p - d * 14., p + d * 14., color);
                }
            }
        }
    }
}
