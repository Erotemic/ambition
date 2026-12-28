//! Realize a room's spatial scenery cards in the card view.
//!
//! Each visible piece of a card is one quad at the card's fixed room-space
//! place. Nothing here reads the 2D view's transform of the card, a camera,
//! or a parallax factor: the perspective camera alone makes the card's
//! apparent size and parallax, and a pan, zoom or orbit cannot move it.

use bevy::platform::collections::HashMap;

use bevy::camera::visibility::RenderLayers;
use bevy::mesh::MeshTag;
use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::camera_layers::CARD_VIEW_LAYER;
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_sprite_sheet::game_assets::GameAssets;
use ambition_sprite_sheet::prop_sheets::PropSheets;
use ambition_sprite_sheet::SpriteContent;

use super::scenery_material::{SceneryCardMaterial, SceneryCardMaterials, SceneryCoreMaterial};
use super::{bending_mesh_for_quads, mesh_for_quads, CardMeshes, CardPaintDepth, CardScope, TextureQuad};
use crate::rendering::per_view::ViewCopy;
use crate::rendering::rain::{RoomSkies, RoomSky};
use ambition_platformer2d_world::rooms::SceneryPlane;
use crate::rendering::vessel_order::DrawTie;
use crate::rendering::spatial_scenery::{drawn_pieces, CardShown, DrawnPiece, RealizedCard, SceneryBatch, SceneryBatched, SpatialSceneryCard, PLAY_PLANE_CARD, WHOLE_FRAME};

/// How far behind the play plane a card must stand for its opaque interior
/// to write depth: behind every band the card view paints out of physical
/// order (the bodies, the terrain, a vessel's far layer, the backdrop props),
/// so it hides only what physically stands behind it.
pub(super) const CORE_BEHIND: f32 = super::BACKDROP_DEPTH - 5.0;

/// How far an opaque interior stands from its card. In the plane of the card
/// its depth would fight, pixel by pixel, the card and every coplanar card
/// (the paint order of one depth is the authored order, not depth).
const CORE_GAP: f32 = 0.1;

/// Two copies of a picture side by side can overlap by this much.
const SEAM: f32 = 0.05;

/// Whether the opaque interior of `card` can stand in front of it: then the
/// GPU does not shade the card there a second time. It would also hide a card
/// that is painted over `card` near its plane. For such a card, the interior
/// stands behind, and hides only what is behind the card.
fn core_leads<'a>(
    (card, tie): (&SpatialSceneryCard, &DrawTie),
    others: impl IntoIterator<Item = (&'a SpatialSceneryCard, &'a DrawTie)>,
) -> bool {
    let plane = card.render_point(0.5, 0.5).z;
    let shape = card.plane_box().inflate(-SEAM);
    others.into_iter().all(|(other, other_tie)| {
        let z = other.render_point(0.5, 0.5).z;
        let over = z > plane || (z == plane && other_tie > tie);
        let near = z - plane <= 2.0 * CORE_GAP;
        !(over && near) || other.spec.plane != SceneryPlane::Xy || shape.intersect(other.plane_box()).is_empty()
    })
}

/// One drawn piece of a [`SpatialSceneryCard`].
#[derive(Component)]
pub(super) struct SceneryCardQuad;

/// The opaque interior of a card or batch, drawn in the opaque pass.
#[derive(Component)]
pub(super) struct SceneryCoreQuad;

/// The tag of a draw that the wind bends: how strong it is, and its side.
/// `scenery_card.wgsl` reads it. Time moves the plants in the shader, so a
/// draw is written again only when the wind changes.
fn wind_tag(sky: Option<&RoomSky>) -> MeshTag {
    let (strength, side) = crate::rendering::wind::wind_of(sky);
    // In steps, so that a rising wind is not a change in each frame.
    let steps = (strength.clamp(0.0, 1.0) * 32.0).round() as u32;
    MeshTag(steps | if side < 0.0 { 64 } else { 0 })
}

/// Blow on the plants of each room as its weather does.
pub(super) fn blow_the_scenery(
    skies: Option<Res<RoomSkies>>,
    cards: Query<&InRoomInstance, With<SpatialSceneryCard>>,
    mut quads: Query<(&CardScope, &mut MeshTag), Or<(With<SceneryCardQuad>, With<SceneryCoreQuad>)>>,
) {
    for (scope, mut tag) in &mut quads {
        let CardScope::Source(card) = scope else { continue };
        let sky = cards.get(*card).ok().and_then(|room| skies.as_ref()?.open.get(&room.0));
        tag.set_if_neq(wind_tag(sky));
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn realize_spatial_scenery(
    mut commands: Commands,
    cards: Query<(Entity, Ref<SpatialSceneryCard>, Ref<InheritedVisibility>, Option<&SceneryBatch>, Has<SceneryBatched>, &DrawTie), Without<ViewCopy>>,
    (assets, prop_sheets, content): (Option<Res<GameAssets>>, Option<Res<PropSheets>>, Option<Res<SpriteContent>>),
    images: Res<Assets<Image>>,
    layouts: Res<Assets<TextureAtlasLayout>>,
    (time, quality): (Option<Res<Time>>, Option<Res<crate::quality::ResolvedVisualQuality>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SceneryCardMaterial>>,
    mut core_materials: ResMut<Assets<SceneryCoreMaterial>>,
    mut looks: ResMut<SceneryCardMaterials>,
    mut cache: ResMut<CardMeshes>,
    mut quads: Query<
        (&mut Mesh3d, &mut MeshMaterial3d<SceneryCardMaterial>, &mut Transform, &mut GlobalTransform,
            &mut CardPaintDepth, &mut Visibility),
        (With<SceneryCardQuad>, Without<SceneryCoreQuad>),
    >,
    mut core_quads: Query<
        (&mut Mesh3d, &mut MeshMaterial3d<SceneryCoreMaterial>, &mut Transform, &mut GlobalTransform, &mut Visibility),
        (With<SceneryCoreQuad>, Without<SceneryCardQuad>),
    >,
    mut by_card: Local<HashMap<Entity, RealizedCard>>,
    mut merged: Local<HashMap<Entity, Handle<Mesh>>>,
    mut cores: Local<HashMap<Entity, (Entity, Option<Handle<Mesh>>)>>,
) {
    by_card.retain(|card, realized| {
        let kept = cards.contains(*card);
        if !kept {
            for piece in realized.pieces.drain(..) {
                commands.entity(piece).try_despawn();
            }
        } else if realized.pieces.iter().any(|piece| !quads.contains(*piece)) {
            // The 2D view took the quads away (`retire_card_outputs`).
            realized.shown = None;
        }
        kept
    });
    merged.retain(|card, _| by_card.contains_key(card));
    cores.retain(|card, (quad, _)| {
        let kept = by_card.contains_key(card);
        if !kept {
            commands.entity(*quad).try_despawn();
        }
        kept
    });
    let elapsed = time.map_or(0.0, |time| time.elapsed_secs());
    looks.next_frame();
    // A reloaded sheet can move every frame of its pages; a new quality
    // budget can draw more or fewer of the cards.
    let reloaded = assets.as_ref().is_some_and(|assets| assets.is_changed())
        || content.as_ref().is_some_and(|content| content.is_changed())
        || quality.as_ref().is_some_and(|quality| quality.is_changed());
    let content = content.as_deref().map(ambition_sprite_sheet::baked_sheet_rons::current);
    let shape_of = |card: &SpatialSceneryCard| content.as_ref()?.scenery_shapes().get(&card.spec.kind, card.spec.frame);
    let deepest = quality.as_ref().and_then(|quality| quality.budget.parallax.scenery_depth);
    let placed = std::cell::OnceCell::new();
    for (entity, card, visibility, batch, batched, _) in &cards {
        if batched {
            // Its batch's lead draws it.
            continue;
        }
        let realized = by_card.entry(entity).or_default();
        // The quality budget's depth: a weak device leaves the deepest cards
        // to the sky.
        let within_budget = deepest.is_none_or(|deepest| card.spec.depth >= -deepest);
        let shown = CardShown::now(&card.spec, visibility.get() && within_budget, assets.as_deref(), elapsed);
        // A still card keeps its quads: nothing below changes until the
        // card (or a card of its batch), its visibility, its frame or its
        // sheet does.
        let changed = || {
            card.is_changed()
                || batch.is_some_and(|batch| batch.0.iter().any(|member| cards.get(*member).is_ok_and(|(_, card, ..)| card.is_changed())))
        };
        if realized.shown == Some(shown) && !reloaded && !changed() {
            continue;
        }
        let members: Vec<&SpatialSceneryCard> = match batch {
            Some(batch) => batch.0.iter().filter_map(|member| cards.get(*member).ok().map(|(_, card, ..)| card.into_inner())).collect(),
            None => vec![&*card],
        };
        let drawn: Option<Vec<(&SpatialSceneryCard, DrawnPiece)>> = shown.visible.then(|| {
            let assets = assets.as_deref()?;
            let mut drawn = Vec::new();
            for member in &members {
                let asset = assets.characters.prop_asset_for_kind(&member.spec.kind)?;
                // Only the parts of the frame with art: the clear part of a
                // large card is never rasterized. A shape is of one frame, so
                // a looping card draws whole.
                let cover = shape_of(member).filter(|_| !member.spec.animated).map_or(&WHOLE_FRAME[..], |shape| &shape.cover);
                drawn.extend(drawn_pieces(&member.spec, asset, &layouts, &images, elapsed, cover)?.into_iter().map(|piece| (*member, piece)));
            }
            Some(drawn)
        }).flatten();
        if !shown.visible {
            // A card out of sight keeps no quads: in a wide room most of the
            // cards are far from every view (`far_art`).
            for piece in realized.pieces.drain(..) {
                commands.entity(piece).try_despawn();
            }
            if let Some((core, _)) = cores.remove(&entity) {
                commands.entity(core).try_despawn();
            }
            merged.remove(&entity);
            realized.shown = Some(shown);
            continue;
        }
        // Until its page loads, a card is drawn again each frame.
        realized.shown = (drawn.is_some() || !shown.visible).then_some(shown);
        let drawn = drawn.unwrap_or_default();
        let [r, g, b] = card.spec.tint;
        let tint = LinearRgba::from(Color::srgb(r, g, b)).to_vec4().with_w(card.spec.opacity);
        let [hr, hg, hb, amount] = card.spec.haze;
        let haze = Vec4::new(hr, hg, hb, amount);
        let rotation = card.plane_rotation();
        let sways = prop_sheets.as_ref().map_or(0.0, |sheets| sheets.sways(&card.spec.kind));
        let draws = card_draws(&drawn, rotation, sways, merged.get(&entity), &mut cache, &mut meshes);
        if !draws.is_empty() && (drawn.len() > 1 || sways > 0.0) {
            merged.insert(entity, draws[0].1.clone());
        }
        let pieces = &mut realized.pieces;
        let count = draws.len();
        for (index, (place, mesh, image)) in draws.into_iter().enumerate() {
            let material = looks.get(&image, tint, haze, &mut materials);
            // The physical depth alone orders cards that stand apart; the
            // source's `DrawTie` keeps the authored order of coplanar ones.
            // A card on the play plane is the room's scenery there: behind
            // the cast and in front of the terrain, as a scenery prop is.
            let center = place.translation;
            let paint = CardPaintDepth(if center.z.abs() < PLAY_PLANE_CARD { super::SCENERY_DEPTH } else { center.z });
            match pieces.get(index).and_then(|quad| quads.get_mut(*quad).ok()) {
                Some((mut old_mesh, mut old_material, mut transform, mut global, mut old_paint, mut shown)) => {
                    if old_mesh.0 != mesh {
                        old_mesh.0 = mesh;
                    }
                    if old_material.0 != material {
                        old_material.0 = material;
                    }
                    transform.set_if_neq(place);
                    global.set_if_neq(GlobalTransform::from(place));
                    old_paint.set_if_neq(paint);
                    shown.set_if_neq(Visibility::Inherited);
                }
                None => {
                    let quad = commands.spawn((
                        SceneryCardQuad,
                        CardScope::Source(entity),
                        (Mesh3d(mesh), wind_tag(None)),
                        MeshMaterial3d(material),
                        place,
                        GlobalTransform::from(place),
                        paint,
                        Visibility::Inherited,
                        InheritedVisibility::VISIBLE,
                        RenderLayers::layer(CARD_VIEW_LAYER),
                        Name::new("Scenery card piece"),
                    )).id();
                    if index < pieces.len() {
                        pieces[index] = quad;
                    } else {
                        pieces.push(quad);
                    }
                }
            }
        }
        // The opaque interior: drawn first, it hides what is behind it
        // before that is shaded.
        let core_drawn: Vec<(&SpatialSceneryCard, DrawnPiece)> = if shown.visible && card.spec.opacity >= 1.0 && card.spec.depth < CORE_BEHIND && card.spec.plane == SceneryPlane::Xy {
            let (layouts, images) = (&*layouts, &*images);
            assets.as_deref().map(|assets| {
                members.iter().flat_map(|member| {
                    let pieces = shape_of(member).filter(|shape| !shape.core.is_empty()).and_then(|shape| {
                        let asset = assets.characters.prop_asset_for_kind(&member.spec.kind)?;
                        drawn_pieces(&member.spec, asset, layouts, images, elapsed, &shape.core)
                    });
                    pieces.into_iter().flatten().map(|piece| (*member, piece))
                }).collect()
            }).unwrap_or_default()
        } else {
            Vec::new()
        };
        let (core_quad, core_mesh) = cores.get(&entity).cloned().map_or((None, None), |(quad, mesh)| (Some(quad), mesh));
        match card_draws(&core_drawn, rotation, sways, core_mesh.as_ref(), &mut cache, &mut meshes).into_iter().next() {
            Some((mut place, mesh, image)) => {
                // The wind bends the interior and the card at other corners.
                let leads = sways <= 0.0 && {
                    let placed = placed.get_or_init(|| {
                        cards.iter().map(|(entity, card, .., tie)| (entity, card.into_inner(), tie)).collect::<Vec<_>>()
                    });
                    let drawn_here = |member: Entity| batch.map_or(member == entity, |batch| batch.0.contains(&member));
                    placed.iter().filter(|(member, ..)| drawn_here(*member)).all(|(member, card, tie)| {
                        core_leads((*card, *tie), placed.iter().filter(|other| other.0 != *member).map(|(_, card, tie)| (*card, *tie)))
                    })
                };
                place.translation.z += if leads { CORE_GAP } else { -CORE_GAP };
                let material = looks.core(&image, tint, haze, &mut core_materials);
                let merged_mesh = (core_drawn.len() > 1 || sways > 0.0).then(|| mesh.clone());
                match core_quad.and_then(|quad| core_quads.get_mut(quad).ok()) {
                    Some((mut old_mesh, mut old_material, mut transform, mut global, mut shown)) => {
                        if old_mesh.0 != mesh {
                            old_mesh.0 = mesh;
                        }
                        if old_material.0 != material {
                            old_material.0 = material;
                        }
                        transform.set_if_neq(place);
                        global.set_if_neq(GlobalTransform::from(place));
                        shown.set_if_neq(Visibility::Inherited);
                        cores.insert(entity, (core_quad.unwrap_or(Entity::PLACEHOLDER), merged_mesh));
                    }
                    None => {
                        let quad = commands.spawn((
                            SceneryCoreQuad,
                            CardScope::Source(entity),
                            (Mesh3d(mesh), wind_tag(None)),
                            MeshMaterial3d(material),
                            place,
                            GlobalTransform::from(place),
                            CardPaintDepth(place.translation.z),
                            Visibility::Inherited,
                            InheritedVisibility::VISIBLE,
                            RenderLayers::layer(CARD_VIEW_LAYER),
                            Name::new("Scenery card core"),
                        )).id();
                        cores.insert(entity, (quad, merged_mesh));
                    }
                }
            }
            None => {
                if let Some((.., mut shown)) = core_quad.and_then(|quad| core_quads.get_mut(quad).ok()) {
                    shown.set_if_neq(Visibility::Hidden);
                }
            }
        }
        for quad in pieces.iter().skip(count) {
            if let Ok((.., mut shown)) = quads.get_mut(*quad) {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

/// The quads that draw a card's pieces, or a batch's: `(place, mesh, page)`.
///
/// One piece is one shared unit quad, placed and scaled. The pieces of a
/// repeated or clipped card, or of a batch, share a page, a depth and a look,
/// so they are one mesh in the frame of the first card, drawn once: a tiled
/// wall of forty courses is one draw, not forty. `merged` is the mesh of a
/// former drawing, rewritten in place when the drawing changes.
///
/// A picture that the wind bends (`sways` over 0) has a mesh of its own: each
/// corner has its height over the foot of its card.
fn card_draws(
    drawn: &[(&SpatialSceneryCard, DrawnPiece)],
    rotation: Quat,
    sways: f32,
    merged: Option<&Handle<Mesh>>,
    cache: &mut CardMeshes,
    meshes: &mut Assets<Mesh>,
) -> Vec<(Transform, Handle<Mesh>, Handle<Image>)> {
    // A piece's centre and size in render units.
    let measure = |card: &SpatialSceneryCard, piece: &DrawnPiece| {
        let r = piece.on_card;
        let along = |a: Vec2, b: Vec2| card.render_point(a.x, a.y).distance(card.render_point(b.x, b.y));
        let size = Vec2::new(along(Vec2::new(r.min.x, 0.0), Vec2::new(r.max.x, 0.0)), along(Vec2::new(0.0, r.min.y), Vec2::new(0.0, r.max.y)));
        (card.render_point(r.center().x, r.center().y), size)
    };
    let quad = |piece: &DrawnPiece, size: Vec2| TextureQuad {
        rect: piece.texels, page: piece.page_size, size, anchor: Vec2::ZERO, flip: [piece.flip_x, false],
    };
    match drawn {
        [] => Vec::new(),
        [(card, piece)] if sways <= 0.0 => {
            let (center, size) = measure(card, piece);
            let place = Transform { translation: center, rotation, scale: size.extend(1.0) };
            vec![(place, cache.quad(quad(piece, Vec2::ONE), meshes), piece.image.clone())]
        }
        [(first, piece), ..] => {
            let place = Transform { translation: first.render_point(0.5, 0.5), rotation, scale: Vec3::ONE };
            // Every piece lies in the plane of the first: one depth, one plane.
            let local = place.compute_affine().inverse();
            let placed = drawn.iter().map(|(card, piece)| {
                let (center, size) = measure(card, piece);
                (quad(piece, size), local.transform_point3(center).truncate())
            });
            let mesh = if sways > 0.0 {
                let lean = |card: &SpatialSceneryCard, v: f32| (card.spec.foot - v).max(0.0) * card.spec.size.y * sways;
                let leans = drawn.iter().map(|(card, piece)| [lean(card, piece.on_card.max.y), lean(card, piece.on_card.min.y)]);
                bending_mesh_for_quads(placed.zip(leans).map(|((quad, offset), lean)| (quad, offset, lean)))
            } else {
                mesh_for_quads(placed)
            };
            let handle = match merged.filter(|handle| meshes.contains(*handle)) {
                Some(handle) => {
                    if let Some(mut old) = meshes.get_mut(handle) {
                        *old = mesh;
                    }
                    handle.clone()
                }
                None => meshes.add(mesh),
            };
            vec![(place, handle, piece.image.clone())]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_world::rooms::SceneryCardSpec;
    use bevy::mesh::VertexAttributeValues::Float32x3;

    fn card(x: f32, y: f32, plane: SceneryPlane, repeat: [u32; 2]) -> SpatialSceneryCard {
        SpatialSceneryCard {
            spec: SceneryCardSpec {
                id: "c".into(), kind: "k".into(), plane,
                min: ambition_platformer2d_core::Vec2::new(x, y),
                size: ambition_platformer2d_core::Vec2::new(300.0, 100.0), depth: -250.0, flip_x: false, paint: 0,
                tint: [1.0; 3], opacity: 1.0, haze: [0.0; 4], repeat, clip: None, skirt: 0.0, foot: 1.0, frame: 0, animated: false,
            },
            room_size: Vec2::new(1200.0, 600.0),
        }
    }

    fn pieces(card: &SpatialSceneryCard) -> Vec<DrawnPiece> {
        card.spec.pieces().into_iter().map(|piece| {
            let [x0, y0, x1, y1] = piece.on_card;
            DrawnPiece {
                on_card: Rect::new(x0, y0, x1, y1),
                texels: Rect::new(0.0, 0.0, 16.0, 16.0),
                flip_x: false,
                image: Handle::default(),
                page_size: Vec2::splat(16.0),
            }
        }).collect()
    }

    /// Grass bends from its foot: its bottom stays, its top leans by the part
    /// of its height that its sheet states, and the ground under it is still.
    #[test]
    fn a_plant_leans_from_its_foot() {
        use bevy::mesh::VertexAttributeValues::Float32x2;
        let grass = card(0.0, 0.0, SceneryPlane::Xy, [1, 1]);
        let mut drawn: Vec<(&SpatialSceneryCard, DrawnPiece)> = pieces(&grass).into_iter().map(|piece| (&grass, piece)).collect();
        // The ground that a card continues under its foot.
        let mut skirt = drawn[0].1.clone();
        skirt.on_card = Rect::new(0.0, 1.0, 1.0, 3.0);
        drawn.push((&grass, skirt));
        let mut meshes = Assets::<Mesh>::default();
        let draws = card_draws(&drawn, grass.plane_rotation(), 0.06, None, &mut CardMeshes::default(), &mut meshes);
        let Some(Float32x2(leans)) = meshes.get(&draws[0].1).unwrap().attribute(Mesh::ATTRIBUTE_UV_1) else { panic!("no lean") };
        let leans: Vec<f32> = leans.iter().map(|lean| lean[0]).collect();
        assert_eq!(leans, [0.0, 0.0, 6.0, 6.0, 0.0, 0.0, 0.0, 0.0]);
        let still = card_draws(&drawn, grass.plane_rotation(), 0.0, None, &mut CardMeshes::default(), &mut meshes);
        assert!(meshes.get(&still[0].1).unwrap().attribute(Mesh::ATTRIBUTE_UV_1).is_none());
    }

    /// An interior in front of its card would hide a card painted over it.
    #[test]
    fn an_interior_leads_unless_a_card_is_painted_over_it_in_its_plane() {
        let tie = |ordinal| DrawTie { occurrence: 0, ordinal };
        let at = |x: f32, depth: f32| {
            let mut card = card(x, 0.0, SceneryPlane::Xy, [1, 1]);
            card.spec.depth = depth;
            card
        };
        let own = at(0.0, -250.0);
        let leads = |x, depth, ordinal| core_leads((&own, &tie(1)), [(&at(x, depth), &tie(ordinal))]);
        assert!(!leads(100.0, -250.0, 2), "painted over it in its plane");
        assert!(!leads(100.0, -249.9, 0), "a little nearer");
        assert!(leads(100.0, -250.0, 0), "painted before it");
        assert!(leads(100.0, -240.0, 2), "in front of the interior too");
        assert!(leads(300.0, -250.0, 2), "beside it");
    }

    /// One merged draw of a repeated card and of a batch (coplanar cards)
    /// puts every corner of every piece where the card's own room-space place
    /// puts it.
    #[test]
    fn a_merged_draw_keeps_every_piece_in_place() {
        for plane in [SceneryPlane::Xy, SceneryPlane::Xz, SceneryPlane::Zy] {
            // Apart within the plane: along x for a picture or a floor, along
            // y for a wall.
            let (a, b) = match plane {
                SceneryPlane::Zy => (card(-100.0, 40.0, plane, [3, 2]), card(-100.0, 300.0, plane, [1, 1])),
                _ => (card(-100.0, 40.0, plane, [3, 2]), card(500.0, 40.0, plane, [1, 1])),
            };
            let drawn: Vec<(&SpatialSceneryCard, DrawnPiece)> = [&a, &b]
                .into_iter()
                .flat_map(|card| pieces(card).into_iter().map(move |piece| (card, piece)))
                .collect();
            let mut meshes = Assets::<Mesh>::default();
            let draws = card_draws(&drawn, a.plane_rotation(), 0.0, None, &mut CardMeshes::default(), &mut meshes);
            assert_eq!(draws.len(), 1);
            let (place, mesh, _) = &draws[0];
            let Some(Float32x3(positions)) = meshes.get(mesh).unwrap().attribute(Mesh::ATTRIBUTE_POSITION) else {
                panic!("missing positions")
            };
            assert_eq!(positions.len(), 4 * drawn.len());
            for ((card, piece), corners) in drawn.iter().zip(positions.chunks(4)) {
                let r = piece.on_card;
                // Quad corners run bottom left, bottom right, top right, top left.
                let wanted = [(r.min.x, r.max.y), (r.max.x, r.max.y), (r.max.x, r.min.y), (r.min.x, r.min.y)];
                for (corner, (u, v)) in corners.iter().zip(wanted) {
                    let got = place.transform_point(Vec3::from_array(*corner));
                    let expected = card.render_point(u, v);
                    assert!(got.distance(expected) < 1e-2, "{plane:?}: {got} != {expected}");
                }
            }
        }
    }
}
