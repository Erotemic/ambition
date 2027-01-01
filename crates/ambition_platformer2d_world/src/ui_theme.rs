//! The colours of a game's menus, boxes and readouts, each by its role.
//!
//! A game states its theme for its [`RulesScope`], as it states its
//! [`game_look`](crate::game_look). A screen draws with [`UiThemes`]: the theme
//! of the room it is over, or the host's when there is no room.
//!
//! The authored form is the `ui_theme` schema (`ambition_engine_schemas`).

use bevy_ecs::prelude::*;
use serde::{Deserialize, Deserializer};

use crate::governing_rules::CurrentRoom;
use crate::scoped_rules::{ActiveRoom, DeclaredRules, RulesScope};

/// The authored FILE kind.
pub const UI_THEME_SCHEMA: &str = "ui_theme";

/// sRGB and alpha, each from 0 to 1.
pub type Ink = [f32; 4];

/// A field that the file states, as itself and not in a `Some`.
fn stated<'de, D: Deserializer<'de>, T: Deserialize<'de>>(field: D) -> Result<Option<T>, D::Error> {
    T::deserialize(field).map(Some)
}

/// A colour as an author writes it: `"#rrggbb"` or `"#rrggbbaa"`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hex(pub Ink);

impl<'de> Deserialize<'de> for Hex {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let text = String::deserialize(from)?;
        hex(&text).map(Hex).ok_or_else(|| {
            serde::de::Error::custom(format!("{text:?} is not a colour; write \"#rrggbb\" or \"#rrggbbaa\""))
        })
    }
}

fn hex(text: &str) -> Option<Ink> {
    let digits = text.strip_prefix('#').filter(|digits| digits.is_ascii())?;
    let part = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok().map(|part| f32::from(part) / 255.0);
    match digits.len() {
        6 => Some([part(0)?, part(2)?, part(4)?, 1.0]),
        8 => Some([part(0)?, part(2)?, part(4)?, part(6)?]),
        _ => None,
    }
}

macro_rules! ui_roles {
    ($($(#[$doc:meta])* $role:ident = $ink:expr;)*) => {
        /// The colour of each role. The defaults are `engine.night`.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct UiColors { $($(#[$doc])* pub $role: Ink,)* }

        impl Default for UiColors {
            fn default() -> Self {
                Self { $($role: $ink,)* }
            }
        }

        #[derive(Clone, Debug, Default, PartialEq, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        struct AuthoredColors { $(#[serde(deserialize_with = "stated")] $role: Option<Hex>,)* }

        impl AuthoredColors {
            fn over(&self, base: UiColors) -> UiColors {
                UiColors { $($role: self.$role.map_or(base.$role, |ink| ink.0),)* }
            }
        }
    };
}

ui_roles! {
    /// Behind the box of a menu.
    backdrop = [0.000, 0.000, 0.000, 0.549];
    /// A box, and its border.
    panel = [0.106, 0.125, 0.161, 0.941];
    panel_edge = [0.357, 0.420, 0.502, 1.000];
    /// A row at rest.
    row = [0.165, 0.192, 0.239, 1.000];
    /// A row that asks to be seen.
    row_important = [0.231, 0.282, 0.349, 1.000];
    /// A chosen value. Never the colour of the cursor.
    row_chosen = [0.184, 0.365, 0.341, 1.000];
    /// A row that is not available.
    row_off = [0.137, 0.153, 0.180, 0.722];
    /// Where the player is.
    cursor = [0.663, 0.780, 0.910, 1.000];
    /// The cursor on a chosen value, a focus ring, and a line of ornament.
    cursor_bright = [0.827, 0.902, 0.980, 1.000];
    /// A tab at rest. The open tab has the colour of the cursor.
    tab = [0.133, 0.157, 0.196, 1.000];
    scroll_track = [0.078, 0.094, 0.122, 1.000];
    scroll_thumb = [0.498, 0.584, 0.678, 1.000];
    text = [0.902, 0.922, 0.949, 1.000];
    text_dim = [0.667, 0.706, 0.761, 1.000];
    text_on_cursor = [0.063, 0.082, 0.110, 1.000];
    title = [1.000, 1.000, 1.000, 1.000];
    /// A whole screen with nothing behind it: a load.
    screen = [0.055, 0.067, 0.086, 1.000];
    /// Behind words that are over the game.
    plate = [0.078, 0.094, 0.122, 0.722];
    /// A meter, the same when it is full, and the part that is empty.
    meter = [0.663, 0.780, 0.910, 1.000];
    meter_full = [0.902, 0.949, 1.000, 1.000];
    meter_empty = [0.078, 0.094, 0.122, 0.749];
    /// A button on a touch screen, over the game: at rest, held, and not ready.
    touch = [0.165, 0.192, 0.239, 0.502];
    touch_held = [0.663, 0.780, 0.910, 0.784];
    touch_off = [0.106, 0.125, 0.161, 0.251];
    touch_text = [1.000, 1.000, 1.000, 1.000];
    /// A room of the map: the one the player is in, one that they saw, and one
    /// that they did not. `map_text` is its name.
    map_here = [0.663, 0.780, 0.910, 1.000];
    map_seen = [0.498, 0.584, 0.678, 1.000];
    map_unseen = [0.231, 0.282, 0.349, 0.600];
    map_text = [0.063, 0.082, 0.110, 1.000];
}

/// How the screens of one game look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiTheme {
    pub colors: UiColors,
}

/// The names that `like` takes.
pub const ENGINE_THEMES: [&str; 3] = ["engine.night", "engine.paper", "engine.arcade"];

impl UiTheme {
    /// A theme that the engine ships.
    pub fn engine(name: &str) -> Option<Self> {
        let ink = |text| hex(text).expect("an engine colour is a colour");
        let colors = match name {
            "engine.night" => UiColors::default(),
            "engine.paper" => UiColors {
                backdrop: ink("#2a201466"),
                panel: ink("#f4ecd8f5"),
                panel_edge: ink("#8a6d4b"),
                row: ink("#e6d9bd"),
                row_important: ink("#d9c49a"),
                row_chosen: ink("#c3d3b0"),
                row_off: ink("#dcd5c6b8"),
                cursor: ink("#9c2f1d"),
                cursor_bright: ink("#b93a24"),
                tab: ink("#ddcfae"),
                scroll_track: ink("#d8caa8"),
                scroll_thumb: ink("#8a6d4b"),
                text: ink("#2e2418"),
                text_dim: ink("#5f4f3a"),
                text_on_cursor: ink("#fff6e6"),
                title: ink("#2e2418"),
                screen: ink("#f4ecd8"),
                plate: ink("#f4ecd8d0"),
                meter: ink("#9c2f1d"),
                meter_full: ink("#d9482b"),
                meter_empty: ink("#8a6d4b66"),
                touch: ink("#f4ecd8a0"),
                touch_held: ink("#e0a08cd8"),
                touch_off: ink("#dcd5c650"),
                touch_text: ink("#2e2418"),
                map_here: ink("#e0a08c"),
                map_seen: ink("#d9c49a"),
                map_unseen: ink("#8a6d4b66"),
                map_text: ink("#2e2418"),
            },
            "engine.arcade" => UiColors {
                backdrop: ink("#000000b3"),
                panel: ink("#000000"),
                panel_edge: ink("#ffffff"),
                row: ink("#101010"),
                row_important: ink("#1c1c5c"),
                row_chosen: ink("#0b5a2a"),
                row_off: ink("#1a1a1ab8"),
                cursor: ink("#ffe600"),
                cursor_bright: ink("#fff59a"),
                tab: ink("#181818"),
                scroll_track: ink("#181818"),
                scroll_thumb: ink("#00d0ff"),
                text: ink("#ffffff"),
                text_dim: ink("#9adfff"),
                text_on_cursor: ink("#000000"),
                title: ink("#ff5fa2"),
                screen: ink("#000000"),
                plate: ink("#000000c0"),
                meter: ink("#00d0ff"),
                meter_full: ink("#ffe600"),
                meter_empty: ink("#303030c0"),
                touch: ink("#101010a0"),
                touch_held: ink("#ff5fa2d0"),
                touch_off: ink("#10101050"),
                touch_text: ink("#ffffff"),
                map_here: ink("#ffe600"),
                map_seen: ink("#00d0ff"),
                map_unseen: ink("#40404099"),
                map_text: ink("#000000"),
            },
            _ => return None,
        };
        Some(Self { colors })
    }

    /// Each text that is hard to read on its box.
    pub fn hard_to_read(&self) -> Vec<String> {
        let c = &self.colors;
        [
            ("text", c.text, "panel", c.panel),
            ("text", c.text, "row", c.row),
            ("text", c.text, "row_important", c.row_important),
            ("text", c.text, "row_chosen", c.row_chosen),
            ("text", c.text, "tab", c.tab),
            ("text_dim", c.text_dim, "panel", c.panel),
            ("text_on_cursor", c.text_on_cursor, "cursor", c.cursor),
            ("text_on_cursor", c.text_on_cursor, "cursor_bright", c.cursor_bright),
            ("title", c.title, "panel", c.panel),
            ("text", c.text, "screen", c.screen),
            ("map_text", c.map_text, "map_here", c.map_here),
            ("map_text", c.map_text, "map_seen", c.map_seen),
        ]
        .into_iter()
        .filter(|(_, text, _, on)| contrast(*text, *on) < LEAST_CONTRAST)
        .map(|(name, text, box_name, on)| {
            format!("`{name}` on `{box_name}` has a contrast of {:.1}; {LEAST_CONTRAST} is easy to read", contrast(text, on))
        })
        .collect()
    }
}

/// WCAG's level for text.
const LEAST_CONTRAST: f32 = 4.5;

fn contrast(a: Ink, b: Ink) -> f32 {
    let light = |ink: Ink| {
        let part = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * part(ink[0]) + 0.7152 * part(ink[1]) + 0.0722 * part(ink[2]) + 0.05
    };
    light(a).max(light(b)) / light(a).min(light(b))
}

/// The files of a theme: its font and the picture of its boxes. Apart from
/// [`UiTheme`], which each screen compares and copies.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UiFiles {
    pub font: Option<FontFiles>,
    pub panel_picture: Option<PanelPicture>,
}

/// Paths of font files. A weight that is absent is drawn with `regular`, and
/// an absent `mono` with the engine's.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FontFiles {
    pub regular: String,
    #[serde(default, deserialize_with = "stated")]
    pub semibold: Option<String>,
    #[serde(default, deserialize_with = "stated")]
    pub mono: Option<String>,
}

/// A picture that is stretched over a box. Its corners keep their size.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelPicture {
    pub image: String,
    /// How far the corners go in from each side, in pixels of the picture.
    pub border: f32,
}

/// A game's `ui_theme.ron`: an engine theme, and what differs.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AuthoredUiTheme {
    #[serde(deserialize_with = "stated")]
    like: Option<String>,
    colors: AuthoredColors,
    #[serde(deserialize_with = "stated")]
    font: Option<FontFiles>,
    #[serde(deserialize_with = "stated")]
    panel_picture: Option<PanelPicture>,
}

impl AuthoredUiTheme {
    pub fn files(&self) -> UiFiles {
        UiFiles { font: self.font.clone(), panel_picture: self.panel_picture.clone() }
    }

    pub fn theme(&self) -> UiTheme {
        let base = self.like.as_deref().and_then(UiTheme::engine).unwrap_or_default();
        UiTheme { colors: self.colors.over(base.colors) }
    }

    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if let Some(name) = self.like.as_deref().filter(|name| UiTheme::engine(name).is_none()) {
            problems.push(format!("`like` is {name:?}; the engine has {ENGINE_THEMES:?}"));
        }
        if let Some(border) = self.panel_picture.as_ref().map(|picture| picture.border) {
            if !(border.is_finite() && border >= 0.0) {
                problems.push(format!("the `border` of `panel_picture` is {border}; it is 0 or more"));
            }
        }
        problems
    }
}

/// State the theme for the rooms of `scope`, in place of what the scope stated
/// before. `None` withdraws it. A text that is hard to read is a warning.
pub fn state_ui_theme(world: &mut World, scope: RulesScope, theme: Option<&AuthoredUiTheme>) {
    let files = theme.map(AuthoredUiTheme::files);
    world.get_resource_or_insert_with(DeclaredRules::<UiFiles>::default).restate(scope, files);
    let theme = theme.map(AuthoredUiTheme::theme);
    for problem in theme.iter().flat_map(UiTheme::hard_to_read) {
        bevy_log::warn!("the ui_theme of {scope:?}: {problem}");
    }
    world.get_resource_or_insert_with(DeclaredRules::<UiTheme>::default).restate(scope, theme);
}

/// Which theme a screen draws with.
#[derive(bevy_ecs::system::SystemParam)]
pub struct UiThemes<'w, 's> {
    declared: Option<Res<'w, DeclaredRules<UiTheme>>>,
    files: Option<Res<'w, DeclaredRules<UiFiles>>>,
    room: CurrentRoom<'w, 's>,
}

impl UiThemes<'_, '_> {
    /// The theme of a screen over the live room, or [`Self::host`] with none.
    pub fn here(&self) -> UiTheme {
        match self.room.get() {
            ActiveRoom::NoRoom => self.host(),
            _ => self.stated_here().unwrap_or_default(),
        }
    }

    /// The theme that the game of the live room states, if it states one: a
    /// screen with colours of its own keeps them otherwise.
    pub fn stated_here(&self) -> Option<UiTheme> {
        self.declared.as_deref()?.governing(self.room.get()).copied()
    }

    /// The files of the theme that is on the screen, as [`Self::here`] finds
    /// it.
    pub fn files(&self) -> Option<&UiFiles> {
        let files = self.files.as_deref()?;
        match self.room.get() {
            ActiveRoom::NoRoom => files.governing(ActiveRoom::NoRoom).or_else(|| files.governing(ActiveRoom::Untagged)),
            room => files.governing(room),
        }
    }

    /// The theme of the program's own screens: a title, a launcher.
    pub fn host(&self) -> UiTheme {
        let Some(declared) = self.declared.as_deref() else { return UiTheme::default() };
        declared
            .governing(ActiveRoom::NoRoom)
            .or_else(|| declared.governing(ActiveRoom::Untagged))
            .copied()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_changes_one_colour_of_an_engine_theme() {
        let authored: AuthoredUiTheme =
            ron::from_str(r##"(like: "engine.paper", colors: (cursor: "#d9482b", panel: "#f4ecd880"))"##).unwrap();
        let (theme, paper) = (authored.theme().colors, UiTheme::engine("engine.paper").unwrap().colors);
        assert_eq!(theme.cursor, [217.0 / 255.0, 72.0 / 255.0, 43.0 / 255.0, 1.0]);
        assert!((theme.panel[3] - 0.5).abs() < 0.01);
        assert_eq!(theme.text, paper.text);
        assert!(ron::from_str::<AuthoredUiTheme>(r##"(colors: (cursr: "#ffffff"))"##).is_err());
        let wrong = ron::from_str::<AuthoredUiTheme>(r##"(colors: (cursor: "gold"))"##).unwrap_err().to_string();
        assert!(wrong.contains("gold") && wrong.contains("#rrggbb"), "{wrong}");
        assert!(ron::from_str::<AuthoredUiTheme>(r##"(like: "engine.neon")"##).unwrap().problems()[0].contains("engine.paper"));
    }

    #[test]
    fn the_engine_themes_are_easy_to_read() {
        for name in ENGINE_THEMES {
            assert_eq!(UiTheme::engine(name).unwrap().hard_to_read(), Vec::<String>::new(), "{name}");
        }
        assert_eq!(UiTheme::default().hard_to_read(), Vec::<String>::new());
        let mut grey = UiTheme::default();
        grey.colors.text = grey.colors.row;
        assert!(grey.hard_to_read()[0].contains("`text` on `panel`"));
    }
}
