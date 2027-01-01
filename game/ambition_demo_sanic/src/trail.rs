//! Dust where Sanic's speed shows: a puff at his feet while he runs, a spray
//! of it when he skids.
//!
//! Presentation only: it reads the facts the movement publishes
//! (`BodyMotionFacts::running`, `::skidding`) and writes bursts through the
//! engine's particle seam. It keeps no state of the simulation.

use bevy::prelude::*;

use ambition_platformer2d::self as ae;

/// What a body leaves this tick: how often, how many particles, how fast
/// they go, their colour (`effects` in his rules file). `None` when it leaves
/// none.
fn dust_of(effects: &crate::rules::Effects, facts: &ae::actor::BodyMotionFacts) -> Option<(f32, u32, f32, [f32; 4])> {
    let puffs = if facts.skidding {
        effects.skid_dust
    } else if facts.running {
        effects.run_dust
    } else {
        return None;
    };
    Some((puffs.period_s, puffs.count, puffs.speed, puffs.color))
}

/// Leave dust at the feet of the controlled body while it runs or skids.
pub fn emit_speed_dust(
    time: Res<ambition_platformer2d::sim::WorldTime>,
    subject: Option<Res<ambition_platformer2d::actor::ControlledSubject>>,
    mut since: Local<f32>,
    bodies: Query<(&ae::actor::BodyMotionFacts, &ae::actor::BodyKinematics)>,
    rooms: ambition_platformer2d::session::LiveRooms,
    mut vfx: ambition_platformer2d::effects::VfxWriter,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let body = subject.and_then(|subject| subject.0);
    let Some((body, (facts, kin))) =
        body.and_then(|body| bodies.get(body).ok().map(|found| (body, found)))
    else {
        *since = 0.0;
        return;
    };
    let Some((period, count, speed, color)) = dust_of(&crate::rules::sanic_rules(&packs).effects, facts) else {
        *since = 0.0;
        return;
    };
    *since += time.sim_dt();
    if *since < period {
        return;
    }
    *since -= period;
    // At his feet, a little behind the way he goes.
    let behind = if kin.vel.x.abs() > 1.0 {
        -kin.vel.x.signum()
    } else {
        0.0
    };
    vfx.for_room(rooms.of(body))
        .write(ambition_platformer2d::effects::VfxMessage::Burst {
            pos: ae::observation::Vec2::new(
                kin.pos.x + behind * kin.size().x * 0.4,
                kin.pos.y + kin.size().y * 0.45,
            ),
            count,
            speed,
            color,
            kind: ambition_platformer2d::effects::ParticleKind::Dust,
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A skid is a spray and a run is a puff; a body that does neither
    /// leaves nothing, and a skid wins over a run.
    #[test]
    fn a_skid_sprays_a_run_puffs_and_a_walk_leaves_nothing() {
        let facts = |running, skidding| ae::actor::BodyMotionFacts {
            running,
            skidding,
            ..Default::default()
        };
        let rules = crate::rules::sanic_rules_of(crate::pack::PACK.prepared());
        let effects = &rules.effects;
        assert_eq!(dust_of(effects, &facts(false, false)), None);
        let run = dust_of(effects, &facts(true, false)).expect("a run leaves dust");
        let skid = dust_of(effects, &facts(true, true)).expect("a skid leaves dust");
        assert!(
            skid.1 > run.1 && skid.0 < run.0,
            "a skid is more dust, more often: {skid:?} against {run:?}"
        );
        // Each is the rules file's row.
        let row = |puffs: crate::rules::Puffs| (puffs.period_s, puffs.count, puffs.speed, puffs.color);
        assert_eq!(run, row(effects.run_dust), "the run's puff is not the file's");
        assert_eq!(skid, row(effects.skid_dust), "the skid's spray is not the file's");
    }
}
