//! Preview the draft with the same lamp and room shading as the game.
use super::*;
use ambition_platformer2d::render::rendering::lamps::{Lamp, RoomVisualPreview};
use serde_json::Value;
type Row = (String, Value, String);

fn color(text: &mut String, ui: &mut egui::Ui, default: [u8; 3]) {
    let mut rgb = Srgba::hex(text.as_str())
        .map(|c| [c.red, c.green, c.blue].map(|v| (v * 255.).round() as u8))
        .unwrap_or(default);
    if ui.color_edit_button_srgb(&mut rgb).changed() {
        *text = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
    }
}

pub(super) fn light_field(ui: &mut egui::Ui, name: &str, text: &mut String) {
    match name {
        "radius" | "intensity" => {
            let radius = name == "radius";
            let mut v = text.parse::<f32>().unwrap_or(if radius { 0. } else { 1. });
            let changed = if radius {
                ui.add(
                    egui::DragValue::new(&mut v)
                        .range(0.0..=f32::MAX)
                        .suffix(" px"),
                )
                .changed()
            } else {
                ui.add(egui::Slider::new(&mut v, 0.0..=1.0)).changed()
            };
            if changed {
                *text = v.to_string();
            }
        }
        "color" => color(text, ui, [255, 229, 188]),
        _ => {
            ui.text_edit_singleline(text);
        }
    }
}

pub(super) fn atmosphere(ui: &mut egui::Ui, editor: &mut RoomEditor) {
    ui.collapsing("Atmosphere", |ui| {
        use ambition_platformer2d::time::weather::Sky;
        ui.label("Weather preview · resets on exit");
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut editor.sky, None, "Live");
            for (name, sky) in [
                ("Clear", Sky::default()),
                ("Drizzle", Sky::DRIZZLE),
                ("Rain", Sky::RAIN),
                ("Storm", Sky::STORM),
                ("After rain", Sky::AFTER),
            ] {
                ui.selectable_value(&mut editor.sky, Some(sky), name);
            }
        });
        if let Some(sky) = editor.sky.as_mut() {
            for (name, value) in [
                ("Rain", &mut sky.rain),
                ("Cloud", &mut sky.cloud),
                ("Storm", &mut sky.storm),
                ("Wet ground", &mut sky.wet),
            ] {
                ui.add(egui::Slider::new(value, 0.0..=1.0).text(name));
            }
        }
        ui.add(egui::Slider::new(&mut editor.motes, 0.0..=1.0).text("Theme particles · preview"));
        if let Some(rows) = editor
            .palette
            .as_ref()
            .and_then(|p| p["scenery"].as_array())
        {
            let mut scales = rows
                .iter()
                .filter(|r| r["recipe"].is_string())
                .filter_map(|r| r["haze"].as_f64());
            if let Some(original) = scales.next() {
                let mixed = scales.any(|v| v != original);
                let mut scale = editor.haze.unwrap_or(original as f32);
                if mixed {
                    ui.weak("Levels use different haze scales. This edit sets all bound levels.");
                }
                if ui
                    .add(egui::Slider::new(&mut scale, 0.0..=4.0).text("Scenery haze ×"))
                    .changed()
                {
                    editor.haze = (mixed || scale != original as f32).then_some(scale);
                }
                ui.weak("Save to review the new haze on cards with distance fog.");
            }
        }
        egui::Grid::new("atmosphere").num_columns(2).show(ui, |ui| {
            for (name, _, text) in &mut editor.room_rows {
                match name.as_str() {
                    "darkness" => {
                        ui.label("Darkness");
                        let mut pct = text.parse::<u8>().unwrap_or_default();
                        if ui
                            .add(egui::Slider::new(&mut pct, 0..=100).suffix("%"))
                            .changed()
                        {
                            *text = pct.to_string();
                        }
                    }
                    "ambient" => {
                        ui.label("Ambient tint");
                        color(text, ui, [32, 32, 64]);
                    }
                    "visual_profile" | "parallax_theme" | "backdrop" | "lighting_hint"
                    | "visual_theme" | "palette" => {
                        ui.label(name.as_str());
                        ui.add(egui::TextEdit::singleline(text).desired_width(150.));
                    }
                    _ => continue,
                }
                ui.end_row();
            }
        });
        ui.weak("Darkness and tint preview here. Theme and backdrop changes need Save and reload.");
    });
}

fn changed<'a>(rows: &'a [Row], key: &str) -> Option<&'a str> {
    rows.iter()
        .find(|(name, was, text)| name == key && field_text(was) != *text)
        .map(|(_, _, s)| s.as_str())
}

fn lamp(editor: &RoomEditor) -> Option<(String, Lamp)> {
    let view = editor.fields.as_ref()?;
    if view.kind != "LightSource" || Some(&view.key) != editor.selected.as_ref() {
        return None;
    }
    let object = editor.find(&view.key)?;
    let mut at = object.rect.center();
    if let Some(drag) = &editor.drag {
        at += drag.offset;
    }
    let field = |key: &str| {
        view.rows
            .iter()
            .find(|(n, _, _)| n == key)
            .map(|(_, _, t)| t.as_str())
            .unwrap_or("")
    };
    let size = editor
        .resize
        .as_ref()
        .map(|(_, s)| s[0].max(s[1]) as f32)
        .unwrap_or_else(|| object.rect.size().max_element());
    let radius = field("radius")
        .parse::<f32>()
        .ok()
        .filter(|v| *v > 0.)
        .unwrap_or(size);
    let intensity = field("intensity")
        .parse::<f32>()
        .unwrap_or(1.)
        .clamp(0., 1.);
    let color = Srgba::hex(field("color"))
        .map(|c| LinearRgba::from(c).to_f32_array_no_alpha())
        .unwrap_or([1., 0.78, 0.5]);
    Some((
        view.iid.clone(),
        Lamp {
            at,
            radius,
            intensity,
            beam: Vec4::ZERO,
            color,
        },
    ))
}

pub(super) fn preview(
    editor: Res<RoomEditor>,
    tools: Res<DeveloperTools>,
    mut preview: ResMut<RoomVisualPreview>,
) {
    if !tools.room_editor_visible {
        *preview = default();
        return;
    }
    preview.room.clone_from(&editor.room);
    preview.lamp = lamp(&editor);
    preview.sky = editor.sky;
    preview.mote_opacity = (editor.motes != 1.).then_some(editor.motes);
    preview.darkness = changed(&editor.room_rows, "darkness").and_then(|s| s.parse().ok());
    preview.ambient = changed(&editor.room_rows, "ambient")
        .and_then(|s| Srgba::hex(s).ok())
        .map(Color::from);
}

pub(super) fn draw(editor: &RoomEditor, g: &mut bevy::gizmos::GizmoAsset) {
    if let Some((_, lamp)) = lamp(editor) {
        let points = (0..=64).map(|n| {
            lamp.at + Vec2::from_angle(n as f32 * std::f32::consts::TAU / 64.) * lamp.radius
        });
        g.linestrip_2d(points, Color::srgb(1., 0.84, 0.34));
    }
}
