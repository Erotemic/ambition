//! Room metadata and visual profile: authored names and numbers, with no room
//! behind them, so the art crates read them without the world. The live room's metadata is
//! `RoomSet::active_metadata()`; nothing copies it onto the session root.

/// Source names for the five backdrop slots. None inherits the base source.
/// The string "none" omits a layer. These names do not select the room skin.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BackdropLayers {
    pub sky: Option<String>,
    pub far_backplate: Option<String>,
    pub near_background: Option<String>,
    pub foreground_atmosphere: Option<String>,
    pub foreground: Option<String>,
}

impl BackdropLayers {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    pub fn merge(&mut self, other: Self) {
        if self.sky.is_none() {
            self.sky = other.sky;
        }
        if self.far_backplate.is_none() {
            self.far_backplate = other.far_backplate;
        }
        if self.near_background.is_none() {
            self.near_background = other.near_background;
        }
        if self.foreground_atmosphere.is_none() {
            self.foreground_atmosphere = other.foreground_atmosphere;
        }
        if self.foreground.is_none() {
            self.foreground = other.foreground;
        }
    }
}

/// Optional declarative room metadata authored on LDtk levels.
///
/// LDtk level fields `biome` / `music_track` / `fight_music_track` / `ambient_profile` /
/// `visual_theme`, explicit room-visual-profile fields, and small
/// presentation-policy overrides land here.
/// Every field is optional so existing levels keep working
/// without a value. The first non-empty value among an active area's
/// member levels wins; future systems can refine this if needed
/// (e.g. dominant-vote, level-position weighted).
///
/// Consumers: room music selection, ambient layer selection,
/// renderer palette/theme variants, nameplate presentation policy. This
/// struct is intentionally non-exhaustive — adding a metadata seam is
/// cheaper than adding a separate session component per consumer.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RoomVisualProfile {
    /// Stable authored profile id (for example `intro_wakeup_room`).
    pub id: Option<String>,
    /// Explicit parallax/background theme. Prefer this over inferring from
    /// biome, music, or loose color-theme strings.
    pub parallax_theme: Option<String>,
    /// The theme of the background alone, when it is not the room's (level
    /// field `backdrop`): the skin, dressing, doors and motes stay
    /// `parallax_theme`'s. The room where a region's landmark stands in the
    /// play draws a variant of the region's background without it.
    pub backdrop: Option<String>,
    /// A decimal index into the backdrop recipe's variants.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backdrop_variant_index: Option<String>,
    /// Overrides of individual backdrop sources.
    #[serde(default, skip_serializing_if = "BackdropLayers::is_empty")]
    pub backdrop_layers: BackdropLayers,
    /// Palette / color-grading hint for future renderer passes.
    pub palette: Option<String>,
    /// Lighting mood hint for future post-process / shader passes.
    pub lighting_hint: Option<String>,
    /// Foreground treatment hint for generated atmosphere layers.
    pub foreground_treatment: Option<String>,
    /// The backdrop scrolls on its own at this speed (world px/s; negative
    /// runs it left, as if the room flew right), each layer at its parallax
    /// factor of it, and wraps (level field `sky_scroll`). The Mockingbird's
    /// air chase: a stage that stands still and a sky that never stops.
    pub sky_scroll_px_s: Option<i32>,
    /// How dark the room is, in percent: 0 none, 100 black (level field
    /// `darkness`). The place gives it: a tunnel under the hill, a cellar
    /// with its door shut. Presentation only: no simulation fact reads it.
    pub darkness_pct: Option<u8>,
    /// Radius in world pixels without a player light. Zero gives no reveal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unaided_light_radius: Option<u32>,
    /// The colour of the darkness, `#rrggbb` (level field `ambient`); unset,
    /// a deep blue-black.
    pub ambient: Option<String>,
    /// Whether small things of the theme (a barrel, a crystal) are put along
    /// the room's open ground by dice (level field `scatter_decor`). Unset,
    /// the game decides for each of its rooms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scatter_decor: Option<bool>,
}

impl RoomVisualProfile {
    pub fn is_empty(&self) -> bool {
        self.id.is_none()
            && self.parallax_theme.is_none()
            && self.backdrop.is_none()
            && self.backdrop_variant_index.is_none()
            && self.backdrop_layers.is_empty()
            && self.palette.is_none()
            && self.lighting_hint.is_none()
            && self.foreground_treatment.is_none()
            && self.sky_scroll_px_s.is_none()
            && self.darkness_pct.is_none()
            && self.unaided_light_radius.is_none()
            && self.ambient.is_none()
            && self.scatter_decor.is_none()
    }

    pub fn merge(&mut self, other: RoomVisualProfile) {
        if self.id.is_none() {
            self.id = other.id;
        }
        if self.parallax_theme.is_none() {
            self.parallax_theme = other.parallax_theme;
        }
        if self.backdrop.is_none() {
            self.backdrop = other.backdrop;
        }
        if self.backdrop_variant_index.is_none() {
            self.backdrop_variant_index = other.backdrop_variant_index;
        }
        self.backdrop_layers.merge(other.backdrop_layers);
        if self.palette.is_none() {
            self.palette = other.palette;
        }
        if self.lighting_hint.is_none() {
            self.lighting_hint = other.lighting_hint;
        }
        if self.foreground_treatment.is_none() {
            self.foreground_treatment = other.foreground_treatment;
        }
        if self.sky_scroll_px_s.is_none() {
            self.sky_scroll_px_s = other.sky_scroll_px_s;
        }
        if self.darkness_pct.is_none() {
            self.darkness_pct = other.darkness_pct;
        }
        if self.unaided_light_radius.is_none() {
            self.unaided_light_radius = other.unaided_light_radius;
        }
        if self.ambient.is_none() {
            self.ambient = other.ambient;
        }
        if self.scatter_decor.is_none() {
            self.scatter_decor = other.scatter_decor;
        }
    }

    pub fn label(&self) -> Option<&str> {
        self.id
            .as_deref()
            .or(self.parallax_theme.as_deref())
            .or(self.palette.as_deref())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RoomNameplatePolicy {
    /// Number of nearest eligible nameplates to draw at full opacity.
    /// `None` falls back to the presentation default.
    pub full_opacity_count: Option<usize>,
    /// Ranked candidate count where nameplate opacity reaches zero.
    /// `None` falls back to the presentation default.
    pub fade_out_count: Option<usize>,
    /// Does a body SOMEBODY IS DRIVING get a nameplate here?
    ///
    /// The default (`None` means no) is an exploration rule. A plate names a
    /// body you are not inhabiting, so hiding it over your one body is correct
    /// with a single driven body. With several driven bodies it labels every
    /// body except the human's, which is player-1-centric behavior.
    ///
    /// A room with a cast declares `Some(true)`, so every fighter is labelled
    /// the same way. `Some(false)` labels none of them.
    pub label_driven_bodies: Option<bool>,
}

impl RoomNameplatePolicy {
    pub fn is_empty(&self) -> bool {
        self.full_opacity_count.is_none()
            && self.fade_out_count.is_none()
            && self.label_driven_bodies.is_none()
    }

    pub fn merge(&mut self, other: RoomNameplatePolicy) {
        if self.full_opacity_count.is_none() {
            self.full_opacity_count = other.full_opacity_count;
        }
        if self.fade_out_count.is_none() {
            self.fade_out_count = other.fade_out_count;
        }
        if self.label_driven_bodies.is_none() {
            self.label_driven_bodies = other.label_driven_bodies;
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RoomMetadata {
    /// Where the room's top left corner is on the map of its world file, in
    /// whole pixels: rooms that touch there are neighbours in the world.
    /// `None` for a room that no map places.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_origin: Option<[i32; 2]>,
    /// The frame that views and sticks have in this room, over the player's
    /// own setting: a room where down turns as a body moves is unreadable in
    /// a fixed one. `None` keeps the setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_frame: Option<crate::CameraReferenceFrame>,
    /// Presentation policy entry. No value selects the engine native policy.
    #[serde(default)]
    pub camera_policy: Option<String>,
    pub biome: Option<String>,
    /// What plays in this room when nothing louder asks: a fight, a
    /// conversation, or the radio outrank it. LDtk level field `music_track`.
    pub music_track: Option<String>,
    /// What plays in this room while a fight is on, whichever boss or wave it
    /// is. It outranks the fight's own track (a boss's `music_phase*`, a
    /// wave's `music_track`), so one boss can sound different in two rooms.
    /// LDtk level field `fight_music_track`.
    pub fight_music_track: Option<String>,
    pub ambient_profile: Option<String>,
    pub visual_theme: Option<String>,
    pub visual_profile: RoomVisualProfile,
    pub nameplate_policy: RoomNameplatePolicy,
    /// This room is a character GALLERY (the Hall of Characters and any future
    /// pedestal room). Engine-generic policy hook (C1): systems switch behavior
    /// on this flag instead of matching a content room id — e.g. the ambient
    /// bark ticker draws each NPC's `Hall` pool here and its `Idle` pool
    /// elsewhere. Authored as the LDtk level bool field `gallery`.
    pub gallery: bool,
    /// This room is a boss PRACTICE room (the Hall of Bosses' own arenas):
    /// its bosses are rematch copies, separate from the main game's. A
    /// practice boss records its own life and death (by its own placement id,
    /// Q57), drops a practice purse instead of its relic, and fires none of
    /// the archetype's story consequences (quest steps, the ability it
    /// teaches, its signature gauntlet). Jon, 2026-10-06: "killing the boss
    /// in the hall should not impact the alive/dead status of the boss in the
    /// game. They are completely separate." Authored as the LDtk level bool
    /// field `practice`.
    pub practice: bool,
    /// This room is out of town, where the world fights back (the primeval
    /// trail, the Searchlight Moor, the Wreckers' Reef). An NPC that fights
    /// beside the player (`FactionRelations::fights_beside`) joins the player's
    /// fight in a dangerous room, with its own kit and its own fighting mind,
    /// and goes back to its idle when the fight ends. In any other room it
    /// fights only when it is attacked. Authored as the LDtk level bool field
    /// `dangerous`; an area is dangerous if any member level is.
    #[serde(default)]
    pub dangerous: bool,
    /// The GAME MODE this room belongs to (decomposition D-C, vision §5).
    ///
    /// A hosted demo's rules crate gates its systems on
    /// `ambition_platformer2d_runtime::in_mode("sanic")` rather than on a global state, so
    /// Ambition can host several demos' rulesets in one binary and the rules
    /// only run inside the rooms that opted into them. `None` is the base game.
    ///
    /// Authored as the LDtk level string field `mode`; merged first-`Some`-wins
    /// across an active area's member levels, like every other string field
    /// here.
    ///
    /// The field is declared in each LDtk project, so an authored room can select
    /// its own ruleset.
    pub mode: Option<String>,
    /// How far past this room's bounds, ALONG the fall direction, a body may
    /// drift before the world declares it gone
    /// ([`WorldEdgeMargins::fall`](crate::WorldEdgeMargins::fall)).
    ///
    /// A platformer's pit depth and a platform fighter's blast zone are the
    /// same number, and it belongs to the room. `None` takes the engine
    /// default.
    ///
    /// Authored as the LDtk level integer field `fall_out_margin`, in whole
    /// pixels, merged first-`Some`-wins like every other field here. Integer
    /// because `RoomMetadata` is `Eq`; the composer widens it for the engine.
    ///
    /// The three margins are flat here and grouped on the engine's `World`.
    /// Each merges independently, so a struct would still merge field by
    /// field.
    pub fall_out_margin: Option<i32>,
    /// ACROSS the fall direction, in whole pixels. `None` — the default — means
    /// the sides are not a loss condition: walking off the left edge of a
    /// corridor is a room transition, not a death. A fighting stage authors a
    /// number; a platformer room never does.
    ///
    /// Authored as the LDtk level integer field `side_out_margin`.
    pub side_out_margin: Option<i32>,
    /// AGAINST the fall direction, in whole pixels. `None` (the default) lets a
    /// body rise forever.
    ///
    /// Authored as the LDtk level integer field `rise_out_margin`.
    pub rise_out_margin: Option<i32>,
    /// Where finishing this room leads — the id of the room its goal sends
    /// the player to. `None` means the room has no successor and loops in
    /// place, which is the classic arcade answer and a real destination rather
    /// than the absence of one.
    ///
    /// Keeping this in room metadata lets authored content define progression
    /// without a room-id dispatch table in Rust.
    ///
    /// The engine does not check that the named room exists: only the loaded
    /// `RoomSet` knows which rooms a session holds. A missing destination is
    /// a warning at the consumer, not a load-time refusal. A bare id also
    /// lets a room name a sibling in another world file.
    ///
    /// Authored as the LDtk level string field `next_room`, merged
    /// first-`Some`-wins like every other string field here.
    pub next_room: Option<String>,
    /// What a player is told this room is called, for a title card such as
    /// "WORLD 1-2". `None` means the room has no title to show.
    ///
    /// Authored as the LDtk level string field `title`, merged
    /// first-`Some`-wins like every other string field here.
    pub title: Option<String>,
    /// The cutscene that plays when this room becomes live: the id of a
    /// script in the cutscene library. The script's `seen_flag` keeps it from
    /// playing twice. `None` means entering the room starts no cutscene.
    ///
    /// Authored as the LDtk level string field `entry_cutscene`, merged
    /// first-`Some`-wins like every other string field here, so a field on
    /// any level of an active area is the area's.
    pub entry_cutscene: Option<String>,
    /// One authored command line that is asked for on each tick while this
    /// room is live, for example `encounter.start encounter:symmetry_attunement`.
    /// It is a condition on the live rooms, not an edge, so the verb must do
    /// nothing when its work is already done (`encounter.start` ignores an
    /// encounter that is not inactive). `None` asks for nothing.
    ///
    /// Authored as the LDtk level string field `while_live`, merged
    /// first-`Some`-wins like every other string field here.
    pub while_live: Option<String>,
    /// One authored condition line that holds back [`Self::while_live`]: the
    /// line is asked for only on a tick this question answers yes, for
    /// example `world.flag_set intro_raiders_coming`, so a fight starts when
    /// the story calls it rather than when the room goes live. `None` asks
    /// the line on every live tick.
    ///
    /// Authored as the LDtk level string field `while_live_when`, merged
    /// first-`Some`-wins.
    pub while_live_when: Option<String>,
    /// This room catches a fall: a driven body that falls toward its bottom
    /// is caught by a carrier drawn as this prop sheet (the Mockingbird's
    /// burning sharks) and lifted back into play, while any boss in the room
    /// lives (or it has none). Once every boss in it is dead, a fall is a
    /// fall: the bottom's exit takes it. Authored as the LDtk level string
    /// field `fall_rescue`; `None` lets a body fall.
    pub fall_rescue: Option<String>,
    /// The boss placement whose reward chest this room hosts (the level
    /// string field `boss_reward_drop`): its treasure falls in from the top
    /// of this room, not where the boss died. The Mockingbird dies over an
    /// open sky; its chest lands in the room below.
    pub boss_reward_drop: Option<String>,
    /// The verbs a player's body does without here (the level string field
    /// `withheld_verbs`, `AbilitySet` field names split by commas or spaces):
    /// a ceiling on what the body may do, rewritten each tick from the room
    /// it is in. Level 1 withholds everything past run, one jump and the
    /// strike, so a full kit cannot skip what the level teaches.
    pub withheld_verbs: Option<String>,
}

impl RoomMetadata {
    pub fn is_empty(&self) -> bool {
        self.camera_policy.is_none()
            && self.view_frame.is_none()
            && self.biome.is_none()
            && self.music_track.is_none()
            && self.fight_music_track.is_none()
            && self.ambient_profile.is_none()
            && self.visual_theme.is_none()
            && self.visual_profile.is_empty()
            && self.nameplate_policy.is_empty()
            && !self.gallery
            && !self.practice
            && !self.dangerous
            && self.mode.is_none()
            && self.fall_out_margin.is_none()
            && self.side_out_margin.is_none()
            && self.rise_out_margin.is_none()
            && self.next_room.is_none()
            && self.title.is_none()
            && self.entry_cutscene.is_none()
            && self.while_live.is_none()
            && self.while_live_when.is_none()
            && self.fall_rescue.is_none()
            && self.boss_reward_drop.is_none()
            && self.withheld_verbs.is_none()
    }

    /// The fields that `self` and `other` both set, to different values:
    /// `(field, self's value, other's value)`. [`Self::merge`] keeps the first
    /// value and drops the other, so an area whose levels disagree plays only
    /// one of them, with no message. The LDtk owner refuses such an area
    /// (`LdtkProject::validate`).
    ///
    /// ⚠ The fields with a value each: not `gallery`, `practice` and
    /// `dangerous` (any level sets them), nor the visual profile and the nameplate policy,
    /// which merge their own fields.
    pub fn conflicts(&self, other: &RoomMetadata) -> Vec<(&'static str, String, String)> {
        fn differ<T: PartialEq + std::fmt::Debug>(
            out: &mut Vec<(&'static str, String, String)>,
            field: &'static str,
            mine: &Option<T>,
            theirs: &Option<T>,
        ) {
            if let (Some(mine), Some(theirs)) = (mine, theirs) {
                if mine != theirs {
                    out.push((field, format!("{mine:?}"), format!("{theirs:?}")));
                }
            }
        }
        let mut out = Vec::new();
        differ(&mut out, "camera_policy", &self.camera_policy, &other.camera_policy);
        differ(&mut out, "view_frame", &self.view_frame, &other.view_frame);
        differ(&mut out, "biome", &self.biome, &other.biome);
        differ(&mut out, "music_track", &self.music_track, &other.music_track);
        differ(&mut out, "fight_music_track", &self.fight_music_track, &other.fight_music_track);
        differ(&mut out, "ambient_profile", &self.ambient_profile, &other.ambient_profile);
        differ(&mut out, "visual_theme", &self.visual_theme, &other.visual_theme);
        differ(&mut out, "mode", &self.mode, &other.mode);
        differ(&mut out, "fall_out_margin", &self.fall_out_margin, &other.fall_out_margin);
        differ(&mut out, "side_out_margin", &self.side_out_margin, &other.side_out_margin);
        differ(&mut out, "rise_out_margin", &self.rise_out_margin, &other.rise_out_margin);
        differ(&mut out, "next_room", &self.next_room, &other.next_room);
        differ(&mut out, "title", &self.title, &other.title);
        differ(&mut out, "entry_cutscene", &self.entry_cutscene, &other.entry_cutscene);
        differ(&mut out, "while_live", &self.while_live, &other.while_live);
        differ(&mut out, "while_live_when", &self.while_live_when, &other.while_live_when);
        differ(&mut out, "fall_rescue", &self.fall_rescue, &other.fall_rescue);
        differ(&mut out, "boss_reward_drop", &self.boss_reward_drop, &other.boss_reward_drop);
        differ(&mut out, "withheld_verbs", &self.withheld_verbs, &other.withheld_verbs);
        out
    }

    /// Fold `other` into `self`, preferring values already set.
    /// LDtk active areas can span multiple levels; the first level
    /// with a non-empty value wins so author intent is predictable.
    /// Two levels that set one field to two values are refused before this
    /// runs ([`Self::conflicts`]).
    pub fn merge(&mut self, other: RoomMetadata) {
        if self.map_origin.is_none() {
            self.map_origin = other.map_origin;
        }
        if self.view_frame.is_none() {
            self.view_frame = other.view_frame;
        }
        if self.camera_policy.is_none() {
            self.camera_policy = other.camera_policy;
        }
        if self.biome.is_none() {
            self.biome = other.biome;
        }
        if self.music_track.is_none() {
            self.music_track = other.music_track;
        }
        if self.fight_music_track.is_none() {
            self.fight_music_track = other.fight_music_track;
        }
        if self.ambient_profile.is_none() {
            self.ambient_profile = other.ambient_profile;
        }
        if self.visual_theme.is_none() {
            self.visual_theme = other.visual_theme;
        }
        if self.mode.is_none() {
            self.mode = other.mode;
        }
        if self.fall_out_margin.is_none() {
            self.fall_out_margin = other.fall_out_margin;
        }
        if self.side_out_margin.is_none() {
            self.side_out_margin = other.side_out_margin;
        }
        if self.rise_out_margin.is_none() {
            self.rise_out_margin = other.rise_out_margin;
        }
        if self.next_room.is_none() {
            self.next_room = other.next_room;
        }
        if self.title.is_none() {
            self.title = other.title;
        }
        if self.entry_cutscene.is_none() {
            self.entry_cutscene = other.entry_cutscene;
        }
        if self.while_live.is_none() {
            self.while_live = other.while_live;
        }
        if self.while_live_when.is_none() {
            self.while_live_when = other.while_live_when;
        }
        if self.fall_rescue.is_none() {
            self.fall_rescue = other.fall_rescue;
        }
        if self.boss_reward_drop.is_none() {
            self.boss_reward_drop = other.boss_reward_drop;
        }
        if self.withheld_verbs.is_none() {
            self.withheld_verbs = other.withheld_verbs;
        }
        // A multi-level area is a gallery if ANY member level marks it one.
        self.gallery = self.gallery || other.gallery;
        // Likewise practice: a boss in any member level is the area's.
        self.practice = self.practice || other.practice;
        // And danger: one dangerous member level makes the area dangerous.
        self.dangerous = self.dangerous || other.dangerous;
        self.visual_profile.merge(other.visual_profile);
        self.nameplate_policy.merge(other.nameplate_policy);
    }
}
