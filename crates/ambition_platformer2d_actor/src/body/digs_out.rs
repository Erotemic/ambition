//! A dead body that digs itself out of the ground
//! ([`DigsOut`](ambition_characters::actor::DigsOut)).

use ambition_characters::actor::BodyCombat;
use ambition_characters::brain::Brain;
use ambition_combat::components::{DeathBeat, Grave, GravePhase};
use ambition_combat::death_rules::OutOfPlay;
use ambition_platformer2d_actor_spawn::body_seed::clusters::ActorClusterQueryData;
use ambition_platformer2d_core as ae;
use bevy::prelude::*;

/// Let the ground take each body that digs out, when it has lain long enough,
/// and bring it back to life where it lies when it has climbed out.
///
/// The ground does not take a body of an encounter, which waits for its last
/// enemy, one that left the world, one in water, or one with no floor under it.
///
/// The body is dead until it is up: nothing can hit it and its brain does not
/// run. It notices its foe again before it attacks.
///
/// A body that climbed out pays nothing for a later kill
/// (`DeathBeat::risen`). A new visit to the room starts fresh.
pub fn dig_out(
    mut bodies: Query<(
        &mut DeathBeat,
        &mut ae::movement::MotionModel,
        &mut BodyCombat,
        Option<&mut Brain>,
        Has<OutOfPlay>,
        ActorClusterQueryData,
    )>,
) {
    for (mut beat, mut motion, mut combat, brain, out_of_play, mut body) in &mut bodies {
        let Some(digs) = body.caps.digs_out.filter(|_| beat.since_s.is_some()) else {
            continue;
        };
        if beat.grave == Grave::Undecided && beat.has_lain(&digs) {
            let taken = body.ground.on_ground
                && !out_of_play
                && body.env_contact.water.is_none()
                && !body.identity.id.starts_with("encounter:");
            beat.grave = if taken { Grave::Takes } else { Grave::Refused };
        }
        if beat.grave_phase(&digs) != GravePhase::Up {
            continue;
        }
        beat.risen = true;
        let mut body = body.as_actor_mut();
        body.health.reset();
        let here = body.kin.pos;
        ambition_characters::actor::restart_body(
            &mut motion,
            &mut body.clusters_mut(),
            &mut combat,
            here,
            ae::ResetFacing::Keep,
            ae::DEFAULT_TUNING.air_jumps,
        );
        if let Some(mut brain) = brain {
            brain.forget_foe();
        }
    }
}
