//! Separate a cut source at its root plane.

use super::*;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, register_room_write_retractor};
use ambition_sim_view::FeatureViewIndex;
use ambition_sprite_fx::subdivision::{clip_convex, HalfPlane, TexturedMesh};
use ambition_vfx::{fracture_pattern::{PiecePolygon, SeverPost}, vfx::BreakMotion};
use bevy::asset::RenderAssetUsages;
use bevy::math::DVec2;

pub(super) const MAX_REMNANTS: usize = 24;
const MAX_COMPONENTS: usize = 24;
/// How much of the blade's approach angle a mowing cut keeps: a stubble row
/// leans with the swing but stays nearly level.
const MOW_TILT: f32 = 0.25;
const QUAD: [DVec2; 4] = [DVec2::ZERO, DVec2::X, DVec2::ONE, DVec2::Y];

#[derive(Component)]
pub(super) struct RootedRemnant {
    feature: String,
}

/// What stands of a cut source (a sign that took cuts and still stands): its
/// picture clipped by its cuts, drawn in place of the whole picture, which
/// `sync_visuals` hides. Built from the published cuts, so a rewind or a room
/// reload draws the same thing.
#[derive(Component)]
pub(super) struct CutSourceDraw {
    source: Entity,
    cuts: Vec<[Vec2; 2]>,
}

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, clean_remnants.after(spawn_pieces).run_if(any_with_component::<RootedRemnant>));
    app.add_systems(Update, draw_cut_sources.after(spawn_pieces).run_if(
        |cuts: Option<Res<ambition_sim_view::SeverCutsView>>, draws: Query<(), With<CutSourceDraw>>| {
            cuts.is_some_and(|cuts| !cuts.0.is_empty()) || !draws.is_empty()
        },
    ));
    register_room_write_retractor(app, "presentation.severed_remnants", |world, room, tick| {
        let mut query = world.query_filtered::<(Entity, &FractureVisual), With<RootedRemnant>>();
        let retired: Vec<_> = query.iter(world).filter_map(|(entity, stamp)| {
            stamp.0.retracted_by(room, tick).then_some(entity)
        }).collect();
        for entity in retired {
            world.despawn(entity);
        }
    });
}

#[allow(clippy::type_complexity)]
fn draw_cut_sources(
    mut commands: Commands,
    cuts: Option<Res<ambition_sim_view::SeverCutsView>>,
    active: Option<Res<ActiveSessionScope>>,
    live_rooms: LiveRoomOf<RoomGeometry>,
    images: SourceImages,
    mut assets: MeshAssets,
    sources: Query<(
        Entity, &FeatureVisual, Option<&PreparedSpriteFrame>, Option<&Sprite>, Option<&Anchor>,
        Has<super::super::actors::SpriteOriginalState>, &GlobalTransform,
    )>,
    draws: Query<(Entity, &CutSourceDraw)>,
) {
    let mut kept = Vec::new();
    let scope = SessionSpawnScope::for_optional_active_session(active.as_deref());
    for (source, visual, prepared, plane, anchor, placeholder, transform) in &sources {
        let room = live_rooms.room_of(source);
        let Some(lines) = cuts.as_deref().and_then(|cuts| cuts.get_in(&visual.id, room)) else { continue };
        if let Some((draw, _)) = draws.iter().find(|(_, draw)| draw.source == source && draw.cuts == lines) {
            kept.push(draw);
            continue;
        }
        let (Some(scope), Some(room), Some(geometry)) = (scope, room, room.and_then(|room| live_rooms.in_room(room))) else {
            continue;
        };
        let Some((sprite, anchor)) = PreparedSpriteFrame::select(prepared, plane, anchor, placeholder) else { continue };
        let Some(patch) = SourcePatch::from_sprite(
            sprite, anchor.copied().unwrap_or(Anchor::CENTER), transform, &images.layouts, &images.images,
        ) else { continue };
        let origin = patch.point(Vec2::ZERO);
        let to_unit = |point: Vec2| patch.frame.coordinates(world_to_bevy(&geometry.0, point, origin.z));
        let unit = Rect::from_corners(Vec2::ZERO, Vec2::ONE);
        let planes: Vec<_> = lines.iter()
            .map(|&[point, keep]| unit_plane(ambition_vfx::sever::SeverLine { point, keep }, unit, &to_unit))
            .collect();
        let standing = clip_convex(&QUAD, &planes);
        if standing.len() < 3 {
            continue;
        }
        let mut mesh = TexturedMesh::default();
        patch.append(&mut mesh, &standing, origin);
        let mesh = mesh.mesh(RenderAssetUsages::default(), false);
        let Some(bounds) = mesh.compute_aabb() else { continue };
        let draw = commands.spawn_session_scoped(scope.in_room(Some(room)), (
            Name::new(format!("Cut source: {}", visual.id)),
            RoomVisual,
            Transform::from_translation(origin),
            Visibility::Inherited,
            bounds,
            PreparedPlanarMesh { mesh: assets.meshes.add(mesh), material: assets.materials.add(patch.material()) },
            CutSourceDraw { source, cuts: lines.to_vec() },
        )).id();
        kept.push(draw);
    }
    for (draw, _) in &draws {
        if !kept.contains(&draw) {
            commands.entity(draw).try_despawn();
        }
    }
}

fn clean_remnants(
    mut commands: Commands,
    views: Option<Res<FeatureViewIndex>>,
    remnants: Query<(Entity, &InRoomInstance, &RootedRemnant)>,
) {
    let Some(views) = views else { return; };
    for (entity, room, remnant) in &remnants {
        if views.get_in(&remnant.feature, Some(room.0)).is_none_or(|source| source.visible) {
            commands.entity(entity).try_despawn();
        }
    }
}

pub(super) fn crop_in_chart(trim: ambition_sprite_sheet::FrameTrim, (flip_x, flip_y): (bool, bool)) -> Rect {
    ambition_sprite_fx::source_frame::logical_crop(trim.logical, trim.trimmed, trim.offset, (flip_x, flip_y))
}

/// The cut line through the source chart (y down): a point on it and its
/// normal.
///
/// `stubble` above zero mows: the line crosses the whole source that fraction
/// of its height above its roots, nearly level, wherever the blade met it. A
/// swing through grass takes the grass, not the tips it happened to touch.
fn cut_plane(
    chart: SourceFrame, occupied: Rect, contact: Vec3, direction: Vec3, stubble: f32, roots_at_top: bool,
) -> (Vec2, Vec2) {
    let at = chart.coordinates(contact);
    let along = chart.coordinates(contact + direction) - at;
    // A melee box supplies an overlap and an approach. Limit the tilt of the
    // cut so a near-vertical approach does not remove all of a narrow post.
    let tilt = (along.y / along.x.abs().max(0.005)).clamp(-0.45, 0.45)
        * if along.x < 0.0 { -1.0 } else { 1.0 };
    if stubble > 0.0 {
        let rise = occupied.height() * stubble;
        let y = if roots_at_top { occupied.min.y + rise } else { occupied.max.y - rise };
        return (Vec2::new(at.x.clamp(occupied.min.x, occupied.max.x), y), Vec2::new(-tilt * MOW_TILT, 1.0));
    }
    // The contact box can extend past the plant tips. Keep the cut within the ink.
    let min = occupied.min + Vec2::Y * (occupied.height() * 0.18);
    let max = occupied.max - Vec2::Y * (occupied.height() * 0.13);
    (at.clamp(min, max), Vec2::new(-tilt, 1.0))
}

pub(super) fn spawn(
    commands: &mut Commands, assets: &mut MeshAssets, images: &SourceImages,
    geometry: &RoomGeometry, room: LiveRoomInstance, scope: SessionSpawnScope,
    fracture: &Fracture, source: &SourcePatch, idle: u16, limit: usize, keep_root: bool, post: Option<SeverPost>,
) -> Option<(usize, bool)> {
    let BreakMotion::Cut { contact, inward } = fracture.motion else { return None; };
    let asset = images.assets.as_ref()?.characters.prop_asset_for_kind(fracture.look.as_deref()?)?;
    let flips = source.flips();
    let chart_point = |mut point: Vec2| {
        if flips.0 { point.x = 1.0 - point.x; }
        if flips.1 { point.y = 1.0 - point.y; }
        point
    };
    let crop = |trim| crop_in_chart(trim, flips);
    let intact = crop(asset.spec.frame_trim(CharacterAnim::Idle, usize::from(idle)));
    let logical = source.frame.untrim(intact);
    let depth = source.point(Vec2::ZERO).z;
    let center = world_to_bevy(&geometry.0, contact, depth);
    let (at, normal) = cut_plane(
        logical, intact, center, Vec3::new(inward.x, -inward.y, 0.0), fracture.material.stubble, flips.1,
    );
    let mut components = Vec::new();
    if fracture.style == FractureStyle::SeverParts {
        let slot = asset.spec.clip_slot(["sever_parts"])?;
        let count = asset.spec.frame_count_at(slot).min(MAX_COMPONENTS);
        for index in 0..count {
            let trim = asset.spec.frame_trim_at(slot, index);
            let rect = crop(trim);
            let anchor = asset.spec.frame_anchors(slot, index)
                .and_then(|anchors| anchors.get("root"))
                .map(|root| Vec2::new(root.x, root.y) / trim.logical.as_vec2().max(Vec2::ONE))
                .filter(|point| point.is_finite())
                .map(chart_point);
            let page = asset.pages.get(asset.spec.page_of_at(slot, index) as usize)?;
            let frame = logical.subframe(rect);
            let sprite = Sprite {
                image: page.texture.clone(),
                texture_atlas: Some(TextureAtlas {
                    layout: page.layout.clone(),
                    index: asset.spec.flat_index_at(slot, index),
                }),
                custom_size: Some(frame.size()),
                flip_x: source.flips().0,
                flip_y: source.flips().1,
                color: source.material().color,
                ..Default::default()
            };
            let patch = SourcePatch::from_frame(&sprite, frame, &images.layouts, &images.images)?;
            components.push((rect, patch, anchor));
        }
    } else {
        components.push((intact, source.clone(), None));
    }
    let post_root = post.map(|post| chart_point(Vec2::new((post.left + post.right) * 0.5, post.foot)));
    let stamp = FractureVisual(RoomWrite { room, tick: fracture.tick });
    let root_origin = logical.point(Vec2::ZERO);
    let mut root_pages = Vec::<(ColorMaterial, TexturedMesh)>::new();
    let mut detached = Vec::new();
    // A staged cut (a sign) is the simulation's line; the cuts it already took
    // bound both what falls and what stays.
    let stage = match &fracture.source {
        FractureSource::Breakable(impact) => impact.sever,
        FractureSource::Prop(_) | FractureSource::Actor { .. } | FractureSource::Synthetic => None,
    };
    let to_chart = |point: Vec2| logical.coordinates(world_to_bevy(&geometry.0, point, depth));
    // While the source stands, its clipped copy draws what stays.
    let keep_root = keep_root && !stage.is_some_and(|stage| stage.stands);
    for (index, (rect, patch, anchor)) in components.into_iter().enumerate() {
        let root = anchor.or(post_root).unwrap_or_else(|| {
            Vec2::new(rect.center().x, if flips.1 { rect.min.y } else { rect.max.y })
        });
        let (plane, before) = match stage {
            Some(stage) => (
                unit_plane(stage.line, rect, &to_chart),
                stage.before.lines().map(|line| unit_plane(line, rect, &to_chart)).collect::<Vec<_>>(),
            ),
            None => {
                let local_normal = normal * rect.size();
                let plane = HalfPlane::through(((at - rect.min) / rect.size()).as_dvec2(), local_normal.as_dvec2());
                (if (root - at).dot(normal) >= 0.0 { plane } else { plane.opposite() }, Vec::new())
            }
        };
        let loose = clip_convex(&QUAD, &[before.as_slice(), &[plane.opposite()]].concat());
        // A slice that is still a large part of the picture breaks again as it
        // goes: a sign's board does not come off whole.
        let slices = if stage.is_some() { split_large(loose, plane, fracture.launch_seed) } else { vec![loose] };
        for (part, loose) in slices.into_iter().enumerate() {
            if let Some(piece) = PiecePolygon::from_boundary(index * MAX_SLICES + part, &loose) {
                detached.push((piece.area * patch.frame.size().element_product(), patch.clone(), piece));
            }
        }
        if keep_root {
            let rooted = clip_convex(&QUAD, &[before.as_slice(), &[plane]].concat());
            if !rooted.is_empty() {
                let appearance = patch.material();
                let page = root_pages.iter_mut().find(|(material, _)| material.texture == appearance.texture && material.color == appearance.color);
                if let Some((_, mesh)) = page {
                    patch.append(mesh, &rooted, root_origin);
                } else {
                    let mut mesh = TexturedMesh::default();
                    patch.append(&mut mesh, &rooted, root_origin);
                    root_pages.push((appearance, mesh));
                }
            }
        }
    }
    if keep_root {
        if let Some(post) = post {
            // The fresh face is on the line that cut the post: the staged
            // cut's, when there is one, and only a cut across the post.
            let (at, normal) = match stage {
                Some(stage) => {
                    let at = to_chart(stage.line.point);
                    (at, (to_chart(stage.line.point + stage.line.keep.perp() * 8.0) - at).perp())
                }
                None => (at, normal),
            };
            let across = normal.y.abs() > 0.3 * normal.length();
            if let Some(face) = across.then(|| exposed_post(post, logical, source.flips(), at, normal, root_origin)).flatten() {
                let fresh = ColorMaterial::from(Color::srgb(0.82, 0.59, 0.35));
                root_pages.push((fresh, face));
            }
        }
    }
    let rooted = !root_pages.is_empty();
    if let (true, FractureSource::Breakable(fact)) = (rooted, &fracture.source) {
        let parent = commands.spawn_session_scoped(scope, (
            FractureVisual(stamp.0), RoomVisual, Visibility::Inherited,
            Transform::from_translation(root_origin), RootedRemnant { feature: fact.feature.clone() },
        )).id();
        // The pages of the remnant (and the fresh face of its post) share one
        // depth: each keeps its place after the detached pieces' ordinals.
        for (page, (appearance, mesh)) in root_pages.into_iter().enumerate() {
            let mesh = mesh.mesh(RenderAssetUsages::default(), false);
            let Some(bounds) = mesh.compute_aabb() else { continue; };
            commands.spawn_session_scoped(scope, (RoomVisual, ChildOf(parent), bounds,
                crate::rendering::vessel_order::DrawTie {
                    occurrence: fracture.launch_seed,
                    ordinal: u32::MAX - u32::try_from(page).unwrap_or(u32::MAX),
                },
                PreparedPlanarMesh { mesh: assets.meshes.add(mesh), material: assets.materials.add(appearance) }));
        }
    }
    detached.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut count = 0;
    for (area, patch, piece) in detached.into_iter().take(limit) {
        let origin = patch.point(piece.centroid);
        let pos = bevy_size_to_world(geometry.0.size, origin.truncate());
        let mesh = patch.mesh_at(&piece.boundary, origin);
        let Some(bounds) = mesh.compute_aabb() else { continue; };
        let mut outline = Vec::new();
        extend_outline(&mut outline, &mesh);
        let material = assets.materials.add(patch.material());
        let color = patch.material().color;
        commands.spawn_session_scoped(scope, (
            PreparedPlanarMesh { mesh: assets.meshes.add(mesh), material: material.clone() },
            Transform::from_translation(origin), Visibility::Inherited, bounds, RoomVisual,
            PiecePaint { depth, patches: [PatchPaint { color, material }].into() },
            super::piece_tie(fracture, piece.key),
            DebrisMotion::from_fracture(fracture, piece.key, pos, area.sqrt() * 0.22).with_outline(&outline),
            FractureVisual(stamp.0),
        ));
        count += 1;
    }
    Some((count, rooted))
}


/// How many slices one cut-off part breaks into at most.
const MAX_SLICES: usize = 4;
/// A cut-off part larger than this fraction of the picture breaks again.
const LARGE_SLICE: f64 = 0.28;

/// A sim cut line (room coordinates) as a half plane in the unit square of
/// `rect`, a component's box in the source chart. The kept side is positive.
pub(super) fn unit_plane(line: ambition_vfx::sever::SeverLine, rect: Rect, to_chart: &impl Fn(Vec2) -> Vec2) -> HalfPlane {
    let unit = |point: Vec2| (to_chart(point) - rect.min) / rect.size();
    let a = unit(line.point);
    let along = unit(line.point + line.keep.perp() * 8.0) - a;
    let toward_keep = unit(line.point + line.keep * 8.0) - a;
    let mut normal = along.perp();
    if normal.dot(toward_keep) < 0.0 {
        normal = -normal;
    }
    HalfPlane::through(a.as_dvec2(), normal.as_dvec2())
}

/// Split a large cut-off part across the cut, through its middle, until each
/// slice is smaller than [`LARGE_SLICE`] or there are [`MAX_SLICES`].
fn split_large(polygon: Vec<DVec2>, cut: HalfPlane, seed: u64) -> Vec<Vec<DVec2>> {
    let mut slices = vec![polygon];
    for round in 0..MAX_SLICES as u64 {
        let Some((largest, area)) = slices.iter().enumerate()
            .map(|(index, slice)| (index, polygon_area(slice)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
        else { break };
        if area < LARGE_SLICE || slices.len() >= MAX_SLICES {
            break;
        }
        let slice = slices.swap_remove(largest);
        let middle = slice.iter().copied().sum::<DVec2>() / slice.len() as f64;
        let bits = ambition_platformer2d_core::sim_random::sim_random(0x5E7E_51CE, seed, round, 0);
        let lean = ((bits >> 40) as f64 / 16_777_216.0 - 0.5) * 0.6;
        let across = DVec2::from_angle(lean).rotate(cut.normal.perp());
        let plane = HalfPlane::through(middle, across);
        for half in [clip_convex(&slice, &[plane]), clip_convex(&slice, &[plane.opposite()])] {
            if half.len() >= 3 {
                slices.push(half);
            }
        }
    }
    slices
}


fn polygon_area(polygon: &[DVec2]) -> f64 {
    0.5 * (0..polygon.len()).map(|i| polygon[i].perp_dot(polygon[(i + 1) % polygon.len()])).sum::<f64>().abs()
}

fn exposed_post(
    post: SeverPost, chart: SourceFrame, (flip_x, flip_y): (bool, bool),
    at: Vec2, normal: Vec2, pivot: Vec3,
) -> Option<TexturedMesh> {
    let x = |u| if flip_x { 1.0 - u } else { u };
    let y = |v| if flip_y { 1.0 - v } else { v };
    let cut = |u| Vec2::new(u, at.y - normal.x * (u - at.x) / normal.y);
    let a = cut(x(post.left));
    let b = cut(x(post.right));
    let y_range = y(post.top).min(y(post.foot))..=y(post.top).max(y(post.foot));
    if !y_range.contains(&a.y) || !y_range.contains(&b.y) {
        return None;
    }
    let into_post = Vec2::Y * if flip_y { -1.0 } else { 1.0 };
    let middle = (a + b) * 0.5;
    let lip = middle + into_post * (2.6 / chart.size().y);
    let points = [a.as_dvec2(), b.as_dvec2(), lip.as_dvec2()];
    let mut mesh = TexturedMesh::default();
    mesh.append(&points, |uv| chart.point(uv.as_vec2()) - pivot + Vec3::Z * 0.003, |_| Vec2::ZERO);
    Some(mesh)
}
