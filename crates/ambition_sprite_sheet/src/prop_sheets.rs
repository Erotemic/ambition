//! The `prop_sheets` schema: the prop sheets a game draws, as data in its
//! pack. Also `platform_looks`: how a moving platform drawn as one of those
//! sheets is laid on its platform.
//!
//! A row is keyed by the `kind` a room's prop names, which is also the sheet
//! target: the row loads `<sprite folder>/<kind>_spritesheet.png` with the
//! rest of the art. This module owns the declarations that loading and rendering
//! share. The asset loader decodes sheets when a room needs them.

use std::collections::BTreeMap;

use serde::Deserialize;
use bevy::prelude::{App, Resource};

use crate::character::SheetTuning;

/// The authored FILE kind.
pub const PROP_SHEETS_SCHEMA: &str = "prop_sheets";

/// The identity of one prop kind in the sheet table.
pub const PROP_SHEET_ROW_SCHEMA: &str = "prop_sheet";

/// The capability that owns the schema.
pub const SPRITES_CAPABILITY: &str = "sprites";

/// A switch built into a prop. Its sound plays at the point of use.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntegratedControl {
    pub cue: Option<String>,
}

/// The finish of text on a sign.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub enum SignInk {
    Chalk,
    DarkPaint,
    LightPaint,
}

/// A line of chalk in the coordinates of the picture. The colour is sRGB.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ChalkLine(pub (u8, u8, u8), pub f32, pub Vec<(f32, f32)>);

/// A picture on an upright prop. Glass keeps the pigment dry.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChalkPicture {
    pub size: (f32, f32),
    #[serde(default)]
    pub glass: bool,
    /// Redraw the picture between demonstrations.
    #[serde(default)]
    pub redraw_when_dry: bool,
    pub lines: Vec<ChalkLine>,
}

/// How one prop kind's sheet is drawn.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthoredPropSheet {
    #[serde(default)]
    pub chalk: Option<Box<ChalkPicture>>,
    /// Apply this ink to text with an anchor on this prop.
    #[serde(default)]
    pub sign_ink: Option<SignInk>,
    /// The art includes the control for a switch centered inside this prop.
    #[serde(default)]
    pub integrated_control: Option<IntegratedControl>,
    /// The prop's box is multiplied by this to give the size it is drawn at.
    #[serde(default = "one")]
    pub scale: f32,
    /// Pixels trimmed from each edge of a frame when it is sampled.
    #[serde(default)]
    pub frame_sample_inset: u32,
    /// The sheet record the prop draws (its target). `None`: the record of
    /// the prop's own kind. A record can share its page image with others
    /// (the creator lab's props are one sheet).
    #[serde(default)]
    pub sheet: Option<String>,
    /// Draw from the shared sprite pack of the sheet first, at the quality
    /// tier of the game, and from the sheet's own page when the pack does
    /// not have it.
    #[serde(default)]
    pub packed: bool,
    /// Draw the prop behind the room's blocks: a wall of the room, which its
    /// floors and ledges stand in front of. By default a prop is scenery
    /// in front of the blocks and behind the cast.
    #[serde(default)]
    pub backdrop: bool,
    /// Load the sheet with the session. For art that no room places and that
    /// code draws at once: the pieces of a thing that breaks, a thrown object.
    /// Other art that no room places loads when something first asks for it.
    #[serde(default)]
    pub resident: bool,
    /// Which bodies the prop is drawn over ([`PropOver`]). By default none:
    /// it is scenery behind the cast.
    #[serde(default)]
    pub over: PropOver,
    /// Width in room units of one horizontal repeat. The prop box sets the height.
    #[serde(default)]
    pub repeat_width: Option<f32>,
    /// How far the picture leans in a full wind, as a part of its height: a
    /// plant (grass 0.05, a tree 0.01). It bends from its foot. 0 stands still.
    #[serde(default)]
    pub sways: f32,
    /// The light that the prop gives at night and in a dark room. It goes out
    /// when the prop breaks or is not shown.
    #[serde(default)]
    pub light: Option<PropLight>,
    /// The outside of a thing that a body can go into. The row's own picture
    /// is what is seen from inside.
    #[serde(default)]
    pub cover: Option<PropCover>,
}

/// The outside of a thing: drawn over its picture and over the actors in it,
/// until a player goes in.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropCover {
    /// The prop kind that draws the outside. Its frame is the same part of
    /// the room as the frame of the picture it covers.
    pub sheet: String,
    /// The space a body is inside, as the top left and the bottom right in
    /// the frame: `(0, 0)` is the frame's top left, `(1, 1)` its bottom right.
    /// The bottom is the floor. A body whose feet are over it is inside.
    pub inside: ((f32, f32), (f32, f32)),
    /// The lamps in it, placed in the frame. They shine through the windows
    /// while it is closed, and light the inside while it is open.
    #[serde(default)]
    pub lamps: Vec<PropLight>,
}

/// A lamp in a prop's picture.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct PropLight {
    /// Where it is in the prop's box: `(0, 0)` is the top left, `(1, 1)` the
    /// bottom right.
    pub at: (f32, f32),
    /// Room units.
    pub radius: f32,
    /// `0..=1`.
    pub intensity: f32,
    /// sRGB, `0..=1`.
    pub color: [f32; 3],
}

fn one() -> f32 {
    1.0
}

/// Which bodies a prop is drawn over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum PropOver {
    /// None: scenery behind the cast.
    #[default]
    Nothing,
    /// The bodies of the plane behind the playable one
    /// (`DepthPlane::BEHIND`), and not the playable cast: a stage panel
    /// hides what stands in its alcove until a scene brings it forward,
    /// and the player stays in front of it.
    BackdropBodies,
    /// The room's own actors, and not a player: a counter hides the legs of
    /// the clerk behind it, and the player who walks past stays in front.
    Actors,
    /// The whole cast, as a body's enclosure is drawn: a curtain in front
    /// of the stage.
    Cast,
}

impl AuthoredPropSheet {
    /// The tuning the sheet loader reads.
    pub fn tuning(&self) -> SheetTuning {
        SheetTuning::new(self.scale, self.frame_sample_inset)
    }

    /// The sheet record the prop of `kind` draws.
    pub fn target<'a>(&'a self, kind: &'a str) -> &'a str {
        self.sheet.as_deref().unwrap_or(kind)
    }
}

/// A game's prop sheets, by prop kind.
pub type PropSheetRows = BTreeMap<String, AuthoredPropSheet>;

/// Where one prop kind's sheet comes from: the sheet record `target` of the
/// current sheet generation, drawn from its page image in the sprite folder.
/// A `packed` sheet is drawn from the shared sprite pack first, at the
/// quality tier of the game.
#[derive(Clone, Debug)]
pub struct PropSheetSource {
    pub chalk: Option<std::sync::Arc<ChalkPicture>>,
    pub sign_ink: Option<SignInk>,
    /// This sheet supplies the switch art.
    pub integrated_control: Option<IntegratedControl>,
    /// World provider that owns this declaration. Shared declarations have no owner.
    pub world_provider: Option<String>,
    pub target: String,
    pub tuning: crate::character::SheetTuning,
    pub packed: bool,
    /// Drawn behind the room's blocks ([`AuthoredPropSheet::backdrop`]).
    pub backdrop: bool,
    /// Loads with the session ([`AuthoredPropSheet::resident`]).
    pub resident: bool,
    /// Which bodies it is drawn over ([`AuthoredPropSheet::over`]).
    pub over: PropOver,
    /// Horizontal period in room units ([`AuthoredPropSheet::repeat_width`]).
    pub repeat_width: Option<f32>,
    /// How far it leans in the wind ([`AuthoredPropSheet::sways`]).
    pub sways: f32,
    /// Its lamp ([`AuthoredPropSheet::light`]).
    pub light: Option<PropLight>,
    /// Its outside ([`AuthoredPropSheet::cover`]).
    pub cover: Option<PropCover>,
}

/// Prop sheet declarations shared by asset loading and presentation.
/// A registered kind can wait for its image without becoming an unknown kind.
///
#[derive(Resource, Clone, Debug, Default)]
pub struct PropSheets {
    /// By prop kind. A row that a world provider stated from its pack names
    /// the provider ([`PropSheets::state`]).
    rows: BTreeMap<String, PropSheetSource>,
    /// The kind prefixes that another presenter draws
    /// ([`PropSheets::present_elsewhere`]).
    elsewhere: Vec<String>,
}

impl PropSheets {
    /// Keep light sources and the covers of rooms at full contrast.
    pub fn takes_scenery_tint(&self, kind: &str) -> bool {
        self.rows.get(kind).is_some_and(|row| row.light.is_none() && row.cover.is_none())
    }

    /// A contact anchor lets a body use the prop without a separate switch.
    pub fn has_body_contact(&self, content: &crate::SpriteContent, kind: &str) -> bool {
        let Some(source) = self.rows.get(kind) else { return false };
        let Some(sheet) = crate::character::sheets::record_for_sheet_key(content, &source.target)
            else { return false };
        sheet.rows.iter().find(|row| row.animation == "idle")
            .and_then(|row| row.rects.first())
            .is_some_and(|frame| frame.anchors.keys().any(|key| key.starts_with("contact:")))
    }

    /// The control drawn into the sheet of the first of these prop kinds that
    /// has one. The caller gives the kinds of the props that stand where the
    /// switch is (`PropSpec::holds`), for its picture and for its sound.
    pub fn control_among<'k>(&self, kinds: impl IntoIterator<Item = &'k str>) -> Option<&IntegratedControl> {
        kinds.into_iter().find_map(|kind| self.rows.get(kind)?.integrated_control.as_ref())
    }

    /// The full-quality sheet and draw parameters for a placed prop.
    pub fn contact_frame<'a>(
        &self,
        content: &'a crate::SpriteContent,
        kind: &str,
        draw: ambition_entity_catalog::prop_appearance::PropDraw,
        size: bevy::math::Vec2,
    ) -> Option<PropContactFrame<'a>> {
        let source = self.rows.get(kind)?;
        if source.repeat_width.is_some() {
            return None;
        }
        let record = crate::character::sheets::record_for_sheet_key(content, &source.target)?;
        let rest = record.rows.iter().find(|row| row.animation == "idle")?.rects.first()?;
        let (size, origin) = if draw.fills_box() {
            (size, bevy::sprite::Anchor::CENTER)
        } else {
            let spec = crate::character::sheets::spec_from_record(record, &source.tuning);
            if spec.column_slices().is_some() {
                return None;
            }
            draw_geometry(draw, &spec, size)
        };
        Some(PropContactFrame { anchors: &rest.anchors, size, origin: origin.0 })
    }

    /// Add the sheet for `kind`. A kind has one sheet, so a second row for
    /// the same kind is a composition error.
    pub fn register(&mut self, kind: impl Into<String>, source: PropSheetSource) {
        let kind = kind.into();
        assert!(
            !self.rows.contains_key(&kind),
            "the prop kind `{kind}` has two sheets registered; a kind has one look"
        );
        self.rows.insert(kind, source);
    }

    /// True when content declares a sheet for this kind.
    pub fn contains(&self, kind: &str) -> bool {
        self.rows.contains_key(kind)
    }

    /// Give each prop whose kind starts with `prefix` to another presenter.
    /// The renderer spawns the prop's visual entity (its place, its size and
    /// its kind) and draws nothing on it: no sheet is loaded for it, and it
    /// is not an unknown kind. The presenter finds the entity by its kind and
    /// draws it.
    pub fn present_elsewhere(&mut self, prefix: impl Into<String>) {
        let prefix = prefix.into();
        if !self.elsewhere.contains(&prefix) {
            self.elsewhere.push(prefix);
        }
    }

    /// True when another presenter draws the props of this kind.
    pub fn is_presented_elsewhere(&self, kind: &str) -> bool {
        self.elsewhere.iter().any(|prefix| kind.starts_with(prefix.as_str()))
    }

    /// True when the sheet of this kind is drawn behind the room's blocks.
    pub fn is_backdrop(&self, kind: &str) -> bool {
        self.rows.get(kind).is_some_and(|source| source.backdrop)
    }

    /// Which bodies the sheet of this kind is drawn over.
    pub fn over(&self, kind: &str) -> PropOver {
        self.rows.get(kind).map_or(PropOver::Nothing, |source| source.over)
    }

    /// The width of one repeat of this kind's art in room units.
    pub fn repeat_width(&self, kind: &str) -> Option<f32> {
        self.rows
            .get(kind)
            .and_then(|source| source.repeat_width)
            .filter(|width| width.is_finite() && *width >= 1.0)
    }

    pub fn sign_ink(&self, kind: &str) -> Option<SignInk> {
        self.rows.get(kind)?.sign_ink
    }

    /// The lamp of a prop of `kind` ([`AuthoredPropSheet::light`]).
    pub fn light(&self, kind: &str) -> Option<PropLight> {
        self.rows.get(kind).and_then(|source| source.light)
    }

    /// The outside of a thing of `kind` ([`AuthoredPropSheet::cover`]).
    pub fn cover(&self, kind: &str) -> Option<&PropCover> {
        self.rows.get(kind).and_then(|source| source.cover.as_ref())
    }

    /// The picture on this prop, if any.
    pub fn chalk(&self, kind: &str) -> Option<&ChalkPicture> {
        self.rows.get(kind)?.chalk.as_deref()
    }

    /// How far a prop of `kind` leans in a full wind, as a part of its height.
    pub fn sways(&self, kind: &str) -> f32 {
        self.rows.get(kind).map_or(0.0, |source| source.sways)
    }

    /// Each kind and its sheet, in the order of the kinds.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &PropSheetSource)> {
        self.rows.iter().map(|(kind, source)| (kind.as_str(), source))
    }

    /// State `world_provider`'s pack rows: they replace the rows it stated
    /// before, and a kind it no longer states is withdrawn. Returns the
    /// withdrawn kinds, whose sheets the caller forgets. A row names its provider, so the provider
    /// keeps no list of its own. A kind another provider registered is refused, and nothing
    /// changes: a reload must not take another provider's look.
    pub fn state(&mut self, world_provider: &str, rows: &PropSheetRows) -> Result<Vec<String>, String> {
        let own = |source: &PropSheetSource| source.world_provider.as_deref() == Some(world_provider);
        let taken: Vec<&String> =
            rows.keys().filter(|kind| self.rows.get(*kind).is_some_and(|source| !own(source))).collect();
        if !taken.is_empty() {
            return Err(format!("prop sheet kind(s) {taken:?} belong to another provider"));
        }
        let withdrawn =
            self.rows.iter().filter(|(kind, source)| own(source) && !rows.contains_key(*kind)).map(|(kind, _)| kind.clone()).collect();
        self.rows.retain(|_, source| !own(source));
        self.rows.extend(rows.iter().map(|(kind, row)| (kind.clone(), sprite_folder_row(world_provider, kind, row))));
        Ok(withdrawn)
    }
}

/// Size and origin of the quad for a placed prop.
pub fn draw_geometry(
    draw: ambition_entity_catalog::prop_appearance::PropDraw,
    spec: &crate::character::CharacterSheetSpec,
    size: bevy::math::Vec2,
) -> (bevy::math::Vec2, bevy::sprite::Anchor) {
    if draw.fills_box() {
        (size, bevy::sprite::Anchor::CENTER)
    } else {
        (crate::character::sprite_render_size(spec, size), crate::character::feet_anchor_for(spec, size))
    }
}

/// Named contact points in the first frame of a placed prop.
pub struct PropContactFrame<'a> {
    anchors: &'a std::collections::BTreeMap<String, crate::NormPoint>,
    size: bevy::math::Vec2,
    origin: bevy::math::Vec2,
}

impl PropContactFrame<'_> {
    /// The point from the placement center, before rotation.
    pub fn point(&self, name: &str, [flip_x, flip_y]: [bool; 2]) -> Option<bevy::math::Vec2> {
        let at = self.anchors.get(name)?;
        if !(0.0..=1.0).contains(&at.x) || !(0.0..=1.0).contains(&at.y) {
            return None;
        }
        let x = if flip_x { 1.0 - at.x } else { at.x };
        let y = if flip_y { 1.0 - at.y } else { at.y };
        let origin_x = if flip_x { -self.origin.x } else { self.origin.x };
        let origin_y = if flip_y { -self.origin.y } else { self.origin.y };
        Some(bevy::math::Vec2::new(x - 0.5 - origin_x, y - 0.5 + origin_y) * self.size)
    }
}

/// A pack row's source.
fn sprite_folder_row(world_provider: &str, kind: &str, row: &AuthoredPropSheet) -> PropSheetSource {
    PropSheetSource {
        world_provider: Some(world_provider.into()),
        target: row.target(kind).to_string(),
        tuning: row.tuning(),
        packed: row.packed,
        backdrop: row.backdrop,
        resident: row.resident,
        sign_ink: row.sign_ink,
        integrated_control: row.integrated_control.clone(),
        over: row.over,
        repeat_width: row.repeat_width,
        sways: row.sways,
        chalk: row.chalk.clone().map(std::sync::Arc::from),
        light: row.light,
        cover: row.cover.clone(),
    }
}

/// Register prop sheets from a content plugin's `build`.
pub trait PropSheetsAppExt {
    fn register_prop_sheet(&mut self, kind: impl Into<String>, source: PropSheetSource) -> &mut Self;
    /// Register each row of a pack's `prop_sheets` as `world_provider`'s, for a
    /// reload to state again ([`PropSheets::state`]).
    fn register_prop_sheet_rows(&mut self, world_provider: &str, rows: &PropSheetRows) -> &mut Self;
}

impl PropSheetsAppExt for App {
    fn register_prop_sheet(&mut self, kind: impl Into<String>, source: PropSheetSource) -> &mut Self {
        self.world_mut()
            .get_resource_or_init::<PropSheets>()
            .register(kind, source);
        self
    }

    fn register_prop_sheet_rows(&mut self, world_provider: &str, rows: &PropSheetRows) -> &mut Self {
        for (kind, row) in rows {
            self.register_prop_sheet(kind.clone(), sprite_folder_row(world_provider, kind, row));
        }
        self
    }
}

/// Each row the loader cannot draw, named by its kind and field.
#[cfg(feature = "content_pack")]
fn problems(rows: &PropSheetRows) -> Vec<String> {
    let mut problems = Vec::new();
    for (kind, row) in rows {
        if kind.trim().is_empty() || kind.contains('/') {
            problems.push(format!("`{kind}` is not a sheet target; it is a name with no `/`"));
        }
        if row.sheet.as_deref().is_some_and(|sheet| sheet.trim().is_empty() || sheet.contains('/')) {
            problems.push(format!("`{kind}.sheet` is {:?}; it is a sheet target, a name with no `/`", row.sheet));
        }
        if !(row.scale.is_finite() && row.scale > 0.0) {
            problems.push(format!("`{kind}.scale` is {}; it is finite and more than 0", row.scale));
        }
        let lamps = row.cover.iter().flat_map(|cover| &cover.lamps);
        if row.light.iter().chain(lamps).any(|light| light.radius <= 0.0 || !(0.0..=1.0).contains(&light.intensity)) {
            problems.push(format!("each light of `{kind}` has a radius over 0 and an intensity from 0 to 1"));
        }
        if !(0.0..=0.3).contains(&row.sways) {
            problems.push(format!("`{kind}.sways` is a part of the height from 0 to 0.3"));
        }
        if let Some(cover) = &row.cover {
            let ((left, top), (right, bottom)) = cover.inside;
            if !(0.0 <= left && left < right && right <= 1.0 && 0.0 <= top && top < bottom && bottom <= 1.0) {
                problems.push(format!("`{kind}.cover.inside` is {:?}; it is a box in the frame, from 0 to 1", cover.inside));
            }
            if !rows.contains_key(&cover.sheet) {
                problems.push(format!("`{kind}.cover.sheet` is `{}`; it is a prop kind of the same file", cover.sheet));
            }
        }
        if row.repeat_width.is_some_and(|width| !width.is_finite() || width < 1.0) {
            problems.push(format!("`{kind}.repeat_width` must be finite and at least 1 room unit"));
        }
    }
    problems
}

/// The schema.
#[cfg(feature = "content_pack")]
pub fn prop_sheets_schema() -> ambition_content_pack::SchemaRegistration {
    use ambition_content_pack::{CapabilityId, RuntimeDisposition, SchemaId, SchemaRegistration, SchemaVersion};
    SchemaRegistration {
        id: SchemaId::new(PROP_SHEETS_SCHEMA),
        version: SchemaVersion(1),
        capability: CapabilityId::new(SPRITES_CAPABILITY),
        disposition: RuntimeDisposition::Runtime,
        doc: "The prop sheets a game draws, by kind. Each row sets the scale and frame trim.",
        handler: std::sync::Arc::new(PropSheetsSchema),
    }
}

#[cfg(feature = "content_pack")]
struct PropSheetsSchema;

#[cfg(feature = "content_pack")]
impl ambition_content_pack::ContentSchemaHandler for PropSheetsSchema {
    fn check(&self, facet: &ambition_content_pack::FacetSource<'_>, out: &mut ambition_content_pack::FacetOutcome) {
        use ambition_content_pack::DiagnosticCode;
        let rows = match facet.parse::<PropSheetRows>() {
            Ok(rows) => rows,
            Err(diagnostic) => {
                out.report(diagnostic);
                return;
            }
        };
        // Each file is a source of its own; the kinds are the identities.
        let id = facet.content_id_in("prop_sheets_source", facet.declared_path);
        for problem in problems(&rows) {
            out.report(facet.diagnostic(DiagnosticCode::MalformedSource, problem).about(id.clone()));
        }
        if out.failed() {
            return;
        }
        out.define(id, format!("{rows:?}"));
        for kind in rows.keys() {
            out.define(facet.content_id_in(PROP_SHEET_ROW_SCHEMA, kind), String::new());
        }
        out.lower(rows);
    }

    /// One table from every file. A kind in two files needs no check here: each
    /// file defines an id per kind, and the compiler refuses one defined twice.
    fn aggregate(
        &self,
        fragments: &[ambition_content_pack::LoweredFragment<'_>],
        out: &mut ambition_content_pack::AggregateOutcome,
    ) -> ambition_content_pack::Aggregation {
        let rows: PropSheetRows = fragments
            .iter()
            .filter_map(|fragment| fragment.get::<PropSheetRows>())
            .flat_map(|rows| rows.iter().map(|(kind, row)| (kind.clone(), row.clone())))
            .collect();
        out.lower(rows);
        ambition_content_pack::Aggregation::Defined
    }
}

/// The rows the pack states, or `None` when it has no `prop_sheets` source.
#[cfg(feature = "content_pack")]
pub fn lowered_prop_sheets(pack: &ambition_content_pack::PreparedContentPack) -> Option<&PropSheetRows> {
    ambition_content_pack::lowered_rules::<PropSheetRows>(pack, PROP_SHEETS_SCHEMA)
}

/// The authored FILE kind of the platform looks.
pub const PLATFORM_LOOKS_SCHEMA: &str = "platform_looks";

/// How a moving platform whose `visual` is a prop kind is drawn on it: the
/// row it loops, the span of the frame (in frame pixels) its width covers,
/// and the frame row (pixels from the top) its top surface is. The
/// Mockingbird's sharks: the back of the shark is the platform, so a body
/// stands on the saddle, not on the fin.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlatformLook {
    /// The prop sheet this look draws, when it is not the sheet of its own
    /// kind: a kind that is one part of the picture of another (the ramp of
    /// the cart is a row of the sheet of the cart).
    #[serde(default)]
    pub sheet: Option<String>,
    pub row: String,
    /// The frame `span_px` and `top_px` were measured in: the frame of the
    /// full-size sheet. A reduced copy of the sheet (a lower quality tier, a
    /// pack) has a smaller frame, and the platform is drawn at the same size
    /// from it. Measured 2026-10-10: the placement was read against the frame
    /// of the copy in use, so a half-size sheet was drawn at twice the size.
    pub frame_px: [f32; 2],
    pub span_px: [f32; 2],
    pub top_px: f32,
    /// The sheet is drawn facing left (it is flipped to fly right).
    #[serde(default)]
    pub authored_faces_left: bool,
    /// A second row of the same frame, drawn in front of each body: the near
    /// side of a thing a body stands IN. The cart of the intro: its near rail
    /// is this row, so a body on its bed is in the cart and not on it.
    #[serde(default)]
    pub front_row: Option<String>,
    /// How high the near side ([`Self::front_row`]) stands over the platform's
    /// top, in frame pixels (as `top_px`): a body whose feet are on the bed or
    /// over it below this height is IN the thing and drawn behind its near
    /// side; any other body is drawn in front of it. `None`: only a body on
    /// the bed is in it.
    #[serde(default)]
    pub rim_px: Option<f32>,
    /// A loose part that shakes it at one speed.
    #[serde(default)]
    pub hum: Option<PlatformHum>,
    /// Its wheels and rods: each is a sheet of its own, and turns by the
    /// distance that the platform goes.
    #[serde(default)]
    pub running_gear: Vec<RunningGear>,
    /// The distance (frame pixels) that one round of [`Self::row`] rolls. The
    /// row then goes by the distance, and not by time: its wheels turn on the
    /// rail.
    #[serde(default)]
    pub rolls_px: Option<f32>,
    /// The same for the row that it walks in (`MovingPlatformState::walks`):
    /// the distance of one round, so its feet do not slide.
    #[serde(default)]
    pub walks_px: Option<f32>,
    /// The row that it walks in is a flight, over its train and not behind it.
    #[serde(default)]
    pub flies: Option<PlatformFlight>,
    /// It is drawn as in a mirror: a locomotive at the west end of its train is
    /// the same drawing as one at the east end. The places in this look are
    /// those of the drawing, before the mirror.
    #[serde(default)]
    pub mirrored: bool,
    /// It goes along a second track: it is drawn behind the room's scenery (a
    /// station), and so behind each platform that passes it.
    #[serde(default)]
    pub behind: bool,
    /// It has a chimney, and is heard.
    #[serde(default)]
    pub engine: Option<PlatformEngine>,
}

/// One wheel or rod of a platform. Its numbers are in the pixels of the
/// look's frame ([`PlatformLook::frame_px`]).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunningGear {
    /// The prop sheet of the part, drawn about the middle of its frame.
    pub sheet: String,
    pub size_px: [f32; 2],
    /// The middle of the axle that moves it. For a side rod, the middle of
    /// the axles it joins.
    pub axle_px: [f32; 2],
    /// The radius of the wheel on that axle.
    pub radius_px: f32,
    #[serde(default)]
    pub moves: GearMotion,
    /// It is drawn over the platform's picture, and not behind it.
    #[serde(default)]
    pub over: bool,
}

/// What a part does while its wheel turns. A wheel's crank pin is drawn on the
/// right of its axle, `crank_px` from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GearMotion {
    /// It turns about its axle.
    #[default]
    Turns,
    /// It goes round with the pins and stays level.
    Joins { crank_px: f32 },
    /// One end is on the pin. The other is `reach_px` from it (negative is to
    /// the left), and slides along the row `slide_y_px`.
    Drives { crank_px: f32, reach_px: f32, slide_y_px: f32 },
}

impl RunningGear {
    /// Where its middle is and how far it has turned (clockwise, radians),
    /// after the platform has gone `gone_px` to the right. `y` is down.
    pub fn at(&self, gone_px: f32) -> ([f32; 2], f32) {
        let angle = (gone_px / self.radius_px.max(1.0)) % std::f32::consts::TAU;
        let [x, y] = self.axle_px;
        let pin = |crank: f32| [x + crank * angle.cos(), y + crank * angle.sin()];
        match self.moves {
            GearMotion::Turns => ([x, y], angle),
            GearMotion::Joins { crank_px } => (pin(crank_px), 0.0),
            GearMotion::Drives { crank_px, reach_px, slide_y_px } => {
                let [px, py] = pin(crank_px);
                let rise = slide_y_px - py;
                let run = (reach_px * reach_px - rise * rise).max(1.0).sqrt() * reach_px.signum();
                ([px + run * 0.5, py + rise * 0.5], (rise / run).atan())
            }
        }
    }
}

/// The engine of a platform that goes to and fro. It works while it leads:
/// the one at the other end of a train is dark.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlatformEngine {
    /// The mouth of its chimney, in the pixels of the look's frame.
    pub chimney_px: [f32; 2],
    /// The lens of its headlight, which lights the way at night, in the same
    /// pixels.
    #[serde(default)]
    pub headlight_px: Option<[f32; 2]>,
    /// It leads on the way to the right.
    pub faces_right: bool,
    /// The distance (world px) between two beats: a puff and its sound.
    pub beat_px: f32,
    /// The ids of its sounds. An empty id is silent.
    #[serde(default)]
    pub beat: String,
    #[serde(default)]
    pub whistle: String,
    #[serde(default)]
    pub brake: String,
    /// The sounds of its other form (`MovingPlatformState::form`): it stands up,
    /// it folds, one step of its walk, and one grain of the jets of its flight,
    /// which is played over the last one.
    #[serde(default)]
    pub stands: String,
    #[serde(default)]
    pub folds: String,
    #[serde(default)]
    pub step: String,
    #[serde(default)]
    pub jets: String,
}

/// A platform that goes to the other end of its train through the air.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlatformFlight {
    /// How far the row has its feet over the ground, in the pixels of the look's
    /// frame: the room for its flames.
    pub hover_px: f32,
    /// How high its feet go over the rail, in world px.
    pub rise: f32,
    #[serde(default)]
    pub shoes: Option<JetShoes>,
}

/// Boot outlets in frame pixels at rest and in flight.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JetShoes {
    pub warning: String,
    pub launch: String,
    pub land: String,
    pub closed: [[f32; 2]; 2],
    pub open: [[f32; 2]; 2],
}

impl JetShoes {
    pub fn row<'a>(&'a self, cruise: &'a str, gone: f32) -> (&'a str, f32) {
        if gone < 0.2 {
            (&self.launch, 5. * gone)
        } else if gone > 0.8 {
            (&self.land, 5. * (gone - 0.8))
        } else {
            (cruise, ((gone - 0.2) * 10.).fract())
        }
    }

    pub fn outlets(&self, gone: f32) -> [[f32; 2]; 2] {
        let t = ((gone.min(1. - gone) * 5. - 0.25) / 0.75).clamp(0., 1.);
        let reach = t * t * (3. - 2. * t);
        std::array::from_fn(|foot| std::array::from_fn(|axis| {
            let start = self.closed[foot][axis];
            start + (self.open[foot][axis] - start) * reach
        }))
    }
}

impl PlatformFlight {
    /// How far up its picture is drawn (world px) when it is `gone` (0 to 1) of
    /// its way, `scale` world px for each pixel of the frame. It takes off from the ground and lands on it.
    pub fn lift(&self, gone: f32, scale: f32) -> f32 {
        // It goes slowly at each end of its way, so it must go up at once there.
        let climb = |t: f32| { let left = 1.0 - t.clamp(0.0, 1.0); 1.0 - left * left * left };
        let up = climb(gone / 0.2) * climb((1.0 - gone) / 0.2);
        up * self.rise - self.hover_px * scale
    }
}

/// A platform's thing that shakes while it travels near one speed: a wagon
/// with a worn damper. One end moves and the other is still. The picture
/// shakes; the platform does not.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlatformHum {
    /// The speed (world px/s) that shakes it most, and how far from that it
    /// is still.
    pub at_px_s: f32,
    pub within_px_s: f32,
    /// How far the loose end moves up and down, in world px.
    pub shake_px: f32,
    /// The loose end is the east one.
    pub east_end: bool,
    /// The save flag that is set when it is mended.
    #[serde(default)]
    pub mended_by: Option<String>,
}

impl PlatformHum {
    /// How hard it shakes at `speed`, from 0 to 1.
    pub fn strength(&self, speed: f32) -> f32 {
        (1.0 - (speed.abs() - self.at_px_s).abs() / self.within_px_s.max(1.0)).max(0.0)
    }
}


/// A game's platform looks, by the platform's `visual` kind.
pub type PlatformLookRows = BTreeMap<String, PlatformLook>;

/// Each look the renderer cannot place, named by its kind and field.
#[cfg(feature = "content_pack")]
fn look_problems(rows: &PlatformLookRows) -> Vec<String> {
    let mut problems = Vec::new();
    for (kind, look) in rows {
        let [width, height] = look.frame_px;
        if !(width.is_finite() && width > 0.0 && height.is_finite() && height > 0.0) {
            problems.push(format!("`{kind}.frame_px` is {:?}; each side is finite and more than 0", look.frame_px));
            continue;
        }
        let [left, right] = look.span_px;
        if !(0.0 <= left && left < right && right <= width) {
            problems.push(format!(
                "`{kind}.span_px` is {:?}; it is a part of the frame's width {width}, left to right",
                look.span_px
            ));
        }
        if !(0.0 <= look.top_px && look.top_px <= height) {
            problems.push(format!("`{kind}.top_px` is {}; it is a row of the frame's height {height}", look.top_px));
        }
        if let Some(hum) = look.hum.as_ref().filter(|hum| !(hum.at_px_s > 0.0 && hum.within_px_s > 0.0 && hum.shake_px > 0.0)) {
            problems.push(format!("`{kind}.hum` is {hum:?}; its speeds and its shake are more than 0"));
        }
        if let Some(rolls) = look.rolls_px.filter(|rolls| !(rolls.is_finite() && *rolls > 0.0)) {
            problems.push(format!("`{kind}.rolls_px` is {rolls}; it is a distance of more than 0"));
        }
        for gear in &look.running_gear {
            let sizes = [gear.size_px[0], gear.size_px[1], gear.radius_px];
            if gear.sheet.trim().is_empty() || sizes.iter().any(|size| !(size.is_finite() && *size > 0.0)) {
                problems.push(format!("`{kind}.running_gear` has {gear:?}; a part names its sheet, and its size and radius are more than 0"));
            }
        }
        if let Some(engine) = look.engine.as_ref().filter(|engine| !(engine.beat_px.is_finite() && engine.beat_px > 0.0)) {
            problems.push(format!("`{kind}.engine.beat_px` is {}; it is a distance of more than 0", engine.beat_px));
        }
        for (field, row) in [("row", Some(&look.row)), ("front_row", look.front_row.as_ref())] {
            if row.is_some_and(|row| row.trim().is_empty()) {
                problems.push(format!("`{kind}.{field}` is empty; it names a row of the sheet"));
            }
        }
    }
    problems
}

/// The platform looks schema.
#[cfg(feature = "content_pack")]
pub fn platform_looks_schema() -> ambition_content_pack::SchemaRegistration {
    ambition_content_pack::rules_schema::<PlatformLookRows>(
        PLATFORM_LOOKS_SCHEMA,
        1,
        SPRITES_CAPABILITY,
        "How a moving platform drawn as a prop sheet is laid on its platform: \
         the row it loops, the span of the frame its width covers and the row \
         its top surface is, in frame pixels.",
        look_problems,
    )
}

/// The looks the pack states, or `None` when it has no `platform_looks`
/// source.
#[cfg(feature = "content_pack")]
pub fn lowered_platform_looks(pack: &ambition_content_pack::PreparedContentPack) -> Option<&PlatformLookRows> {
    ambition_content_pack::lowered_rules::<PlatformLookRows>(pack, PLATFORM_LOOKS_SCHEMA)
}

#[cfg(all(test, feature = "content_pack"))]
mod tests {
    use super::*;

    #[test]
    fn a_row_the_loader_cannot_draw_is_named_by_its_kind_and_field() {
        let row = |scale| AuthoredPropSheet { scale, frame_sample_inset: 0, sheet: None, packed: false, backdrop: false, resident: false, sign_ink: None, integrated_control: None, over: PropOver::Nothing, repeat_width: None, sways: 0.0, chalk: None, light: None, cover: None };
        let good = PropSheetRows::from([("coconut_palm".to_string(), row(1.4))]);
        assert!(problems(&good).is_empty(), "{:?}", problems(&good));
        let bad = PropSheetRows::from([
            ("coconut_palm".to_string(), row(0.0)),
            ("props/palm".to_string(), row(1.0)),
            ("lab_vat".to_string(), AuthoredPropSheet { sheet: Some("lab/vat".into()), ..row(1.0) }),
        ]);
        let problems = problems(&bad);
        assert!(problems.iter().any(|problem| problem.starts_with("`coconut_palm.scale` is 0")), "{problems:?}");
        assert!(problems.iter().any(|problem| problem.starts_with("`props/palm` is not a sheet target")), "{problems:?}");
        assert!(problems.iter().any(|problem| problem.starts_with("`lab_vat.sheet`")), "{problems:?}");
        assert_eq!(problems.len(), 3, "{problems:?}");
    }

    #[test]
    fn a_look_the_renderer_cannot_place_is_named_by_its_kind_and_field() {
        let look = |span_px: [f32; 2], top_px: f32| PlatformLook {
            sheet: None,
            row: "idle".into(),
            frame_px: [192.0, 72.0],
            span_px,
            top_px,
            authored_faces_left: false,
            front_row: None,
            rim_px: None,
            ..Default::default()
        };
        let good = PlatformLookRows::from([("lift".to_string(), look([0.0, 192.0], 4.0))]);
        assert!(look_problems(&good).is_empty(), "{:?}", look_problems(&good));
        let bad = PlatformLookRows::from([
            ("wide".to_string(), look([0.0, 300.0], 4.0)),
            ("low".to_string(), look([0.0, 192.0], 80.0)),
        ]);
        let problems = look_problems(&bad);
        assert!(problems.iter().any(|problem| problem.starts_with("`wide.span_px`")), "{problems:?}");
        assert!(problems.iter().any(|problem| problem.starts_with("`low.top_px` is 80")), "{problems:?}");
        assert_eq!(problems.len(), 2, "{problems:?}");
    }
}

#[cfg(test)]
mod registration_tests {
    use super::*;

    #[test]
    fn a_flight_begins_and_ends_on_the_ground_and_is_level_between() {
        let flight = PlatformFlight { hover_px: 64.0, rise: 330.0, shoes: None };
        // `lift` is of the picture, whose soles are `hover_px` over the ground.
        let soles = |gone| flight.lift(gone, 1.25) + 64.0 * 1.25;
        assert_eq!((soles(0.0), soles(1.0)), (0.0, 0.0));
        assert!((soles(0.5) - 330.0).abs() < 0.01 && soles(0.03) > 80.0);
    }

#[test]
#[should_panic(expected = "has two sheets registered")]
fn a_prop_kind_has_one_sheet() {
    let source = || PropSheetSource {
        world_provider: None,
        target: "a".to_string(),
        tuning: crate::character::SheetTuning::new(1.0, 0),
        packed: false,
        resident: false, backdrop: false, sign_ink: None, integrated_control: None,
        over: PropOver::Nothing,
        repeat_width: None, sways: 0.0, chalk: None, light: None, cover: None,
    };
    let mut sheets = PropSheets::default();
    sheets.register("a", source());
    sheets.register("a", source());
}

}
