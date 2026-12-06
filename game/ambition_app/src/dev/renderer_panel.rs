use ambition_platformer2d::dev_tools::dev_tools::inspector_visible;
#[cfg(feature = "card_view")]
use ambition_platformer2d::render::rendering::card_view::{CardViewMode, CardViewSettings};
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
                let mode = select_mode(ui, settings.mode);
                if mode != settings.mode {
                    settings.mode = mode;
                    info!("Gameplay renderer: {:?}", mode);
                }
                if matches!(mode, CardViewMode::Gameplay | CardViewMode::Inset) {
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
                    ui.label("Orbit a view: hold the middle button and drag. Double middle click resets it.");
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
fn select_mode(ui: &mut egui::Ui, mut mode: CardViewMode) -> CardViewMode {
    use CardViewMode::{Gameplay, Inset, Plane, SideOn};

    egui::ComboBox::from_id_salt("renderer_mode")
        .selected_text(mode_label(mode))
        .show_ui(ui, |ui| {
            for choice in [Plane, SideOn, Gameplay, Inset] {
                ui.selectable_value(&mut mode, choice, mode_label(choice));
            }
        });
    mode
}

#[cfg(feature = "card_view")]
fn mode_label(mode: CardViewMode) -> &'static str {
    match mode {
        CardViewMode::Plane => "2D",
        CardViewMode::SideOn => "Side-on 2.5D",
        CardViewMode::Gameplay => "Oblique 2.5D",
        CardViewMode::Inset => "Comparison inset",
    }
}
