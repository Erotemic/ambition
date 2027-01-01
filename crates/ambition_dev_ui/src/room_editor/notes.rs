//! Room notes belong to the editor. The game and the command line use the same writer.

use super::*;
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::combat::components::ActorIdentity;
use ambition_platformer2d::sprite_sheet::character::CharacterAnimator;
use ambition_platformer2d::combat::hurtbox_resolution::BodyPoseClock;
use ambition_platformer2d::platformer::markers::PrimaryPlayer;
use ambition_platformer2d::rollback::RollbackSessionOwnership;
use ambition_platformer2d::time::{DayClock, DayCycle};
use serde_json::{json, Value};

const TAGS: [(&str, &str); 8] = [
    ("looks_wrong", "Looks wrong"), ("place", "Place"), ("size", "Size"), ("depth", "Depth"),
    ("motion", "Motion"), ("words", "Words"), ("idea", "Idea"), ("mara_town", "Mara Town"),
];

#[derive(Default)]
pub(super) struct Notes {
    room: String,
    rows: Vec<Value>,
    view: Value,
    picking: bool,
    pub(super) shot: u8,
    images: Vec<Mutex<Receiver<Image>>>,
    pub(super) start: Option<Vec2>,
    pub(super) draft: Option<Value>,
    text: String,
    tag: String,
    reason: String,
    focus: bool,
    saving: bool,
    confirm_send: bool,
    pub(super) quick: bool,
    paused_here: bool,
    error: String,
}

pub(super) fn open(
    keys: Res<ButtonInput<KeyCode>>,
    mut editor: ResMut<RoomEditor>,
    tools: Option<ResMut<DeveloperTools>>,
    mut contexts: Query<&mut EguiContext, With<PrimaryEguiContext>>,
) {
    let Some(mut tools) = tools else { return };
    if tools.room_editor_visible || !keys.just_pressed(KeyCode::KeyN)
        || keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight)
        || contexts.iter_mut().any(|mut c| c.get_mut().egui_wants_keyboard_input())
    { return; }
    tools.room_editor_visible = true;
    editor.notes.quick = true;
}

pub(super) fn observe(
    mut editor: ResMut<RoomEditor>,
    tools: Res<DeveloperTools>,
    quality: Option<Res<ambition_platformer2d::render::quality::ResolvedVisualQuality>>,
    clock: Option<Res<DayClock>>,
    cycle: Option<Res<DayCycle>>,
    primary: PrimaryLiveRoomSpec,
    skies: Option<Res<ambition_platformer2d::render::rendering::rain::RoomSkies>>,
    settings: Option<Res<ambition_platformer2d::persistence::settings::UserSettings>>,
    save: Option<Res<ambition_platformer2d::persistence::save::AmbitionGameSave>>,
    #[cfg(feature = "dialogue")]
    dialogue: Option<Res<ambition_platformer2d::dialog::DialogState>>,
    keys: Res<ButtonInput<KeyCode>>,
    players: Query<(&ae::BodyKinematics, Option<&CharacterForm>, Option<&BodyPoseClock>), With<PrimaryPlayer>>,
    window: Query<&Window, With<PrimaryWindow>>,
) {
    if !tools.room_editor_visible || editor.room.is_empty() { return; }
    if editor.notes.room != editor.room {
        editor.notes.room = editor.room.clone();
        editor.notes.rows.clear();
        request(&editor, None);
    }
    if editor.notes.draft.is_some() || !(editor.notes.picking || editor.notes.quick || keys.just_pressed(KeyCode::KeyN)) {
        return;
    }
    let player = players.single().ok().map(|(kin, form, pose)| json!({
        "position": kin.pos.to_array(), "velocity": kin.vel.to_array(),
        "character": form.map(|f| f.id().to_string()),
        "pose": pose.map(|p| &p.pose), "elapsed": pose.map(|p| p.elapsed_s),
    }));
    let weather = skies.as_ref().and_then(|skies| {
        let room = primary.room()?;
        let sky = skies.open.get(&room).or_else(|| skies.indoors.get(&room))?.sky;
        let preset = if sky.storm > 0.0 { "storm" } else if sky.rain >= 0.5 { "rain" }
            else if sky.rain > 0.0 { "drizzle" } else if sky.wet > 0.0 { "after" } else { "clear" };
        Some(json!({"preset": preset, "rain": sky.rain, "storm": sky.storm, "cloud": sky.cloud, "wet": sky.wet}))
    });
    #[cfg(not(feature = "dialogue"))]
    let line = serde_json::Value::Null;
    #[cfg(feature = "dialogue")]
    let line = dialogue.as_ref().filter(|d| d.active()).map(|d| json!({
        "node": d.dialogue_id(), "speaker": d.speaker_label(), "character": d.speaker_character_id(), "line": d.body()
    }));
    editor.notes.view = json!({
        "weather": weather, "dialogue": line,
        "flags": save.as_ref().map(|save| save.0.flags().iter().filter(|f| f.on).map(|f| &f.id).collect::<Vec<_>>()),
        "room": editor.room, "player": player, "commit": option_env!("AMBITION_BUILD_LABEL"),
        "quality": quality.map(|q| q.profile.label().to_ascii_lowercase()),
        "clock": clock.map(|c| json!({"day": c.day, "seconds": c.seconds, "hour": cycle.as_ref().map(|cycle| c.hour(cycle))})),
        "camera": {
            "zoom": settings.map(|s| format!("{:?}", s.video.camera_zoom).to_ascii_lowercase()),
            "resolution": window.single().ok().map(|w| format!("{}x{}", w.physical_width(), w.physical_height())),
        }
    });
}

pub(super) fn pause(
    mut editor: ResMut<RoomEditor>, tools: Option<Res<DeveloperTools>>,
    ownership: Option<Res<RollbackSessionOwnership>>, mut time: ResMut<Time<Virtual>>,
) {
    let notes = &mut editor.notes;
    let visible = tools.is_some_and(|tools| tools.room_editor_visible);
    let hold = visible && (notes.draft.is_some() || notes.picking || notes.quick)
        && !ownership.is_some_and(|mode| mode.has_remote_peers());
    if hold && !time.is_paused() {
        notes.paused_here = true;
        time.pause();
    } else if !hold && notes.paused_here {
        notes.paused_here = false;
        time.unpause();
    }
    if !visible {
        notes.room.clear();
        notes.quick = false;
        notes.picking = false;
        notes.start = None;
    }
}

fn request(editor: &RoomEditor, body: Option<Value>) {
    let room = editor.room.clone();
    let tx = editor.fetched_tx.clone();
    std::thread::spawn(move || {
        let writing = body.is_some();
        let result = send(&room, body);
        let _ = tx.send(Fetched::Notes(room, writing, result));
    });
}

fn send(room: &str, body: Option<Value>) -> Result<Value, String> {
    let data = body.map(|body| body.to_string());
    let (method, path) = if data.is_some() {
        ("POST", "/api/notes".to_string())
    } else {
        ("GET", format!("/api/notes?room={}", query_text(room)))
    };
    let reply = match http(method, &path, data.as_deref()) {
        Ok((true, json)) => json,
        Ok((false, json)) => return Err(describe(false, &json).text),
        Err(_) => {
            use std::process::{Command, Stdio};
            let mut command = Command::new("python3");
            command.arg("scripts/notes.py").stdout(Stdio::piped()).stderr(Stdio::piped());
            if data.is_some() { command.arg("save").stdin(Stdio::piped()); }
            else { command.args(["list", "--json", "--room", room]); }
            let mut child = command.spawn().map_err(|e| e.to_string())?;
            if let Some(mut input) = child.stdin.take() {
                input.write_all(data.as_deref().unwrap_or_default().as_bytes()).map_err(|e| e.to_string())?;
            }
            let output = child.wait_with_output().map_err(|e| e.to_string())?;
            if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).to_string()); }
            String::from_utf8_lossy(&output.stdout).into_owned()
        }
    };
    serde_json::from_str(&reply).map_err(|e| e.to_string())
}

pub(super) fn receive(editor: &mut RoomEditor, tools: &mut DeveloperTools, room: String, writing: bool, result: Result<Value, String>) {
    let notes = &mut editor.notes;
    if writing { notes.saving = false; }
    if room != editor.room && !writing { return; }
    let value = match result {
        Ok(value) => value,
        Err(message) => { notes.error = message; return; }
    };
    if !writing {
        notes.rows = value["notes"].as_array().cloned().unwrap_or_default();
        return;
    }
    let saved = &value["saved"];
    let Some(id) = saved["id"].as_str() else { notes.error = "No note id in the reply.".into(); return; };
    editor.status = format!("Saved docs/planning/notes/{id}.yaml");
    eprintln!("[room-editor] {}", editor.status);
    if !notes.images.is_empty() {
        keep_pictures(id, std::mem::take(&mut notes.images));
    }
    notes.rows.retain(|row| row["id"] != id);
    if saved["state"] == "open" && room == editor.room { notes.rows.push(saved.clone()); }
    finish(notes, tools);
}

pub(super) fn sent(editor: &mut RoomEditor, tools: &mut DeveloperTools, reply: &Reply) {
    let notes = &mut editor.notes;
    notes.saving = false;
    if reply.ok {
        finish(notes, tools);
        return;
    }
    let Some(mut data) = notes.draft.clone() else { return };
    notes.confirm_send = false;
    notes.text = format!("{}\nSend to Mara Town. {}", notes.text, reply.text).trim().into();
    data["text"] = json!(notes.text);
    data["tag"] = json!("mara_town");
    data["capture"] = json!(notes.images.len() == 2);
    notes.saving = true;
    request(editor, Some(data));
}

fn finish(notes: &mut Notes, tools: &mut DeveloperTools) {
    notes.images.clear();
    notes.shot = 0;
    notes.draft = None;
    notes.picking = false;
    notes.error.clear();
    notes.start = None;
    if notes.quick {
        notes.quick = false;
        tools.room_editor_visible = false;
    }
}

fn begin(notes: &mut Notes, note: Value) {
    notes.text = note["text"].as_str().unwrap_or_default().into();
    notes.tag = note["tag"].as_str().unwrap_or_default().into();
    notes.focus = true;
    notes.confirm_send = false;
    notes.reason.clear();
    notes.images.clear();
    notes.shot = if cfg!(all(feature = "visible", not(target_arch = "wasm32"))) && note["id"].is_null() { 1 } else { 0 };
    notes.draft = Some(note);
    notes.picking = false;
    notes.start = None;
    notes.error.clear();
}

fn pin(note: &Value) -> Option<Vec2> {
    let at = note["point"].as_array().or_else(|| note["rect"].as_array())?;
    Some(Vec2::new(at.first()?.as_f64()? as f32, at.get(1)?.as_f64()? as f32))
}

pub(super) fn point(editor: &mut RoomEditor, tools: &mut DeveloperTools, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, typing: bool) -> bool {
    if editor.notes.draft.is_some() { return true; }
    if editor.notes.picking && keys.just_pressed(KeyCode::Escape) {
        finish(&mut editor.notes, tools);
        return true;
    }
    let now = editor.notes.quick || (!typing && keys.just_pressed(KeyCode::KeyN));
    let at = editor.pointer.or_else(|| now.then_some(Vec2::ZERO));
    let Some(at) = at else {
        if mouse.just_released(MouseButton::Left) { editor.notes.start = None; }
        return editor.notes.picking;
    };
    if mouse.just_pressed(MouseButton::Left) && !now {
        if let Some(screen) = editor.screen {
            let room = editor.room_point(at);
            let near = editor.notes.rows.iter().find(|row| pin(row).is_some_and(|p| ((p-room)/screen.per_pixel).length() < 12.0)).cloned();
            if let Some(note) = near { begin(&mut editor.notes, note); return true; }
        }
        if editor.notes.picking { editor.notes.start = Some(at); }
    }
    if !now && (!editor.notes.picking || !mouse.just_released(MouseButton::Left) || editor.notes.start.is_none()) {
        return editor.notes.picking;
    }
    let start = editor.notes.start.take().unwrap_or(at);
    let mut note = editor.notes.view.clone();
    let area = Rect::from_corners(start, at);
    let mut things = vec![];
    if let Some(screen) = editor.screen {
        note["camera"]["center"] = json!(screen.centre.to_array());
        note["camera"]["scale"] = json!(screen.zoom);
        note["camera"]["size"] = json!(screen.size.to_array());
    }
    if area.width() > 2.0 && area.height() > 2.0 {
        let min = editor.room_point(Vec2::new(area.min.x, area.max.y));
        note["rect"] = json!([min.x, min.y, area.width(), area.height()]);
        things.extend(editor.objects.iter().filter(|o| !editor.hidden.contains(&o.band) && !o.rect.intersect(area).is_empty()));
    } else {
        note["point"] = json!(editor.room_point(at).to_array());
        if let Some(o) = editor.hovered.and_then(|i| editor.objects.get(i)) {
            editor.selected = Some((o.kind, o.id.clone()));
            editor.also.clear();
            things.push(o);
        }
    }
    note["things"] = Value::Array(things.into_iter().map(|o| json!({
        "kind": format!("{:?}", o.kind), "id": o.id, "name": o.label, "art": o.art,
        "depth": o.depth, "position": editor.room_point(o.rect.center()).to_array(),
    })).collect());
    begin(&mut editor.notes, note);
    true
}

pub(super) fn panel(editor: &mut RoomEditor, tools: &mut DeveloperTools, context: &egui::Context) -> bool {
    let notes = &mut editor.notes;
    if notes.shot != 0 { return true; }
    if let Some(screen) = editor.screen {
        let painter = context.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("room-note-pins")));
        let origin = context.content_rect().center();
        let size = context.content_rect().size();
        for (index, row) in notes.rows.iter().enumerate() {
            let Some(point) = pin(row) else { continue };
            let offset = (point - screen.centre) / screen.size;
            let at = origin + egui::vec2(offset.x * size.x, offset.y * size.y);
            painter.circle_filled(at, 11.0, egui::Color32::from_rgb(255, 197, 70));
            painter.text(at, egui::Align2::CENTER_CENTER, index + 1, egui::FontId::proportional(14.0), egui::Color32::BLACK);
        }
    }
    let Some(note) = notes.draft.as_ref() else { return false };
    let mut save = false;
    let mut cancel = false;
    let mut close = false;
    let mut send = None;
    egui::Window::new("Room note")
        .default_width(350.0)
        .order(egui::Order::Foreground)
        .show(context, |ui| {
            ui.strong(note["room"].as_str().unwrap_or_default());
            let things = note["things"].as_array();
            if let Some(rows) = things.filter(|rows| !rows.is_empty()) {
                egui::ScrollArea::vertical().max_height(90.0).show(ui, |ui| {
                    for thing in rows { ui.label(thing["name"].as_str().unwrap_or_default()); }
                });
            } else {
                ui.label("Room location");
            }
            if notes.focus {
                // The key that opens this field must stay out of the text.
                ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(t) if t.eq_ignore_ascii_case("n"))));
            }
            if !notes.saving {
                cancel = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
                save = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                if notes.text.is_empty() && notes.tag.is_empty() {
                    ui.input_mut(|i| i.events.retain(|event| {
                        if let egui::Event::Text(t) = event {
                            if let Ok(n @ 1..=8) = t.parse::<usize>() {
                                notes.tag = TAGS[n - 1].0.into();
                                return false;
                            }
                        }
                        true
                    }));
                }
            }
            ui.add_enabled_ui(!notes.saving, |ui| {
                let field = ui.add(egui::TextEdit::multiline(&mut notes.text)
                    .desired_rows(3).desired_width(f32::INFINITY).hint_text("What needs to change?"));
                if notes.focus { field.request_focus(); notes.focus = false; }
                ui.horizontal_wrapped(|ui| {
                    for (i, (tag, label)) in TAGS.into_iter().enumerate() {
                        let selected = notes.tag == tag;
                        if ui.selectable_label(selected, format!("{} {label}", i + 1)).clicked() {
                            notes.tag = if selected { String::new() } else { tag.into() };
                            field.request_focus();
                        }
                    }
                });
                ui.weak("Enter saves. Shift+Enter starts a line. Esc cancels.");
                if !notes.error.is_empty() { ui.colored_label(ui.visuals().error_fg_color, &notes.error); }
                ui.horizontal(|ui| {
                    save |= ui.add_enabled(!notes.text.trim().is_empty(), egui::Button::new("Save note")).clicked();
                    cancel |= ui.button("Cancel").clicked();
                });
                if notes.tag == "mara_town" && note["id"].is_null() && note["dialogue"].is_null()
                    && note["point"].is_array() && things.is_some_and(|v| v.len() == 1)
                    && matches!(note["things"][0]["kind"].as_str(), Some("Prop" | "Card" | "Placement"))
                {
                    if notes.confirm_send {
                        ui.label("Move it, or copy it?");
                        ui.horizontal(|ui| {
                            if ui.button("Move").clicked() || save { send = Some("move"); }
                            if ui.button("Copy").clicked() { send = Some("copy"); }
                            if ui.button("Back").clicked() { notes.confirm_send = false; }
                        });
                    } else if ui.button("Send to Mara Town").clicked() {
                        notes.confirm_send = true;
                    }
                }
                if note["id"].is_string() {
                    ui.collapsing("Close note", |ui| {
                        ui.label("Reason to decline");
                        ui.text_edit_singleline(&mut notes.reason);
                        close = ui.add_enabled(!notes.reason.trim().is_empty(), egui::Button::new("Decline")).clicked();
                    });
                }
            });
        });
    if cancel { finish(notes, tools); }
    else if let Some(mode) = send {
        let op = json!({"op":"send_to_mara", "mode":mode, "id":note["things"][0]["id"]});
        notes.saving = true;
        editor.send("apply", json!([op]));
    }
    else if close || (save && !notes.text.trim().is_empty()) {
        let mut data = note.clone();
        data["capture"] = json!(notes.images.len() == 2);
        data["text"] = json!(notes.text);
        data["tag"] = json!(notes.tag);
        if close {
            data["state"] = json!("declined");
            data["reason"] = json!(notes.reason);
        }
        notes.saving = true;
        request(editor, Some(data));
    }
    true
}

pub(super) fn button(editor: &mut RoomEditor, ui: &mut egui::Ui) {
    let notes = &mut editor.notes;
    if ui.selectable_label(notes.picking, "Note (N)").clicked() {
        notes.picking = !notes.picking;
        notes.start = None;
        editor.camera.on = false;
        editor.mode = Mode::Select;
    }
    if notes.picking { ui.label("Click a thing or drag over an area. Tab changes the target."); }
    if !notes.error.is_empty() { ui.colored_label(ui.visuals().error_fg_color, &notes.error); }
}


pub(super) fn capture(
    mut editor: ResMut<RoomEditor>, mut commands: Commands,
    actors: Query<(Entity, &ActorIdentity, &CharacterForm, &ae::BodyKinematics, Option<&InRoomInstance>)>,
    cards: Query<&SpatialSceneryCard>,
    sprites: Query<(&CharacterAnimator, Option<&Sprite>)>,
    primary: PrimaryLiveRoomSpec,
) {
    use bevy::render::view::window::screenshot::{Screenshot, ScreenshotCaptured};
    if editor.notes.shot == 1 {
        let RoomEditor { notes, objects, .. } = &mut *editor;
        if let Some(things) = notes.draft.as_mut().and_then(|n| n["things"].as_array_mut()) {
            for thing in things {
                let Some(object) = objects.iter().find(|o| thing["id"] == o.id && thing["kind"] == format!("{:?}", o.kind)) else { continue };
                let mut target = object.entity;
                if object.kind == Kind::Placement {
                    if let Some((entity, _, form, kin, _)) = actors.iter().find(|(_, id, _, _, room)| {
                        id.id == object.id && room.is_none_or(|r| Some(r.0) == primary.room())
                    }) {
                        target = Some(entity);
                        thing["art"] = json!(form.id().to_string());
                        thing["position"] = json!(kin.pos.to_array());
                    }
                }
                let Some(entity) = target else { continue };
                if let Ok(card) = cards.get(entity) {
                    thing["row"] = json!("idle");
                    thing["frame"] = json!(card.spec.frame);
                }
                if let Ok((anim, sprite)) = sprites.get(entity) {
                    thing["row"] = json!(anim.authored_row_name());
                    thing["frame"] = json!(anim.frame);
                    if let Some(path) = sprite.and_then(|s| s.image.path()) {
                        thing["image"] = json!(path.to_string());
                    }
                }
            }
        }
    }
    let notes = &mut editor.notes;
    match notes.shot {
        1 | 3 => {
            let (tx, rx) = channel();
            notes.images.push(Mutex::new(rx));
            commands.spawn(Screenshot::primary_window()).observe(move |shot: On<ScreenshotCaptured>| {
                let _ = tx.send(shot.image.clone());
            });
        }
        _ => {}
    }
}

pub(super) fn advance(mut editor: ResMut<RoomEditor>) {
    // Give the room drawing system one frame to submit the outline before capture.
    editor.notes.shot = match editor.notes.shot { 1 => 2, 2 => 3, _ => 0 };
}

fn keep_pictures(id: &str, images: Vec<Mutex<Receiver<Image>>>) {
    if !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') { return; }
    let id = id.to_owned();
    std::thread::spawn(move || {
        for (suffix, image) in ["view", "outline"].into_iter().zip(images) {
            let path = format!("untracked/notes/{id}-{suffix}.png");
            let write = || -> Result<(), String> {
                let image = image.into_inner().map_err(|e| e.to_string())?
                    .recv_timeout(Duration::from_secs(10)).map_err(|e| e.to_string())?;
                std::fs::create_dir_all("untracked/notes").map_err(|e| e.to_string())?;
                image.try_into_dynamic().map_err(|e| e.to_string())?.to_rgb8().save(&path).map_err(|e| e.to_string())
            };
            if let Err(error) = write() { eprintln!("[room-editor] {path}: {error}"); }
        }
    });
}

pub(super) fn bounds(editor: &RoomEditor) -> Option<Rect> {
    let note = editor.notes.draft.as_ref()?;
    let start = pin(note)?;
    let at = Vec2::new(start.x - editor.room_size.x * 0.5, editor.room_size.y * 0.5 - start.y);
    if let Some(area) = note["rect"].as_array() {
        let end = at + Vec2::new(area.get(2)?.as_f64()? as f32, - (area.get(3)?.as_f64()? as f32));
        return Some(Rect::from_corners(at, end));
    }
    let id = note["things"].get(0).and_then(|o| o["id"].as_str());
    Some(editor.objects.iter().find(|o| Some(o.id.as_str()) == id)
        .map_or(Rect::from_center_size(at, Vec2::splat(24.0)), |o| o.rect.inflate(2.0)))
}
