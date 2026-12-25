//! The dressing of a room: the art of its theme that is not a parallax panel.
//!
//! A theme has a terrain skin, which is the art a room lays on its collision
//! blocks (a fill, a cap, an underside, a side shade and a one-way platform),
//! a picture of motes, the small things that drift in its air, and a picture
//! of decor, the small things that stand on its ground. The parts
//! are authored and published by the art submodule
//! (`tools/ambition_sprite2d_renderer/ambition_sprite2d_renderer/terrain/`,
//! which says what each one is and how it repeats), and they are keyed by the
//! theme of the room, as the parallax layers are. A theme with no part on
//! disk has none here: its blocks keep the tile of their kind, and its air
//! is empty.
//!
//! A part is a texture and nothing else, so a room has its dressing with
//! each shader off.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use ambition_asset_manager::AssetId;
use ambition_platformer2d_core::WaterKind;

use super::{load_sheet_image, GameAssets, ParallaxTheme};

/// One picture of the dressing of a theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoomDressingPart {
    /// The inside of a solid block. It repeats each way.
    Fill,
    /// Loose masonry with open joints and cracks. It repeats each way.
    BreakableBrick,
    /// A top edge that nothing covers. It repeats along the edge.
    Cap,
    /// A bottom edge that nothing covers. It repeats along the edge.
    Under,
    /// A left edge that nothing covers, and mirrored a right one. It repeats
    /// down the edge.
    Side,
    /// A side strip centered on the boundary of a solid block.
    SideTrim,
    /// A one-way platform. It repeats each way.
    OneWay,
    /// The motes of the theme: a strip of [`MOTE_VARIANTS`] squares, each a
    /// small thing that drifts in the air (dust, an ember, a bubble).
    Motes,
    /// The ground decor of the theme: a strip of [`DECOR_VARIANTS`] squares,
    /// each a small thing that stands on the ground (a barrel, a crystal, a
    /// stone lantern).
    Decor,
    /// The door of the theme: the art of a door of a room of that theme. It
    /// has the shape and the size of the door of the entity sheet.
    Door,
    /// The frames of the door opening, in order from left to right.
    DoorOpening,
    /// The shadow a body throws on the ground: a soft ellipse of the dark of
    /// the theme.
    Shadow,
    /// A ladder: it repeats down the ladder, and along one that is wide.
    Ladder,
    /// The body of clear water. It repeats each way.
    WaterClear,
    /// The body of murky water. It repeats each way.
    WaterMurky,
    /// The line of the surface of a body of water. It repeats along it.
    WaterSurface,
    /// Shared atlas of animated clear water body tiles.
    WaterClearMotion,
    /// Shared atlas of animated murky water body tiles.
    WaterMurkyMotion,
    /// Shared atlas of animated clear water surface tiles.
    WaterSurfaceMotion,
    /// Shared atlas of animated murky water surface tiles.
    WaterMurkySurfaceMotion,
    /// An opaque scene behind a water volume. It is fitted to that volume and
    /// drawn behind the play, in front of camera-relative parallax.
    WaterBackdrop,
    /// A wall a blink goes through: a field of light. It repeats each way.
    BlinkSoft,
    /// A wall no blink goes through: armour. It repeats each way.
    BlinkHard,
    /// The line of light on an open edge of a blink wall. It repeats along
    /// it, and its top row is the outer side.
    BlinkEdge,
    /// The body of a surface that sends a body back to its start. It repeats
    /// each way.
    HazardFill,
    /// The row of spikes on an open edge of that surface. It repeats along
    /// it, and its top row is the outer side.
    HazardEdge,
    /// The pools of light of the decor: the same squares as [`Self::Decor`],
    /// one for each thing. The square of a thing that gives no light is
    /// empty.
    DecorGlow,
    // The structural roles below are what a block's shape asks for, not
    // what a theme draws there: an underhang is an arcade in one theme, the
    // foliage under a branch in another, corbels in a third. The game lays
    // each by the size of its picture ([`Self::ROLES`]).
    /// The fill of a pillar: a solid block [`PILLAR_MAX_WIDTH`] wide or less
    /// and more than [`PILLAR_MIN_HEIGHT`] high. It repeats down from the top
    /// of the block.
    Pillar,
    /// One bay of what hangs below a platform whose underside is open (an
    /// arcade, corbels, the foliage under a branch): the ends of the bay
    /// keep their size, and the span between them is as long as the bay.
    Underhang,
    /// What hangs in the middle of a long bay of the underhang (a banner, a
    /// lantern, a cluster of cones).
    Pendant,
    /// The treatment of an open top corner of a block (a clump of ivy, a
    /// carved scroll, the broken end of a branch): a strip of
    /// [`LEDGE_END_VARIANTS`] squares, each for a left corner (a right one is
    /// mirrored).
    LedgeEnd,
    /// What trails below the end of a platform whose corner has a
    /// [`Self::LedgeEnd`] (strands of ivy, roots, a chain): a strip of
    /// [`LEDGE_END_VARIANTS`] squares, each for a left end.
    Trailing,
    /// A motif in the middle of a large wall face (a sigil, a crest).
    Motif,
    /// What lies in the ground far from its edges (a boulder, a thick root,
    /// old bones): a strip of [`BURIED_VARIANTS`] cells. It breaks the pattern
    /// of the fill in a large mass.
    Buried,
    /// An upright of a built structure (a timber post, a steel column, a
    /// stilt): it repeats down the post and is stretched to its width.
    StructurePost,
    /// A beam of a built structure (a tie beam, a lintel): it repeats along
    /// the beam and is stretched to its height.
    StructureBeam,
    /// A railing along a walk: it repeats along the railing and is stretched
    /// to its height.
    StructureRail,
}

/// How many squares the [`RoomDressingPart::LedgeEnd`] and
/// [`RoomDressingPart::Trailing`] pictures of a theme have, side by side.
pub const LEDGE_END_VARIANTS: u32 = 3;
/// How many cells the [`RoomDressingPart::Buried`] picture of a theme has,
/// side by side.
pub const BURIED_VARIANTS: u32 = 6;
/// The widest block that is a pillar, in world units.
pub const PILLAR_MAX_WIDTH: f32 = 48.0;
/// A pillar is higher than this, in world units.
pub const PILLAR_MIN_HEIGHT: f32 = 96.0;

/// How many squares the decor picture of a theme has, side by side.
pub const DECOR_VARIANTS: u32 = 6;
/// The side of one square of a decor picture, in pixels.
pub const DECOR_CELL_PX: u32 = 96;
/// How many squares the mote picture of a theme has, side by side.
pub const MOTE_VARIANTS: u32 = 4;
/// The side of one square of a mote picture, in pixels.
pub const MOTE_CELL_PX: u32 = 32;

impl RoomDressingPart {
    pub const ALL: &'static [Self] =
        &[Self::Fill, Self::BreakableBrick, Self::Cap, Self::Under, Self::Side, Self::SideTrim, Self::OneWay, Self::Motes, Self::Decor, Self::Door, Self::DoorOpening,
            Self::Shadow, Self::Ladder, Self::WaterClear, Self::WaterMurky, Self::WaterSurface, Self::WaterBackdrop,
            Self::WaterClearMotion, Self::WaterMurkyMotion, Self::WaterSurfaceMotion, Self::WaterMurkySurfaceMotion,
            Self::BlinkSoft, Self::BlinkHard, Self::BlinkEdge, Self::HazardFill, Self::HazardEdge,
            Self::DecorGlow, Self::Pillar, Self::Underhang, Self::Pendant, Self::LedgeEnd, Self::Trailing,
            Self::Motif, Self::Buried, Self::StructurePost, Self::StructureBeam, Self::StructureRail];

    /// The structural roles: the parts the game lays by the size of their
    /// picture, so a theme draws each at the size it wants.
    pub const ROLES: &'static [Self] = &[Self::SideTrim, Self::Pillar, Self::Underhang, Self::Pendant, Self::LedgeEnd, Self::Trailing, Self::Motif, Self::Buried];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Fill => "fill",
            Self::BreakableBrick => "breakable_brick",
            Self::Cap => "cap",
            Self::Under => "under",
            Self::Side => "side",
            Self::SideTrim => "side_trim",
            Self::OneWay => "oneway",
            Self::Motes => "motes",
            Self::Decor => "decor",
            Self::Door => "door",
            Self::DoorOpening => "door_opening",
            Self::Shadow => "shadow",
            Self::Ladder => "ladder",
            Self::WaterClear => "water_clear",
            Self::WaterMurky => "water_murky",
            Self::WaterSurface => "water_surface",
            Self::WaterClearMotion => "water_clear_motion",
            Self::WaterMurkyMotion => "water_murky_motion",
            Self::WaterSurfaceMotion => "water_surface_motion",
            Self::WaterMurkySurfaceMotion => "water_murky_surface_motion",
            Self::WaterBackdrop => "water_backdrop",
            Self::BlinkSoft => "blink_soft",
            Self::BlinkHard => "blink_hard",
            Self::BlinkEdge => "blink_edge",
            Self::HazardFill => "hazard_fill",
            Self::HazardEdge => "hazard_edge",
            Self::DecorGlow => "decor_glow",
            Self::Pillar => "pillar",
            Self::Underhang => "underhang",
            Self::Pendant => "pendant",
            Self::LedgeEnd => "ledge_end",
            Self::Trailing => "trailing",
            Self::Motif => "motif",
            Self::Buried => "buried",
            Self::StructurePost => "structure_post",
            Self::StructureBeam => "structure_beam",
            Self::StructureRail => "structure_rail",
        }
    }

    pub const fn liquid_motion_pair(kind: WaterKind) -> [Self; 2] {
        match kind {
            WaterKind::Clear => [Self::WaterClearMotion, Self::WaterSurfaceMotion],
            WaterKind::Murky => [Self::WaterMurkyMotion, Self::WaterMurkySurfaceMotion],
        }
    }

    pub const fn liquid_motion_kind(self) -> Option<WaterKind> {
        match self {
            Self::WaterClearMotion | Self::WaterSurfaceMotion => Some(WaterKind::Clear),
            Self::WaterMurkyMotion | Self::WaterMurkySurfaceMotion => Some(WaterKind::Murky),
            _ => None,
        }
    }

    pub fn relative_path(self, theme: ParallaxTheme) -> String {
        format!("room_dressing/{}_{}.png", theme.key(), self.key())
    }
}

/// Stable [`AssetId`] of one part of the dressing of one theme: `room.dressing.<theme>.<part>`.
pub fn room_dressing_asset_id(theme: ParallaxTheme, part: RoomDressingPart) -> AssetId {
    AssetId::new(format!("room.dressing.{}.{}", theme.key(), part.key()))
}

/// The looks of the parts of a room whose ground has its own
/// (`LookZoneSpec`), each once.
pub fn look_zone_themes(room: &ambition_platformer2d_world::rooms::RoomSpec) -> std::collections::BTreeSet<ParallaxTheme> {
    room.look_zones.iter().filter_map(|zone| ParallaxTheme::from_key(&zone.terrain)).collect()
}

pub fn door_skins(room: &ambition_platformer2d_world::rooms::RoomSpec) -> impl Iterator<Item = ParallaxTheme> + '_ {
    room.loading_zones.iter()
        .filter(|zone| zone.shows_marker())
        .filter_map(|zone| ParallaxTheme::from_key(zone.door_skin()?))
}

/// The loaded parts of the dressing of the themes that are resident.
#[derive(Default, Clone)]
pub struct RoomDressingSet {
    handles: HashMap<(ParallaxTheme, RoomDressingPart), Handle<Image>>,
    /// The themes whose dressing was asked for. A theme in this set with no
    /// handle has no dressing on disk: a reader stops waiting for it.
    attempted: HashSet<ParallaxTheme>,
}

impl RoomDressingSet {
    /// Ask for each part of `theme`'s dressing that is not loaded. Returns how
    /// many handles it added.
    pub fn ensure_theme_loaded(
        &mut self,
        catalog: &ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog,
        asset_server: &AssetServer,
        theme: ParallaxTheme,
    ) -> usize {
        self.attempted.insert(theme);
        let mut added = 0;
        for &part in RoomDressingPart::ALL {
            // Load the motion atlases only for rooms with water.
            if part.liquid_motion_kind().is_some() || self.handles.contains_key(&(theme, part)) {
                continue;
            }
            let Some(path) = catalog.try_path_for_load(&room_dressing_asset_id(theme, part)) else {
                continue;
            };
            self.handles
                .insert((theme, part), load_sheet_image(None, asset_server, "room-dressing", path));
            added += 1;
        }
        added
    }

    /// Bind the atlas pair for one liquid kind to the room's theme. Different
    /// themes that select the same source share its image handles.
    fn ensure_liquid_motion_loaded(
        &mut self,
        catalog: &ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog,
        asset_server: &AssetServer,
        theme: ParallaxTheme,
        source: ParallaxTheme,
        kind: WaterKind,
    ) {
        let parts = RoomDressingPart::liquid_motion_pair(kind);
        if parts.iter().all(|part| self.handles.contains_key(&(theme, *part))) {
            return;
        }
        let [Some(body), Some(surface)] = parts.map(|part| catalog.try_path_for_load(&room_dressing_asset_id(source, part))) else {
            return;
        };
        for (part, path) in parts.into_iter().zip([body, surface]) {
            self.handles.insert((theme, part), load_sheet_image(None, asset_server, "room-dressing", path));
        }
    }

    pub fn get(&self, theme: ParallaxTheme, part: RoomDressingPart) -> Option<&Handle<Image>> {
        self.handles.get(&(theme, part))
    }

    /// True when `theme`'s dressing was asked for: what [`Self::get`] says for it
    /// now is the answer, and not "not yet".
    pub fn attempted(&self, theme: ParallaxTheme) -> bool {
        self.attempted.contains(&theme)
    }

    /// Drop the dressing of each theme that `keep` refuses. The caller has the
    /// rule (the parallax residency rule of the app: a dressing is kept for as
    /// long as the parallax of its theme). Returns how many handles it
    /// dropped. A block that draws a part holds its own handle.
    pub fn retain_themes(&mut self, keep: impl Fn(ParallaxTheme) -> bool) -> usize {
        let before = self.handles.len();
        self.handles.retain(|(theme, _), _| keep(*theme));
        self.attempted.retain(|theme| keep(*theme));
        before - self.handles.len()
    }

    /// Put a handle in the set with no file behind it. For a test of a
    /// reader.
    pub fn insert(&mut self, theme: ParallaxTheme, part: RoomDressingPart, handle: Handle<Image>) {
        self.attempted.insert(theme);
        self.handles.insert((theme, part), handle);
    }

    /// Record that `theme` was asked for and has no dressing. For a test of a
    /// reader.
    pub fn mark_attempted(&mut self, theme: ParallaxTheme) {
        self.attempted.insert(theme);
    }
}

/// Load only the liquid appearances that a room uses. Call this during room
/// preparation and also when a host presents a room without preparation.
/// A room theme can select another atlas source or keep its static art.
pub fn ensure_room_liquid_motion(
    assets: &mut GameAssets,
    catalog: &ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog,
    asset_server: &AssetServer,
    room: &ambition_platformer2d_world::rooms::RoomSpec,
) {
    let Some(theme) = ParallaxTheme::named_by_room_metadata(&room.metadata) else { return; };
    let Some(source) = assets.room_themes.water_motion_source(theme) else { return; };
    for kind in [WaterKind::Clear, WaterKind::Murky] {
        if room.world.water_regions.iter().any(|region| region.kind == kind) {
            assets.room_dressing.ensure_liquid_motion_loaded(catalog, asset_server, theme, source, kind);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A retired theme is not "asked for" any more: a room that comes back to
    /// it must wait for its dressing again, and must not read "it has none".
    #[test]
    fn a_retired_theme_is_asked_for_again() {
        let mut set = RoomDressingSet::default();
        set.insert(ParallaxTheme::new("cave"), RoomDressingPart::Fill, Handle::default());
        set.mark_attempted(ParallaxTheme::new("lab"));
        assert!(set.attempted(ParallaxTheme::new("cave")) && set.attempted(ParallaxTheme::new("lab")));
        assert_eq!(set.retain_themes(|theme| theme == ParallaxTheme::new("lab")), 1);
        assert!(!set.attempted(ParallaxTheme::new("cave")));
        assert!(set.get(ParallaxTheme::new("cave"), RoomDressingPart::Fill).is_none());
        assert!(set.attempted(ParallaxTheme::new("lab")), "control: a kept theme stays asked for");
    }
}
