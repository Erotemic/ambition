//! Portals a generator opened do not outlive it.
//!
//! Keeps the "a generator's portals close when it is gone" policy out of the
//! portal core. Authored, scripted, and moving portals do not use it.

use bevy::prelude::*;

use super::generator::PortalGenerator;
use super::gun_projectile::PortalShot;
use super::types::PlacedPortal;

/// Run condition of [`despawn_orphaned_portals`]: there is a portal or a
/// shot that a generator's leaving could orphan.
pub fn a_portal_or_shot_exists(
    portals: Query<(), With<PlacedPortal>>,
    shots: Query<(), With<PortalShot>>,
) -> bool {
    !portals.is_empty() || !shots.is_empty()
}

/// A generator's portals must not outlive it: despawn the generator-pair
/// portals plus in-flight shots whose PAIR no longer has a
/// [`PortalGenerator`]. What a generator is (a gun in a hand, a gun lying on
/// the floor, a turret) is the host's; any one of them keeps its pair open.
///
/// Checked for each pair in each live room, because a pair links only inside
/// its room ([`crate::rooms`]): a generator of a different pair, or of the
/// same pair in another room, does not keep these portals open.
pub fn despawn_orphaned_portals(
    mut commands: Commands,
    generators: Query<(Entity, &PortalGenerator)>,
    portals: Query<(Entity, &PlacedPortal)>,
    shots: Query<(Entity, &PortalShot)>,
    rooms: crate::PortalRooms,
) {
    // Every pair with a generator, in the room of that generator.
    let live: std::collections::HashSet<(crate::rooms::PortalRoom, u8)> =
        generators.iter().map(|(entity, generator)| (rooms.of(entity), generator.pair())).collect();
    let orphaned = |entity: Entity, channel: &crate::PortalChannel| match channel {
        crate::PortalChannel::Gun(color) => !live.contains(&(rooms.of(entity), color.pair())),
        // Authored pairs are not generator-owned and never orphaned.
        crate::PortalChannel::Authored(_) => false,
    };
    for (entity, portal) in &portals {
        if orphaned(entity, &portal.channel) {
            commands.entity(entity).despawn();
        }
    }
    for (entity, shot) in &shots {
        if orphaned(entity, &shot.channel) {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{PortalChannel, PortalChannelColor, PortalGunColor};

    fn floor_portal(channel: PortalChannel, x: f32) -> PlacedPortal {
        PlacedPortal::fixed(
            channel,
            Vec2::new(x, 300.0),
            Vec2::new(0.0, -1.0),
            crate::PORTAL_OPENING_HALF,
        ).unwrap()
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_systems(Update, despawn_orphaned_portals);
        app
    }

    fn live_channels(app: &mut App) -> Vec<PortalChannel> {
        let mut q = app.world_mut().query::<&PlacedPortal>();
        let mut channels: Vec<PortalChannel> = q.iter(app.world()).map(|p| p.channel).collect();
        channels.sort_by_key(|c| format!("{c:?}"));
        channels
    }

    /// Removing the only generator of one pair clears that pair's portals, even
    /// if a generator of another pair remains.
    #[test]
    fn losing_one_generators_pair_does_not_strand_its_portals_or_touch_anothers() {
        let mut app = app();
        let mine = PortalChannel::Gun(PortalGunColor::for_pair(3));
        let theirs = PortalChannel::Gun(PortalGunColor::for_pair(0));
        app.world_mut().spawn(floor_portal(mine, 100.0));
        app.world_mut().spawn(floor_portal(theirs, 200.0));
        // Only the pair-0 generator is still in the world.
        app.world_mut().spawn(PortalGenerator::for_pair(0));

        app.update();

        assert_eq!(
            live_channels(&mut app),
            vec![theirs],
            "pair 3's portals outlived the only generator that could have made them, \
             or pair 0's were taken with them"
        );
    }

    /// Two live rooms each have a pair 0. The generator of one room leaves: its
    /// portals close, and the other room keeps its own.
    #[test]
    fn a_generator_does_not_keep_the_same_pair_open_in_another_room() {
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
        let mut app = app();
        let (here, there) = (LiveRoomInstance::ACTIVATION, LiveRoomInstance::ACTIVATION.next());
        for room in [here, there] {
            app.world_mut().spawn((RoomInstanceRoot, room));
        }
        let pair = PortalChannel::Gun(PortalGunColor::for_pair(0));
        let left = app.world_mut().spawn((floor_portal(pair, 100.0), InRoomInstance(here))).id();
        let kept = app.world_mut().spawn((floor_portal(pair, 100.0), InRoomInstance(there))).id();
        app.world_mut().spawn((PortalGenerator::for_pair(0), InRoomInstance(there)));

        app.update();

        assert!(app.world().get_entity(left).is_err(), "a generator of another room kept the pair open");
        assert!(app.world().get_entity(kept).is_ok(), "a pair lost its portals beside its own generator");
    }

    /// Authored pairs are not generator-owned, and a world with no generator
    /// at all keeps them.
    #[test]
    fn an_authored_pair_is_never_orphaned_by_a_missing_generator() {
        let mut app = app();
        let authored = PortalChannel::Authored(PortalChannelColor::Purple);
        let gun = PortalChannel::Gun(PortalGunColor::BLUE);
        app.world_mut().spawn(floor_portal(authored, 100.0));
        app.world_mut().spawn(floor_portal(gun, 200.0));
        // No generator anywhere.

        app.update();

        assert_eq!(
            live_channels(&mut app),
            vec![authored],
            "an authored portal was despawned with the generator pairs, or a \
             generator pair survived with no generator"
        );
    }
}
