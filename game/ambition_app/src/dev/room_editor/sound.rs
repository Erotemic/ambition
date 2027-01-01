//! Audition a loop at a point in the room.
use super::*;
use ambition_platformer2d::render::rendering::lamps::SourceDraft;
use ambition_platformer2d::render::rendering::audio_listeners::{SoundPreview, SoundSource};

fn choices(ui: &mut egui::Ui, cue: &mut String) {
    egui::ComboBox::from_id_salt("sound_choices")
        .selected_text("Loop cues")
        .show_ui(ui, |ui| {
            for (_, name) in ambition_platformer2d::sfx::ids::NAMED {
                if name.ends_with("loop") {
                    ui.selectable_value(cue, name.to_string(), *name);
                }
            }
        });
    ui.add(egui::TextEdit::singleline(cue).hint_text("Loop cue ID"));
}

pub(super) fn panel(ui: &mut egui::Ui, e: &mut RoomEditor) {
    choices(ui, &mut e.cue);
    if ui
        .add_enabled(
            !e.cue.trim().is_empty(),
            egui::Button::new("Place a sound source"),
        )
        .clicked()
    {
        e.mode = Mode::Place {
            add: AddKind::Sound,
            what: e.cue.clone(),
        };
    }
    ui.weak("Select a source to edit its reach. Use a looping cue from the active sound bank.");
}

pub(super) fn controls(ui: &mut egui::Ui, e: &mut RoomEditor) {
    ui.checkbox(&mut e.listen, "Listen at the pointer");
    ui.weak("The inner ring gives full volume. The outer ring gives silence.");
    ui.collapsing("Room audio", |ui| {
        for (name, _, value) in &mut e.room_rows {
            if matches!(
                name.as_str(),
                "ambient_profile" | "music_track" | "fight_music_track"
            ) {
                ui.horizontal(|ui| {
                    ui.label(name.as_str());
                    ui.text_edit_singleline(value);
                });
            }
        }
    });
}

pub(super) fn field(ui: &mut egui::Ui, name: &str, text: &mut String) {
    if name == "cue" {
        ui.vertical(|ui| choices(ui, text));
        return;
    }
    let mut value = text.parse::<f32>().unwrap_or_default();
    let changed = if name == "gain" {
        ui.add(egui::Slider::new(&mut value, 0.0..=1.0)).changed()
    } else {
        ui.add(
            egui::DragValue::new(&mut value)
                .range(0.0..=f32::MAX)
                .suffix(" px"),
        )
        .changed()
    };
    if changed {
        *text = value.to_string();
    }
}

/// A sound as its fields say, when they are all there.
fn source(field: impl Fn(&str) -> String) -> Option<SoundSource> {
    let cue = field("cue").trim().to_string();
    let [full, silent, gain] = ["full", "silent", "gain"].map(|key| field(key).parse::<f32>().ok());
    let (full, silent, gain) = (full?, silent?, gain?);
    (!cue.is_empty() && full >= 0. && silent > full && silent.is_finite() && (0.0..=1.0).contains(&gain))
        .then_some(SoundSource { cue, full, silent, gain })
}

/// The sound whose fields the panel shows, and its place in the room.
pub(super) fn draft(e: &RoomEditor) -> Option<(String, Vec2, SoundSource)> {
    let view = e.fields.as_ref()?;
    if view.kind != "SoundSource" || Some(&view.key) != e.selected.as_ref() {
        return None;
    }
    let at = e.room_point(e.find(&view.key)?.rect.center());
    Some((view.iid.clone(), at, source(|key| view.text(key).to_owned())?))
}

pub(super) fn preview(
    e: Res<RoomEditor>,
    tools: Res<DeveloperTools>,
    mut preview: ResMut<SoundPreview>,
) {
    if !tools.room_editor_visible {
        *preview = default();
        return;
    }
    preview.room.clone_from(&e.address);
    preview.sources = e.draft.sources("SoundSource", e.room_size, |fields, _| source(|key| fields.get(key).map(field_text).unwrap_or_default()));
    if let Some((id, at, sound)) = draft(&e).filter(|(id, ..)| !e.draft.before && !e.draft.is_removed(&(Kind::Source, id.clone()))) {
        preview.sources.retain(|draft| draft.id != id);
        preview.sources.push(SourceDraft { id, of: None, by: Vec2::ZERO, gone: false, value: Some((at, sound)) });
    }
    for draft in &mut preview.sources {
        draft.id = e.live_id(&draft.id);
        draft.of = draft.of.as_deref().map(|of| e.live_id(of));
    }
    preview.listener = e
        .pointer
        .filter(|_| e.listen && e.focus == source::Focus::Sound)
        .map(|at| e.room_point(at));
}

pub(super) fn draw(e: &RoomEditor, g: &mut bevy::gizmos::GizmoAsset) {
    let Some((_, at, s)) = draft(e) else { return };
    let center = (at - e.room_size * 0.5) * Vec2::new(1., -1.);
    for (radius, color) in [
        (s.full, Color::srgb(0.25, 1., 0.7)),
        (s.silent, Color::srgb(0.2, 0.65, 1.)),
    ] {
        g.linestrip_2d(
            (0..=80).map(|n| {
                center + Vec2::from_angle(n as f32 * std::f32::consts::TAU / 80.) * radius
            }),
            color,
        );
    }
}
