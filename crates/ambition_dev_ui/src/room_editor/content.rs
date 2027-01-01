//! Edit the source that a placement names. Keep each shared definition visible.
use super::*;
use serde_json::{json, Value};
use super::tuning;

#[derive(serde::Deserialize)]
struct Field {
    kind: String,
    label: String,
    value: String,
    /// The wave and the mob of an encounter that this is of, from 1.
    #[serde(default)]
    wave: u32,
    #[serde(default)]
    mob: u32,
    #[serde(default)]
    size: Vec<f32>,
    /// The column of a Yarn line, and whether this is the end of the line before it.
    #[serde(default)]
    indent: usize,
    #[serde(default)]
    tail: bool,
    /// The rooms that have this place.
    #[serde(default)]
    rooms: Vec<String>,
    #[serde(skip)]
    draft: String,
}

#[derive(serde::Deserialize)]
pub(super) struct Document {
    kind: String,
    key: String,
    file: String,
    /// Where the game and the author's text editor find the file, and the line of this source in it.
    #[serde(default)]
    path: std::path::PathBuf,
    #[serde(default)]
    line: usize,
    /// When the file was last written, as this was read.
    #[serde(skip)]
    written: Option<std::time::SystemTime>,
    revision: String,
    shared: Vec<String>,
    /// The rooms that the resident starts in, and the stops of the day that are nowhere.
    #[serde(default)]
    home: Vec<String>,
    #[serde(default)]
    wrong: Vec<String>,
    fields: Vec<Field>,
    /// The mob whose place the pointer holds, by its `x` field, and where it holds it.
    #[serde(skip)]
    held: Option<(usize, Vec2)>,
}

impl Document {
    pub(super) fn load(value: Value) -> Result<Self, serde_json::Error> {
        let mut doc: Self = serde_json::from_value(value)?;
        for f in &mut doc.fields {
            f.draft.clone_from(&f.value);
        }
        doc.written = doc.stamp();
        Ok(doc)
    }
    fn stamp(&self) -> Option<std::time::SystemTime> {
        std::fs::metadata(&self.path).and_then(|file| file.modified()).ok()
    }

    /// Whether another program wrote the file since it was read.
    pub(super) fn is_old(&self) -> bool {
        self.stamp().is_some_and(|stamp| self.written != Some(stamp))
    }

    pub(super) fn source(&self) -> (String, String) {
        (self.kind.clone(), self.key.clone())
    }

    /// The words of a field as the panel has them.
    pub(super) fn draft(&self, field: usize) -> &str {
        self.fields.get(field).map_or("", |f| if f.kind == "context" { &f.value } else { &f.draft })
    }

    /// The words of a line that the author can change.
    pub(super) fn words(&mut self, field: usize) -> Option<&mut String> {
        self.fields.get_mut(field).filter(|f| f.kind == "line").map(|f| &mut f.draft)
    }

    /// Who says a line, and what.
    pub(super) fn spoken(&self, field: usize) -> (String, String) {
        let Some(f) = self.fields.get(field) else { return Default::default() };
        if f.kind == "line" { return (f.label.trim_end_matches(':').to_owned(), preview::plain(&f.draft)); }
        // A line that the panel does not edit: it has a variable in it, or nobody says it.
        let who = f.value.split_once(": ").filter(|(who, _)| !who.is_empty() && who.len() < 40 && !who.contains(['{', '.', '[']));
        who.map_or_else(|| (String::new(), preview::plain(&f.value)), |(who, text)| (who.to_owned(), preview::plain(text)))
    }

    /// The Yarn lines of a conversation, each with its column.
    pub(super) fn rows(&self) -> Vec<(usize, preview::Row)> {
        self.fields.iter().enumerate().filter(|(_, f)| !f.tail).map(|(i, f)| {
            let row = match f.kind.as_str() {
                "jump" => preview::Row::Jump(i),
                "line" if f.label == "->" => {
                    let tail = self.fields.get(i + 1).filter(|next| next.tail && next.value.contains("<<if"));
                    preview::Row::Option(i, tail.map(|next| next.value.clone()))
                }
                "line" => preview::Row::Say(i),
                // An option with a variable in it.
                _ if f.value.starts_with("->") => preview::Row::Option(i, None),
                _ => preview::row_of(i, &f.value),
            };
            (f.indent, row)
        }).collect()
    }

    /// The place of each mob in the room, its body and its wave, by the index of its `x`.
    fn spawns(&self) -> impl Iterator<Item = (usize, Vec2, Vec2, u32)> + '_ {
        self.fields.iter().enumerate().filter(|(_, f)| f.kind == "x").filter_map(|(i, f)| {
            let y = self.fields.get(i + 1).filter(|f| f.kind == "y")?;
            let size = Vec2::new(f.size.first().copied().unwrap_or(28.0), f.size.get(1).copied().unwrap_or(28.0));
            Some((i, Vec2::new(f.draft.parse().ok()?, y.draft.parse().ok()?), size, f.wave))
        })
    }

    /// Whether this is the numbers of a character, or of the player.
    pub(super) fn is_tuning(&self) -> bool {
        matches!(self.kind.as_str(), "character" | "defaults")
    }

    /// The character whose numbers these are. `None` for the player's.
    pub(super) fn character(&self) -> Option<&str> {
        (self.kind == "character").then_some(self.key.as_str())
    }

    /// Each number and switch that the draft changes.
    pub(super) fn changed(&self) -> impl Iterator<Item = (&str, &str)> {
        self.fields.iter().filter(|f| f.draft != f.value).map(|f| (f.label.as_str(), f.draft.as_str()))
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

/// The button that opens the source in the author's own text editor.
pub(super) fn open_button(ui: &mut egui::Ui, doc: &Document, status: &mut String) {
    let name = if doc.kind == "dialogue" { "Open the Yarn file" } else { "Open the file" };
    let tip = "Opens it at this place in VS Code, or in the program that your system has for it. Set AMBITION_TEXT_EDITOR to a command for another one. What you save there is read again here.";
    if ui.add_enabled(doc.path.is_file(), egui::Button::new(name)).on_hover_text(tip).clicked() {
        *status = match open_file(&doc.path, doc.line.max(1)) {
            Ok(program) => format!("Opened {} in {program}.", doc.file),
            Err(error) => format!("Cannot open {}. {error}", doc.file),
        };
    }
}

/// Start a program with a window on `path`. Returns its name.
fn open_file(path: &std::path::Path, line: usize) -> Result<String, String> {
    let system = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
    let file = path.display().to_string();
    let mut tries = Vec::new();
    if let Ok(own) = std::env::var("AMBITION_TEXT_EDITOR") {
        let mut words = own.split_whitespace().map(str::to_owned);
        if let Some(program) = words.next() { tries.push((program, words.chain([file.clone()]).collect())); }
    }
    let code = if cfg!(windows) { "code.cmd" } else { "code" };
    tries.push((code.to_owned(), vec!["-g".to_owned(), format!("{file}:{line}")]));
    tries.push((system.to_owned(), vec![file]));
    let mut why = String::new();
    for (program, words) in tries {
        let quiet = std::process::Stdio::null;
        match std::process::Command::new(&program).args(words).stdin(quiet()).stdout(quiet()).stderr(quiet()).spawn() {
            Ok(mut child) => {
                // Reap it, so that it is not left as a zombie of the game.
                std::thread::spawn(move || child.wait());
                return Ok(program);
            }
            Err(error) => why = format!("{program}: {error}"),
        }
    }
    Err(why)
}

pub(super) fn read(editor: &mut RoomEditor, kind: &str, key: &str) {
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
    let mut row = None;
    let dirty = e.dirty();
    ui.collapsing("NPC routines · Dialogue · Encounter waves · Values", |ui| {
        ui.add_enabled_ui(!dirty, |ui| {
            if let Some(view) = &e.fields {
                for (name, _, key) in &view.rows {
                    // A trigger without an id starts the waves of its room's name.
                    let room_key = (view.kind == "EncounterTrigger" && name == "id" && matches!(key.as_str(), "" | "null")).then_some(&e.room);
                    let key = room_key.unwrap_or(key);
                    if key.is_empty() || key == "null" {
                        continue;
                    }
                    let (kind, label) = match (view.kind.as_str(), name.as_str()) {
                        ("NpcSpawn", "character_id") => ("routine", "Routine"),
                        ("NpcSpawn", "dialogue_id") => ("dialogue", "Dialogue"),
                        ("EncounterTrigger", "id") => ("waves", "Waves"),
                        ("EnemySpawn", "character_id") => ("character", "Values"),
                        _ => continue,
                    };
                    if ui.button(format!("{label} · {key}")).clicked() {
                        request = Some((kind.to_owned(), key.clone()));
                    }
                    if kind == "routine" && ui.button(format!("Values · {key}")).clicked() {
                        request = Some(("character".to_owned(), key.clone()));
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
                    ("character", "Values"),
                ] {
                    if ui
                        .add_enabled(!e.content_key.trim().is_empty(), egui::Button::new(label))
                        .clicked()
                    {
                        request = Some((kind.to_owned(), e.content_key.trim().to_owned()));
                    }
                }
                if ui.button("Player values").on_hover_text("How the player moves, when their character states no movement of its own").clicked() {
                    request = Some(("defaults".to_owned(), "player".to_owned()));
                }
            });
        });
        preview::start(ui, e);
        let Some(doc) = e.content.as_mut() else {
            return;
        };
        ui.horizontal(|ui| {
            ui.strong(&doc.key);
            open_button(ui, doc, &mut e.status);
        });
        ui.weak(&doc.file);
        if doc.is_old() {
            if doc.op().is_none() {
                request = Some((doc.kind.clone(), doc.key.clone()));
            } else {
                ui.colored_label(ui.visuals().warn_fg_color, "The file changed in another program. Discard your edits here to read it.");
            }
        }
        ui.weak("Save changes the shared source. Enable F12 to load content changes.");
        let tuned = doc.is_tuning();
        if !doc.shared.is_empty() {
            ui.label(format!("{} {}", if tuned { "In the encounters" } else { "Schedule used by" }, doc.shared.join(", ")));
        }
        if !doc.home.is_empty() {
            let rooms: Vec<&str> = doc.home.iter().take(8).map(String::as_str).collect();
            let more = doc.home.len().saturating_sub(rooms.len());
            let more = if more > 0 { format!(" and {more} more") } else { String::new() };
            ui.label(format!("Starts in {}{more}", rooms.join(", "))).on_hover_text(doc.home.join("\n"));
        }
        if tuned {
            tuning::summary(ui, &mut e.tuning);
            ui.add(egui::TextEdit::singleline(&mut e.tuning.filter).hint_text("Find a value"));
        }
        for line in &doc.wrong { ui.colored_label(ui.visuals().error_fg_color, line); }
        let here = e.room.clone();
        let people: Vec<(String, String)> = e.palette.as_ref().and_then(|p| p["characters"].as_array()).into_iter().flatten()
            .filter_map(|c| Some((c["id"].as_str()?.to_owned(), c["name"].as_str().unwrap_or_default().to_owned()))).collect();
        if doc.kind == "waves" {
            ui.weak("Drag a box in the room to move where a mob appears.");
        }
        if doc.kind == "dialogue" { ui.weak("Branches and commands are read-only here."); }
        egui::ScrollArea::vertical()
            .id_salt("source_content")
            .max_height(310.)
            .show(ui, |ui| {
                let mut above = (0, 0);
                for (i, f) in doc.fields.iter_mut().enumerate() {
                    if f.wave > 0 && (f.wave, f.mob) != above {
                        above = (f.wave, f.mob);
                        ui.push_id(("row", i), |ui| row_head(ui, f, dirty, &mut row));
                    }
                    if tuned && f.draft == f.value && !f.label.contains(e.tuning.filter.trim()) { continue; }
                    ui.push_id(i, |ui| match f.kind.as_str() {
                        "number" | "flag" => tuned_value(ui, f),
                        "context" => {
                            ui.weak(&f.value);
                        }
                        "title" => {
                            ui.add(egui::TextEdit::singleline(&mut f.draft).desired_width(300.));
                        }
                        "character" => who(ui, f, &people),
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
                                    request = Some(("dialogue".to_owned(), f.draft.clone()));
                                }
                            });
                        }
                        "place" => {
                            let near = f.draft == f.value && !f.rooms.is_empty();
                            let place = match f.rooms.as_slice() {
                                _ if !near => String::new(),
                                rooms if rooms.contains(&here) => "in this room".to_owned(),
                                [room] => format!("in {room}"),
                                rooms => format!("in {} rooms", rooms.len()),
                            };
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
                            if !place.is_empty() { ui.weak(place).on_hover_text(f.rooms.join(", ")); }
                        }
                        _ => {
                            ui.horizontal(|ui| {
                                // The head of the row names the mob.
                                ui.label(if f.mob > 0 { f.kind.as_str() } else { f.label.as_str() });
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
        read(e, &kind, &key);
    }
    if let (Some((what, wave, mob)), Some(doc)) = (row, e.content.as_ref()) {
        if what == "look" {
            e.look = doc.spawns().find(|(i, ..)| doc.fields[*i].wave == wave && doc.fields[*i].mob == mob).map(|(_, place, ..)| place);
            return;
        }
        let op = json!({"op":"edit_content","kind":doc.kind,"key":doc.key,"revision":doc.revision,"changes":{},
            "row":{"do":what,"wave":wave,"mob":mob}});
        e.send("apply", json!([op]));
    }
}

/// The head of a wave or a mob, and the buttons that copy it and take it out.
fn row_head(ui: &mut egui::Ui, f: &Field, dirty: bool, row: &mut Option<(&'static str, u32, u32)>) {
    ui.separator();
    ui.horizontal(|ui| {
        if f.mob == 0 {
            ui.label(egui::RichText::new(format!("Wave {}", f.wave)).strong().color(wave_ink(f.wave)));
        } else {
            ui.label(f.label.strip_suffix(" x").unwrap_or(&f.label));
        }
        if f.mob > 0 && ui.small_button("Look").on_hover_text("Bring the place where it appears into view").clicked() {
            *row = Some(("look", f.wave, f.mob));
        }
        for (what, name) in [("copy", "Copy"), ("remove", "Remove")] {
            if ui.add_enabled(!dirty, egui::Button::new(name).small()).on_hover_text("Written at once. Save your other edits first.").clicked() {
                *row = Some((what, f.wave, f.mob));
            }
        }
    });
}

/// A number or a switch, and what the file has when the draft is another.
fn tuned_value(ui: &mut egui::Ui, f: &mut Field) {
    ui.horizontal(|ui| {
        ui.label(&f.label);
        if f.kind == "flag" {
            let mut on = f.draft == "true";
            if ui.checkbox(&mut on, "").changed() { f.draft = on.to_string(); }
        } else if let Ok(mut value) = f.draft.parse::<f64>() {
            let whole = !f.value.contains(['.', 'e', 'E']);
            let step = (f.value.parse::<f64>().unwrap_or(1.0).abs() * 0.005).max(if whole { 0.1 } else { 0.001 });
            let drag = egui::DragValue::new(&mut value).speed(step).max_decimals(if whole { 0 } else { 4 });
            if ui.add(drag).changed() {
                f.draft = if whole { format!("{value:.0}") } else { format!("{:?}", value as f32) };
            }
        }
        if f.draft != f.value && ui.small_button(format!("was {}", f.value)).on_hover_text("Put it back").clicked() { f.draft.clone_from(&f.value); }
    });
}

/// A character by its ID, and the ones whose ID or name has what is typed.
fn who(ui: &mut egui::Ui, f: &mut Field, people: &[(String, String)]) {
    ui.horizontal(|ui| {
        ui.label("who");
        ui.add(egui::TextEdit::singleline(&mut f.draft).desired_width(200.));
    });
    if f.draft == f.value || people.iter().any(|(id, _)| *id == f.draft) { return; }
    let wanted = f.draft.to_lowercase();
    let found: Vec<_> = people.iter().filter(|(id, name)| id.contains(&wanted) || name.to_lowercase().contains(&wanted)).take(8).collect();
    if found.is_empty() { ui.weak("No character has this name."); }
    for (id, name) in found {
        if ui.small_button(format!("{name} · {id}")).clicked() { f.draft.clone_from(id); }
    }
}

const WAVE_INKS: [[f32; 3]; 4] = [[0.24, 0.86, 1.0], [1.0, 0.78, 0.25], [1.0, 0.45, 0.6], [0.55, 1.0, 0.45]];

fn wave_color(wave: u32) -> Color {
    let [r, g, b] = WAVE_INKS[wave.saturating_sub(1) as usize % WAVE_INKS.len()];
    Color::srgb(r, g, b)
}

fn wave_ink(wave: u32) -> egui::Color32 {
    let [r, g, b] = WAVE_INKS[wave.saturating_sub(1) as usize % WAVE_INKS.len()].map(|part| (part * 255.0) as u8);
    egui::Color32::from_rgb(r, g, b)
}

/// Drag the place where a mob appears. Returns whether the pointer is busy with one.
pub(super) fn point(e: &mut RoomEditor, mouse: &ButtonInput<MouseButton>) -> bool {
    let Some(at) = e.pointer.map(|at| e.room_point(at)) else { return false };
    let Some(doc) = e.content.as_mut() else { return false };
    if !mouse.pressed(MouseButton::Left) { doc.held = None; }
    if mouse.just_pressed(MouseButton::Left) {
        doc.held = doc.spawns().filter(|(_, place, size, _)| ((at - *place).abs() - *size * 0.5).max_element() <= 4.0)
            .min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at))).map(|(i, place, ..)| (i, place - at));
    }
    let Some((i, grip)) = doc.held else { return false };
    let to = (at + grip).round();
    for (f, to) in doc.fields[i..].iter_mut().zip([to.x, to.y]) {
        // "1180" and "1180.0" are one place.
        if f.draft.parse() != Ok(to) { f.draft = to.to_string(); }
    }
    true
}

pub(super) fn draw(e: &RoomEditor, g: &mut bevy::gizmos::GizmoAsset) {
    let Some(doc) = &e.content else { return };
    let half = e.room_size * 0.5;
    let color = Color::srgb(0.24, 0.86, 1.);
    for f in &doc.fields {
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
        }
    }
    for (_, place, size, wave) in doc.spawns() {
        let middle = Vec2::new(place.x - half.x, half.y - place.y);
        let (a, b) = (middle - size * 0.5, middle + size * 0.5);
        let corners = [a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y), a];
        g.linestrip_2d(corners, wave_color(wave));
        // One line on the box for each wave before it, so that the order reads without colour.
        for n in 0..wave {
            let x = a.x + 3.0 + n as f32 * 4.0;
            g.line_2d(Vec2::new(x, b.y + 3.0), Vec2::new(x, b.y + 9.0), wave_color(wave));
        }
    }
}
