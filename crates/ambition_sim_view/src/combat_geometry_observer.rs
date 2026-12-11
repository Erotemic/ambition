//! The combat read model's geometry, for observation (GOBS-1,
//! `docs/planning/engine/geometry-observability-and-f1.md`).
//!
//! Report effective hurt volumes, live strikes, and move previews for the selected room.
//! A body that is deliberately intangible is listed by its
//! collision box, inactive, so it is not mistaken for a body nobody resolved.
//! A body or strike a portal pair cuts is listed by the pieces combat tests
//! (GOBS-3): each piece's region where it reaches, role `portal_piece` (and
//! `portal_carried` for a piece mapped through a pair), with its whole volume
//! inactive beside them, since combat does not test it whole.

use std::borrow::Cow;

use ambition_combat::moveset::{MovePlayback, MoveStrikeResolver};
use ambition_geometry_observation::{
    GeometryObservation, GeometryObserverAppExt as _, ObservationQuery, ObservedPlane, ObservedShape, ObservedState, ObserverInfo,
};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRooms, LiveRoomInstance};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::*;

use crate::{CombatBodyGeometry, CombatStrikesView, HurtboxSource};

pub fn install(app: &mut App) {
    app.add_geometry_observer(
        ObserverInfo {
            name: "combat.hurt",
            description: "effective hurt volumes and intangible bodies",
            needs_subject: false,
        },
        hurt_volumes,
    );
    app.add_geometry_observer(
        ObserverInfo {
            name: "combat.strikes",
            description: "each live strike's effective hit volume",
            needs_subject: false,
        },
        strike_volumes,
    );
    app.add_geometry_observer(
        ObserverInfo {
            name: "combat.move_preview",
            description: "inactive preview of the next strike window at the current body pose",
            needs_subject: false,
        },
        move_previews,
    );
    #[cfg(feature = "simulation")]
    app.add_geometry_observer(
        ObserverInfo {
            name: "combat.breakables",
            description: "the impact bounds of breakable features",
            needs_subject: false,
        },
        breakable_bounds,
    );
}

#[cfg(feature = "simulation")]
fn breakable_bounds(
    query: In<ObservationQuery>,
    roots: Query<&LiveRoomInstance>,
    live: LiveRooms,
    features: Query<(Entity, &ambition_combat::components::FeatureId, &ae::CenteredAabb, &ambition_breakables::BreakableFeature)>,
) -> Vec<GeometryObservation> {
    use ambition_breakables::StrikeCause;

    let room = observation_room(&query, &roots, &live);
    features.iter().filter(|(entity, ..)| room.is_none() || live.of(*entity) == room)
        .map(|(_, id, bounds, feature)| {
            let mut roles = vec![Cow::Borrowed("breakable")];
            for (cause, role) in [(StrikeCause::Hit, "strike"), (StrikeCause::Pogo, "pogo"), (StrikeCause::Stand, "stand")] {
                if cause.applies_to(feature) {
                    roles.push(Cow::Borrowed(role));
                }
            }
            let bounds = bounds.aabb();
            GeometryObservation {
                key: id.as_str().to_owned(),
                roles,
                shape: ObservedShape::aabb(bounds.min.to_array(), bounds.max.to_array()),
                state: if feature.broken() {
                    ObservedState::Inactive { reason: Cow::Borrowed("broken") }
                } else {
                    ObservedState::Active
                },
            }
        }).collect()
}

fn move_previews(
    query: In<ObservationQuery>,
    roots: Query<&LiveRoomInstance>,
    live: LiveRooms,
    bodies: Query<(Entity, &ae::BodyKinematics, &MovePlayback, Option<&SimId>)>,
    strikes: Option<MoveStrikeResolver>,
    passages: Option<Res<BodyGeometry>>,
) -> Vec<GeometryObservation> {
    let Some(strikes) = strikes else { return Vec::new(); };
    let room = observation_room(&query, &roots, &live);
    let mut out = Vec::new();
    for (owner, pose, playback, id) in &bodies {
        let owner_room = live.of(owner);
        if room.is_some() && room != owner_room {
            continue;
        }
        for (window_idx, window) in playback.upcoming_strike_windows() {
            let Some(strike) = strikes.for_owner(owner, pose.canonical_size) else { continue; };
            let name = id.map_or_else(|| format!("{owner}"), |id| id.as_str().to_owned());
            for (volume_idx, volume) in window.volumes.iter().enumerate() {
                // An authored empty sample strikes nothing, so it previews nothing.
                let Some(hitbox) = strike.hitbox(playback, window, volume) else { continue; };
                let Ok(volume) = hitbox.world_volume(Some(pose)) else { continue; };
                let key = format!("Preview {} of {name} {window_idx}.{volume_idx}", playback.spec.id);
                let (pieces, refusal) = passages.as_deref().map(|geometry| {
                    crate::combat_geometry_view::cut(ambition_combat::hitbox::strike_reach(
                        Some(geometry), &hitbox, Some(pose), owner_room,
                    ))
                }).unwrap_or_default();
                let state = ObservedState::Inactive {
                    reason: refusal.map_or_else(
                        || format!("next strike at {:.3}s, shown at the current pose", window.start_s).into(),
                        |reason| format!("preview geometry refused: {reason}").into(),
                    ),
                };
                match pieces {
                    Some(pieces) => out.extend(observed_pieces(&pieces, &key, "strike_preview")
                        .into_iter().map(|piece| GeometryObservation { state: state.clone(), ..piece })),
                    None => out.push(GeometryObservation {
                        key,
                        roles: vec!["strike_preview".into()],
                        shape: shape(&volume),
                        state,
                    }),
                }
            }
        }
    }
    out
}

fn shape(volume: &ae::CombatVolume) -> ObservedShape {
    match volume {
        ae::CombatVolume::Aabb(aabb) => ObservedShape::aabb(aabb.min.to_array(), aabb.max.to_array()),
        ae::CombatVolume::Circle { center, radius } => ObservedShape::Circle {
            center: center.to_array(),
            radius: *radius,
        },
        other => ObservedShape::Polygon {
            points: other.polygon().unwrap_or_default().into_iter().map(|p| p.to_array()).collect(),
        },
    }
}

fn hurt_volumes(
    query: In<ObservationQuery>,
    bodies: CombatBodyGeometry,
    roots: Query<&LiveRoomInstance>,
    live: LiveRooms,
    names: Query<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
) -> Vec<GeometryObservation> {
    let room = observation_room(&query, &roots, &live);
    let here = |entity: Entity| room.is_none() || live.of(entity) == room;
    let name = |entity: Entity| names.get(entity).map_or_else(|_| format!("{entity}"), |id| id.as_str().to_owned());
    let mut out = Vec::new();
    for body in bodies.read(here) {
        let cut = body.hurt_pieces.is_some();
        if body.hurtbox_source == HurtboxSource::Intangible {
            out.push(GeometryObservation {
                key: format!("hurt {}", name(body.body)),
                roles: vec![Cow::Borrowed("hurt")],
                shape: ObservedShape::aabb(body.collision.min.to_array(), body.collision.max.to_array()),
                state: ObservedState::Inactive { reason: Cow::Borrowed("intangible") },
            });
            continue;
        }
        for (n, volume) in body.hurtboxes.iter().enumerate() {
            let mut roles = vec![Cow::Borrowed("hurt")];
            roles.push(Cow::Borrowed(body.hurtbox_source.as_str()));
            if cut {
                roles.push(Cow::Borrowed("portal_cut"));
            }
            out.push(GeometryObservation {
                key: format!("hurt {} {n}", name(body.body)),
                roles,
                shape: shape(volume),
                state: whole_state(cut, body.hurt_refusal.as_deref()),
            });
        }
        if let Some(pieces) = &body.hurt_pieces {
            out.extend(observed_pieces(pieces, &format!("hurt {}", name(body.body)), "hurt"));
        }
    }
    out
}

fn strike_volumes(
    query: In<ObservationQuery>,
    strikes: Option<Res<CombatStrikesView>>,
    roots: Query<&LiveRoomInstance>,
    live: LiveRooms,
    names: Query<&SimId>,
) -> Vec<GeometryObservation> {
    let room = observation_room(&query, &roots, &live);
    let name = |entity: Entity| names.get(entity).map_or_else(|_| format!("{entity}"), |id| id.as_str().to_owned());
    let mut out = Vec::new();
    for strike in strikes.iter().flat_map(|view| view.strikes.iter()).filter(|strike| {
        room.is_none() || live.stamped(strike.strike).or_else(|| live.of(strike.owner)) == room
    }) {
        let mut roles = vec![Cow::Borrowed("hit")];
        if strike.pieces.is_some() {
            roles.push(Cow::Borrowed("portal_cut"));
        }
        let key = format!("hit {} of {} (dmg {})", name(strike.strike), name(strike.owner), strike.damage);
        if let Some(pieces) = &strike.pieces {
            out.extend(observed_pieces(pieces, &key, "hit"));
        }
        out.push(GeometryObservation {
            key,
            roles,
            shape: shape(&strike.volume),
            state: whole_state(strike.pieces.is_some(), strike.geometry_refusal.as_deref()),
        });
    }
    out
}

fn observation_room(
    query: &ObservationQuery, roots: &Query<&LiveRoomInstance>, live: &LiveRooms,
) -> Option<LiveRoomInstance> {
    match (query.room, query.subject) {
        (Some(root), _) => roots.get(root).ok().copied(),
        (None, Some(subject)) => live.of(subject),
        (None, None) => None,
    }
}

/// A volume a portal pair cuts is tested by its pieces, not whole.
fn whole_state(cut: bool, refusal: Option<&str>) -> ObservedState {
    if let Some(reason) = refusal {
        ObservedState::Inactive { reason: format!("geometry refused: {reason}").into() }
    } else if cut {
        ObservedState::Inactive { reason: Cow::Borrowed("cut by a portal pair: combat tests its pieces") }
    } else {
        ObservedState::Active
    }
}

/// Each piece of a cut volume where combat reaches it. A piece the cut left
/// empty has no region and is not listed.
pub(crate) fn observed_pieces(pieces: &[ae::frame::thread::VolumePiece], owner: &str, role: &'static str) -> Vec<GeometryObservation> {
    pieces
        .iter()
        .enumerate()
        .filter_map(|(n, piece)| {
            if piece.is_empty() { return None; }
            let mut roles = vec![Cow::Borrowed(role), Cow::Borrowed("material_piece")];
            if pieces.len() > 1 || piece.is_carried() || !piece.source_bounds().is_empty() {
                roles.push(Cow::Borrowed("portal_piece"));
            }
            if piece.is_carried() {
                roles.push(Cow::Borrowed("portal_carried"));
            }
            Some(GeometryObservation {
                key: format!("{owner} piece {n}"),
                roles,
                shape: ObservedShape::Clipped {
                    primitive: Box::new(shape(piece.source())),
                    planes: piece.source_bounds().iter().map(|plane| ObservedPlane {
                        inward: plane.inward.to_array(), offset: plane.offset,
                    }).collect(),
                    transform: piece.transform().affine_rows(),
                    path: piece.path.clone(),
                },
                state: ObservedState::Active,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_geometry_observation::{observe_all, ObserverAnswer};

    /// A body a portal pair cuts is observed by its pieces: each piece active
    /// where combat reaches it, the carried one marked so, and the whole
    /// volume beside them inactive, since combat does not test it whole.
    #[test]
    fn a_cut_body_is_observed_by_the_pieces_combat_tests() {
        let mut app = App::new();
        install(&mut app);
        use ae::frame::{PortalAperture, PortalFrame};
        use ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry;

        let pos = ae::Vec2::new(0.0, -5.0);
        let half = ae::Vec2::new(9.0, 10.0);
        let body = app.world_mut().spawn((
            ae::CenteredAabb::from_center_size(pos, half * 2.0),
            ae::BodyKinematics { pos, canonical_size: half * 2.0, ..Default::default() },
            ambition_characters::actor::BodyCombat::default(),
            ambition_combat::components::DamageableVolumes::body_box(half),
        )).id();
        let mut portals = BodyGeometry::default();
        portals.add_pair(None, (
            PortalAperture { frame: PortalFrame::fixed(ae::Vec2::ZERO, ae::Vec2::NEG_Y), half_length: 40.0 },
            PortalAperture { frame: PortalFrame::fixed(ae::Vec2::new(500.0, -200.0), ae::Vec2::Y), half_length: 40.0 },
        ), ambition_platformer2d_core::frame::MapConvention::Reflection);
        app.insert_resource(portals);
        let layers = observe_all(app.world_mut(), ObservationQuery { room: None, subject: None }, |name| name == "combat.hurt");
        let ObserverAnswer::Observed { geometry } = &layers[0].answer else { panic!("{layers:?}") };
        let pieces: Vec<_> = geometry.iter().filter(|seen| seen.roles.iter().any(|role| role == "portal_piece")).collect();
        assert_eq!(pieces.len(), 2, "both pieces are listed: {geometry:?}");
        assert!(pieces.iter().all(|piece| piece.state == ObservedState::Active), "{pieces:?}");
        let carried: Vec<_> = pieces.iter().filter(|seen| seen.roles.iter().any(|role| role == "portal_carried")).collect();
        assert_eq!(carried.len(), 1, "the far piece is the carried one: {pieces:?}");
        let ObservedShape::Clipped { primitive, transform, path, .. } = &carried[0].shape else { panic!("a piece retains its source: {carried:?}") };
        assert_eq!(**primitive, shape(&ae::CombatVolume::aabb(ae::Aabb::new(ae::Vec2::ZERO, half))));
        assert_ne!(*transform, ae::frame::Sim2::IDENTITY.affine_rows());
        assert_eq!(path.len(), 1);
        let whole = geometry.iter().find(|seen| seen.key == format!("hurt {body} 0")).expect("the whole volume is listed");
        assert!(matches!(whole.state, ObservedState::Inactive { .. }), "the whole volume is not what combat tests: {whole:?}");
    }
    #[test]
    fn a_scaled_portal_cap_keeps_its_circle_and_exact_source_planes() {
        use ae::frame::{PortalAperture, PortalFrame};
        use ae::frame::thread::{MaterialPrimitive, PieceBudget, PortalLink, partition};
        let enter = PortalAperture { frame: PortalFrame::fixed(ae::Vec2::ZERO, ae::Vec2::NEG_Y), half_length: 40.0 };
        let exit = PortalAperture { frame: PortalFrame::fixed(ae::Vec2::new(500.0, -200.0), ae::Vec2::Y), half_length: 20.0 };
        let circle = ae::CombatVolume::Circle { center: ae::Vec2::ZERO, radius: 20.0 };
        let parts = partition(MaterialPrimitive::world(&circle), ae::Vec2::new(0.0, -10.0),
            &PortalLink::both_ways(0, (enter, exit), ambition_platformer2d_core::frame::MapConvention::Reflection), None, PieceBudget::COMPOSED).unwrap();
        let reported = observed_pieces(&parts, "circle", "hurt");
        let part = parts.iter().find(|part| part.is_carried()).unwrap();
        let report = reported.iter().find(|report| report.roles.iter().any(|role| role == "portal_carried")).unwrap();
        let ObservedShape::Clipped { primitive, planes, transform, path } = &report.shape else { panic!("{report:?}") };
        assert_eq!(**primitive, shape(&circle));
        assert!(!planes.is_empty());
        assert_eq!(planes.len(), part.source_bounds().len());
        for (plane, source) in planes.iter().zip(part.source_bounds()) {
            assert_eq!(plane.inward, source.inward.to_array());
            assert_eq!(plane.offset, source.offset);
        }
        assert_eq!(*transform, part.transform().affine_rows());
        assert_eq!(path, &part.path);
        assert!(!part.meets(&ae::frame::thread::VolumePiece::whole(ae::CombatVolume::circle(ae::Vec2::new(509.0, -191.0), 1.0))));
    }

    #[test]
    fn an_unstamped_strike_uses_its_owners_room_in_a_two_room_world() {
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, RoomInstanceRoot};
        let mut app = App::new();
        install(&mut app);
        let rooms = [LiveRoomInstance::ACTIVATION, LiveRoomInstance::ACTIVATION.next()];
        let roots = rooms.map(|room| app.world_mut().spawn((RoomInstanceRoot, room)).id());
        let owners = rooms.map(|room| app.world_mut().spawn(InRoomInstance(room)).id());
        let strikes = owners.map(|owner| {
            let strike = app.world_mut().spawn_empty().id();
            crate::CombatStrikeGeometryView {
                volume: ae::CombatVolume::circle(ae::Vec2::ZERO, 10.0),
                pieces: None, geometry_refusal: None, strike, owner, damage: 1,
                active_phase: None,
                anchored_to_body: true, depicted_by_owner: false, ray: None, hit: vec![],
            }
        });
        app.insert_resource(CombatStrikesView { strikes: strikes.to_vec() });
        for (n, root) in roots.into_iter().enumerate() {
            let layers = observe_all(app.world_mut(), ObservationQuery { room: Some(root), subject: Some(owners[n]) }, |name| name == "combat.strikes");
            let ObserverAnswer::Observed { geometry } = &layers[0].answer else { panic!("{layers:?}") };
            assert_eq!(geometry.len(), 1, "a strike belongs only to its owner's room: {geometry:?}");
            assert!(geometry[0].key.contains(&format!("of {}", owners[n])));
        }

        app.world_mut().entity_mut(strikes[0].strike).insert(InRoomInstance(rooms[1]));
        app.world_mut().despawn(owners[0]);
        for (n, root) in roots.into_iter().enumerate() {
            let layers = observe_all(app.world_mut(), ObservationQuery { room: Some(root), subject: None }, |name| name == "combat.strikes");
            let ObserverAnswer::Observed { geometry } = &layers[0].answer else { panic!("{layers:?}") };
            assert_eq!(geometry.len(), n * 2, "the stamped strike stays in its emission room");
        }
    }

}
