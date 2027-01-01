//! The default attack VFX: what a strike looks like when its character authored
//! no art of its own.
//!
//! Most characters have a sheet: their own (the protagonist's blade is cut
//! from its own hit polygon and must not be reused), or the one of the kit
//! they fight with. This is what the others draw, and a strike whose window
//! names no slash. It must look finished too.
//!
//! It is a swoosh of air: a pale crescent whose bright edge is as far as the
//! strike reaches, with two fainter ones behind it, and a ring for a strike
//! that goes out all round its body. It is never the hit volume filled in
//! (Jon, 2026-12-23: no big red quadrilateral in the game). It exists exactly
//! while the volume can hurt, and nothing of it is outside the volume. Its
//! direction comes from the strike's reach (where the volume sits relative to
//! its body), so it is correct for any move.
//!
//! The developer debug overlay is separate.

use ambition_platformer2d_shared_tangle::body::geometry::ReachesFrom;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::config::{world_to_bevy, WORLD_Z_FX};
use ambition_platformer2d_core::AabbExt;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, SessionSpawnScope, SpawnSessionScopedExt,
};
use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::MeshAabb;
use bevy::ecs::entity::EntityHashSet;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::sprite_render::{AlphaMode2d, ColorMaterial};

use super::planar_mesh::PreparedPlanarMesh;

/// The colour of moved air, at its peak opacity: it belongs to no character,
/// and reads in a dark room and a light one.
const SWING_TINT: Color = Color::srgba(1.0, 0.97, 0.9, 0.8);

/// One live volume's stand-in, tied to the `Hitbox` entity it draws.
#[derive(Component)]
pub(crate) struct UnauthoredVolumeVisual {
    hitbox: Entity,
}

/// Run condition of [`draw_unauthored_attack_volumes`]: a strike stands, or
/// a volume drawn for one remains to retire.
pub(crate) fn a_strike_or_its_volume_stands(
    combat_geometry: Res<ambition_sim_view::CombatStrikesView>,
    drawn: Query<(), With<UnauthoredVolumeVisual>>,
) -> bool {
    !combat_geometry.strikes.is_empty() || !drawn.is_empty()
}

/// Draw each live strike that has no other visible depiction.
///
/// The lifetime is the volume's, not a timer's. A strike volume exists exactly
/// while the owner's clock is in its Active window.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_unauthored_attack_volumes(
    mut commands: Commands,
    // Render assets are optional so this runs in headless/test apps.
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<ColorMaterial>>>,
    asset_server: Option<Res<AssetServer>>,
    // A stand-in is drawn in its owner's live room, by that room's geometry.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<
        ambition_platformer2d_core::RoomGeometry,
    >,
    active_session: Option<Res<ActiveSessionScope>>,
    // Read the combat observation, not live strike components.
    combat_geometry: Res<ambition_sim_view::CombatStrikesView>,
    combat_bodies: ambition_sim_view::CombatBodyGeometry,
    owners: Query<Option<&ambition_sim_view::presented_pose::PresentedPose>>,
    slashes: Query<(&super::slash_visuals::SlashVisual, &super::sprite_frame::PreparedSpriteFrame)>,
    items: Option<Res<ambition_sim_view::HeldItemView>>,
    art: Option<Res<ambition_platformer2d_shared_tangle::held_item_art::HeldItemArtManifest>>,
    mut depicted_strikes: Local<EntityHashSet>,
    existing: Query<(Entity, &UnauthoredVolumeVisual)>,
    mut transforms: Query<(&mut Transform, &mut ReachesFrom), With<UnauthoredVolumeVisual>>,
) {
    depicted_strikes.clear();
    if let Some(server) = asset_server {
        depicted_strikes.extend(slashes.iter().filter_map(|(slash, frame)| {
            server.is_loaded_with_dependencies(frame.raster.image.id()).then_some(slash.strike)
        }));
    }
    for (visual, mark) in &existing {
        if !combat_geometry
            .strikes
            .iter()
            .any(|strike| strike.strike == mark.hitbox && !strike.depicted_by_owner)
            || depicted_strikes.contains(&mark.hitbox)
        {
            commands.entity(visual).despawn();
        }
    }
    let Some(session_scope) =
        SessionSpawnScope::for_optional_active_session(active_session.as_deref())
    else {
        return;
    };
    // Retiring above still runs without a renderer; spawning cannot.
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };

    for strike in &combat_geometry.strikes {
        let hitbox_entity = strike.strike;
        // Only a body-tracking strike stands in for a character's attack. A
        // world-anchored volume is a hazard or arena special, authored with the
        // room.
        if !strike.anchored_to_body {
            continue;
        }
        // Its owner's own pose shows it: a stand-in would draw a second attack.
        if strike.depicted_by_owner || depicted_strikes.contains(&hitbox_entity) {
            continue;
        }
        let Ok(presented) = owners.get(strike.owner) else {
            // Skip, but log it: a silent skip gives no signal when debugging a
            // stray VFX, and drawing at the world origin is worse. `warn_once`
            // because this runs per strike per frame.
            bevy::log::warn_once!(
                target: "ambition_platformer2d::render",
                "a live strike names owner {:?}, which is not a live entity; \
                 drawing no stand-in. If Jon's stray VFX appears while this is in \
                 the log, THIS is the system, not the slash path.",
                strike.owner
            );
            continue;
        };
        // An owner whose live room cannot be told is not drawn.
        let Some((room, world)) = rooms.room_of(strike.owner).and_then(|room| Some((room, rooms.in_room(room)?))) else {
            continue;
        };

        // Use the drawn position, not the simulated one, like the slash visual.
        // A stand-in on the sim pose shudders against a body drawn from the
        // presented pose. The debug overlay applies the same delta, so the two
        // agree.
        let to_drawn = presented.map_or(ambition_platformer2d_core::Vec2::ZERO, |p| p.delta());
        // A portal pair carries the swing from its body, as it cuts the
        // swing's volume (with no body row: from the volume's centre).
        let body = combat_bodies.pose(strike.owner);
        let from = body.map_or_else(|| strike.volume.bounds().center(), |(bounds, _)| bounds.center()) + to_drawn;
        let already = existing
            .iter()
            .find(|(_, mark)| mark.hitbox == hitbox_entity)
            .map(|(entity, _)| entity);
        // Rebuild the mesh once; move it every frame.
        if let Some(visual) = already {
            if let Ok((mut transform, mut reaches_from)) = transforms.get_mut(visual) {
                let centre = strike.volume.bounds().center() + to_drawn;
                let at = world_to_bevy(&world.0, centre, WORLD_Z_FX + 1.0);
                transform.translation.x = at.x;
                transform.translation.y = at.y;
                reaches_from.0 = from;
            }
            continue;
        }
        // The mesh is local to the volume centre, so only the transform moves.
        let volume = &strike.volume;
        let centre = volume.bounds().center() + to_drawn;
        // Direction, from the same read-model row: the body's box and its
        // facing. With no body row, it is drawn to the right.
        let reach = body.and_then(|(bounds, facing)| strike_reach(bounds.center(), volume.bounds().center(), facing));
        let all_round = body.is_some_and(|(bounds, _)| surrounds(volume.bounds(), bounds));
        let bubbles = items.as_deref()
            .and_then(|items| items.0.iter().find(|held| held.holder.body == strike.owner && held.swing.is_some()))
            .and_then(|held| art.as_deref()?.effective().into_iter().find(|art| art.item_id == held.item_id))
            .and_then(|art| art.bubble_trail)
            .filter(|_| !all_round);
        let mesh = if all_round {
            Some(ring_mesh(volume.bounds().half_size()))
        } else {
            swoosh_mesh(volume, reach.unwrap_or(ae::Vec2::X), bubbles)
        };
        let Some(mesh) = mesh else {
            continue;
        };
        // Portal carry reads the mesh bounds before Bevy binds the 2D draw.
        let Some(bounds) = mesh.compute_aabb() else {
            continue;
        };
        commands.spawn_session_scoped(
            session_scope.in_room(Some(room)),
            (
                Name::new(if bubbles.is_some() { "VFX bubble trail" } else { "VFX default attack swing" }),
                PreparedPlanarMesh {
                    mesh: meshes.add(mesh),
                    // Even a white material must blend the alpha of the vertices.
                    material: materials.add(ColorMaterial {
                        color: if bubbles.is_some() { Color::WHITE } else { SWING_TINT },
                        alpha_mode: AlphaMode2d::Blend,
                        ..default()
                    }),
                },
                bounds,
                Transform::from_translation(world_to_bevy(&world.0, centre, WORLD_Z_FX + 1.0)),
                Visibility::Visible,
                ReachesFrom(from),
                UnauthoredVolumeVisual {
                    hitbox: hitbox_entity,
                },
            ),
        );
    }
}

/// Whether a strike goes out all round its body, so that it has no leading
/// edge: it holds the whole body, which is near its middle.
fn surrounds(volume: ae::Aabb, body: ae::Aabb) -> bool {
    let off = (body.center() - volume.center()).abs();
    let (outer, inner) = (volume.half_size(), body.half_size());
    off.x < outer.x * 0.25 && off.y < outer.y * 0.25 && inner.x + off.x < outer.x && inner.y + off.y < outer.y
}

/// A burst all round a body: a bright ring just inside the volume's reach,
/// with its light falling back toward the body. It never goes past the
/// volume, and leaves the corners of a box undrawn.
fn ring_mesh(half: ae::Vec2) -> Mesh {
    const STEPS: u32 = 48;
    // (part of the reach, share of the tint's opacity)
    const BANDS: [(f32, f32); 5] = [(0.4, 0.0), (0.8, 0.14), (0.93, 0.5), (0.97, 1.0), (1.0, 0.0)];
    let (mut positions, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for (band, (at, alpha)) in BANDS.into_iter().enumerate() {
        for step in 0..STEPS {
            let way = ae::Vec2::from_angle(std::f32::consts::TAU * step as f32 / STEPS as f32) * half * at;
            positions.push([way.x, way.y, 0.0]);
            colors.push([1.0, 1.0, 1.0, alpha]);
        }
        if band > 0 {
            let (inner, outer) = ((band as u32 - 1) * STEPS, band as u32 * STEPS);
            for step in 0..STEPS {
                let next = (step + 1) % STEPS;
                indices.extend([inner + step, outer + step, outer + next, inner + step, outer + next, inner + next]);
            }
        }
    }
    mesh_of(positions, colors, indices)
}

fn mesh_of(positions: Vec<[f32; 3]>, colors: Vec<[f32; 4]>, indices: Vec<u32>) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The direction this strike reaches, as a unit vector in world space.
///
/// Derived from the body-to-volume vector, so it is correct for an up-tilt,
/// a spike, or a jab without naming them. A volume centred on its body has no
/// reach, so the locomotion facing is used.
///
/// `None` when neither is usable.
fn strike_reach(owner_centre: ae::Vec2, volume_centre: ae::Vec2, facing: f32) -> Option<ae::Vec2> {
    let reach = volume_centre - owner_centre;
    // A very small offset is centring noise, not a direction.
    if reach.length() > 1.0 {
        return Some(reach / reach.length());
    }
    (facing.abs() > 0.0).then(|| ae::Vec2::new(facing.signum(), 0.0))
}

/// The outline of a volume, which is convex.
fn outline(volume: &ae::CombatVolume) -> Vec<ae::Vec2> {
    match volume {
        ae::CombatVolume::Convex { points, .. } => points.clone(),
        other => {
            let b = other.bounds();
            let (c, h) = (b.center(), b.half_size());
            [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| c + ae::Vec2::new(x, y) * h).to_vec()
        }
    }
}

/// `point`, or where the way to it from `centre` leaves the outline.
fn inside(ring: &[ae::Vec2], centre: ae::Vec2, point: ae::Vec2) -> ae::Vec2 {
    let way = point - centre;
    let mut part: f32 = 1.0;
    for (i, a) in ring.iter().enumerate() {
        let edge = ring[(i + 1) % ring.len()] - *a;
        let mut out = ae::Vec2::new(edge.y, -edge.x);
        if out.dot(*a - centre) < 0.0 {
            out = -out;
        }
        let (gone, room) = (way.dot(out), (*a - centre).dot(out));
        if gone > room {
            part = part.min(room / gone);
        }
    }
    centre + way * part
}

/// A swoosh of air through a volume along `reach`, about the volume's centre:
/// three crescents bowed the way the strike goes, the first out at its far end
/// and the others thinner and fainter behind it. Each is bright at its leading
/// edge, and fades to nothing at its tips and its back.
fn swoosh_mesh(volume: &ae::CombatVolume, reach: ae::Vec2, bubbles: Option<[f32; 3]>) -> Option<Mesh> {
    const STEPS: u32 = 20;
    // (how far along the volume its edge is, its width, its depth, its strength)
    const CRESCENTS: [(f32, f32, f32, f32); 3] = [(1.0, 1.0, 0.42, 1.0), (0.66, 0.72, 0.2, 0.5), (0.36, 0.48, 0.14, 0.28)];
    // (part of the depth behind the edge, share of the strength)
    const BANDS: [(f32, f32); 4] = [(0.0, 0.0), (0.09, 1.0), (0.35, 0.34), (1.0, 0.0)];
    let ring = outline(volume);
    if ring.len() < 3 {
        return None;
    }
    let centre = volume.bounds().center();
    let across = ae::Vec2::new(-reach.y, reach.x);
    let far = |way: ae::Vec2| ring.iter().map(|p| (*p - centre).dot(way)).fold(0.0, f32::max);
    let (ahead, behind, side) = (far(reach), far(-reach), far(across).min(far(-across)));
    let length = ahead + behind;
    if !(length.is_finite() && side.is_finite()) || length <= f32::EPSILON || side <= f32::EPSILON {
        return None;
    }
    let (mut positions, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    let tint = bubbles.map_or(LinearRgba::WHITE, |[r, g, b]| Color::srgb(r, g, b).to_linear());
    let arcs = if bubbles.is_some() { &CRESCENTS[..1] } else { &CRESCENTS[..] };
    for &(along, wide, deep, strength) in arcs {
        let first = positions.len() as u32;
        for (back, share) in BANDS {
            for step in 0..=STEPS {
                let u = 2.0 * step as f32 / STEPS as f32 - 1.0;
                let full = 1.0 - u * u;
                // The tips trail the middle: that is the bow of the swing.
                let edge = -behind + length * along - length * 0.38 * u * u;
                let at = centre + reach * (edge - length * deep * full * back).max(-behind) + across * (side * wide * u);
                let at = inside(&ring, centre, at) - centre;
                // World y grows down and Bevy y grows up, so flip here once.
                positions.push([at.x, -at.y, 0.0]);
                colors.push([tint.red, tint.green, tint.blue, share * strength * full.sqrt()]);
            }
        }
        for band in 0..BANDS.len() as u32 - 1 {
            for step in 0..STEPS {
                let a = first + band * (STEPS + 1) + step;
                let b = a + STEPS + 1;
                indices.extend([a, a + 1, b + 1, a, b + 1, b]);
            }
        }
    }
    if bubbles.is_some() {
        // Hollow bubbles follow the curved edge. Keep each rim in the strike.
        const N: u32 = 16;
        for (along, cross, scale) in [
            (0.28, -0.32, 0.14), (0.48, -0.65, 0.20), (0.59, -0.21, 0.11),
            (0.73, 0.14, 0.22), (0.42, 0.29, 0.17), (0.55, 0.68, 0.12),
        ] {
            let first = positions.len() as u32;
            let offset = reach * (length * along - behind) + across * (side * cross);
            for step in 0..N {
                let (sin, cos) = (std::f32::consts::TAU * step as f32 / N as f32).sin_cos();
                let radial = ae::Vec2::new(cos, sin) * (side.min(length * 0.5) * scale);
                for fraction in [1.0, 0.62] {
                    let at = inside(&ring, centre, centre + offset + radial * fraction) - centre;
                    positions.push([at.x, -at.y, 0.0]);
                    let glint = (-sin).max(0.0).powi(4);
                    let c = |v: f32| v + (1.0 - v) * glint;
                    colors.push([c(tint.red), c(tint.green), c(tint.blue), 0.9]);
                }
                let a = first + 2 * step;
                let b = first + 2 * ((step + 1) % N);
                indices.extend([a, a + 1, b, b, a + 1, b + 1]);
            }
        }
    }
    Some(mesh_of(positions, colors, indices))
}

#[cfg(test)]
mod tests {
    /// The pass runs while a volume it drew remains with no strike, so the
    /// volume of an ended swing is taken away.
    #[test]
    fn an_ended_swings_volume_is_taken_away() {
        let mut app = App::new();
        app.init_resource::<ambition_sim_view::CombatStrikesView>();
        app.add_systems(Update, draw_unauthored_attack_volumes.run_if(a_strike_or_its_volume_stands));
        let hitbox = app.world_mut().spawn_empty().id();
        let volume = app.world_mut().spawn((UnauthoredVolumeVisual { hitbox }, Transform::default())).id();
        app.update();
        assert!(app.world().get_entity(volume).is_err(), "the volume of an ended swing stayed drawn");
    }

    use super::*;

    /// Nothing of the swoosh is outside the volume, whichever way the strike
    /// goes, and its bright edge comes to the end of its reach.
    #[test]
    fn the_swoosh_reaches_the_end_of_the_volume_and_never_past_it() {
        // `Aabb::new` is (centre, half_size).
        let volume = ae::CombatVolume::aabb(ae::Aabb::new(ae::Vec2::new(40.0, -12.0), ae::Vec2::new(18.0, 6.0)));
        let half = volume.bounds().half_size();
        for angle in 0..16 {
            let reach = ae::Vec2::from_angle(std::f32::consts::TAU * angle as f32 / 16.0);
            for trail in [None, Some([0.2, 0.7, 0.9])] {
                let mesh = swoosh_mesh(&volume, reach, trail).expect("a box volume has a swoosh");
                let Some(bevy::mesh::VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
                    panic!("a mesh has positions");
                };
                assert!(at.iter().all(|v| v[0].abs() <= half.x + 1e-3 && v[1].abs() <= half.y + 1e-3), "it left the volume at {reach}");
                if angle == 0 {
                    assert!(at.iter().any(|v| (v[0] - half.x).abs() < 1e-3), "it stops short of the reach");
                }
            }
        }
    }
}
