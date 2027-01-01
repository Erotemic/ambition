//! Nodes that take their colours from the theme of the game on the screen.

use ambition_platformer2d_world::ui_theme::{Ink, UiColors, UiTheme, UiThemes};
use bevy::prelude::*;

/// A role of the theme.
pub type Role = fn(&UiColors) -> Ink;

/// The roles of a node. A system that changes a colour while the game runs
/// reads [`UiThemes`] itself and does not use this.
#[derive(Component, Clone, Copy, Default)]
pub struct Themed {
    pub fill: Option<Role>,
    pub edge: Option<Role>,
    pub text: Option<Role>,
}

impl Themed {
    pub fn fill(role: Role) -> Self {
        Self { fill: Some(role), ..Self::default() }
    }

    pub fn text(role: Role) -> Self {
        Self { text: Some(role), ..Self::default() }
    }
}

pub fn color([r, g, b, a]: Ink) -> Color {
    Color::srgba(r, g, b, a)
}

struct ThemedPlugin;

impl Plugin for ThemedPlugin {
    fn build(&self, app: &mut App) {
        // The commands of `Update` have made this frame's nodes by then.
        app.add_systems(PostUpdate, paint.run_if(any_with_component::<Themed>));
    }
}

/// Each face that draws themed nodes installs it.
pub fn install(app: &mut App) {
    if !app.is_plugin_added::<ThemedPlugin>() {
        app.add_plugins(ThemedPlugin);
    }
}

fn paint(
    themes: UiThemes,
    mut drawn: Local<Option<UiTheme>>,
    mut nodes: Query<(Ref<Themed>, Option<&mut BackgroundColor>, Option<&mut BorderColor>, Option<&mut TextColor>)>,
) {
    let theme = themes.here();
    let changed = *drawn != Some(theme);
    *drawn = Some(theme);
    for (roles, fill, edge, text) in &mut nodes {
        if !changed && !roles.is_added() {
            continue;
        }
        let ink = |role: Option<Role>| role.map(|role| color(role(&theme.colors)));
        if let (Some(ink), Some(mut fill)) = (ink(roles.fill), fill) {
            fill.0 = ink;
        }
        if let (Some(ink), Some(mut edge)) = (ink(roles.edge), edge) {
            *edge = BorderColor::all(ink);
        }
        if let (Some(ink), Some(mut text)) = (ink(roles.text), text) {
            text.0 = ink;
        }
    }
}
