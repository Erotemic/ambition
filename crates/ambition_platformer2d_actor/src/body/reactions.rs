//! Body reaction clocks for every controller and body role.

use ambition_characters::actor::{BodyActionStep, BodyCombat};
use ambition_platformer2d_core::BodyKinematics;
use ambition_time::{ClockDilation, ProperTimeScale, WorldTime};
use bevy::prelude::*;

/// Advance each body's recovery before control acceptance and body execution.
/// Hitstop uses the unscaled step so a freeze cannot stop its own expiry.
/// Recovery runs on the clock the body's actions run on: its proper time,
/// slowed by any gameplay [`ClockDilation`], at its room's pace. The move,
/// pose and travel consumers use that same clock.
///
/// It also resolves the step's action share ([`BodyActionStep`]) from the
/// timers as they stand BEFORE they decay, which is the only cut that still
/// knows how much of this step the freeze held.
pub fn advance_body_reactions(
    time: Res<WorldTime>,
    mut commands: Commands,
    mut bodies: Query<
        (
            bevy::prelude::Entity,
            &mut BodyCombat,
            Option<&ProperTimeScale>,
            Option<&ClockDilation>,
            Option<&mut BodyActionStep>,
        ),
        With<BodyKinematics>,
    >,
    // A connect's room holds its bodies' recovery too (ISL-1b).
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
) {
    let room_scale = freeze.for_bodies();
    for (entity, mut combat, scale, dilation, step) in &mut bodies {
        let proper_dt = time.entity_dt(ProperTimeScale::dilated(scale, dilation)) * room_scale(entity);
        let resolved = BodyActionStep { released: combat.released_action_share(proper_dt, time.wall_dt()) };
        match step {
            Some(mut step) => {
                step.set_if_neq(resolved);
            }
            None => {
                commands.entity(entity).insert(resolved);
            }
        }
        combat.decay_reaction_timers(proper_dt, time.wall_dt());
    }
}

#[cfg(test)]
mod tests {
    use ambition_characters::actor::{BodyCombat, BodyHealth, Health};
    use ambition_characters::control::{DrivingParticipant, PlayerSlot};
    use ambition_combat::components::{
        ActorDisposition, ActorIdentity, ActorTarget, BossPhase, CenteredAabb,
    };
    use ambition_platformer2d_core::{movement::MotionModel, BodyKinematics, Vec2};
    use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;
    use ambition_platformer2d_shared_tangle::markers::PlayerEntity;
    use ambition_time::{ProperTimeScale, WorldTime};
    use bevy::prelude::*;

    fn app(sim_dt: f32) -> App {
        let mut app = App::new();
        app.insert_resource(WorldTime::new(0.1, sim_dt));
        app.add_systems(Update, super::advance_body_reactions);
        app
    }

    fn bodies(app: &mut App, scale: Option<f32>) -> [Entity; 3] {
        let bodies = std::array::from_fn(|_| {
            let body = app
                .world_mut()
                .spawn((
                    BodyKinematics { material: Default::default(),
                        pos: Vec2::ZERO,
                        vel: Vec2::ZERO,
                        canonical_size: Vec2::splat(16.0),
                        facing: 1.0,
                    },
                    BodyCombat {
                        damage_invuln_timer: 1.0,
                        hitstun_timer: 1.0,
                        hitstop_timer: 1.0,
                        ..Default::default()
                    },
                ))
                .id();
            if let Some(scale) = scale {
                app.world_mut()
                    .entity_mut(body)
                    .insert(ProperTimeScale(scale));
            }
            body
        });
        app.world_mut()
            .entity_mut(bodies[0])
            .insert((PlayerEntity, DrivingParticipant(PlayerSlot::PRIMARY)));
        app.world_mut().entity_mut(bodies[1]).insert((
            FeatureSimEntity,
            ActorIdentity::new("actor", "Actor"),
            ActorDisposition::Hostile,
            ActorTarget::default(),
            CenteredAabb::new(Vec2::ZERO, Vec2::splat(8.0)),
            MotionModel::default(),
        ));
        app.world_mut().entity_mut(bodies[2]).insert((
            FeatureSimEntity,
            BodyHealth::new(Health::new(3)),
            BossPhase::Active,
        ));
        bodies
    }

    #[test]
    fn reaction_clocks_follow_body_time_across_roles_and_driver_handoffs() {
        for scale in [None, Some(0.5), Some(2.0)] {
            let mut app = app(0.025);
            let bodies = bodies(&mut app, scale);
            app.update();
            let dt = 0.025 * scale.unwrap_or(1.0);
            for body in bodies {
                let combat = app.world().get::<BodyCombat>(body).unwrap();
                // Frozen: the hit's stun waits for its freeze to end
                // (`BodyCombat::decay_reaction_timers`); the invulnerability
                // is the recovery clock that runs on body time meanwhile.
                assert_eq!(combat.hitstun_timer, 1.0, "{body:?}: the stun ran during the freeze");
                assert!(
                    (combat.damage_invuln_timer - (1.0 - dt)).abs() < 1e-6,
                    "{body:?}: wrong recovery clock"
                );
                assert!(
                    (combat.hitstop_timer - 0.9).abs() < 1e-6,
                    "{body:?}: freeze expiry stopped with body time"
                );
            }
            app.world_mut()
                .entity_mut(bodies[0])
                .remove::<DrivingParticipant>();
            app.world_mut()
                .entity_mut(bodies[1])
                .insert(DrivingParticipant(PlayerSlot::PRIMARY));
            app.update();
            for body in bodies {
                let combat = app.world().get::<BodyCombat>(body).unwrap();
                assert_eq!(combat.hitstun_timer, 1.0);
                assert!((combat.damage_invuln_timer - (1.0 - 2.0 * dt)).abs() < 1e-6);
                assert!((combat.hitstop_timer - 0.8).abs() < 1e-6);
            }
        }
    }

    /// Paralysis is proper time, so a dilated body spends it at its dilated
    /// rate and its actions stay held until it is spent. Hitstop is the
    /// control: its expiry is unscaled, and both its held part and the step
    /// scale together, so its released share is the same at any dilation.
    #[test]
    fn a_dilated_body_stays_paralysed_while_its_slow_clock_has_not_spent_it() {
        use ambition_characters::actor::BodyActionStep;
        use ambition_time::ClockDilation;
        let step = 1.0 / 60.0;
        let cases = [
            // dilation, paralysis, hitstop -> paralysis left, released share
            (None, 0.008, 0.0, 0.0, 1.0 - 0.008 / step),
            (Some(0.35), 0.008, 0.0, 0.008 - 0.35 * step, 0.0),
            (Some(0.35), 0.0, 0.008, 0.0, 1.0 - 0.008 / step),
        ];
        for (dilation, paralysis, hitstop, left, share) in cases {
            let mut app = app(step);
            app.insert_resource(WorldTime::new(step, step));
            let body = app
                .world_mut()
                .spawn((
                    BodyKinematics { material: Default::default(),
                        pos: Vec2::ZERO,
                        vel: Vec2::ZERO,
                        canonical_size: Vec2::splat(16.0),
                        facing: 1.0,
                    },
                    BodyCombat { paralysis_timer: paralysis, hitstop_timer: hitstop, ..Default::default() },
                ))
                .id();
            if let Some(dilation) = dilation {
                app.world_mut().entity_mut(body).insert(ClockDilation(dilation));
            }
            app.update();
            let combat = app.world().get::<BodyCombat>(body).unwrap();
            let released = app.world().get::<BodyActionStep>(body).unwrap().released;
            let case = format!("dilation {dilation:?}, paralysis {paralysis}, hitstop {hitstop}");
            assert!((combat.paralysis_timer - left).abs() < 1e-5, "{case}: paralysis left {}", combat.paralysis_timer);
            assert!((released - share).abs() < 1e-4, "{case}: released share {released}");
            assert_eq!(combat.hitstop_timer, 0.0, "{case}: the hitstop expiry is unscaled");
        }
    }

    /// Body time, gameplay dilation and a room's own pace multiply once each:
    /// at a proper rate of 2 and dilation 0.5, a body in a room paced at 0.5
    /// spends half a step of paralysis, and the same body in the other room
    /// a whole step.
    #[test]
    fn a_rooms_pace_and_a_bodys_dilation_each_apply_once() {
        use ambition_platformer2d_shared_tangle::lifecycle::{
            InRoomInstance, LiveRoomInstance, RoomInstanceRoot, RoomPace,
        };
        use ambition_time::{ClockDilation, SimTick};
        let step = 1.0 / 60.0;
        let (paced, free) = (LiveRoomInstance::from_ordinal(1), LiveRoomInstance::from_ordinal(2));
        let mut app = app(step);
        app.insert_resource(WorldTime::new(step, step));
        app.insert_resource(SimTick(10));
        app.world_mut().spawn((RoomInstanceRoot, paced, RoomPace { held_until: 0, clock_scale: 0.5 }));
        app.world_mut().spawn((RoomInstanceRoot, free));
        let body = |app: &mut App, room| {
            app.world_mut()
                .spawn((
                    BodyKinematics { material: Default::default(),
                        pos: Vec2::ZERO,
                        vel: Vec2::ZERO,
                        canonical_size: Vec2::splat(16.0),
                        facing: 1.0,
                    },
                    BodyCombat { paralysis_timer: 1.0, ..Default::default() },
                    ProperTimeScale(2.0),
                    ClockDilation(0.5),
                    InRoomInstance(room),
                ))
                .id()
        };
        let (slow, plain) = (body(&mut app, paced), body(&mut app, free));
        app.update();
        let left = |body| app.world().get::<BodyCombat>(body).unwrap().paralysis_timer;
        assert!((left(slow) - (1.0 - 0.5 * step)).abs() < 1e-6, "paced room: {}", left(slow));
        assert!((left(plain) - (1.0 - step)).abs() < 1e-6, "other room: {}", left(plain));
    }

    #[test]
    fn a_stopped_simulation_preserves_recovery_but_expires_every_bodys_hitstop() {
        let mut app = app(0.0);
        let bodies = bodies(&mut app, Some(0.5));
        for body in bodies {
            app.world_mut().entity_mut(body).insert(ambition_time::ClockDilation(0.35));
        }
        for _ in 0..11 {
            app.update();
        }
        for body in bodies {
            let combat = app.world().get::<BodyCombat>(body).unwrap();
            assert_eq!(combat.hitstun_timer, 1.0);
            assert_eq!(combat.damage_invuln_timer, 1.0);
            assert_eq!(combat.hitstop_timer, 0.0);
        }
    }
}
