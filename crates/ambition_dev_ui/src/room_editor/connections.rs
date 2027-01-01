//! An exit of the room, and the room behind it: where the two rooms meet, the
//! way back, and a button that goes through.
use super::*;
use ambition_platformer2d::platformer::lifecycle::SessionWorldRef;
use ambition_platformer2d::world::rooms::{LiveRoomDefinition, LoadingZone, LoadingZoneActivation, RoomSet, RoomSpec};

/// A room is beside this one when the map has the two zones this near, in px.
const BESIDE: f32 = 160.0;
/// How often the exits are read again.
const AGAIN: Duration = Duration::from_millis(500);

/// How far out the view goes to show the two rooms.
const BOTH: f32 = 2.0;

/// What the map says about one exit.
pub(super) struct Exit {
    id: String,
    name: String,
    /// The room and the zone it leads to. `None`: it only takes arrivals.
    to: Option<(String, String)>,
    /// What an author has to know.
    facts: Vec<String>,
    /// What a player would meet as a defect.
    troubles: Vec<String>,
}

/// The room behind the exit that is selected, in the render space of this room.
struct Beyond {
    bounds: Rect,
    solid: Vec<Rect>,
    ledges: Vec<Rect>,
    zone: Rect,
    /// The middle of this room's zone, as the files have it.
    home: Vec2,
    side: bool,
}

#[derive(Default)]
pub(super) struct Connections {
    exits: Vec<Exit>,
    beyond: Option<Beyond>,
    read: Option<(String, Option<String>, std::time::Instant)>,
    /// The zone where the player arrives, to select it there.
    arrive: Option<(String, String)>,
    go: Option<String>,
    /// Show the seam with the two rooms.
    show: bool,
}

fn min_max(aabb: ae::Aabb) -> (Vec2, Vec2) {
    (Vec2::new(aabb.min.x, aabb.min.y), Vec2::new(aabb.max.x, aabb.max.y))
}

/// Where the far room is, in the pixels of this one.
fn beside(here: &RoomSpec, zone: &LoadingZone, far: &RoomSpec, far_zone: &LoadingZone) -> Option<Vec2> {
    let (a, b) = (here.metadata.map_origin?, far.metadata.map_origin?);
    let by = Vec2::new((b[0] - a[0]) as f32, (b[1] - a[1]) as f32);
    let ((min, max), (far_min, far_max)) = (min_max(zone.aabb), min_max(far_zone.aabb));
    let apart = (far_min + by - max).max(min - far_max - by).max(Vec2::ZERO);
    (apart.max_element() <= BESIDE).then_some(by)
}

fn read_exit(rooms: &RoomSet, room: &LiveRoomDefinition, zone: &LoadingZone) -> Exit {
    let mut exit = Exit {
        id: zone.id.clone(),
        name: if zone.name.is_empty() { zone.id.clone() } else { zone.name.clone() },
        to: None, facts: Vec::new(), troubles: Vec::new(),
    };
    let Some(out) = room.exit_through(&zone.id) else {
        exit.facts.push("A player can arrive here. It leads to no room.".into());
        return exit;
    };
    exit.to = Some((out.to_room.clone(), out.to_zone.clone()));
    let Ok(far) = rooms.resolve(&out.to_room) else {
        exit.troubles.push(format!("There is no room {}.", out.to_room));
        return exit;
    };
    let Some(way) = rooms.transition_through(room, &zone.id) else {
        exit.troubles.push(format!("{} has no zone {}.", out.to_room, out.to_zone));
        return exit;
    };
    let back = far.exit_through(&out.to_zone);
    exit.facts.push(match back {
        Some(back) if back.to_room == room.id() && back.to_zone == zone.id => "The way back comes out here.".into(),
        Some(back) if back.to_room == room.id() => format!("The way back comes out at {}.", back.to_zone),
        Some(back) => format!("One way: its far side leads on to {}.", back.to_room),
        None => "One way: its far side leads to no room.".into(),
    });
    let far_zone = far.spec().loading_zones.iter().find(|other| other.id == way.target_zone);
    if let Some(far_zone) = far_zone.filter(|far| zone.activation == LoadingZoneActivation::EdgeExit && far.activation == zone.activation) {
        if let Some(by) = beside(room.spec(), zone, far.spec(), far_zone) {
            let off = if zone.is_side_exit() { far_zone.aabb.max.y + by.y - zone.aabb.max.y } else { (far_zone.aabb.min.x + far_zone.aabb.max.x - zone.aabb.min.x - zone.aabb.max.x) * 0.5 + by.x };
            let (more, less) = if zone.is_side_exit() { ("lower", "higher") } else { ("to the right", "to the left") };
            if off.abs() < 1.0 { exit.facts.push("The two sides meet on the map.".into()); }
            else { exit.troubles.push(format!("The far side is {:.0} px {}.", off.abs(), if off > 0.0 { more } else { less })); }
        } else {
            exit.facts.push("The rooms are not beside each other on the map.".into());
        }
    }
    exit
}

/// The room behind a side exit, where a player who walks on finds it. A door
/// leads to a place of its own, so its room is not drawn.
fn read_beyond(rooms: &RoomSet, room: &LiveRoomDefinition, zone: &LoadingZone) -> Option<Beyond> {
    if zone.activation != LoadingZoneActivation::EdgeExit { return None; }
    let way = rooms.transition_through(room, &zone.id)?;
    let far = way.target.spec();
    let far_zone = far.loading_zones.iter().find(|other| other.id == way.target_zone)?;
    let half = Vec2::new(room.spec().world.size.x, room.spec().world.size.y) * 0.5;
    let ((min, max), (far_min, far_max)) = (min_max(zone.aabb), min_max(far_zone.aabb));
    let middle = (min + max) * 0.5;
    let size = Vec2::new(far.world.size.x, far.world.size.y);
    let side = zone.is_side_exit();
    let by = beside(room.spec(), zone, far, far_zone).unwrap_or_else(|| if side {
        Vec2::new(if middle.x < half.x { -size.x } else { half.x * 2.0 }, max.y - far_max.y)
    } else {
        Vec2::new(middle.x - (far_min.x + far_max.x) * 0.5, if middle.y < half.y { -size.y } else { half.y * 2.0 })
    });
    let place = |min: Vec2, max: Vec2| Rect::from_corners((min + by - half) * Vec2::new(1.0, -1.0), (max + by - half) * Vec2::new(1.0, -1.0));
    let of = |wanted: fn(ae::BlockKind) -> bool| far.world.blocks.iter().filter(|block| wanted(block.kind))
        .map(|block| { let (min, max) = min_max(block.aabb); place(min, max) }).collect();
    Some(Beyond {
        bounds: place(Vec2::ZERO, size),
        solid: of(ae::collision_semantics::is_full_collision_surface),
        ledges: of(|kind| matches!(kind, ae::BlockKind::OneWay)),
        zone: place(far_min, far_max),
        home: (middle - half) * Vec2::new(1.0, -1.0),
        side,
    })
}

pub(super) fn observe(mut editor: ResMut<RoomEditor>, rooms: Option<SessionWorldRef<RoomSet>>, mut jump: ResMut<crate::room_jump::RoomJump>, mut tools: ResMut<DeveloperTools>) {
    let Some(rooms) = rooms else { return };
    let editor = &mut *editor;
    if let Some(zone) = editor.connections.go.take() {
        editor.connections.arrive = editor.connections.exits.iter().find(|exit| exit.id == zone).and_then(|exit| exit.to.clone());
        jump.go_through(&editor.address, &zone);
        tools.camera_look_at = None;
    }
    if let Some((_, zone)) = editor.connections.arrive.take_if(|(room, _)| *room == editor.address) {
        editor.select(Some((Kind::Door, zone)));
    }
    if std::mem::take(&mut editor.connections.show) {
        let here = editor.selected.as_ref().and_then(|key| editor.find(key)).map(|object| object.rect);
        // The floor is at the foot of a side exit, which can be as high as the room.
        if let Some(at) = here.map(|rect| editor.room_point(Vec2::new(rect.center().x, (rect.min.y + 250.0).min(rect.center().y)))) {
            // The panel covers the left of the view.
            let wide = editor.screen.map_or(0.0, |screen| screen.size.x / screen.zoom.max(0.1)) * BOTH;
            tools.camera_look_at = Some(ae::Vec2::new(at.x - wide * 0.12, at.y));
            tools.camera_look_scale = BOTH;
        }
    }
    let door = editor.selected.as_ref().filter(|(kind, _)| *kind == Kind::Door && editor.also.is_empty()).map(|(_, id)| id.clone());
    let fresh = editor.connections.read.as_ref().is_some_and(|(room, was, at)| *room == editor.address && *was == door && at.elapsed() < AGAIN);
    if fresh { return; }
    let Ok(room) = rooms.resolve(&editor.address) else { return };
    let zones = &room.spec().loading_zones;
    editor.connections.exits = zones.iter().map(|zone| read_exit(&rooms, &room, zone)).collect();
    editor.connections.beyond = door.as_ref().and_then(|id| zones.iter().find(|zone| zone.id == *id)).and_then(|zone| read_beyond(&rooms, &room, zone));
    editor.connections.read = Some((editor.address.clone(), door, std::time::Instant::now()));
}

/// What the panel says about the door that is selected.
pub(super) fn info(ui: &mut egui::Ui, editor: &mut RoomEditor, id: &str) {
    let busy = editor.pending.is_some();
    let Some(exit) = editor.connections.exits.iter().find(|exit| exit.id == id) else { return };
    if let Some((room, zone)) = &exit.to { ui.label(format!("Leads to {} · {zone}", short(room))).on_hover_text(room); }
    for fact in &exit.facts { ui.weak(fact); }
    for trouble in &exit.troubles { ui.colored_label(ui.visuals().warn_fg_color, trouble); }
    let goes = exit.to.is_some();
    if editor.connections.beyond.is_some() && ui.button("Show both rooms").on_hover_text("The ground of the other room is drawn in lines. Home goes back to the player.").clicked() {
        editor.connections.show = true;
    }
    if goes && ui.add_enabled(!busy, egui::Button::new("Go through")).on_hover_text("The player goes to the other side, and its exit is selected there. Press it again to come back. Your edits wait here.").clicked() {
        editor.connections.go = Some(id.to_owned());
    }
}

/// Each exit of the room, those with a defect first.
pub(super) fn list(ui: &mut egui::Ui, editor: &mut RoomEditor) {
    let exits = &editor.connections.exits;
    if exits.is_empty() { return; }
    let wrong = exits.iter().filter(|exit| !exit.troubles.is_empty()).count();
    let title = if wrong == 0 { format!("Exits ({})", exits.len()) } else { format!("Exits ({}, {wrong} to look at)", exits.len()) };
    let mut chosen = None;
    egui::CollapsingHeader::new(title).id_salt("room_editor_exits").show(ui, |ui| {
        let mut rows: Vec<&Exit> = exits.iter().collect();
        rows.sort_by_key(|exit| exit.troubles.is_empty());
        for exit in rows {
            let to = exit.to.as_ref().map_or_else(|| "arrivals only".to_owned(), |(room, _)| short(room));
            let mut text = egui::RichText::new(format!("{} → {to}", exit.name));
            if !exit.troubles.is_empty() { text = text.color(ui.visuals().warn_fg_color); }
            let row = ui.selectable_label(false, text);
            if row.clicked() { chosen = Some(exit.id.clone()); }
            row.on_hover_text(exit.troubles.iter().chain(&exit.facts).cloned().collect::<Vec<_>>().join("\n"));
        }
    });
    if let Some(id) = chosen {
        let key = (Kind::Door, id);
        editor.connections.show = editor.find(&key).is_some_and(|object| object.art == EDGE_EXIT);
        if !editor.connections.show { editor.look = editor.find(&key).map(|object| editor.room_point(object.rect.center())); }
        editor.select(Some(key));
    }
}

pub(super) fn draw(editor: &RoomEditor, g: &mut bevy::gizmos::GizmoAsset) {
    let Some(beyond) = &editor.connections.beyond else { return };
    let Some(here) = editor.selected.as_ref().and_then(|key| editor.find(key)) else { return };
    let mut line = |rect: Rect, colour: Color| {
        let (a, b) = (rect.min, rect.max);
        for (from, to) in [(a, Vec2::new(b.x, a.y)), (Vec2::new(b.x, a.y), b), (b, Vec2::new(a.x, b.y)), (Vec2::new(a.x, b.y), a)] { g.line_2d(from, to, colour); }
    };
    line(beyond.bounds, Color::srgba(1.0, 0.85, 0.4, 0.9));
    for rect in &beyond.solid { line(*rect, Color::srgba(0.45, 0.65, 1.0, 0.7)); }
    for rect in &beyond.ledges { line(*rect, Color::srgba(1.0, 0.55, 0.8, 0.7)); }
    // The far zone moves with this one, along the side of the room.
    let moved = (here.rect.center() - beyond.home) * if beyond.side { Vec2::Y } else { Vec2::X };
    line(Rect::from_center_size(beyond.zone.center() + moved, beyond.zone.size()), Color::srgb(0.5, 1.0, 0.6));
}
