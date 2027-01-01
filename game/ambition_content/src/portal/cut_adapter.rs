//! The portal cut (`portal.cut`, story mechanics SM14): a slash that opens
//! the selected end of the body's own pair where it cuts.
//!
//! The end lies across the cut and faces the body. It lies on the first
//! surface the cut meets, or in the air at the cut's reach. The generator's
//! toggle selects the other end, as for the portal gun, and the gun's rules
//! open it ([`open_gun_portals`]): an end that is opened again moves, and the
//! pair closes when the body leaves the room or is no generator.

use bevy::prelude::*;

use ambition_characters::brain::{ActionRequest, ActorActionMessage, SpecialActionSpec};
use ambition_entity_catalog::portal_cut::{PortalCutParams, PORTAL_CUT};
use ambition_platformer2d::platformer::lifecycle::{LiveRoomOf, SessionCommands};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::cast::raycast_surfaces;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use ambition_platformer2d_core::resources::ActorResources;
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
use ambition_portal2d::{open_gun_portals, GunPlacement, GunPortalOutcome, PlacedPortal, PortalGenerator, PortalRooms};

use super::shot_adapter::sound_portal_outcome;

/// How far in front of its surface an end lies, as a shot's does.
const SURFACE_LIFT: f32 = 2.0;

/// A surface this far past the reach still takes the end: an end in the air
/// just short of a surface, or a hair inside it, is no way for a body.
const SURFACE_MARGIN: f32 = 12.0;

/// Where a cut from `from` along the unit vector `along` opens its end: the
/// end's place and its normal. Return `None` if the opening cannot fit.
pub fn cut_place<W: ae::cast::SolidWorldQuery + ?Sized>(
    solids: &W,
    from: Vec2,
    along: Vec2,
    reach: f32,
    half_length: f32,
) -> Option<(Vec2, Vec2)> {
    let Some(hit) = raycast_surfaces(solids, from, along, reach + SURFACE_MARGIN, true) else {
        return Some((from + along * reach, -along));
    };
    let seat = ambition_portal2d::seat_on_surface(solids, hit, half_length)?;
    Some((seat + hit.normal * SURFACE_LIFT, hit.normal))
}

/// Open the end that each cut of this tick asks for.
///
/// A cut that completes a pair, or moves an end of one, pays its Mana by the
/// distance between the ends; a body that cannot pay, or an end that would
/// overlap another portal, opens nothing and pays nothing.
#[allow(clippy::type_complexity)]
pub fn open_cut_portals(
    mut actions: ReplayMessageReader<ActorActionMessage>,
    mut commands: SessionCommands,
    mut bodies: Query<(
        &ae::BodyKinematics,
        &ResolvedMotionFrame,
        &PortalGenerator,
        Option<&mut ActorResources>,
    )>,
    world: LiveRoomOf<ae::RoomGeometry>,
    portals: Query<(Entity, &PlacedPortal)>,
    rooms: PortalRooms,
    mut sfx: ambition_sfx::SfxWriter,
) {
    // The ends opened this tick: a second cut on one is the same end.
    let mut opened = Vec::new();
    for message in actions.read() {
        let ActionRequest::Special { spec: SpecialActionSpec::Special(key), params } = &message.request else {
            continue;
        };
        if key.as_str() != PORTAL_CUT {
            continue;
        }
        let params = match params.hydrate::<PortalCutParams>() {
            Ok(params) => params,
            Err(err) => {
                warn!("portal cut params did not hydrate: {err}");
                continue;
            }
        };
        let Ok((kin, frame, generator, mut bank)) = bodies.get_mut(message.actor) else {
            continue;
        };
        let (Some(geometry), Some(scope)) = (world.of(message.actor), commands.spawn_scope()) else {
            continue;
        };
        if !generator.active || !rooms.allows(message.actor) {
            continue;
        }
        let ahead = if kin.facing < 0.0 { -params.direction.0 } else { params.direction.0 };
        let along = ae::AccelerationFrame::new(frame.down())
            .to_world(Vec2::new(ahead, params.direction.1))
            .normalize_or_zero();
        if along == Vec2::ZERO {
            continue;
        }
        let Some((pos, normal)) = cut_place(&geometry.0, kin.pos, along, params.reach, params.half_length) else {
            sound_portal_outcome(&mut sfx, GunPortalOutcome::Refused { hit: kin.pos + along * params.reach });
            continue;
        };
        let (channel, room) = (generator.next_color.channel(), world.room_of(message.actor));
        if opened.contains(&(room, channel)) {
            continue;
        }
        let partner = generator.next_color.other().channel();
        let cost = params.mana.and_then(|mana| {
            portals
                .iter()
                .find(|(entity, portal)| portal.channel == partner && rooms.of(*entity) == room)
                .map(|(_, other)| mana.of(other.pos.distance(pos)))
        });
        let can_pay = cost.is_none_or(|cost| {
            ambition_platformer2d::abilities::mana::level(bank.as_deref()).is_some_and(|level| level.current >= cost)
        });
        let outcome = if can_pay {
            let placement =
                GunPlacement { channel, pos, normal, hit: pos, traveled: 0.0, half_length: params.half_length, room };
            open_gun_portals(&mut commands, scope, vec![placement], &portals, &rooms)
                .pop()
                .expect("one placement has one outcome")
        } else {
            GunPortalOutcome::Refused { hit: pos }
        };
        if let GunPortalOutcome::Opened { .. } = outcome {
            opened.push((room, channel));
            if let Some(cost) = cost {
                ambition_platformer2d::abilities::mana::spend(bank.as_deref_mut(), cost);
            }
        }
        sound_portal_outcome(&mut sfx, outcome);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Room {
        solids: Vec<ae::Aabb>,
        lines: Vec<(Vec2, Vec2)>,
    }

    impl ae::cast::SolidWorldQuery for Room {
        fn for_each_solid_aabb(&self, _: bool, visit: &mut dyn FnMut(ae::Aabb)) {
            self.solids.iter().for_each(|solid| visit(*solid));
        }
        fn for_each_line(&self, visit: &mut dyn FnMut(Vec2, Vec2)) {
            self.lines.iter().for_each(|(a, b)| visit(*a, *b));
        }
    }

    /// An end lies on a surface at the reach, whichever side of it rounding
    /// puts the surface, and in the air, facing the body, with none there.
    #[test]
    fn a_cut_opens_on_the_surface_it_meets_or_in_the_air() {
        let floor = |top: f32| Room {
            solids: vec![ae::Aabb { min: Vec2::new(0.0, top), max: Vec2::new(600.0, top + 60.0) }],
            lines: vec![],
        };
        let from = Vec2::new(100.0, 372.0);
        for top in [396.0, 399.9999, 400.0001, 404.0] {
            assert_eq!(cut_place(&floor(top), from, Vec2::Y, 28.0, 34.0), Some((Vec2::new(100.0, top - 2.0), -Vec2::Y)));
        }
        assert_eq!(cut_place(&floor(400.0), from, Vec2::X, 30.0, 34.0), Some((Vec2::new(130.0, 372.0), -Vec2::X)));
    }

    #[test]
    fn a_cut_fits_the_exposed_wall_across_tiles_but_stops_at_the_floor() {
        let tile = |top, bottom| ae::Aabb { min: Vec2::new(100., top), max: Vec2::new(120., bottom) };
        let floor = ae::Aabb { min: Vec2::new(0., 100.), max: Vec2::new(100., 120.) };
        let mut room = Room { solids: vec![tile(60., 120.), floor, tile(0., 60.)], lines: vec![] };
        let from = Vec2::new(80., 98.);
        let cut = |room: &Room| cut_place(room, from, Vec2::X, 28., 34.);
        assert_eq!(cut(&room), Some((Vec2::new(98., 66.), -Vec2::X)));
        room.solids.reverse();
        assert_eq!(cut(&room), Some((Vec2::new(98., 66.), -Vec2::X)));
        room.solids[0] = tile(0., 59.);
        assert_eq!(cut(&room), None, "the opening cannot span a gap");
    }

    #[test]
    fn a_line_too_short_for_the_opening_takes_no_end() {
        let line = |right: f32| Room { solids: vec![], lines: vec![(Vec2::new(80.0, 400.0), Vec2::new(right, 400.0))] };
        let from = Vec2::new(100.0, 376.0);
        assert_eq!(cut_place(&line(120.0), from, Vec2::Y, 28.0, 34.0), None);
        assert_eq!(cut_place(&line(300.0), from, Vec2::Y, 28.0, 34.0).map(|(at, _)| at), Some(Vec2::new(114.0, 398.0)));
    }
}
