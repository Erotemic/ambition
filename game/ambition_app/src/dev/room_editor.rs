//! Edit the room on screen, in the game (Shift+F11).
//!
//! The game is the only picture of a room that is right: its art, parallax,
//! backdrop and draw order. So the editing happens here. Hover names what is
//! under the pointer (a scenery card, a prop, a door, a placement), a click
//! selects it, a drag moves it, Tab steps through what lies under the
//! pointer, and the panel lists every object with a filter and hides whole
//! depth bands.
//!
//! The game writes nothing itself. Each edit is one `dress` operation (the
//! one the Ambition Editor's dress page and agents send), posted to the
//! editor server (`AMBITION_EDITOR_ADDR`, default `127.0.0.1:8767`; started by
//! `python3 scripts/asset_inspector.py serve`), which writes it to the room's
//! owner (the world, the overrides its generator keeps, the Scene Composer
//! recipe of a card) and asks this game to reload. Without the server it runs
//! `scripts/regen/dress.sh`, slower. While a drag lasts the game shows the
//! object at its new place at once; the reload then shows what was written.
//!
//! Host developer state only: nothing here is rollback-registered, and the
//! room editor holds the player's input while it is open (`dev/mod.rs`).

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::time::Duration;

use ambition_platformer2d::dev_tools::dev_tools::DeveloperTools;
use ambition_platformer2d::platformer::developer_hotkeys::DeveloperAction;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
use ambition_platformer2d::render::rendering::retained_drawings::{DrawingScope, RetainedDrawings};
use ambition_platformer2d::render::rendering::spatial_scenery::{plane_z, SpatialSceneryCard};
use ambition_platformer2d::render::rendering::{PropVisual, ViewSights};
use ambition_platformer2d::world::rooms::{PrimaryLiveRoomSpec, SceneryPlane};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_inspector_egui::bevy_egui::{egui, EguiContext, EguiPrimaryContextPass, PrimaryEguiContext};


/// Depth bands a developer hides or shows as one, far to near.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Band {
    /// Sky, mountains and far hills: deeper than [`FAR`].
    Far,
    /// Cards behind the play plane.
    Behind,
    /// Props, doors and placements on the play plane.
    Play,
    /// Cards in front of the play plane, over the cast.
    Front,
}

const BANDS: [(Band, &str); 4] =
    [(Band::Far, "Far cards (sky, mountains)"), (Band::Behind, "Cards behind the play plane"), (Band::Play, "Props, doors, placements"), (Band::Front, "Cards in front")];
/// A card deeper than this is in the far band.
const FAR: f32 = -1000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Card,
    Prop,
    Door,
    Placement,
}

/// One object of the room as the game shows it now.
#[derive(Clone, Debug)]
struct Object {
    kind: Kind,
    /// What a `dress` operation names it by: a card's placement id, an
    /// entity's LDtk iid (or its `id` field).
    id: String,
    label: String,
    band: Band,
    /// Its place in the 2D view's draw order: larger is on top.
    rank: (f32, i32, usize),
    /// Render space, as drawn now.
    rect: Rect,
    /// Render units per room unit (a card's head-on scale).
    scale: f32,
    /// Opaque regions of a card (normalized, y down), when measured.
    cover: Vec<[f32; 4]>,
    flip: bool,
    entity: Option<Entity>,
}

impl Object {
    fn hit(&self, at: Vec2) -> bool {
        if !self.rect.contains(at) {
            return false;
        }
        if self.cover.is_empty() {
            return true;
        }
        let size = self.rect.size().max(Vec2::splat(1e-3));
        let mut u = (at.x - self.rect.min.x) / size.x;
        let v = (self.rect.max.y - at.y) / size.y;
        if self.flip {
            u = 1.0 - u;
        }
        self.cover.iter().any(|[x0, y0, x1, y1]| u >= *x0 && u <= *x1 && v >= *y0 && v <= *y1)
    }
}

struct Drag {
    id: String,
    kind: Kind,
    start: Vec2,
    /// The render-space offset so far.
    offset: Vec2,
    scale: f32,
    moved: bool,
    /// What to put back if the edit is refused.
    card_min: Option<Vec2>,
    entity_at: Option<(Entity, Vec3)>,
}

/// What the room editor shows and holds.
#[derive(Resource)]
pub(crate) struct RoomEditor {
    room: String,
    objects: Vec<Object>,
    hovered: Option<usize>,
    /// Which of the objects under the pointer Tab has reached.
    cycle: usize,
    selected: Option<(Kind, String)>,
    listed: Option<(Kind, String)>,
    drag: Option<Drag>,
    hidden: Vec<Band>,
    outline_all: bool,
    snap_props: bool,
    filter: String,
    status: String,
    busy: bool,
    pointer: Option<Vec2>,
    /// The pointer's place as the panel reports it.
    where_text: String,
    room_size: Vec2,
    replies: Sender<Reply>,
    inbox: Mutex<Receiver<Reply>>,
}

struct Reply {
    ok: bool,
    text: String,
}

impl Default for RoomEditor {
    fn default() -> Self {
        let (replies, inbox) = channel();
        Self {
            room: String::new(),
            objects: Vec::new(),
            hovered: None,
            cycle: 0,
            selected: None,
            listed: None,
            drag: None,
            hidden: Vec::new(),
            outline_all: false,
            snap_props: true,
            filter: String::new(),
            status: "Click to select; drag to move.".into(),
            busy: false,
            pointer: None,
            where_text: String::new(),
            room_size: Vec2::ZERO,
            replies,
            inbox: Mutex::new(inbox),
        }
    }
}

impl RoomEditor {
    fn find(&self, key: &(Kind, String)) -> Option<&Object> {
        self.objects.iter().find(|o| o.kind == key.0 && o.id == key.1)
    }

    /// Send `ops` to be written; the reply arrives in `inbox`.
    fn send(&mut self, action: &str, ops: serde_json::Value) {
        if self.busy {
            self.status = "Still saving the last edit.".into();
            return;
        }
        self.busy = true;
        self.status = if action == "undo" { "Undoing…".into() } else { "Saving…".into() };
        // `reload: false`: this game reloads itself when the reply comes
        // (`read_replies`), whatever request directory the server knows.
        let body = serde_json::json!({"action": action, "room": self.room, "ops": ops, "reload": false});
        let reply = self.replies.clone();
        std::thread::spawn(move || {
            let answer = post_dress(&body).unwrap_or_else(|unreachable| run_dress_script(&body, &unreachable));
            let _ = reply.send(answer);
        });
    }
}

pub(crate) fn install(app: &mut App) {
    app.init_resource::<RoomEditor>()
        .add_systems(Last, (open_at_start, report_open_and_close).chain())
        .add_systems(Update, (survey, point, show_bands, read_replies).chain().run_if(editor_open_or_closing))
        .add_systems(PostUpdate, draw.run_if(editor_open_or_closing))
        .add_systems(EguiPrimaryContextPass, panel.run_if(editor_open));
}

/// `AMBITION_ROOM_EDITOR=1` opens the editor as the game starts.
fn open_at_start(tools: Option<ResMut<DeveloperTools>>, mut done: Local<bool>) {
    if *done {
        return;
    }
    let Some(mut tools) = tools else { return };
    *done = true;
    if std::env::var_os("AMBITION_ROOM_EDITOR").is_some_and(|v| v != "0") {
        tools.room_editor_visible = true;
    }
}

fn report_open_and_close(tools: Option<Res<DeveloperTools>>, mut was: Local<bool>) {
    let open = tools.is_some_and(|tools| tools.room_editor_visible);
    if open != *was {
        eprintln!("[room-editor] {}", if open { "open (Shift+F11 closes)" } else { "closed" });
        *was = open;
    }
}

fn editor_open(tools: Option<Res<DeveloperTools>>) -> bool {
    tools.is_some_and(|tools| tools.room_editor_visible)
}

/// Open, or closed since the last frame (to put hidden cards back and clear
/// the outlines once).
fn editor_open_or_closing(tools: Option<Res<DeveloperTools>>, mut was: Local<bool>) -> bool {
    let open = tools.is_some_and(|tools| tools.room_editor_visible);
    let run = open || *was;
    *was = open;
    run
}

/// Read the room's objects as the game draws them now.
fn survey(
    mut editor: ResMut<RoomEditor>,
    tools: Res<DeveloperTools>,
    primary: PrimaryLiveRoomSpec,
    cards: Query<(Entity, &SpatialSceneryCard, &GlobalTransform, Option<&InRoomInstance>)>,
    props: Query<(Entity, &PropVisual, &GlobalTransform)>,
) {
    editor.objects.clear();
    if !tools.room_editor_visible {
        return;
    }
    let (Some(spec), Some(room)) = (primary.spec(), primary.room()) else { return };
    editor.room = spec.id.clone();
    editor.room_size = Vec2::new(spec.world.size.x, spec.world.size.y);
    let world = &spec.world;
    let to_render = |p: ae::Vec2| ae::config::world_size_to_bevy(world.size, p, 0.0).truncate();
    let room_rect = |min: ae::Vec2, max: ae::Vec2| Rect::from_corners(to_render(min), to_render(max));
    let order: std::collections::HashMap<&str, usize> =
        spec.scenery.iter().enumerate().map(|(index, card)| (card.id.as_str(), index)).collect();
    for (entity, card, at, stamp) in &cards {
        if stamp.is_some_and(|stamp| stamp.0 != room) || card.spec.plane != SceneryPlane::Xy {
            continue;
        }
        let center = at.translation();
        let scale = at.scale().x;
        if scale <= 0.0 {
            continue;
        }
        let half = Vec2::new(card.spec.size.x, card.spec.size.y) * scale * 0.5;
        let depth = card.spec.depth;
        editor.objects.push(Object {
            kind: Kind::Card,
            id: card.spec.id.clone(),
            label: format!("{} · {} · depth {}", card.spec.id, card.spec.kind, depth),
            band: if depth < FAR { Band::Far } else if depth < 0.0 { Band::Behind } else { Band::Front },
            rank: (plane_z(depth), card.spec.paint, order.get(card.spec.id.as_str()).copied().unwrap_or(0)),
            rect: Rect::from_center_half_size(center.truncate(), half),
            scale,
            cover: card.spec.cover.clone(),
            flip: card.spec.flip_x,
            entity: Some(entity),
        });
    }
    let prop_entities: std::collections::HashMap<&str, (Entity, f32)> =
        props.iter().map(|(entity, prop, at)| (prop.id.as_str(), (entity, at.translation().z))).collect();
    for (index, prop) in spec.props.iter().enumerate() {
        let half = ae::Vec2::new(prop.size.x, prop.size.y) * 0.5;
        let (entity, z) = prop_entities.get(prop.id.as_str()).map_or((None, 0.0), |(entity, z)| (Some(*entity), *z));
        let name = if prop.name.is_empty() || prop.name == prop.kind { prop.kind.clone() } else { format!("{} ({})", prop.name, prop.kind) };
        editor.objects.push(Object {
            kind: Kind::Prop,
            id: prop.id.clone(),
            label: format!("{name} · prop {}", prop.id),
            band: Band::Play,
            rank: (z, 0, index),
            rect: room_rect(prop.pos - half, prop.pos + half),
            scale: 1.0,
            cover: Vec::new(),
            flip: false,
            entity,
        });
    }
    for (index, door) in spec.loading_zones.iter().enumerate() {
        let name = if door.name.is_empty() { door.id.clone() } else { door.name.clone() };
        editor.objects.push(Object {
            kind: Kind::Door,
            id: door.id.clone(),
            label: format!("{name} · door {}", door.id),
            band: Band::Play,
            rank: (1.0, 0, index),
            rect: room_rect(door.aabb.min, door.aabb.max),
            scale: 1.0,
            cover: Vec::new(),
            flip: false,
            entity: None,
        });
    }
    for (index, placement) in spec.placements.iter().enumerate() {
        let schema = format!("{:?}", placement.schema);
        let what = schema.split('(').next().unwrap_or("Placement").to_lowercase();
        editor.objects.push(Object {
            kind: Kind::Placement,
            id: placement.id.as_str().to_owned(),
            label: format!("{} · {what} {}", if placement.name.is_empty() { placement.id.as_str() } else { placement.name.as_str() }, placement.id.as_str()),
            band: Band::Play,
            rank: (2.0, 0, index),
            rect: room_rect(placement.aabb.min, placement.aabb.max),
            scale: 1.0,
            cover: Vec::new(),
            flip: false,
            entity: None,
        });
    }
    // Top of the draw order first: the first hit under the pointer is what it shows.
    editor.objects.sort_by(|a, b| b.rank.partial_cmp(&a.rank).unwrap_or(std::cmp::Ordering::Equal));
}

/// Hover, select, drag, and the keys.
#[allow(clippy::too_many_arguments)]
fn point(
    mut editor: ResMut<RoomEditor>,
    tools: Res<DeveloperTools>,
    window: Query<&Window, With<PrimaryWindow>>,
    sights: Res<ViewSights>,
    cameras: Query<&Camera>,
    mut egui: Query<&mut EguiContext, With<PrimaryEguiContext>>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut cards: Query<&mut SpatialSceneryCard>,
    mut transforms: Query<&mut Transform>,

) {
    if !tools.room_editor_visible {
        return;
    }
    let (over_panel, typing) = egui.iter_mut().next().map_or((false, false), |mut context| {
        let context = context.get_mut();
        (context.is_pointer_over_egui() || context.egui_is_using_pointer(), context.egui_wants_keyboard_input())
    });
    let window = window.single().ok();
    let cursor = window.and_then(Window::cursor_position);
    // The primary view's sight (what the 2D view shows, in render units) over
    // its rectangle of the window: a gameplay camera draws to its own target,
    // so the window cursor is mapped through the sight, not the camera.
    let sight = sights.sight_for(None, None);
    let at = cursor.zip(window).zip(sight).map(|((cursor, window), sight)| {
        let frame = cameras
            .get(sight.view)
            .ok()
            .and_then(Camera::logical_viewport_rect)
            .filter(|rect| rect.width() > 1.0 && rect.height() > 1.0)
            .unwrap_or_else(|| Rect::new(0.0, 0.0, window.width(), window.height()));
        let t = (cursor - frame.min) / frame.size() - Vec2::splat(0.5);
        sight.center + Vec2::new(t.x * sight.size.x, -t.y * sight.size.y)
    });
    editor.pointer = if over_panel { None } else { at };

    editor.where_text = match (cursor, at) {
        (Some(_), Some(at)) => {
            let room = Vec2::new(at.x + editor.room_size.x * 0.5, editor.room_size.y * 0.5 - at.y);
            format!("Pointer at room ({:.0}, {:.0})", room.x, room.y)
        }
        (Some(cursor), None) => format!("Pointer at screen ({:.0}, {:.0}); no view to map it", cursor.x, cursor.y),
        _ => "Pointer outside the window".into(),
    };
    let editor = &mut *editor;

    // What is under the pointer, without the hidden bands: the smallest
    // first. A card's measured cover is coarse, so a wide foreground strip
    // or a hill would otherwise take every click over it; the pointer is
    // usually on the small thing it means, and Tab reaches the rest.
    let mut hits: Vec<usize> = match editor.pointer {
        Some(at) => (0..editor.objects.len())
            .filter(|&i| !editor.hidden.contains(&editor.objects[i].band) && editor.objects[i].hit(at))
            .collect(),
        None => Vec::new(),
    };
    let area = |i: &usize| editor.objects[*i].rect.size().x * editor.objects[*i].rect.size().y;
    hits.sort_by(|a, b| area(a).total_cmp(&area(b)));
    if !typing && keys.just_pressed(KeyCode::Tab) && !hits.is_empty() {
        editor.cycle += 1;
    }
    if hits.is_empty() {
        editor.cycle = 0;
    }
    editor.hovered = (!hits.is_empty()).then(|| hits[editor.cycle % hits.len()]);

    // Drag.
    if let Some(at) = editor.pointer {
        if mouse.just_pressed(MouseButton::Left) && editor.drag.is_none() {
            match editor.hovered.map(|i| editor.objects[i].clone()) {
                Some(object) => {
                    editor.selected = Some((object.kind, object.id.clone()));
                    let card_min = object.entity.filter(|_| object.kind == Kind::Card).and_then(|entity| cards.get(entity).ok()).map(|card| Vec2::new(card.spec.min.x, card.spec.min.y));
                    let entity_at = object.entity.filter(|_| object.kind == Kind::Prop).and_then(|entity| transforms.get(entity).ok().map(|t| (entity, t.translation)));
                    editor.drag = Some(Drag { id: object.id, kind: object.kind, start: at, offset: Vec2::ZERO, scale: object.scale, moved: false, card_min, entity_at });
                }
                None => editor.selected = None,
            }
        }
        if let Some(drag) = editor.drag.as_mut() {
            if mouse.pressed(MouseButton::Left) {
                drag.offset = at - drag.start;
                drag.moved |= drag.offset.length() > 2.0;
                if drag.moved {
                    preview_move(drag, &mut cards, &mut transforms, &editor.objects);
                }
            }
        }
    }
    if editor.drag.as_ref().is_some_and(|_| !mouse.pressed(MouseButton::Left)) {
        let drag = editor.drag.take().expect("checked above");
        if drag.moved {
            let room = drag.offset / drag.scale.max(1e-3);
            send_move(editor, &drag.id, drag.kind, room.x, -room.y);
        }
    }

    if typing {
        return;
    }
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    if ctrl && keys.just_pressed(KeyCode::KeyZ) {
        editor.send("undo", serde_json::json!([]));
        return;
    }
    let Some((kind, id)) = editor.selected.clone() else { return };
    if keys.just_pressed(KeyCode::Escape) {
        editor.selected = None;
        return;
    }
    if keys.just_pressed(KeyCode::Delete) {
        remove(editor, kind, &id);
        return;
    }
    let step = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) { 16.0 } else { 1.0 };
    let nudge = [(KeyCode::ArrowLeft, -step, 0.0), (KeyCode::ArrowRight, step, 0.0), (KeyCode::ArrowUp, 0.0, -step), (KeyCode::ArrowDown, 0.0, step)];
    for (key, dx, dy) in nudge {
        if keys.just_pressed(key) {
            send_move(editor, &id, kind, dx, dy);
            return;
        }
    }
    if kind == Kind::Card {
        for (key, dz) in [(KeyCode::PageUp, 50.0), (KeyCode::PageDown, -50.0)] {
            if keys.just_pressed(key) {
                let card = recipe_id(&id);
                editor.send("apply", serde_json::json!([{"op": "move_card", "id": card, "dz": dz}]));
                return;
            }
        }
    }
}

/// Show the dragged object at its new place before anything is written.
fn preview_move(drag: &Drag, cards: &mut Query<&mut SpatialSceneryCard>, transforms: &mut Query<&mut Transform>, objects: &[Object]) {
    let entity = objects.iter().find(|o| o.kind == drag.kind && o.id == drag.id).and_then(|o| o.entity);
    if let (Some(min), Some(entity)) = (drag.card_min, entity) {
        if let Ok(mut card) = cards.get_mut(entity) {
            let room = drag.offset / drag.scale.max(1e-3);
            card.spec.min = ae::Vec2::new(min.x + room.x, min.y - room.y);
        }
    }
    if let Some((entity, start)) = drag.entity_at {
        if let Ok(mut transform) = transforms.get_mut(entity) {
            transform.translation = start + drag.offset.extend(0.0);
        }
    }
}

/// A card's id in its recipe: a mirrored copy in the room carries `@n`.
fn recipe_id(id: &str) -> &str {
    id.split('@').next().unwrap_or(id)
}

fn send_move(editor: &mut RoomEditor, id: &str, kind: Kind, dx: f32, dy: f32) {
    let round = |v: f32| (v * 10.0).round() / 10.0;
    let op = match kind {
        Kind::Card => serde_json::json!({"op": "move_card", "id": recipe_id(id), "dx": round(dx), "dy": round(dy)}),
        _ => {
            let mut op = serde_json::json!({"op": "move_prop", "iid": id, "dx": dx.round(), "dy": dy.round()});
            if kind == Kind::Prop && editor.snap_props {
                op["snap_to_floor"] = true.into();
            }
            op
        }
    };
    editor.send("apply", serde_json::json!([op]));
}

fn remove(editor: &mut RoomEditor, kind: Kind, id: &str) {
    let op = match kind {
        Kind::Card => serde_json::json!({"op": "remove_card", "id": recipe_id(id)}),
        _ => serde_json::json!({"op": "remove_prop", "iid": id}),
    };
    editor.selected = None;
    editor.send("apply", serde_json::json!([op]));
}

/// Hide the cards of the hidden bands; show them all again on close.
fn show_bands(editor: Res<RoomEditor>, tools: Res<DeveloperTools>, mut cards: Query<(&SpatialSceneryCard, &mut Visibility)>) {
    for (card, mut visibility) in &mut cards {
        let depth = card.spec.depth;
        let band = if depth < FAR { Band::Far } else if depth < 0.0 { Band::Behind } else { Band::Front };
        let wanted = if tools.room_editor_visible && editor.hidden.contains(&band) { Visibility::Hidden } else { Visibility::Inherited };
        if *visibility != wanted && (wanted == Visibility::Hidden || *visibility == Visibility::Hidden) {
            *visibility = wanted;
        }
    }
}

fn read_replies(mut editor: ResMut<RoomEditor>, mut actions: MessageWriter<DeveloperAction>) {
    let replies: Vec<Reply> = editor.inbox.lock().map(|inbox| inbox.try_iter().collect()).unwrap_or_default();
    for reply in replies {
        editor.busy = false;
        if reply.ok {
            // Show what was written: the world reload the developer controls' Apply Reload does.
            actions.write(DeveloperAction::ApplyLdtkReload);
        }
        editor.status = if reply.ok { reply.text } else { format!("Not saved: {}", reply.text) };
    }
}

#[derive(Component, Default)]
struct RoomEditorDrawing;

fn draw(editor: Res<RoomEditor>, tools: Res<DeveloperTools>, primary: PrimaryLiveRoomSpec, mut drawings: RetainedDrawings<RoomEditorDrawing>) {
    let room = primary.room();
    if !tools.room_editor_visible || room.is_none() {
        drawings.finish();
        return;
    }
    let outline = |g: &mut bevy::gizmos::GizmoAsset, rect: Rect, color: Color| {
        let (a, b) = (rect.min, rect.max);
        g.line_2d(a, Vec2::new(b.x, a.y), color);
        g.line_2d(Vec2::new(b.x, a.y), b, color);
        g.line_2d(b, Vec2::new(a.x, b.y), color);
        g.line_2d(Vec2::new(a.x, b.y), a, color);
    };
    let key = |o: &Object| (o.kind, o.id.clone());
    drawings.draw(DrawingScope::Room(room.expect("checked above")), |g| {
        if editor.outline_all {
            for object in editor.objects.iter().filter(|o| !editor.hidden.contains(&o.band)) {
                let color = if object.kind == Kind::Card { Color::srgba(1.0, 0.6, 0.2, 0.35) } else { Color::srgba(0.5, 1.0, 0.55, 0.5) };
                outline(g, object.rect, color);
            }
        }
        if let Some(object) = editor.listed.as_ref().and_then(|k| editor.find(k)) {
            outline(g, object.rect, Color::srgb(0.3, 0.9, 1.0));
        }
        if let Some(object) = editor.hovered.and_then(|i| editor.objects.get(i)) {
            outline(g, object.rect, Color::srgb(1.0, 0.86, 0.3));
        }
        if let Some(object) = editor.selected.as_ref().and_then(|k| editor.find(k)) {
            let mut rect = object.rect;
            // A card's place follows its edited spec; the others are surveyed
            // from the room's spec, so their drag is added here.
            if let Some(drag) = editor.drag.as_ref().filter(|d| d.moved && d.kind != Kind::Card && (d.kind, d.id.clone()) == key(object)) {
                rect = Rect::from_center_size(rect.center() + drag.offset, rect.size());
            }
            outline(g, rect.inflate(2.0), Color::srgb(1.0, 0.3, 0.45));
        }
    });
    drawings.finish();
}

fn panel(mut contexts: Query<&mut EguiContext, With<PrimaryEguiContext>>, mut editor: ResMut<RoomEditor>) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let context = context.get_mut();
    let editor = &mut *editor;
    // The name of what is under the pointer, beside it.
    if let (Some(object), Some(pos)) = (editor.hovered.and_then(|i| editor.objects.get(i)), context.pointer_latest_pos()) {
        let under = editor.pointer.map_or(0, |at| editor.objects.iter().filter(|o| !editor.hidden.contains(&o.band) && o.hit(at)).count());
        egui::Area::new(egui::Id::new("room_editor_hover"))
            .fixed_pos(pos + egui::vec2(16.0, 16.0))
            .order(egui::Order::Tooltip)
            .interactable(false)
            .show(context, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(&object.label);
                    if under > 1 {
                        ui.weak(format!("{under} objects here: Tab for the next"));
                    }
                });
            });
    }
    let screen = context.content_rect();
    egui::Window::new(format!("Room editor · {}", editor.room))
        .default_pos(egui::pos2(screen.left() + 12.0, screen.top() + 60.0))
        .default_width(330.0)
        .order(egui::Order::Foreground)
        .show(context, |ui| {
            ui.weak("Click selects · drag moves · Tab: the next object under the pointer · arrows nudge (Shift ×16) · PgUp/PgDn nearer/deeper · Delete removes · Ctrl+Z undoes · F5 shows the whole room · Shift+F11 closes");
            ui.label(egui::RichText::new(&editor.status).strong());
            ui.weak(&editor.where_text);
            ui.separator();
            match editor.selected.clone().and_then(|key| editor.find(&key).cloned()) {
                Some(object) => {
                    ui.label(egui::RichText::new(&object.label).strong());
                    if object.kind == Kind::Card {
                        ui.weak("A card belongs to its room's Scene Composer recipe: an edit re-dresses every room the recipe dresses, and moves the cards attached to it.");
                    }
                    ui.horizontal(|ui| {
                        if object.kind == Kind::Card {
                            if ui.button("Nearer").clicked() {
                                editor.send("apply", serde_json::json!([{"op": "move_card", "id": recipe_id(&object.id), "dz": 50}]));
                            }
                            if ui.button("Deeper").clicked() {
                                editor.send("apply", serde_json::json!([{"op": "move_card", "id": recipe_id(&object.id), "dz": -50}]));
                            }
                        }
                        if ui.button("Remove").clicked() {
                            remove(editor, object.kind, &object.id);
                        }
                        if ui.button("Deselect").clicked() {
                            editor.selected = None;
                        }
                    });
                }
                None => {
                    ui.weak("Nothing selected.");
                }
            }
            ui.horizontal(|ui| {
                if ui.button("Undo last edit").clicked() {
                    editor.send("undo", serde_json::json!([]));
                }
                ui.checkbox(&mut editor.snap_props, "Props rest on the floor");
            });
            ui.separator();
            for (band, name) in BANDS {
                let mut shown = !editor.hidden.contains(&band);
                if ui.checkbox(&mut shown, name).changed() {
                    editor.hidden.retain(|b| *b != band);
                    if !shown {
                        editor.hidden.push(band);
                    }
                }
            }
            ui.checkbox(&mut editor.outline_all, "Outline everything");
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Find");
                ui.text_edit_singleline(&mut editor.filter);
            });
            let filter = editor.filter.to_lowercase();
            let mut listed = None;
            let mut chosen = None;
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for object in editor.objects.iter().filter(|o| filter.is_empty() || o.label.to_lowercase().contains(&filter)) {
                    let selected = editor.selected.as_ref().is_some_and(|(k, id)| *k == object.kind && *id == object.id);
                    let hidden = editor.hidden.contains(&object.band);
                    let text = if hidden { egui::RichText::new(&object.label).weak() } else { egui::RichText::new(&object.label) };
                    let row = ui.selectable_label(selected, text);
                    if row.hovered() {
                        listed = Some((object.kind, object.id.clone()));
                    }
                    if row.clicked() {
                        chosen = Some((object.kind, object.id.clone()));
                    }
                }
            });
            editor.listed = listed;
            if chosen.is_some() {
                editor.selected = chosen;
            }
            ui.weak(format!("{} objects, top of the draw order first", editor.objects.len()));
        });
}

/// Post one dress request to the editor server. `Err` when it is not there.
fn post_dress(body: &serde_json::Value) -> Result<Reply, String> {
    let addr = std::env::var("AMBITION_EDITOR_ADDR").unwrap_or_else(|_| "127.0.0.1:8767".into());
    let socket = addr.to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("no address")?;
    let mut stream = TcpStream::connect_timeout(&socket, Duration::from_millis(400)).map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));
    let text = body.to_string();
    write!(stream, "POST /api/dress HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len())
        .map_err(|e| e.to_string())?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).map_err(|e| e.to_string())?;
    let (head, json) = answer.split_once("\r\n\r\n").unwrap_or((answer.as_str(), ""));
    let ok = head.split_whitespace().nth(1) == Some("200");
    Ok(describe(ok, json))
}

/// The answer of a dress request, in a line.
fn describe(ok: bool, json: &str) -> Reply {
    let value: serde_json::Value = serde_json::from_str(json).unwrap_or(serde_json::Value::Null);
    if !ok {
        return Reply { ok, text: value["error"].as_str().unwrap_or(json).to_owned() };
    }
    if let Some(message) = value["message"].as_str() {
        return Reply { ok, text: message.to_owned() };
    }
    let edits: Vec<&str> = value["edits"].as_array().map(|e| e.iter().filter_map(|l| l.as_str()).collect()).unwrap_or_default();
    let seconds = value["seconds"].as_f64().map(|s| format!(" in {s:.2} s")).unwrap_or_default();
    Reply { ok, text: format!("Saved{seconds}: {}", edits.join("; ")) }
}

/// Without the editor server: the same operation through `scripts/regen/dress.sh`.
fn run_dress_script(body: &serde_json::Value, why: &str) -> Reply {
    let action = body["action"].as_str().unwrap_or("apply");
    let room = body["room"].as_str().unwrap_or("");
    let mut command = std::process::Command::new("bash");
    command.args(["scripts/regen/dress.sh", action, "--room", room]);
    if action == "apply" {
        command.args(["--ops", &body["ops"].to_string(), "--format", "json"]);
    }
    let output = match command.output() {
        Ok(output) => output,
        Err(error) => return Reply { ok: false, text: format!("no editor server ({why}) and dress.sh would not run: {error}") },
    };
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Reply { ok: false, text: err.lines().last().unwrap_or("dress.sh failed").to_owned() };
    }
    let mut reply = describe(true, &String::from_utf8_lossy(&output.stdout));
    reply.text = format!("{} (through dress.sh: start the editor server for faster saves)", reply.text);
    reply
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(cover: Vec<[f32; 4]>, flip: bool) -> Object {
        Object {
            kind: Kind::Card,
            id: "tree-1@2".into(),
            label: String::new(),
            band: Band::Behind,
            rank: (0.0, 0, 0),
            rect: Rect::new(0.0, 0.0, 100.0, 100.0),
            scale: 0.5,
            cover,
            flip,
            entity: None,
        }
    }

    #[test]
    fn a_card_is_hit_only_where_its_art_covers() {
        // The left half's top quarter (v down) is opaque.
        let object = card(vec![[0.0, 0.0, 0.5, 0.25]], false);
        assert!(object.hit(Vec2::new(10.0, 90.0)));
        assert!(!object.hit(Vec2::new(10.0, 10.0)), "the bottom is transparent");
        assert!(!object.hit(Vec2::new(90.0, 90.0)), "the right is transparent");
        let mirrored = card(vec![[0.0, 0.0, 0.5, 0.25]], true);
        assert!(mirrored.hit(Vec2::new(90.0, 90.0)), "mirrored, the opaque part is on the right");
        assert!(card(Vec::new(), false).hit(Vec2::new(50.0, 50.0)), "unmeasured: the whole card");
    }

    #[test]
    fn a_mirrored_copy_is_edited_in_its_recipe() {
        assert_eq!(recipe_id("tree-1@2"), "tree-1");
        assert_eq!(recipe_id("tree-1"), "tree-1");
    }

    #[test]
    fn a_reply_reads_as_one_line() {
        let saved = describe(true, r#"{"seconds": 0.12, "edits": ["moved pot", "rested it on the floor"]}"#);
        assert!(saved.ok && saved.text == "Saved in 0.12 s: moved pot; rested it on the floor", "{}", saved.text);
        let refused = describe(false, r#"{"error": "no such card"}"#);
        assert!(!refused.ok && refused.text == "no such card");
    }
}
