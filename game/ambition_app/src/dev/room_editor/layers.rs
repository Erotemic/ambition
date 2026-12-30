//! Use the selected source layer for both the preview and the saved stroke.
use super::*;

#[derive(serde::Deserialize)]
struct Layer {
    level: String,
    layer: String,
    kind: String,
    iid: String,
    owner: String,
    origin: [i32; 2],
    offset: [i32; 2],
    grid: i32,
    size: [usize; 2],
    values: std::collections::BTreeMap<i64, String>,
}

#[derive(Default)]
pub(super) struct Layers {
    all: Vec<Layer>,
    selected: String,
    cells: Vec<i64>,
}

impl Layers {
    fn current(&self) -> Option<&Layer> {
        self.all.iter().find(|l| l.iid == self.selected)
    }

    pub(super) fn clear(&mut self) {
        self.all.clear();
        self.cells.clear();
    }

    pub(super) fn receive(
        &mut self,
        iid: String,
        mut value: serde_json::Value,
        revision: &serde_json::Value,
    ) -> Result<(), String> {
        if iid != self.selected {
            return Ok(());
        }
        if value["revision"] != *revision {
            return Err("The map changed. Refresh the source layers.".into());
        }
        let Some(layer) = self.current() else {
            return Ok(());
        };
        let cells: Vec<i64> =
            serde_json::from_value(value["csv"].take()).map_err(|e| e.to_string())?;
        if cells.len() != layer.size[0] * layer.size[1] {
            return Err(format!("Incomplete cells for {}", layer.layer));
        }
        self.cells = cells;
        Ok(())
    }
}

fn select(editor: &mut RoomEditor, iid: String) {
    editor.layers.selected = iid.clone();
    editor.layers.cells.clear();
    editor.paint_start = None;
    if editor.mode == Mode::Paint {
        editor.mode = Mode::Select;
    }
    let Some(layer) = editor.layers.current() else {
        return;
    };
    editor.paint_value = layer.values.keys().next().copied().unwrap_or_default();
    if layer.kind == "IntGrid" {
        editor.fetch(
            format!(
                "/api/dress-palette?room={}&cells={}",
                query_text(&editor.room),
                query_text(&iid)
            ),
            move |v| Fetched::Cells(iid, v),
        );
    }
}

pub(super) fn load(editor: &mut RoomEditor, value: &mut serde_json::Value) {
    match serde_json::from_value(value["layers"].take()) {
        Ok(all) => editor.layers.all = all,
        Err(e) => {
            editor.status = format!("Source layers unavailable. {e}");
            return;
        }
    }
    let layers = &editor.layers;
    if let Some(layer) = layers
        .current()
        .or_else(|| layers.all.iter().find(|l| l.layer == "Collision"))
        .or_else(|| layers.all.first())
    {
        select(editor, layer.iid.clone());
    }
}

impl RoomEditor {
    pub(super) fn stroke(&self, start: Vec2, end: Vec2) -> Option<[i64; 4]> {
        let l = self.layers.current()?;
        if l.grid <= 0 || l.offset != [0, 0] || l.values.is_empty() || self.layers.cells.is_empty()
        {
            return None;
        }
        let origin = Vec2::new(l.origin[0] as f32, l.origin[1] as f32);
        let extent = Vec2::new(l.size[0] as f32, l.size[1] as f32) * l.grid as f32;
        let a = self.room_point(start) - origin;
        if !a.cmpge(Vec2::ZERO).all() || !a.cmplt(extent).all() {
            return None;
        }
        let b = (self.room_point(end) - origin).clamp(Vec2::ZERO, extent);
        let [x, y, w, h] = paint_rect(a, b, l.grid as f32);
        Some([x + i64::from(l.origin[0]), y + i64::from(l.origin[1]), w, h])
    }

    pub(super) fn paint(&mut self, start: Vec2, end: Vec2) {
        let Some(rect) = self.stroke(start, end) else {
            return;
        };
        let Some(l) = self.layers.current() else {
            return;
        };
        let g = i64::from(l.grid);
        let x = ((rect[0] - i64::from(l.origin[0])) / g) as usize;
        let y = ((rect[1] - i64::from(l.origin[1])) / g) as usize;
        let width = (rect[2] / g) as usize;
        if self
            .layers
            .cells
            .chunks_exact(l.size[0])
            .skip(y)
            .take((rect[3] / g) as usize)
            .all(|row| row[x..x + width].iter().all(|v| *v == self.paint_value))
        {
            return;
        }
        self.send("apply", serde_json::json!([{"op":"paint","layer":l.layer,"layer_iid":l.iid,"value":self.paint_value,"rect":rect}]));
    }
}

pub(super) fn panel(ui: &mut egui::Ui, editor: &mut RoomEditor) {
    egui::CollapsingHeader::new("Source layers and paint").show(ui, |ui| {
        let Some(p) = &editor.palette else {
            ui.weak("Waiting for the editor server. Run python3 scripts/asset_inspector.py serve");
            return;
        };
        ui.weak(format!(
            "{} · {} · {}",
            editor.room,
            p["world"].as_str().unwrap_or_default(),
            p["revision"].as_str().unwrap_or_default()
        ));
        let mut next = None;
        ui.horizontal_wrapped(|ui| {
            for l in &editor.layers.all {
                let name = if l.level == editor.room {
                    l.layer.clone()
                } else {
                    format!("{} / {}", l.level, l.layer)
                };
                if ui
                    .selectable_label(l.iid == editor.layers.selected, name)
                    .clicked()
                {
                    next = Some(l.iid.clone());
                }
            }
        });
        if let Some(id) = next {
            select(editor, id);
        }
        let Some(l) = editor.layers.current() else {
            return;
        };
        ui.label(format!(
            "{} · {} · {} × {} at {} px · offset {:?} · {}",
            l.layer, l.kind, l.size[0], l.size[1], l.grid, l.offset, l.owner
        ))
        .on_hover_text(&l.iid);
        if l.kind != "IntGrid" {
            return;
        }
        if l.offset != [0, 0] || l.values.is_empty() || l.grid <= 0 {
            ui.weak("Read only. Check the layer offset and definitions in LDtk.");
            return;
        }
        if editor.layers.cells.is_empty() {
            ui.weak("Waiting for layer cells.");
            return;
        }
        if let Some(at) = editor.pointer {
            let point = editor.room_point(at);
            let x = ((point.x - l.origin[0] as f32) / l.grid as f32).floor() as i32;
            let y = ((point.y - l.origin[1] as f32) / l.grid as f32).floor() as i32;
            if x >= 0 && y >= 0 && (x as usize) < l.size[0] && (y as usize) < l.size[1] {
                let v = editor.layers.cells[y as usize * l.size[0] + x as usize];
                ui.label(format!(
                    "Cell {x}, {y} · {v} {}",
                    l.values.get(&v).map(String::as_str).unwrap_or(if v == 0 {
                        "Empty"
                    } else {
                        "Unknown"
                    })
                ));
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut editor.paint_value, 0, "Erase");
            for (v, name) in &l.values {
                ui.selectable_value(&mut editor.paint_value, *v, name);
            }
        });
        let painting = editor.mode == Mode::Paint;
        if ui
            .selectable_label(painting, "Drag a rectangle to paint")
            .clicked()
        {
            editor.mode = if painting { Mode::Select } else { Mode::Paint };
            editor.paint_start = None;
        }
        ui.weak("Release to check the scenery and review the stroke.");
    });
}
