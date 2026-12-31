//! A room's spatial scenery: the flat cards of `RoomSpec::scenery`.
//!
//! Each card is one presentation entity at its fixed room-space place. The
//! card view realizes it from that place directly
//! (`card_view::spatial_scenery`), so perspective, parallax and magnification
//! come from the camera alone. The 2D view projects the same place with the
//! head-on law of the perspective camera ([`HeadOnEye`]): an approximation of
//! the perspective composition, not a second layout.
//!
//! A card has no collision and no interaction; the room's swap removes it
//! with the other room visuals.

use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{SessionSpawnScope, SpawnSessionScopedExt};
use ambition_platformer2d_world::rooms::{RoomSpec, SceneryCardSpec, SceneryPlane};
use bevy::prelude::*;

use super::parallax::scenery::HeadOnEye;
use super::per_view::{FollowsEachView, ViewCopy, ViewSights};
use super::primitives::RoomVisual;
use super::vessel_order::DrawTie;

mod plane_haze;

/// One card of a room's spatial scenery. The room-space placement is the
/// authority; `Transform` is only the 2D view's projection of it.
#[derive(Component, Clone, Debug)]
#[require(Transform, Visibility)]
pub struct SpatialSceneryCard {
    pub spec: SceneryCardSpec,
    /// The size of the card's room: render space is centred on the room.
    pub room_size: Vec2,
}

impl SpatialSceneryCard {
    /// Get the visible parts of the first frame for a static copy of the card.
    /// Each position is the centre of the trimmed part in render space.
    pub fn snapshot(
        &self,
        assets: &ambition_sprite_sheet::game_assets::GameAssets,
        layouts: &Assets<TextureAtlasLayout>,
        images: &Assets<Image>,
    ) -> Option<Vec<(Vec3, Sprite)>> {
        let asset = assets.characters.prop_asset_for_kind(&self.spec.kind)?;
        let pieces = drawn_pieces(&self.spec, asset, layouts, images, 0.0, &WHOLE_FRAME)?;
        let size = Vec2::new(self.spec.size.x, self.spec.size.y);
        let color = card_color(&self.spec);
        Some(pieces.iter().map(|piece| {
            let center = piece.on_card.center();
            let at = self.render_point(center.x, center.y);
            (at, piece.sprite(piece.on_card.size() * size, color))
        }).collect())
    }

    /// A point of the card in render space (y up, z toward the camera) at
    /// normalized card point `(u, v)`, v down.
    pub fn render_point(&self, u: f32, v: f32) -> Vec3 {
        let [x, y, z] = self.spec.point(u, v);
        ae::config::world_size_to_bevy(self.room_size, ae::Vec2::new(x, y), z)
    }

    /// Where a view shows an upright card, on the play plane of render space,
    /// and how large it shows it: the head-on law, which is that of the
    /// perspective camera too. `None` for a card at the eye or behind it.
    pub fn seen_in(&self, sight: &super::per_view::ViewSight) -> Option<(Rect, f32)> {
        let center = self.render_point(0.5, 0.5);
        let eye = HeadOnEye::new(sight.center, sight.size.y);
        let size = Vec2::new(self.spec.size.x, self.spec.size.y);
        let seen = eye.place(Rect::from_center_size(center.truncate(), size), -center.z)?;
        Some((seen, eye.scale(-center.z)?))
    }

    /// What an upright card covers of its plane, its skirt too.
    pub(super) fn plane_box(&self) -> Rect {
        let foot = 1.0 + self.spec.skirt / self.spec.size.y.max(1.0);
        Rect::from_corners(self.render_point(0.0, 0.0).truncate(), self.render_point(1.0, foot).truncate())
    }

    /// The rotation that turns a quad in the XY plane into the card's plane.
    pub fn plane_rotation(&self) -> Quat {
        match self.spec.plane {
            SceneryPlane::Xy => Quat::IDENTITY,
            // Texture up (local +Y) points away from the camera (-Z).
            SceneryPlane::Xz => Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
            // Texture right (local +X) points toward the camera (+Z).
            SceneryPlane::Zy => Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        }
    }
}

/// The point at `depth` (negative is behind the play plane) that `sight` shows
/// at the point `seen` of the play plane, in render space.
pub fn point_at_depth(sight: &super::per_view::ViewSight, seen: Vec2, depth: f32) -> Option<Vec2> {
    let scale = HeadOnEye::new(sight.center, sight.size.y).scale(-depth)?;
    Some(sight.center + (seen - sight.center) / scale)
}

/// The 2D view places a card against its view's camera, so in a split each
/// view that frames the room draws its own.
impl FollowsEachView for SpatialSceneryCard {
    type Sources = ();
    fn copies(builder: &mut bevy::ecs::entity::EntityClonerBuilder<'_, bevy::ecs::entity::OptIn>) {
        builder.allow::<(DrawTie, RoomVisual)>();
        #[cfg(feature = "portal_render")]
        builder.allow::<ambition_portal2d_presentation::PortalFixedScenery>();
    }
}

/// Whether the cards need a look at who draws them: the 2D view draws them for
/// several views, or did (a card has the key of a view that can be gone). One view draws the cards themselves, and the card
/// view needs no copy: its cameras see one room-space card.
fn scenery_is_split(plane: PlaneViewDrawn, sights: Res<ViewSights>, keyed: Query<(), (With<ambition_sim_view::PresentedForView>, With<SpatialSceneryCard>)>) -> bool {
    (plane.drawn() && sights.views().nth(1).is_some()) || !keyed.is_empty()
}

/// Spawn the cards of `spec.scenery`. Cards at one depth keep the authored
/// paint order, then the authored order, through their [`DrawTie`].
///
/// A run of still cards adjacent in that order that differ only in place
/// (the mirrored copies of a composition across a wide room) is one
/// [`SceneryBatch`]: the card view draws it once.
pub fn spawn_room_scenery(commands: &mut Commands, session_scope: SessionSpawnScope, spec: &RoomSpec,
    sheets: Option<&ambition_sprite_sheet::prop_sheets::PropSheets>,
    scenery: ambition_platformer2d_world::game_look::SceneryTint,
) {
    let mut ranked: Vec<usize> = (0..spec.scenery.len()).collect();
    ranked.sort_by_key(|&index| (spec.scenery[index].paint, index));
    let room_size = Vec2::new(spec.world.size.x, spec.world.size.y);
    let mut run: Vec<(Entity, usize)> = Vec::new();
    let close = |commands: &mut Commands, run: &mut Vec<(Entity, usize)>| {
        if let [(lead, _), rest @ ..] = run.as_slice() {
            if !rest.is_empty() {
                for (member, _) in rest {
                    commands.entity(*member).insert(SceneryBatched);
                }
                commands.entity(*lead).insert(SceneryBatch(run.iter().map(|(entity, _)| *entity).collect()));
            }
        }
        run.clear();
    };
    for (rank, index) in ranked.into_iter().enumerate() {
        let mut card = SpatialSceneryCard { spec: spec.scenery[index].clone(), room_size };
        if scenery != Default::default() && sheets.is_some_and(|sheets| sheets.takes_scenery_tint(&card.spec.kind)) {
            for (value, factor) in card.spec.tint.iter_mut().zip([scenery.0, scenery.1, scenery.2]) {
                *value *= factor;
            }
        }
        let center = card.render_point(0.5, 0.5);
        let entity = commands.spawn_session_scoped(
            session_scope,
            (
                Transform::from_translation(center),
                RoomVisual,
                DrawTie { occurrence: 0, ordinal: u32::try_from(rank).unwrap_or(u32::MAX) },
                Name::new(format!("Scenery card: {}", card.spec.id)),
                // In a split a card is kept to its view, and a portal still shows it.
                super::view_isolation::SeenByCaptures,
                card,
            ),
        ).id();
        #[cfg(feature = "portal_render")]
        commands.entity(entity).insert(ambition_portal2d_presentation::PortalFixedScenery);
        if !run.first().is_some_and(|&(_, lead)| batches_with(&spec.scenery[lead], &spec.scenery[index])) {
            close(commands, &mut run);
        }
        run.push((entity, index));
    }
    close(commands, &mut run);
}

/// The cards of a batch, its lead first: still cards that differ only in
/// place, adjacent in paint order. The lead's view draws them all.
#[derive(Component, Clone, Debug)]
pub struct SceneryBatch(pub Vec<Entity>);

/// A card its batch's lead draws.
#[derive(Component, Clone, Copy, Debug)]
pub struct SceneryBatched;

/// Whether `card` draws with `lead` in one batch: the same still frame of
/// the same sheet, in the same plane and look, at the same depth and paint.
/// A floor (`xz`) or a wall (`zy`) is one plane only at one height or one x.
fn batches_with(lead: &SceneryCardSpec, card: &SceneryCardSpec) -> bool {
    let coplanar = match lead.plane {
        SceneryPlane::Xy => true,
        SceneryPlane::Xz => lead.min.y == card.min.y,
        SceneryPlane::Zy => lead.min.x == card.min.x,
    };
    coplanar
        && !lead.animated
        && !card.animated
        && lead.kind == card.kind
        && lead.frame == card.frame
        && lead.plane == card.plane
        && lead.depth == card.depth
        && lead.paint == card.paint
        && lead.tint == card.tint
        && lead.opacity == card.opacity
        && lead.haze == card.haze
}

/// Keep the nearest background card behind the walls with window openings.
pub(super) const BACK_CARD_FRONT: f32 = -10.5;

/// How near the play plane a card must be to stand on it, in room units. Such
/// a card is scenery of the room: behind the cast and in front of the terrain.
pub(super) const PLAY_PLANE_CARD: f32 = 0.5;

/// The z band of the 2D view for a card at `depth`: behind the room's blocks
/// for a card behind the play plane, in the band of the scenery props for a
/// card on it, in front of the cast for a card in front of it. A nearer card
/// has a larger z.
pub fn plane_z(depth: f32) -> f32 {
    use ambition_platformer2d_core::config::WORLD_Z_PLAYER;
    // The farthest card stays in front of the parallax panels.
    const BEHIND: (f32, f32) = (-14.0, BACK_CARD_FRONT);
    // In front of the cast's band and behind the parallax foreground (45).
    const FRONT: (f32, f32) = (WORLD_Z_PLAYER + 8.0, WORLD_Z_PLAYER + 20.0);
    if depth.abs() < PLAY_PLANE_CARD {
        super::world::SCENERY_Z_BACK
    } else if depth < 0.0 {
        let t = (-depth / 4000.0).clamp(0.0, 1.0);
        BEHIND.1 + (BEHIND.0 - BEHIND.1) * t
    } else {
        let t = (depth / 400.0).clamp(0.0, 1.0);
        FRONT.0 + (FRONT.1 - FRONT.0) * t
    }
}

/// The 2D view's projection of each card: its room-space place seen head on
/// from the eye of the view that frames its room.
pub(super) fn place_scenery_in_plane_view(
    sights: Res<ViewSights>,
    mut cards: Query<(
        &SpatialSceneryCard,
        &mut Transform,
        &mut Visibility,
        Option<&ambition_sim_view::PresentedForView>,
        Has<ViewCopy>,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    )>,
    plane: PlaneViewDrawn,
) {
    if !plane.drawn() {
        return;
    }
    for (card, mut transform, mut visibility, key, copy, stamp) in &mut cards {
        let Some(sight) = sights.sight_for(key, stamp) else { continue };
        if copy {
            visibility.set_if_neq(Visibility::Inherited);
        }
        let eye = HeadOnEye::new(sight.center, sight.size.y);
        let center = card.render_point(0.5, 0.5);
        // Only an upright card has a head-on picture; the plane of a floor
        // or a wall is a line seen head on.
        let place = match card.spec.plane {
            SceneryPlane::Xy => eye.scale(-center.z).map(|scale| {
                Transform::from_translation((eye.center + (center.truncate() - eye.center) * scale).extend(plane_z(center.z)))
                    .with_scale(Vec3::new(scale, scale, 1.0))
            }),
            SceneryPlane::Xz | SceneryPlane::Zy => None,
        };
        let place = place.unwrap_or_else(|| Transform::from_translation(center.with_z(plane_z(center.z))).with_scale(Vec3::ZERO));
        transform.set_if_neq(place);
    }
}

/// What a view last drew of a card: its pieces, and the state they show.
/// A card is drawn again only when that state changes, so a still card
/// costs nothing per frame.
#[derive(Default)]
pub(super) struct RealizedCard {
    pub pieces: Vec<Entity>,
    pub shown: Option<CardShown>,
}

/// The state a card's drawing depends on: whether it is shown, and the
/// frame of its idle row (only an animated card's frame changes).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct CardShown {
    pub visible: bool,
    pub frame: usize,
}

impl CardShown {
    pub(super) fn now(
        card: &SceneryCardSpec,
        visible: bool,
        assets: Option<&ambition_sprite_sheet::game_assets::GameAssets>,
        elapsed: f32,
    ) -> Self {
        let frame = if visible && card.animated {
            assets
                .and_then(|assets| assets.characters.prop_asset_for_kind(&card.kind))
                .map_or(usize::MAX, |asset| {
                    let spec = &asset.spec;
                    shown_frame(card, spec, spec.slot_for_anim(ambition_sprite_sheet::character::CharacterAnim::Idle), elapsed)
                })
        } else {
            card.frame as usize
        };
        Self { visible, frame }
    }
}

/// One visible rectangle of a card as drawn now: its place on the card and
/// the texels of its page that fill it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct DrawnPiece {
    /// Normalized region of the card, y down: `min` is the top left.
    pub on_card: Rect,
    /// The page texels, y down.
    pub texels: Rect,
    /// Sample the texels mirrored left to right.
    pub flip_x: bool,
    pub image: Handle<Image>,
    pub page_size: Vec2,
}

impl DrawnPiece {
    fn sprite(&self, extent: Vec2, color: Color) -> Sprite {
        Sprite {
            image: self.image.clone(),
            rect: Some(self.texels),
            custom_size: Some(extent),
            flip_x: self.flip_x,
            color,
            ..default()
        }
    }
}

/// The frame of the idle row a card shows at presentation time `elapsed`.
fn shown_frame(card: &SceneryCardSpec, spec: &ambition_sprite_sheet::character::CharacterSheetSpec, slot: usize, elapsed: f32) -> usize {
    let count = spec.frame_count_at(slot).max(1);
    let start = card.frame as usize;
    if !card.animated || count == 1 {
        return start.min(count - 1);
    }
    let each = (spec.duration_secs_at(slot) / count as f32).max(1.0 / 60.0);
    (start + (elapsed / each).floor() as usize) % count
}

/// The `within` of [`drawn_pieces`] that leaves nothing out.
pub(super) const WHOLE_FRAME: [[f32; 4]; 1] = [[0.0, 0.0, 1.0, 1.0]];

/// The pieces of `card` drawn from `asset` now. The published frame can be
/// trimmed to its opaque pixels: a piece covers only the trimmed part of
/// the logical frame, at the trim's offset, so the art keeps the place the
/// composition gave its whole frame. `None` until the page has loaded.
///
/// `within` (normalized, of the logical frame) limits the pieces to one part
/// of the art, such as its opaque interior (`PictureShape::core`).
pub(super) fn drawn_pieces(
    card: &SceneryCardSpec,
    asset: &ambition_sprite_sheet::character::CharacterSpriteAsset,
    layouts: &Assets<TextureAtlasLayout>,
    images: &Assets<Image>,
    elapsed: f32,
    within: &[[f32; 4]],
) -> Option<Vec<DrawnPiece>> {
    use ambition_sprite_sheet::character::CharacterAnim;
    let spec = &asset.spec;
    let slot = spec.slot_for_anim(CharacterAnim::Idle);
    let frame = shown_frame(card, spec, slot, elapsed);
    let page = spec.page_of_at(slot, frame);
    let (image, layout) = match asset.pages.get(page as usize) {
        Some(page) => (&page.texture, &page.layout),
        None => (&asset.texture, &asset.layout),
    };
    let page_size = images.get(image)?.size().as_vec2();
    let cell = layouts.get(layout)?.textures.get(spec.flat_index_at(slot, frame))?.as_rect();
    let first_texel = cell.min + Vec2::splat(0.5);
    let last_texel = cell.max - Vec2::splat(0.5);
    let trim = spec.frame_trim_at(slot, frame);
    let logical = trim.logical.as_vec2().max(Vec2::ONE);
    let trimmed = Rect::from_corners(trim.offset.as_vec2() / logical, (trim.offset.as_vec2() + trim.trimmed.as_vec2()) / logical);
    let mut drawn = Vec::new();
    for (piece, &[wx0, wy0, wx1, wy1]) in card.pieces().into_iter().flat_map(|piece| within.iter().map(move |rect| (piece, rect))) {
        let [fx0, fy0, fx1, fy1] = piece.on_frame;
        let (x0, y0) = (fx0.max(trimmed.min.x).max(wx0), fy0.max(trimmed.min.y).max(wy0));
        let (x1, y1) = (fx1.min(trimmed.max.x).min(wx1), fy1.min(trimmed.max.y).min(wy1));
        // Tested before `Rect::new`, which orders its corners: an empty
        // intersection would come out as a swapped, nonempty rectangle.
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let shown = Rect::new(x0, y0, x1, y1);
        // The card region of the shown part: linear in the frame region, and
        // mirrored with the card.
        let [cx0, cy0, cx1, cy1] = piece.on_card;
        let along = |value: f32, start: f32, end: f32| (value - start) / (end - start).max(f32::EPSILON);
        let (u0, u1) = (along(shown.min.x, fx0, fx1), along(shown.max.x, fx0, fx1));
        let (v0, v1) = (along(shown.min.y, fy0, fy1), along(shown.max.y, fy0, fy1));
        let (left, right) = if card.flip_x {
            (cx1 - u1 * (cx1 - cx0), cx1 - u0 * (cx1 - cx0))
        } else {
            (cx0 + u0 * (cx1 - cx0), cx0 + u1 * (cx1 - cx0))
        };
        let on_card = Rect::new(left, cy0 + v0 * (cy1 - cy0), right, cy0 + v1 * (cy1 - cy0));
        let texel = |point: Vec2| cell.min + (point - trimmed.min) / trimmed.size().max(Vec2::splat(f32::EPSILON)) * cell.size();
        // Sample inside the frame so the filter cannot blend in atlas padding.
        // One map for the whole frame: the parts of a card then meet, and its
        // interior shows each texel at the place where the card has it.
        let inside = |point: Vec2| {
            first_texel + (point - trimmed.min) / trimmed.size().max(Vec2::splat(f32::EPSILON)) * (last_texel - first_texel)
        };
        let texels = Rect::from_corners(inside(shown.min), inside(shown.max));
        drawn.push(DrawnPiece { on_card, texels, flip_x: card.flip_x, image: image.clone(), page_size });
        // The skirt: from the art's last solid row (`foot`), under a piece
        // at the card's foot, that row stretched down past the card's box.
        let foot = card.foot;
        // A tile at the card's foot (the frame's foot at the card's), whose
        // shown art holds the foot row.
        let at_foot = cy1 >= 1.0 - 1e-4 && fy1 >= 1.0 - 1e-4 && shown.min.y <= foot && foot <= shown.max.y;
        if card.skirt > 0.0 && card.plane == SceneryPlane::Xy && at_foot {
            let from = cy0 + along(foot, fy0, fy1) * (cy1 - cy0);
            let row = cell.min.y + solid_row(texel(Vec2::new(shown.min.x, foot)).y - cell.min.y);
            drawn.push(DrawnPiece {
                on_card: Rect::new(on_card.min.x, from, on_card.max.x, 1.0 + card.skirt / card.size.y.max(1.0)),
                // The foot row's centre (`foot` names it): a full texel would
                // let linear filtering fade the skirt into what is below it.
                texels: Rect::new(
                    texels.min.x, (row - 0.01).clamp(first_texel.y, last_texel.y),
                    texels.max.x, (row + 0.01).clamp(first_texel.y, last_texel.y),
                ),
                flip_x: card.flip_x,
                image: image.clone(),
                page_size,
            });
        }
    }
    Some(drawn)
}

/// The centre of the last page row that is wholly art, for a foot at `row`
/// (texels from the frame's top). `foot` names the centre of a source row, so
/// at full size it is a row's centre. In a smaller copy of the art the row
/// there can also hold the clear row below the foot, which would let what is
/// behind show through the skirt: the row above it is wholly art.
fn solid_row(row: f32) -> f32 {
    let center = row.floor() + 0.5;
    if (row - center).abs() < 0.05 { center } else { center - 1.0 }
}

/// The colour a card multiplies its art by: its tint and opacity.
pub(super) fn card_color(card: &SceneryCardSpec) -> Color {
    let [r, g, b] = card.tint;
    Color::srgba(r, g, b, card.opacity)
}

/// One piece of a card in the 2D view: a child of the card, a sprite or, for
/// a card with haze, a quad (`plane_haze`).
#[derive(Component)]
pub struct SceneryPlanePiece;

/// Draw each upright card's pieces as children of the card, placed in
/// the card's own units, so the card's 2D projection scales them.
#[allow(clippy::too_many_arguments)]
pub(super) fn realize_plane_scenery(
    mut commands: Commands,
    cards: Query<(Entity, Ref<SpatialSceneryCard>, &DrawTie)>,
    assets: Option<Res<ambition_sprite_sheet::game_assets::GameAssets>>,
    images: Option<Res<Assets<Image>>>,
    layouts: Option<Res<Assets<TextureAtlasLayout>>>,
    time: Option<Res<Time>>,
    plane: PlaneViewDrawn,
    mut haze: plane_haze::PlaneHaze,
    mut drawn_now: Query<
        (Option<&mut Sprite>, Option<&plane_haze::HazedDraw>, &mut Transform, &mut Visibility),
        (With<SceneryPlanePiece>, Without<SpatialSceneryCard>),
    >,
    mut by_card: Local<bevy::platform::collections::HashMap<Entity, RealizedCard>>,
) {
    // A host without a renderer (a headless test app) draws no card.
    let (Some(images), Some(layouts)) = (images, layouts) else { return };
    if !plane.drawn() {
        // The card view replaces the 2D view: its pieces would be drawn by
        // no camera and kept up to date for nothing.
        for (_, realized) in by_card.drain() {
            for piece in realized.pieces {
                commands.entity(piece).try_despawn();
            }
        }
        return;
    }
    by_card.retain(|card, _| cards.contains(*card));
    let elapsed = time.map_or(0.0, |time| time.elapsed_secs());
    // A reloaded sheet can move every frame of its pages.
    let reloaded = assets.as_ref().is_some_and(|assets| assets.is_changed());
    for (entity, card, tie) in &cards {
        let realized = by_card.entry(entity).or_default();
        let shown = CardShown::now(&card.spec, card.spec.plane == SceneryPlane::Xy, assets.as_deref(), elapsed);
        if realized.shown == Some(shown) && !card.is_changed() && !reloaded {
            continue;
        }
        let drawn = shown.visible.then(|| {
            let asset = assets.as_deref()?.characters.prop_asset_for_kind(&card.spec.kind)?;
            drawn_pieces(&card.spec, asset, &layouts, &images, elapsed, &WHOLE_FRAME)
        }).flatten();
        // Until its page loads, a card is drawn again each frame.
        realized.shown = (drawn.is_some() || !shown.visible).then_some(shown);
        let drawn = drawn.unwrap_or_default();
        let color = card_color(&card.spec);
        let size = card.spec.size;
        let pieces = &mut realized.pieces;
        for (index, piece) in drawn.iter().enumerate() {
            let center = piece.on_card.center();
            let extent = piece.on_card.size() * Vec2::new(size.x, size.y);
            let mut local = Transform::from_xyz((center.x - 0.5) * size.x, (0.5 - center.y) * size.y, 0.0);
            let look = haze.look(&card.spec, piece);
            if look.is_some() {
                local.scale = extent.extend(1.0);
            }
            let sprite = piece.sprite(extent, color);
            if let Some(child) = pieces.get(index).copied() {
                if let Ok((old, hazed, mut transform, mut shown)) = drawn_now.get_mut(child) {
                    let same_kind = match (&look, old, hazed) {
                        (Some(look), None, Some(hazed)) => {
                            haze.redraw(hazed, look.clone());
                            true
                        }
                        (None, Some(mut old), None) => {
                            if old.image != sprite.image || old.rect != sprite.rect || old.custom_size != sprite.custom_size
                                || old.flip_x != sprite.flip_x || old.color != sprite.color
                            {
                                *old = sprite.clone();
                            }
                            true
                        }
                        // The card gained or lost its haze.
                        _ => false,
                    };
                    if same_kind {
                        transform.set_if_neq(local);
                        shown.set_if_neq(Visibility::Inherited);
                        continue;
                    }
                }
                commands.entity(child).try_despawn();
            }
            let child = commands.spawn((
                SceneryPlanePiece, local, Visibility::Inherited, *tie, ChildOf(entity),
                Name::new("Scenery card piece (2D)"),
            )).id();
            match look.and_then(|look| haze.draw(look)) {
                Some(draw) => commands.entity(child).insert(draw),
                None => commands.entity(child).insert(sprite),
            };
            if index < pieces.len() {
                pieces[index] = child;
            } else {
                pieces.push(child);
            }
        }
        for child in pieces.iter().skip(drawn.len()) {
            if let Ok((.., mut shown)) = drawn_now.get_mut(*child) {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

/// Whether the 2D view draws the room: not when the card view replaces it,
/// unless the developer tools ask for the 2D placeholders.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct PlaneViewDrawn<'w> {
    #[cfg(feature = "card_view")]
    cards: Option<Res<'w, super::card_view::CardViewSettings>>,
    #[cfg(feature = "card_view")]
    tools: Option<Res<'w, ambition_dev_tools::dev_tools::DeveloperTools>>,
    #[cfg(not(feature = "card_view"))]
    _unused: std::marker::PhantomData<&'w ()>,
}

impl PlaneViewDrawn<'_> {
    pub(super) fn drawn(&self) -> bool {
        #[cfg(feature = "card_view")]
        return self.cards.as_ref().is_none_or(|cards| !cards.mode.replaces_plane())
            || self.tools.as_ref().is_some_and(|tools| tools.debug_art_mode == ambition_dev_tools::dev_tools::DebugArtMode::Placeholder);
        #[cfg(not(feature = "card_view"))]
        true
    }
}

/// Place and draw the cards in the 2D view, with the parallax panels.
pub fn install_plane_view(app: &mut App) {
    plane_haze::install(app);
    super::per_view::install_view_sights(app);
    app.add_systems(
        Update,
        super::per_view::mirror_for_each_view::<SpatialSceneryCard>
            .run_if(scenery_is_split)
            .in_set(super::per_view::ViewCopySet),
    );
    app.add_systems(
        Update,
        (place_scenery_in_plane_view, realize_plane_scenery)
            .chain()
            .in_set(super::parallax::ParallaxLayerPlacementSet)
            .after(super::per_view::ViewCopySet),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In a split, each view places its own card by its own camera. Unkeyed
    /// cards stayed where one view had last put them.
    #[test]
    fn each_view_of_a_split_places_its_own_scenery() {
        use bevy::ecs::system::RunSystemOnce;
        let mut fixture = super::super::per_view::testing::Views::new(&[(0.0, None), (400.0, None)], Vec2::new(800.0, 400.0));
        let spec = SceneryCardSpec {
            id: "c".into(), kind: "k".into(), plane: SceneryPlane::Xy, min: ae::Vec2::new(450.0, 200.0),
            size: ae::Vec2::new(300.0, 200.0), depth: -400.0, flip_x: false, paint: 0, tint: [1.0; 3], opacity: 1.0,
            haze: [0.0; 4], repeat: [1, 1], clip: None, skirt: 0.0, foot: 1.0,
            frame: 0, animated: false,
        };
        fixture.world.spawn((SpatialSceneryCard { spec, room_size: Vec2::new(1200.0, 600.0) }, DrawTie { occurrence: 0, ordinal: 0 }));
        fixture.mirror::<SpatialSceneryCard>();
        fixture.world.run_system_once(place_scenery_in_plane_view).expect("the placement reads only the fixture");
        let views = fixture.views.clone();
        let mut cards = fixture.world.query::<(&ambition_sim_view::PresentedForView, &Transform, &Visibility, &SpatialSceneryCard)>();
        let mut placed: Vec<_> = cards.iter(&fixture.world).map(|(key, at, shown, _)| (key.0, *at, *shown)).collect();
        placed.sort_by_key(|(view, ..)| views.iter().position(|known| known == view));
        assert_eq!(placed.len(), 2, "one card for each view");
        for (_, at, shown) in &placed {
            assert_eq!(*shown, Visibility::Inherited);
            assert!(at.scale.x < 1.0 && at.translation.z == plane_z(-400.0), "a far card is small and in the far band: {at:?}");
        }
        assert!(placed[1].1.translation.x > placed[0].1.translation.x, "the card follows each camera: {placed:?}");
    }

    /// A skirt samples only the landform: rows 0 to 390 of the source are
    /// solid, and row 391 is clear.
    #[test]
    fn a_skirt_samples_no_row_below_the_foot_in_a_smaller_copy() {
        let foot = 390.5;
        assert_eq!(solid_row(foot), 390.5, "full size: the foot row itself");
        for scale in [0.5, 0.25] {
            let bottom_of_the_sampled_row = (solid_row(foot * scale) + 0.5) / scale;
            assert!(bottom_of_the_sampled_row <= 391.0, "at {scale} the row reaches {bottom_of_the_sampled_row}");
        }
    }
}
