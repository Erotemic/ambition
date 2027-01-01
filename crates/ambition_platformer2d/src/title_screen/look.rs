//! How the title screen looks, as data.

use bevy::prelude::*;

/// The layers of a scene from the far one to the near one. How much each one
/// drifts is the look's (`TitleLook::layer_drift`).
#[cfg(feature = "title_screen")]
const LAYER_IDS: [&str; 4] = ["sky", "far_backplate", "near_background", "foreground_atmosphere"];

/// The title screen's look: the drifting scene behind the menu, and the menu's
/// window. A game inserts its own, from a file of its pack
/// ([`title_look_schema`]) or as a value.
#[derive(Resource, Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TitleLook {
    /// How much each layer drifts, far to near: the near
    /// ones more, as they do when a camera moves.
    pub layer_drift: [f32; 4],
    /// How wide a layer is, in parts of a hundred of the view's width. A
    /// layer is square, and a 16:9 view of this width shows the middle band
    /// of it, as the game's camera does.
    pub layer_vw: f32,
    /// How far the nearest layer drifts to each side, in the same unit.
    pub drift_vw: f32,
    /// The seconds of one drift there and back.
    pub drift_period_s: f32,
    /// The seconds one scene takes to fade into the next.
    pub fade_s: f32,
    /// The scrim over what is behind the menu (RGBA): the backdrop is the
    /// point of the screen, so it is dimmed only a little.
    pub scrim: [f32; 4],
    /// The menu's window (RGBA). None: the `panel` of the host's `ui_theme`,
    /// which the words on it are made for, and a little of the backdrop.
    #[serde(deserialize_with = "stated")]
    pub window: Option<[f32; 4]>,
    /// The width of the window, in parts of a hundred of the view's height.
    /// Text is sized by the height of the view, so the window is too: a row
    /// keeps its shape on a view of any aspect.
    pub window_width_vh: f32,
    /// The most of the view's width the window takes (a tall, narrow view).
    pub window_most_percent: f32,
    pub window_radius_vh: f32,
    pub window_edge_vh: f32,
    /// None: the `panel_edge` of the theme.
    #[serde(deserialize_with = "stated")]
    pub window_edge: Option<[f32; 4]>,
    pub row_radius_vh: f32,
    pub row_edge_vh: f32,
    /// The edge of a row the cursor is not on (RGBA). None: the theme's `panel_edge`, faint.
    #[serde(deserialize_with = "stated")]
    pub row_edge: Option<[f32; 4]>,
    /// The edge of the cursor's row at its brightest (RGB). Its alpha goes
    /// between `cursor_edge_low` and 1 once each `cursor_breath_s`. None: the
    /// theme's `cursor_bright`.
    #[serde(deserialize_with = "stated")]
    pub cursor_edge: Option<[f32; 3]>,
    pub cursor_edge_low: f32,
    pub cursor_breath_s: f32,
    /// What is behind the menu where there is no scene (RGB).
    pub colour: [f32; 3],
    /// The scene of a game that names none.
    pub scene: Option<String>,
    /// The scene of the Exit row. None: the scene stays.
    pub exit_scene: Option<String>,
}

fn stated<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de>>(field: D) -> Result<Option<T>, D::Error> {
    T::deserialize(field).map(Some)
}

impl Default for TitleLook {
    fn default() -> Self {
        Self {
            layer_drift: [0.15, 0.4, 0.75, 1.0],
            layer_vw: 132.0,
            drift_vw: 9.0,
            drift_period_s: 80.0,
            fade_s: 0.9,
            scrim: [0.0, 0.0, 0.02, 0.20],
            window: None,
            window_width_vh: 96.0,
            window_most_percent: 94.0,
            window_radius_vh: 2.4,
            window_edge_vh: 0.28,
            window_edge: None,
            row_radius_vh: 1.6,
            row_edge_vh: 0.32,
            row_edge: None,
            cursor_edge: None,
            cursor_edge_low: 0.45,
            cursor_breath_s: 1.8,
            colour: [0.10, 0.13, 0.22],
            scene: None,
            exit_scene: None,
        }
    }
}

#[cfg(feature = "title_screen")]
use ambition_platformer2d_world::ui_theme::UiColors;

#[cfg(feature = "title_screen")]
fn rgba([r, g, b, a]: [f32; 4]) -> Color {
    Color::srgba(r, g, b, a)
}

#[cfg(feature = "title_screen")]
impl TitleLook {
    pub(super) fn layers(&self) -> [(&'static str, f32); 4] {
        std::array::from_fn(|index| (LAYER_IDS[index], self.layer_drift[index]))
    }
    pub(super) fn colour(&self) -> Color {
        let [r, g, b] = self.colour;
        Color::srgb(r, g, b)
    }
    pub(super) fn scrim(&self) -> Color {
        rgba(self.scrim)
    }
    pub(super) fn window(&self, theme: &UiColors) -> Color {
        let [r, g, b, a] = theme.panel;
        rgba(self.window.unwrap_or([r, g, b, a * 0.88]))
    }
    pub(super) fn window_edge(&self, theme: &UiColors) -> Color {
        rgba(self.window_edge.unwrap_or(theme.panel_edge))
    }
    pub(super) fn row_edge(&self, theme: &UiColors) -> Color {
        let [r, g, b, a] = theme.panel_edge;
        rgba(self.row_edge.unwrap_or([r, g, b, a * 0.35]))
    }
    pub(super) fn cursor_edge(&self, theme: &UiColors) -> Color {
        let [r, g, b, _] = theme.cursor_bright;
        let [r, g, b] = self.cursor_edge.unwrap_or([r, g, b]);
        Color::srgb(r, g, b)
    }
}

impl TitleLook {
    /// Each value the title screen cannot use, named by its field.
    pub(super) fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for (field, value) in [
            ("drift_period_s", self.drift_period_s),
            ("fade_s", self.fade_s),
            ("cursor_breath_s", self.cursor_breath_s),
            ("window_width_vh", self.window_width_vh),
            ("window_most_percent", self.window_most_percent),
        ] {
            if !(value.is_finite() && value > 0.0) {
                problems.push(format!("`{field}` is {value}; it is finite and more than 0"));
            }
        }
        for (field, value) in [
            ("drift_vw", self.drift_vw),
            ("window_radius_vh", self.window_radius_vh),
            ("window_edge_vh", self.window_edge_vh),
            ("row_radius_vh", self.row_radius_vh),
            ("row_edge_vh", self.row_edge_vh),
        ] {
            if !(value.is_finite() && value >= 0.0) {
                problems.push(format!("`{field}` is {value}; it is finite and not negative"));
            }
        }
        // The window's inner corner is its radius less its edge.
        if self.window_edge_vh > self.window_radius_vh {
            problems.push(format!(
                "`window_edge_vh` is {}, more than `window_radius_vh` {}; the inner corner would be negative",
                self.window_edge_vh, self.window_radius_vh
            ));
        }
        // A layer wider than the view by less than its drift shows a gap at an edge.
        let deepest = self.layer_drift.iter().cloned().fold(0.0_f32, f32::max);
        if (self.layer_vw - 100.0) * 0.5 < deepest * self.drift_vw {
            problems.push(format!(
                "`layer_vw` {} leaves {} on each side, less than the deepest drift {}; a layer would show a gap",
                self.layer_vw,
                (self.layer_vw - 100.0) * 0.5,
                deepest * self.drift_vw
            ));
        }
        if !(0.0..=1.0).contains(&self.cursor_edge_low) {
            problems.push(format!("`cursor_edge_low` is {}; an alpha is from 0 to 1", self.cursor_edge_low));
        }
        fn channels<const N: usize>(stated: &Option<[f32; N]>) -> &[f32] {
            stated.as_ref().map_or(&[], |colour| &colour[..])
        }
        let colours = [("scrim", &self.scrim[..]), ("window", channels(&self.window)), ("window_edge", channels(&self.window_edge)), ("row_edge", channels(&self.row_edge)), ("cursor_edge", channels(&self.cursor_edge)), ("colour", &self.colour[..])];
        for (field, channels) in colours {
            if channels.iter().any(|channel| !(0.0..=1.0).contains(channel)) {
                problems.push(format!("`{field}` is {channels:?}; each channel is from 0 to 1"));
            }
        }
        problems
    }
}

/// The authored FILE kind: the title screen's look.
#[cfg(feature = "content_pack")]
pub const TITLE_LOOK_SCHEMA: &str = "title_look";

/// The schema, for a pack's `content_pack! { schemas: [..] }`.
#[cfg(feature = "content_pack")]
pub fn title_look_schema() -> crate::content::SchemaRegistration {
    crate::content::rules_schema(
        TITLE_LOOK_SCHEMA,
        1,
        "ambition_platformer2d",
        "The title screen's look: the drifting scene behind the launcher menu and the menu's window.",
        TitleLook::problems,
    )
}
