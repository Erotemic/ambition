//! What a fallen boss leaves in the air: nothing that still fights.
//!
//! A player who has won is not hurt by the loser's last shot. As a boss's
//! death begins, its shots in flight go out, the lights of its warnings with
//! them, and the minions it called go in a puff. Its limbs stay (they fall with it), and so does what fights on
//! the player's side.

use ambition_characters::actor::limb::Limb;
use ambition_characters::actor::{ActorFaction, BodyHealth};
use ambition_combat::projectile_spawn::ShotsInFlight;
use ambition_platformer2d_core::{BodyKinematics, Vec2};
use ambition_platformer2d_shared_tangle::construction::SpawnOrigin;
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRooms};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_vfx::vfx::{AttackMarks, VfxMessage, VfxWriter};
use bevy::prelude::*;

use crate::{BossConfig, BossEncounter, BossEncounterPhase};

/// Seconds of the death (sim seconds) this looks for them: a shot or a minion
/// asked for on the tick of the killing blow is built on a later one.
const WINDOW_S: f32 = 0.5;

/// Whether this room saw the boss die just now. A corpse the room was built
/// with stays at zero seconds.
fn falling(status: &BossEncounter) -> bool {
    status.encounter.as_ref().is_some_and(|phases| {
        matches!(phases.phase, BossEncounterPhase::Death) && phases.phase_elapsed > 0.0 && phases.phase_elapsed <= WINDOW_S
    })
}

#[allow(clippy::type_complexity)]
pub(crate) fn clear_what_a_fallen_boss_sent(
    mut commands: Commands,
    bosses: Query<(Entity, &SimId, &BossEncounter, Option<&InRoomInstance>), With<BossConfig>>,
    shots: ShotsInFlight,
    minions: Query<
        (Entity, &SpawnOrigin, &BodyKinematics, Option<&ActorFaction>, Option<&InRoomInstance>),
        // One that a player drives is that player's body, and stays.
        (With<BodyHealth>, Without<BossConfig>, Without<Limb>, Without<ambition_characters::control::DrivingParticipant>),
    >,
    marks: Option<ResMut<AttackMarks>>,
    rooms: LiveRooms,
    mut vfx: VfxWriter,
) {
    let mut puff = |body: Entity, pos: Vec2, cue: ambition_vfx::ParticleCue| {
        vfx.for_room(rooms.of(body)).write(VfxMessage::Cue(ambition_vfx::CueAt::new(cue, pos)));
    };
    if let Some(mut marks) = marks {
        let warns = |owner: Entity| bosses.get(owner).is_ok_and(|(_, _, status, _)| falling(status));
        if marks.0.iter().any(|mark| warns(mark.key.owner)) {
            marks.0.retain(|mark| !warns(mark.key.owner));
        }
    }
    for (boss, id, _, room) in bosses.iter().filter(|(_, _, status, _)| falling(status)) {
        let mut gone: Vec<_> = shots.iter().filter(|(_, owner, _)| owner.0 == boss).map(|(shot, _, kin)| (shot, kin.pos)).collect();
        gone.sort_by_key(|(shot, _)| *shot);
        for (shot, pos) in gone {
            puff(shot, pos, ambition_vfx::ParticleCue::BossShotGone);
            commands.entity(shot).despawn();
        }
        let mut gone: Vec<_> = minions
            .iter()
            .filter(|(_, origin, _, side, at)| {
                crate::conduct::called_by((id, room), (origin, *at))
                    && !matches!(side, Some(ActorFaction::Player))
            })
            .map(|(minion, _, kin, ..)| (minion, kin.pos))
            .collect();
        gone.sort_by_key(|(minion, _)| *minion);
        for (minion, pos) in gone {
            puff(minion, pos, ambition_vfx::ParticleCue::BossMinionGone);
            commands.entity(minion).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a boss called goes with it, but not the body that a player drives.
    #[test]
    fn a_minion_that_a_player_drives_stays_when_its_boss_falls() {
        use ambition_characters::control::{DrivingParticipant, PlayerSlot};
        let mut app = App::new();
        app.add_message::<ambition_vfx::vfx::VfxInRoom>();
        app.add_systems(Update, clear_what_a_fallen_boss_sent);
        let mut status = crate::test_support::test_boss_status(100, BossEncounterPhase::Death);
        status.0.encounter.as_mut().expect("the fixture has phases").phase_elapsed = 0.1;
        let id = SimId::placement("boss");
        app.world_mut().spawn((id.clone(), crate::test_support::test_boss_config("boss", "Boss", "clockwork_warden"), status));
        let mut minion = |app: &mut App, serial: u64| {
            app.world_mut()
                .spawn((
                    SpawnOrigin::Dynamic { parent: id.clone(), sequence: serial },
                    BodyKinematics::default(),
                    BodyHealth::new(ambition_characters::actor::Health::new(3)),
                ))
                .id()
        };
        let (left, driven) = (minion(&mut app, 0), minion(&mut app, 1));
        app.world_mut().entity_mut(driven).insert(DrivingParticipant(PlayerSlot(0)));
        app.update();
        assert!(app.world().get_entity(left).is_err(), "control: a minion goes with its boss");
        assert!(app.world().get_entity(driven).is_ok(), "the player's body went with the boss");
    }

    /// Two live rooms of one definition have a boss with the same id. The
    /// fall of one takes only what stands in its own room.
    #[test]
    fn a_minion_in_another_room_stays_when_the_boss_of_that_name_falls() {
        use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
        let mut app = App::new();
        app.add_message::<ambition_vfx::vfx::VfxInRoom>();
        app.add_systems(Update, clear_what_a_fallen_boss_sent);
        let mut status = crate::test_support::test_boss_status(100, BossEncounterPhase::Death);
        status.0.encounter.as_mut().expect("the fixture has phases").phase_elapsed = 0.1;
        let id = SimId::placement("boss");
        let rooms = [1, 2].map(|n| InRoomInstance(LiveRoomInstance::from_ordinal(n)));
        app.world_mut().spawn((id.clone(), rooms[0], crate::test_support::test_boss_config("boss", "Boss", "clockwork_warden"), status));
        let minions = rooms.map(|room| {
            app.world_mut()
                .spawn((
                    room,
                    SpawnOrigin::Dynamic { parent: id.clone(), sequence: 0 },
                    BodyKinematics::default(),
                    BodyHealth::new(ambition_characters::actor::Health::new(3)),
                ))
                .id()
        });
        app.update();
        assert!(app.world().get_entity(minions[0]).is_err(), "control: a minion goes with its boss");
        assert!(app.world().get_entity(minions[1]).is_ok(), "the minion of the other room went too");
    }
}
