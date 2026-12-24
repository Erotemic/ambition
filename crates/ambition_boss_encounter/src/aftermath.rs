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
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_vfx::vfx::{AttackMarks, ParticleKind, VfxMessage, VfxWriter};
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
    bosses: Query<(Entity, &SimId, &BossEncounter), With<BossConfig>>,
    shots: ShotsInFlight,
    minions: Query<
        (Entity, &SpawnOrigin, &BodyKinematics, Option<&ActorFaction>),
        (With<BodyHealth>, Without<BossConfig>, Without<Limb>),
    >,
    marks: Option<ResMut<AttackMarks>>,
    rooms: LiveRooms,
    mut vfx: VfxWriter,
) {
    let mut puff = |body: Entity, pos: Vec2, count: u32, kind: ParticleKind, color: [f32; 4]| {
        vfx.for_room(rooms.of(body)).write(VfxMessage::Burst { pos, count: count as _, speed: 150.0, color, kind });
    };
    if let Some(mut marks) = marks {
        let warns = |owner: Entity| bosses.get(owner).is_ok_and(|(.., status)| falling(status));
        if marks.0.iter().any(|mark| warns(mark.key.owner)) {
            marks.0.retain(|mark| !warns(mark.key.owner));
        }
    }
    for (boss, id, _) in bosses.iter().filter(|(.., status)| falling(status)) {
        let mut gone: Vec<_> = shots.iter().filter(|(_, owner, _)| owner.0 == boss).map(|(shot, _, kin)| (shot, kin.pos)).collect();
        gone.sort_by_key(|(shot, _)| *shot);
        for (shot, pos) in gone {
            puff(shot, pos, 5, ParticleKind::Spark, [1.0, 0.92, 0.72, 0.8]);
            commands.entity(shot).despawn();
        }
        let mut gone: Vec<_> = minions
            .iter()
            .filter(|(_, origin, _, side)| {
                matches!(origin, SpawnOrigin::Dynamic { parent, .. } if parent == id)
                    && !matches!(side, Some(ActorFaction::Player))
            })
            .map(|(minion, _, kin, _)| (minion, kin.pos))
            .collect();
        gone.sort_by_key(|(minion, _)| *minion);
        for (minion, pos) in gone {
            puff(minion, pos, 14, ParticleKind::Dust, [0.86, 0.84, 0.9, 0.8]);
            commands.entity(minion).despawn();
        }
    }
}
