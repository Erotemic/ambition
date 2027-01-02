//! A flight along a drawn way: `smash.flight`.
//!
//! The move authors the way as points, and the body goes along it: the
//! automaton's spaceship, one cell at a time. The stick can turn the way, or
//! pick the side of a leg. The move authors its own gravity and its hits.
//!
//! The state is [`Flight`], on the body, and rollback state. It lives as long
//! as the use of the move that started it.

use ambition_platformer2d as engine;
use bevy::prelude::*;
use engine::characters::actor::BodyCombat;
use engine::characters::control::ActorControl;
use engine::characters::brain::{ActionRequest, ActorActionMessage, SpecialActionSpec};
use engine::combat::{
    hitbox::Hitbox,
    strike::{spawn_body_strike, DepictedByOwner, HitboxAnchor, HitboxExclusions, StrikeOrigin},
    moveset::{cancel_move_playback, MoveEnd, MovePlayback},
    technique::{NestedReferences, TechniqueDelivery, TechniqueOffer, TechniqueParams},
};
use engine::engine_core::{
    self as ae,
    replay_messages::ReplayMessageReader,
    snapshot::{DomainDeclaration, RollbackRegistrar, SessionRegistrar},
};
use engine::entity_catalog::smash_flight as catalog;
use engine::platformer::lifecycle::InRoomInstance;
use engine::vfx::{fx::FxId, vfx::VfxMessage, FxPose};

const OWNER: &str = "ambition_fighter_specials";
/// How far the stick must be tilted to pick a side.
const TILT: f32 = 0.3;

#[derive(Component, Clone, Debug)]
pub struct Flight {
    params: std::sync::Arc<catalog::FlightParams>,
    /// The use of the move that flies.
    instance: u32,
    leg: u32,
    /// Time on this leg.
    t: f32,
    /// Which way is ahead on this leg.
    side: f32,
    /// How far the whole way is turned, in radians.
    turn: f32,
    /// The time since the special was pressed, up to a second.
    pressed_s: f32,
}

impl Flight {
    fn checksum(&self) -> u64 {
        [self.instance, self.leg, self.t.to_bits(), self.side.to_bits(), self.turn.to_bits(), self.pressed_s.to_bits()]
            .iter()
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, value| (hash ^ u64::from(*value)).wrapping_mul(0x0000_0100_0000_01b3))
    }
}

/// The speed that a body had when its rise began, until it rises.
#[derive(Component, Clone, Debug)]
pub struct MomentumLift {
    params: std::sync::Arc<catalog::MomentumLiftParams>,
    instance: u32,
    wait_s: f32,
    speed: ae::Vec2,
}

impl MomentumLift {
    fn checksum(&self) -> u64 {
        [self.instance, self.wait_s.to_bits(), self.speed.x.to_bits(), self.speed.y.to_bits()]
            .iter()
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, value| (hash ^ u64::from(*value)).wrapping_mul(0x0000_0100_0000_01b3))
    }
}

/// A tank that a body burns while it holds the special.
#[derive(Component, Clone, Debug)]
pub struct Thrust {
    params: std::sync::Arc<catalog::ThrustParams>,
    instance: u32,
    burned_s: f32,
    hits: u32,
    /// The way that it flies now.
    way: ae::Vec2,
}

impl Thrust {
    fn checksum(&self) -> u64 {
        [self.instance, self.burned_s.to_bits(), self.hits, self.way.x.to_bits(), self.way.y.to_bits()]
            .iter()
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, value| (hash ^ u64::from(*value)).wrapping_mul(0x0000_0100_0000_01b3))
    }
}

/// This body has taken an upper way in the air, and has not landed since.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct AirWaySpent;

fn land(mut commands: Commands, bodies: Query<(Entity, &ae::BodyGroundState), With<AirWaySpent>>) {
    for (entity, ground) in &bodies {
        if ground.on_ground {
            commands.entity(entity).try_remove::<AirWaySpent>();
        }
    }
}

pub struct FlightDomain;

impl DomainDeclaration for FlightDomain {
    fn rollback_rows<R: RollbackRegistrar>(registrar: &mut R) {
        registrar.rollback_component_clone_checksum::<Flight>(
            OWNER,
            "specials.flight",
            "a flight along a drawn way: the use of the move, its leg, its time and its side",
            Flight::checksum,
        );
        registrar.rollback_component_clone_checksum::<MomentumLift>(
            OWNER,
            "specials.momentum_lift",
            "the speed that a body keeps for its rise, and the time until it rises",
            MomentumLift::checksum,
        );
        registrar.rollback_component_clone_checksum::<Thrust>(
            OWNER,
            "specials.thrust",
            "a tank that a body burns in its move: how long it has burned, and its hits",
            Thrust::checksum,
        );
        registrar.rollback_component_clone_checksum::<AirWaySpent>(
            OWNER,
            "specials.air_way_spent",
            "a body that has taken the upper way of a flight in the air and has not landed",
            |_| 1,
        );
    }

    fn session<S: SessionRegistrar>(_: &mut S) {}
}

pub(crate) fn install(app: &mut App) {
    use engine::platformer::schedule::{CombatSet, GameplayGated, SimScheduleExt};
    engine::engine::declare_domain_rows::<FlightDomain>(app);
    engine::platformer::lifecycle::declare_session::<FlightDomain>(app);
    engine::runtime::install_techniques(
        app,
        &[
            (
                catalog::FLIGHT,
                TechniqueOffer {
                    owner: "ambition_fighter_specials::flight",
                    params: TechniqueParams::Checked(catalog::check_flight_params),
                    references: NestedReferences::Effects(catalog::flight_effect_refs),
                    delivery: TechniqueDelivery::Action,
                },
            ),
            (
                catalog::THRUST,
                TechniqueOffer {
                    owner: "ambition_fighter_specials::flight",
                    params: TechniqueParams::Checked(catalog::check_thrust_params),
                    references: NestedReferences::None,
                    delivery: TechniqueDelivery::Action,
                },
            ),
            (
                catalog::MOMENTUM_LIFT,
                TechniqueOffer {
                    owner: "ambition_fighter_specials::flight",
                    params: TechniqueParams::Checked(catalog::check_momentum_lift_params),
                    references: NestedReferences::None,
                    delivery: TechniqueDelivery::Action,
                },
            ),
        ],
        take_off.in_set(CombatSet::Materialize).in_set(GameplayGated),
    );
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        fly.run_if(any_with_component::<Flight>)
            .after(take_off)
            .in_set(CombatSet::Materialize)
            .in_set(GameplayGated),
    );
    app.add_systems(
        sim,
        land.run_if(any_with_component::<AirWaySpent>)
            .before(take_off)
            .in_set(CombatSet::Materialize)
            .in_set(GameplayGated),
    );
    app.add_systems(
        sim,
        stop_blows_from_below
            .run_if(any_with_component::<Flight>)
            .after(fly)
            .in_set(CombatSet::Materialize)
            .in_set(GameplayGated),
    );
    app.add_systems(
        sim,
        show_the_kept_speed.in_set(CombatSet::Materialize).in_set(GameplayGated),
    );
    app.add_systems(
        sim,
        burn.run_if(any_with_component::<Thrust>)
            .after(fly)
            .in_set(CombatSet::Materialize)
            .in_set(GameplayGated),
    );
    app.add_systems(
        sim,
        lift.run_if(any_with_component::<MomentumLift>)
            .after(fly)
            .in_set(CombatSet::Materialize)
            .in_set(GameplayGated),
    );
}

/// The side to fly to when the head is against the underside of a floor whose edge is no farther than `reach`:
/// where the stick points, else the nearer edge.
fn round_the_edge(body: ae::Aabb, stick: f32, reach: f32, solids: impl Iterator<Item = ae::Aabb>) -> Option<f32> {
    let above = solids
        .filter(|solid| (solid.max.y - body.min.y).abs() < 3.0 && solid.min.x < body.max.x && solid.max.x > body.min.x)
        .reduce(|a, b| ae::Aabb { min: a.min.min(b.min), max: a.max.max(b.max) })?;
    let (left, right) = (body.max.x - above.min.x, above.max.x - body.min.x);
    let side = if stick.abs() > TILT { stick.signum() } else if left < right { -1.0 } else { 1.0 };
    (if side < 0.0 { left } else { right } <= reach).then_some(side)
}

/// The next way of a body that flies `way`, for `stick`.
fn steer(way: ae::Vec2, stick: ae::Vec2, params: &catalog::ThrustParams, dt: f32) -> ae::Vec2 {
    let asked = if stick.length() <= TILT {
        ae::Vec2::NEG_Y
    } else if stick.y > TILT {
        stick.normalize()
    } else {
        (stick.normalize() + ae::Vec2::NEG_Y * params.rises).normalize_or(ae::Vec2::NEG_Y)
    };
    if params.turn_deg_per_s <= 0.0 {
        return asked;
    }
    let most = params.turn_deg_per_s.to_radians() * dt;
    ae::Vec2::from_angle(way.angle_to(asked).clamp(-most, most)).rotate(way)
}

#[allow(clippy::type_complexity)]
fn burn(
    mut commands: Commands,
    time: Res<engine::time::WorldTime>,
    mut bodies: Query<(
        Entity,
        &mut Thrust,
        &mut ae::BodyKinematics,
        &ae::BodyMotionFacts,
        &ae::BodyGroundState,
        &ActorControl,
        Option<&InRoomInstance>,
        Option<&mut MovePlayback>,
        (&BodyCombat, &mut ae::MotionModel, &mut ae::BodyEffects),
    )>,
    mut vfx: engine::vfx::vfx::VfxWriter,
    collision: engine::world::collision::CollisionWorld,
) {
    let dt = time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    for (entity, mut tank, mut kin, facts, ground, control, room, playback, (combat, mut motion, mut effects)) in &mut bodies {
        let Some(mut playback) = playback.filter(|playback| playback.instance == tank.instance && !facts.tumbling) else {
            commands.entity(entity).try_remove::<Thrust>();
            continue;
        };
        if combat.hitstop_timer > 0.0 {
            continue;
        }
        let params = tank.params.clone();
        let burns = tank.burned_s < params.least_s || (control.0.special_held() && tank.burned_s < params.fuel_s);
        if !burns {
            // Down again before the tank is empty: the move is over.
            if ground.on_ground {
                cancel_move_playback(&mut commands, entity, &mut playback, MoveEnd::Interrupted);
                commands.entity(entity).try_remove::<Thrust>();
            }
            continue;
        }
        let stick = playback.recent_sticks[0];
        tank.way = steer(tank.way, stick, &params, dt);
        let solids = collision.room(room).and_then(|room| room.solids());
        let out = solids.as_deref().filter(|_| stick.y <= TILT).and_then(|world| {
            round_the_edge(kin.aabb(), stick.x, params.rounds_edge, world.blocks.iter().map(|block| block.aabb))
        });
        let way = out.map_or(tank.way, |side| ae::Vec2::new(side, -0.35).normalize());
        motion.steer(&mut kin, |_| way * params.speed);
        motion.set_gravity_modifier(&mut effects, 0.0, dt * 2.0);
        motion.hold_velocity(dt * 2.0);
        let marks = |t: f32| (t / params.every_s).floor();
        if tank.burned_s == 0.0 || marks(tank.burned_s + dt) > marks(tank.burned_s) {
            let nozzle = kin.pos - way * params.nozzle;
            if !params.vfx.is_empty() {
                vfx.for_room(room.map(|room| room.0)).write(VfxMessage::Effect {
                    pos: nozzle,
                    fx: FxId::new(&params.vfx),
                    scale: params.vfx_scale,
                    pose: FxPose { mirror: false, angle: ae::Vec2::NEG_Y.angle_to(way) },
                });
            }
            if tank.hits < params.hits {
                tank.hits += 1;
                let side = if nozzle.x < kin.pos.x { -1.0 } else { 1.0 };
                mark(&mut commands, entity, tank.instance, nozzle - way * params.half, side, (params.half, params.damage, params.knockback, 0.08));
            }
        }
        tank.burned_s += dt;
        if tank.burned_s >= params.fuel_s {
            motion.steer(&mut kin, |speed| speed * 0.5);
        }
    }
}

/// The ring round a body that falls and whose up special keeps its speed. Presentation only.
fn show_the_kept_speed(
    tick: Res<engine::time::SimTick>,
    bodies: Query<(Entity, &ae::BodyKinematics, &ae::BodyGroundState, &engine::combat::moveset::ActorMoveset, Option<&InRoomInstance>), Without<MomentumLift>>,
    mut vfx: MessageWriter<engine::vfx::FxRequest>,
) {
    // The row is a little longer than this, so the ring does not blink.
    if tick.0 % 10 != 0 {
        return;
    }
    for (entity, kin, ground, moves, room) in &bodies {
        // No game turns 100 px/s of fall into a step, so most bodies stop here.
        if ground.on_ground || kin.vel.y < 100.0 {
            continue;
        }
        let kept = moves.0.move_for_verb("special_up").and_then(|spec| spec.events.iter().find_map(|event| match &event.kind {
            engine::entity_catalog::MoveEventKind::Effect(effect) if effect.key == catalog::MOMENTUM_LIFT => effect.params.hydrate::<catalog::MomentumLiftParams>().ok(),
            _ => None,
        }));
        let Some((ring, step)) = kept.map(|kept| (kept.ring.clone(), kept.step(kin.vel.y))).filter(|(ring, step)| !ring.is_empty() && *step > 0) else { continue };
        let mut request = engine::vfx::FxRequest::new(room.map(|room| room.0), kin.pos, FxId::new(&format!("{ring}_{step}"))).with_scale(3.0).following(entity);
        request.sfx = engine::vfx::FxSound::Silent;
        vfx.write(request);
    }
}

fn lift(
    mut commands: Commands,
    time: Res<engine::time::WorldTime>,
    mut bodies: Query<(Entity, &mut MomentumLift, &mut ae::BodyKinematics, &ae::MotionModel, Option<&MovePlayback>, Option<&InRoomInstance>, &BodyCombat)>,
    mut vfx: engine::vfx::vfx::VfxWriter,
) {
    let dt = time.sim_dt();
    for (entity, mut held, mut kin, motion, playback, room, combat) in &mut bodies {
        if playback.is_none_or(|playback| playback.instance != held.instance) {
            commands.entity(entity).try_remove::<MomentumLift>();
            continue;
        }
        if combat.hitstop_timer > 0.0 {
            continue;
        }
        held.wait_s -= dt;
        if held.wait_s > 0.0 {
            continue;
        }
        let (side, rise) = held.params.velocity(held.speed.x, held.speed.y);
        motion.steer(&mut kin, |_| ae::Vec2::new(side, rise));
        // The ring is as large as the speed that she kept.
        vfx.for_room(room.map(|room| room.0)).write(VfxMessage::Effect {
            pos: kin.pos,
            fx: FxId::new(&held.params.vfx),
            scale: 1.2 + 2.4 * (rise.abs() / held.params.rise - 1.0) / 0.16,
            pose: FxPose::UPRIGHT,
        });
        commands.entity(entity).try_remove::<MomentumLift>();
    }
}

/// Which way is ahead on `leg`: toward the stick, if it picks the side.
fn side_of(leg: &catalog::FlightLeg, playback: &MovePlayback, ahead: f32) -> f32 {
    let ahead = if leg.else_behind { -ahead } else { ahead };
    if !leg.side_by_stick {
        return ahead;
    }
    let stick = playback.recent_sticks.iter().map(|stick| stick.x).find(|x| x.abs() > TILT);
    stick.map_or(ahead, f32::signum)
}

fn take_off(
    mut commands: Commands,
    mut actions: ReplayMessageReader<ActorActionMessage>,
    bodies: Query<(&ae::BodyKinematics, &MovePlayback, Option<&InRoomInstance>)>,
    airborne: Query<(&ae::BodyGroundState, Has<AirWaySpent>)>,
    mut vfx: engine::vfx::vfx::VfxWriter,
) {
    for message in actions.read() {
        let ActionRequest::Special { spec: SpecialActionSpec::Special(key), params } = &message.request else { continue };
        if key == catalog::MOMENTUM_LIFT {
            if let (Ok(params), Ok((kin, playback, _))) = (params.hydrate::<catalog::MomentumLiftParams>(), bodies.get(message.actor)) {
                commands.entity(message.actor).insert(MomentumLift {
                    instance: playback.instance,
                    wait_s: params.after_s,
                    speed: kin.vel,
                    params: std::sync::Arc::new(params),
                });
            }
            continue;
        }
        if key == catalog::THRUST {
            if let (Ok(params), Ok((_, playback, _))) = (params.hydrate::<catalog::ThrustParams>(), bodies.get(message.actor)) {
                commands.entity(message.actor).insert(Thrust {
                    instance: playback.instance,
                    params: std::sync::Arc::new(params),
                    burned_s: 0.0,
                    hits: 0,
                    way: ae::Vec2::NEG_Y,
                });
            }
            continue;
        }
        if key != catalog::FLIGHT {
            continue;
        }
        let (Ok(mut params), Ok((kin, playback, room))) = (params.hydrate::<catalog::FlightParams>(), bodies.get(message.actor)) else { continue };
        let ahead = if kin.facing < 0.0 { -1.0 } else { 1.0 };
        let side = side_of(&params.legs[0], playback, ahead);
        if !params.legs[0].up_way.is_empty() {
            let (in_air, spent) = airborne.get(message.actor).map_or((false, false), |(ground, spent)| (!ground.on_ground, spent));
            let up = playback.recent_sticks.iter().any(|stick| stick.y < -TILT) && !(in_air && spent);
            if up && in_air {
                commands.entity(message.actor).insert(AirWaySpent);
            }
            let leg = &mut params.legs[0];
            let other = if up { std::mem::replace(&mut leg.way, std::mem::take(&mut leg.up_way)) } else { std::mem::take(&mut leg.up_way) };
            if let Some(twin) = &params.twin {
                let leg = catalog::FlightLeg { way: other, ..params.legs[0].clone() };
                crate::stand_in::send_twin(&mut commands, message.actor, kin, side, twin, leg, &playback.spec);
            }
        }
        let whole = params.legs.iter().fold(ae::Vec2::ZERO, |sum, leg| sum + ae::Vec2::from(leg.at(1.0)));
        let turn = match playback.aimed_stick.filter(|stick| params.aimed && stick.length() > TILT) {
            Some(stick) => ae::Vec2::new(whole.x * side, whole.y).angle_to(stick),
            None => 0.0,
        };
        if let Some(post) = &params.post {
            // An aimed way turns with all that belongs to it.
            let center = kin.pos + ae::Vec2::from_angle(turn).rotate(ae::Vec2::new(post.at.0 * ahead, post.at.1));
            vfx.for_room(room.map(|room| room.0)).write(VfxMessage::Effect {
                pos: center, fx: FxId::new(&post.vfx), scale: post.vfx_scale, pose: FxPose::of(ahead, 0.0),
            });
            mark(&mut commands, message.actor, playback.instance, center, ahead, (post.half, post.damage, post.knockback, post.stays_s));
        }
        commands.entity(message.actor).insert(Flight {
            turn,
            pressed_s: 1.0,
            instance: playback.instance,
            params: std::sync::Arc::new(params),
            leg: 0,
            t: 0.0,
            side,
        });
    }
}

/// A strike that stays at `center`. It does not stop the fighter whom it helps.
fn mark(commands: &mut Commands, owner: Entity, instance: u32, center: ae::Vec2, side: f32, (half, damage, knockback, stays_s): (f32, i32, f32, f32)) {
    let strike = spawn_body_strike(
        commands, owner, StrikeOrigin::Move(instance), ae::Vec2::ZERO, side, ae::Vec2::splat(half), damage, knockback, stays_s, None,
    );
    // Its own effect shows it.
    commands.entity(strike).insert(DepictedByOwner).entry::<Hitbox>().and_modify(move |mut hitbox| {
        hitbox.anchor = HitboxAnchor::World { center };
        hitbox.properties.hitlag_scale = 0.0;
    });
}

/// The effect that a flight carries, as its move would ask for it.
fn carried(actor: Entity, effect: &engine::entity_catalog::EffectRef, instance: u32) -> ActorActionMessage {
    ActorActionMessage {
        actor,
        request: ActionRequest::Special { spec: SpecialActionSpec::Special(effect.key.clone()), params: effect.params.clone() },
        move_instance: Some(instance),
        action_interval: None,
    }
}

/// The step from `t` to `t + dt` on `leg`, body-local. With `step_s` the body
/// waits on a cell and then takes all of the next one.
pub(crate) fn step_on(leg: &catalog::FlightLeg, step_s: f32, t: f32, dt: f32) -> ae::Vec2 {
    let cell = |t: f32| if step_s > 0.0 { (t / step_s + 0.001).floor() * step_s } else { t };
    let at = |t: f32| ae::Vec2::from(leg.at(cell(t) / leg.seconds));
    at(t + dt) - at(t)
}

/// The floor under a flight that has one stops each strike whose middle is lower than the feet.
fn stop_blows_from_below(
    mut commands: Commands,
    riders: Query<(Entity, &Flight, &ae::BodyKinematics)>,
    owners: Query<&ae::BodyKinematics>,
    mut strikes: Query<(Entity, &Hitbox, Option<&mut HitboxExclusions>)>,
) {
    for (rider, _, body) in riders.iter().filter(|(_, flight, _)| flight.params.floor) {
        let floor = body.pos.y + body.half_extent().y;
        for (strike, hitbox, stopped) in &mut strikes {
            let Ok(reach) = hitbox.world_aabb(owners.get(hitbox.owner).ok()) else { continue };
            if hitbox.owner == rider || (reach.min.y + reach.max.y) * 0.5 <= floor {
                continue;
            }
            match stopped {
                Some(mut stopped) => {
                    if !stopped.bodies.contains(&rider) {
                        stopped.bodies.insert(rider);
                    }
                }
                None => { commands.entity(strike).try_insert(HitboxExclusions { bodies: [rider].into() }); }
            }
        }
    }
}

#[allow(clippy::type_complexity)]
pub(crate) fn fly(
    mut commands: Commands,
    time: Res<engine::time::WorldTime>,
    mut actions: MessageWriter<ActorActionMessage>,
    mut bodies: Query<(
        Entity,
        &mut Flight,
        &mut ae::BodyKinematics,
        &ae::BodyMotionFacts,
        &ActorControl,
        Option<&InRoomInstance>,
        Option<&mut MovePlayback>,
        (&BodyCombat, &mut ae::MotionModel, &mut ae::BodyEffects),
    )>,
    mut vfx: engine::vfx::vfx::VfxWriter,
) {
    let dt = time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    for (entity, mut flight, mut kin, facts, control, room, playback, (combat, mut motion, mut effects)) in &mut bodies {
        // Combat runs after movement. One tick past the last leg, the shared
        // motion system has resolved the last step against the room.
        if flight.leg as usize == flight.params.legs.len() && !facts.tumbling && !combat.is_in_hitstun() {
            if combat.hitstop_timer > 0.0 {
                continue;
            }
            let params = &flight.params;
            if playback.as_ref().is_none_or(|move_| move_.instance == flight.instance) {
                let leg = params.legs.last().expect("a flight has a leg");
                let last = leg.at(1.0);
                let before = leg.at(0.9);
                let speed = ae::Vec2::new((last.0 - before.0) * flight.side, last.1 - before.1) / (leg.seconds * 0.1);
                let speed = ae::Vec2::from_angle(flight.turn).rotate(speed);
                motion.steer(&mut kin, |_| if params.leave_speed > 0.0 {
                    speed.normalize_or(ae::Vec2::NEG_Y) * params.leave_speed
                } else {
                    speed * params.keeps
                });
                motion.set_gravity_modifier(&mut effects, 1.0, 0.0);
                motion.hold_velocity(0.0);
                if let Some(mut playback) = playback.filter(|_| params.ends_move) {
                    cancel_move_playback(&mut commands, entity, &mut playback, MoveEnd::Interrupted);
                }
            }
            commands.entity(entity).try_remove::<Flight>();
            continue;
        }
        let Some(mut playback) = playback.filter(|playback| playback.instance == flight.instance && !facts.tumbling && !combat.is_in_hitstun()) else {
            if let Some(effect) = flight.params.on_struck.as_ref().filter(|_| combat.is_in_hitstun() || facts.tumbling) {
                actions.write(carried(entity, effect, flight.instance));
            }
            commands.entity(entity).try_remove::<Flight>();
            continue;
        };
        // A blow that lands stops him, and his way waits with him.
        if combat.hitstop_timer > 0.0 {
            continue;
        }
        // Only the way moves him: no weight and no steering until the next tick.
        motion.set_gravity_modifier(&mut effects, 0.0, dt * 2.0);
        motion.hold_velocity(dt * 2.0);
        let params = flight.params.clone();
        let ahead = if kin.facing < 0.0 { -1.0 } else { 1.0 };
        // Not on the press that began it.
        let leaves = params.can_leave
            && (flight.leg > 0 || flight.t > 0.1)
            && (control.0.jump_pressed() || control.0.melee_pressed());
        if leaves {
            if let Some(effect) = &params.left_behind {
                actions.write(carried(entity, effect, flight.instance));
            }
            motion.set_gravity_modifier(&mut effects, 1.0, 0.0);
            motion.hold_velocity(0.0);
            cancel_move_playback(&mut commands, entity, &mut playback, MoveEnd::Interrupted);
            commands.entity(entity).try_remove::<Flight>();
            continue;
        }
        let leg = &params.legs[flight.leg as usize];
        flight.pressed_s = if control.0.special_pressed() && (flight.leg > 0 || flight.t > 0.0) { 0.0 } else { (flight.pressed_s + dt).min(1.0) };
        if leg.needs_press && flight.t <= 0.0 {
            // Its wait is time before zero.
            ae::movement::pin_body_in_place(&mut kin);
            if flight.pressed_s < 0.1 {
                (flight.t, flight.pressed_s) = (0.0, 1.0);
            } else if flight.t > -catalog::PRESS_WAITS_S {
                flight.t -= dt;
                continue;
            } else {
                motion.set_gravity_modifier(&mut effects, 1.0, 0.0);
                motion.hold_velocity(0.0);
                cancel_move_playback(&mut commands, entity, &mut playback, MoveEnd::Interrupted);
                commands.entity(entity).try_remove::<Flight>();
                continue;
            }
        }
        if let Some(effect) = leg.leaves.as_ref().filter(|_| flight.t == 0.0) {
            actions.write(carried(entity, effect, flight.instance));
        }
        if flight.t == 0.0 && !leg.vfx.is_empty() {
            let at = ae::Vec2::new(params.vfx_at.0 * flight.side, params.vfx_at.1);
            vfx.for_room(room.map(|room| room.0)).write(VfxMessage::Effect {
                pos: kin.pos + at,
                fx: FxId::new(&leg.vfx),
                scale: params.vfx_scale,
                pose: FxPose::of(flight.side, 0.0),
            });
        }
        if let Some(trace) = &params.trace {
            let marks = |t: f32| (t / trace.every_s).floor();
            if flight.t == 0.0 || marks(flight.t + dt) > marks(flight.t) {
                // The mark stays where she was.
                mark(&mut commands, entity, flight.instance, kin.pos, flight.side, (trace.half, trace.damage, trace.knockback, trace.stays_s));
                if !trace.vfx.is_empty() {
                    vfx.for_room(room.map(|room| room.0)).write(VfxMessage::Effect {
                        pos: kin.pos, fx: FxId::new(&trace.vfx), scale: trace.vfx_scale.max(0.1), pose: FxPose::of(flight.side, 0.0),
                    });
                }
            }
        }
        let way = step_on(leg, params.step_s, flight.t, dt);
        let bend = flight.turn + playback.recent_sticks[0].x * params.bend_degrees.to_radians();
        let way = ae::Vec2::new(way.x * flight.side, way.y);
        let (sin, cos) = bend.sin_cos();
        // To the right is clockwise on the screen, whichever way he goes.
        motion.steer(&mut kin, |_| ae::Vec2::new(way.x * cos - way.y * sin, way.x * sin + way.y * cos) / dt);
        flight.t += dt;
        let lets_go = params.leaves_on_release && (flight.leg > 0 || flight.t > 0.05) && !control.0.special_held();
        if lets_go && params.leave_speed > 0.0 {
            motion.steer(&mut kin, |way| way.normalize_or(ae::Vec2::NEG_Y) * params.leave_speed);
            motion.set_gravity_modifier(&mut effects, 1.0, 0.0);
            motion.hold_velocity(0.0);
            commands.entity(entity).try_remove::<Flight>();
            continue;
        }
        if flight.t + dt * 0.5 < leg.seconds {
            continue;
        }
        flight.leg += 1;
        flight.t = 0.0;
        if let Some(next) = params.legs.get(flight.leg as usize) {
            flight.side = side_of(next, &playback, ahead);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_systems_take_their_parameters() {
        bevy::ecs::system::assert_is_system(take_off);
        bevy::ecs::system::assert_is_system(fly);
        bevy::ecs::system::assert_is_system(lift);
        bevy::ecs::system::assert_is_system(burn);
    }

    #[test]
    fn the_cells_of_a_step_add_up_to_the_way() {
        let leg = catalog::FlightLeg { way: vec![(126.0, -218.0)], seconds: 0.7, side_by_stick: false, else_behind: false, vfx: String::new(), needs_press: false, up_way: Vec::new(), leaves: None };
        let dt = 1.0 / 60.0;
        let steps: Vec<_> = (0..42).map(|tick| step_on(&leg, 1.0 / 30.0, tick as f32 * dt, dt)).collect();
        let sum: ae::Vec2 = steps.iter().copied().sum();
        assert!((sum - ae::Vec2::new(126.0, -218.0)).length() < 1.0, "{sum:?}");
        assert_eq!(steps.iter().filter(|step| step.length() > 0.1).count(), 21, "it waits on each cell for one tick");
        assert!((steps.iter().map(|step| step.length()).fold(0.0, f32::max) - 12.0).abs() < 0.2);
    }
}

#[cfg(test)]
mod steering {
    use super::*;

    /// Where a body flies after half a second with this stick.
    fn flown(stick: ae::Vec2) -> ae::Vec2 {
        let params: catalog::ThrustParams = catalog::ThrustParams {
            fuel_s: 1.0, speed: 480.0, least_s: 0.5, vfx: String::new(), vfx_scale: 1.0, every_s: 0.1, nozzle: 20.0,
            damage: 1, knockback: 1.0, half: 10.0, hits: 1, rises: 0.9, turn_deg_per_s: 540.0, rounds_edge: 0.0,
        };
        let (dt, mut way, mut at) = (1.0 / 60.0, ae::Vec2::NEG_Y, ae::Vec2::ZERO);
        for _ in 0..30 {
            way = steer(way, stick, &params, dt);
            at += way * params.speed * dt;
        }
        at
    }

    #[test]
    fn a_body_under_a_floor_goes_out_at_the_nearer_edge() {
        let floor = ae::Aabb { min: ae::Vec2::new(0.0, 0.0), max: ae::Vec2::new(480.0, 32.0) };
        let side = |x: f32, top: f32, stick: f32| {
            round_the_edge(ae::Aabb { min: ae::Vec2::new(x, top), max: ae::Vec2::new(x + 24.0, top + 88.0) }, stick, 110.0, std::iter::once(floor))
        };
        assert_eq!((side(440.0, 32.0, 0.0), side(20.0, 32.0, 0.0)), (Some(1.0), Some(-1.0)));
        assert_eq!(side(440.0, 60.0, 0.0), None, "his head is free");
        assert_eq!(side(230.0, 32.0, 0.0), None, "the edge is too far");
        assert_eq!(side(440.0, 32.0, -1.0), None, "he steers to the far edge");
    }

    #[test]
    fn a_burning_body_rises_with_any_stick_but_down_and_turns_in_a_curve() {
        assert!(flown(ae::Vec2::ZERO).y < -230.0);
        let (left, right) = (flown(ae::Vec2::NEG_X), flown(ae::Vec2::X));
        assert!(right.x > 120.0 && left.x < -120.0, "{left:?} {right:?}");
        assert!(right.y < -140.0 && left.y < -140.0, "a stick to the side still rises: {left:?} {right:?}");
        let down = flown(ae::Vec2::Y);
        assert!(down.is_finite() && down.y > 0.0, "a stick down flies down: {down:?}");
    }
}
