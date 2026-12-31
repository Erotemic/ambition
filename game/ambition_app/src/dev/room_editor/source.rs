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
    iid: String,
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
}
impl Instance {
    pub(super) fn mark(&self) -> Option<&str> {
        (self.kind == "DebugLabel" && !self.name.is_empty()).then_some(&self.name)
    }
    pub(super) fn center(&self, half: Vec2) -> Vec2 {
        self.object(half).rect.center()
    }

    fn movable(&self) -> bool {
        self.offset == [0, 0]
            && matches!(
                self.kind.as_str(),
                "OneWayPlatform"
                    | "LightSource"
                    | "SoundSource"
                    | "DebugLabel"
                    | "NpcSpawn"
                    | "EnemySpawn"
                    | "EncounterTrigger"
            )
            && self.path.is_empty()
    }
    fn object(&self, half: Vec2) -> Object {
        let min =
            Vec2::from_array(self.at) - Vec2::from_array(self.pivot) * Vec2::from_array(self.size);
        let size = Vec2::from_array(self.size);
        let center = (min + size * 0.5 - half) * Vec2::new(1., -1.);
        Object {
            kind: Kind::Source,
            id: self.iid.clone(),
            label: format!("{} · {} {} · {}", self.kind, self.name, self.id, self.layer),
            band: Band::Play,
            rank: (2., 0, 0),
            rect: Rect::from_center_size(center, size),
            scale: 1.,
            cover: Vec::new(),
            flip: false,
            entity: None,
            at: Vec2::ZERO,
            art: self.kind.clone(),
            depth: 0.,
        }
    }
}

impl RoomEditor {
    pub(super) fn sources(&mut self) {
        let half = self.room_size * 0.5;
        self.objects.extend(
            self.instances
                .iter()
                .filter(|i| self.focus.accepts(&i.kind))
                .map(|i| i.object(half)),
        );
    }
    pub(super) fn can_move(&self, id: &str) -> bool {
        self.instances.iter().any(|i| i.iid == id && i.movable())
    }
    pub(super) fn can_copy(&self, id: &str) -> bool {
        self.instances.iter().any(|i| {
            i.iid == id
                && i.movable()
                && i.id.is_empty()
                && i.pivot == [0., 0.]
                && matches!(
                    i.kind.as_str(),
                    "OneWayPlatform" | "LightSource" | "SoundSource"
                )
        })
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

pub(super) fn place(editor: &RoomEditor, what: &str, point: Vec2) -> Value {
    let def = &editor.palette.as_ref().expect("source palette")["definitions"][what];
    let [w, h] = [0, 1].map(|a| def["size"][a].as_i64().unwrap_or_default());
    let fields = if what == "LightSource" {
        json!({"radius":160.0,"intensity":1.0,"color":"#ffca80"})
    } else {
        json!({})
    };
    json!({"op":"add_prop","entity":{"type":what,"px":[point.x as i64-w/2,point.y as i64-h/2],"size":[w,h],"fields":fields}})
}

pub(super) fn info(ui: &mut egui::Ui, e: &mut RoomEditor, id: &str) {
    let Some(item) = e.instances.iter().find(|i| i.iid == id) else {
        return;
    };
    ui.label(format!(
        "{} · {} × {} · pivot {:?} at {:?}",
        item.level, item.size[0], item.size[1], item.pivot, item.at
    ));
    if item.kind == "MovingPlatform" {
        ui.label(if !item.path.is_empty() {
            format!("Path {}", item.path)
        } else if item.speed == Some(0.) {
            "Fixed platform".into()
        } else {
            format!("Sweep {} px", item.sweep.unwrap_or_default())
        });
        if let Some(speed) = item.speed {
            ui.label(format!("Speed {speed}"));
        }
    }
    if !item.movable() {
        ui.weak("Read only. Use the source tool for linked or unsupported geometry.");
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
        .filter(|o| o.art == "OneWayPlatform")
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
        format!("Move with the ledge ({})", group.members.len()),
        |ui| {
            ui.weak("Select each prop or card to include. Nearby objects appear first.");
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
            items.sort_by_key(|o| o.rect.center().distance(reference.center()) as i64);
            egui::ScrollArea::vertical()
                .id_salt("carry")
                .max_height(165.)
                .show(ui, |ui| {
                    for item in items {
                        let key = (item.kind, item.id.clone());
                        let mut checked = group.members.contains(&key);
                        let row = ui.checkbox(&mut checked, &item.label);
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
