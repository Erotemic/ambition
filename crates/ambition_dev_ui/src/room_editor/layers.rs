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
    /// The cells of `Collision`, and of each other layer that has some, come with the layer.
    #[serde(default)]
    csv: Option<Vec<i64>>,
}

impl Layer {
    /// Its cells can be read by a place in the room.
    fn plain(&self) -> bool {
        self.grid > 0 && self.offset == [0, 0]
    }
}

/// The cells of a layer as the files have them, and with what is not saved.
struct Cells {
    saved: Vec<i64>,
    now: Vec<i64>,
}

#[derive(Default)]
pub(super) struct Layers {
    all: Vec<Layer>,
    selected: String,
    /// By the IID of the layer: each `Collision` layer, and those that were selected.
    cells: std::collections::BTreeMap<String, Cells>,
    /// The layers of the room are on their way from the server. Until then no
    /// one knows which ground an object takes along.
    pub(super) reading: bool,
    /// What `cells` shows: the edits of the draft, while it is not compared.
    with: Option<draft::Changes>,
    /// Show the cells while another tool is in the hand.
    show: bool,
}

impl Layers {
    fn current(&self) -> Option<&Layer> {
        self.all.iter().find(|l| l.iid == self.selected)
    }

    pub(super) fn clear(&mut self) {
        self.all.clear();
        self.cells.clear();
    }

    /// The cells of the selected layer, with what is not saved.
    fn shown(&self) -> &[i64] {
        self.cells_of(&self.selected)
    }

    fn cells_of(&self, iid: &str) -> &[i64] {
        self.cells.get(iid).map_or(&[], |cells| &cells.now)
    }

    fn keep(&mut self, iid: &str, csv: Vec<i64>) -> Result<(), String> {
        let Some(layer) = self.all.iter().find(|l| l.iid == iid) else { return Ok(()) };
        if csv.len() != layer.size[0] * layer.size[1] {
            return Err(format!("Incomplete cells for {}", layer.layer));
        }
        self.cells.insert(iid.to_owned(), Cells { saved: csv.clone(), now: csv });
        self.with = None;
        Ok(())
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
        let cells = serde_json::from_value(value["csv"].take()).map_err(|e| e.to_string())?;
        self.keep(&iid, cells)
    }
}

fn select(editor: &mut RoomEditor, iid: String) {
    editor.layers.selected = iid.clone();
    editor.paint_start = None;
    let Some(layer) = editor.layers.current() else {
        return;
    };
    // The brush keeps its value over a save, where the layer has that value.
    if editor.paint_value != 0 && !layer.values.contains_key(&editor.paint_value) {
        editor.paint_value = layer.values.keys().next().copied().unwrap_or_default();
    }
    if layer.kind == "IntGrid" && !editor.layers.cells.contains_key(&iid) {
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
    editor.layers.clear();
    match serde_json::from_value(value["layers"].take()) {
        Ok(all) => editor.layers.all = all,
        Err(e) => {
            editor.status = format!("Source layers unavailable. {e}");
            return;
        }
    }
    let ground: Vec<_> = editor.layers.all.iter_mut().filter_map(|l| Some((l.iid.clone(), l.csv.take()?))).collect();
    for (iid, csv) in ground {
        if let Err(e) = editor.layers.keep(&iid, csv) { editor.status = e; }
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
        if l.grid <= 0 || l.offset != [0, 0] || l.values.is_empty() || self.layers.shown().is_empty()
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
            .shown()
            .chunks_exact(l.size[0])
            .skip(y)
            .take((rect[3] / g) as usize)
            .all(|row| row[x..x + width].iter().all(|v| *v == self.paint_value))
        {
            return;
        }
        let stroke = Stroke { layer: l.layer.clone(), iid: l.iid.clone(), value: self.paint_value, rect };
        let was = self.draft.now();
        self.draft.paint(stroke);
        self.draft.step(was);
        self.tell_draft();
    }

    /// Put what the draft paints and carries on the cells that the files have.
    pub(super) fn settle_cells(&mut self) {
        let want = if self.draft.before { Default::default() } else { self.draft.now() };
        if self.layers.cells.is_empty() || self.layers.with.as_ref().unwrap_or(&Default::default()) == &want {
            return;
        }
        let strokes = if self.draft.before { Vec::new() } else { self.draft.strokes() };
        let layers = &mut self.layers;
        for (iid, cells) in &mut layers.cells {
            let Some(l) = layers.all.iter().find(|l| l.iid == *iid) else { continue };
            cells.now.clone_from(&cells.saved);
            strokes.iter().filter(|stroke| stroke.iid == l.iid).for_each(|stroke| stroke.onto(&mut cells.now, l));
        }
        layers.with = Some(want);
    }
}

/// A rectangle of cells that takes one value.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stroke {
    pub layer: String,
    pub iid: String,
    pub value: i64,
    /// Room pixels: x, y, w, h.
    pub rect: [i64; 4],
}

impl Stroke {
    pub(super) fn op(&self) -> serde_json::Value {
        serde_json::json!({"op": "paint", "layer": self.layer, "layer_iid": self.iid, "value": self.value, "rect": self.rect})
    }

    fn onto(&self, cells: &mut [i64], l: &Layer) {
        let g = i64::from(l.grid.max(1));
        let [x, y, w, h] = self.rect;
        let span = |at: i64, long: i64, axis: usize| {
            let first = at - i64::from(l.origin[axis]);
            let cell = |edge: i64| edge.div_euclid(g).clamp(0, l.size[axis] as i64) as usize;
            cell(first)..cell(first + long)
        };
        for row in span(y, h, 1) {
            cells[row * l.size[0]..][span(x, w, 0)].fill(self.value);
        }
    }
}

/// Ground that an object takes along.
pub(super) struct Carry {
    pub run: Stroke,
    /// It is no longer at its old place: a copy leaves it there.
    pub leaves: bool,
    pub to: Option<[i64; 2]>,
}

/// A run of cells of one value: its rectangle in the room, and the value.
type Run = ([i64; 4], i64);

/// Take each run from its place to the one that it goes to, or take it out.
pub(super) fn carry(runs: &[Carry]) -> Vec<Stroke> {
    // All of them leave before one arrives: two shelves can change places.
    let away = runs.iter().filter(|carry| carry.leaves).map(|carry| Stroke { value: 0, ..carry.run.clone() });
    let back = runs.iter().filter_map(|Carry { run, to, .. }| {
        let ([x, y, w, h], [dx, dy]) = (run.rect, (*to)?);
        Some(Stroke { rect: [x + dx, y + dy, w, h], ..run.clone() })
    });
    away.chain(back).collect()
}

impl Layers {
    /// The cells of a row from `x0` to `x1`, as runs of one value.
    fn runs(&self, layer: &Layer, y: usize, x0: usize, x1: usize) -> Vec<Run> {
        let row = &self.cells_of(&layer.iid)[y * layer.size[0]..][..layer.size[0]];
        let g = i64::from(layer.grid);
        let mut out: Vec<Run> = Vec::new();
        for (x, value) in row.iter().enumerate().take(x1).skip(x0).filter(|(_, value)| **value != 0) {
            let left = x as i64 * g + i64::from(layer.origin[0]);
            match out.last_mut() {
                Some((rect, last)) if *last == *value && rect[0] + rect[2] == left => rect[2] += g,
                _ => out.push(([left, y as i64 * g + i64::from(layer.origin[1]), g, g], *value)),
            }
        }
        out
    }

    fn readable(&self) -> Option<&Layer> {
        self.current().filter(|l| l.plain() && !self.shown().is_empty())
    }

    /// The ground of each level of the room, whichever layer is selected.
    fn grounds(&self) -> impl Iterator<Item = (&Layer, &[i64])> {
        self.all.iter().filter(|l| l.layer == "Collision" && l.plain())
            .filter_map(|l| Some((l, self.cells.get(&l.iid)?.now.as_slice())))
    }

    /// The ground that belongs to a prop: the cells inside its box (room
    /// pixels), when none of them goes on past its sides. A shelf of turf is a
    /// prop over such cells; a sign that stands on the meadow has none.
    pub(super) fn ground_of(&self, min: Vec2, max: Vec2) -> Vec<Stroke> {
        self.grounds().flat_map(|(l, cells)| self.ground_in(l, cells, min, max)).collect()
    }

    /// All that is painted inside a box (room pixels), on each layer that is read.
    pub(super) fn region(&self, min: Vec2, max: Vec2) -> Vec<Stroke> {
        let mut out = Vec::new();
        for l in self.all.iter().filter(|l| l.plain() && self.cells.contains_key(&l.iid)) {
            let origin = Vec2::new(l.origin[0] as f32, l.origin[1] as f32);
            // The cells whose middle is in the box.
            let cell = |at: Vec2| ((at - origin) / l.grid as f32 - Vec2::splat(0.5)).ceil().max(Vec2::ZERO);
            let (a, b) = (cell(min), cell(max));
            for y in a.y as usize..(b.y as usize).min(l.size[1]) {
                out.extend(self.runs(l, y, a.x as usize, (b.x as usize).min(l.size[0])).into_iter()
                    .map(|(rect, value)| Stroke { layer: l.layer.clone(), iid: l.iid.clone(), value, rect }));
            }
        }
        out
    }

    fn ground_in(&self, l: &Layer, cells: &[i64], min: Vec2, max: Vec2) -> Vec<Stroke> {
        let (g, origin) = (l.grid as f32, Vec2::new(l.origin[0] as f32, l.origin[1] as f32));
        // The cells whose middle is in the box.
        let cell = |at: Vec2| ((at - origin) / g - Vec2::splat(0.5)).ceil().max(Vec2::ZERO);
        let (a, b) = (cell(min), cell(max));
        let (x0, x1) = (a.x as usize, (b.x as usize).min(l.size[0]));
        let mut out = Vec::new();
        for y in a.y as usize..(b.y as usize).min(l.size[1]) {
            let at = |x: usize| cells[y * l.size[0] + x];
            let inside = |x: usize| x0 < x1 && at(x) != 0;
            if (x0 > 0 && inside(x0) && at(x0 - 1) != 0) || (x1 < l.size[0] && x1 > 0 && inside(x1 - 1) && at(x1) != 0) {
                return Vec::new();
            }
            out.extend(self.runs(l, y, x0, x1).into_iter().map(|(rect, value)| Stroke { layer: l.layer.clone(), iid: l.iid.clone(), value, rect }));
        }
        out
    }

    /// The top (room pixels) that a box rests at on the floor nearest to it:
    /// ground under all of its width, and none inside it. The rule of
    /// `snap_entity_to_surface` in the writer.
    pub(super) fn floor(&self, top_left: Vec2, size: Vec2) -> Option<f32> {
        self.grounds().filter_map(|(l, cells)| floor_in(l, cells, top_left, size))
            .min_by(|a, b| (a - top_left.y).abs().total_cmp(&(b - top_left.y).abs()))
    }

    pub(super) fn grid(&self) -> f32 {
        self.current().map_or(16.0, |l| l.grid.max(1) as f32)
    }
}

fn floor_in(l: &Layer, cells: &[i64], top_left: Vec2, size: Vec2) -> Option<f32> {
    let g = l.grid as f32;
    let at = top_left - Vec2::new(l.origin[0] as f32, l.origin[1] as f32);
    let (x0, x1) = ((at.x / g).floor(), ((at.x + size.x) / g).ceil());
    if x0 < 0.0 || x1 > l.size[0] as f32 || x1 <= x0 {
        return None;
    }
    let row = |y: usize| &cells[y * l.size[0]..][x0 as usize..x1 as usize];
    let body = (size.y / g).ceil().max(1.0) as usize;
    (body..l.size[1])
        .filter(|&y| row(y).iter().all(|value| matches!(value, 1 | 2)) && (y - body..y).all(|y| row(y).iter().all(|value| *value == 0)))
        .map(|y| y as f32 * g - size.y + l.origin[1] as f32)
        .min_by(|a, b| (a - top_left.y).abs().total_cmp(&(b - top_left.y).abs()))
}

/// The cells of the layer over the room, under the panel: the game draws no
/// picture of the ground itself.
pub(super) fn cells(editor: &RoomEditor, context: &egui::Context) {
    if !(editor.layers.show || editor.mode == Mode::Paint || editor.draft.has_ground()) {
        return;
    }
    let (Some(l), Some(lens)) = (editor.layers.readable(), editor.lens) else { return };
    let painter = context.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("room-cells")));
    let window = context.content_rect();
    let half = editor.room_size * 0.5;
    let place = |x: i64, y: i64| {
        let part = lens.part(Vec3::new(x as f32 - half.x, half.y - y as f32, 0.0))?;
        Some(window.min + egui::vec2(part.x * window.width(), part.y * window.height()))
    };
    // A view that is turned past the horizon of the room shows all of it.
    let corners = [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE].map(|part| lens.point(part, 0.0).map(|at| editor.room_point(at)));
    let shown = corners.into_iter().collect::<Option<Vec<_>>>().and_then(|all| {
        Some((all.iter().copied().reduce(Vec2::min)?, all.iter().copied().reduce(Vec2::max)?))
    });
    let (g, origin) = (l.grid as f32, Vec2::new(l.origin[0] as f32, l.origin[1] as f32));
    let first = ((shown.map_or(Vec2::ZERO, |(min, _)| min) - origin) / g).floor().max(Vec2::ZERO);
    let last = ((shown.map_or(editor.room_size, |(_, max)| max) - origin) / g).ceil().max(Vec2::ZERO);
    for y in first.y as usize..(last.y as usize).min(l.size[1]) {
        for ([x, top, w, h], value) in editor.layers.runs(l, y, first.x as usize, (last.x as usize).min(l.size[0])) {
            let corners = [(x, top), (x + w, top), (x + w, top + h), (x, top + h)].map(|(x, y)| place(x, y));
            if let Some(quad) = corners.into_iter().collect::<Option<Vec<_>>>() {
                painter.add(egui::Shape::convex_polygon(quad, colour(value).gamma_multiply(0.45), egui::Stroke::NONE));
            }
        }
    }
}

/// Values side by side get colours far apart.
fn colour(value: i64) -> egui::Color32 {
    let hue = (value.rem_euclid(97) as f32 * 0.381_966 + 0.2).fract();
    egui::ecolor::Hsva::new(hue, 0.75, 1.0, 1.0).into()
}

pub(super) fn panel(ui: &mut egui::Ui, editor: &mut RoomEditor) {
    egui::CollapsingHeader::new("Source layers and paint").show(ui, |ui| {
        let Some(p) = &editor.palette else {
            ui.weak("Waiting for the editor server. Run python3 scripts/asset_inspector.py serve");
            return;
        };
        ui.weak(p["world"].as_str().unwrap_or_default())
            .on_hover_text(format!("Revision {}", p["revision"].as_str().unwrap_or_default()));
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
            editor.mode = Mode::Select;
            select(editor, id);
        }
        let Some(l) = editor.layers.current() else {
            return;
        };
        ui.label(format!(
            "{} · {} × {} at {} px",
            l.kind, l.size[0], l.size[1], l.grid
        ))
        .on_hover_text(format!("{}\nOwner: {}\nOffset {:?}", l.iid, l.owner, l.offset));
        if l.kind != "IntGrid" {
            return;
        }
        if l.offset != [0, 0] || l.values.is_empty() || l.grid <= 0 {
            ui.weak("Read only. Check the layer offset and definitions in LDtk.");
            return;
        }
        if editor.layers.shown().is_empty() {
            ui.weak("Waiting for layer cells.");
            return;
        }
        if let Some(at) = editor.pointer {
            let point = editor.room_point(at);
            let x = ((point.x - l.origin[0] as f32) / l.grid as f32).floor() as i32;
            let y = ((point.y - l.origin[1] as f32) / l.grid as f32).floor() as i32;
            if x >= 0 && y >= 0 && (x as usize) < l.size[0] && (y as usize) < l.size[1] {
                let v = editor.layers.shown()[y as usize * l.size[0] + x as usize];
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
                ui.colored_label(colour(*v), "■");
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
        ui.weak("A stroke waits for Save, and Ctrl+Z takes it back. Feet stand on it after the save. Esc puts the brush down.");
        ui.checkbox(&mut editor.layers.show, "Show the cells with every tool");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Six by three cells of 16 px: a shelf of two cells, and a floor.
    fn layers() -> Layers {
        let layer = serde_json::json!({"level": "r", "layer": "Collision", "kind": "IntGrid", "iid": "c", "owner": "",
            "origin": [0, 0], "offset": [0, 0], "grid": 16, "size": [6, 3], "values": {"1": "Solid", "2": "OneWayUp"}});
        Layers {
            all: vec![serde_json::from_value(layer).unwrap()],
            selected: "c".into(),
            cells: [("c".to_owned(), Cells { saved: Vec::new(), now: vec![0, 2, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1] })].into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_shelf_takes_its_own_ground_and_leaves_the_floor() {
        let mut layers = layers();
        // The brush can have another layer in the hand.
        layers.selected = "water".into();
        let shelf = layers.ground_of(Vec2::new(16.0, -5.0), Vec2::new(48.0, 30.0));
        assert_eq!(shelf, [Stroke { layer: "Collision".into(), iid: "c".into(), value: 2, rect: [16, 0, 32, 16] }]);
        assert!(layers.ground_of(Vec2::new(16.0, 20.0), Vec2::new(48.0, 48.0)).is_empty(), "the floor goes on past the box");
        let ops = carry(&[Carry { run: shelf[0].clone(), leaves: true, to: Some([16, 16]) }]);
        assert_eq!((ops[0].value, ops[1].value), (0, 2));
        assert_eq!(ops[1].rect, [32, 16, 32, 16]);
        let mut cells = layers.cells_of("c").to_vec();
        ops.iter().for_each(|stroke| stroke.onto(&mut cells, &layers.all[0]));
        assert_eq!(cells[..12], [0, 0, 0, 0, 0, 0, 0, 0, 2, 2, 0, 0]);
        assert_eq!(layers.floor(Vec2::new(64.0, 3.0), Vec2::new(20.0, 20.0)), Some(12.0));
        assert_eq!(layers.floor(Vec2::new(16.0, 3.0), Vec2::new(20.0, 20.0)), None, "the shelf is in its way");
    }
}
