//! Renderer-agnostic SYSTEM-menu intermediate representation.
//!
//! [`SystemMenuModel`] composes the shared settings IR with host-facing screens
//! such as Radio, Language, Developer, and reset actions. Settings screens reuse
//! [`super::settings::SettingsOption`] and the same mutation path as every other
//! settings renderer; non-settings screens use the small vocabularies defined
//! here.
//!
//! Developer-only entries are omitted when the `dev_tools` feature is absent.

use super::settings::{settings_menu_model, shader_option_ids, SettingsOption, SettingsOptionId, SettingsOptionKind};
use ambition_persistence::settings::UserSettings;
use std::borrow::Cow;

/// True in builds that ship developer tooling; gates Developer and reset rows.
pub const DEV_BUILD: bool = cfg!(feature = "dev_tools");

/// One developer toggle/cycle surfaced by the Developer screen. Each id maps to a
/// field (or pair) of the host's `DeveloperTools` resource. Kept here (not in
/// `dev_tools.rs`) so the System IR owns the menu vocabulary; the cube applies
/// them through the app's kaleidoscope host's dev-toggle path, which is the single
/// place that touches `DeveloperTools`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DevToggleId {
    // Global dev flags (sourced from `DeveloperRuntimeState`, not `DeveloperTools`).
    DebugOverlay,
    SlowMotion,
    // God mode (its own page under Developer): the master switch, then the
    // powers it gates.
    GodMode,
    GodBlink,
    GodAbilities,
    GodDoors,
    GodAddresses,
    GodLight,
    GodItems,
    GodHealth,
    GodMana,
    GodDamage,
    GodPhaseShots,
    // Inspectors.
    Inspector,
    WorldInspector,
    Gizmos,
    // Debug visuals.
    ShowHud,
    ShowHitboxes,
    FillDebugBoxes,
    MicroGrid,
    CameraFrame,
    Navigation,
    Journeys,
    ObservedGeometry,
    // Which observer the layer draws: every one, or one (a cycle over the
    // installed observers, GOBS-1).
    ObservedGeometryProvider,
    ObservedGeometrySubject,
    // Each body's box at its tick pose and at its drawn pose (GOBS-4).
    PresentedComparison,
    // Camera.
    OverviewCamera,
    // Profiles (cycles).
    DebugViewMode,
    DebugArtMode,
    PlayerBodyProfile,
    MovementProfile,
    // LDtk hot-reload (sourced from `WorldSourceHotReload`, not `DeveloperTools`).
    LdtkAutoApply,
    // Menu frontend (sourced from `InventoryUiBackend`, not `DeveloperTools`): the
    // in-menu equivalent of the `\` hotkey, cycling Grid ↔ Cube. A toggle (two
    // states) so SELECT flips it; works from BOTH backends since the Developer
    // screen is shared.
    MenuBackend,
    // Portal transit visual effect (sourced from the portal presentation
    // crate's `PortalEffectSelection`, not `DeveloperTools`): cycles the
    // compiled-in effects (view cones / legacy masks / off) for in-session
    // A/B comparison and profiling.
    PortalEffect,
    // Optional camera continuity mode for portal transits. Sourced from the
    // portal presentation crate's `PortalCameraContinuitySelection` resource,
    // not `DeveloperTools`, so the resource default is the only default.
    PortalCamera,
    // Ambient gravity direction (sourced from `BaseGravity`, not `DeveloperTools`):
    // cycles down → left → up → right. The in-menu equivalent of the `\` hotkey, so
    // sideways/inverted gravity is testable on mobile (no keyboard).
    Gravity,
    // The game's day clock (`DayClock`): an hour passes, or the day goes on to
    // its next phase. Each row shows what it moves.
    AdvanceHour,
    AdvanceDayPhase,
}

impl DevToggleId {
    /// Every developer toggle/cycle, grouped Global Flags → Inspectors → Debug
    /// Visuals → Camera → Profiles → LDtk, in display order. The first two
    /// (DebugOverlay/SlowMotion) and the trailing LdtkAutoApply are sourced from
    /// `DeveloperRuntimeState` / `WorldSourceHotReload` (not `DeveloperTools`). Physical
    /// keyboard chords are owned by the central developer-hotkey registry.
    pub const ALL: [Self; 39] = [
        // Pinned FIRST so it lands under the cursor the instant you drill into
        // Developer — the menu-frontend toggle is the one developers flip most.
        Self::MenuBackend,
        Self::DebugOverlay,
        Self::SlowMotion,
        Self::AdvanceHour,
        Self::AdvanceDayPhase,
        Self::GodMode,
        Self::GodBlink,
        Self::GodAbilities,
        Self::GodDoors,
        Self::GodAddresses,
        Self::GodLight,
        Self::GodItems,
        Self::GodHealth,
        Self::GodMana,
        Self::GodDamage,
        Self::GodPhaseShots,
        Self::Inspector,
        Self::WorldInspector,
        Self::Gizmos,
        Self::ShowHud,
        Self::ShowHitboxes,
        Self::FillDebugBoxes,
        Self::MicroGrid,
        Self::CameraFrame,
        Self::Navigation,
        Self::Journeys,
        Self::ObservedGeometry,
        Self::ObservedGeometryProvider,
        Self::ObservedGeometrySubject,
        Self::PresentedComparison,
        Self::OverviewCamera,
        Self::DebugViewMode,
        Self::DebugArtMode,
        Self::PlayerBodyProfile,
        Self::MovementProfile,
        Self::LdtkAutoApply,
        Self::PortalEffect,
        Self::PortalCamera,
        Self::Gravity,
    ];

    /// The God Mode page's rows, in display order: the master switch first.
    pub const GOD_MODE: [Self; 11] = [
        Self::GodMode,
        Self::GodBlink,
        Self::GodAbilities,
        Self::GodDoors,
        Self::GodAddresses,
        Self::GodLight,
        Self::GodItems,
        Self::GodHealth,
        Self::GodMana,
        Self::GodDamage,
        Self::GodPhaseShots,
    ];

    /// Whether this row is on the God Mode page, not the Developer page.
    pub fn is_god_mode(self) -> bool {
        Self::GOD_MODE.contains(&self)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::DebugOverlay => "Debug Overlay",
            Self::SlowMotion => "Slow Motion",
            Self::GodMode => "God Mode",
            Self::GodBlink => "Blink",
            Self::GodAbilities => "All Abilities",
            Self::GodDoors => "Bypass Door Locks",
            Self::GodAddresses => "Gate Addresses",
            Self::GodLight => "Light",
            Self::GodItems => "Every Item",
            Self::GodHealth => "Health",
            Self::GodMana => "Mana",
            Self::GodDamage => "Damage",
            Self::GodPhaseShots => "Boss Phase Shots",
            Self::Inspector => "Inspector",
            Self::WorldInspector => "World Inspector",
            Self::Gizmos => "Gizmos",
            Self::ShowHud => "Debug HUD",
            Self::ShowHitboxes => "Hitboxes",
            Self::FillDebugBoxes => "Fill Debug Boxes",
            Self::MicroGrid => "Micro Grid",
            Self::CameraFrame => "Camera Frame",
            Self::Navigation => "Navigation Graph",
            Self::Journeys => "Journeys",
            Self::ObservedGeometry => "Observed Geometry",
            Self::ObservedGeometryProvider => "Geometry Observer",
            Self::ObservedGeometrySubject => "Geometry Subject",
            Self::PresentedComparison => "Tick vs Drawn",
            Self::OverviewCamera => "Overview Camera",
            Self::DebugViewMode => "View Mode",
            Self::DebugArtMode => "Art Mode",
            Self::PlayerBodyProfile => "Body Profile",
            Self::MovementProfile => "Movement Profile",
            Self::LdtkAutoApply => "Take Saved Edits",
            Self::MenuBackend => "Menu Backend",
            Self::PortalEffect => "Portal FX",
            Self::PortalCamera => "Portal Camera",
            Self::Gravity => "Gravity",
            Self::AdvanceHour => "Advance 1 Hour",
            Self::AdvanceDayPhase => "Advance Time of Day",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::DebugOverlay => "Toggle the debug overlay (state, timers, gizmos).",
            Self::SlowMotion => "Toggle slow-motion for inspecting fast motion.",
            Self::GodMode => "Master switch. Off: play as a player does, whatever the powers below say.",
            Self::GodBlink => "Blink through walls and puzzle gates. Turn off to restore your usual blink abilities.",
            Self::GodAbilities => "Keep all abilities available across rooms while playtesting.",
            Self::GodDoors => "Use locked room exits without a key. Puzzle gates still work. Use Blink to pass through them.",
            Self::GodAddresses => "Every gate terminal lists every address. Nothing is learned.",
            Self::GodLight => "See dark rooms as if you carried the lantern.",
            Self::GodItems => "Pass every item check and wear any form, as if you carried every item. The bag does not change.",
            Self::GodHealth => "Hits take no health and do not knock you back.",
            Self::GodMana => "Your mana stays full.",
            Self::GodDamage => "Your hits deal overwhelming damage.",
            Self::GodPhaseShots => "Your shot takes a boss to its next phase.",
            Self::Inspector => "Show the reflected resource inspector windows.",
            Self::WorldInspector => "Show the full-world entity/resource inspector.",
            Self::Gizmos => "Master switch for Bevy gizmo overlays.",
            Self::ShowHud => "Toggle the debug HUD overlay.",
            Self::ShowHitboxes => "Draw body, hurt, and attack volumes.",
            Self::FillDebugBoxes => "Fill gizmo AABBs with a translucent tint.",
            Self::MicroGrid => "Draw an 8px subdivision grid over the tile grid.",
            Self::CameraFrame => "Draw the requested/actual camera frame rectangles.",
            Self::Journeys => "Show travelers, the routes they take and their progress.",
            Self::Navigation => "Draw where each navigating body can stand, and its hops and drops.",
            Self::ObservedGeometry => {
                "Draw what each geometry observer reports: the walls a body meets, what they replaced, combat volumes."
            }
            Self::ObservedGeometryProvider => {
                "Draw every geometry observer, or one: step through those installed (with the layer on)."
            }
            Self::ObservedGeometrySubject => "Select a live body, or use the subject of each view.",
            Self::PresentedComparison => {
                "Draw each body's box where the simulation tick put it (magenta) and where it is drawn (white)."
            }
            Self::OverviewCamera => "Zoom out to inspect large or stitched areas.",
            Self::DebugViewMode => "Cycle the debug view preset.",
            Self::DebugArtMode => "Cycle the debug art preset.",
            Self::PlayerBodyProfile => "Cycle the player body-size feel preset.",
            Self::MovementProfile => "Cycle the movement tuning preset.",
            Self::LdtkAutoApply => "Reload maps, content, dialogue, tuning and sprites when their files are saved.",
            Self::MenuBackend => {
                "Switch the menu frontend: Grid (flat) or Cube (3D). Same as the \\ key."
            }
            Self::PortalEffect => {
                "Cycle the portal transit visual (view cones / masks / off) for A/B profiling."
            }
            Self::PortalCamera => {
                "Cycle portal camera transit behavior: Pop / Continuous. Presentation-only."
            }
            Self::Gravity => "Cycle ambient gravity: Down / Left / Up / Right. Same as the \\ key.",
            Self::AdvanceHour => "Pass one hour of the game's day. It never goes back.",
            Self::AdvanceDayPhase => "Go on to the next morning, day, evening or night. It never goes back.",
        }
    }

    /// Whether this id is a cycle (vs a toggle). Cycles step value in place on
    /// LEFT/RIGHT; toggles flip on select.
    pub fn is_cycle(self) -> bool {
        matches!(
            self,
            Self::DebugViewMode
                | Self::DebugArtMode
                | Self::PlayerBodyProfile
                | Self::MovementProfile
                // MenuBackend cycles Grid ↔ Cube so its value label (the active
                // frontend name) shows in the row, like the other cycles.
                | Self::MenuBackend
                // PortalEffect cycles the compiled-in portal transit visuals
                // (view cones / masks / off) for A/B profiling.
                | Self::PortalEffect
                // PortalCamera cycles Pop ↔ Continuous from the portal presentation resource.
                | Self::PortalCamera
                // Gravity cycles the ambient direction (down/left/up/right).
                | Self::Gravity
                // Steps, not states: each press moves the day clock forward.
                | Self::AdvanceHour
                | Self::AdvanceDayPhase
                // The observers the geometry layer draws: all, or one.
                | Self::ObservedGeometrySubject
                | Self::ObservedGeometryProvider
        )
    }
}

/// A locale row in the Language stub. Only [`LocaleId::English`] is selectable;
/// the rest are listed (so the slot reads as "more coming") but disabled. Real
/// i18n is a later foundational pass — see `TODO.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LocaleId {
    English,
    Spanish,
    French,
    German,
    Japanese,
}

impl LocaleId {
    pub const ALL: [Self; 5] = [
        Self::English,
        Self::Spanish,
        Self::French,
        Self::German,
        Self::Japanese,
    ];

    /// The locale's display name (in its own language, the convention for a
    /// language picker).
    ///
    /// Japanese is named in English until it ships: its own name, 日本語,
    /// needs a CJK font, and the bundled UI font (Inter) has no CJK glyphs,
    /// so it drew as empty boxes. The Japanese locale brings that font, in
    /// the library's font policy (`authored/fonts.json`), and its own name
    /// with it.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Spanish => "Español",
            Self::French => "Français",
            Self::German => "Deutsch",
            Self::Japanese => "Japanese",
        }
    }

    /// Only English is wired today; the rest are placeholders.
    pub fn is_available(self) -> bool {
        matches!(self, Self::English)
    }
}

/// Identity of a top-level SYSTEM row, in display order. `Copy` so it rides a
/// renderer's cursor / dispatched action without allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SystemMenuEntryId {
    Radio,
    Video,
    Shaders,
    Audio,
    Controls,
    Gameplay,
    Language,
    /// Reset every persisted settings/dev resource back to defaults. Always
    /// present (mirrors the pause menu's Top-page `ResetAllSettings`).
    ResetAllSettings,
    /// Retire the live gameplay session and return to the multi-game host's
    /// title screen (the launcher), without quitting the process. Immediate
    /// action, placed just above Quit to Desktop — the softer of the two exits.
    QuitToHome,
    /// Quit the application to the desktop. Always present, immediate action
    /// (no drill screen), placed after Reset All Settings. Mirrors the pause
    /// menu's Top-page `Quit` (which is removed in a later phase).
    Quit,
    /// Dev-build only.
    Developer,
    /// The developer's god-mode powers: a submenu of `Developer`. Dev-build only.
    GodMode,
    StartSomething,
    /// Dev-build only.
    ResetNewGame,
    /// Per-action key/button rebinding.
    ///
    ///  a screen, not a settings category. It appears only where a
    /// composition supplies the bindings to rebind
    /// ([`SystemMenuModel::with_rebind`]), which is why it is not in
    /// `curated_options`: a build with no input stack has nothing to list and
    /// should show no row rather than an empty one.
    Rebind,
    /// The picture of the device the seat holds, with each bound action named
    /// on its control. Present where a composition attaches it
    /// ([`SystemMenuModel::with_layout`]), as `Rebind` is.
    Layout,
    /// End this local seat's play: the seat leaves, or the primary player
    /// removes it. The seat it names is the one that leaves. It appears only
    /// where a composition attaches it ([`SystemMenuModel::with_seat_departure`]),
    /// because only a game with joined local seats has one to remove.
    LeaveSeat(u8),
    ChooseHome(u8, u8),
    /// A row of the activity that the menu's player takes part in (a card
    /// table's rules), by its id. The activity supplies its words, and it
    /// appears only while a composition attaches it
    /// ([`SystemMenuModel::with_activity_rows`]).
    Activity(&'static str),
}

impl SystemMenuEntryId {
    /// The screen that opens this entry, when the entry is a submenu.
    pub fn parent(self) -> Option<Self> {
        match self {
            Self::Shaders => Some(Self::Video),
            Self::GodMode | Self::StartSomething => Some(Self::Developer),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Radio => "Radio",
            Self::Video => "Video",
            Self::Shaders => "Shaders",
            Self::Audio => "Audio",
            Self::Controls => "Controls",
            Self::Rebind => "Rebind Controls",
            Self::Layout => "Controller Layout",
            Self::LeaveSeat(_) => "Leave",
            Self::ChooseHome(..) => "Character",
            Self::Activity(_) => "Activity",
            Self::Gameplay => "Gameplay",
            Self::Language => "Language",
            Self::ResetAllSettings => "Reset All Settings",
            Self::QuitToHome => "Quit to Title",
            Self::Quit => "Quit to Desktop",
            Self::Developer => "Developer",
            Self::GodMode => "God Mode",
            Self::StartSomething => "Start something",
            Self::ResetNewGame => "Reset Sandbox",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Radio => "Pick the sandbox radio station (music plays as you browse).",
            Self::Video => "Display, camera, frame rate, and shaders.",
            Self::Shaders => "CRT, film grain, and other screen effects.",
            Self::Audio => "Master / music / SFX volume and mute.",
            Self::Controls => "Touch overlay, burst input, and stick deadzone.",
            Self::Rebind => "Put an action on a different key or button.",
            Self::Layout => "Every action, on the control it is bound to.",
            Self::ChooseHome(..) => "Change character at the next safe place.",
            Self::LeaveSeat(_) => "This player stops playing; the others play on.",
            Self::Activity(_) => "",
            Self::Gameplay => "Debug and quest HUD overlays.",
            Self::Language => "Interface language (English only for now).",
            Self::ResetAllSettings => "Restore every setting and developer tool to its default.",
            Self::QuitToHome => "Leave this session and return to the title screen.",
            Self::Quit => "Exit the game and return to the desktop.",
            Self::Developer => "Developer inspectors, debug visuals, and feel profiles.",
            Self::StartSomething => "Ask the simulation to start an activity.",
            Self::GodMode => "Developer powers: blink, abilities, doors, health, mana, damage, boss phases.",
            Self::ResetNewGame => "Wipe the save and respawn at the start room.",
        }
    }
}

/// A non-settings option row that lives only inside a System screen (Radio /
/// Language / Developer). Settings rows reuse [`SettingsOptionId`] instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SystemOptionId {
    /// Select a radio station by track index (auditions it, keeps the menu open).
    Radio(usize),
    /// Turn the radio off: the room's and the situation's music return.
    RadioOff,
    /// Select a locale (only English is enabled).
    Locale(LocaleId),
    /// Toggle/cycle a developer tool.
    Dev(DevToggleId),
    Trigger(usize),
    /// Capture a new control for this action.
    Rebind(ambition_input::InputAction),
}

/// A momentary, screen-less SYSTEM action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SystemMenuAction {
    /// Wipe the save and respawn at the start room, then close the menu.
    ResetNewGame,
    /// Reset every persisted settings/dev resource to defaults, then close the
    /// menu. Mirrors the pause menu's `SettingsItem::ResetAllSettings`.
    ResetAllSettings,
    /// Retire the live session and return to the host title screen (the app's
    /// dispatch writes `ShellCommand::QuitToHome`), then close the menu. The
    /// enum stays a pure semantic marker — the shell dependency lives in the
    /// app's dispatcher, not this engine crate.
    QuitToHome,
    /// Quit the application to the desktop (writes `AppExit::Success`), then
    /// close the menu. Mirrors the pause menu's Top-page `Quit`.
    Quit,
    /// The named local seat leaves the session (the app writes the leave as a
    /// stamped simulation intent and releases the seat's controller), then
    /// close the menu.
    LeaveSeat(u8),
    ChooseHome(u8, u8),
    /// The activity's row was chosen (the app tells the activity), then close
    /// the menu.
    Activity(&'static str),
}

/// What a top-level [`SystemMenuEntry`] does when selected.
#[derive(Clone, Debug, PartialEq)]
pub enum SystemMenuTarget {
    /// Drill into a curated settings category: its option rows are
    /// [`SettingsOption`]s pulled live from the settings IR.
    Settings(Vec<SettingsOption>),
    /// Drill into the radio station list.
    Radio(Vec<RadioRow>),
    /// Drill into the language picker.
    Language(Vec<LocaleRow>),
    /// Drill into developer toggles: the Developer page, or its God Mode
    /// submenu.
    Developer(Vec<DevRow>),
    Triggers(std::sync::Arc<[TriggerRow]>),
    /// Drill into the per-action rebind list.
    Rebind(Vec<RebindRow>),
    /// Drill into the picture of the seat's device.
    Layout(LayoutPage),
    /// Fire an immediate action (no screen).
    Action(SystemMenuAction),
}

/// One rebindable action in the Rebind screen.
///
///  not a [`SettingsOption`], and that is the shape decision. The settings
/// IR is one option per settings FIELD; there are twenty-odd rebindable actions
/// and they are not fields. They are rows over the seat's LIVE map, which is why
/// `binding` is a rendered label rather than a value the row owns — a rebind
/// that did not follow the projection would be the hand-maintained table
/// `SeatBindings` exists to delete.
#[derive(Clone, Debug, PartialEq)]
pub struct RebindRow {
    /// The action that this row changes.
    pub action: ambition_input::InputAction,
    /// What to call it on screen.
    pub label: String,
    /// The control it is on now, already spelled in the seat's own pad
    /// vocabulary. Empty when nothing binds it.
    pub binding: String,
    /// Other actions this control also drives. Reported, never refused — Escape
    /// is deliberately both `Start` and `MenuBack`.
    pub also: Vec<String>,
}

/// The controller-layout screen: a device picture and what each control does.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutPage {
    /// The device picture's asset path.
    pub image: String,
    /// The picture's full size in pixels, the space `spots` are in.
    pub size: (f32, f32),
    /// Each bound control the picture places, and the actions on it.
    pub spots: Vec<LayoutSpot>,
}

/// One control on the layout screen.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutSpot {
    /// The actions bound to this control, as shown (`Jump, Menu Select`).
    pub label: String,
    /// The control's centre in the picture, in its full-size pixels.
    pub center: (f32, f32),
}

/// One radio station row in the Radio screen.
#[derive(Clone, Debug, PartialEq)]
pub struct RadioRow {
    /// Track index into the audio library (what `select_radio_station` resolves).
    pub index: usize,
    pub label: String,
    /// Whether this is the currently-playing station.
    pub active: bool,
}

/// One locale row in the Language screen.
#[derive(Clone, Debug, PartialEq)]
pub struct LocaleRow {
    pub id: LocaleId,
    pub label: String,
    pub available: bool,
    pub active: bool,
}

/// One developer toggle/cycle row in the Developer screen.
#[derive(Clone, Debug, PartialEq)]
pub struct DevRow {
    pub id: DevToggleId,
    pub label: String,
    pub value_label: String,
    pub kind: SettingsOptionKind,
}

/// One top-level SYSTEM row.
#[derive(Clone, Debug, PartialEq)]
pub struct SystemMenuEntry {
    pub id: SystemMenuEntryId,
    pub label: String,
    pub description: String,
    pub target: SystemMenuTarget,
}

/// The whole SYSTEM menu as data: an ordered list of top-level entries. Build it
/// with [`SystemMenuModel::build`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SystemMenuModel {
    pub entries: Vec<SystemMenuEntry>,
    submenus: Vec<SystemMenuEntry>,
}

/// A live snapshot of the radio station list, passed into [`SystemMenuModel::build`]
/// so the IR stays ECS-free. The cube fills this from `RadioStationState` +
/// `AudioLibrary` (under the `audio` feature); in audio-less builds it is empty
/// and the Radio screen lists nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RadioSnapshot {
    /// `(track_index, display_name)` in library order.
    pub stations: Vec<(usize, String)>,
    /// The selected station's track index; `None` while the radio is off.
    pub active: Option<usize>,
    /// What is heard now, which a boss or encounter cue can make other than
    /// the selected station. `None` is silence.
    pub now_playing: Option<String>,
}

/// A live snapshot of the developer toggles, passed into [`SystemMenuModel::build`]
/// so the IR does not depend on `DeveloperTools` directly. The cube fills this from
/// the `DeveloperTools` resource.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DevSnapshot {
    pub triggers: std::sync::Arc<[TriggerRow]>,
    pub values: Vec<(DevToggleId, bool, Cow<'static, str>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TriggerRow {
    pub label: String,
    pub line: String,
    pub refusal: Option<String>,
}

impl DevSnapshot {
    /// `(toggle, on)` for a bool toggle.
    pub fn toggle(id: DevToggleId, on: bool) -> (DevToggleId, bool, Cow<'static, str>) {
        (id, on, Cow::Borrowed(if on { "ON" } else { "OFF" }))
    }
    /// `(cycle, value_label)` for a cycle.
    ///
    /// `Cow`, not `String`: callers pass `&'static str` labels, and this snapshot
    /// is rebuilt every frame on every face because the cube's rebuild key
    /// carries it. A borrowed label costs no allocation; an owned label still works.
    pub fn cycle(
        id: DevToggleId,
        value_label: impl Into<Cow<'static, str>>,
    ) -> (DevToggleId, bool, Cow<'static, str>) {
        (id, false, value_label.into())
    }
}

/// The settings-option ids surfaced by each settings category on the SYSTEM face, in pause-menu
/// page order.
fn curated_options(id: SystemMenuEntryId) -> &'static [SettingsOptionId] {
    match id {
        SystemMenuEntryId::Video => &[
            SettingsOptionId::VisualQuality,
            SettingsOptionId::RainOnCharacters,
            SettingsOptionId::DisplayMode,
            SettingsOptionId::CameraZoom,
            SettingsOptionId::CameraAspect,
            SettingsOptionId::CameraFraming,
            SettingsOptionId::ViewShape,
            SettingsOptionId::LocalViewLayout,
            SettingsOptionId::Flashes,
            SettingsOptionId::PortalWindows,
            SettingsOptionId::Colorblind,
            SettingsOptionId::ShowFps,
            SettingsOptionId::FramePacing,
            SettingsOptionId::Vsync,
        ],
        SystemMenuEntryId::Audio => &[
            SettingsOptionId::MasterVolume,
            SettingsOptionId::MusicVolume,
            SettingsOptionId::SfxVolume,
            SettingsOptionId::Mute,
            SettingsOptionId::SfxVariation,
        ],
        SystemMenuEntryId::Controls => &[
            SettingsOptionId::KeyboardPreset,
            SettingsOptionId::ControllerProfile,
            SettingsOptionId::LeftStickDeadzone,
            SettingsOptionId::RightStickDeadzone,
            SettingsOptionId::TriggerPress,
            SettingsOptionId::TriggerRelease,
            SettingsOptionId::DpadMenuNav,
            SettingsOptionId::InvertAimY,
            SettingsOptionId::TapJump,
            SettingsOptionId::FlickSmash,
            SettingsOptionId::BurstInputMode,
            SettingsOptionId::RightStickMode,
            SettingsOptionId::ControlHints,
            SettingsOptionId::TouchControls,
            SettingsOptionId::ToggleGamepadButton,
            SettingsOptionId::TouchLeftScale,
            SettingsOptionId::TouchRightScale,
            SettingsOptionId::MenuTapMode,
            SettingsOptionId::ResetControlFiltering,
        ],
        SystemMenuEntryId::Gameplay => &[
            SettingsOptionId::Difficulty,
            SettingsOptionId::Assist,
            SettingsOptionId::PlayerDamage,
            SettingsOptionId::CameraReferenceFrame,
            SettingsOptionId::MovementFrameMode,
            SettingsOptionId::AimFrameMode,
            SettingsOptionId::AcceptLocalJoins,
            SettingsOptionId::CoopFriendlyFire,
            SettingsOptionId::CoopRespawnBesidePartner,
            SettingsOptionId::CoopPreset,
            SettingsOptionId::PartyTravel,
            SettingsOptionId::PartyReturn,
            SettingsOptionId::DebugHud,
            SettingsOptionId::QuestHud,
            SettingsOptionId::TraceAutoDump,
            SettingsOptionId::PauseInputUnfocused,
        ],
        _ => &[],
    }
}

impl SystemMenuModel {
    /// Attach the per-action rebind screen, built from a seat's live bindings.
    ///
    /// This is a separate step, not a `build` parameter. A composition with no
    /// input stack has no bindings, so it shows no row rather than an empty screen.
    ///
    /// Placed immediately after `Controls`, because that is where a player looks
    /// for it; appended if this build has no Controls entry.
    /// for it; appended if this build has no Controls entry.
    /// Attach the controller-layout screen, after the rebind screen (or after
    /// Controls when there is none). A page that places no action is not
    /// attached.
    pub fn with_layout(mut self, page: LayoutPage) -> Self {
        if page.spots.is_empty() {
            return self;
        }
        let entry = SystemMenuEntry {
            id: SystemMenuEntryId::Layout,
            label: SystemMenuEntryId::Layout.label().to_string(),
            description: SystemMenuEntryId::Layout.description().to_string(),
            target: SystemMenuTarget::Layout(page),
        };
        let after = [SystemMenuEntryId::Rebind, SystemMenuEntryId::Controls]
            .into_iter()
            .find_map(|id| self.entries.iter().position(|e| e.id == id));
        match after {
            Some(index) => self.entries.insert(index + 1, entry),
            None => self.entries.push(entry),
        }
        self
    }

    pub fn with_rebind(mut self, rows: Vec<RebindRow>) -> Self {
        if rows.is_empty() {
            return self;
        }
        let entry = SystemMenuEntry {
            id: SystemMenuEntryId::Rebind,
            label: SystemMenuEntryId::Rebind.label().to_string(),
            description: SystemMenuEntryId::Rebind.description().to_string(),
            target: SystemMenuTarget::Rebind(rows),
        };
        match self
            .entries
            .iter()
            .position(|e| e.id == SystemMenuEntryId::Controls)
        {
            Some(index) => self.entries.insert(index + 1, entry),
            None => self.entries.push(entry),
        }
        self
    }

    /// Attach the departure rows a seat's menu offers: `Leave Game` when the
    /// menu's own seat may leave, and `Remove Player N` for each other seat
    /// this menu may remove (seat `n` is shown as Player `n + 1`). Placed just
    /// above Quit to Title, beside the other ways out.
    pub fn with_seat_departure(mut self, own: Option<u8>, others: &[u8]) -> Self {
        let rows = own
            .map(|seat| (seat, "Leave Game".to_string(), "Stop playing; the others play on.".to_string()))
            .into_iter()
            .chain(others.iter().map(|&seat| {
                (
                    seat,
                    format!("Remove Player {}", u16::from(seat) + 1),
                    format!("Player {} stops playing; the others play on.", u16::from(seat) + 1),
                )
            }));
        let at = self
            .entries
            .iter()
            .position(|e| e.id == SystemMenuEntryId::QuitToHome)
            .unwrap_or(self.entries.len());
        for (offset, (seat, label, description)) in rows.enumerate() {
            self.entries.insert(
                at + offset,
                SystemMenuEntry {
                    id: SystemMenuEntryId::LeaveSeat(seat),
                    label,
                    description,
                    target: SystemMenuTarget::Action(SystemMenuAction::LeaveSeat(seat)),
                },
            );
        }
        self
    }

    pub fn with_home_choices(mut self, choices: &[(u8, u8, String)]) -> Self {
        for (seat, index, label) in choices {
            let id = SystemMenuEntryId::ChooseHome(*seat, *index);
            let at = self.entries.iter().position(|e| e.id == SystemMenuEntryId::LeaveSeat(*seat))
                .unwrap_or(self.entries.len());
            self.entries.insert(at, SystemMenuEntry {
                id,
                label: label.clone(),
                description: "Change character at the next safe place.".to_owned(),
                target: SystemMenuTarget::Action(SystemMenuAction::ChooseHome(*seat, *index)),
            });
        }
        self
    }

    /// Attach the rows of the activity that the menu's player takes part in, as
    /// `(id, label, description)`, above everything else: what the player does
    /// now comes before the settings.
    pub fn with_activity_rows(mut self, rows: impl IntoIterator<Item = (&'static str, String, String)>) -> Self {
        let rows = rows.into_iter().map(|(id, label, description)| SystemMenuEntry {
            id: SystemMenuEntryId::Activity(id),
            label,
            description,
            target: SystemMenuTarget::Action(SystemMenuAction::Activity(id)),
        });
        self.entries.splice(0..0, rows);
        self
    }

    /// Build the live system menu. `radio` and `dev` are host snapshots; pass
    /// defaults where those subsystems are absent. Developer and Reset Sandbox
    /// appear only in dev builds ([`DEV_BUILD`]).
    pub fn build(settings: &UserSettings, radio: &RadioSnapshot, dev: &DevSnapshot) -> Self {
        let model = settings_menu_model(settings);
        let settings_entry = |id: SystemMenuEntryId, wanted: &[SettingsOptionId]| -> SystemMenuEntry {
            // Pull each wanted option's LIVE IR entry (value label + kind) so the
            // System face can never drift from the pause menu's settings.
            let options: Vec<SettingsOption> = wanted
                .iter()
                .filter_map(|want| {
                    model
                        .categories
                        .iter()
                        .flat_map(|c| c.options.iter())
                        .find(|o| o.id == *want)
                        .cloned()
                })
                .collect();
            SystemMenuEntry {
                id,
                label: id.label().to_string(),
                description: id.description().to_string(),
                target: SystemMenuTarget::Settings(options),
            }
        };

        let mut entries = Vec::new();

        // Radio.
        let radio_rows: Vec<RadioRow> = radio
            .stations
            .iter()
            .map(|(index, name)| RadioRow {
                index: *index,
                label: name.clone(),
                active: radio.active == Some(*index),
            })
            .collect();
        entries.push(SystemMenuEntry {
            id: SystemMenuEntryId::Radio,
            label: SystemMenuEntryId::Radio.label().to_string(),
            description: SystemMenuEntryId::Radio.description().to_string(),
            target: SystemMenuTarget::Radio(radio_rows),
        });

        // Settings categories. Video also has a Shaders submenu.
        for id in [
            SystemMenuEntryId::Video,
            SystemMenuEntryId::Audio,
            SystemMenuEntryId::Controls,
            SystemMenuEntryId::Gameplay,
        ] {
            entries.push(settings_entry(id, curated_options(id)));
        }

        // Language (stub).
        let locale_rows: Vec<LocaleRow> = LocaleId::ALL
            .iter()
            .map(|id| LocaleRow {
                id: *id,
                label: id.display_name().to_string(),
                available: id.is_available(),
                // English is the only active locale today.
                active: matches!(id, LocaleId::English),
            })
            .collect();
        entries.push(SystemMenuEntry {
            id: SystemMenuEntryId::Language,
            label: SystemMenuEntryId::Language.label().to_string(),
            description: SystemMenuEntryId::Language.description().to_string(),
            target: SystemMenuTarget::Language(locale_rows),
        });

        // Reset All Settings: an immediate Action entry, ALWAYS present (it
        // mirrors the pause menu's Top-page `ResetAllSettings`, which is not
        // dev-gated). Placed just before the dev-only entries so it sits near
        // Reset Sandbox.
        entries.push(SystemMenuEntry {
            id: SystemMenuEntryId::ResetAllSettings,
            label: SystemMenuEntryId::ResetAllSettings.label().to_string(),
            description: SystemMenuEntryId::ResetAllSettings
                .description()
                .to_string(),
            target: SystemMenuTarget::Action(SystemMenuAction::ResetAllSettings),
        });

        // Quit to Title: return to the host's title screen (retire the session),
        // the softer exit — placed just above Quit to Desktop.
        entries.push(SystemMenuEntry {
            id: SystemMenuEntryId::QuitToHome,
            label: SystemMenuEntryId::QuitToHome.label().to_string(),
            description: SystemMenuEntryId::QuitToHome.description().to_string(),
            target: SystemMenuTarget::Action(SystemMenuAction::QuitToHome),
        });

        // Quit to Desktop: always present, immediate action, placed right after
        // Reset All Settings (and before the dev-only entries).
        entries.push(SystemMenuEntry {
            id: SystemMenuEntryId::Quit,
            label: SystemMenuEntryId::Quit.label().to_string(),
            description: SystemMenuEntryId::Quit.description().to_string(),
            target: SystemMenuTarget::Action(SystemMenuAction::Quit),
        });

        // Developer + Reset Sandbox: DEV-BUILD GATED.
        let mut submenus = Vec::new();
        if DEV_BUILD {
            let dev_row = |id: &DevToggleId| {
                let (on, value_label) = dev
                    .values
                    .iter()
                    .find(|(d, _, _)| d == id)
                    .map(|(_, on, label)| (*on, label.to_string()))
                    .unwrap_or((false, if id.is_cycle() { "—" } else { "OFF" }.to_string()));
                let kind = if id.is_cycle() {
                    SettingsOptionKind::Cycle { index: 0, count: 1 }
                } else {
                    SettingsOptionKind::Toggle(on)
                };
                DevRow {
                    id: *id,
                    label: id.label().to_string(),
                    value_label,
                    kind,
                }
            };
            let dev_rows: Vec<DevRow> = DevToggleId::ALL.iter().filter(|id| !id.is_god_mode()).map(dev_row).collect();
            entries.push(SystemMenuEntry {
                id: SystemMenuEntryId::Developer,
                label: SystemMenuEntryId::Developer.label().to_string(),
                description: SystemMenuEntryId::Developer.description().to_string(),
                target: SystemMenuTarget::Developer(dev_rows),
            });
            submenus.push(SystemMenuEntry {
                id: SystemMenuEntryId::GodMode,
                label: SystemMenuEntryId::GodMode.label().to_string(),
                description: SystemMenuEntryId::GodMode.description().to_string(),
                target: SystemMenuTarget::Developer(DevToggleId::GOD_MODE.iter().map(dev_row).collect()),
            });
            if !dev.triggers.is_empty() {
                let id = SystemMenuEntryId::StartSomething;
                submenus.push(SystemMenuEntry {
                    id,
                    label: id.label().into(),
                    description: id.description().into(),
                    target: SystemMenuTarget::Triggers(dev.triggers.clone()),
                });
            }
            entries.push(SystemMenuEntry {
                id: SystemMenuEntryId::ResetNewGame,
                label: SystemMenuEntryId::ResetNewGame.label().to_string(),
                description: SystemMenuEntryId::ResetNewGame.description().to_string(),
                target: SystemMenuTarget::Action(SystemMenuAction::ResetNewGame),
            });
        }

        let shader_ids: Vec<_> = shader_option_ids().collect();
        submenus.push(settings_entry(SystemMenuEntryId::Shaders, &shader_ids));
        SystemMenuModel { entries, submenus }
    }

    /// The entry with the given id, if present (absent dev entries return `None`
    /// in non-dev builds).
    pub fn entry(&self, id: SystemMenuEntryId) -> Option<&SystemMenuEntry> {
        self.all_entries().find(|e| e.id == id)
    }

    /// All screens and actions, including submenus.
    pub fn all_entries(&self) -> impl Iterator<Item = &SystemMenuEntry> {
        self.entries.iter().chain(&self.submenus)
    }

    /// The entries directly below a screen.
    pub fn children(&self, parent: SystemMenuEntryId) -> impl Iterator<Item = &SystemMenuEntry> {
        self.submenus.iter().filter(move |entry| entry.id.parent() == Some(parent))
    }
}

#[cfg(test)]
mod tests;
