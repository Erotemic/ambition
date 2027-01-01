//! Select source instances even when the running room has no picture for them.
use super::*;
use serde_json::{json, Value};

#[derive(Default, Copy, Clone, PartialEq, Eq)]
pub(super) enum Focus {
    #[default]
    Scene,
    Platforms,
    Lighting,
    Sound,
    Residents,
    Encounter,
    All,
}

impl Focus {
    fn accepts(self, kind: &str) -> bool {
        match self {
            Self::Scene => false,
            Self::Platforms => matches!(
                kind,
                "OneWayPlatform" | "MovingPlatform" | "BreakablePlatform" | "KinematicPath"
            ),
            Self::Sound => kind == "SoundSource",
            Self::Lighting => kind == "LightSource",
            Self::Residents => matches!(kind, "NpcSpawn" | "DebugLabel"),
            Self::Encounter => matches!(kind, "EnemySpawn" | "BossSpawn" | "EncounterTrigger"),
            Self::All => true,
        }
    }
}

#[derive(serde::Deserialize)]
pub(super) struct Instance {
    pub(super) iid: String,
    kind: String,
    layer: String,
    level: String,
    name: String,
    id: String,
    at: [f32; 2],
    pivot: [f32; 2],
    size: [f32; 2],
    offset: [i32; 2],
    path: String,
    speed: Option<f32>,
    sweep: Option<f32>,
    /// Where a moving platform goes, and what a move of it takes along.
    #[serde(default)]
    route: Option<Route>,
    #[serde(default)]
    along: Vec<String>,
    /// What a `DebugLabel` says, and the prop that it is written on.
    #[serde(default)]
    pub(super) text: String,
    #[serde(default)]
    pub(super) sign: String,
}

/// The way of the middle of a platform, in room pixels.
#[derive(serde::Deserialize)]
struct Route {
    points: Vec<[f32; 2]>,
    closed: bool,
    /// The object whose fields say it: a path, or the platform itself.
    of: String,
    /// The axes that a point can move on.
    free: String,
    /// The first point can move. Without it, the first point is the box.
    #[serde(default = "yes")]
    first: bool,
}

fn yes() -> bool {
    true
}

/// A drag of one point of a route, and of the points of other routes at the
/// same place: several trays go along one track, and each has a copy of it.
pub(super) struct PointDrag {
    /// Each point, and how far the draft had moved it.
    points: Vec<(String, usize, Vec2)>,
    free: Vec2,
    start: Vec2,
    at: Vec2,
    from: draft::Changes,
}

impl Instance {
    pub(super) fn mark(&self) -> Option<&str> {
        (self.kind == "DebugLabel" && !self.name.is_empty()).then_some(&self.name)
    }
    pub(super) fn center(&self, half: Vec2) -> Vec2 {
        self.object(half).rect.center()
    }

    fn movable(&self) -> bool {
        // An exit has a pair in another room, so it moves as a door of the scene.
        self.offset == [0, 0] && self.kind != "LoadingZone"
    }

    /// A thing that the player sees in the room, so the scene has it too. Zones
    /// and volumes would take the clicks of all that is in them.
    fn in_scene(&self) -> bool {
        matches!(
            self.kind.as_str(),
            "ShrineSpawn" | "Switch" | "ChestSpawn" | "PickupSpawn" | "GroundItem" | "PortalGunSpawn" | "Portal"
                | "MovingPlatform" | "BreakablePlatform" | "LockWall" | "ReboundPad" | "PogoOrb" | "BreakablePogoOrb"
                | "MaryOBlock" | "MaryOPipe" | "HazardBlock" | "BossSpawn"
        )
    }
    pub(super) fn object(&self, half: Vec2) -> Object {
        let min =
            Vec2::from_array(self.at) - Vec2::from_array(self.pivot) * Vec2::from_array(self.size);
        let size = Vec2::from_array(self.size);
        let center = (min + size * 0.5 - half) * Vec2::new(1., -1.);
        Object {
            kind: Kind::Source,
            id: self.iid.clone(),
            label: if self.text.is_empty() {
                format!("{} · {} {} · {}", self.kind, self.name, self.id, self.layer)
            } else {
                format!("“{}” · text {}", self.text, self.name)
            },
            band: Band::Play,
            rank: (2., 0, 0),
            rect: Rect::from_center_size(center, size),
            scale: 1.,
            cover: Vec::new(),
            live: None,
            flip: false,
            entity: None,
            at: Vec2::ZERO,
            art: self.kind.clone(),
            depth: 0.,
        }
    }
}

impl RoomEditor {
    /// Whether the way of this object is on the screen at full strength.
    fn shows_route(&self, item: &Instance, chosen: &[draft::Key]) -> bool {
        chosen.iter().any(|(_, id)| *id == item.iid || item.along.contains(id))
    }

    /// The points of a route, as the draft has them (room pixels).
    fn way(&self, item: &Instance, route: &Route) -> Vec<Vec2> {
        let by = self.draft_shift(std::iter::once(&item.iid).chain(&item.along));
        route.points.iter().enumerate().map(|(n, at)| Vec2::from_array(*at) + by + self.draft.point(&route.of, n)).collect()
    }

    /// Drag one point of a route that is shown. Returns whether the pointer is busy with it.
    pub(super) fn drag_point(&mut self, mouse: &ButtonInput<MouseButton>, fine: bool, alone: bool) -> bool {
        let at = self.pointer.map(|at| self.room_point(at));
        if let Some(drag) = self.point_drag.take() {
            if !mouse.pressed(MouseButton::Left) {
                self.draft.step(drag.from);
                self.tell_draft();
                return true;
            }
            if let Some(at) = at {
                let step = if fine { 1.0 } else { 16.0 };
                let by = ((at - drag.start) / step).round() * step * drag.free;
                for (of, index, was) in &drag.points { self.draft.set_point(of, *index, *was + by); }
                let to = drag.at + by;
                self.status = format!("{} at {:.0}, {:.0}. Alt: 1 px. Shift: one route only.", match drag.points.len() { 1 => "Point".to_owned(), n => format!("Points of {n} routes") }, to.x, to.y);
            }
            self.point_drag = Some(drag);
            return true;
        }
        let Some(at) = at.filter(|_| mouse.just_pressed(MouseButton::Left)) else { return false };
        let reach = 9.0 * self.screen.map_or(1.0, |screen| screen.per_pixel.x).max(0.5);
        let chosen = self.chosen();
        let shown: Vec<(&Route, usize, Vec2)> = self.instances.iter().filter(|item| self.focus == Focus::Platforms || self.shows_route(item, &chosen))
            .filter_map(|item| Some((item, item.route.as_ref()?)))
            .flat_map(|(item, route)| self.way(item, route).into_iter().enumerate().skip(usize::from(!route.first)).map(move |(n, point)| (route, n, point)))
            .filter(|(.., point)| point.distance(at) <= reach)
            .collect();
        let near = shown.iter().min_by(|a, b| a.2.distance(at).total_cmp(&b.2.distance(at)));
        let Some(&(route, index, point)) = near else { return false };
        let mut points = vec![(route.of.clone(), index, self.draft.point(&route.of, index))];
        for (other, n, at) in shown.iter().filter(|(other, ..)| !alone && other.free == route.free) {
            // A path is the route of itself and of its platform.
            if at.distance(point) < 0.5 && !points.iter().any(|(of, index, _)| *of == other.of && index == n) {
                points.push((other.of.clone(), *n, self.draft.point(&other.of, *n)));
            }
        }
        let free = Vec2::new(f32::from(route.free.contains('x')), f32::from(route.free.contains('y')));
        self.point_drag = Some(PointDrag {
            points, free, start: at, at: point, from: self.draft.now(),
        });
        true
    }

    /// Ctrl and a click: take out the point of a path under the pointer, or put
    /// one on its line. It is written at once: a draft names points by number.
    pub(super) fn reshape(&mut self, mouse: &ButtonInput<MouseButton>, alone: bool) -> bool {
        let Some(at) = self.pointer.map(|at| self.room_point(at)).filter(|_| mouse.just_pressed(MouseButton::Left)) else { return false };
        let reach = 9.0 * self.screen.map_or(1.0, |screen| screen.per_pixel.x).max(0.5);
        let chosen = self.chosen();
        // Each path once, with its points.
        let mut ways: std::collections::BTreeMap<&str, (Vec<Vec2>, bool)> = Default::default();
        for item in self.instances.iter().filter(|item| self.focus == Focus::Platforms || self.shows_route(item, &chosen)) {
            let Some(route) = item.route.as_ref().filter(|route| route.free == "xy") else { continue };
            ways.entry(&route.of).or_insert_with(|| (self.way(item, route), route.closed));
        }
        let near_point = |way: &[Vec2], at: Vec2| way.iter().position(|point| point.distance(at) <= reach);
        let near_line = |(way, closed): &(Vec<Vec2>, bool), at: Vec2| {
            (0..way.len() - usize::from(!closed)).find_map(|n| {
                let (a, b) = (way[n], way[(n + 1) % way.len()]);
                let along = ((at - a).dot(b - a) / (b - a).length_squared().max(1.0)).clamp(0.0, 1.0);
                let on = a.lerp(b, along);
                (on.distance(at) <= reach).then_some((n, on))
            })
        };
        let mut ops = Vec::new();
        let hit = ways.values().find_map(|(way, _)| near_point(way, at).map(|n| way[n]));
        for (of, way) in &ways {
            if !ops.is_empty() && alone { break; }
            if let Some(point) = hit {
                if let Some(n) = way.0.iter().position(|other| other.distance(point) < 0.5) {
                    ops.push(json!({"op": "drop_point", "iid": of, "index": n}));
                }
            } else if let Some((n, on)) = near_line(way, at) {
                let by = (on - way.0[n]).round();
                ops.push(json!({"op": "add_point", "iid": of, "after": n, "dx": by.x as i64, "dy": by.y as i64}));
            }
        }
        if ops.is_empty() { return false; }
        if self.draft.is_empty() {
            self.send("apply", Value::Array(ops));
        } else {
            self.status = "Save or discard first: a new point changes the numbers of the others.".into();
        }
        true
    }

    pub(super) fn sources(&mut self) {
        let half = self.room_size * 0.5;
        self.objects.extend(
            self.instances
                .iter()
                .filter(|i| self.focus.accepts(&i.kind))
                .map(|i| i.object(half)),
        );
    }
    /// The things of the scene that the running room has no list of: a shrine, a
    /// portal, a platform that moves.
    pub(super) fn scene_sources(&mut self) {
        let half = self.room_size * 0.5;
        let listed: std::collections::HashSet<&str> = self.objects.iter().map(|o| o.id.as_str()).collect();
        let more: Vec<Object> = self.instances.iter()
            .filter(|i| !listed.contains(i.iid.as_str()) && (i.in_scene() || self.is_held(&i.iid)))
            .map(|i| i.object(half)).collect();
        self.objects.extend(more);
    }
    /// The objects of the map inside a box that the scene does not list: zones,
    /// lights, texts. A text on a sign goes with the sign.
    pub(super) fn unlisted_in(&self, area: Rect) -> Vec<draft::Key> {
        let half = self.room_size * 0.5;
        let listed: std::collections::HashSet<&str> = self.objects.iter().map(|o| o.id.as_str()).collect();
        self.instances.iter().filter(|i| i.movable() && i.sign.is_empty() && !listed.contains(i.iid.as_str()) && !listed.contains(i.id.as_str()))
            .filter(|i| { let rect = i.object(half).rect; area.contains(rect.min) && area.contains(rect.max) })
            .map(|i| (Kind::Source, i.iid.clone())).collect()
    }
    pub(super) fn can_move(&self, id: &str) -> bool {
        self.instances.iter().any(|i| i.iid == id && i.movable())
    }
    pub(super) fn can_copy(&self, id: &str) -> bool {
        self.instances.iter().any(|i| {
            i.iid == id
                && i.movable()
                // Others find a platform and its path by name, and a room has one start.
                && !matches!(i.kind.as_str(), "MovingPlatform" | "KinematicPath" | "PlayerStart")
        })
    }
    /// What a move of this object takes along: the route of a platform, its
    /// riders and its picture.
    pub(super) fn along(&self, key: &draft::Key) -> Vec<draft::Key> {
        let Some(instance) = self.instances.iter().find(|i| i.iid == key.1) else { return Vec::new() };
        instance.along.iter().filter_map(|iid| {
            // An object can be in the list twice: as its picture, and as its source.
            self.objects.iter().filter(|o| o.id == *iid && o.kind != Kind::Card)
                .min_by_key(|o| o.kind == Kind::Source).map(|o| (o.kind, o.id.clone()))
        }).collect()
    }

    pub(super) fn ledge(&self, end: Vec2) -> Option<[i32; 4]> {
        let a = self.room_point(self.paint_start?).round();
        let b = self
            .room_point(end)
            .round()
            .clamp(Vec2::ZERO, self.room_size);
        let h = self.palette.as_ref()?["definitions"]["OneWayPlatform"]["size"][1].as_i64()? as i32;
        let w = (b.x - a.x).abs() as i32;
        (w > 0
            && a.x >= 0.
            && a.x <= self.room_size.x
            && a.y >= 0.
            && a.y + h as f32 <= self.room_size.y)
            .then_some([a.x.min(b.x) as i32, a.y as i32, w, h])
    }
}

pub(super) fn panel(ui: &mut egui::Ui, e: &mut RoomEditor) {
    let Some(p) = e.palette.as_ref() else { return };
    let was = e.focus;
    ui.horizontal_wrapped(|ui| {
        for (focus, name) in [
            (Focus::Scene, "Scene"),
            (Focus::Platforms, "Platforms"),
            (Focus::Lighting, "Lighting"),
            (Focus::Sound, "Soundscape"),
            (Focus::Residents, "NPCs and marks"),
            (Focus::Encounter, "Encounters"),
            (Focus::All, "All LDtk entities"),
        ] {
            ui.selectable_value(&mut e.focus, focus, name);
        }
    });
    if was != e.focus {
        (e.selected, e.also) = (None, Vec::new());
        e.drag = None;
        e.hovered = None;
        e.mode = Mode::Select;
        e.paint_start = None;
    }
    if e.focus != Focus::Scene {
        ui.weak("Source positions · Tab cycles overlaps · Scene returns to runtime objects");
    }
    let definitions = &p["definitions"];
    if e.focus == Focus::Platforms && definitions["OneWayPlatform"].is_object() {
        if ui
            .selectable_label(e.mode == Mode::Ledge, "Drag the top of a new one-way ledge")
            .clicked()
        {
            e.mode = Mode::Ledge;
            e.paint_start = None;
        }
    }
    if e.focus == Focus::Lighting && e.lights_hidden {
        ui.colored_label(ui.visuals().warn_fg_color, "This visual quality draws no placed light. Set it to High to see them.");
    }
    if e.focus == Focus::Lighting
        && definitions["LightSource"].is_object()
        && ui.button("Place a light").clicked()
    {
        e.mode = Mode::Place {
            add: AddKind::Source,
            what: "LightSource".into(),
        };
    }
    if e.focus == Focus::Encounter {
        ui.horizontal(|ui| {
            for (kind, label) in [
                ("EnemySpawn", "Place enemy"),
                ("EncounterTrigger", "Place trigger"),
            ] {
                if definitions[kind].is_object() && ui.button(label).clicked() {
                    e.mode = Mode::Place {
                        add: AddKind::Source,
                        what: kind.into(),
                    };
                }
            }
        });
    }
    if let Some(rows) = p["scenery"].as_array() {
        ui.collapsing("Scenery sources", |ui| {
            for row in rows {
                ui.label(format!(
                    "{} · {} cards · {}",
                    row["level"].as_str().unwrap_or_default(),
                    row["cards"],
                    row["recipe"].as_str().unwrap_or("No recipe binding")
                ));
                if let Some(rooms) = row["rooms"].as_array() {
                    ui.label(format!("{} rooms", rooms.len())).on_hover_text(
                        rooms
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", "),
                    );
                }
            }
        });
    }
    if e.focus == Focus::Sound {
        sound::panel(ui, e);
    }
}

/// Draw where the platforms go: each of them in the Platforms list, else
/// those that are selected.
pub(super) fn draw(e: &RoomEditor, g: &mut bevy::gizmos::GizmoAsset) {
    let half = e.room_size * 0.5;
    let chosen = e.chosen();
    for item in &e.instances {
        let Some(route) = &item.route else { continue };
        let strong = e.shows_route(item, &chosen);
        if !strong && e.focus != Focus::Platforms {
            continue;
        }
        let colour = Color::srgba(0.35, 0.85, 1., if strong { 1. } else { 0.4 });
        let way: Vec<Vec2> = e.way(item, route).into_iter().map(|p| (p - half) * Vec2::new(1., -1.)).collect();
        let back = way.last().copied().zip(way.first().copied()).filter(|_| route.closed);
        for (a, b) in way.windows(2).map(|w| (w[0], w[1])).chain(back) {
            g.line_2d(a, b, colour);
        }
        for p in &way {
            g.line_2d(*p - Vec2::splat(5.), *p + Vec2::splat(5.), colour);
            g.line_2d(*p + Vec2::new(-5., 5.), *p + Vec2::new(5., -5.), colour);
        }
        // Where the box is at each end, so that an author sees what it meets.
        if strong && !route.closed && item.kind == "MovingPlatform" {
            for end in [way.first(), way.last()].into_iter().flatten() {
                let [w, h] = item.size.map(|v| v * 0.5);
                let corners = [Vec2::new(-w, -h), Vec2::new(w, -h), Vec2::new(w, h), Vec2::new(-w, h)].map(|c| *end + c);
                for i in 0..4 {
                    g.line_2d(corners[i], corners[(i + 1) % 4], colour.with_alpha(0.6));
                }
            }
        }
    }
}

pub(super) fn place(editor: &RoomEditor, what: &str, point: Vec2) -> Value {
    let def = &editor.palette.as_ref().expect("source palette")["definitions"][what];
    // The writer adds the definition of a sound to a map that has none.
    let [w, h] = [0, 1].map(|a| def["size"][a].as_i64().unwrap_or(24));
    let fields = if what == "LightSource" {
        json!({"radius":160.0,"intensity":1.0,"color":"#ffca80"})
    } else if what == "SoundSource" {
        json!({"full":96.0,"silent":640.0,"gain":1.0})
    } else {
        json!({})
    };
    json!({"op":"add_prop","entity":{"type":what,"px":[point.x as i64-w/2,point.y as i64-h/2],"size":[w,h],"fields":fields}})
}

/// The size of an object that no file has yet.
fn new_info(ui: &mut egui::Ui, e: &mut RoomEditor, id: &str) {
    let key = (Kind::Source, id.to_owned());
    let (Some(was), Some((kind, _))) = (e.draft.new_size(&key), e.draft.new_fields(&key)) else { return };
    let def = &e.palette.as_ref().map_or(Value::Null, |p| p["definitions"][&kind].clone());
    let mut size = was;
    ui.horizontal(|ui| {
        for (axis, label) in ["W ", "H "].iter().enumerate().filter(|(axis, _)| def["resize"][axis] == true) {
            let min = def["min"][axis].as_i64().unwrap_or(1).max(1);
            let max = def["max"][axis].as_i64().unwrap_or(i32::MAX as i64);
            ui.add(egui::DragValue::new(&mut size[axis]).prefix(*label).range(min..=max));
        }
    });
    if size != was { e.draft.set_new_size(&key, size); }
}

pub(super) fn info(ui: &mut egui::Ui, e: &mut RoomEditor, id: &str) {
    new_info(ui, e, id);
    let Some(item) = e.instances.iter().find(|i| i.iid == id) else {
        return;
    };
    ui.label(format!(
        "{} · {} × {} · pivot {:?} at {:?}",
        item.level, item.size[0], item.size[1], item.pivot, item.at
    ));
    if item.kind == "MovingPlatform" {
        ui.label(if !item.path.is_empty() {
            format!("Path {}. A move takes the path along. Drag a cross to move one point.", item.path)
        } else if item.speed == Some(0.) {
            "Fixed platform".into()
        } else {
            format!("Sweep {} px. Drag the cross at an end to change it.", item.sweep.unwrap_or_default())
        });
        if let Some(speed) = item.speed {
            ui.label(format!("Speed {speed}"));
        }
    }
    if !item.movable() {
        ui.weak("Read only here. Edit it in LDtk.");
        return;
    }
    let Some(p) = &e.palette else { return };
    let def = &p["definitions"][&item.kind];
    let original = item.size.map(|v| v as i64);
    let mut size = e
        .resize
        .as_ref()
        .filter(|(key, _)| key == id)
        .map_or(original, |(_, size)| *size);
    ui.horizontal(|ui| {
        for (axis, label) in ["W ", "H "].iter().enumerate() {
            if def["resize"][axis] == true {
                let min = def["min"][axis].as_i64().unwrap_or(1).max(1);
                let max = def["max"][axis].as_i64().unwrap_or(i32::MAX as i64);
                ui.add(
                    egui::DragValue::new(&mut size[axis])
                        .prefix(*label)
                        .range(min..=max),
                );
            }
        }
    });
    e.resize = (size != original).then(|| (id.to_owned(), size));
}

/// How an object touches a platform: what an author expects to go along.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Touch {
    StandsOn,
    /// The platform is a part of its picture, as a canopy of its stall.
    Holds,
    Apart,
}

fn touch(platform: Rect, object: Rect, depth: f32) -> Touch {
    let across = object.min.x < platform.max.x && object.max.x > platform.min.x;
    if depth.abs() > 1.0 || !across { Touch::Apart }
    else if (object.min.y - platform.max.y).abs() <= 6.0 { Touch::StandsOn }
    else if object.contains(platform.center()) { Touch::Holds }
    else { Touch::Apart }
}

#[derive(Default)]
pub(super) struct Group {
    platform: String,
    members: Vec<(Kind, String)>,
    search: String,
}

impl Group {
    pub(super) fn members<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a (Kind, String)> {
        self.members.iter().filter(move |_| self.platform == id)
    }
}

pub(super) fn group_panel(ui: &mut egui::Ui, e: &mut RoomEditor, id: &str) {
    if e.focus != Focus::Platforms {
        return;
    }
    let Some(primary) = e
        .find(&(Kind::Source, id.to_string()))
        .filter(|o| matches!(o.art.as_str(), "OneWayPlatform" | "MovingPlatform"))
    else {
        return;
    };
    let reference = primary.rect;
    if e.group.platform != id {
        e.group = Group {
            platform: id.to_string(),
            ..default()
        };
    }
    let group = &mut e.group;
    ui.collapsing(
        format!("Move with the platform ({})", group.members.len()),
        |ui| {
            let near: Vec<_> = e.objects.iter().filter(|o| o.kind == Kind::Prop && touch(reference, o.rect, o.depth) != Touch::Apart)
                .map(|o| (o.kind, o.id.clone())).filter(|key| !group.members.contains(key)).collect();
            if !near.is_empty() && ui.button(format!("Take what stands on it or holds it ({})", near.len())).clicked() {
                group.members.extend(near);
            }
            ui.weak("Or select each prop or card. What touches it is first, then what is near.");
            ui.add(egui::TextEdit::singleline(&mut group.search).hint_text("Find a prop or card"));
            let needle = group.search.to_lowercase();
            let mut items: Vec<_> = e
                .objects
                .iter()
                .filter(|o| {
                    matches!(o.kind, Kind::Prop | Kind::Card)
                        && o.label.to_lowercase().contains(&needle)
                })
                .collect();
            items.sort_by_key(|o| (touch(reference, o.rect, o.depth), o.rect.center().distance(reference.center()) as i64));
            egui::ScrollArea::vertical()
                .id_salt("carry")
                .max_height(165.)
                .show(ui, |ui| {
                    for item in items {
                        let key = (item.kind, item.id.clone());
                        let mut checked = group.members.contains(&key);
                        let row = ui.checkbox(&mut checked, match touch(reference, item.rect, item.depth) {
                            Touch::StandsOn => format!("{} · stands on it", item.label),
                            Touch::Holds => format!("{} · holds it", item.label),
                            Touch::Apart => item.label.clone(),
                        });
                        if row.hovered() {
                            e.listed = Some(key.clone());
                        }
                        if row.changed() {
                            if checked {
                                group.members.push(key);
                            } else {
                                group.members.retain(|i| i != &key);
                            }
                        }
                    }
                });
        },
    );
}
