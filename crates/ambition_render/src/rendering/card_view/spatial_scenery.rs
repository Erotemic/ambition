//! Realize a room's spatial scenery cards in the card view.
//!
//! Each visible piece of a card is one quad at the card's fixed room-space
//! place. Nothing here reads the 2D view's transform of the card, a camera,
//! or a parallax factor: the perspective camera alone makes the card's
//! apparent size and parallax, and a pan, zoom or orbit cannot move it.

use std::collections::HashMap;

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::camera_layers::CARD_VIEW_LAYER;
use ambition_sprite_sheet::game_assets::GameAssets;

use super::scenery_material::{SceneryCardMaterial, SceneryCardMaterials};
use super::{CardMeshes, CardPaintDepth, CardScope, TextureQuad};
use crate::rendering::spatial_scenery::{drawn_pieces, SpatialSceneryCard};

/// How near the play plane a card must be to paint in the band of the room's
/// scenery props, in room units.
const PLAY_PLANE_CARD: f32 = 0.5;

/// One drawn piece of a [`SpatialSceneryCard`].
#[derive(Component)]
pub(super) struct SceneryCardQuad;

#[allow(clippy::too_many_arguments)]
pub(super) fn realize_spatial_scenery(
    mut commands: Commands,
    cards: Query<(Entity, &SpatialSceneryCard, &InheritedVisibility)>,
    assets: Option<Res<GameAssets>>,
    images: Res<Assets<Image>>,
    layouts: Res<Assets<TextureAtlasLayout>>,
    time: Option<Res<Time>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SceneryCardMaterial>>,
    mut looks: ResMut<SceneryCardMaterials>,
    mut cache: ResMut<CardMeshes>,
    mut quads: Query<
        (&mut Mesh3d, &mut MeshMaterial3d<SceneryCardMaterial>, &mut Transform, &mut GlobalTransform,
            &mut CardPaintDepth, &mut Visibility),
        With<SceneryCardQuad>,
    >,
    mut by_card: Local<HashMap<Entity, Vec<Entity>>>,
) {
    by_card.retain(|card, pieces| {
        let kept = cards.contains(*card);
        if !kept {
            for piece in pieces.drain(..) {
                commands.entity(piece).try_despawn();
            }
        }
        kept
    });
    let elapsed = time.map_or(0.0, |time| time.elapsed_secs());
    looks.next_frame();
    for (entity, card, visibility) in &cards {
        let drawn = visibility.get().then(|| {
            let asset = assets.as_deref()?.characters.prop_asset_for_kind(&card.spec.kind)?;
            drawn_pieces(&card.spec, asset, &layouts, &images, elapsed)
        }).flatten().unwrap_or_default();
        let [r, g, b] = card.spec.tint;
        let tint = LinearRgba::from(Color::srgb(r, g, b)).to_vec4().with_w(card.spec.opacity);
        let [hr, hg, hb, amount] = card.spec.haze;
        let haze = LinearRgba::from(Color::srgb(hr, hg, hb)).to_vec4().with_w(amount);
        let rotation = card.plane_rotation();
        let pieces = by_card.entry(entity).or_default();
        for (index, piece) in drawn.iter().enumerate() {
            let center = card.render_point(piece.on_card.center().x, piece.on_card.center().y);
            let size = Vec2::new(
                card.render_point(piece.on_card.min.x, 0.0).distance(card.render_point(piece.on_card.max.x, 0.0)),
                card.render_point(0.0, piece.on_card.min.y).distance(card.render_point(0.0, piece.on_card.max.y)),
            );
            let place = Transform { translation: center, rotation, scale: size.extend(1.0) };
            let mesh = cache.quad(TextureQuad {
                rect: piece.texels, page: piece.page_size, size: Vec2::ONE, anchor: Vec2::ZERO,
                flip: [piece.flip_x, false],
            }, &mut meshes);
            let material = looks.get(&piece.image, tint, haze, &mut materials);
            // The physical depth alone orders cards that stand apart; the
            // source's `DrawTie` keeps the authored order of coplanar ones.
            // A card on the play plane is the room's scenery there: behind
            // the cast and in front of the terrain, as a scenery prop is.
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
                        Mesh3d(mesh),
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
        for quad in pieces.iter().skip(drawn.len()) {
            if let Ok((.., mut shown)) = quads.get_mut(*quad) {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }
}
