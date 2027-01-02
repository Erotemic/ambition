//! How one game looks and feels, for the rooms it governs.
//!
//! One process can host several games, so a look is not a global resource: a
//! game states its [`GameLook`] for its [`RulesScope`], each field becomes a
//! [`DeclaredRules`] of its type, and a system reads it with [`Look`] for the
//! room that it draws. A field that a game leaves out is the engine's default,
//! and never the look of another game.
//!
//! The authored form is the `game_look` schema (registered in
//! `ambition_engine_schemas`: this crate does not link the content pack).

use std::collections::BTreeMap;

use ambition_platformer2d_shared_tangle::camera_ease::{CameraEaseTuning, CameraShakeTuning, FinishZoomTuning};
use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
pub use ambition_platformer2d_shared_tangle::gameplay_presentation::{PortalCameraTransitMode, PortalColors, PortalLineLook, PortalViewConeMode};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Deserializer};

use crate::governing_rules::{CurrentRoom, LiveRuleRooms};
use crate::rooms::RoomSpec;
use crate::scoped_rules::{ActiveRoom, DeclaredRules, RulesScope};
use crate::ui_theme::Hex;

/// The authored FILE kind.
pub const GAME_LOOK_SCHEMA: &str = "game_look";

/// A field that the file states, as itself and not in a `Some`.
fn stated<'de, D: Deserializer<'de>, T: Deserialize<'de>>(field: D) -> Result<Option<T>, D::Error> {
    T::deserialize(field).map(Some)
}

/// How one game looks. Each field is optional.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GameLook {
    pub camera: CameraLook,
    /// How a change of room is covered.
    #[serde(deserialize_with = "stated")]
    pub transition: Option<TransitionLook>,
    /// The shadow on the ground under a body.
    #[serde(deserialize_with = "stated")]
    pub ground_shadows: Option<GroundShadowLook>,
    /// The names over people and doors.
    #[serde(deserialize_with = "stated")]
    pub nameplates: Option<NameplateLook>,
    /// How the words in the world make room for each other.
    #[serde(deserialize_with = "stated")]
    pub labels: Option<LabelLook>,
    /// The line of light of a portal.
    #[serde(deserialize_with = "stated")]
    pub portal_line: Option<PortalLineLook>,
    /// The colours of the portals, by name.
    #[serde(deserialize_with = "stated")]
    pub portal_colors: Option<PortalColors>,
    /// What is seen through a portal. Absent: the player's setting.
    #[serde(deserialize_with = "stated")]
    pub portal_view: Option<PortalViewConeMode>,
    /// What the camera does when its body goes through a portal. Absent: the
    /// setting of the program.
    #[serde(deserialize_with = "stated")]
    pub portal_camera: Option<PortalCameraTransitMode>,
    /// The colour of background art relative to usable objects.
    #[serde(deserialize_with = "stated")]
    pub scenery_tint: Option<SceneryTint>,
    /// The light of the hour, over the rooms that are under the sky.
    #[serde(deserialize_with = "stated")]
    pub daylight: Option<Daylight>,
    /// What the engine does not draw in the rooms of this game: a plugin of
    /// the game draws it, or nothing does.
    pub left_out: Vec<EnginePart>,
    /// The parts that one room has in place of the game's, by room id.
    pub rooms: BTreeMap<String, RoomLook>,
}

/// The parts of the look that a room can have of its own. A part that it
/// states takes the place of the whole part of the game.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RoomLook {
    pub camera: CameraLook,
    /// How the entry to this room is covered.
    #[serde(deserialize_with = "stated")]
    pub transition: Option<TransitionLook>,
    #[serde(deserialize_with = "stated")]
    pub ground_shadows: Option<GroundShadowLook>,
    #[serde(deserialize_with = "stated")]
    pub scenery_tint: Option<SceneryTint>,
    #[serde(deserialize_with = "stated")]
    pub backdrop_blur: Option<BackdropBlur>,
    #[serde(deserialize_with = "stated")]
    pub crowd: Option<CrowdLook>,
}

/// Each row gives the first pair of feet, the count and the horizontal step.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrowdLook {
    pub profile: String,
    pub seed: u32,
    pub height: f32,
    pub rows: Vec<(f32, f32, u16, f32)>,
    pub dye_tracks: Vec<String>,
    pub colors: Vec<[u8; 3]>,
    pub optional: Vec<Vec<String>>,
}

/// Radius in output pixels. A layer can override the room radius with zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BackdropBlur {
    pub radius: f32,
    #[serde(deserialize_with = "stated")]
    pub sky: Option<f32>,
    #[serde(deserialize_with = "stated")]
    pub far_backplate: Option<f32>,
    #[serde(deserialize_with = "stated")]
    pub near_background: Option<f32>,
    #[serde(deserialize_with = "stated")]
    pub foreground_atmosphere: Option<f32>,
}

/// One part of the look, for each room that states it.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomLooks<T>(BTreeMap<String, T>);

/// The ids that a game's `rooms` names.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomsWithALook(Vec<String>);

/// A part of the screen that a game can leave out in its own rooms. A program
/// with one game can leave out more (`Part` of the facade).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum EnginePart {
    /// The box that talk is read in. A game's own reads `DialogView`.
    Dialogue,
    /// The panels of `panels.ron`. A game's own reads `panels::PanelViews`.
    Panels,
    /// The name of a boss, as its fight starts. A game's own reads
    /// `BossRenderIndex`.
    BossCard,
    /// The pause menu. A game's own sends `ShellCommand`.
    Pause,
}

/// The parts that the game of a scope leaves out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut(pub Vec<EnginePart>);

/// Which parts the engine draws, for the game of each room.
#[derive(bevy_ecs::system::SystemParam)]
pub struct EngineParts<'w, 's> {
    left_out: Option<Res<'w, DeclaredRules<LeftOut>>>,
    here: CurrentRoom<'w, 's>,
    rooms: LiveRuleRooms<'w, 's>,
}

impl EngineParts<'_, '_> {
    /// For a part with one place on the screen: the game of the live room.
    /// While the rooms of several games are live, the engine draws it.
    pub fn draws_here(&self, part: EnginePart) -> bool {
        self.draws(part, self.here.get())
    }

    /// For a part that belongs to one live room.
    pub fn draws_in(&self, part: EnginePart, room: LiveRoomInstance) -> bool {
        self.draws(part, self.rooms.of(room))
    }

    fn draws(&self, part: EnginePart, room: ActiveRoom<'_>) -> bool {
        let stated = self.left_out.as_deref().and_then(|stated| stated.governing(room));
        !stated.is_some_and(|stated| stated.0.contains(&part))
    }
}

/// The light of the time of day. The hour comes from the game's clock
/// (`ambition_time::DayCycle`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Daylight {
    /// `(hour, colour)`. The world is multiplied by white mixed toward the
    /// colour by its alpha. Between two hours the light changes smoothly, and
    /// round midnight too.
    pub hours: Vec<(f32, Hex)>,
    /// Each theme that is under the sky, and how deep the light of the hour
    /// falls there. 1 is the colours as they are. Less keeps dark art
    /// readable at night.
    pub under_the_sky: BTreeMap<String, f32>,
    /// An outdoor room can share its theme with rooms that have a roof.
    #[serde(default)]
    pub outdoor_rooms: BTreeMap<String, f32>,
}

impl Daylight {
    pub fn depth(&self, room: &str, theme: &str) -> Option<f32> {
        self.outdoor_rooms.get(room).or_else(|| self.under_the_sky.get(theme)).copied()
    }
}

fn daylight_problems(daylight: &Daylight) -> Vec<String> {
    let mut problems = Vec::new();
    if daylight.hours.is_empty() {
        problems.push("`daylight.hours` is empty; the sky has a light at each hour".to_owned());
    }
    let mut before = -1.0;
    for (index, (hour, _)) in daylight.hours.iter().enumerate() {
        if !((0.0..=24.0).contains(hour) && *hour > before) {
            problems.push(format!("`daylight.hours[{index}]` is at {hour}; the hours are from 0 to 24, each after the one before"));
        }
        before = *hour;
    }
    for (theme, depth) in daylight.under_the_sky.iter().chain(&daylight.outdoor_rooms) {
        if !(depth.is_finite() && *depth >= 0.0) {
            problems.push(format!("`daylight.under_the_sky` has {depth} for {theme:?}; it is finite and not negative"));
        }
    }
    problems
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct SceneryTint(pub f32, pub f32, pub f32);

impl Default for SceneryTint {
    fn default() -> Self { Self(1.0, 1.0, 1.0) }
}

/// How the camera of one game moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CameraLook {
    /// How fast it goes to a wider or a closer view.
    #[serde(deserialize_with = "stated")]
    pub ease: Option<CameraEaseTuning>,
    /// The most that it shakes, and how fast it is still again.
    #[serde(deserialize_with = "stated")]
    pub shake: Option<CameraShakeTuning>,
    /// The close view of a last blow.
    #[serde(deserialize_with = "stated")]
    pub finish_zoom: Option<FinishZoomTuning>,
}

/// How a change of room is covered. A colour is sRGB, each part from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum TransitionLook {
    /// To a colour in `out_s` seconds, and back in `in_s`.
    Fade { color: [f32; 3], out_s: f32, in_s: f32 },
    /// The colour is there at once and gone at once.
    Cut { color: [f32; 3] },
    /// The colour comes in from one side and goes off to the other.
    Wipe { color: [f32; 3], from: WipeFrom, seconds: f32 },
}

impl Default for TransitionLook {
    fn default() -> Self {
        Self::Fade { color: [0.0; 3], out_s: 0.18, in_s: 0.26 }
    }
}

/// The side that a wipe comes in from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum WipeFrom {
    Left,
    Right,
    Top,
    Bottom,
}

/// The shadow on the ground under a body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum GroundShadowLook {
    #[default]
    None,
    /// The shadow that the theme of the room has.
    OfTheTheme,
}

/// Whether a kind of words is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Words {
    #[default]
    Shown,
    Hidden,
}

/// The names over people and doors: the nearest ones to the middle of the
/// view. A room can state other counts (`RoomNameplatePolicy`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NameplateLook {
    pub names: Words,
    /// How many of the nearest names are drawn at full strength.
    pub full_opacity_count: usize,
    /// The rank at which a name is gone. Names between the two fade.
    pub fade_out_count: usize,
    /// No name farther than this from the middle of the view, in world
    /// pixels. Absent: no limit.
    pub max_distance_px: Option<f32>,
    /// The gap between the top of a body and its name.
    pub vertical_gap_px: f32,
    pub font_size: f32,
    /// The layer that names are drawn on.
    pub z: f32,
    /// sRGB and alpha, each from 0 to 1.
    pub text_color: [f32; 4],
    pub outline_color: [f32; 4],
    pub outline_offset_px: f32,
}

impl Default for NameplateLook {
    fn default() -> Self {
        Self {
            names: Words::Shown,
            full_opacity_count: 5,
            fade_out_count: 7,
            max_distance_px: None,
            vertical_gap_px: 10.0,
            font_size: 10.0,
            z: ambition_platformer2d_core::config::WORLD_Z_PLAYER + 18.0,
            text_color: [0.94, 0.98, 1.0, 1.0],
            outline_color: [0.0, 0.0, 0.0, 0.72],
            outline_offset_px: 0.9,
        }
    }
}

/// How the words in the world make room for each other.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LabelLook {
    pub bark_look: BarkLook,
    pub spacing: LabelSpacing,
    /// The empty space between two labels, in world pixels.
    pub padding_px: f32,
    /// How far a label can move up or down from its place. With no space in
    /// this range it is not drawn.
    pub max_displacement_px: f32,
    /// How strong a label is over a body that a person drives.
    pub occluded_opacity: f32,
    /// Seconds for a change of strength to be about two thirds done. Zero is
    /// at once.
    pub opacity_ease_secs: f32,
    /// The part of a driven body that a label covers before it fades.
    pub min_body_coverage: f32,
    /// The width of a character and the height of a line, as parts of the font
    /// size, until the text is measured.
    pub fallback_advance_ratio: f32,
    pub fallback_line_ratio: f32,
}

/// Whether labels move apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum LabelSpacing {
    #[default]
    Apart,
    /// Each label stays at its own place and strength.
    AsAuthored,
}

/// HUD sizes are in logical pixels.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BarkLook {
    pub paper: [f32; 3],
    pub ink: [f32; 3],
    pub font_px: f32,
    pub min_width: f32,
    pub max_width: f32,
    pub edge_px: f32,
    pub corner_px: f32,
    pub reduced_motion: bool,
}

impl Default for BarkLook {
    fn default() -> Self {
        Self {
            paper: [251.0/255.0, 246.0/255.0, 234.0/255.0],
            ink: [36.0/255.0, 31.0/255.0, 43.0/255.0],
            font_px: 17.0, min_width: 90.0, max_width: 260.0, edge_px: 2.0, corner_px: 10.0,
            reduced_motion: false,
        }
    }
}

impl Default for LabelLook {
    fn default() -> Self {
        Self {
            bark_look: BarkLook::default(),
            spacing: LabelSpacing::Apart,
            padding_px: 3.0,
            max_displacement_px: 96.0,
            occluded_opacity: 0.3,
            opacity_ease_secs: 0.09,
            min_body_coverage: 0.05,
            fallback_advance_ratio: 0.5,
            fallback_line_ratio: 1.25,
        }
    }
}

/// Each value that cannot be drawn, named by its field.
pub fn game_look_problems(look: &GameLook) -> Vec<String> {
    let mut problems = problems_of(look);
    problems.extend(look.daylight.iter().flat_map(daylight_problems));
    for (room, look) in &look.rooms {
        if look.crowd.as_ref().is_some_and(|crowd| {
            crowd.colors.is_empty() || crowd.optional.len() > u32::BITS as usize || !(crowd.height > 0.0)
        })
        {
            problems.push(format!("room {room:?}: a crowd needs a color, a positive height and at most 32 optional groups"));
        }
        let RoomLook { camera, transition, ground_shadows, scenery_tint, .. } = look.clone();
        let look = GameLook { camera, transition, ground_shadows, scenery_tint, ..GameLook::default() };
        problems.extend(problems_of(&look).into_iter().map(|problem| format!("the room {room:?}: {problem}")));
    }
    problems
}

fn problems_of(look: &GameLook) -> Vec<String> {
    let mut amounts: Vec<(&str, f32)> = Vec::new();
    let mut parts: Vec<(&str, f32)> = Vec::new();
    if let Some(SceneryTint(r, g, b)) = look.scenery_tint {
        parts.extend([("scenery_tint.red", r), ("scenery_tint.green", g), ("scenery_tint.blue", b)]);
    }
    if let Some(ease) = &look.camera.ease {
        amounts.extend([
            ("camera.ease.zoom_out_rate", ease.zoom_out_rate),
            ("camera.ease.zoom_in_rate", ease.zoom_in_rate),
            ("camera.ease.snap_epsilon", ease.snap_epsilon),
        ]);
    }
    if let Some(shake) = &look.camera.shake {
        amounts.extend([
            ("camera.shake.max_amplitude_px", shake.max_amplitude_px),
            ("camera.shake.decay_px_per_s", shake.decay_px_per_s),
        ]);
    }
    if let Some(zoom) = &look.camera.finish_zoom {
        amounts.extend([
            ("camera.finish_zoom.hold_secs", zoom.hold_secs),
            ("camera.finish_zoom.release_per_s", zoom.release_per_s),
        ]);
        parts.push(("camera.finish_zoom.max_close_fraction", zoom.max_close_fraction));
    }
    match &look.transition {
        Some(TransitionLook::Fade { color, out_s, in_s }) => {
            amounts.extend([("transition.out_s", *out_s), ("transition.in_s", *in_s)]);
            parts.extend(color.map(|part| ("transition.color", part)));
        }
        Some(TransitionLook::Cut { color }) => parts.extend(color.map(|part| ("transition.color", part))),
        Some(TransitionLook::Wipe { color, seconds, .. }) => {
            amounts.push(("transition.seconds", *seconds));
            parts.extend(color.map(|part| ("transition.color", part)));
        }
        None => {}
    }
    if let Some(names) = &look.nameplates {
        amounts.extend([
            ("nameplates.vertical_gap_px", names.vertical_gap_px),
            ("nameplates.font_size", names.font_size),
            ("nameplates.outline_offset_px", names.outline_offset_px),
        ]);
        amounts.extend(names.max_distance_px.map(|far| ("nameplates.max_distance_px", far)));
        parts.extend(names.text_color.map(|part| ("nameplates.text_color", part)));
        parts.extend(names.outline_color.map(|part| ("nameplates.outline_color", part)));
    }
    if let Some(labels) = &look.labels {
        let bark = &labels.bark_look;
        for &channel in bark.ink.iter().chain(&bark.paper) {
            parts.push(("labels.bark_look colour", channel));
        }
        amounts.extend([
            ("labels.bark_look.edge_px", labels.bark_look.edge_px),
            ("labels.bark_look.corner_px", labels.bark_look.corner_px),
            ("labels.padding_px", labels.padding_px),
            ("labels.max_displacement_px", labels.max_displacement_px),
            ("labels.opacity_ease_secs", labels.opacity_ease_secs),
            ("labels.fallback_advance_ratio", labels.fallback_advance_ratio),
            ("labels.fallback_line_ratio", labels.fallback_line_ratio),
        ]);
        parts.extend([
            ("labels.occluded_opacity", labels.occluded_opacity),
            ("labels.min_body_coverage", labels.min_body_coverage),
        ]);
    }
    let mut problems: Vec<String> = amounts
        .into_iter()
        .filter(|(_, value)| !(value.is_finite() && *value >= 0.0))
        .map(|(field, value)| format!("`{field}` is {value}; it is finite and not negative"))
        .collect();
    if let Some(labels) = &look.labels {
        let bark = &labels.bark_look;
        if !(bark.font_px > 0.0 && bark.font_px.is_finite() && bark.min_width > 0.0
            && bark.max_width >= bark.min_width && bark.max_width.is_finite()) {
            problems.push("labels.bark_look needs a positive font and ordered positive widths".into());
        }
    }

    problems.extend(
        parts
            .into_iter()
            .filter(|(_, value)| !(0.0..=1.0).contains(value))
            .map(|(field, value)| format!("`{field}` is {value}; it is from 0 to 1")),
    );
    problems
}

/// State each field of `look` for the rooms of `scope`, in place of what the
/// scope stated before. A field that is absent is withdrawn. The game that a
/// pack belongs to states it as its plugin builds, and again at each reload.
pub fn state_game_look(world: &mut World, scope: RulesScope, look: Option<&GameLook>) {
    fn state<T: std::fmt::Debug + Send + Sync + 'static>(world: &mut World, scope: RulesScope, look: Option<T>) {
        world.get_resource_or_insert_with(DeclaredRules::<T>::default).restate(scope, look);
    }
    // Exhaustive, so that a new field is stated here too.
    let GameLook {
        camera: CameraLook { ease, shake, finish_zoom },
        transition,
        ground_shadows,
        nameplates,
        labels,
        portal_line,
        portal_colors,
        portal_view,
        portal_camera,
        scenery_tint,
        daylight,
        left_out,
        rooms,
    } = look.cloned().unwrap_or_default();
    fn by_room<T: std::fmt::Debug + Send + Sync + 'static>(
        world: &mut World,
        scope: RulesScope,
        rooms: &BTreeMap<String, RoomLook>,
        part: impl Fn(&RoomLook) -> Option<T>,
    ) {
        let looks: BTreeMap<_, _> = rooms.iter().filter_map(|(id, room)| Some((id.clone(), part(room)?))).collect();
        state(world, scope, (!looks.is_empty()).then_some(RoomLooks(looks)));
    }
    by_room(world, scope, &rooms, |room| room.camera.ease);
    by_room(world, scope, &rooms, |room| room.camera.shake);
    by_room(world, scope, &rooms, |room| room.camera.finish_zoom);
    by_room(world, scope, &rooms, |room| room.transition);
    by_room(world, scope, &rooms, |room| room.ground_shadows);
    by_room(world, scope, &rooms, |room| room.scenery_tint);
    by_room(world, scope, &rooms, |room| room.backdrop_blur);
    by_room(world, scope, &rooms, |room| room.crowd.clone());
    state(world, scope, (!rooms.is_empty()).then(|| RoomsWithALook(rooms.keys().cloned().collect())));
    state(world, scope, ease);
    state(world, scope, shake);
    state(world, scope, finish_zoom);
    state(world, scope, transition);
    state(world, scope, ground_shadows);
    state(world, scope, nameplates);
    state(world, scope, labels);
    state(world, scope, portal_line);
    state(world, scope, portal_colors);
    state(world, scope, portal_view);
    state(world, scope, portal_camera);
    state(world, scope, scenery_tint);
    state(world, scope, daylight);
    state(world, scope, (!left_out.is_empty()).then_some(LeftOut(left_out)));
}

/// Say which rooms have a look and are in no world of the game.
pub fn report_looks_of_no_room(
    stated: Option<Res<DeclaredRules<RoomsWithALook>>>,
    rooms: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<crate::rooms::RoomSet>>,
    mut checked: Local<Option<RoomsWithALook>>,
) {
    let (Some(stated), Some(rooms)) = (stated, rooms) else { return };
    let stated = stated.governing(ActiveRoom::Untagged);
    // The rooms of a session can be there before this sees the session, so
    // what was checked is kept and not when.
    if checked.as_ref() == stated {
        return;
    }
    *checked = stated.cloned();
    for id in stated.into_iter().flat_map(|ids| &ids.0).filter(|id| rooms.definition_by_id(id).is_none()) {
        bevy_log::warn!("`game_look` has a look for the room {id:?}, which no world has");
    }
}

/// One part of the look, for a room that a system has the spec of.
#[derive(bevy_ecs::system::SystemParam)]
pub struct LookOfSpec<'w, T: std::fmt::Debug + Send + Sync + 'static> {
    declared: Option<Res<'w, DeclaredRules<T>>>,
    by_room: Option<Res<'w, DeclaredRules<RoomLooks<T>>>>,
}

impl<T: std::fmt::Debug + Clone + Default + Send + Sync + 'static> LookOfSpec<'_, T> {
    /// What the room states, else what its game states, else the default.
    pub fn of(&self, spec: &RoomSpec) -> T {
        self.of_room(&spec.id, spec.metadata.mode.as_deref())
    }

    /// [`Self::of`] for the room `id`, whose game is `mode`.
    pub fn of_room(&self, id: &str, mode: Option<&str>) -> T {
        self.stated(id, ActiveRoom::live(mode)).cloned().unwrap_or_default()
    }

    fn stated(&self, id: &str, room: ActiveRoom<'_>) -> Option<&T> {
        let own = self.by_room.as_deref().and_then(|rooms| rooms.governing(room)?.0.get(id));
        own.or_else(|| self.declared.as_deref()?.governing(room))
    }

    /// Each value that a game or a room states.
    pub fn all(&self) -> impl Iterator<Item = &T> {
        let rooms = self.by_room.as_deref().into_iter().flat_map(|rooms| rooms.declared()).flat_map(|looks| looks.0.values());
        self.declared.as_deref().into_iter().flat_map(|declared| declared.declared()).chain(rooms)
    }
}

/// One part of the look, for the room that a system draws.
#[derive(bevy_ecs::system::SystemParam)]
pub struct Look<'w, 's, T: std::fmt::Debug + Send + Sync + 'static> {
    stated: LookOfSpec<'w, T>,
    rooms: LiveRuleRooms<'w, 's>,
    sole: CurrentRoom<'w, 's>,
}

impl<T: std::fmt::Debug + Clone + Default + Send + Sync + 'static> Look<'_, '_, T> {
    /// The look of `room`. `None` is a thing of the whole screen: the look of
    /// the only live room.
    pub fn of_room(&self, room: impl Into<Option<LiveRoomInstance>>) -> T {
        self.stated_in(room).cloned().unwrap_or_default()
    }

    /// What `room` or its game states, if one of them states anything.
    pub fn stated_in(&self, room: impl Into<Option<LiveRoomInstance>>) -> Option<&T> {
        let (id, room) = match room.into() {
            Some(room) => (self.rooms.id_of(room), self.rooms.of(room)),
            None => (self.sole.id(), self.sole.get()),
        };
        self.stated.stated(id.unwrap_or_default(), room)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_states_one_number_and_the_rest_is_the_engines() {
        let look: GameLook = ron::from_str(
            r#"(camera: (shake: (max_amplitude_px: 3.0)), transition: Wipe(color: (1.0, 1.0, 1.0), from: Left, seconds: 0.3), labels: (padding_px: 9.0))"#,
        )
        .expect("the file parses");
        assert!(game_look_problems(&look).is_empty());
        assert_eq!(look.camera.shake, Some(CameraShakeTuning { max_amplitude_px: 3.0, ..Default::default() }));
        assert_eq!((look.camera.ease, look.nameplates.clone()), (None, None));
        assert_eq!(look.labels, Some(LabelLook { padding_px: 9.0, ..Default::default() }));

        assert!(ron::from_str::<GameLook>("(camera: (shake: (amplitude: 3.0)))").is_err(), "a wrong name is refused");
        let bad: GameLook = ron::from_str("(camera: (shake: (max_amplitude_px: -1.0)), nameplates: (text_color: (2.0, 0.0, 0.0, 1.0)))").unwrap();
        let problems = game_look_problems(&bad).join("\n");
        assert!(problems.contains("`camera.shake.max_amplitude_px` is -1") && problems.contains("`nameplates.text_color` is 2"), "{problems}");
    }
}
