use ambition_platformer2d::dev_tools::dev_tools::inspector_visible;
#[cfg(feature = "card_view")]
use ambition_platformer2d::render::rendering::card_view::{CardProjection, CardViewMode, CardViewSettings};
use bevy::prelude::*;
use bevy_inspector_egui::bevy_egui::{
    EguiContext, EguiPrimaryContextPass, PrimaryEguiContext, egui,
};

pub(super) fn install(app: &mut App) {
    app.add_systems(
        EguiPrimaryContextPass,
        renderer_panel.run_if(inspector_visible),
    );
    #[cfg(feature = "card_view")]
    app.add_systems(Update, say_when_egui_holds_the_pointer);
}

/// A card view orbit (middle drag) does not start over an egui panel, or
/// while egui drags something. egui answers in its own pass, so the answer is
/// a frame old, which is the frame the press began in.
#[cfg(feature = "card_view")]
fn say_when_egui_holds_the_pointer(
    mut contexts: Query<&mut EguiContext, With<PrimaryEguiContext>>,
    captured: Option<ResMut<ambition_platformer2d::render::rendering::card_view::orbit::CardOrbitPointerCaptured>>,
) {
    let Some(mut captured) = captured else { return };
    let holds = contexts.iter_mut().any(|mut context| {
        let context = context.get_mut();
        context.egui_wants_pointer_input() || context.is_pointer_over_egui()
    });
    if captured.0 != holds {
        captured.0 = holds;
    }
}

fn renderer_panel(
    mut contexts: Query<&mut EguiContext, With<PrimaryEguiContext>>,
    #[cfg(feature = "card_view")] settings: Option<ResMut<CardViewSettings>>,
) {
    let Ok(mut context) = contexts.single_mut() else {
        return;
    };

    egui::Window::new("Renderer")
        .anchor(egui::Align2::RIGHT_TOP, [-12.0, 12.0])
        .resizable(false)
        .show(context.get_mut(), |ui| {
            #[cfg(feature = "card_view")]
            if let Some(mut settings) = settings {
                select_renderer(ui, &mut settings);
                if matches!(settings.mode, CardViewMode::SideOn | CardViewMode::Gameplay) {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut settings.mode, CardViewMode::SideOn, "Side-on");
                        ui.selectable_value(&mut settings.mode, CardViewMode::Gameplay, "Angled");
                    });
                }
                if matches!(settings.mode, CardViewMode::Gameplay | CardViewMode::Inset) {
                    let mut yaw = settings.yaw_radians.to_degrees();
                    let mut pitch = settings.pitch_radians.to_degrees();
                    if ui
                        .add(
                            egui::Slider::new(&mut yaw, -45.0..=45.0)
                                .text("Yaw")
                                .suffix("°"),
                        )
                        .changed()
                    {
                        settings.yaw_radians = yaw.to_radians();
                    }
                    if ui
                        .add(
                            egui::Slider::new(&mut pitch, -25.0..=25.0)
                                .text("Pitch")
                                .suffix("°"),
                        )
                        .changed()
                    {
                        settings.pitch_radians = pitch.to_radians();
                    }
                }
                if settings.mode != CardViewMode::Plane {
                    if settings.projection == CardProjection::Perspective {
                        ui.add(egui::Slider::new(&mut settings.perspective_distance, 500.0..=2400.0).text("Reference camera distance"));
                        ui.add(egui::Slider::new(&mut settings.perspective_fov, 12.0..=45.0).text("Field of view").suffix("°"));
                    }
                    ui.add(egui::Slider::new(&mut settings.scenery_depth, 0.25..=2.0).text("Scenery depth"));
                    ui.label("Middle drag to orbit. Double middle click to reset.");
                }
                return;
            }

            ui.label("2D");
            #[cfg(not(feature = "card_view"))]
            ui.horizontal(|ui| {
                ui.label("For 2.5D, run");
                ui.code("./run_game.sh --card-view");
            });
        });
}

#[cfg(feature = "card_view")]
fn select_renderer(ui: &mut egui::Ui, settings: &mut CardViewSettings) {
    let previous = renderer_label(settings.mode, settings.projection);
    let mut selected = previous;
    egui::ComboBox::from_id_salt("renderer_mode")
        .selected_text(previous)
        .show_ui(ui, |ui| {
            for choice in ["2D", "Orthographic 2.5D", "Perspective 2.5D", "Comparison inset"] {
                ui.selectable_value(&mut selected, choice, choice);
            }
        });
    if selected != previous {
        let mode = if settings.mode == CardViewMode::Gameplay { CardViewMode::Gameplay } else { CardViewMode::SideOn };
        (settings.mode, settings.projection) = match selected {
            "2D" => (CardViewMode::Plane, CardProjection::Orthographic),
            "Comparison inset" => (CardViewMode::Inset, settings.projection),
            "Perspective 2.5D" => (mode, CardProjection::Perspective),
            _ => (mode, CardProjection::Orthographic),
        };
        info!("Gameplay renderer: {:?} {:?}", settings.mode, settings.projection);
    }
}

#[cfg(feature = "card_view")]
fn renderer_label(mode: CardViewMode, projection: CardProjection) -> &'static str {
    match (mode, projection) {
        (CardViewMode::Plane, _) => "2D",
        (CardViewMode::Inset, _) => "Comparison inset",
        (_, CardProjection::Orthographic) => "Orthographic 2.5D",
        (_, CardProjection::Perspective) => "Perspective 2.5D",
    }
}
