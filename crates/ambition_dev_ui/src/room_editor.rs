//! Edit the room on screen, in the game (F11).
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
use ambition_platformer2d::render::rendering::view_lens::{ViewLens, ViewLenses};
use ambition_platformer2d::render::rendering::PropVisual;
use ambition_platformer2d::sim_view::camera_snapshot::ResolvedCameraSnapshot;
use ambition_platformer2d::sim_view::local_view::PartyLeaderFocus;
use ambition_platformer2d::world::rooms::{PrimaryLiveRoomSpec, SceneryPlane};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_inspector_egui::bevy_egui::{egui, EguiContext, EguiPrimaryContextPass, PrimaryEguiContext};

mod conditions;
mod camera;
mod connections;
mod draft;
mod followed;
mod notes;
mod rooms;
mod layers;
mod source;
mod stills;
mod tuning;
mod content;
mod lighting;
mod sound;
mod review;
mod words;
mod poses;
mod preview;
pub(crate) mod playtest;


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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Kind {
    Source,
    Card,
    Prop,
    Door,
    Placement,
    /// Painted cells that the author took in a box.
    Ground,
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
    /// Where a resident is now, when the game moved them from `rect`.
    live: Option<Rect>,
    flip: bool,
    entity: Option<Entity>,
    /// The middle of a card in the room, where the file has it. `rect` is where
    /// the view shows it.
    at: Vec2,
    /// A card's art (its prop sheet kind) and depth, for a copy of it.
    art: String,
    depth: f32,
}

impl Object {
    /// Whether Find shows it. `filter` is in lower case.
    fn is_called(&self, filter: &str) -> bool {
        filter.is_empty() || self.label.to_lowercase().contains(filter) || self.id.to_lowercase().contains(filter)
    }

    fn hit(&self, at: Vec2) -> bool {
        if self.live.is_some_and(|live| live.contains(at)) { return true; }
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

/// A drag of all that is selected. The draft shows it ([`draft`]).
struct Drag {
    start: Vec2,
    /// Render units per room unit of what the pointer holds.
    scale: f32,
    /// The draft before the drag.
    from: draft::Changes,
    keys: Vec<draft::Key>,
    moved: bool,
    /// The grid that the move keeps to, when it takes painted ground along.
    /// `None` until the ground is read: the object then goes to the pointer.
    step: Option<Option<f32>>,
}

/// What the room editor shows and holds.
#[derive(Resource)]
pub(crate) struct RoomEditor {
    notes: notes::Notes,
    /// The room of the map that is edited.
    room: String,
    /// The room that the player is in: `room`, or an address that a source
    /// makes from it (`hotel/guest/3`).
    address: String,
    /// The room at `address` is the only copy of `room`.
    sole: bool,
    objects: Vec<Object>,
    hovered: Option<usize>,
    /// Which of the objects under the pointer Tab has reached.
    cycle: usize,
    selected: Option<(Kind, String)>,
    /// The rest of the selection. The panel shows the fields of `selected`.
    also: Vec<draft::Key>,
    /// A corner of the box that a Shift drag selects with.
    /// Where the box of a Shift+drag began.
    boxed: Option<Vec2>,
    /// The last box, until the selection changes another way.
    last_box: Option<Rect>,
    draft: draft::Draft,
    connections: connections::Connections,
    poses: poses::Poses,
    tuning: tuning::Tuning,
    listed: Option<(Kind, String)>,
    drag: Option<Drag>,
    point_drag: Option<source::PointDrag>,
    /// The radius field whose ring is dragged.
    ring: Option<&'static str>,
    hidden: Vec<Band>,
    outline_all: bool,
    snap_props: bool,
    /// A prop takes the painted ground inside it along ([`RoomEditor::ground`]).
    carry_ground: bool,
    filter: String,
    status: String,
    proposal: Option<review::Proposal>,
    pending: Option<serde_json::Value>,
    failed: Option<serde_json::Value>,
    /// What is not saved in the other rooms.
    shelf: std::collections::BTreeMap<String, Unsaved>,
    round: rooms::Round,
    pointer: Option<Vec2>,
    /// The pointer's place as the panel reports it.
    where_text: String,
    room_size: Vec2,
    replies: Sender<Reply>,
    inbox: Mutex<Receiver<Reply>>,
    mode: Mode,
    add_kind: AddKind,
    /// The name a new mark takes.
    mark_name: String,
    add_filter: String,
    /// The size of what the next click adds, when the server has told it.
    add_size: Option<Vec2>,
    /// A new card's depth: negative is behind the play plane.
    card_depth: f32,
    cue: String,
    listen: bool,
    motes: f32,
    haze: Option<f32>,
    sky: Option<ambition_platformer2d::time::weather::Sky>,
    content: Option<content::Document>,
    /// The conversation that is read in the game's box, and the node that it asked for.
    preview: preview::Preview,
    reading: Option<String>,
    content_key: String,
    content_serial: u64,
    group: source::Group,
    focus: source::Focus,
    instances: Vec<source::Instance>,
    resize: Option<(String, [i64; 2])>,
    layers: layers::Layers,
    paint_value: i64,
    paint_start: Option<Vec2>,
    /// A right drag in progress: the part of the screen where the cursor was,
    /// and the room point the camera looked at then.
    pan: Option<(Vec2, Vec2)>,
    /// A place in the room that the panel asks the camera to show.
    look: Option<Vec2>,
    /// What the screen shows now.
    screen: Option<Screen>,
    /// The camera that shows it, turned or not.
    lens: Option<ViewLens>,
    /// The zones that frame the room, when the Camera switch is on.
    camera: camera::CameraEdit,
    palette: Option<serde_json::Value>,
    palette_room: String,
    fields: Option<FieldsView>,
    conditions: conditions::Conditions,
    /// The room's own fields (music, darkness, backdrop, ...), as text, and
    /// a new field's name and value.
    room_rows: Vec<(String, serde_json::Value, String)>,
    new_room_field: (String, String),
    /// The selection whose fields were asked for (asked once).
    fields_asked: Option<(Kind, String)>,
    selection_revision: u64,
    /// A save was refused, and the map is read again.
    reread: bool,
    /// The visual quality of this game draws no placed light.
    lights_hidden: bool,
    fetched_tx: Sender<Fetched>,
    fetched_rx: Mutex<Receiver<Fetched>>,
}

/// The edits of a room that the author left before a save. They wait for a
/// return to the room.
struct Unsaved {
    /// What saves them.
    request: serde_json::Value,
    draft: draft::Draft,
    fields: Option<FieldsView>,
    fields_asked: Option<(Kind, String)>,
    room_rows: Vec<(String, serde_json::Value, String)>,
    new_room_field: (String, String),
    resize: Option<(String, [i64; 2])>,
    haze: Option<f32>,
    content: Option<content::Document>,
    camera: camera::CameraEdit,
    selected: Option<draft::Key>,
    also: Vec<draft::Key>,
}

/// The part of the room on the screen, in room units.
#[derive(Clone, Copy, Debug)]
struct Screen {
    centre: Vec2,
    size: Vec2,
    /// What the screen shows over the view of zoom 1 ([`screen_zoom`]).
    zoom: f32,
    /// Room units per pixel of the window.
    per_pixel: Vec2,
}

struct Reply {
    ok: bool,
    text: String,
}

/// What the editor asked the server for, and got.
enum Fetched {
    Notes(String, bool, Result<serde_json::Value, String>),
    /// The kinds, characters and cell values a room can be given.
    Palette(String, serde_json::Value),
    Cells(String, serde_json::Value),
    Content(u64, serde_json::Value),
    /// The size of a new thing: its name, and the answer.
    Size(AddKind, String, serde_json::Value),
    /// One entity's fields, for the selection named.
    Entity(u64, (Kind, String), serde_json::Value),
    /// The flags that the content names.
    Flags(serde_json::Value),
    Failed(String),
}

/// What a click in the room does.
#[derive(Clone, Debug, PartialEq)]
enum Mode {
    Ledge,
    Select,
    /// Put a new prop, character or card where the pointer is.
    Place { add: AddKind, what: String },
    /// Drag a rectangle on the selected grid.
    Paint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AddKind {
    Sound,
    Source,
    Prop,
    Character,
    Card,
    /// A named place on the floor (`DebugLabel`): where a routine sends a
    /// resident (`"@name"` in `npc_lives.ron`).
    Mark,
}

/// The selected entity's own fields, as text a developer edits.
struct FieldsView {
    inbound: Vec<String>,
    /// The places in scripts and data that name its id.
    mentions: Vec<String>,
    key: (Kind, String),
    iid: String,
    kind: String,
    /// Name, the value as the world holds it, and its text in the panel.
    rows: Vec<(String, serde_json::Value, String)>,
}

impl FieldsView {
    /// The text of a field, as the panel has it.
    fn text(&self, name: &str) -> &str {
        self.rows.iter().find(|(key, ..)| key == name).map_or("", |(.., text)| text.as_str())
    }
}

impl Default for RoomEditor {
    fn default() -> Self {
        let (replies, inbox) = channel();
        let (fetched_tx, fetched_rx) = channel();
        Self {
            room: String::new(),
            address: String::new(),
            sole: true,
            objects: Vec::new(),
            hovered: None,
            cycle: 0,
            selected: None,
            also: Vec::new(),
            boxed: None,
            last_box: None,
            draft: Default::default(),
            listed: None,
            drag: None,
            point_drag: None,
            ring: None,
            hidden: Vec::new(),
            outline_all: false,
            snap_props: true,
            carry_ground: true,
            filter: String::new(),
            status: "Click to select, Shift for more. Drag to move.".into(),
            proposal: None,
            pending: None,
            failed: None,
            connections: Default::default(),
            poses: Default::default(),
            tuning: Default::default(),
            shelf: Default::default(),
            round: Default::default(),
            pointer: None,
            where_text: String::new(),
            room_size: Vec2::ZERO,
            replies,
            inbox: Mutex::new(inbox),
            mode: Mode::Select,
            add_kind: AddKind::Prop,
            mark_name: String::new(),
            add_filter: String::new(),
            add_size: None,
            card_depth: -60.0,
            cue: String::new(),
            listen: false,
            sky: None,
            motes: 1., haze: None,
            content: None,
            content_key: String::new(),
            preview: Default::default(),
            reading: None,
            content_serial: 0,
            group: Default::default(),
            focus: Default::default(),
            instances: Vec::new(),
            resize: None,
            layers: Default::default(),
            paint_value: 1,
            paint_start: None,
            pan: None,
            look: None,
            screen: None,
            lens: None,
            camera: Default::default(),
            palette: None,
            palette_room: String::new(),
            conditions: Default::default(),
            fields: None,
            room_rows: Vec::new(),
            new_room_field: (String::new(), String::new()),
            fields_asked: None,
            selection_revision: 0,
            reread: false,
            lights_hidden: false,
            notes: notes::Notes::default(),
            fetched_tx,
            fetched_rx: Mutex::new(fetched_rx),
        }
    }
}

impl RoomEditor {
    /// Ask the editor server for `path` (a GET); the answer arrives in `fetched_rx`.
    fn fetch(&self, path: String, wrap: impl FnOnce(serde_json::Value) -> Fetched + Send + 'static) {
        let reply = self.fetched_tx.clone();
        std::thread::spawn(move || {
            let answer = match http("GET", &path, None) {
                Ok((true, json)) => serde_json::from_str(&json).map(wrap).unwrap_or_else(|e| Fetched::Failed(e.to_string())),
                Ok((false, json)) => Fetched::Failed(describe(false, &json).text),
                Err(error) => Fetched::Failed(format!("the editor server is not there ({error}): python3 scripts/asset_inspector.py serve")),
            };
            let _ = reply.send(answer);
        });
    }

    /// The room point (pixels, y down, from the room's top-left) of a render point.
    fn room_point(&self, at: Vec2) -> Vec2 {
        Vec2::new(at.x + self.room_size.x * 0.5, self.room_size.y * 0.5 - at.y)
    }

    fn find(&self, key: &(Kind, String)) -> Option<&Object> {
        self.objects.iter().find(|o| o.kind == key.0 && o.id == key.1)
    }

    /// The painted ground that a move of this prop, or piece of ground, takes along.
    fn ground(&self, id: &str) -> Vec<layers::Stroke> {
        if let Some(piece) = self.draft.piece(id) {
            let (a, b) = (self.room_point(piece.rect.min), self.room_point(piece.rect.max));
            return self.layers.region(a.min(b), a.max(b));
        }
        let Some(prop) = self.objects.iter().find(|o| o.kind == Kind::Prop && o.id == id).filter(|_| self.carry_ground) else {
            return Vec::new();
        };
        let (a, b) = (self.room_point(prop.rect.min), self.room_point(prop.rect.max));
        self.layers.ground_of(a.min(b), a.max(b))
    }

    /// Every edit that is not saved: the draft, and the fields.
    fn changed(&self) -> Vec<serde_json::Value> {
        let mut ops = self.draft_ops();
        ops.extend(self.changed_fields());
        ops
    }

    fn changed_fields(&self) -> Vec<serde_json::Value> {
        let changed = |rows: &[(String, serde_json::Value, String)]| {
            rows.iter().filter(|(_, old, text)| field_text(old) != *text)
                .map(|(name, old, text)| (name.clone(), field_value(old, text)))
                .collect::<serde_json::Map<_, _>>()
        };
        let mut ops = Vec::new();
        if let Some(view) = &self.fields {
            let fields = changed(&view.rows);
            // The draft has the fields of a new thing ([`RoomEditor::keep_new_fields`]).
            if !fields.is_empty() && !self.draft.is_new(&view.key) {
                ops.push(serde_json::json!({"op": "set_prop", "iid": view.iid, "fields": fields}));
            }
        }
        let mut fields = changed(&self.room_rows);
        let (name, value) = &self.new_room_field;
        if !name.trim().is_empty() {
            fields.insert(name.trim().to_owned(), field_value(&serde_json::Value::Null, value));
        }
        if !fields.is_empty() {
            ops.push(serde_json::json!({"op": "set_room", "fields": fields}));
        }
        if let Some((id, size)) = &self.resize {
            ops.push(serde_json::json!({"op":"move_prop", "iid":id, "size":size}));
        }
        if let Some(haze)=self.haze {ops.push(serde_json::json!({"op":"backdrop","haze_scale":haze}));}
        ops.extend(self.content.as_ref().and_then(content::Document::op));
        ops.extend(self.camera.ops());
        ops
    }

    /// Follow the player to another room. What is not saved waits in the shelf.
    fn enter(&mut self, room: &str) {
        // A question about the room that was left is asked again by its next save.
        (self.proposal, self.failed) = (None, None);
        self.end_drag();
        let on = self.camera.on;
        if self.dirty() {
            self.draft.before_button = false;
            let request = self.request();
            let left = Unsaved {
                request,
                draft: std::mem::take(&mut self.draft), fields: self.fields.take(), fields_asked: self.fields_asked.take(),
                room_rows: std::mem::take(&mut self.room_rows), new_room_field: std::mem::take(&mut self.new_room_field),
                resize: self.resize.take(), haze: self.haze.take(), content: self.content.take(),
                camera: std::mem::take(&mut self.camera), selected: self.selected.take(), also: std::mem::take(&mut self.also),
            };
            self.shelf.insert(std::mem::take(&mut self.room), left);
        }
        self.refresh();
        self.mode = Mode::Select;
        self.select(None);
        self.camera = Default::default();
        self.room = room.to_owned();
        self.status = "Click to select, Shift for more. Drag to move.".into();
        if let Some(back) = self.shelf.remove(room) {
            (self.draft, self.fields, self.fields_asked) = (back.draft, back.fields, back.fields_asked);
            (self.room_rows, self.new_room_field, self.resize) = (back.room_rows, back.new_room_field, back.resize);
            (self.haze, self.content, self.camera) = (back.haze, back.content, back.camera);
            (self.selected, self.also) = (back.selected, back.also);
            self.status = "Your edits of this room are still here, not saved.".into();
        }
        self.camera.on = on;
    }

    /// The id that the map has for an entity of the live room. A room that is
    /// made from a template has its address before each (`<address>#<id>`).
    fn authored_id<'a>(&self, id: &'a str) -> &'a str {
        id.strip_prefix(self.address.as_str()).and_then(|rest| rest.strip_prefix('#')).unwrap_or(id)
    }

    /// Show the fields of the new thing that is selected. No file has them, so
    /// they come from the draft.
    fn read_new_fields(&mut self) {
        let key = self.selected.clone().filter(|_| self.also.is_empty()).filter(|key| self.draft.is_new(key));
        let Some((key, (kind, fields))) = key.and_then(|key| Some((key.clone(), self.draft.new_fields(&key)?))) else {
            if self.fields.as_ref().is_some_and(|view| self.draft.is_new(&view.key)) { self.fields = None; }
            return;
        };
        if self.fields.as_ref().is_some_and(|view| view.key == key) { return; }
        let defaults = self.palette.as_ref().and_then(|p| p["definitions"][&kind]["fields"].as_object()).into_iter().flatten()
            .filter(|(name, _)| !fields.contains_key(*name)).map(|(name, def)| (name.clone(), def["default"].clone()));
        let mut rows: Vec<_> = defaults.chain(fields.clone()).map(|(name, value)| { let text = field_text(&value); (name, value, text) }).collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        self.fields = Some(FieldsView { inbound: Vec::new(), mentions: Vec::new(), iid: key.1.clone(), key, kind, rows });
    }

    /// What the author typed for a new thing goes in the draft.
    fn keep_new_fields(&mut self) {
        let Some(view) = self.fields.as_mut().filter(|view| self.draft.is_new(&view.key)) else { return };
        for (name, was, text) in &mut view.rows {
            if field_text(was) != *text {
                *was = field_value(was, text);
                self.draft.set_new_field(&view.key, name, was.clone());
            }
        }
    }

    /// The id that the live room has for an entity of the map.
    fn live_id(&self, id: &str) -> String {
        if self.address == self.room { id.to_owned() } else { format!("{}#{id}", self.address) }
    }

    fn end_drag(&mut self) {
        if let Some(drag) = self.drag.take() { self.draft.step(drag.from); }
    }

    /// Whether the editor has work in a game that plays on without its panel.
    fn at_work(&self) -> bool {
        self.pending.is_some() || self.draft.is_shown() || !self.shelf.is_empty()
    }

    fn dirty(&self) -> bool {
        !self.draft.is_empty() || self.locked()
    }

    /// An edit of the fields, or one that waits for an answer: the author ends
    /// it before the next. A draft goes on.
    fn locked(&self) -> bool {
        self.proposal.is_some() || self.failed.is_some() || !self.new_room_field.1.is_empty() || !self.changed_fields().is_empty()
    }

    fn save(&mut self) {
        if self.pending.is_some() { return; }
        if let Some(body) = self.failed.take() {
            self.submit(body);
        } else if self.new_room_field.0.trim().is_empty() && !self.new_room_field.1.is_empty() {
            self.status = "Name the new room field before saving.".into();
        } else {
            let ops = self.changed();
            if !ops.is_empty() {
                self.propose(serde_json::json!({"action":"apply", "room":self.room, "ops":ops, "reload":false}));
            }
        }
    }

    fn refresh(&mut self) {
        // A read that started before Save or Discard cannot replace the next draft.
        let (tx, rx) = channel();
        self.fetched_tx = tx;
        self.fetched_rx = Mutex::new(rx);
        self.content = None;
        self.draft.discard();
        self.drag = None;
        self.point_drag = None;
        self.boxed = None;
        self.last_box = None;
        self.group = default();
        self.haze = None;
        self.instances.clear();
        self.resize = None;
        self.layers.clear();
        self.paint_start = None;
        // The brush stays in the hand from one stroke to the next.
        if self.mode != Mode::Paint {
            self.mode = Mode::Select;
        }
        self.palette = None;
        self.fields = None;
        self.fields_asked = None;
        self.new_room_field = Default::default();
        self.room_rows.clear();
        self.palette_room.clear();
        self.camera.discard();
        self.failed = None;
    }

    /// An edit of a card, by its id in the recipe and its middle in the room:
    /// the levels of one room can each have a card of that id.
    fn card_op(&self, op: &str, id: &str, mut edit: serde_json::Value) -> serde_json::Value {
        edit["op"] = op.into();
        edit["id"] = if op=="move_local_card" { id.split("@#").next().unwrap_or(id) } else { recipe_id(id) }.into();
        if let Some(object) = self.objects.iter().find(|object| object.kind == Kind::Card && object.id == id) {
            edit["at"] = serde_json::json!([object.at.x.round(), object.at.y.round()]);
        }
        edit
    }

    fn send(&mut self, action: &str, ops: serde_json::Value) {
        if self.pending.is_some() || self.locked() || (action == "undo" && !self.draft.is_empty()) {
            self.status = if self.locked() { "Finish the current edit first." } else { "Save or discard what you moved first." }.into();
            return;
        }
        // `beside`: the draft is not in it, and goes on after the save.
        self.propose(serde_json::json!({"action":action, "room":self.room, "ops":ops, "reload":false, "beside":!self.draft.is_empty()}));
    }

    fn submit(&mut self, mut body: serde_json::Value) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        // The server can outlive a game, and keeps the last answers by this name.
        body["request"] = format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)).into();
        if body["action"] != "review" && body["base"].is_null() && body["source"].is_null() && body["room"] == self.room {
            if let Some(p) = &self.palette { body["source"] = p["revision"].clone(); }
        }
        self.pending = Some(body.clone());
        self.status = if body["action"] == "review" { "Preparing preview…".into() } else if body["action"] == "undo" { "Undoing…".into() } else { "Saving…".into() };
        let reply = self.replies.clone();
        std::thread::spawn(move || {
            let answer = post_dress(&body).unwrap_or_else(|unreachable| run_dress_script(&body, &unreachable));
            let _ = reply.send(answer);
        });
    }
}

pub(crate) fn install(app: &mut App) {
    let placements = draft::show_placements;
    #[cfg(feature = "card_view")]
    let placements = placements.in_set(ambition_platformer2d::render::rendering::card_view::PicturesPlaced);
    app.init_resource::<RoomEditor>()
        .init_resource::<playtest::Playtest>()
        .init_resource::<followed::Followed>()
        .add_systems(Last, followed::observe.run_if(followed::active))
        .add_systems(Last,playtest::update.run_if(playtest::active))
        .init_resource::<ambition_platformer2d::render::rendering::lamps::RoomVisualPreview>()
        .init_resource::<ambition_platformer2d::render::rendering::audio_listeners::SoundPreview>()
        .add_systems(PreUpdate, notes::open.after(bevy::input::InputSystems))
        .add_systems(Last, (open_at_start, report_open_and_close, notes::pause, poses::pause, notes::advance).chain())
        .add_systems(Update, (survey, draft::place, notes::observe, point, draft::show, stills::show_bodies, stills::show_ground, words::show, preview::show, notes::capture, camera::resolve, show_bands, read_replies, lighting::preview, sound::preview).chain().run_if(editor_open_or_closing))
        .add_systems(PostUpdate, draw.run_if(editor_open_or_closing))
        .add_systems(Update, placements)
        .add_systems(Update, poses::hold.before(ambition_platformer2d::render::rendering::CharacterAnimation).run_if(editor_open_or_closing))
        .add_systems(Update, tuning::compare.after(survey).run_if(editor_open))
        .add_systems(Update, connections::observe.after(survey).before(point).run_if(editor_open))
        .add_systems(PostUpdate, draft::show_names.before(bevy::transform::TransformSystems::Propagate))
        .add_systems(Update, conditions::answer.run_if(editor_open))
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

fn report_open_and_close(mut editor: ResMut<RoomEditor>, tools: Option<ResMut<DeveloperTools>>, mut was: Local<bool>) {
    let Some(mut tools) = tools else { return };
    if editor.notes.draft.is_some() { tools.room_editor_visible = true; }
    let open = tools.room_editor_visible;
    if open && !*was && !editor.dirty() && editor.pending.is_none() { editor.refresh(); }
    if !open && *was {
        // The draft stays in the room, to be played. The camera follows the player again.
        editor.end_drag();
        (editor.draft.before, editor.draft.before_button) = (false, false);
        tools.camera_look_at = None;
        editor.listen = false;
        editor.sky = None;
        editor.motes = 1.;
    }
    if open != *was {
        eprintln!("[room-editor] {}", if open { "open (F11 closes)" } else { "closed" });
        *was = open;
    }
}

fn editor_open(tools: Option<Res<DeveloperTools>>) -> bool {
    tools.is_some_and(|tools| tools.room_editor_visible)
}

/// Open, or closed since the last frame (to put hidden cards back and clear
/// the outlines once), or closed with a draft that the room shows.
fn editor_open_or_closing(tools: Option<Res<DeveloperTools>>, editor: Res<RoomEditor>, mut was: Local<bool>) -> bool {
    let open = tools.is_some_and(|tools| tools.room_editor_visible) || editor.at_work();
    let run = open || *was;
    *was = open;
    run
}

/// Read the room's objects as the game draws them now.
fn survey(
    mut editor: ResMut<RoomEditor>,
    tools: Res<DeveloperTools>,
    primary: PrimaryLiveRoomSpec,
    rooms: Option<ambition_platformer2d::platformer::lifecycle::SessionWorldRef<ambition_platformer2d::world::rooms::RoomSet>>,
    cards: Query<(Entity, &SpatialSceneryCard, Option<&InRoomInstance>), Without<ambition_platformer2d::render::rendering::per_view::ViewCopy>>,
    lenses: ViewLenses,
    props: Query<(Entity, &PropVisual, &GlobalTransform)>,
    pictures: Res<ambition_platformer2d::sprite_sheet::SpriteContent>,
    bodies: Option<Res<ambition_platformer2d::sim_view::FeatureViewIndex>>,
) {
    let (Some(spec), Some(room)) = (primary.spec(), primary.room()) else { return };
    if editor.address != spec.id {
        // A save that is on its way is of the room that was left.
        if editor.pending.is_some() { return; }
        let authored = rooms.as_ref().map_or_else(|| spec.id.as_str().into(), |rooms| rooms.authored_room(&spec.id));
        editor.enter(&authored);
        editor.address.clone_from(&spec.id);
        editor.sole = rooms.as_ref().is_none_or(|rooms| rooms.is_sole_copy(&spec.id));
        editor.listen = false;
        editor.sky = None;
        editor.motes = 1.;
    }
    let pictures = ambition_platformer2d::sprite_sheet::baked_sheet_rons::current(&pictures);
    editor.objects.clear();
    editor.room_size = Vec2::new(spec.world.size.x, spec.world.size.y);
    // A closed editor shows its draft on all that the room has.
    let open = tools.room_editor_visible;
    if open && !matches!(editor.focus, source::Focus::Scene | source::Focus::Platforms) && !editor.camera.on {
        editor.sources();
        return;
    }
    let world = &spec.world;
    let to_render = |p: ae::Vec2| ae::config::world_size_to_bevy(world.size, p, 0.0).truncate();
    let room_rect = |min: ae::Vec2, max: ae::Vec2| Rect::from_corners(to_render(min), to_render(max));
    let order: std::collections::HashMap<&str, usize> =
        spec.scenery.iter().enumerate().map(|(index, card)| (card.id.as_str(), index)).collect();
    let lens = lenses.lens();
    for (entity, card, stamp) in &cards {
        if stamp.is_some_and(|stamp| stamp.0 != room) || card.spec.plane != SceneryPlane::Xy {
            continue;
        }
        let Some((rect, scale)) = lens.and_then(|lens| card.seen_in(&lens)) else { continue };
        let depth = card.spec.depth;
        editor.objects.push(Object {
            kind: Kind::Card,
            id: card.spec.id.clone(),
            label: format!("{} · {} · depth {}", card.spec.id, card.spec.kind, depth),
            band: if depth < FAR { Band::Far } else if depth < 0.0 { Band::Behind } else { Band::Front },
            rank: (plane_z(depth), card.spec.paint, order.get(card.spec.id.as_str()).copied().unwrap_or(0)),
            rect,
            at: Vec2::new(card.spec.min.x + card.spec.size.x * 0.5, card.spec.min.y + card.spec.size.y * 0.5),
            scale,
            cover: pictures.scenery_shapes().get(&card.spec.kind, card.spec.frame).map_or_else(Vec::new, |shape| shape.cover.clone()),
            live: None,
            flip: card.spec.flip_x,
            entity: Some(entity),
            art: card.spec.kind.clone(),
            depth,
        });
    }
    name_each_card(&mut editor.objects);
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
            live: None,
            flip: false,
            entity,
            at: Vec2::ZERO,
            art: prop.kind.clone(),
            depth: 0.0,
        });
    }
    if open && editor.focus == source::Focus::Platforms && !editor.camera.on {
        editor.sources();
        return;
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
            live: None,
            flip: false,
            entity: None,
            at: Vec2::ZERO,
            // A side exit moves with its pair in the room it leads to.
            art: if door.activation == ambition_platformer2d::world::rooms::LoadingZoneActivation::EdgeExit {
                EDGE_EXIT.to_owned()
            } else {
                String::new()
            },
            depth: 0.0,
        });
    }
    for (index, placement) in spec.placements.iter().enumerate() {
        let id = editor.authored_id(placement.id.as_str()).to_owned();
        let schema = format!("{:?}", placement.schema);
        let what = schema.split('(').next().unwrap_or("Placement").to_lowercase();
        editor.objects.push(Object {
            kind: Kind::Placement,
            label: format!("{} · {what} {id}", if placement.name.is_empty() { id.as_str() } else { placement.name.as_str() }),
            id,
            band: Band::Play,
            rank: (2.0, 0, index),
            rect: room_rect(placement.aabb.min, placement.aabb.max),
            scale: 1.0,
            cover: Vec::new(),
            live: bodies.as_ref().and_then(|bodies| bodies.get_in(placement.id.as_str(), Some(room)))
                .filter(|body| body.visible && body.kind == ambition_platformer2d::platformer::feature_kind::FeatureVisualKind::Actor)
                .map(|body| room_rect(body.pos - body.size * 0.5, body.pos + body.size * 0.5)),
            flip: false,
            entity: None,
            at: Vec2::ZERO,
            art: String::new(),
            depth: 0.0,
        });
    }
    editor.scene_sources();
    editor.free_words();
    // Top of the draw order first: the first hit under the pointer is what it shows.
    editor.objects.sort_by(|a, b| b.rank.partial_cmp(&a.rank).unwrap_or(std::cmp::Ordering::Equal));
}

/// An address for the panel: a room number of the hotel can have hundreds of digits.
fn short(address: &str) -> String {
    if address.chars().count() <= 32 { return address.to_owned(); }
    format!("{}…", address.chars().take(31).collect::<String>())
}

/// The zoom that the screen has now: that of a pan, else that of the game's view (`live`).
impl RoomEditor {
    /// The middle of what is selected, in the room.
    fn selection_middle(&self) -> Option<Vec2> {
        let boxes = self.chosen().iter().filter_map(|key| self.find(key)).map(|object| object.rect).reduce(|a, b| a.union(b))?;
        Some(self.room_point(boxes.center()))
    }

    /// Whether the author sees the selection, beside the panel.
    fn in_view(&self) -> bool {
        self.selection_middle().zip(self.screen.as_ref()).is_none_or(|(at, screen)| {
            let off = (at - screen.centre) / screen.size;
            (-0.22..=0.45).contains(&off.x) && off.y.abs() <= 0.42
        })
    }

    fn look_at_selection(&self, tools: &mut DeveloperTools) {
        if let Some(at) = self.selection_middle() { self.look_at(at, tools); }
    }

    /// Show a place of the room in the middle of what the panel leaves free.
    fn look_at(&self, at: Vec2, tools: &mut DeveloperTools) {
        if tools.camera_look_at.is_none() { tools.camera_look_scale = 1.0; }
        let aside = self.screen.map_or(0.0, |screen| screen.size.x * 0.12);
        tools.camera_look_at = Some(ae::Vec2::new(at.x - aside, at.y));
    }
}

fn screen_zoom(tools: &DeveloperTools, live: Option<f32>) -> f32 {
    if tools.camera_look_at.is_some() { tools.camera_look_scale } else { live.unwrap_or(1.0) }
}

/// Hover, select, drag, and the keys.
#[allow(clippy::too_many_arguments)]
fn point(
    mut editor: ResMut<RoomEditor>,
    mut tools: ResMut<DeveloperTools>,
    scroll: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    window: Query<&Window, With<PrimaryWindow>>,
    lenses: ViewLenses,
    cameras: Query<&Camera>,
    mut egui: Query<&mut EguiContext, With<PrimaryEguiContext>>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    views: Query<&ResolvedCameraSnapshot, With<PartyLeaderFocus>>,
    cards: Query<&SpatialSceneryCard>,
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
    // A gameplay camera draws to its own target, so the cursor goes through
    // the lens as a part of the view's rectangle of the window.
    let sight = lenses.sight();
    editor.lens = lenses.lens();
    let frame = window.zip(sight).map(|(window, sight)| {
        cameras.get(sight.view).ok().and_then(Camera::logical_viewport_rect)
            .filter(|rect| rect.width() > 1.0 && rect.height() > 1.0)
            .unwrap_or_else(|| Rect::new(0.0, 0.0, window.width(), window.height()))
    });
    let part = cursor.zip(frame).map(|(cursor, frame)| (cursor - frame.min) / frame.size());
    let at = part.zip(editor.lens).and_then(|(part, lens)| lens.point(part, 0.0));
    editor.pointer = if over_panel { None } else { at };

    // Look around without moving the player: a right drag pans what the
    // camera looks at, the wheel zooms, Home follows the player again.
    let units = part.and(frame).zip(sight).map(|(frame, sight)| (sight.size / frame.size(), editor.room_point(sight.center)));
    if let (Some(part), Some((_, centre))) = (part, units) {
        if mouse.just_pressed(MouseButton::Right) && !over_panel {
            if tools.camera_look_at.is_none() {
                tools.camera_look_scale = 1.0;
            }
            editor.pan = Some((part, tools.camera_look_at.map_or(centre, |at| Vec2::new(at.x, at.y))));
        }
        if let (Some((start, from)), true) = (editor.pan, mouse.pressed(MouseButton::Right)) {
            // What was under the cursor stays there, however the view is turned.
            if let Some((a, b)) = editor.lens.and_then(|lens| lens.point(start, 0.0).zip(lens.point(part, 0.0))) {
                let moved = (b - a) * Vec2::new(1.0, -1.0);
                tools.camera_look_at = Some(ae::Vec2::new(from.x - moved.x, from.y - moved.y));
            }
        }
        // With the middle button down, the wheel is the orbit's.
        if !over_panel && scroll.delta.y != 0.0 && !mouse.pressed(MouseButton::Middle) {
            if tools.camera_look_at.is_none() {
                tools.camera_look_scale = 1.0;
                tools.camera_look_at = Some(ae::Vec2::new(centre.x, centre.y));
            }
            let factor = if scroll.delta.y > 0.0 { 0.9 } else { 1.0 / 0.9 };
            tools.camera_look_scale = (tools.camera_look_scale * factor).clamp(0.25, 8.0);
        }
    }
    editor.screen = units.zip(sight).map(|((per_pixel, centre), sight)| Screen {
        // Where the camera is, not where it was sent.
        centre,
        size: sight.size,
        zoom: screen_zoom(&tools, views.iter().find_map(|view| view.frame()).map(|frame| frame.snapshot.zoom_multiplier)),
        per_pixel,
    });
    if !mouse.pressed(MouseButton::Right) {
        editor.pan = None;
    }
    if let Some(at) = editor.look.take() { editor.look_at(at, &mut tools); }
    if !typing && keys.just_pressed(KeyCode::Home) {
        tools.camera_look_at = None;
    }

    if !typing && keys.just_pressed(KeyCode::KeyF) && !keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]) {
        editor.look_at_selection(&mut tools);
    }

    editor.where_text = match (cursor, at) {
        (Some(_), Some(at)) => {
            let room = Vec2::new(at.x + editor.room_size.x * 0.5, editor.room_size.y * 0.5 - at.y);
            format!("Pointer at room ({:.0}, {:.0})", room.x, room.y)
        }
        (Some(cursor), None) => format!("Pointer at screen ({:.0}, {:.0}); no view to map it", cursor.x, cursor.y),
        _ => "Pointer outside the window".into(),
    };
    editor.draft.before = !editor.draft.is_empty() && (editor.draft.before_button || (!typing && keys.pressed(KeyCode::KeyB)));
    // The place of a mob and the reach of a light are edits of the fields, which the next line holds other tools for.
    if editor.pending.is_none() && editor.proposal.is_none() && editor.mode == Mode::Select && editor.drag.is_none()
        && !editor.camera.on && (content::point(&mut editor, &mouse) || lighting::point(&mut editor, &mouse))
    {
        editor.hovered = None;
        return;
    }
    // An author looks around to judge a review, but edits wait for its answer.
    if editor.pending.is_some() || editor.draft.before || (editor.locked() && !editor.camera.on) {
        editor.hovered = None;
        return;
    }
    let editor = &mut *editor;
    if editor.camera.on && !editor.notes.quick {
        camera::point(editor, &mut tools, &mouse, &keys, typing);
        return;
    }

    // What is under the pointer, without the hidden bands: the smallest
    // first. A card's measured cover is coarse, so a wide foreground strip
    // or a hill would otherwise take every click over it; the pointer is
    // usually on the small thing it means, and Tab reaches the rest.
    let mut hits: Vec<usize> = match editor.pointer {
        Some(at) => (0..editor.objects.len())
            .filter(|&i| {
                let object = &editor.objects[i];
                !editor.hidden.contains(&object.band) && object.hit(at) && !editor.draft.gone(object.kind, &object.id)
            })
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

    if notes::point(editor, &mut tools, &keys, &mouse, typing) { return; }

    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let alone = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if editor.mode == Mode::Select && editor.drag.is_none() && editor.boxed.is_none() && ((ctrl && editor.reshape(&mouse, alone)) || editor.drag_point(&mouse, alt, alone)) {
        editor.hovered = None;
        return;
    }

    // Steps go back and forward with each tool in the hand.
    if !typing && editor.drag.is_none() && editor.paint_start.is_none() {
        if ctrl && (keys.just_pressed(KeyCode::KeyY) || (shift && keys.just_pressed(KeyCode::KeyZ))) {
            editor.draft.redo();
            editor.tell_draft();
            return;
        }
        if ctrl && keys.just_pressed(KeyCode::KeyZ) {
            // First what is not saved, then the last save.
            if editor.draft.can_undo() {
                editor.draft.undo();
                editor.tell_draft();
            } else if editor.draft.can_redo() {
                // One press too many must not take back a save.
                editor.status = "All steps are taken back. \"Undo last edit\" takes back the last save.".into();
            } else {
                editor.send("undo", serde_json::json!([]));
            }
            return;
        }
    }

    // A click that adds, or a drag that paints, instead of one that selects.
    if !typing && keys.just_pressed(KeyCode::Escape) && editor.mode != Mode::Select {
        editor.mode = Mode::Select;
        editor.paint_start = None;
        editor.status = "Cancelled.".into();
        return;
    }
    if editor.mode != Mode::Select {
        editor.hovered = None;
    }
    match editor.mode.clone() {
        Mode::Select => {}
        Mode::Ledge => {
            if mouse.just_pressed(MouseButton::Left) { editor.paint_start = editor.pointer; }
            if mouse.just_released(MouseButton::Left) {
                if let Some([x,y,w,h]) = editor.pointer.and_then(|end| editor.ledge(end)) {
                    editor.mode = Mode::Select;
                    let op = serde_json::json!({"op":"add_prop","entity":{"type":"OneWayPlatform","px":[x,y],"size":[w,h]}});
                    let size = Vec2::new(w as f32, h as f32);
                    editor.make(Kind::Source, "OneWayPlatform", op, Vec2::new(x as f32 + size.x * 0.5, y as f32 + size.y), size, 0.0, [0.0; 4]);
                }
                editor.paint_start = None;
            }
            return;
        }
        Mode::Place { add, what } => {
            if let (Some(at), true) = (editor.pointer, mouse.just_pressed(MouseButton::Left)) {
                let foot = editor.room_point(at).round();
                let size = editor.add_size;
                if matches!(add, AddKind::Prop | AddKind::Character | AddKind::Card) && size.is_none() {
                    editor.status = format!("Still reading the size of {what}.");
                    return;
                }
                let size = size.unwrap_or_default();
                let haze = if add == AddKind::Card { haze_at(&cards, editor.card_depth) } else { [0.0; 4] };
                let op = match add {
                    AddKind::Sound => {
                        let mut op = source::place(editor, "SoundSource", foot);
                        op["entity"]["fields"]["cue"] = what.as_str().into();
                        op
                    }
                    AddKind::Source => source::place(editor, &what, foot),
                    AddKind::Prop => serde_json::json!({"op": "add_prop", "entity": {"type": "Prop", "foot": [foot.x, foot.y],
                        "fields": {"kind": what, "name": what}}}),
                    AddKind::Character => {
                        let name = editor.palette.as_ref().and_then(|p| p["characters"].as_array())
                            .and_then(|all| all.iter().find(|c| c["id"].as_str() == Some(what.as_str())))
                            .and_then(|c| c["name"].as_str()).unwrap_or(what.as_str()).to_owned();
                        serde_json::json!({"op": "add_prop", "entity": {"type": "NpcSpawn", "foot": [foot.x, foot.y],
                            "fields": {"character_id": what, "prompt": format!("Talk to {name}")}}})
                    }
                    AddKind::Mark => serde_json::json!({"op": "add_prop", "entity": {"type": "DebugLabel", "foot": [foot.x, foot.y],
                        "size": [1, 1], "fields": {"name": what, "text": ""}}}),
                    AddKind::Card => {
                        // The point of its plane that the view shows under the pointer.
                        let foot = editor.lens.and_then(|lens| lens.at_depth(at, editor.card_depth))
                            .map_or(foot, |at| editor.room_point(at).round());
                        // The fields of the file, for the haze that the draft shows.
                        let ink = haze[..3].iter().map(|part| format!("{:02x}", (part * 255.0).round() as u8)).collect::<String>();
                        let fields = if haze[3] > 0.0 { serde_json::json!({"haze": haze[3], "haze_color": format!("#{ink}")}) } else { serde_json::json!({}) };
                        serde_json::json!({"op": "add_card", "local": true, "target": what, "size": [size.x, size.y],
                            "room_px": [foot.x, foot.y], "z": editor.card_depth, "fields": fields})
                    }
                };
                let kind = match add {
                    AddKind::Prop => Kind::Prop,
                    AddKind::Character => Kind::Placement,
                    AddKind::Card => Kind::Card,
                    AddKind::Sound | AddKind::Source | AddKind::Mark => {
                        // One at a time: its fields say what it does.
                        editor.mode = Mode::Select;
                        let entity = op["entity"]["type"].as_str().unwrap_or_default().to_owned();
                        let size = op["entity"]["size"].as_array().map(|size| Vec2::new(size[0].as_f64().unwrap_or(1.0) as f32, size[1].as_f64().unwrap_or(1.0) as f32)).unwrap_or(Vec2::ONE);
                        // A mark is a point: its box is there to be clicked.
                        let (at, size) = if add == AddKind::Mark { (foot, Vec2::splat(16.0)) } else { (foot + Vec2::Y * size.y * 0.5, size) };
                        editor.make(Kind::Source, &entity, op, at, size, 0.0, [0.0; 4]);
                        return;
                    }
                };
                // The brush of things stays in the hand: a meadow takes many flowers.
                let (foot, depth) = match op["room_px"].as_array() {
                    Some(at) => (Vec2::new(at[0].as_f64().unwrap_or_default() as f32, at[1].as_f64().unwrap_or_default() as f32), editor.card_depth),
                    None => (foot, 0.0),
                };
                editor.make(kind, &what, op, foot, size, depth, haze);
            }
            return;
        }
        Mode::Paint => {
            if let (Some(at), true) = (editor.pointer, mouse.just_pressed(MouseButton::Left)) {
                editor.paint_start = Some(at);
            }
            if mouse.just_released(MouseButton::Left) {
                if let (Some(start), Some(end)) = (editor.paint_start.take(), editor.pointer) {
                    editor.paint(start, end);
                }
            }
            return;
        }
    }

    // Shift selects more: a click takes one object in or out, a drag takes
    // what is inside the box.
    if let Some(at) = editor.pointer.filter(|_| shift && mouse.just_pressed(MouseButton::Left)) {
        editor.boxed = Some(at);
        return;
    }
    if let Some(start) = editor.boxed {
        if !mouse.pressed(MouseButton::Left) {
            editor.boxed = None;
            let area = Rect::from_corners(start, editor.pointer.unwrap_or(start));
            if area.size().max_element() > 4.0 {
                editor.last_box = (!alt).then_some(area);
                editor.select_box(area, alt);
            } else if let Some(i) = editor.hovered {
                editor.toggle((editor.objects[i].kind, editor.objects[i].id.clone()));
            }
        }
        return;
    }

    // Drag. A press on something that is selected holds all of the selection.
    if let Some(at) = editor.pointer {
        if mouse.just_pressed(MouseButton::Left) && editor.drag.is_none() {
            editor.last_box = None;
            // Something selected under the pointer comes before what is over it.
            let held = hits.iter().copied().find(|&i| editor.is_chosen(&editor.objects[i]) && (!editor.also.is_empty() || Some(i) == editor.hovered));
            match held.or(editor.hovered) {
                Some(i) => {
                    let object = &editor.objects[i];
                    let (key, scale) = ((object.kind, object.id.clone()), object.scale.max(1e-3));
                    if held.is_none() { editor.select(Some(key.clone())); }
                    if !editor.draftable(&key) { return; }
                    let keys = editor.moving();
                    editor.drag = Some(Drag { start: at, scale, from: editor.draft.now(), keys, moved: false, step: None });
                }
                None => editor.select(None),
            }
        }
        if let Some(mut drag) = editor.drag.take() {
            if mouse.pressed(MouseButton::Left) && !editor.waits(&drag.keys) {
                let step = *drag.step.get_or_insert_with(|| editor.step_of(&drag.keys));
                drag.moved |= (at - drag.start).length() > 2.0;
                if drag.moved {
                    let mut by = (at - drag.start) / drag.scale * Vec2::new(1.0, -1.0);
                    if let Some(step) = step {
                        by = (by / step).round() * step;
                    }
                    editor.shift(&drag.keys, &drag.from, by.round().extend(0.0));
                }
            }
            editor.drag = Some(drag);
        }
    }
    if !mouse.pressed(MouseButton::Left) {
        if let Some(drag) = editor.drag.take().filter(|drag| drag.moved) {
            editor.draft.step(drag.from);
            editor.tell_draft();
        }
    }

    if typing {
        return;
    }
    if editor.selected.is_none() { return; }
    if keys.just_pressed(KeyCode::Escape) {
        editor.select(None);
        return;
    }
    if keys.just_pressed(KeyCode::Delete) {
        editor.drop_or_restore();
        return;
    }
    if ctrl && keys.just_pressed(KeyCode::KeyD) {
        editor.copy();
        return;
    }
    let keys_moved = editor.moving();
    let step = editor.step_of(&keys_moved).unwrap_or(if shift { 16.0 } else { 1.0 });
    let nudge = [
        (KeyCode::ArrowLeft, Vec3::new(-step, 0.0, 0.0)), (KeyCode::ArrowRight, Vec3::new(step, 0.0, 0.0)),
        (KeyCode::ArrowUp, Vec3::new(0.0, -step, 0.0)), (KeyCode::ArrowDown, Vec3::new(0.0, step, 0.0)),
        (KeyCode::PageUp, Vec3::new(0.0, 0.0, 50.0)), (KeyCode::PageDown, Vec3::new(0.0, 0.0, -50.0)),
    ];
    if let Some((_, delta)) = nudge.into_iter().find(|(key, _)| keys.just_pressed(*key)) {
        editor.nudge(delta);
    }
}

/// The haze of the upright card that is nearest to `depth`.
fn haze_at(cards: &Query<&SpatialSceneryCard>, depth: f32) -> [f32; 4] {
    cards.iter().map(|card| &card.spec).filter(|spec| spec.plane == SceneryPlane::Xy)
        .min_by(|a, b| (a.depth - depth).abs().total_cmp(&(b.depth - depth).abs())).map_or([0.0; 4], |spec| spec.haze)
}

/// The cells a drag from `a` to `b` (room points) covers, whole cells, as
/// `[x, y, w, h]`: at least one cell.
fn paint_rect(a: Vec2, b: Vec2, grid: f32) -> [i64; 4] {
    let g = grid.max(1.0);
    let (x0, y0) = ((a.x.min(b.x) / g).floor() * g, (a.y.min(b.y) / g).floor() * g);
    let (x1, y1) = ((a.x.max(b.x) / g).ceil() * g, (a.y.max(b.y) / g).ceil() * g);
    [x0 as i64, y0 as i64, (x1 - x0).max(g) as i64, (y1 - y0).max(g) as i64]
}

/// A card's id in its recipe: a mirrored copy in the room carries `@n`.
fn recipe_id(id: &str) -> &str {
    id.split('@').next().unwrap_or(id)
}

/// The `art` of a door object that is a side exit: dragging it moves its
/// pair too (`move_exit`).
const EDGE_EXIT: &str = "edge exit";
/// How much of the last message the panel shows. The rest is under the pointer.
const STATUS_CHARS: usize = 220;

/// Two cards of one id, from two levels of the room, are two objects: the
/// second from the left gets a mark that [`recipe_id`] takes off again.
fn name_each_card(objects: &mut [Object]) {
    let mut by_place: Vec<usize> = (0..objects.len()).collect();
    by_place.sort_by(|&a, &b| objects[a].rect.min.x.total_cmp(&objects[b].rect.min.x));
    let mut seen: std::collections::HashMap<String, usize> = Default::default();
    for index in by_place {
        let nth = seen.entry(objects[index].id.clone()).or_default();
        *nth += 1;
        if *nth > 1 {
            objects[index].id = format!("{}@#{nth}", objects[index].id);
        }
    }
}

/// Take a card out of its recipe, and so out of every room the recipe dresses.
fn remove_from_recipe(editor: &mut RoomEditor, id: &str) {
    let op = editor.card_op("remove_card", id, serde_json::json!({}));
    editor.select(None);
    editor.send("apply", serde_json::json!([op]));
}

/// Hide the cards of the hidden bands and those that the draft takes out; show them all again on close.
fn show_bands(editor: Res<RoomEditor>, tools: Res<DeveloperTools>, mut cards: Query<(Entity, &SpatialSceneryCard, &mut Visibility)>) {
    for (entity, card, mut visibility) in &mut cards {
        let depth = card.spec.depth;
        let band = if depth < FAR { Band::Far } else if depth < 0.0 { Band::Behind } else { Band::Front };
        let wanted = if (tools.room_editor_visible && editor.hidden.contains(&band)) || editor.draft.hides(entity) { Visibility::Hidden } else { Visibility::Inherited };
        if *visibility != wanted && (wanted == Visibility::Hidden || *visibility == Visibility::Hidden) {
            *visibility = wanted;
        }
    }
}

fn read_replies(mut editor: ResMut<RoomEditor>, mut actions: MessageWriter<DeveloperAction>, mut tools: ResMut<DeveloperTools>, quality: Option<Res<ambition_platformer2d::persistence::settings::ResolvedVisualQuality>>) {
    editor.lights_hidden = quality.is_some_and(|quality| quality.budget.glow.darkness != ambition_platformer2d::persistence::settings::DarknessQuality::LightMap);
    let replies: Vec<Reply> = editor.inbox.lock().map(|inbox| inbox.try_iter().collect()).unwrap_or_default();
    for reply in replies {
        let Some(sent) = editor.pending.take() else {continue};
        if sent["room"] != editor.room {
            if sent["room"].as_str().is_some_and(|room| editor.shelf.contains_key(room)) && editor.answered(sent, reply) {
                actions.write(DeveloperAction::ApplyLdtkReload);
            }
            continue;
        }
        if sent["action"] == "review" {
            editor.reviewed(sent, reply);
            continue;
        }
        let transfer = sent["ops"][0]["op"] == "send_to_mara";
        if transfer { notes::sent(&mut editor, &mut tools, &reply); }
        if reply.ok {
            // Show what was written: the world reload the developer controls' Apply Reload does.
            actions.write(DeveloperAction::ApplyLdtkReload);
            // What was taken out is no longer there to be selected, and a copy has another name.
            let kept: Vec<draft::Key> = editor.selected.iter().chain(&editor.also).filter(|key| !editor.draft.is_removed(key) && !editor.draft.is_new(key)).cloned().collect();
            editor.select(None);
            editor.add(kept);
            let beside = (sent["beside"] == true).then(|| std::mem::take(&mut editor.draft));
            editor.draft.saved();
            // The selection's fields and the room's may have changed: ask again.
            let source = editor.content.as_ref().map(content::Document::source);
            editor.refresh();
            if let Some((kind, key)) = source { content::read(&mut editor, &kind, &key); }
            if let Some(draft) = beside { editor.draft = draft; }
            editor.status = reply.text;
            editor.next_room();
        } else {
            editor.round = Default::default();
            // Another program can have saved the map. Read its revision again:
            // the next Save is made on that one, and what the author changed stays.
            editor.palette_room.clear();
            editor.reread = true;
            // Keep editable text on failure. A direct operation needs its original request.
            if sent["base"].is_string() {
                let mut request = sent;
                request["base"] = serde_json::Value::Null;
                request["action"] = "review".into();
                editor.proposal = Some(review::Proposal {request,report:serde_json::Value::Null});
            } else if !transfer && editor.changed().is_empty() {
                let mut request = sent;
                request["source"] = serde_json::Value::Null;
                editor.failed = Some(request);
            }
            editor.status = format!("{}: {}", editor.room, reply.text);
        }
    }
    if !tools.room_editor_visible { return; }
    // What the room can be given, once per room.
    let room = editor.room.clone();
    if !room.is_empty() && editor.palette_room != room {
        editor.palette_room = room.clone();
        editor.layers.reading = true;
        let for_room = room.clone();
        editor.fetch(format!("/api/dress-palette?room={}", query_text(&room)), move |value| Fetched::Palette(for_room, value));
    }
    editor.read_new_fields();
    // The selected entity's fields, once per selection.
    let want = editor.selected.clone().filter(|(kind, _)| !matches!(kind, Kind::Card | Kind::Ground) && editor.also.is_empty()).filter(|key| !editor.draft.is_new(key));
    if want != editor.fields_asked {
        editor.selection_revision += 1;
        let revision = editor.selection_revision;
        editor.fields_asked = want.clone();
        if editor.fields.as_ref().is_some_and(|f| Some(&f.key) != want.as_ref() && !editor.draft.is_new(&f.key)) {
            editor.fields = None;
        }
        if let Some(key) = want {
            let path = format!("/api/room-entity?room={}&iid={}", query_text(&room), query_text(&key.1));
            editor.fetch(path, move |value| Fetched::Entity(revision, key, value));
        }
    }
    if !editor.conditions.asked && editor.fields.as_ref().is_some_and(|view| view.rows.iter().any(|row| conditions::is_line(&row.0))) {
        editor.conditions.asked = true;
        editor.fetch("/api/condition-names".into(), Fetched::Flags);
    }
    let fetched: Vec<Fetched> = editor.fetched_rx.lock().map(|inbox| inbox.try_iter().collect()).unwrap_or_default();
    for answer in fetched {
        match answer {
            Fetched::Flags(value) => {
                editor.conditions.flags = value["flags"].as_array().into_iter().flatten().filter_map(|flag| flag.as_str().map(str::to_owned)).collect();
            }
            Fetched::Palette(room, mut value) if room == editor.room => {
                let mut rows: Vec<(String, serde_json::Value, String)> = value["room_fields"]
                    .as_object()
                    .map(|fields| fields.iter().map(|(name, value)| (name.clone(), value.clone(), field_text(value))).collect())
                    .unwrap_or_default();
                rows.sort_by(|a, b| a.0.cmp(&b.0));
                if let Some(names) = value["level_fields"].as_array() {
                    for name in ["darkness","ambient","visual_profile","parallax_theme","backdrop","lighting_hint","visual_theme","palette","ambient_profile","music_track","fight_music_track"] {
                        if names.iter().any(|v| v == name) && !rows.iter().any(|(key,_,_)|key == name) {
                            rows.push((name.into(), serde_json::Value::Null, "null".into()));
                        }
                    }
                }
                // What the author typed stays, on the value that the file has now.
                for (name, _, text) in editor.room_rows.iter().filter(|(_, old, text)| field_text(old) != *text) {
                    if let Some(row) = rows.iter_mut().find(|row| row.0 == *name) { row.2 = text.clone(); }
                }
                editor.room_rows = rows;
                if let Some(revision) = value["recovered"].as_str() {
                    editor.status = format!("Recovered interrupted revision {revision}.");
                    actions.write(DeveloperAction::ApplyLdtkReload);
                }
                match serde_json::from_value(value["objects"].take()) {
                    Ok(instances) => editor.instances = instances,
                    Err(error) => editor.status = format!("Cannot read LDtk instances. {error}"),
                }
                layers::load(&mut editor, &mut value);
                editor.layers.reading = false;
                if editor.status == draft::READING { editor.status = "The ground is read. Drag again.".into(); }
                if std::mem::take(&mut editor.reread) && editor.palette.as_ref().is_some_and(|old| old["revision"] != value["revision"]) {
                    // Show what the other program saved, under the draft.
                    actions.write(DeveloperAction::ApplyLdtkReload);
                }
                editor.palette = Some(value);
            }
            Fetched::Content(serial, value) => {
                if editor.content_serial == serial {
                    match content::Document::load(value) {
                        Ok(document) => (editor.content, editor.reading) = (Some(document), None),
                        Err(error) => editor.status = error.to_string(),
                    }
                }
            }
            Fetched::Cells(iid, value) => {
                if let Some(palette) = &editor.palette {
                    let revision = palette["revision"].clone();
                    if let Err(error) = editor.layers.receive(iid, value, &revision) {
                        editor.status = error;
                    }
                }
            }
            Fetched::Palette(..) => {}
            Fetched::Size(kind, what, value) => if editor.mode == (Mode::Place { add: kind, what: what.clone() }) {
                match value["size"].as_array().and_then(|size| Some(Vec2::new(size.first()?.as_f64()? as f32, size.get(1)?.as_f64()? as f32))) {
                    Some(size) => editor.add_size = Some(size),
                    None => {
                        editor.mode = Mode::Select;
                        editor.status = value["why"].as_str().map_or_else(|| format!("{what} has no size."), str::to_owned);
                    }
                }
            },
            Fetched::Entity(revision, key, value) if editor.selection_revision == revision && editor.selected.as_ref() == Some(&key) => {
                let mut rows: Vec<(String, serde_json::Value, String)> = value["fields"]
                    .as_object()
                    .map(|fields| fields.iter().map(|(name, value)| (name.clone(), value.clone(), field_text(value))).collect())
                    .unwrap_or_default();
                rows.sort_by(|a, b| a.0.cmp(&b.0));
                if let Some(defs) = editor.palette.as_ref().and_then(|p| p["definitions"][value["kind"].as_str().unwrap_or_default()]["fields"].as_object()) {
                    for (name, def) in defs {
                        if !rows.iter().any(|(key,_,_)|key==name) {
                            rows.push((name.clone(),def["default"].clone(),field_text(&def["default"])));
                        }
                    }
                }
                editor.fields = Some(FieldsView {
                    inbound: serde_json::from_value(value["inbound"].clone()).unwrap_or_default(),
                    mentions: serde_json::from_value(value["mentions"].clone()).unwrap_or_default(),
                    key,
                    iid: value["iid"].as_str().unwrap_or_default().to_owned(),
                    kind: value["kind"].as_str().unwrap_or_default().to_owned(),
                    rows,
                });
            }
            Fetched::Entity(..) => {}
            Fetched::Notes(room, writing, result) => notes::receive(&mut editor, &mut tools, room, writing, result),
            Fetched::Failed(error) => {
                editor.reading = None;
                editor.layers.reading = false;
                editor.status = error;
            }
        }
    }
}

/// Why the room on the screen is not the one in the saved map.
fn not_loaded(watch: &ambition_platformer2d::dev_tools::WorldSourceHotReload) -> Option<String> {
    if watch.watch_path.is_none() { return Some(watch.last_status.clone()); }
    (!watch.last_errors.is_empty()).then(|| watch.last_errors.iter().take(3).cloned().collect::<Vec<_>>().join(" "))
}

/// A field's value as the panel shows it: a string as it is, anything else as JSON.
fn field_text(value: &serde_json::Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

/// The panel's text back as a value of the field's kind: a string field
/// takes the text as it is; any other takes it as JSON (or, failing that,
/// as a string).
fn field_value(was: &serde_json::Value, text: &str) -> serde_json::Value {
    if text == "null" { return serde_json::Value::Null; }
    if was.is_string() {
        return serde_json::Value::String(text.to_owned());
    }
    serde_json::from_str(text).unwrap_or_else(|_| serde_json::Value::String(text.to_owned()))
}

#[derive(Component, Default)]
struct RoomEditorDrawing;

fn draw(editor: Res<RoomEditor>, followed: Res<followed::Followed>, tools: Res<DeveloperTools>, primary: PrimaryLiveRoomSpec, mut drawings: RetainedDrawings<RoomEditorDrawing>) {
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
    drawings.draw(DrawingScope::Room(room.expect("checked above")), |g| {
        if editor.camera.on {
            camera::draw(&editor, g);
            return;
        }
        if editor.notes.shot == 1 { return; }
        if let Some(rect) = notes::bounds(&editor) {
            outline(g, rect, Color::srgb(1.0, 0.8, 0.2));
            return;
        }
        if let Some((a, b)) = editor.notes.start.zip(editor.pointer) {
            outline(g, Rect::from_corners(a, b), Color::srgb(1.0, 0.8, 0.2));
        }
        lighting::draw(&editor,g);
        connections::draw(&editor, g);
        poses::draw(&editor, g);
        tuning::draw(&editor, g);
        sound::draw(&editor,g);
        content::draw(&editor,g);
        followed::draw(&editor, &followed, g);
        // The cells a paint drag covers, and where a new thing would go.
        let stroke = editor.paint_start.zip(editor.pointer).filter(|_| editor.mode == Mode::Paint)
            .and_then(|(start, end)| editor.stroke(start, end));
        if let Some([x, y, w, h]) = stroke {
            let half = editor.room_size * 0.5;
            let min = Vec2::new(x as f32 - half.x, half.y - (y + h) as f32);
            let colour = if editor.paint_value == 0 { Color::srgb(1.0, 0.4, 0.4) } else { Color::srgb(0.4, 0.8, 1.0) };
            outline(g, Rect::from_corners(min, min + Vec2::new(w as f32, h as f32)), colour);
        }
        if let (Mode::Place { .. }, Some(at)) = (&editor.mode, editor.pointer) {
            let colour = Color::srgb(0.5, 1.0, 0.6);
            if let Some(size) = editor.add_size.filter(|_| !matches!(editor.mode, Mode::Place { add: AddKind::Card, .. }) || editor.card_depth == 0.0) {
                outline(g, Rect::from_center_size(at + Vec2::Y * size.y * 0.5, size), colour);
            }
            g.line_2d(at - Vec2::X * 12.0, at + Vec2::X * 12.0, colour);
            g.line_2d(at, at + Vec2::Y * 24.0, colour);
        }
        if editor.mode == Mode::Ledge {
            if let Some([x, y, w, h]) = editor.pointer.and_then(|at| editor.ledge(at)) {
                let half = editor.room_size * 0.5;
                let top = Vec2::new(x as f32 - half.x, half.y - y as f32);
                outline(g, Rect::from_corners(top, top + Vec2::new(w as f32, - (h as f32))), Color::srgb(0.5, 1.0, 0.6));
            }
        }
        if editor.outline_all || editor.focus != source::Focus::Scene {
            // A tab outlines its own objects. The props and cards that a ledge
            // can carry stay without one until they are chosen.
            let shown = |o: &&Object| !editor.hidden.contains(&o.band) && (editor.outline_all || o.kind == Kind::Source);
            for object in editor.objects.iter().filter(shown) {
                let color = if object.kind == Kind::Card { Color::srgba(1.0, 0.6, 0.2, 0.35) } else { Color::srgba(0.5, 1.0, 0.55, 0.5) };
                outline(g, object.rect, color);
            }
        }
        if let Some(object) = editor.listed.as_ref().and_then(|k| editor.find(k)) {
            outline(g, object.rect, Color::srgb(0.3, 0.9, 1.0));
        }
        if let Some(object) = editor.hovered.and_then(|i| editor.objects.get(i)) {
            let now = object.live.filter(|live| editor.pointer.is_some_and(|at| live.contains(at)));
            outline(g, now.unwrap_or(object.rect), Color::srgb(1.0, 0.86, 0.3));
        }
        if let Some((a, b)) = editor.boxed.zip(editor.pointer) {
            outline(g, Rect::from_corners(a, b), Color::srgb(0.4, 0.8, 1.0));
        }
        // The outlines go while the author compares, and with the selection:
        // the picture alone says whether it is right.
        if editor.draft.before { return; }
        // The game has no picture of these before the save.
        for object in editor.objects.iter().filter(|o| matches!(o.kind, Kind::Placement | Kind::Source) && editor.draft.is_new(&(o.kind, o.id.clone()))) {
            outline(g, object.rect, Color::srgb(0.5, 1.0, 0.6));
        }
        for stroke in editor.draft.painted().iter().filter(|_| editor.mode != Mode::Paint) {
            let ([x, y, w, h], half) = (stroke.rect, editor.room_size * 0.5);
            let top = Vec2::new(x as f32 - half.x, half.y - y as f32);
            let colour = if stroke.value == 0 { Color::srgb(1.0, 0.4, 0.4) } else { Color::srgb(0.4, 0.8, 1.0) };
            outline(g, Rect::from_corners(top, top + Vec2::new(w as f32, -(h as f32))), colour);
        }
        source::draw(&editor, g);
        for key in editor.moving() {
            let Some(object) = editor.find(&key) else { continue };
            let mut rect = object.rect;
            if let Some((_, size)) = editor.resize.as_ref().filter(|(id, _)| *id == object.id) {
                let top = Vec2::new(rect.min.x, rect.max.y);
                rect = Rect::from_corners(top, top + Vec2::new(size[0] as f32, -(size[1] as f32)));
            }
            let color = if editor.is_chosen(object) { Color::srgb(1.0, 0.3, 0.45) } else { Color::srgb(0.12, 0.92, 0.82) };
            outline(g, rect.inflate(2.0), color);
            // A move is of the place in the map: show which place is theirs.
            if let Some(live) = object.live.filter(|live| Vec2::new(live.center().x, live.min.y).distance(Vec2::new(rect.center().x, rect.min.y)) > 8.0) {
                outline(g, live, color.with_alpha(0.6));
                g.line_2d(live.center(), rect.center(), color.with_alpha(0.6));
            }
        }
    });
    drawings.finish();
}

fn panel(mut play:ResMut<playtest::Playtest>, mut followed: ResMut<followed::Followed>, owner:Option<Res<ambition_platformer2d::rollback::RollbackSessionOwnership>>, reload: Option<Res<ambition_platformer2d::dev_tools::WorldSourceHotReload>>, day: crate::day_time::DayTime, mut tools: ResMut<DeveloperTools>, mut actions: MessageWriter<DeveloperAction>, mut contexts: Query<&mut EguiContext, With<PrimaryEguiContext>>, mut editor: ResMut<RoomEditor>) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let context = context.get_mut();
    let editor = &mut *editor;
    if editor.notes.shot == 0 && !editor.camera.on { layers::cells(editor, context); }
    if notes::panel(editor, &mut tools, context) || preview::bar(context, editor) { return; }
    // The name of what is under the pointer, beside it.
    if let (Some(object), Some(pos)) = (editor.hovered.and_then(|i| editor.objects.get(i)), context.pointer_latest_pos()) {
        let under = editor.pointer.map_or(0, |at| editor.objects.iter().filter(|o| !editor.hidden.contains(&o.band) && o.hit(at)).count());
        egui::Area::new(egui::Id::new("room_editor_hover"))
            .fixed_pos(pos + egui::vec2(16.0, 16.0))
            .order(egui::Order::Tooltip)
            .interactable(false)
            .show(context, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    // At the edge of the screen it moves in, it does not get narrow.
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    ui.label(&object.label);
                    if under > 1 {
                        ui.weak(format!("{under} objects here: Tab for the next"));
                    }
                });
            });
    }
    let screen = context.content_rect();
    egui::Window::new(format!("Room editor · {}", editor.room))
        .id(egui::Id::new("room_editor"))
        .default_pos(egui::pos2(screen.left() + 12.0, screen.top() + 60.0))
        .default_size([380.0, (screen.height() - 130.0).max(240.0)])
        .order(egui::Order::Foreground)
        .show(context, |ui| {
            if editor.proposal.is_some() {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| review::panel(ui, editor, &mut actions));
                return;
            }
            editor.listed = None;
            let dirty = editor.dirty();
            let busy = editor.pending.is_some();
            let shortcut = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S));
            ui.horizontal(|ui| {
                let label = if busy { "Saving…".to_owned() } else if !editor.draft.is_empty() { format!("Not saved: {}", editor.draft.summary()) } else if dirty { "Unsaved changes".into() } else { "Saved".into() };
                if dirty { ui.colored_label(ui.visuals().warn_fg_color, &label); }
                else { ui.strong(&label); }
                if ui.add_enabled(dirty && !busy, egui::Button::new("Save")).on_hover_text("Ctrl+S").clicked()
                    || (shortcut && dirty && !busy) {
                    editor.save();
                }
                if dirty && !busy && editor.pending.is_none() && ui.button("Discard").clicked() {
                    if editor.failed.is_some() { actions.write(DeveloperAction::ApplyLdtkReload); }
                    editor.refresh();
                    editor.status = "Edits discarded.".into();
                }
                if !dirty && !busy {
                    if ui.button("Undo last edit").on_hover_text("Ctrl+Z").clicked() {
                        editor.send("undo", serde_json::json!([]));
                    }
                    notes::button(editor, ui);
                }
            });
            if let Some(why) = reload.as_deref().and_then(not_loaded) {
                ui.colored_label(ui.visuals().error_fg_color, format!("The game does not show the saved map: {why}"));
                ui.horizontal(|ui| {
                    if ui.button("Load it again").on_hover_text("Undo last edit puts the files back as they were.").clicked() {
                        actions.write(DeveloperAction::ApplyLdtkReload);
                    }
                });
            }
            if !busy { draft::panel(ui, editor); }
            if !editor.shelf.is_empty() {
                let rooms: Vec<String> = editor.shelf.iter().map(|(room, left)| {
                    if left.draft.is_empty() { room.clone() } else { format!("{room} ({})", left.draft.summary()) }
                }).collect();
                ui.colored_label(ui.visuals().warn_fg_color, format!("Not saved in other rooms: {}", rooms.join(", ")))
                    .on_hover_text("Go back to a room to discard its edits. They are lost when the game ends.");
                if ui.add_enabled(!busy && editor.pending.is_none(), egui::Button::new("Save all rooms")).clicked() { editor.save_rooms(); }
            }
            if editor.address != editor.room {
                let whose = if editor.sole { "is made from this room, and no other room is." } else { "is a copy of this room. A save changes each copy of it." };
                ui.weak(format!("{} {whose}", short(&editor.address)))
                    .on_hover_text(&editor.address);
            }
            // A save can name each of a hundred objects.
            let first: String = editor.status.chars().take(STATUS_CHARS).collect();
            let all = first.len() == editor.status.len();
            let status = ui.label(egui::RichText::new(if all { first } else { format!("{}…", first.trim_end()) }).strong());
            if !all { status.on_hover_text(&editor.status); }
            play.quick(ui);
            if editor.pending.is_some() || editor.failed.is_some() { return; }
            ui.weak(&editor.where_text);
            ui.separator();
            // The state and its buttons stay in sight over the tools.
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if ui.add_enabled(!dirty || editor.camera.on, egui::Checkbox::new(&mut editor.camera.on, "Camera")).on_hover_text("Edit the zones that frame this room").changed() {
                editor.select(None);
                editor.drag = None;
            }
            if editor.camera.on {
                camera::panel(ui, editor);
                return;
            }
            ui.add_enabled_ui(!editor.locked(), |ui| source::panel(ui, editor));
            if let Some(area) = editor.last_box {
                if ui.add_enabled(!editor.locked(), egui::Button::new("Take the ground in the box too"))
                    .on_hover_text("Alt+Shift+drag. The painted cells, doors, zones and lights in the box then move with the rest.").clicked()
                {
                    editor.last_box = None;
                    editor.select_box(area, true);
                }
            }
            if !editor.also.is_empty() {
                selection_panel(ui, editor);
            } else { match editor.selected.clone().and_then(|key| editor.find(&key).cloned()) {
                Some(object) => {
                    ui.label(egui::RichText::new(&object.label).strong());
                    if object.kind == Kind::Source {
                        source::info(ui, editor, &object.id);
                        ui.add_enabled_ui(!dirty,|ui|source::group_panel(ui,editor,&object.id));
                    }
                    if object.kind == Kind::Prop {
                        let carried = std::mem::replace(&mut editor.carry_ground, true);
                        let cells: i64 = editor.ground(&object.id).iter().map(|run| run.rect[2] * run.rect[3]).sum();
                        editor.carry_ground = carried;
                        if cells > 0 {
                            let g = editor.layers.grid() as i64;
                            ui.add_enabled(!dirty, egui::Checkbox::new(&mut editor.carry_ground, format!("Take its ground along ({} cells)", cells / (g * g))))
                                .on_hover_text("The painted collision inside this prop moves with it, on the grid.");
                        }
                    }
                    stands_button(ui, editor);
                    if object.kind == Kind::Door { connections::info(ui, editor, &object.id); }
                    if object.kind == Kind::Card {
                        ui.weak("Move this copy locally. Removing it from the recipe affects every room that uses the recipe.");
                    }
                    ui.add_enabled_ui(!editor.locked(), |ui| ui.horizontal(|ui| {
                        if object.kind == Kind::Card { depth_buttons(ui, editor); }
                        let editable = editor.can_take(&(object.kind, object.id.clone()));
                        if ui.add_enabled(editable, egui::Button::new("Duplicate")).on_hover_text("Ctrl+D").clicked() {
                            editor.copy();
                        }
                        let (label, tip) = if editor.draft.is_removed(&(object.kind, object.id.clone())) {
                            ("Put back", "It is removed only when you save (Delete)")
                        } else if object.kind == Kind::Card {
                            ("Hide here", "Take the card out of this room only; the recipe's other rooms keep it (Delete)")
                        } else {
                            ("Remove", "Take it out of the room (Delete)")
                        };
                        if ui.add_enabled(editable, egui::Button::new(label)).on_hover_text(tip).clicked() {
                            editor.drop_or_restore();
                        }
                        if object.kind == Kind::Card
                            && ui.add_enabled(!dirty, egui::Button::new("Remove from recipe")).on_hover_text("Every room the recipe dresses loses it. The recipe is a file of the engine repository").clicked()
                        {
                            remove_from_recipe(editor, &object.id);
                        }
                        if ui.button("Deselect").clicked() {
                            editor.select(None);
                        }
                    }));
                    words::panel(ui, editor, &object);
                    followed::panel(ui, editor, &mut followed, &mut actions);
                    fields_editor(ui, editor);
                    editor.keep_new_fields();
                }
                None => {
                    ui.weak("Nothing selected. Shift+click takes more than one, Shift+drag takes all in a box.");
                    connections::list(ui, editor);
                }
            } }
            poses::panel(ui, editor);
            ui.add_enabled_ui(!editor.locked(), |ui| {
            ui.horizontal(|ui| {
                if ui.add_enabled(!editor.dirty(), egui::Button::new("Review scenery")).clicked() {
                    editor.send("apply",serde_json::json!([{"op":"refit"}]));
                }
                ui.checkbox(&mut editor.snap_props, "Standing props stay on the floor");
            });
            add_section(ui, editor);
            layers::panel(ui, editor);
            });
            if editor.focus == source::Focus::Sound { sound::controls(ui, editor); }
            content::panel(ui, editor);
            lighting::atmosphere(ui, editor);
            room_section(ui, editor);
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
                // A tab lists its own objects before the scenery that can go with them.
                let own = |o: &&Object| editor.focus == source::Focus::Scene || o.kind == Kind::Source;
                let (first, rest): (Vec<_>, Vec<_>) = editor.objects.iter().filter(|o| o.is_called(&filter)).partition(own);
                for object in first.into_iter().chain(rest) {
                    let selected = editor.is_chosen(object);
                    let hidden = editor.hidden.contains(&object.band);
                    let text = if editor.draft.is_removed(&(object.kind, object.id.clone())) { egui::RichText::new(&object.label).strikethrough().weak() } else if hidden { egui::RichText::new(&object.label).weak() } else { egui::RichText::new(&object.label) };
                    let row = ui.selectable_label(selected, text);
                    if row.hovered() {
                        listed = Some((object.kind, object.id.clone()));
                    }
                    if row.clicked() {
                        chosen = Some((object.kind, object.id.clone()));
                    }
                }
            });
            if listed.is_some() {editor.listed = listed;}
            if let Some(key) = chosen.filter(|_| !editor.locked() && editor.pending.is_none()) {
                if ui.input(|i| i.modifiers.shift || i.modifiers.command) { editor.toggle(key); } else {
                    editor.select(Some(key));
                    if !editor.in_view() { editor.look_at_selection(&mut tools); }
                }
            }
            if !filter.is_empty() && ui.add_enabled(!editor.locked(), egui::Button::new("Select all that Find shows")).clicked() {
                let found = editor.objects.iter().filter(|o| !editor.hidden.contains(&o.band) && o.is_called(&filter))
                    .map(|o| (o.kind, o.id.clone())).filter(|key| editor.draftable(key)).collect();
                editor.select(None);
                editor.add(found);
            }
            ui.weak(format!("{} objects, top of the draw order first", editor.objects.len()));
            ui.separator();
            ui.collapsing("Playtest", |ui| {
                if !playtest::local(owner.as_deref()) { ui.label("Use a single local session for playtest controls."); return; }
                play.panel(ui);
                if let Some((time, phase)) = day.now() {
                    ui.label(format!("Day {} · {:02}:{:02} · {phase:?}", time.day, time.hour, time.minute));
                    ui.weak("Time changes persist in the game save.");
                    ui.horizontal(|ui| {
                        if ui.button("Advance one hour").clicked() { actions.write(DeveloperAction::AdvanceHour); }
                        if ui.button("Next phase").clicked() { actions.write(DeveloperAction::AdvanceDayPhase); }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    for (label, action) in [
                        ("Toggle slow motion", DeveloperAction::ToggleSlowMotion),
                        ("Toggle combat view", DeveloperAction::ToggleCombatDebug),
                        ("Save trace", DeveloperAction::DumpGameplayTrace),
                    ] {
                        if ui.button(label).clicked() { actions.write(action); }
                    }
                });
            });
            if let Some(watch) = &reload {
                ui.collapsing("World reload", |ui| {
                    ui.label(&watch.last_status);
                    if ui.add_enabled(!dirty, egui::Button::new("Reload saved world")).clicked() {
                        actions.write(DeveloperAction::ApplyLdtkReload);
                        editor.refresh();
                    }
                });
            }
            ui.collapsing("Keys", |ui| {
                egui::Grid::new("room_editor_keys").num_columns(2).show(ui, |ui| {
                    for (key, what) in KEYS {
                        ui.strong(key);
                        ui.label(what);
                        ui.end_row();
                    }
                });
            });
            });
        });
}

const KEYS: [(&str, &str); 20] = [
    ("Click", "select"),
    ("Shift+click", "select one more, or one less"),
    ("Shift+drag", "select all in a box"),
    ("Alt+Shift+drag", "select the box with its painted ground"),
    ("Drag", "move all that is selected"),
    ("B (hold)", "see the room as saved"),
    ("Tab", "the next object under the pointer"),
    ("Arrows", "nudge 1 px (Shift: 16 px)"),
    ("PgUp / PgDn", "a card nearer / deeper"),
    ("Ctrl+D", "copy all that is selected"),
    ("Delete", "remove"),
    ("Ctrl+S", "save all of it as one edit"),
    ("Ctrl+Z / Ctrl+Y", "step back / forward; then undo the last save"),
    ("Esc", "put the tool down, deselect"),
    ("Right drag", "look around"),
    ("Middle drag", "turn the view (double click: straight)"),
    ("Wheel", "zoom"),
    ("F", "look at what is selected"),
    ("Home", "follow the player again"),
    ("F11", "play on; what is not saved stays"),
];

/// Several objects: what they are, and what can be done with all of them.
fn selection_panel(ui: &mut egui::Ui, editor: &mut RoomEditor) {
    let chosen = editor.chosen();
    ui.label(egui::RichText::new(format!("{} objects selected", chosen.len())).strong());
    let names: Vec<String> = chosen.iter().filter_map(|key| editor.find(key)).map(|object| object.label.clone()).collect();
    egui::CollapsingHeader::new("What they are").id_salt("room_editor_chosen").show(ui, |ui| {
        for name in &names { ui.weak(name); }
    });
    stands_button(ui, editor);
    ui.add_enabled_ui(!editor.locked(), |ui| ui.horizontal(|ui| {
        if chosen.iter().any(|(kind, _)| *kind == Kind::Card) { depth_buttons(ui, editor); }
        let out = chosen.iter().all(|key| editor.draft.is_removed(key));
        if ui.button(if out { "Put back" } else { "Remove" }).on_hover_text("Delete").clicked() { editor.drop_or_restore(); }
        if ui.button("Duplicate").on_hover_text("Ctrl+D").clicked() { editor.copy(); }
        if ui.button("Deselect").on_hover_text("Esc").clicked() { editor.select(None); }
    }));
}

/// Offers what stands on the selection, when something does.
fn stands_button(ui: &mut egui::Ui, editor: &mut RoomEditor) {
    let count = editor.standing_on(&editor.chosen()).len();
    if count > 0 && ui.add_enabled(!editor.locked(), egui::Button::new(format!("Select what stands on it ({count})")))
        .on_hover_text("It then moves with it. If you moved this already, it comes here.").clicked()
    {
        editor.take_what_stands();
    }
}

fn depth_buttons(ui: &mut egui::Ui, editor: &mut RoomEditor) {
    for (name, key, dz) in [("Nearer", "PgUp", 50.0), ("Deeper", "PgDn", -50.0)] {
        if ui.button(name).on_hover_text(key).clicked() { editor.nudge(Vec3::new(0.0, 0.0, dz)); }
    }
}

/// Save submits the room and entity fields together.
fn fields_editor(ui: &mut egui::Ui, editor: &mut RoomEditor) {
    let writable = editor.selected.as_ref().is_some_and(|(kind,id)| *kind != Kind::Source || editor.can_move(id) || editor.draft.is_new(&(*kind, id.clone())));
    let Some(view) = editor.fields.as_mut() else {
        if editor.selected.as_ref().is_some_and(|key| editor.draft.is_new(key)) {
            ui.weak("The fields of a copy can be changed after the save.");
        } else if editor.selected.as_ref().is_some_and(|(kind, _)| *kind != Kind::Card) {
            ui.weak("Reading its fields…");
        }
        return;
    };
    // Nothing names a new thing yet, so its id is free.
    let new = editor.draft.is_new(&view.key);
    for link in &view.inbound { ui.label(format!("Referenced by {link}")); }
    if !view.mentions.is_empty() {
        let more = view.mentions.len().saturating_sub(4);
        ui.label(format!("Its id is named in {}{}", view.mentions[..view.mentions.len() - more].join(", "), if more > 0 { format!(" and {more} more") } else { String::new() }))
            .on_hover_text(view.mentions.join("\n"));
    }
    egui::CollapsingHeader::new(format!("{} fields ({})", view.kind, view.iid)).default_open(true).show(ui, |ui| {
        egui::Grid::new("room_editor_fields").num_columns(2).striped(true).show(ui, |ui| {
            // The words have their own box.
            let words = view.kind == "DebugLabel";
            for (name, _, text) in view.rows.iter_mut().filter(|row| !(words && row.0 == "text")) {
                let label = ui.label(name.as_str());
                let def = editor.palette.as_ref().map(|p| &p["definitions"][&view.kind]["fields"][name.as_str()]);
                if let Some(doc) = def.and_then(|d| d["doc"].as_str()).filter(|doc| !doc.is_empty()) {
                    label.on_hover_text(doc);
                }
                let scalar = def.is_some_and(|d| matches!(d["kind"].as_str(),Some("Int"|"Float"|"String"|"Bool"|"Color")));
                if view.kind == "SoundSource" && writable && matches!(name.as_str(), "cue" | "full" | "silent" | "gain") {
                    sound::field(ui, name, text);
                } else if view.kind == "LightSource" && writable && matches!(name.as_str(), "radius" | "intensity" | "color") {
                    lighting::light_field(ui, name, text);
                } else {
                    let editable = writable && (scalar || def.is_some_and(has_choices)) && (new || !matches!(name.as_str(), "path_id" | "id"));
                    ui.add_enabled_ui(editable, |ui| ui.vertical(|ui| {
                        ui.horizontal(|ui| value_editor(ui, name, def, text));
                        if conditions::is_line(name) { conditions::rows(ui, name, text, &editor.conditions); }
                    }));
                }
                ui.end_row();
            }
        });
    });
}

fn has_choices(def: &serde_json::Value) -> bool {
    def["choices"].as_array().is_some_and(|all| !all.is_empty())
}

/// One field by what the world says of it: a list of its choices, a number
/// inside its limits, a flag, a colour, or text.
fn value_editor(ui: &mut egui::Ui, name: &str, def: Option<&serde_json::Value>, text: &mut String) {
    let null = serde_json::Value::Null;
    let def = def.unwrap_or(&null);
    if has_choices(def) {
        egui::ComboBox::from_id_salt(("room_editor_choice", name)).selected_text(if *text == "null" { "(none)" } else { text.as_str() }).show_ui(ui, |ui| {
            for choice in def["choices"].as_array().into_iter().flatten().filter_map(|choice| choice.as_str()) {
                ui.selectable_value(text, choice.to_owned(), choice);
            }
        });
    } else if def["kind"] == "Bool" {
        let mut flag = text == "true";
        if ui.checkbox(&mut flag, "").changed() {
            *text = flag.to_string();
        }
    } else if let (true, Ok(mut number)) = (matches!(def["kind"].as_str(), Some("Int" | "Float")), text.parse::<f64>()) {
        let whole = def["kind"] == "Int";
        let limits = def["min"].as_f64().unwrap_or(f64::MIN)..=def["max"].as_f64().unwrap_or(f64::MAX);
        let drag = egui::DragValue::new(&mut number).range(limits).clamp_existing_to_range(false).speed(if whole { 1.0 } else { 0.05 });
        if ui.add(if whole { drag.fixed_decimals(0) } else { drag }).changed() {
            *text = if whole { format!("{}", number.round() as i64) } else { number.to_string() };
        }
    } else {
        // No value is an empty box, and typing in it gives the field one.
        let mut shown = if *text == "null" { String::new() } else { text.clone() };
        if ui.add(egui::TextEdit::singleline(&mut shown).hint_text("(none)").desired_width(170.0)).changed() {
            *text = if shown.is_empty() && def["nullable"] == true { "null".to_owned() } else { shown };
        }
    }
    if def["nullable"] == true && *text != "null" && ui.small_button("Clear").clicked() {
        *text = "null".to_owned();
    }
}

/// Add a prop, a character or a card: choose one, then click in the room.
fn add_section(ui: &mut egui::Ui, editor: &mut RoomEditor) {
    egui::CollapsingHeader::new("Add a prop, character, card or mark").default_open(false).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut editor.add_kind, AddKind::Prop, "Prop");
            ui.selectable_value(&mut editor.add_kind, AddKind::Character, "Character");
            ui.selectable_value(&mut editor.add_kind, AddKind::Card, "Scenery card");
            ui.selectable_value(&mut editor.add_kind, AddKind::Mark, "Mark");
        });
        if editor.add_kind == AddKind::Mark {
            ui.weak("A named place on the floor; a routine sends a resident to \"@name\" (npc_lives.ron).");
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut editor.mark_name);
                let name = editor.mark_name.trim().to_owned();
                if ui.add_enabled(!name.is_empty(), egui::Button::new("Place")).clicked() {
                    editor.mode = Mode::Place { add: AddKind::Mark, what: name.clone() };
                    editor.status = format!("Click on the floor where @{name} is (Esc cancels).");
                }
            });
            return;
        }
        // What can be added comes from the editor server; a mark needs none.
        let Some(palette) = editor.palette.clone() else {
            ui.weak("Reading what can be added…");
            return;
        };
        ui.horizontal(|ui| {
            ui.label("Find");
            ui.text_edit_singleline(&mut editor.add_filter);
        });
        if editor.add_kind == AddKind::Card {
            ui.horizontal(|ui| {
                ui.label("Depth");
                ui.add(egui::DragValue::new(&mut editor.card_depth).speed(5.0));
                ui.weak("(below 0 is behind the play plane)");
            });
        }
        let filter = editor.add_filter.to_lowercase();
        let rows: Vec<(String, String)> = match editor.add_kind {
            AddKind::Character => palette["characters"].as_array().map(|all| {
                all.iter().filter_map(|c| Some((c["id"].as_str()?.to_owned(), c["name"].as_str()?.to_owned()))).collect()
            }).unwrap_or_default(),
            _ => palette["kinds"].as_array().map(|all| {
                all.iter().filter_map(|k| k.as_str().map(|k| (k.to_owned(), k.to_owned()))).collect()
            }).unwrap_or_default(),
        };
        let mut matches: Vec<&(String, String)> = rows
            .iter()
            .filter(|(id, name)| filter.is_empty() || id.to_lowercase().contains(&filter) || name.to_lowercase().contains(&filter))
            .collect();
        // A character without a name is a profile of a fight, without art.
        if editor.add_kind == AddKind::Character { matches.sort_by_key(|(id, name)| id == name); }
        ui.weak(format!("{} match; pick one, then click in the room where its feet go (Esc ends)", matches.len()));
        egui::ScrollArea::vertical().id_salt("room_editor_add").max_height(160.0).show(ui, |ui| {
            for (id, name) in matches.into_iter().take(300) {
                let label = if id == name { id.clone() } else { format!("{name} · {id}") };
                let placing = editor.mode == Mode::Place { add: editor.add_kind, what: id.clone() };
                if ui.selectable_label(placing, label).clicked() {
                    editor.mode = Mode::Place { add: editor.add_kind, what: id.clone() };
                    editor.add_size = None;
                    let (kind, room) = (editor.add_kind, editor.room.clone());
                    let (sort, name_of) = (match kind { AddKind::Character => "character", AddKind::Card => "card", _ => "prop" }, id.clone());
                    editor.fetch(format!("/api/dress-size?room={}&sort={sort}&what={}", query_text(&room), query_text(id)), move |value| Fetched::Size(kind, name_of, value));
                    editor.status = format!("Click in the room for each {name}. They wait for Save. Esc ends.");
                }
            }
        });
    });
}

/// The room fields include a new field that the world declares.
fn room_section(ui: &mut egui::Ui, editor: &mut RoomEditor) {
    egui::CollapsingHeader::new("Room fields").default_open(false).show(ui, |ui| {
        egui::Grid::new("room_editor_room_fields").num_columns(2).striped(true).show(ui, |ui| {
            for (name, _, text) in editor.room_rows.iter_mut() {
                ui.label(name.as_str());
                ui.add(egui::TextEdit::singleline(text).desired_width(190.0));
                ui.end_row();
            }
            ui.add(egui::TextEdit::singleline(&mut editor.new_room_field.0).hint_text("new field").desired_width(110.0));
            ui.add(egui::TextEdit::singleline(&mut editor.new_room_field.1).hint_text("value").desired_width(190.0));
            ui.end_row();
        });
    });
}

/// Post one dress request to the editor server. `Err` when it is not there.
fn post_dress(body: &serde_json::Value) -> Result<Reply, String> {
    let (mut ok, mut json) = http("POST", "/api/dress", Some(&body.to_string()))?;
    if !ok && serde_json::from_str::<serde_json::Value>(&json).is_err() {
        // The reply was lost, and the edit can be saved. The server knows.
        let asked = http("GET", &format!("/api/dress-answer?request={}", query_text(body["request"].as_str().unwrap_or_default())), None);
        if let Some(known) = asked.ok().filter(|(found, _)| *found).and_then(|(_, text)| serde_json::from_str::<serde_json::Value>(&text).ok()) {
            (ok, json) = (known["ok"] == true, known["answer"].to_string());
        }
    }
    if ok && serde_json::from_str::<serde_json::Value>(&json).ok().is_none_or(|v|v["request"]!=body["request"]) {
        return Ok(Reply{ok:false,text:"Request ID mismatch. Check the saved source.".into()});
    }
    if ok && body["action"]=="review" { return Ok(Reply {ok,text:json}); }
    Ok(describe(ok, &json))
}

/// Start the editor server for this game, unless one was started a moment ago.
/// It stops with the game. An address that somebody named is theirs to serve.
fn start_server() -> Result<(), String> {
    static STARTED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    if std::env::var_os("AMBITION_EDITOR_ADDR").is_some() {
        return Err("nothing answers at AMBITION_EDITOR_ADDR".into());
    }
    let mut started = STARTED.lock().map_err(|e| e.to_string())?;
    if started.is_some_and(|at| at.elapsed() < Duration::from_secs(60)) {
        return Ok(());
    }
    std::fs::create_dir_all(".agent").map_err(|e| e.to_string())?;
    let log = std::fs::File::create(".agent/editor_server.log").map_err(|e| e.to_string())?;
    let errors = log.try_clone().map_err(|e| e.to_string())?;
    std::process::Command::new("python3")
        .args(["scripts/asset_inspector.py", "serve", "--no-refresh", "--host", "localhost", "--while-pid", &std::process::id().to_string()])
        .stdin(std::process::Stdio::null()).stdout(log).stderr(errors)
        .spawn().map_err(|e| format!("the editor server does not start: {e}"))?;
    eprintln!("[room-editor] started the editor server (.agent/editor_server.log)");
    *started = Some(std::time::Instant::now());
    Ok(())
}

/// One request to the editor server: whether it answered 200, and the body.
/// `Err` when the server is not there.
fn http(method: &str, path: &str, body: Option<&str>) -> Result<(bool, String), String> {
    let addr = std::env::var("AMBITION_EDITOR_ADDR").unwrap_or_else(|_| "127.0.0.1:8767".into());
    let socket = addr.to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("no address")?;
    let connect = || TcpStream::connect_timeout(&socket, Duration::from_millis(400)).map_err(|e| e.to_string());
    let mut stream = connect().or_else(|why| {
        start_server().map_err(|error| format!("{why}; {error}"))?;
        let mut last = why;
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(200));
            match connect() {
                Ok(stream) => return Ok(stream),
                Err(why) => last = why,
            }
        }
        Err(last)
    })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));
    let text = body.unwrap_or("");
    // Only a connection failure permits a second writer. A lost reply can follow a saved edit.
    let mut answer = String::new();
    if let Err(error) = write!(stream, "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len())
        .and_then(|()| stream.read_to_string(&mut answer))
    {
        return Ok((false, format!("No confirmation ({error}). Check the source before retrying.")));
    }
    let Some((head, json)) = answer.split_once("\r\n\r\n").filter(|(_, data)| !data.is_empty()) else {
        return Ok((false, "Incomplete reply. Check the source before retrying.".into()));
    };
    Ok((head.split_whitespace().nth(1) == Some("200"), json.to_owned()))
}

/// `text` for a URL query: letters, digits and `-_.~` as they are.
fn query_text(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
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
    // Each edit of a generated room says that its override is kept. That is the
    // rule and not news.
    let edits: Vec<&str> = value["edits"].as_array().into_iter().flatten().filter_map(|line| line.as_str())
        .filter(|line| !line.contains("the edit is recorded as an override")).collect();
    let seconds = value["seconds"].as_f64().map(|s| format!(" in {s:.1} s")).unwrap_or_default();
    let concerns: String = value["concerns"].as_array().into_iter().flatten().filter_map(|line| line.as_str())
        .map(|line| format!("Look: {line}. ")).collect();
    Reply { ok, text: format!("{concerns}Saved{seconds} · {}", edits.join("; ")) }
}

/// Without the editor server: the same operation through `scripts/regen/dress.sh`.
fn run_dress_script(body: &serde_json::Value, why: &str) -> Reply {
    let action = body["action"].as_str().unwrap_or("apply");
    let room = body["room"].as_str().unwrap_or("");
    let mut command = std::process::Command::new("bash");
    command.args(["scripts/regen/dress.sh", action, "--room", room]);
    if let Some(source) = body["source"].as_str() {command.args(["--source",source]);}
    if let Some(base) = body["base"].as_str() {command.args(["--base",base]);}
    if action == "apply" || action == "review" {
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
    if action == "review" {return Reply {ok:true,text:String::from_utf8_lossy(&output.stdout).to_string()};}
    let mut reply = describe(true, &String::from_utf8_lossy(&output.stdout));
    reply.text = format!("{} (through dress.sh, without the editor server: see .agent/editor_server.log)", reply.text);
    reply
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_pan_the_zoom_of_the_screen_is_that_of_the_view() {
        let mut tools = DeveloperTools { camera_look_at: None, camera_look_scale: 1.0, ..Default::default() };
        assert_eq!(screen_zoom(&tools, Some(1.5)), 1.5);
        tools.camera_look_at = Some(ae::Vec2::ZERO);
        tools.camera_look_scale = 2.0;
        assert_eq!(screen_zoom(&tools, Some(1.5)), 2.0);
    }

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
            live: None,
            flip,
            entity: None,
            at: Vec2::ZERO,
            art: "fantasy_forest_oak".into(),
            depth: -100.0,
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

    /// The levels of a room can each have a card of one id. Each is an object
    /// of its own, and its edit says where it is.
    #[test]
    fn two_cards_of_one_id_are_two_objects() {
        let mut far = card(Vec::new(), false);
        far.rect = Rect::new(400.0, 0.0, 500.0, 100.0);
        far.at = Vec2::new(950.0, 50.0);
        let mut editor = RoomEditor { room_size: Vec2::new(1000.0, 200.0), objects: vec![far, card(Vec::new(), false)], ..Default::default() };
        name_each_card(&mut editor.objects);
        assert_eq!(editor.objects.iter().map(|object| object.id.as_str()).collect::<Vec<_>>(), ["tree-1@2@#2", "tree-1@2"]);
        let op = editor.card_op("move_local_card", "tree-1@2@#2", serde_json::json!({"dz": 50}));
        // A local move keeps the copy it names; a recipe edit is of them all.
        assert_eq!(op, serde_json::json!({"op": "move_local_card", "id": "tree-1@2", "dz": 50, "at": [950.0, 50.0]}));
        assert_eq!(editor.card_op("hide_card", "tree-1@2@#2", serde_json::json!({}))["id"], "tree-1");
    }

    #[test]
    fn a_reply_reads_as_one_line() {
        let saved = describe(true, r#"{"seconds": 0.12, "edits": ["moved pot", "rested it on the floor"]}"#);
        assert!(saved.ok && saved.text == "Saved in 0.1 s · moved pot; rested it on the floor", "{}", saved.text);
        let refused = describe(false, r#"{"error": "no such card"}"#);
        assert!(!refused.ok && refused.text == "no such card");
    }
}
