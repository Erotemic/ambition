//! The `DeveloperTools` resource (debug toggles + inspector state) + helpers.

use super::*;
use ambition_platformer2d_core as ae;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const HITBOX_PROVIDERS: &[&str] = &[
    "body.material",
    "combat.hurt",
    "combat.breakables",
    "combat.strikes",
    "combat.move_preview",
    "combat.projectiles",
    "combat.contact",
];

/// The body context of a geometry query.
#[derive(Reflect, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GeometrySubjectSelection {
    #[default]
    View,
    Room,
    Body(String),
}

/// God mode: the developer's powers, behind one master switch.
///
/// Off, the game plays as a player plays it, whatever the powers below say;
/// on, each power that is on applies. The powers keep their values while the
/// master switch is off, so turning god mode on again restores them.
///
/// God Blink and All Abilities are also God Mode rows. Their selections stay
/// in [`DeveloperTools::god_blink_experiences`] and
/// [`DeveloperTools::unlock_all_abilities`], the persisted mirrors of the
/// editable ability set; the master switch gates them where the ability mask
/// is admitted.
#[derive(Reflect, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GodMode {
    /// The master switch.
    pub enabled: bool,
    /// A hit on a controlled body takes no health.
    pub undying: bool,
    /// A controlled body's mana stays full.
    pub full_mana: bool,
    /// A hit from a controlled body deals overwhelming damage.
    pub overwhelming_damage: bool,
    /// A controlled body's shot takes a boss to its next phase.
    pub phase_skipping_shots: bool,
    /// Every locked door and gated lock wall is used as if open; its lock
    /// stays as it was.
    pub open_locked_doors: bool,
    /// Every gate terminal lists every address; no knowledge is written.
    pub every_address: bool,
    /// A controlled body has the lantern's light without a lantern.
    pub light: bool,
    /// Every check of the bag passes as if it held every item; the bag does
    /// not change. On in a run a person plays ([`DeveloperTools::for_play`]).
    /// Its key in the file is not its first one, `every_item`, which files
    /// hold as off from before it was on by default.
    #[serde(rename = "all_items", default = "on")]
    pub every_item: bool,
}

fn on() -> bool {
    true
}

impl Default for GodMode {
    /// The master switch on, with only All Abilities (a separate field) on by
    /// default, as before god mode had a page.
    fn default() -> Self {
        Self {
            enabled: true,
            undying: false,
            full_mana: false,
            overwhelming_damage: false,
            phase_skipping_shots: false,
            open_locked_doors: false,
            every_address: false,
            light: false,
            every_item: false,
        }
    }
}

impl GodMode {
    /// The powers the simulation honours now: none while god mode is off.
    pub fn powers(&self) -> ae::DeveloperPowers {
        if !self.enabled {
            return ae::DeveloperPowers::default();
        }
        ae::DeveloperPowers {
            undying: self.undying,
            full_mana: self.full_mana,
            overwhelming_damage: self.overwhelming_damage,
            phase_skipping_shots: self.phase_skipping_shots,
            open_locked_doors: self.open_locked_doors,
            know_every_address: self.every_address,
            carry_light: self.light,
            every_item: self.every_item,
        }
    }
}

/// Top-level switches for debug UI and gizmo layers.
#[derive(Resource, Reflect, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[reflect(Resource)]
#[serde(default)]
pub struct DeveloperTools {
    /// God mode: the master switch and the powers behind it.
    pub god_mode: GodMode,
    /// Keep authored ability access limits open during playtesting (a God
    /// Mode row; applies only while god mode is on).
    pub unlock_all_abilities: bool,
    /// Experiences that keep God Blink enabled between sessions (a God Mode
    /// row; applies only while god mode is on).
    pub god_blink_experiences: std::collections::BTreeSet<String>,
    /// Show the reflected resource inspector windows.
    pub inspector_visible: bool,
    /// Show the heavier full-world entity/resource inspector.
    pub world_inspector_visible: bool,
    /// Edit the room on screen: select, move and remove its cards, props and
    /// placements (the app's `dev::room_editor`). Not kept between sessions.
    #[serde(skip)]
    pub room_editor_visible: bool,
    /// Master switch for Bevy gizmo overlays. `F1` still controls the old HUD/debug mode.
    pub gizmos_enabled: bool,
    pub show_hud: bool,
    /// Keep the HUD compact now that the inspector exposes detailed live state.
    pub compact_hud: bool,
    pub debug_view_mode: DebugViewMode,
    pub debug_art_mode: DebugArtMode,
    pub show_room_bounds: bool,
    #[serde(alias = "show_world_blocks")]
    pub show_surface_vectors: bool,
    pub show_loading_zones: bool,
    pub show_player_hitbox: bool,
    pub show_player_vectors: bool,
    pub show_blink_preview: bool,
    pub show_combat_preview: bool,
    pub show_feature_hitboxes: bool,
    pub show_health_bars: bool,
    pub show_moving_platform: bool,
    /// Draw an 8px subdivision grid over the authored 16px tile grid.
    /// Useful for checking whether a level needs half-tile/freeform collision
    /// affordances without changing LDtk art scale yet.
    pub show_micro_grid: bool,
    /// Draw the current requested/actual camera frame rectangles. Kept separate
    /// from player vectors because the camera rectangles are intentionally huge
    /// and can be visually mistaken for a player-local hitbox.
    pub show_camera_frame: bool,
    /// Draw the surface graph each navigating body is advised from: where it
    /// can stand, and its hops and drops.
    pub show_navigation: bool,
    /// Draw every installed geometry observer's answer for the shown room
    /// (`ambition_geometry_observation`): the walls as composed and as the
    /// player meets them, the authored blocks they replace, and the combat
    /// volumes. Nothing is asked for while it is off.
    pub show_observed_geometry: bool,
    /// The one geometry observer F1 draws, or the preset's (`None`), GOBS-1.
    /// A name the installed observers no longer have draws nothing.
    pub observed_geometry_only: Option<String>,
    /// Follow the view, inspect the room, or select a stable body identity.
    pub observed_geometry_subject: GeometrySubjectSelection,
    /// Selectable live bodies. The collector updates this list on demand.
    #[serde(skip)]
    #[reflect(ignore)]
    pub observed_geometry_subjects: Vec<String>,
    /// The observers the debug view preset draws when no one observer is
    /// chosen, by name or by namespace (an entry ending in `.`), GOBS-4: an
    /// observer installed later in a preset's namespace joins it. Empty: every
    /// observer.
    pub observed_geometry_preset: Vec<String>,
    /// Providers hidden from the preset by manual layer switches.
    pub observed_geometry_excluded: Vec<String>,
    /// The installed observers' names, which the cycle steps through:
    /// published by F1's collector while the layer is on. Not a setting.
    #[serde(skip)]
    #[reflect(ignore)]
    pub observed_geometry_providers: Vec<String>,
    /// Draw each body's box where the tick put it and where this frame draws
    /// it, side by side (GOBS-4).
    pub show_presented_comparison: bool,
    pub show_rebound_vectors: bool,
    /// Toggle a zoomed-out camera for inspecting large or stitched active areas.
    pub overview_camera: bool,
    /// Orthographic scale used while overview camera is enabled.
    pub overview_camera_scale: f32,
    /// The room editor's pan: the world point the camera looks at instead
    /// of the player, at the overview scale. Not kept between sessions.
    #[serde(skip)]
    #[reflect(ignore)]
    pub camera_look_at: Option<ae::Vec2>,
    /// The room editor's zoom while it looks at `camera_look_at`: the view
    /// over the ordinary one. Not kept between sessions.
    #[serde(skip, default = "one")]
    #[reflect(ignore)]
    pub camera_look_scale: f32,
    /// A tool's overview for one photograph (the room jump's `overview`):
    /// the scale, in place of the overview settings, which a photograph must
    /// not change (they are saved). Not kept between sessions.
    #[serde(skip)]
    #[reflect(ignore)]
    pub photograph_overview: Option<f32>,

    // Manual override for camera zoom tweaking
    pub camera_view_override_enabled: bool,
    pub camera_view_w: f32,
    pub camera_view_h: f32,

    /// When true, sprite/visual rendering is suppressed so only hitbox gizmos
    /// are visible. Useful for diagnosing spatial mismatches between art and
    /// collision geometry without sprite occlusion.
    pub hide_sprites: bool,
    /// When true, every textured sprite is replaced with a colored rectangle
    /// sized to the gameplay/debug volume. Owned by `debug_art_mode` together
    /// with `hide_sprites`; if stale state ever leaves both true, placeholder
    /// mode wins so the rectangles remain visible.
    pub placeholder_sprites: bool,
    /// When true, gizmo AABBs are drawn with a translucent fill in addition
    /// to their outline. Makes overlapping volumes and empty regions easier
    /// to read at a glance.
    pub fill_debug_boxes: bool,
    /// High-level movement collider size preset for sandbox feel testing.
    pub player_body_profile: PlayerBodyProfile,
    /// High-level movement tuning preset for sandbox feel testing.
    pub movement_profile: MovementProfile,
}

impl DeveloperTools {
    /// The tools of a run a person plays with no file of their own: every
    /// item is at hand. A test's app keeps [`DeveloperTools::default`], whose
    /// bag is only what it holds.
    pub fn for_play() -> Self {
        let mut tools = Self::default();
        tools.god_mode.every_item = true;
        tools
    }
}

impl Default for DeveloperTools {
    fn default() -> Self {
        let phone_demo = cfg!(target_os = "android");
        let debug_view_mode = if phone_demo {
            DebugViewMode::Gameplay
        } else {
            DebugViewMode::Authoring
        };
        let debug_art_mode = if phone_demo {
            DebugArtMode::Normal
        } else {
            debug_view_mode.recommended_art_mode()
        };
        let mut tools = Self {
            god_mode: GodMode::default(),
            unlock_all_abilities: true,
            god_blink_experiences: Default::default(),
            inspector_visible: false,
            world_inspector_visible: false,
            room_editor_visible: false,
            // Desktop keeps the detailed layers ready behind the shared
            // debug-overlay gate. Android also disables the heavier layers so
            // the touch HUD and gameplay viewport remain usable on a small screen.
            gizmos_enabled: !phone_demo,
            show_hud: !phone_demo,
            compact_hud: true,
            debug_view_mode,
            debug_art_mode,
            show_room_bounds: false,
            show_surface_vectors: false,
            show_loading_zones: false,
            show_player_hitbox: false,
            show_player_vectors: false,
            show_blink_preview: false,
            show_combat_preview: false,
            show_feature_hitboxes: false,
            show_health_bars: false,
            show_moving_platform: false,
            show_micro_grid: false,
            show_camera_frame: false,
            show_navigation: false,
            show_observed_geometry: false,
            observed_geometry_only: None,
            observed_geometry_subject: GeometrySubjectSelection::View,
            observed_geometry_subjects: Vec::new(),
            observed_geometry_preset: Vec::new(),
            observed_geometry_excluded: Vec::new(),
            observed_geometry_providers: Vec::new(),
            show_presented_comparison: false,
            show_rebound_vectors: false,
            overview_camera: false,
            overview_camera_scale: 2.35,
            camera_look_at: None,
            camera_look_scale: 1.0,
            photograph_overview: None,
            camera_view_override_enabled: false,
            camera_view_w: 800.0,
            camera_view_h: 450.0,
            hide_sprites: false,
            placeholder_sprites: false,
            fill_debug_boxes: false,
            player_body_profile: PlayerBodyProfile::default(),
            movement_profile: MovementProfile::default(),
        };
        tools.apply_debug_view_mode(debug_view_mode, !phone_demo);
        tools.apply_debug_art_mode(debug_art_mode);
        tools
    }
}

impl DeveloperTools {
    /// Step through view, room and live body contexts.
    pub fn cycle_observed_geometry_subject(&mut self, dir: i32) {
        let choices: Vec<_> = [GeometrySubjectSelection::View, GeometrySubjectSelection::Room].into_iter()
            .chain(self.observed_geometry_subjects.iter().cloned().map(GeometrySubjectSelection::Body)).collect();
        let at = choices.iter().position(|choice| *choice == self.observed_geometry_subject).unwrap_or(0);
        let next = (at as i32 + dir).rem_euclid(choices.len() as i32) as usize;
        self.observed_geometry_subject = choices[next].clone();
    }

    pub fn observed_subject_label(&self) -> &str {
        match &self.observed_geometry_subject {
            GeometrySubjectSelection::View => "view subject",
            GeometrySubjectSelection::Room => "room view",
            GeometrySubjectSelection::Body(id) => id,
        }
    }

    /// Step through the preset and installed providers.
    pub fn cycle_observed_geometry_provider(&mut self, dir: i32) {
        let choices: Vec<Option<&String>> =
            std::iter::once(None).chain(self.observed_geometry_providers.iter().map(Some)).collect();
        let at = choices.iter().position(|choice| choice.map(String::as_str) == self.observed_geometry_only.as_deref());
        let next = match (at, dir < 0) {
            (None, _) => 0,
            (Some(at), false) => (at + 1) % choices.len(),
            (Some(at), true) => (at + choices.len() - 1) % choices.len(),
        };
        self.observed_geometry_only = choices[next].cloned();
    }

    /// The observed-geometry selection, as the menu row shows it.
    pub fn observed_geometry_label(&self) -> String {
        match (&self.observed_geometry_only, self.observed_geometry_preset.is_empty()) {
            (Some(only), _) => only.clone(),
            (None, true) => "all".to_string(),
            (None, false) => self.observed_geometry_preset.join(" "),
        }
    }

    /// What F1's observed geometry shows, or the switch that hides it
    /// (GOBS-4): the HUD's line, so an empty overlay names its cause.
    pub fn observed_geometry_status(&self, debug_enabled: bool) -> String {
        if !self.show_observed_geometry {
            "off (Observed Geometry)".to_string()
        } else if !debug_enabled {
            "hidden: the debug overlay is off".to_string()
        } else if !self.gizmos_enabled {
            "hidden: Gizmos is off".to_string()
        } else {
            self.observed_geometry_label()
        }
    }

    /// Does F1 draw the observer `provider` now: the one chosen, else the
    /// preset's.
    pub fn draws_observer(&self, provider: &str) -> bool {
        match &self.observed_geometry_only {
            Some(only) => only == provider,
            None => {
                !self.observed_geometry_excluded.iter().any(|entry| entry == provider)
                    && (self.observed_geometry_preset.is_empty()
                    || self.observed_geometry_preset.iter().any(|entry| {
                        if entry.ends_with('.') { provider.starts_with(entry.as_str()) } else { entry == provider }
                    }))
            }
        }
    }

    pub fn apply_debug_view_mode(&mut self, mode: DebugViewMode, apply_art_recommendation: bool) {
        self.debug_view_mode = mode;
        if mode != DebugViewMode::Custom {
            self.observed_geometry_subject = GeometrySubjectSelection::View;
        }
        match mode {
            DebugViewMode::Gameplay => {
                self.set_observed_geometry_preset(false, &[]);
                self.show_room_bounds = false;
                self.show_surface_vectors = false;
                self.show_loading_zones = false;
                self.show_player_hitbox = false;
                self.show_player_vectors = false;
                self.show_blink_preview = false;
                self.show_combat_preview = false;
                self.show_feature_hitboxes = false;
                self.show_health_bars = false;
                self.show_moving_platform = false;
                self.show_rebound_vectors = false;
                self.show_micro_grid = false;
                self.show_camera_frame = false;
                self.fill_debug_boxes = false;
            }
            DebugViewMode::Authoring => {
                self.set_observed_geometry_preset(true, &["collision.for_subject", "body.", "combat.hurt", "combat.breakables", "combat.strikes", "combat.move_preview"]);
                self.show_room_bounds = true;
                self.show_surface_vectors = false;
                self.show_loading_zones = true;
                self.show_player_hitbox = true;
                self.show_player_vectors = true;
                self.show_blink_preview = true;
                self.show_combat_preview = true;
                self.show_feature_hitboxes = false;
                self.show_health_bars = true;
                self.show_moving_platform = false;
                self.show_rebound_vectors = true;
                self.show_micro_grid = false;
                self.show_camera_frame = false;
                self.fill_debug_boxes = false;
            }
            DebugViewMode::Collision => {
                self.set_observed_geometry_preset(true, &["collision.for_subject", "body.", "combat.hurt", "combat.breakables"]);
                self.show_room_bounds = true;
                self.show_surface_vectors = false;
                self.show_loading_zones = false;
                self.show_player_hitbox = true;
                self.show_player_vectors = false;
                self.show_blink_preview = true;
                self.show_combat_preview = false;
                self.show_feature_hitboxes = false;
                self.show_health_bars = false;
                self.show_moving_platform = false;
                self.show_rebound_vectors = true;
                self.show_micro_grid = false;
                self.show_camera_frame = false;
                self.fill_debug_boxes = true;
            }
            DebugViewMode::Triggers => {
                self.set_observed_geometry_preset(true, &["world.", "interaction.", "portal.", "body.material", "combat."]);
                self.show_room_bounds = true;
                self.show_surface_vectors = false;
                self.show_loading_zones = true;
                self.show_player_hitbox = true;
                self.show_player_vectors = false;
                self.show_blink_preview = false;
                self.show_combat_preview = false;
                self.show_feature_hitboxes = true;
                self.show_health_bars = false;
                self.show_moving_platform = false;
                self.show_rebound_vectors = false;
                self.show_micro_grid = false;
                self.show_camera_frame = true;
                self.fill_debug_boxes = true;
            }
            DebugViewMode::Combat => {
                self.set_observed_geometry_preset(true, &["collision.for_subject", "body.", "combat."]);
                self.show_room_bounds = false;
                self.show_surface_vectors = false;
                self.show_loading_zones = false;
                self.show_player_hitbox = true;
                self.show_player_vectors = true;
                self.show_blink_preview = false;
                self.show_combat_preview = true;
                self.show_feature_hitboxes = true;
                self.show_health_bars = true;
                self.show_moving_platform = false;
                self.show_rebound_vectors = false;
                self.show_micro_grid = false;
                self.show_camera_frame = false;
                self.fill_debug_boxes = true;
            }
            DebugViewMode::Navigation => {
                self.apply_debug_view_mode(DebugViewMode::Gameplay, false);
                self.debug_view_mode = mode;
                self.set_observed_geometry_preset(true, &["navigation."]);
                self.observed_geometry_subject = GeometrySubjectSelection::Room;
                self.show_navigation = false;
            }
            DebugViewMode::All => {
                self.set_observed_geometry_preset(true, &[]);
                self.show_room_bounds = true;
                self.show_surface_vectors = true;
                self.show_loading_zones = true;
                self.show_player_hitbox = true;
                self.show_player_vectors = true;
                self.show_blink_preview = true;
                self.show_combat_preview = true;
                self.show_feature_hitboxes = true;
                self.show_health_bars = true;
                self.show_moving_platform = true;
                self.show_rebound_vectors = true;
                self.show_micro_grid = true;
                self.show_camera_frame = true;
                self.fill_debug_boxes = true;
            }
            DebugViewMode::Custom => {}
        }
        if apply_art_recommendation {
            self.apply_debug_art_mode(mode.recommended_art_mode());
        }
    }

    /// A preset's observed geometry: whether F1 draws it, and which observers.
    /// It drops a single chosen observer, so the preset is what is drawn.
    pub(crate) fn set_observed_geometry_preset(&mut self, show: bool, preset: &[&str]) {
        self.show_observed_geometry = show;
        self.observed_geometry_only = None;
        self.observed_geometry_preset = preset.iter().map(|entry| entry.to_string()).collect();
        self.observed_geometry_excluded.clear();
    }

    /// Show or hide the body and combat providers in the current preset.
    pub fn set_debug_hitboxes(&mut self, show: bool) {
        self.mark_debug_view_custom();
        self.show_feature_hitboxes = show;
        self.show_player_hitbox = show;
        self.observed_geometry_only = None;
        self.observed_geometry_excluded.retain(|entry| !HITBOX_PROVIDERS.contains(&entry.as_str()));
        if show {
            if !self.show_observed_geometry && self.observed_geometry_preset.is_empty() {
                self.set_observed_geometry_preset(true, HITBOX_PROVIDERS);
            } else {
                self.show_observed_geometry = true;
                for &provider in HITBOX_PROVIDERS {
                    if !self.draws_observer(provider) {
                        self.observed_geometry_preset.push(provider.into());
                    }
                }
            }
        } else {
            self.observed_geometry_excluded.extend(HITBOX_PROVIDERS.iter().map(|name| (*name).into()));
        }
    }

    /// Check the selected providers for body or combat geometry.
    pub fn debug_hitboxes_enabled(&self) -> bool {
        self.show_observed_geometry && HITBOX_PROVIDERS.iter().any(|name| self.draws_observer(name))
    }

    pub fn mark_debug_view_custom(&mut self) {
        self.debug_view_mode = DebugViewMode::Custom;
    }

    pub fn apply_debug_art_mode(&mut self, mode: DebugArtMode) {
        self.debug_art_mode = mode;
        self.hide_sprites = matches!(mode, DebugArtMode::Hidden);
        self.placeholder_sprites = matches!(mode, DebugArtMode::Placeholder);
    }

    /// Repair stale persisted states from the older independent
    /// hide/placeholder toggles so `DebugArtMode` remains the sole owner.
    pub fn normalize_debug_modes(&mut self) {
        if self.debug_view_mode != DebugViewMode::Custom {
            let selection = self.observed_geometry_only.take();
            let subject = self.observed_geometry_subject.clone();
            self.apply_debug_view_mode(self.debug_view_mode, false);
            self.observed_geometry_only = selection;
            self.observed_geometry_subject = subject;
        }
        let mode = match (
            self.debug_art_mode,
            self.placeholder_sprites,
            self.hide_sprites,
        ) {
            (_, true, _) => DebugArtMode::Placeholder,
            (_, false, true) => DebugArtMode::Hidden,
            (mode, false, false) => mode,
        };
        self.apply_debug_art_mode(mode);
    }
}

impl DeveloperTools {
    /// Whether any developer egui panel is up: the egui pass and the panel
    /// camera run only then.
    pub fn any_panel_visible(&self) -> bool {
        self.inspector_visible || self.world_inspector_visible || self.room_editor_visible
    }
}

pub fn inspector_visible(tools: Res<DeveloperTools>) -> bool {
    tools.inspector_visible
}

/// Produce a compact normalized movement readout for the debug HUD.
///
/// These are design-space estimates, not an engine replay. They are meant to
/// answer questions like "how many tiles/body-heights is this jump?" while
/// swapping chassis profiles from the F3 menu.
#[allow(
    dead_code,
    reason = "Design-space movement readout exposed for the F3 debug HUD chassis-profile swap; pre-existing dev surface that's wired into a HUD subscreen that hasn't landed yet."
)]
pub fn feel_metrics_summary(base_size: ae::Vec2, tuning: ae::MovementTuning) -> String {
    const TILE: f32 = 16.0;
    let body_w = base_size.x.max(1.0);
    let body_h = base_size.y.max(1.0);
    let run_tiles = tuning.max_run_speed / TILE;
    let run_body = tuning.max_run_speed / body_w;
    let jump_height = (tuning.jump_speed * tuning.jump_speed) / (2.0 * tuning.gravity.max(1.0));
    let jump_tiles = jump_height / TILE;
    let jump_body = jump_height / body_h;
    let apex = tuning.jump_speed / tuning.gravity.max(1.0);
    let dash_distance = tuning.dash_speed * tuning.dash_time;
    let dash_tiles = dash_distance / TILE;
    let dash_body = dash_distance / body_w;
    let double_ratio = if tuning.jump_speed.abs() > 1.0 {
        (tuning.double_jump_speed / tuning.jump_speed).powi(2) * 100.0
    } else {
        0.0
    };
    let view_note = format!(
        "run {:.1} tiles/s {:.1} body/s | jump {:.1} tiles {:.2} body apex {:.2}s | dash {:.1} tiles {:.1} body | dj {:.0}%",
        run_tiles,
        run_body,
        jump_tiles,
        jump_body,
        apex,
        dash_tiles,
        dash_body,
        double_ratio,
    );
    view_note
}

fn one() -> f32 {
    1.0
}

pub fn world_inspector_visible(tools: Res<DeveloperTools>) -> bool {
    tools.world_inspector_visible
}

/// Publish what these tools ask of the camera ([`CameraDebugView`]) from the
/// settings the panel and the hotkeys edit.
///
/// [`CameraDebugView`]: ambition_platformer2d_shared_tangle::camera_ease::CameraDebugView
pub fn publish_camera_debug_view(
    tools: Res<DeveloperTools>,
    mut view: ResMut<ambition_platformer2d_shared_tangle::camera_ease::CameraDebugView>,
) {
    view.set_if_neq(ambition_platformer2d_shared_tangle::camera_ease::CameraDebugView {
        view_size: tools
            .camera_view_override_enabled
            .then(|| ae::Vec2::new(tools.camera_view_w, tools.camera_view_h)),
        overview: tools.overview_camera || tools.photograph_overview.is_some(),
        overview_scale: tools.photograph_overview.unwrap_or(if tools.camera_look_at.is_some() {
            tools.camera_look_scale
        } else {
            tools.overview_camera_scale
        }),
        look_at: tools.camera_look_at,
    });
}

