//! Authored room content specs (props, items, portals, shrines, gravity zones).

use ambition_platformer2d_core as ae;

/// Static decorative prop authored as the `Prop` LDtk entity.
///
/// Sheet lookup goes through the prop registry in `crate::character_sprites::sheets`, keyed by
/// `kind`.
///
/// Props are not in the engine `World`. Its authored collections (`blocks`,
/// `water_regions`, `climbable_regions`, `chains`) add runtime behaviour per
/// entry, and a decoration needs none. Props live on `RoomSpec.props`; the
/// sandbox spawns presentation entities from them at room load.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PropSpec {
    /// LDtk iid — stable across rebuilds for save/debug joins.
    pub id: String,
    /// LDtk display name. Authors edit this; the renderer uses it
    /// only for entity naming / debug overlay.
    pub name: String,
    /// Registry key for sprite lookup, e.g. `intro_cart`,
    /// `lab_genesis_vat`, `gate_ring`, `gate_portal`. Story-content
    /// plugins populate `PropRegistry` with the corresponding sheet.
    pub kind: String,
    /// World-space center of the prop's placement box.
    pub pos: ae::Vec2,
    /// Clockwise rotation about the placement center in world coordinates.
    #[serde(default)]
    pub rotation_radians: f32,
    /// Authored bounding-box size. The renderer treats this as the
    /// nominal collision footprint when computing render size from
    /// the sheet's `collision_scale`.
    pub size: ae::Vec2,
    /// Mirror the sprite horizontally when it is drawn: one sheet serves a
    /// chair on either side of a table. Defaults to `false`.
    #[serde(default)]
    pub flip_x: bool,
    /// Mirror the sprite vertically when it is drawn.
    ///
    /// Orientation is authored data, not a second asset: a pipe that hangs
    /// from a ceiling is the same art upside down. Defaults to `false`.
    #[serde(default)]
    pub flip_y: bool,
    /// Whether this prop is scenery or part of the built world. See [`PropDraw`].
    #[serde(default)]
    pub draw: PropDraw,
    /// Draw order when a feature occupies a position in the prop list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draw_order: Option<u32>,
    /// Authored physical depth from the play plane for the spatial renderers:
    /// room units, positive toward the camera, negative behind it. The card
    /// renderer places the prop's card at this depth directly, without the
    /// legacy band inference. `None` keeps that inference, so placements
    /// without a depth behave exactly as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenery_depth: Option<f32>,
    /// The world flags while which it is drawn: a signal at stop, a notice, a
    /// flag on a pole. It changes the picture only, also while the room is
    /// live; what a body can stand on, use or hit is a placement, with its own
    /// condition. It also reads the trains at the prop, as
    /// `train.<platform>.<east|west>.clear`. `None`: always.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub present_when: Option<crate::placements::PresenceCondition>,
}

impl PropSpec {
    /// Whether `at` is in the placement box of the prop, turned as it is.
    pub fn holds(&self, at: ae::Vec2) -> bool {
        let local = ae::Vec2::from_angle(-self.rotation_radians) * (at - self.pos);
        local.abs().cmple(self.size * 0.5).all()
    }
}

impl PropSpec {
    pub fn appearance(&self, index: u32) -> ambition_entity_catalog::prop_appearance::PropAppearance {
        ambition_entity_catalog::prop_appearance::PropAppearance {
            look: self.kind.clone(),
            turn: self.rotation_radians,
            size: self.size.to_array(),
            center_offset: [0.0; 2],
            flip_x: self.flip_x,
            flip_y: self.flip_y,
            draw: self.draw,
            order: self.draw_order.unwrap_or(index),
        }
    }
}

pub use ambition_entity_catalog::prop_appearance::PropDraw;

/// The world plane of a [`SceneryCardSpec`]: the two world axes its texture
/// right and texture up follow. Z points toward the camera.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SceneryPlane {
    /// Upright and facing the camera: right is +X, up is +Y.
    #[default]
    Xy,
    /// A floor or a ceiling: right is +X, up is away from the camera (-Z).
    Xz,
    /// A side wall: right is toward the camera (+Z), up is +Y.
    Zy,
}

impl SceneryPlane {
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "" | "xy" => Some(Self::Xy),
            "xz" => Some(Self::Xz),
            "zy" => Some(Self::Zy),
            _ => None,
        }
    }
}

/// One flat illustrated card of a room's spatial scenery, authored as the
/// `SceneryCard` LDtk entity.
///
/// A card is presentation only: it has no collision, no interaction and no
/// gameplay depth, and it can extend outside the room's bounds (a mountain
/// range behind a valley). The spatial renderers place it at its physical
/// room-space position; the camera alone makes its perspective and parallax.
///
/// The card is the whole logical frame of its art, untrimmed, repeated
/// `repeat` times. `min` and `size` are its box in room units (y down):
/// - [`SceneryPlane::Xy`]: the card's rectangle at depth `depth`.
/// - [`SceneryPlane::Xz`]: x is the texture width; `min.y` is the room
///   height of the plane; the texture height runs from depth `depth` (the
///   texture bottom) to `depth - size.y`.
/// - [`SceneryPlane::Zy`]: y is the texture height; `min.x` is the room x
///   of the plane; the texture width runs from depth `depth` (the texture
///   left) to `depth + size.x`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SceneryCardSpec {
    /// Stable placement identity, from the authoring composition.
    pub id: String,
    /// The prop sheet whose idle row draws the card.
    pub kind: String,
    #[serde(default)]
    pub plane: SceneryPlane,
    pub min: ae::Vec2,
    pub size: ae::Vec2,
    /// Room units from the play plane. Positive is toward the camera.
    pub depth: f32,
    /// Mirror the whole repeated image left to right.
    #[serde(default)]
    pub flip_x: bool,
    /// Paint order among cards at one depth: a larger value paints later.
    #[serde(default)]
    pub paint: i32,
    /// sRGB multiply colour.
    #[serde(default = "white")]
    pub tint: [f32; 3],
    #[serde(default = "one")]
    pub opacity: f32,
    /// sRGB colour that the card fades toward, and the amount (0 to 1): the
    /// atmosphere between the card and the play plane.
    #[serde(default)]
    pub haze: [f32; 4],
    /// Copies of the frame across and down the card.
    #[serde(default = "single")]
    pub repeat: [u32; 2],
    /// The visible part of the (flipped, repeated) image: normalized
    /// `[x0, y0, x1, y1]`, y down. `None` shows all of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<[f32; 4]>,
    /// Room units the card's ground continues below its box: its art's last
    /// row of texels, stretched down. A landform's flat cut bottom then reads
    /// as more of the same ground from any camera, never as an edge in the
    /// air. 0 draws none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub skirt: f32,
    /// The centre of the logical frame's row (normalized, y down) the skirt
    /// continues: the art's last solid row, above any soft edge or clear
    /// margin.
    #[serde(default = "one")]
    pub foot: f32,
    /// First frame of the idle row.
    #[serde(default)]
    pub frame: u32,
    /// Play the idle row as a loop.
    #[serde(default)]
    pub animated: bool,
}

fn white() -> [f32; 3] {
    [1.0; 3]
}

fn one() -> f32 {
    1.0
}

fn single() -> [u32; 2] {
    [1, 1]
}

/// One visible rectangle of a [`SceneryCardSpec`]: the part of one repeat
/// of the frame that its clip shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneryCardPiece {
    /// The piece on the card, normalized, y down, as the card is drawn
    /// (after its mirror).
    pub on_card: [f32; 4],
    /// The same piece in the logical frame of the art, normalized, y down,
    /// before the mirror.
    pub on_frame: [f32; 4],
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

impl SceneryCardSpec {
    /// An upright card that shows all of the first frame of `kind`.
    pub fn new(id: String, kind: String, min: ae::Vec2, size: ae::Vec2, depth: f32) -> Self {
        Self {
            id, kind, min, size, depth, plane: SceneryPlane::Xy, flip_x: false, paint: 0, tint: white(), opacity: 1.0,
            haze: [0.0; 4], repeat: single(), clip: None, skirt: 0.0, foot: one(), frame: 0, animated: false,
        }
    }

    /// The visible pieces of the card: one for each repeat its clip shows.
    pub fn pieces(&self) -> Vec<SceneryCardPiece> {
        let [nx, ny] = self.repeat.map(|count| count.max(1));
        let clip = self.clip.unwrap_or([0.0, 0.0, 1.0, 1.0]);
        // The clip is on the drawn image; tiles are counted on the source.
        let source_clip = if self.flip_x { [1.0 - clip[2], clip[1], 1.0 - clip[0], clip[3]] } else { clip };
        let mut pieces = Vec::new();
        for row in 0..ny {
            for column in 0..nx {
                let tile = [
                    column as f32 / nx as f32,
                    row as f32 / ny as f32,
                    (column + 1) as f32 / nx as f32,
                    (row + 1) as f32 / ny as f32,
                ];
                let shown = [
                    tile[0].max(source_clip[0]),
                    tile[1].max(source_clip[1]),
                    tile[2].min(source_clip[2]),
                    tile[3].min(source_clip[3]),
                ];
                if shown[0] >= shown[2] || shown[1] >= shown[3] {
                    continue;
                }
                let local = |value: f32, start: f32, count: u32| (value - start) * count as f32;
                let on_frame = [
                    local(shown[0], tile[0], nx),
                    local(shown[1], tile[1], ny),
                    local(shown[2], tile[0], nx),
                    local(shown[3], tile[1], ny),
                ];
                let on_card = if self.flip_x { [1.0 - shown[2], shown[1], 1.0 - shown[0], shown[3]] } else { shown };
                pieces.push(SceneryCardPiece { on_card, on_frame });
            }
        }
        pieces
    }

    /// The card's corners in room space (x right, y down, z toward the
    /// camera) at normalized card point `(u, v)`, v down.
    pub fn point(&self, u: f32, v: f32) -> [f32; 3] {
        let [x, y] = [self.min.x, self.min.y];
        let [w, h] = [self.size.x, self.size.y];
        match self.plane {
            SceneryPlane::Xy => [x + u * w, y + v * h, self.depth],
            SceneryPlane::Xz => [x + u * w, y, self.depth - (1.0 - v) * h],
            SceneryPlane::Zy => [x, y + v * h, self.depth + u * w],
        }
    }
}

#[cfg(test)]
mod scenery_card_tests {
    use super::*;

    fn card(repeat: [u32; 2], clip: Option<[f32; 4]>, flip_x: bool) -> SceneryCardSpec {
        SceneryCardSpec {
            id: "c".into(), kind: "k".into(), plane: SceneryPlane::Xy,
            min: ae::Vec2::ZERO, size: ae::Vec2::new(300.0, 100.0), depth: 0.0, flip_x, paint: 0,
            tint: [1.0; 3], opacity: 1.0, haze: [0.0; 4], repeat, clip, skirt: 0.0, foot: 1.0, frame: 0, animated: false,
        }
    }

    /// A clipped, mirrored repeat: each piece samples the frame region that
    /// the drawn image shows at that place.
    #[test]
    fn a_clipped_mirrored_repeat_samples_what_the_drawn_image_shows() {
        let pieces = card([3, 1], Some([0.0, 0.0, 0.5, 1.0]), true).pieces();
        // The drawn left half is the source right half: tile 2 and half of tile 1.
        assert_eq!(pieces.len(), 2);
        for piece in &pieces {
            for (drawn, frame) in [(piece.on_card[0], piece.on_frame[2]), (piece.on_card[2], piece.on_frame[0])] {
                // The source point under the drawn point, in its tile.
                let source = (1.0 - drawn) * 3.0;
                assert!((source - source.floor().min(2.0) - frame).abs() < 1e-5 || (frame - 1.0).abs() < 1e-5);
            }
            assert!(piece.on_card[2] <= 0.5 + 1e-6);
        }
    }
}

/// What a piece of a built structure is: its theme draws each kind its own
/// way (a timber post, a steel column, an iron railing).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum StructureKind {
    /// An upright that holds a deck or a roof: a leg, a column, a stilt. Its
    /// picture repeats down it and is as wide as it is.
    Post,
    /// A horizontal member that holds nothing up a body can stand on: a tie
    /// beam, a lintel, a cross brace. Its picture repeats along it and is as
    /// high as it is.
    Beam,
    /// A railing along the edge of a walk: a top rail on balusters. Its
    /// picture repeats along it and is as high as it is.
    Rail,
}

/// A piece of a built structure that a room draws and that no body touches:
/// the posts under a gallery, its railings, the beams between its legs.
///
/// The walk tops of the structure are ordinary one-way or solid blocks in the
/// engine `World`. The pieces are what the eye needs to see a building in
/// them, and not a row of floating planks. The LDtk `Structure` IntGrid layer
/// authors them, as the `Collision` layer authors the blocks.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StructurePiece {
    pub kind: StructureKind,
    /// The rectangle of the piece, in world space (y is down).
    pub aabb: ae::Aabb,
}

/// LDtk-authored held item resting on the ground, pick-up-able with `Attack`.
///
/// Resolved to a [`crate::items::pickup::GroundItem`] at room load through the
/// held-item registry. Kept as room placement IR rather than entering the
/// engine `World`'s authored collections (`blocks`, `water_regions`, …), which
/// grow runtime behaviour for every entry.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GroundItemSpec {
    /// LDtk iid — stable across rebuilds for save/debug joins.
    pub id: String,
    /// LDtk display name (editor-facing / entity naming only).
    pub name: String,
    /// Held-item id, e.g. `meteor`, `bomb`, `puppy_slug_gun`,
    /// `gun_sword`. Resolved in the process's `HeldItemCatalog`.
    ///
    /// An unregistered id refuses construction with `UnknownHeldItem`.
    pub held_item: String,
    /// World-space center of the pickup box.
    pub pos: ae::Vec2,
    /// Pickup half-extent, taken from the LDtk entity's box size.
    pub half_extent: ae::Vec2,
    /// Seconds after which a fresh item of the same kind appears here, once
    /// nothing of that kind lies at the placement: a palm grows its coconut
    /// again. `None` is an ordinary placement, whose item, once taken, is gone
    /// from here.
    #[serde(default)]
    pub regrow_seconds: Option<f32>,
    /// How many of the items this placement grew may lie loose in its room at
    /// once. A placement whose item falls away from it (an apple off a tree)
    /// is empty again as soon as the item drops, so it would grow without
    /// end: with a limit, it grows no more while that many of its own lie in
    /// the room, and again once one is taken or carried off. `None` is no
    /// limit (a palm's coconut stays where it grew, so its placement is full
    /// while it is there).
    #[serde(default)]
    pub regrow_limit: Option<u32>,
    /// Seconds the item hangs where it is placed before it drops, as an apple
    /// hangs on its tree until it ripens (`HangingItem`): the placed item and
    /// each one the placement grows again. `None` puts it down at rest.
    #[serde(default)]
    pub hang_seconds: Option<f32>,
    /// A story's object: while it lies in the room it is placed in, only an
    /// assigned fetch errand takes it (`ErrandOnlyWherePlaced`), so no hand
    /// carries it off before its scene. In another room any hand takes it.
    #[serde(default)]
    pub errand_only_where_placed: bool,
}

/// Portal channel color, re-exported here to keep the room-spec API stable.
pub use ambition_entity_catalog::placements::{PortalChannelColorSpec, PortalConventionSpec};

/// LDtk-authored static portal in room IR. The portal adapter lowers it to a
/// runtime `PlacedPortal`; placement MIR uses `ambition_entity_catalog::placements::PortalSchema`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PortalSpec {
    /// LDtk iid — stable across rebuilds for save/debug joins.
    pub id: String,
    /// LDtk display name (editor-facing / entity naming only).
    pub name: String,
    /// Authored channel color (its partner color is the linked exit).
    pub color: PortalChannelColorSpec,
    /// World-space center of the portal face (on the host surface).
    pub pos: ae::Vec2,
    /// Outward surface normal (axis-aligned), pointing into the room.
    pub normal: ae::Vec2,
    /// Explicit link id (LDtk `link` field). When set, the portal pairs with
    /// the other portal that has the same link, instead of the
    /// complementary-color pairing. A link without exactly two members is
    /// closed. `None` uses legacy color pairing.
    pub link: Option<String>,
    /// Authored along-surface half-length (opening size) from the LDtk box. Both ends of a pair
    /// shrink to the minimum.
    pub half_length: Option<f32>,
    /// How its connection chooses its map convention.
    pub convention: PortalConventionSpec,
}

/// LDtk-authored heal/save shrine. Built with its room as a
/// [`HealShrine`](crate::rest_points::HealShrine).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ShrineSpec {
    /// A dialogue to offer after the checkpoint commits.
    #[serde(default)]
    pub after_rest: Option<String>,
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub alternate: Option<crate::rest_points::AlternatePrompt>,
    /// LDtk iid — stable across rebuilds for save/debug joins.
    pub id: String,
    /// LDtk display name (editor-facing / entity naming only).
    pub name: String,
    /// World-space center of the shrine's interaction box.
    pub pos: ae::Vec2,
    /// Interaction half-extent, taken from the LDtk entity's box size.
    pub half_extent: ae::Vec2,
}

/// Authored encounter trigger geometry in the room IR. The world layer carries
/// where the trigger was authored; the encounter loader converts it to the
/// encounter domain type.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EncounterTriggerSpec {
    /// The authored `id` field, or empty when the author left it blank — the
    /// loader falls back to the area id, which is a fact only it knows.
    pub id: String,
    /// World-space minimum corner of the trigger volume.
    pub min: ae::Vec2,
    /// World-space size of the trigger volume.
    pub size: ae::Vec2,
    /// Authored camera zoom for the encounter, defaulted by the loader.
    pub camera_zoom: Option<f32>,
    /// What the chest of the cleared encounter holds. `None`: the loader's
    /// small heal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reward: Option<PickupKind>,
}

/// A part of a room with a look, and if it names one a music track, of its
/// own: a barn on a hill, the mouth of a mine under it. Presentation only. The
/// room's theme and music (`RoomMetadata`) are those of the rest.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LookZoneSpec {
    pub aabb: ae::Aabb,
    /// The theme whose terrain skin the blocks inside take.
    pub terrain: String,
    /// Nothing of a theme's decor (a barrel, a gear) stands inside: a furnished
    /// room, or a place where it would read as a thing of the play.
    #[serde(default)]
    pub bare: bool,
    /// Add this percent of darkness inside the zone. Lamps reduce it.
    #[serde(default)]
    pub darkness_pct: u8,
    /// The track heard while a listener stands inside, in place of the room's
    /// own music, or `cue:state` for one state of an adaptive cue
    /// ([`cue_state`]). A fight, a scene and the radio outrank it as they do
    /// the room's.
    #[serde(default)]
    pub music_track: Option<String>,
}

/// The track of the first zone with music that holds `at`.
pub fn zone_music(zones: &[LookZoneSpec], at: ae::Vec2) -> Option<&str> {
    let holds = |zone: &&LookZoneSpec| {
        let (lo, hi): (ae::Vec2, ae::Vec2) = (zone.aabb.min.into(), zone.aabb.max.into());
        at.cmpge(lo).all() && at.cmplt(hi).all()
    };
    zones.iter().filter(holds).find_map(|zone| zone.music_track.as_deref())
}

/// The cue and its state in a zone's `music_track` of the form `cue:state`.
pub fn cue_state(music: &str) -> Option<(&str, &str)> {
    music.split_once(':')
}

/// The parts of the block `min..max` by the look zone they are in, in order,
/// and last what is in none (`None`). Where two zones overlap the first has
/// it. A block of the ground can go on under two looks: its picture is cut at
/// the zone's edge, and its collision is not.
pub fn look_pieces(zones: &[LookZoneSpec], min: ae::Vec2, max: ae::Vec2) -> Vec<(Option<usize>, ae::Vec2, ae::Vec2)> {
    let mut out = Vec::new();
    let mut rest = vec![(min, max)];
    for (index, zone) in zones.iter().enumerate() {
        let (lo, hi): (ae::Vec2, ae::Vec2) = (zone.aabb.min.into(), zone.aabb.max.into());
        let mut outside = Vec::new();
        for (a, b) in rest {
            let (c, d) = (a.max(lo), b.min(hi));
            if c.x >= d.x || c.y >= d.y {
                outside.push((a, b));
                continue;
            }
            out.push((Some(index), c, d));
            let sides = [
                (a, ae::Vec2::new(b.x, c.y)),
                (ae::Vec2::new(a.x, d.y), b),
                (ae::Vec2::new(a.x, c.y), ae::Vec2::new(c.x, d.y)),
                (ae::Vec2::new(d.x, c.y), ae::Vec2::new(b.x, d.y)),
            ];
            outside.extend(sides.into_iter().filter(|(a, b)| b.x > a.x && b.y > a.y));
        }
        rest = outside;
    }
    out.extend(rest.into_iter().map(|(a, b)| (None, a, b)));
    out
}

#[cfg(test)]
mod look_tests {
    use super::*;

    #[test]
    fn a_floor_is_cut_at_the_edge_of_a_look_zone() {
        let v = ae::Vec2::new;
        let barn = LookZoneSpec { aabb: ae::Aabb { min: v(0.0, 0.0).into(), max: v(100.0, 80.0).into() }, terrain: "barn".into(), bare: false, darkness_pct: 0, music_track: None };
        let pieces = look_pieces(std::slice::from_ref(&barn), v(0.0, 50.0), v(160.0, 90.0));
        assert_eq!(pieces, [
            (Some(0), v(0.0, 50.0), v(100.0, 80.0)),
            (None, v(0.0, 80.0), v(160.0, 90.0)),
            (None, v(100.0, 50.0), v(160.0, 80.0)),
        ]);
        assert_eq!(look_pieces(&[barn], v(200.0, 0.0), v(210.0, 10.0)), [(None, v(200.0, 0.0), v(210.0, 10.0))]);
        assert_eq!(look_pieces(&[], v(0.0, 0.0), v(9.0, 9.0)), [(None, v(0.0, 0.0), v(9.0, 9.0))]);
    }

    #[test]
    fn a_zone_s_music_is_heard_inside_it_only() {
        let v = ae::Vec2::new;
        let zone = |max: f32, music: Option<&str>| LookZoneSpec {
            aabb: ae::Aabb { min: v(0.0, 0.0).into(), max: v(max, 80.0).into() },
            terrain: "barn".into(),
            bare: false,
            darkness_pct: 0,
            music_track: music.map(str::to_owned),
        };
        let zones = [zone(200.0, None), zone(100.0, Some("workshop"))];
        assert_eq!(zone_music(&zones, v(50.0, 40.0)), Some("workshop"));
        assert_eq!(zone_music(&zones, v(150.0, 40.0)), None);
    }
}

/// An authored cutscene trigger volume: a player body inside it starts the
/// cutscene, in the room it belongs to. The room-entry cutscene
/// (`RoomMetadata::entry_cutscene`) answers "on arrival"; this answers "here",
/// so a scene starts where its people are and not at the door.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CutsceneTriggerSpec {
    /// The id of a script in the cutscene library.
    pub cutscene: String,
    /// World-space minimum corner of the volume.
    pub min: ae::Vec2,
    /// World-space size of the volume.
    pub size: ae::Vec2,
    /// The encounter that must be cleared before the volume plays its
    /// cutscene (`after_encounter`), when it has one: a scene that belongs
    /// after a fight does not play while a body crosses the volume during it.
    #[serde(default)]
    pub after_encounter: Option<String>,
}

/// A switch's authored `on_activate` line in the room IR. It remains a typed
/// room facet instead of widening the closed Tier-0 `PlacementSchema` for a
/// command string consumed only by switch-command lowering. Most switches omit
/// it and use their normal action/target fields.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SwitchCommandSpec {
    /// The switch's authored `id` — the key `SwitchActivation` joins on.
    pub switch_id: String,
    /// The authored command line, already trimmed and known non-empty.
    pub line: String,
    /// The authored condition line that a press must satisfy (`requires`).
    pub requires: Option<String>,
    /// The command line for a press that does not satisfy `requires`
    /// (`otherwise`).
    pub otherwise: Option<String>,
}

/// An authored encounter's lock wall, in the room IR. One per area at most.
///
/// See [`EncounterTriggerSpec`] for why this lives here rather than being read
/// off the project, and for why it is not `ambition_encounter::LockWallSpec`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EncounterLockWallSpec {
    /// The wall's authored `id`, or empty when it has none. Only the GATED
    /// reader needs it — an encounter's own wall is identified by its area.
    pub id: String,
    /// The authored `gated_by` condition, when this wall is a gate rather than
    /// an encounter's.  absent is meaningful and common: a `LockWall` with no
    /// `gated_by` belongs to the encounter whose phase drives it, or is inert.
    pub gated_by: Option<String>,
    /// The authored `look`: the prop sheet that draws this wall while it
    /// stands (a door, a gate), in place of the lock wall tile. Presentation
    /// only: the wall is the same solid with or without it.
    #[serde(default)]
    pub look: Option<String>,
    /// World-space minimum corner of the wall.
    pub min: ae::Vec2,
    /// World-space size of the wall.
    pub size: ae::Vec2,
    /// What it keeps shut while it stands: its box is solid (the default),
    /// or no ladder in its box can be climbed. Authored `locks`; only a
    /// gate (`gated_by`) can lock climbing.
    #[serde(default, skip_serializing_if = "LockedPassage::is_solid")]
    pub locks: LockedPassage,
}

/// What a standing lock wall keeps shut ([`EncounterLockWallSpec::locks`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LockedPassage {
    /// Its box is solid.
    #[default]
    Solid,
    /// The ladders in its box are not there to climb.
    Climbing,
}

impl LockedPassage {
    pub fn is_solid(&self) -> bool {
        *self == Self::Solid
    }

    /// The authored spelling (`Solid`, `Climbing`); `None` for another.
    pub fn from_authored(authored: &str) -> Option<Self> {
        match authored {
            "Solid" => Some(Self::Solid),
            "Climbing" => Some(Self::Climbing),
            _ => None,
        }
    }
}

/// LDtk-authored localized-gravity zone (a [`ambition_platformer2d_shared_tangle::gravity::GravityZone`]).
/// `oscillate_amplitude > 0` also attaches a [`ambition_platformer2d_shared_tangle::gravity::OscillatingZone`]
/// so the column slides horizontally. The authored-placement home for the debug
/// `spawn_debug_gravity_zone_once`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GravityZoneSpec {
    /// LDtk iid — stable across rebuilds for save/debug joins.
    pub id: String,
    /// LDtk display name (editor-facing / entity naming only).
    pub name: String,
    /// World-space center of the zone.
    pub center: ae::Vec2,
    /// Zone half-extent, taken from the LDtk entity's box size.
    pub half_extent: ae::Vec2,
    /// Gravity direction inside the zone (e.g. `(0,-1)` = up). Zero is a round
    /// well about the center, half the zone's shorter side in radius.
    pub dir: ae::Vec2,
    /// Horizontal slide amplitude in px; `0` = a static column.
    pub oscillate_amplitude: f32,
    /// Slide frequency (used only when `oscillate_amplitude > 0`).
    pub oscillate_freq: f32,
}

/// Authored entity payload — `(id, name, aabb, payload)`. Per-family typing
/// keeps authored entities out of the engine crate.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Authored<T> {
    pub id: String,
    pub name: String,
    pub aabb: ae::Aabb,
    pub payload: T,
}

impl<T> Authored<T> {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        aabb: ae::Aabb,
        payload: impl Into<T>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            aabb,
            payload: payload.into(),
        }
    }
}

/// Initial horizontal orientation authored on an enemy placement.
///
/// This is placement context, not a character or brain property: the same
/// character/controller pair may be placed facing either way. Runtime body
/// kinematics still use a signed scalar; this enum keeps that implementation
/// detail out of authored room data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SpawnFacing {
    Left,
    #[default]
    Right,
}

impl SpawnFacing {
    /// Signed facing consumed by `BodyKinematics`: left = -1, right = +1.
    pub const fn sign(self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }

    /// Whether serialization may omit this value without changing semantics.
    pub const fn is_default(&self) -> bool {
        matches!(self, Self::Right)
    }
}

/// The depth plane an authored placement stands in.
///
/// A placement fact, not a character fact: the giant gnu is scenery behind the
/// fight in GNU-ton's arena and an exhibit you can talk to in the hall. The
/// body carries it as `ambition_platformer2d_core::DepthPlane`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SpawnPlane {
    /// Where the fight happens.
    #[default]
    Playable,
    /// Just behind it: combat does not reach the body.
    Behind,
}

impl SpawnPlane {
    /// Whether serialization may omit this value without changing semantics.
    pub const fn is_default(&self) -> bool {
        matches!(self, Self::Playable)
    }
}

/// What a boss placement states: its driver, and how it stands to its room and
/// to the other bodies of its fight.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BossSpawnSpec {
    pub brain: ambition_entity_catalog::placements::BossBrain,
    /// The boss is in its room only while the condition holds, answered when
    /// the room's plan is prepared, as an `NpcSpawn`'s is
    /// ([`crate::placements::PlacementRecord::present_when`]): the car of a
    /// game show is in the closet only when it was won.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub present_when: Option<crate::placements::PresenceCondition>,
    /// The boss placement that this one succeeds. It sleeps (`Dormant`) until
    /// the save records its predecessor `Cleared` (Wolfenstein's head rises as
    /// the Inugami when he falls).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wakes_after: Option<String>,
    /// It sleeps until the condition holds, and then wakes wherever the player
    /// is: a scene plays out before the fight. It replaces the wake radius.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wakes_when: Option<crate::placements::PresenceCondition>,
    /// The enemy placement it fights beside and conducts (GNU-ton's giant). A
    /// member of its fight, not a mount: nothing carries or steers the other,
    /// and the partner's defeat is not the fight's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fights_beside: Option<String>,
    /// The plane it arrives in when its `present_when` comes true while the
    /// room is live (`PlacementRecord::arrives_in`).
    #[serde(default, skip_serializing_if = "SpawnPlane::is_default")]
    pub arrives_in: SpawnPlane,
    /// How long its defeat is remembered. The default keeps it for ever.
    /// `OnRest` brings the boss back when Scout rests (the salt mine's slug).
    #[serde(default)]
    pub respawn: ambition_entity_catalog::placements::RespawnPolicy,
}

/// A boss that states only its driver.
impl From<ambition_entity_catalog::placements::BossBrain> for BossSpawnSpec {
    fn from(brain: ambition_entity_catalog::placements::BossBrain) -> Self {
        Self {
            brain,
            present_when: None,
            wakes_after: None,
            wakes_when: None,
            fights_beside: None,
            arrives_in: SpawnPlane::default(),
            respawn: Default::default(),
        }
    }
}

/// How a placed body starts near a surface.
///
/// A placement is drawn in an editor, and it is seldom exactly on its floor.
/// A body that starts above its floor falls to it when the room starts, and
/// each fall plays a landing sound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SpawnGrounding {
    /// The character decides. A body that walks starts on the ground under
    /// its placement, and a body that flies starts where it is placed.
    #[default]
    Auto,
    /// The body starts on the ground under its placement.
    Ground,
    /// The body starts exactly where it is placed, and falls from there if
    /// it can fall. For a body that must drop in.
    Exact,
    /// A crawler starts at the placement with its feet toward the ceiling.
    Ceiling,
}

impl SpawnGrounding {
    /// Whether serialization may omit this value without changing semantics.
    pub const fn is_default(&self) -> bool {
        matches!(self, Self::Auto)
    }

    /// Whether a body starts on the ground under its placement. `flies` is
    /// what its character states (`CharacterLocomotion::baseline_free_flight`).
    pub const fn puts_on_ground(self, flies: bool) -> bool {
        match self {
            Self::Auto => !flies,
            Self::Ground => true,
            Self::Exact | Self::Ceiling => false,
        }
    }
}

/// An authored enemy's behaviour and its art are two different identities.
///
/// `brain` selects behavior while `character_id` selects the body. Gameplay
/// identity never depends on the editor-facing display name.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EnemySpawnSpec {
    /// What it does: which driver policy plays this placement of the character.
    /// It selects nothing about the body; that is [`Self::character_id`].
    pub brain: ambition_entity_catalog::placements::CharacterBrain,
    /// Which `CharacterDefinition` this spawn instantiates: the body's
    /// gameplay identity. The sprite a body wears never determines which
    /// character it is.
    ///
    /// Required. The lowering refuses an authored entity with no id; it does
    /// not supply a default.
    pub character_id: ambition_entity_catalog::CharacterId,
    /// Which way this occurrence initially faces.
    ///
    /// `Right` preserves the default `+1.0` runtime facing. Authoring surfaces
    /// may state `Left` explicitly without coupling character/controller data to
    /// stage direction.
    #[serde(default, skip_serializing_if = "SpawnFacing::is_default")]
    pub facing: SpawnFacing,
    /// The depth plane this occurrence stands in. `Playable` (the default) is
    /// where the fight happens.
    #[serde(default, skip_serializing_if = "SpawnPlane::is_default")]
    pub plane: SpawnPlane,
    /// How this body starts near a surface. `Auto` lets the character decide.
    #[serde(default, skip_serializing_if = "SpawnGrounding::is_default")]
    pub grounding: SpawnGrounding,
    /// Placement-specific respawn policy. `None` means the placement did not
    /// specify one, so construction uses `UNDESCRIBED_BODY_RESPAWN`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub respawn: Option<ambition_entity_catalog::placements::RespawnPolicy>,
    /// Placement-specific initial disposition. `None` keeps the disposition
    /// resolved by character construction; an authored value overrides it for
    /// this occurrence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disposition: Option<ambition_entity_catalog::placements::SpawnDisposition>,
    /// The shared controller policy this placement wants, by
    /// provider-relative name. The same character can use different profiles
    /// at different placements, and one profile can drive different
    /// characters.
    ///
    /// `None` uses the character's own profile. A name that resolves to
    /// nothing is a construction error, the same contract as
    /// `CharacterDefinition::autonomous_policy`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brain_profile: Option<ambition_entity_catalog::BrainProfileRef>,
    /// What this occurrence leaves where it is defeated, beside what every
    /// defeated enemy of its game leaves: health, coins or a catalog item.
    /// `None` leaves nothing more. A body that comes back leaves it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reward: Option<PickupKind>,
}

impl EnemySpawnSpec {
    /// The character is a constructor argument, so a placement that names no
    /// creature does not compile.
    pub fn new(
        brain: ambition_entity_catalog::placements::CharacterBrain,
        character_id: impl Into<ambition_entity_catalog::CharacterId>,
    ) -> Self {
        Self {
            brain,
            character_id: character_id.into(),
            facing: SpawnFacing::default(),
            plane: SpawnPlane::default(),
            grounding: SpawnGrounding::default(),
            respawn: None,
            disposition: None,
            brain_profile: None,
            reward: None,
        }
    }

    /// The presentation identity this spawn wears: which sheet, portrait
    /// and animation set the renderer binds.
    ///
    /// Resolves from the required character id; display names are not
    /// identity fallbacks. This accessor keeps presentation and gameplay on
    /// one name for the same question.
    pub fn presentation_identity(&self) -> &str {
        self.character_id.as_str()
    }

    /// Which `CharacterDefinition` this spawn instantiates.
    ///
    /// No fallback and no `Option`: every placement states its character.
    pub fn gameplay_character_id(&self) -> &ambition_entity_catalog::CharacterId {
        &self.character_id
    }

    pub fn with_character_id(
        mut self,
        character_id: impl Into<ambition_entity_catalog::CharacterId>,
    ) -> Self {
        self.character_id = character_id.into();
        self
    }

    /// Author how this placement's body feels about the player. See
    /// [`Self::disposition`].
    pub fn with_disposition(
        mut self,
        disposition: ambition_entity_catalog::placements::SpawnDisposition,
    ) -> Self {
        self.disposition = Some(disposition);
        self
    }

    /// Author when this placement's body comes back. See [`Self::respawn`].
    pub fn with_respawn(
        mut self,
        respawn: ambition_entity_catalog::placements::RespawnPolicy,
    ) -> Self {
        self.respawn = Some(respawn);
        self
    }
}

/// Pure authored damage-volume payload carried by [`RoomSpec`]. Runtime combat
/// crates lower this to their live `DamageVolume`; the world IR only stores
/// plain data.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HazardVolumeSpec {
    pub damage: i32,
    pub knockback: [f32; 2],
    pub kind: ambition_entity_catalog::placements::DamageKind,
    pub team: ambition_entity_catalog::placements::DamageTeam,
    pub hitstop_seconds: f32,
    pub respawn: ambition_entity_catalog::placements::HazardRespawn,
    pub path_id: Option<String>,
    pub motion: Option<ae::KinematicPath>,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strike: Option<ambition_entity_catalog::placements::HazardStrike>,
}

impl HazardVolumeSpec {
    pub fn new(amount: i32) -> Self {
        Self {
            damage: amount,
            knockback: [0.0, 0.0],
            kind: ambition_entity_catalog::placements::DamageKind::Hazard,
            team: ambition_entity_catalog::placements::DamageTeam::Environment,
            hitstop_seconds: 0.0,
            respawn: ambition_entity_catalog::placements::HazardRespawn::Never,
            path_id: None,
            motion: None,
            enabled: true,
            strike: None,
        }
    }
}

/// Tier-0 authored interaction payload, re-exported here to keep the room
/// authoring/lowering path stable.
pub use ambition_entity_catalog::placements::{InteractableSpec, InteractionKindSpec};

/// Tier-0 authored pickup payload, re-exported here to keep the room
/// authoring/lowering path stable.
pub use ambition_entity_catalog::placements::PickupSpec;
pub use ambition_entity_catalog::PickupKind;

/// Tier-0 authored chest payload, re-exported here to keep the room
/// authoring/lowering path stable.
pub use ambition_entity_catalog::placements::ChestSpec;

/// Tier-0 authored breakable payload and related enums, re-exported here to
/// keep the room authoring/lowering path stable.
pub use ambition_entity_catalog::placements::{
    BreakableCollisionSpec, BreakableSpec, BreakableStateSpec, BreakableTriggerSpec,
};

#[cfg(test)]
mod enemy_spawn_identity_tests {
    use super::{EnemySpawnSpec, SpawnFacing};

    /// Authored room data uses a semantic direction while the body keeps its existing signed
    /// runtime representation.
    #[test]
    fn spawn_facing_is_semantic_and_backwards_compatible() {
        let spec = EnemySpawnSpec::new(
            ambition_entity_catalog::placements::CharacterBrain::Passive,
            "fretjaw",
        );
        assert_eq!(spec.facing, SpawnFacing::Right);
        assert_eq!(SpawnFacing::Right.sign(), 1.0);
        assert_eq!(SpawnFacing::Left.sign(), -1.0);
    }

    /// `Auto` follows the character, and a placement can state either answer.
    #[test]
    fn a_placement_states_where_its_body_starts_or_lets_the_character_decide() {
        use super::SpawnGrounding::{Auto, Exact, Ground};
        let spec = EnemySpawnSpec::new(
            ambition_entity_catalog::placements::CharacterBrain::Passive,
            "fretjaw",
        );
        assert_eq!(spec.grounding, Auto);
        let (walks, flies) = (false, true);
        assert!(Auto.puts_on_ground(walks));
        assert!(!Auto.puts_on_ground(flies));
        assert!(Ground.puts_on_ground(walks) && Ground.puts_on_ground(flies));
        assert!(!Exact.puts_on_ground(walks) && !Exact.puts_on_ground(flies));
    }

    /// Presentation and gameplay identity are both derived from the required
    /// `character_id`, so they cannot disagree.
    #[test]
    fn presentation_and_gameplay_cannot_disagree_about_the_character() {
        let spec = EnemySpawnSpec::new(
            ambition_entity_catalog::placements::CharacterBrain::Custom(
                "medium_striker".to_string(),
            ),
            "fretjaw",
        );
        assert_eq!(spec.presentation_identity(), "fretjaw");
        assert_eq!(spec.gameplay_character_id().as_str(), "fretjaw");
        assert_eq!(
            spec.presentation_identity(),
            spec.gameplay_character_id().as_str(),
            "one field answers both questions; there is no second source to drift",
        );
    }
}
