//! The Camera switch of the room editor: the zones that frame the room, and
//! what a player sees from any place in it.
//!
//! With the switch on, the pointer finds only zones and the stand-in, a cross
//! that is a player: drag it through the room, and the white rectangle moves as
//! the camera would. The rectangle is the game's own rule
//! ([`still_view`]) over the draft, so a change shows at once and nothing is
//! written before Save. It does not show easing.

use ambition_platformer2d::persistence::settings::UserSettings;
use ambition_platformer2d::platformer::camera_ease::CameraEaseTuning;
use ambition_platformer2d::sim_view::camera_snapshot::{still_view, CameraSnapshot2d, StillLens};
use ambition_platformer2d::world::rooms::{CameraClampMode, CameraRegionSelection, CameraTracking, CameraZoneSpec};
use serde_json::{json, Map, Value};

use super::*;

/// An edge is this near the pointer to be taken (screen px), and a handle this near.
const EDGE_PX: f32 = 6.0;
const HANDLE_PX: f32 = 11.0;
const STAND_IN: Vec2 = Vec2::new(30.0, 48.0);

/// What a drag holds, from the pointer's place at its start.
#[derive(Clone, Copy, Debug)]
enum Grab {
    StandIn { offset: Vec2 },
    /// The sides (left, top, right, bottom) that move.
    Zone { index: usize, sides: [bool; 4], start: Vec2, from: Rect },
}

#[derive(Default)]
pub(super) struct CameraEdit {
    pub(super) on: bool,
    /// Where the player is that the rectangle is for, in room pixels.
    stand_in: Option<Vec2>,
    /// The id of the selected zone: an index changes with an undo or a reload.
    selected: Option<String>,
    draft: Vec<CameraZoneSpec>,
    saved: Vec<CameraZoneSpec>,
    /// The camera looks at the rectangle.
    through: bool,
    grab: Option<Grab>,
    view: Option<CameraSnapshot2d>,
    lens: Option<StillLens>,
    world: Option<ae::World>,
    policy: Option<String>,
    note: String,
}

fn rect_of(aabb: ae::Aabb) -> Rect {
    Rect::new(aabb.min.x, aabb.min.y, aabb.max.x, aabb.max.y)
}

fn aabb_of(rect: Rect) -> ae::Aabb {
    ae::Aabb { min: ae::Vec2::new(rect.min.x, rect.min.y).into(), max: ae::Vec2::new(rect.max.x, rect.max.y).into() }
}

fn clamp_word(mode: CameraClampMode) -> &'static str {
    mode.label()
}

fn selection_word(selection: CameraRegionSelection) -> &'static str {
    match selection {
        CameraRegionSelection::Exclusive => "exclusive",
        CameraRegionSelection::BlendX => "blend_x",
        CameraRegionSelection::BlendY => "blend_y",
        CameraRegionSelection::BlendEdge => "blend_edge",
    }
}

fn tracking_word(tracking: CameraTracking) -> &'static str {
    match tracking {
        CameraTracking::Follow => "follow",
        CameraTracking::Grounded => "grounded",
    }
}

/// The fields of a zone that this panel edits, as the map holds them.
fn fields_of(zone: &CameraZoneSpec) -> Map<String, Value> {
    // To the third decimal: 1.15 is not 1.149999976.
    let number = |v: f32| (f64::from(v) * 1000.0).round() / 1000.0;
    let c = &zone.composition;
    let bounds = c.bounds.map(rect_of);
    let side = |of: fn(Rect) -> f32| bounds.map_or(Value::Null, |rect| json!(number(of(rect))));
    let Value::Object(fields) = json!({
        "zoom": zone.zoom.map(number),
        "priority": zone.priority,
        "target_offset_x": number(zone.target_offset.x),
        "target_offset_y": number(zone.target_offset.y),
        "clamp_mode": clamp_word(zone.clamp_mode),
        "selection": selection_word(c.selection),
        "blend_width": number(c.blend_width),
        "tracking": tracking_word(c.tracking),
        "lock_x": c.target_x.is_some(),
        "lock_y": c.target_y.is_some(),
        "target_x": c.target_x.map(number),
        "target_y": c.target_y.map(number),
        "view_bounds": c.bounds.is_some(),
        "view_bounds_min_x": side(|rect| rect.min.x),
        "view_bounds_min_y": side(|rect| rect.min.y),
        "view_bounds_max_x": side(|rect| rect.max.x),
        "view_bounds_max_y": side(|rect| rect.max.y),
    }) else { return Map::new() };
    fields
}

fn new_zone(id: String, area: Rect, priority: i32) -> CameraZoneSpec {
    CameraZoneSpec {
        composition: Default::default(),
        name: id.clone(),
        id,
        aabb: aabb_of(area),
        priority,
        zoom: Some(1.0),
        target_offset: ae::Vec2::ZERO,
        easing_hz: None,
        cinematic_lock: false,
        clamp_mode: CameraClampMode::RoomBounds,
        scroll_policy: Default::default(),
    }
}

impl CameraEdit {
    /// The operations that turn the room's zones into the draft.
    pub(super) fn ops(&self) -> Vec<Value> {
        let mut ops = Vec::new();
        for zone in &self.draft {
            let area = rect_of(zone.aabb);
            let Some(was) = self.saved.iter().find(|was| was.id == zone.id) else {
                let plain = fields_of(&new_zone(zone.id.clone(), area, 0));
                let mut fields = changed(&plain, &fields_of(zone));
                fields.insert("id".into(), json!(zone.id));
                fields.insert("name".into(), json!(zone.name));
                fields.insert("zoom".into(), fields_of(zone)["zoom"].clone());
                ops.push(json!({"op": "add_prop", "entity": {"type": "CameraZone",
                    "px": [area.min.x.round(), area.min.y.round()], "size": [area.width().round(), area.height().round()], "fields": fields}}));
                continue;
            };
            let before = rect_of(was.aabb);
            if area != before {
                let moved = area.min - before.min;
                ops.push(json!({"op": "move_prop", "id": zone.id, "dx": moved.x.round(), "dy": moved.y.round(),
                    "size": [area.width().round(), area.height().round()]}));
            }
            let fields = changed(&fields_of(was), &fields_of(zone));
            if !fields.is_empty() {
                ops.push(json!({"op": "set_prop", "id": zone.id, "fields": fields}));
            }
        }
        for was in self.saved.iter().filter(|was| self.draft.iter().all(|zone| zone.id != was.id)) {
            ops.push(json!({"op": "remove_prop", "id": was.id}));
        }
        ops
    }

    fn selected(&self) -> Option<usize> {
        self.selected.as_ref().and_then(|id| self.draft.iter().position(|zone| zone.id == *id))
    }

    fn select(&mut self, index: usize) {
        self.selected = self.draft.get(index).map(|zone| zone.id.clone());
    }

    /// An id that no zone has, one that is removed and not saved yet included.
    fn free_id(&self, room: &str) -> String {
        (1..)
            .map(|n| format!("{room}_camera_{n}"))
            .find(|id| self.draft.iter().chain(&self.saved).all(|zone| zone.id != *id))
            .unwrap_or_default()
    }

    /// Give up what is not saved.
    pub(super) fn discard(&mut self) {
        self.draft = self.saved.clone();
        self.grab = None;
        self.note.clear();
    }

    /// Take the room's zones, unless some change is not saved.
    fn take(&mut self, zones: &[CameraZoneSpec]) {
        if self.draft == self.saved && self.grab.is_none() && self.saved != zones {
            self.saved = zones.to_vec();
            self.draft = zones.to_vec();
        }
    }

    fn look(&self, zones: &[CameraZoneSpec]) -> Option<CameraSnapshot2d> {
        let (world, lens, at) = (self.world.as_ref()?, self.lens?, self.stand_in?);
        Some(still_view(world, zones, ae::Vec2::new(at.x, at.y), lens))
    }

    /// Frame the player as the screen does now: the offset that puts the view's
    /// middle at `centre` for a player at the stand-in. The view may be stopped
    /// by the room's edge, and then the offset does nothing.
    fn follow_framed(&mut self, index: usize, centre: Vec2, zoom: f32) {
        let mut zones = self.draft.clone();
        let zone = &mut zones[index];
        zone.zoom = Some(zoom);
        zone.target_offset = ae::Vec2::ZERO;
        zone.composition.target_x = None;
        zone.composition.target_y = None;
        let Some(plain) = self.look(&zones) else { return };
        zones[index].target_offset = ae::Vec2::new((centre.x - plain.target_world.x).round(), (centre.y - plain.target_world.y).round());
        self.note = match self.look(&zones) {
            Some(view) if view.active_camera_zone.as_deref() != Some(zones[index].id.as_str()) =>
                "The stand-in is not in this zone, so the rectangle does not show it.".into(),
            Some(view) if (view.center_world - ae::Vec2::new(centre.x, centre.y)).length() > 2.0 =>
                "An edge stops the view here: the offset has less effect than you see on the screen.".into(),
            _ => String::new(),
        };
        self.draft = zones;
    }
}

fn changed(was: &Map<String, Value>, now: &Map<String, Value>) -> Map<String, Value> {
    now.iter().filter(|(name, value)| was.get(*name) != Some(value) && !value.is_null()).map(|(name, value)| (name.clone(), value.clone())).collect()
}

/// Read the room's zones and the player's view of them, and hold the camera on it.
pub(super) fn resolve(
    mut editor: ResMut<RoomEditor>,
    mut tools: ResMut<DeveloperTools>,
    primary: PrimaryLiveRoomSpec,
    settings: Option<Res<UserSettings>>,
    ease_looks: Option<Res<ambition_platformer2d::world::scoped_rules::DeclaredRules<CameraEaseTuning>>>,
    players: Query<&ae::BodyKinematics, With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>,
) {
    if !tools.room_editor_visible || !editor.camera.on {
        return;
    }
    let (Some(spec), Some(settings), Some(screen)) = (primary.spec(), settings, editor.screen) else { return };
    let camera = &mut editor.camera;
    camera.take(&spec.camera_zones);
    let (w, h) = settings.video.camera_zoom.base_view();
    camera.lens = Some(StillLens {
        base_view: ae::Vec2::new(w, h),
        viewport_px: ae::Vec2::new(screen.size.x / screen.per_pixel.x, screen.size.y / screen.per_pixel.y),
        aspect_policy: settings.video.camera_aspect,
        framing: settings.video.camera_framing,
        ease_tuning: ambition_platformer2d::world::game_look::look_of_mode(ease_looks.as_deref(), spec.metadata.mode.as_deref()),
        reference_frame: spec.metadata.view_frame.unwrap_or(ae::CameraReferenceFrame::WorldFixed),
        subject_down: None,
    });
    if camera.world.as_ref().is_none_or(|world| world.name != spec.world.name || world.size != spec.world.size) {
        // The rule reads the size and the edges of the room, and none of its geometry.
        camera.world = Some(ae::World { blocks: Default::default(), chains: Default::default(), ..spec.world.clone() });
    }
    camera.policy = spec.metadata.camera_policy.clone();
    if camera.stand_in.is_none() {
        camera.stand_in = players.iter().next().map(|body| Vec2::new(body.pos.x, body.pos.y));
    }
    camera.view = camera.look(&camera.draft);
    if let (true, Some(view)) = (camera.through, &camera.view) {
        tools.camera_look_at = Some(view.center_world);
        tools.camera_look_scale = view.zoom_multiplier;
    }
}

/// Take a handle, an edge or the stand-in, and drag it.
pub(super) fn point(editor: &mut RoomEditor, tools: &mut DeveloperTools, mouse: &ButtonInput<MouseButton>, keys: &ButtonInput<KeyCode>, typing: bool) {
    editor.hovered = None;
    let at = editor.pointer.map(|at| editor.room_point(at));
    let pixel = editor.screen.map_or(1.0, |screen| screen.per_pixel.x);
    let panned = editor.pan.is_some();
    let camera = &mut editor.camera;
    if !typing {
        if keys.just_pressed(KeyCode::KeyV) {
            camera.through = !camera.through;
            if !camera.through {
                tools.camera_look_at = None;
            }
        }
        if keys.just_pressed(KeyCode::Escape) {
            camera.selected = None;
        }
    }
    if panned || keys.just_pressed(KeyCode::Home) {
        camera.through = false;
    }
    if !mouse.pressed(MouseButton::Left) {
        camera.grab = None;
    }
    let Some(at) = at else { return };
    if mouse.just_pressed(MouseButton::Left) {
        camera.grab = camera.take_at(at, pixel);
        if let Some(Grab::Zone { index, .. }) = camera.grab {
            camera.select(index);
        }
    }
    let snap = if keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]) { 1.0 } else { 16.0 };
    match camera.grab {
        Some(Grab::StandIn { offset }) => camera.stand_in = Some(at + offset),
        Some(Grab::Zone { index, sides, start, from }) => {
            if let Some(zone) = camera.draft.get_mut(index) {
                zone.aabb = aabb_of(dragged(from, sides, at - start, snap));
            }
        }
        None => {}
    }
}

impl CameraEdit {
    fn take_at(&self, at: Vec2, pixel: f32) -> Option<Grab> {
        let grab = |index: usize, sides| Grab::Zone { index, sides, start: at, from: rect_of(self.draft[index].aabb) };
        if let Some(index) = self.selected() {
            if let Some(sides) = handle_at(rect_of(self.draft[index].aabb), at, HANDLE_PX * pixel) {
                return Some(grab(index, sides));
            }
        }
        if let Some(stand_in) = self.stand_in {
            let half = (STAND_IN * 0.5).max(Vec2::splat(HANDLE_PX * pixel));
            if (at - stand_in).abs().cmple(half).all() {
                return Some(Grab::StandIn { offset: stand_in - at });
            }
        }
        let area = |index: &usize| rect_of(self.draft[*index].aabb).size().element_product();
        (0..self.draft.len())
            .filter(|index| on_edge(rect_of(self.draft[*index].aabb), at, EDGE_PX * pixel))
            .min_by(|a, b| area(a).total_cmp(&area(b)))
            .map(|index| grab(index, [true; 4]))
    }
}

fn on_edge(rect: Rect, at: Vec2, near: f32) -> bool {
    rect.inflate(near).contains(at) && !(rect.width() > 2.0 * near && rect.height() > 2.0 * near && rect.inflate(-near).contains(at))
}

/// The corners and the middles of the sides, and which sides each one moves.
fn handles(rect: Rect) -> [(Vec2, [bool; 4]); 8] {
    let (a, b, c) = (rect.min, rect.max, rect.center());
    [
        (a, [true, true, false, false]),
        (Vec2::new(b.x, a.y), [false, true, true, false]),
        (b, [false, false, true, true]),
        (Vec2::new(a.x, b.y), [true, false, false, true]),
        (Vec2::new(c.x, a.y), [false, true, false, false]),
        (Vec2::new(b.x, c.y), [false, false, true, false]),
        (Vec2::new(c.x, b.y), [false, false, false, true]),
        (Vec2::new(a.x, c.y), [true, false, false, false]),
    ]
}

fn handle_at(rect: Rect, at: Vec2, near: f32) -> Option<[bool; 4]> {
    handles(rect).into_iter().find(|(place, _)| (at - *place).abs().max_element() <= near).map(|(_, sides)| sides)
}

/// `from` with these sides moved by `by`, on the grid of `snap`. With all four it keeps its size.
fn dragged(from: Rect, sides: [bool; 4], by: Vec2, snap: f32) -> Rect {
    let grid = |v: f32| (v / snap).round() * snap;
    if sides == [true; 4] {
        let min = Vec2::new(grid(from.min.x + by.x), grid(from.min.y + by.y));
        return Rect::from_corners(min, min + from.size());
    }
    let mut to = from;
    if sides[0] { to.min.x = grid(from.min.x + by.x).min(from.max.x - snap); }
    if sides[1] { to.min.y = grid(from.min.y + by.y).min(from.max.y - snap); }
    if sides[2] { to.max.x = grid(from.max.x + by.x).max(from.min.x + snap); }
    if sides[3] { to.max.y = grid(from.max.y + by.y).max(from.min.y + snap); }
    to
}

/// The zones, the selected zone's view box, and what the stand-in sees.
pub(super) fn draw(editor: &RoomEditor, g: &mut bevy::gizmos::GizmoAsset) {
    let camera = &editor.camera;
    let half = editor.room_size * 0.5;
    let to_render = |p: Vec2| Vec2::new(p.x - half.x, half.y - p.y);
    let mut outline = |rect: Rect, color: Color| {
        let corners = [rect.min, Vec2::new(rect.max.x, rect.min.y), rect.max, Vec2::new(rect.min.x, rect.max.y)].map(to_render);
        for n in 0..4 {
            g.line_2d(corners[n], corners[(n + 1) % 4], color);
        }
    };
    let (blue, orange, white) = (Color::srgb(0.35, 0.65, 1.0), Color::srgb(1.0, 0.62, 0.2), Color::WHITE);
    let pixel = editor.screen.map_or(1.0, |screen| screen.per_pixel.x);
    for (index, zone) in camera.draft.iter().enumerate() {
        let area = rect_of(zone.aabb);
        let selected = camera.selected() == Some(index);
        outline(area, if selected { blue } else { blue.with_alpha(0.45) });
        if selected {
            outline(area.inflate(pixel), blue);
            for (place, _) in handles(area) {
                outline(Rect::from_center_half_size(place, Vec2::splat(4.0 * pixel)), white);
            }
            if let Some(bounds) = zone.composition.bounds {
                outline(rect_of(bounds), orange);
            }
        }
    }
    if let Some(view) = &camera.view {
        let (centre, size) = (view.center_world, view.visible_view);
        let rect = Rect::from_center_size(Vec2::new(centre.x, centre.y), Vec2::new(size.x, size.y));
        outline(rect, white);
        outline(rect.inflate(-2.0 * pixel), white.with_alpha(0.5));
    }
    if let Some(at) = camera.stand_in {
        outline(Rect::from_center_size(at, STAND_IN), white);
        let arm = 20.0;
        g.line_2d(to_render(at - Vec2::X * arm), to_render(at + Vec2::X * arm), white);
        g.line_2d(to_render(at - Vec2::Y * arm), to_render(at + Vec2::Y * arm), white);
    }
}

pub(super) fn panel(ui: &mut egui::Ui, editor: &mut RoomEditor) {
    if editor.palette.as_ref().is_some_and(|palette| palette["several_levels"] == true) {
        ui.colored_label(ui.visuals().warn_fg_color, "This room is made of several LDtk levels, and the editor cannot save it. Edit its zones in LDtk.");
        return;
    }
    let known: Option<Vec<String>> = editor.palette.as_ref().and_then(|palette| palette["zone_fields"].as_array())
        .map(|names| names.iter().filter_map(|name| name.as_str().map(str::to_owned)).collect());
    let missing = |names: &[&str]| -> Option<String> {
        let known = known.as_ref()?;
        let absent: Vec<&str> = names.iter().copied().filter(|name| !known.iter().any(|known| known == name)).collect();
        (!absent.is_empty()).then(|| format!("This map does not define {} on a CameraZone", absent.join(", ")))
    };
    let screen = editor.screen;
    let room = editor.room.clone();
    let camera = &mut editor.camera;
    ui.weak("Drag the cross: the white rectangle is what a player there sees. Drag a zone by its edge or its handles (Alt: no grid). V looks through the rectangle, Home goes back.");
    if let Some(policy) = &camera.policy {
        ui.colored_label(ui.visuals().warn_fg_color, format!("This room's camera is {policy}; the rectangle is the default rule."));
    }
    if let Some(view) = &camera.view {
        ui.label(format!("Zone: {} · zoom {:.2} · {:.0} x {:.0}", view.active_camera_zone.as_deref().unwrap_or("none"),
            view.zoom_multiplier, view.visible_view.x, view.visible_view.y));
    }
    let mut through = camera.through;
    if ui.checkbox(&mut through, "Look through it (V)").changed() {
        camera.through = through;
    }
    for index in 0..camera.draft.len() {
        let zone = &camera.draft[index];
        let label = format!("{} · priority {} · zoom {:.2}", zone.id, zone.priority, zone.effective_zoom());
        if ui.selectable_label(camera.selected() == Some(index), label).clicked() {
            camera.select(index);
        }
    }
    if let Some(screen) = screen {
        if ui.button("New zone").on_hover_text("A box round the middle of the screen, over the zones that are there").clicked() {
            let id = camera.free_id(&room);
            let over = camera.draft.iter().filter(|zone| rect_of(zone.aabb).contains(screen.centre)).map(|zone| zone.priority + 1).max();
            let grid = |v: Vec2| (v / 16.0).round() * 16.0;
            let min = grid(screen.centre - screen.size * 0.25);
            let size = grid(screen.size * 0.5).max(Vec2::splat(16.0));
            camera.draft.push(new_zone(id, Rect::from_corners(min, min + size), over.unwrap_or(0)));
            camera.select(camera.draft.len() - 1);
        }
    }
    let Some(index) = camera.selected() else { return };
    ui.separator();
    ui.label(egui::RichText::new(&camera.draft[index].id).strong());
    if let Some(screen) = screen {
        let button = |ui: &mut egui::Ui, text: &str, tip: &str, needs: &[&str]| {
            let lacks = missing(needs);
            let button = ui.add_enabled(lacks.is_none(), egui::Button::new(text));
            match lacks {
                Some(why) => button.on_disabled_hover_text(why).clicked(),
                None => button.on_hover_text(tip).clicked(),
            }
        };
        ui.horizontal_wrapped(|ui| {
            if button(ui, "Use this zoom", "The zoom that the screen has now", &["zoom"]) {
                camera.draft[index].zoom = Some(screen.zoom);
            }
            if button(ui, "Hold this view", "The camera stands still here", &["lock_x", "lock_y", "target_x", "target_y"]) {
                let zone = &mut camera.draft[index];
                zone.zoom = Some(screen.zoom);
                zone.composition.target_x = Some(screen.centre.x.round());
                zone.composition.target_y = Some(screen.centre.y.round());
            }
            if button(ui, "Follow, framed like this", "The player at the cross is where they are on the screen now", &["target_offset_x", "target_offset_y"]) {
                camera.follow_framed(index, screen.centre, screen.zoom);
            }
            if button(ui, "Keep the view inside this", "The view does not go outside what the screen shows now",
                &["view_bounds", "view_bounds_min_x", "view_bounds_min_y", "view_bounds_max_x", "view_bounds_max_y"]) {
                let zone = &mut camera.draft[index];
                zone.composition.bounds = Some(aabb_of(Rect::from_center_size(screen.centre.round(), screen.size.round())));
                zone.clamp_mode = CameraClampMode::ZoneBounds;
            }
        });
    }
    if !camera.note.is_empty() {
        ui.colored_label(ui.visuals().warn_fg_color, &camera.note);
    }
    let zone = &mut camera.draft[index];
    let can = |name: &str| missing(&[name]).is_none();
    egui::Grid::new("room_editor_camera").num_columns(2).striped(true).show(ui, |ui| {
        ui.label("zoom");
        ui.horizontal(|ui| {
            let mut zoom = zone.zoom.unwrap_or(CameraZoneSpec::LEGACY_BREATH_ZOOM);
            if ui.add(egui::DragValue::new(&mut zoom).speed(0.01).range(1.0..=16.0).clamp_existing_to_range(false)).changed() {
                zone.zoom = Some(zoom);
            }
            if zone.zoom != Some(zone.effective_zoom()) {
                ui.weak(format!("the game uses {:.2}", zone.effective_zoom()));
            }
        });
        ui.end_row();
        ui.label("priority");
        ui.add(egui::DragValue::new(&mut zone.priority));
        ui.end_row();
        ui.label("offset");
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut zone.target_offset.x));
            ui.add(egui::DragValue::new(&mut zone.target_offset.y));
        });
        ui.end_row();
        ui.label("clamp");
        egui::ComboBox::from_id_salt("room_editor_clamp").selected_text(clamp_word(zone.clamp_mode)).show_ui(ui, |ui| {
            for mode in [CameraClampMode::RoomBounds, CameraClampMode::ZoneBounds, CameraClampMode::None] {
                ui.selectable_value(&mut zone.clamp_mode, mode, clamp_word(mode));
            }
        });
        ui.end_row();
        if can("selection") {
            ui.label("selection");
            egui::ComboBox::from_id_salt("room_editor_selection").selected_text(selection_word(zone.composition.selection)).show_ui(ui, |ui| {
                for word in [CameraRegionSelection::Exclusive, CameraRegionSelection::BlendX, CameraRegionSelection::BlendY, CameraRegionSelection::BlendEdge] {
                    ui.selectable_value(&mut zone.composition.selection, word, selection_word(word));
                }
            });
            ui.end_row();
        }
        if can("blend_width") {
            ui.label("blend width");
            ui.add(egui::DragValue::new(&mut zone.composition.blend_width).range(1.0..=4096.0));
            ui.end_row();
        }
        if can("tracking") {
            ui.label("tracking");
            egui::ComboBox::from_id_salt("room_editor_tracking").selected_text(tracking_word(zone.composition.tracking)).show_ui(ui, |ui| {
                for word in [CameraTracking::Follow, CameraTracking::Grounded] {
                    ui.selectable_value(&mut zone.composition.tracking, word, tracking_word(word));
                }
            });
            ui.end_row();
        }
    });
    let held = zone.composition.target_x.is_some() || zone.composition.target_y.is_some();
    ui.horizontal(|ui| {
        if held && ui.button("Let it follow again").clicked() {
            zone.composition.target_x = None;
            zone.composition.target_y = None;
        }
        if zone.composition.bounds.is_some() && ui.button("No view box").clicked() {
            zone.composition.bounds = None;
            zone.clamp_mode = CameraClampMode::RoomBounds;
        }
    });
    if ui.button("Remove this zone").clicked() {
        camera.draft.remove(index);
        camera.selected = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit() -> CameraEdit {
        let zone = |id: &str, area| new_zone(id.into(), area, 0);
        let zones = vec![zone("wide", Rect::new(0.0, 0.0, 1600.0, 800.0)), zone("hall", Rect::new(320.0, 160.0, 960.0, 480.0))];
        CameraEdit { draft: zones.clone(), saved: zones, ..Default::default() }
    }

    #[test]
    fn a_click_inside_a_zone_takes_nothing_and_one_on_its_edge_takes_the_smallest() {
        let camera = edit();
        assert!(camera.take_at(Vec2::new(600.0, 300.0), 1.0).is_none());
        assert!(matches!(camera.take_at(Vec2::new(322.0, 300.0), 1.0), Some(Grab::Zone { index: 1, sides: [true, true, true, true], .. })));
        let camera = CameraEdit { selected: Some("hall".into()), ..camera };
        assert!(matches!(camera.take_at(Vec2::new(958.0, 478.0), 1.0), Some(Grab::Zone { index: 1, sides: [false, false, true, true], .. })));
    }

    #[test]
    fn a_drag_keeps_to_the_grid_and_never_turns_a_box_inside_out() {
        let from = Rect::new(320.0, 160.0, 960.0, 480.0);
        assert_eq!(dragged(from, [true; 4], Vec2::new(23.0, -7.0), 16.0), Rect::new(336.0, 160.0, 976.0, 480.0));
        assert_eq!(dragged(from, [false, false, true, false], Vec2::new(-5000.0, 0.0), 16.0), Rect::new(320.0, 160.0, 336.0, 480.0));
    }

    /// One Save says only what changed, and a zone that is new says all it needs.
    #[test]
    fn a_save_holds_what_changed_and_no_more() {
        let mut camera = edit();
        assert!(camera.ops().is_empty());
        camera.draft[1].zoom = Some(1.5);
        camera.draft[1].aabb = aabb_of(Rect::new(320.0, 160.0, 1280.0, 480.0));
        camera.draft.push(new_zone("room_camera_1".into(), Rect::new(0.0, 0.0, 64.0, 32.0), 3));
        camera.draft.remove(0);
        let ops = camera.ops();
        assert_eq!(ops[0], json!({"op": "move_prop", "id": "hall", "dx": 0.0, "dy": 0.0, "size": [960.0, 320.0]}));
        assert_eq!(ops[1], json!({"op": "set_prop", "id": "hall", "fields": {"zoom": 1.5}}));
        assert_eq!(ops[2]["entity"]["fields"], json!({"id": "room_camera_1", "name": "room_camera_1", "zoom": 1.0, "priority": 3}));
        assert_eq!(ops[3], json!({"op": "remove_prop", "id": "wide"}));
        camera.discard();
        assert!(camera.ops().is_empty());
    }

    #[test]
    fn a_new_zone_that_is_given_up_is_not_selected() {
        let mut camera = edit();
        let id = camera.free_id("room");
        camera.draft.push(new_zone(id, Rect::new(0.0, 0.0, 64.0, 32.0), 0));
        camera.select(2);
        assert_eq!(camera.selected(), Some(2));
        camera.discard();
        assert_eq!(camera.selected(), None);
    }

    /// Else the new zone is saved as an edit of the old one.
    #[test]
    fn a_new_zone_does_not_take_the_id_of_one_that_was_just_removed() {
        let mut camera = edit();
        camera.saved.push(new_zone("room_camera_1".into(), Rect::new(0.0, 0.0, 64.0, 32.0), 0));
        assert_eq!(camera.free_id("room"), "room_camera_2");
    }
}
