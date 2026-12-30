//! Print the effective contextual rows used by the runtime sampler.

use ambition_platformer2d::input::{InputProfile, MenuButtonIntent,
    MenuShortcutPages, PresetId, contextual_button_rows};
use ambition_platformer2d::persistence::settings::persistence::{load_settings, settings_path};

pub(super) fn print() {
    let settings = load_settings(&settings_path());
    println!("game\tpreset\tcontext\tcontrol\taction\torigin\toutput\tsample");
    let ambition_pages = ambition_platformer2d::menu::backend::InventoryUiBackend::default()
        .effective().is_available();
    let defaults = ambition_input_opinions::defaults();
    for (game, controls, shortcuts) in [
        ("Ambition", ambition_content::provider::controls(), ambition_pages),
        #[cfg(feature = "hub_games")]
        ("Mary-O", ambition_demo_mary_o::provider::controls(), false),
        #[cfg(feature = "hub_games")]
        ("Sanic", ambition_demo_sanic::provider::controls(), false),
        #[cfg(feature = "hub_games")]
        ("Smash", ambition_demo_smash::input_bindings::controls(), false),
    ] {
        let pages = MenuShortcutPages { inventory: shortcuts, map: shortcuts };
        for preset in PresetId::ALL {
            let recipe = defaults.recipe(preset).with_touch(cfg!(feature = "mobile_touch"));
            let (_, base) = recipe.resolve();
            let recipe = recipe.with_controls(controls.clone());
            let (_, game_rows) = recipe.resolve();
            let (_, table) = recipe
                .with_overrides(settings.controls.binding_overrides.clone()).resolve();
            for profile in [InputProfile::Gameplay, InputProfile::SessionUi, InputProfile::Paused,
                InputProfile::Frontend, InputProfile::Blocked] {
                let prefix = format!("{game}\t{preset:?}\t{profile:?}");
                for (control, action) in contextual_button_rows(&table, profile) {
                    let origin = if action != game_rows.action_for(profile, &control) { "Override" }
                        else if action != base.action_for(profile, &control) { "Game" } else { "Default" };
                    let output = match action {
                        Some(action) if MenuButtonIntent::from_action(action).is_some_and(|intent| !pages.allows(intent)) => "Unavailable".to_string(),
                        Some(action) => format!("{action:?}"),
                        None => "None".to_string(),
                    };
                    println!("{prefix}\t{control:?}\t{action:?}\t{origin}\t{output}\tButton");
                }
                for axis in table.axes().iter().filter(|axis| profile.accepts(axis.action)) {
                    let origin = if !game_rows.axes().contains(axis) { "Override" }
                        else if !base.axes().contains(axis) { "Game" } else { "Default" };
                    println!("{prefix}\t{:?}\t{:?}\t{origin}\t{:?}\tAxis", axis.source, axis.action, axis.action);
                }
            }
        }
    }
}
