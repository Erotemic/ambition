//! Places that a move leaves behind it.
//!
//! `smash.gravity_well`: GNU-ton comes out of his portal and foes near it are
//! pulled to the place for half a second, and an apple falls out after him.
//!
//! `smash.two_doors`: Clause leaves by the triangle. It stays where he was, and
//! a second one opens where he arrives. A foe who touches the first falls out
//! of the second.
//!
//! `smash.left_blow`: a blow stays where it was struck, or comes again there.
//! The Clerk's blows have an echo, and the signs of Ramen Nujan stay.
//!
//! `smash.slick`: Oiler leaves oil on the ground, and the feet of a foe slide.
//!
//! Each is a component on its fighter and rollback state. A new use takes the
//! place of the last one.

use ambition_platformer2d as engine;
use bevy::prelude::*;
use engine::characters::actor::{ActorFaction, BodyCombat, BodyHealth};
use engine::characters::brain::{ActionRequest, ActorActionMessage, SpecialActionSpec};
use engine::combat::{
    hitbox::Hitbox,
    strike::{spawn_body_strike, DepictedByOwner, HitboxAnchor, StrikeOrigin},
    targeting::MatchTeam,
    technique::{NestedReferences, TechniqueDelivery, TechniqueOffer, TechniqueParams},
};
use engine::engine_core::{
    self as ae,
    replay_messages::ReplayMessageReader,
    snapshot::{DomainDeclaration, RollbackRegistrar, SessionRegistrar},
    AabbExt,
};
use engine::entity_catalog::{smash_places as catalog, HitStatus, HitStatusKind};
use engine::platformer::{lifecycle::{ExecutionScopes, InRoomInstance}, sim_id::SimId};
use engine::projectiles::{ProjectileSpawnRequest, ProjectileStart, ProjectileWriter};
use engine::vfx::{fx::FxId, vfx::VfxMessage, FxPose};

const OWNER: &str = "ambition_fighter_specials";
/// How long the strike of a door lives.
const STRIKE_S: f32 = 0.05;

#[derive(Component, Clone, Debug)]
pub struct GravityWell {
    room: Option<InRoomInstance>,
    params: std::sync::Arc<catalog::GravityWellParams>,
    at: ae::Vec2,
    age_s: f32,
    dropped: bool,
}

#[derive(Component, Clone, Debug)]
pub struct TwoDoors {
    room: Option<InRoomInstance>,
    params: std::sync::Arc<catalog::TwoDoorsParams>,
    pub first: ae::Vec2,
    pub second: Option<ae::Vec2>,
    age_s: f32,
    /// Who has gone through.
    been: Vec<SimId>,
    /// Who is still upside down, and for how long.
    turned: Vec<(SimId, f32)>,
}

#[derive(Clone, Debug)]
struct Blow {
    room: Option<InRoomInstance>,
    params: std::sync::Arc<catalog::LeftBlowParams>,
    center: ae::Vec2,
    side: f32,
    wait_s: f32,
}

/// The blows that have still to come.
#[derive(Component, Clone, Debug, Default)]
pub struct LeftBlows(Vec<Blow>);

#[derive(Component, Clone, Debug)]
pub struct Slick {
    room: Option<InRoomInstance>,
    params: std::sync::Arc<catalog::SlickParams>,
    center: ae::Vec2,
    left_s: f32,
    /// The speed along the ground of each foe on it, one tick ago.
    slides: Vec<(SimId, f32)>,
}

fn room_key(room: Option<InRoomInstance>) -> u32 {
    room.map_or(u32::MAX, |room| room.0.ordinal())
}

fn mix(values: impl IntoIterator<Item = u32>) -> u64 {
    values.into_iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, value| (hash ^ u64::from(value)).wrapping_mul(0x0000_0100_0000_01b3))
}

pub struct PlacesDomain;

impl DomainDeclaration for PlacesDomain {
    fn rollback_rows<R: RollbackRegistrar>(registrar: &mut R) {
        registrar.rollback_component_clone_checksum::<GravityWell>(
            OWNER,
            "specials.gravity_well",
            "a place that pulls foes: where it is, its age and the shot that falls out of it",
            |well| mix([room_key(well.room), well.at.x.to_bits(), well.at.y.to_bits(), well.age_s.to_bits(), u32::from(well.dropped)]),
        );
        registrar.rollback_component_clone_checksum::<TwoDoors>(
            OWNER,
            "specials.two_doors",
            "two doors: where each is, their age and who has gone through",
            |doors| {
                let second = doors.second.unwrap_or(ae::Vec2::ZERO);
                let place = [doors.first.x, doors.first.y, second.x, second.y, doors.age_s].map(f32::to_bits);
                mix(place.into_iter().chain([room_key(doors.room), doors.been.len() as u32]).chain(doors.turned.iter().map(|(_, left_s)| left_s.to_bits())))
            },
        );
        registrar.rollback_component_clone_checksum::<LeftBlows>(
            OWNER,
            "specials.left_blows",
            "the blows that a fighter left and that have still to come: where, and in how long",
            |blows| mix(blows.0.iter().flat_map(|blow| [room_key(blow.room), blow.center.x.to_bits(), blow.center.y.to_bits(), blow.wait_s.to_bits()])),
        );
        registrar.rollback_component_clone_checksum::<Slick>(
            OWNER,
            "specials.slick",
            "oil on the ground: where it is, its time and the speed of who slides on it",
            |slick| mix([room_key(slick.room), slick.center.x.to_bits(), slick.left_s.to_bits()].into_iter().chain(slick.slides.iter().map(|(_, speed)| speed.to_bits()))),
        );
    }

    fn session<S: SessionRegistrar>(_: &mut S) {}
}

pub(crate) fn install(app: &mut App) {
    use engine::platformer::schedule::{CombatSet, GameplayGated, SimScheduleExt};
    engine::engine::declare_domain_rows::<PlacesDomain>(app);
    engine::platformer::lifecycle::declare_session::<PlacesDomain>(app);
    let offer = |params| TechniqueOffer {
        owner: "ambition_fighter_specials::places",
        params: TechniqueParams::Checked(params),
        references: NestedReferences::None,
        delivery: TechniqueDelivery::Action,
    };
    engine::runtime::install_techniques(
        app,
        &[
            (catalog::GRAVITY_WELL, offer(catalog::check_gravity_well_params)),
            (catalog::TWO_DOORS, offer(catalog::check_two_doors_params)),
            (catalog::LEFT_BLOW, offer(catalog::check_left_blow_params)),
            (catalog::SLICK, offer(catalog::check_slick_params)),
        ],
        // After the flights: a flight that is struck asks for its blow on that same tick.
        open.after(crate::flight::fly).in_set(CombatSet::Materialize).in_set(GameplayGated),
    );
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        (
            pull.run_if(any_with_component::<GravityWell>),
            carry.run_if(any_with_component::<TwoDoors>),
            strike_again.run_if(any_with_component::<LeftBlows>),
            slide.run_if(any_with_component::<Slick>),
        )
            .chain()
            .after(open)
            .in_set(CombatSet::Materialize)
            .in_set(GameplayGated),
    );
    app.add_systems(
        sim,
        turn_over
            .run_if(any_with_component::<TwoDoors>)
            .after(engine::combat::capture::systems::mirror_capture_into_anim_facts)
            .in_set(CombatSet::Settle)
            .in_set(GameplayGated),
    );
}

fn show(vfx: &mut engine::vfx::vfx::VfxWriter, room: Option<&InRoomInstance>, pos: ae::Vec2, name: &str, scale: f32) {
    if !name.is_empty() {
        vfx.for_room(room.map(|room| room.0)).write(VfxMessage::Effect { pos, fx: FxId::new(name), scale, pose: FxPose::UPRIGHT });
    }
}

fn open(
    mut commands: Commands,
    mut actions: ReplayMessageReader<ActorActionMessage>,
    bodies: Query<(&ae::BodyKinematics, Option<&InRoomInstance>)>,
    mut blows: Query<&mut LeftBlows>,
    mut vfx: engine::vfx::vfx::VfxWriter,
) {
    for message in actions.read() {
        let ActionRequest::Special { spec: SpecialActionSpec::Special(key), params } = &message.request else { continue };
        let Ok((kin, room)) = bodies.get(message.actor) else { continue };
        match key.as_str() {
            catalog::GRAVITY_WELL => {
                let Ok(params) = params.hydrate::<catalog::GravityWellParams>() else { continue };
                show(&mut vfx, room, kin.pos, &params.vfx, params.vfx_scale);
                commands.entity(message.actor).insert(GravityWell { room: room.copied(), params: std::sync::Arc::new(params), at: kin.pos, age_s: 0.0, dropped: false });
            }
            catalog::TWO_DOORS => {
                let Ok(params) = params.hydrate::<catalog::TwoDoorsParams>() else { continue };
                show(&mut vfx, room, kin.pos, &params.vfx, params.vfx_scale);
                commands.entity(message.actor).insert(TwoDoors { room: room.copied(), params: std::sync::Arc::new(params), first: kin.pos, second: None, age_s: 0.0, been: Vec::new(), turned: Vec::new() });
            }
            catalog::LEFT_BLOW => {
                let Ok(params) = params.hydrate::<catalog::LeftBlowParams>() else { continue };
                let side = if kin.facing < 0.0 { -1.0 } else { 1.0 };
                let blow = Blow { room: room.copied(), center: kin.pos + ae::Vec2::new(params.at.0 * side, params.at.1), side, wait_s: params.after_s, params: std::sync::Arc::new(params) };
                match blows.get_mut(message.actor) {
                    Ok(mut blows) => blows.0.push(blow),
                    Err(_) => { commands.entity(message.actor).insert(LeftBlows(vec![blow])); }
                }
            }
            catalog::SLICK => {
                let Ok(params) = params.hydrate::<catalog::SlickParams>() else { continue };
                let side = if kin.facing < 0.0 { -1.0 } else { 1.0 };
                let center = kin.pos + ae::Vec2::new(params.at.0 * side, kin.half_extent().y + params.at.1);
                show(&mut vfx, room, center, &params.vfx, params.vfx_scale);
                commands.entity(message.actor).insert(Slick { room: room.copied(), left_s: params.seconds, center, slides: Vec::new(), params: std::sync::Arc::new(params) });
            }
            _ => {}
        }
    }
}

/// The blows whose time has come.
fn strike_again(
    mut commands: Commands,
    time: Res<engine::time::WorldTime>,
    mut fighters: Query<(Entity, &mut LeftBlows, Option<&InRoomInstance>)>,
    mut vfx: engine::vfx::vfx::VfxWriter,
) {
    let dt = time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    for (owner, mut blows, room) in &mut fighters {
        blows.0.retain_mut(|blow| {
            if blow.room.as_ref() != room { return false; }
            blow.wait_s -= dt;
            if blow.wait_s > 0.0 {
                return true;
            }
            let params = &blow.params;
            show(&mut vfx, room, blow.center, &params.vfx, params.vfx_scale);
            let strike = spawn_body_strike(
                &mut commands, owner, StrikeOrigin::Independent, ae::Vec2::ZERO, blow.side, ae::Vec2::from(params.half), params.damage, params.knockback,
                params.stays_s, None,
            );
            let center = blow.center;
            commands.entity(strike).insert(DepictedByOwner).entry::<Hitbox>().and_modify(move |mut hitbox| {
                hitbox.anchor = HitboxAnchor::World { center };
                // The one who left it is not there to be stopped by it.
                hitbox.properties.hitlag_scale = 0.0;
            });
            false
        });
        if blows.0.is_empty() {
            commands.entity(owner).try_remove::<LeftBlows>();
        }
    }
}

/// Who falls out of the second door is upside down for as long as it cannot act.
/// After the pose of a held body, which writes the same turn.
fn turn_over(
    scopes: ExecutionScopes,
    time: Res<engine::time::WorldTime>,
    mut doors: Query<(Entity, &mut TwoDoors)>,
    mut bodies: Query<(Entity, &SimId, &mut engine::characters::actor::BodyAnimFacts)>,
) {
    let dt = time.sim_dt();
    for (owner, mut doors) in &mut doors {
        for (id, left_s) in &mut doors.turned {
            *left_s -= dt;
            if let Some((_, _, mut facts)) = bodies.iter_mut().find(|(entity, body, _)| *body == id && scopes.share(owner, *entity)) {
                facts.capture_roll = if *left_s > 0.0 { std::f32::consts::PI } else { 0.0 };
            }
        }
        doors.turned.retain(|(_, left_s)| *left_s > 0.0);
    }
}

/// The speed of feet on oil that had `before` and want `now`. A push moves them as it always
/// does; to brake or to turn they get only the part `grip` of the change.
fn slid(before: f32, now: f32, grip: f32) -> f32 {
    let brakes = now * before.signum() < before.abs();
    if brakes { before + (now - before) * grip } else { now }
}

/// A foe on the oil keeps the speed that it had: its feet brake it a little at a time.
fn slide(
    scopes: ExecutionScopes,
    mut commands: Commands,
    time: Res<engine::time::WorldTime>,
    mut slicks: Query<(Entity, &mut Slick, Option<&MatchTeam>, Option<&InRoomInstance>)>,
    mut bodies: Query<(Entity, &SimId, &mut ae::BodyKinematics, &ae::MotionModel, &ae::BodyGroundState, &BodyCombat, Option<&MatchTeam>), With<ActorFaction>>,
) {
    let dt = time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    for (owner, mut slick, team, room) in &mut slicks {
        if slick.room.as_ref() != room {
            commands.entity(owner).try_remove::<Slick>();
            continue;
        }
        slick.left_s -= dt;
        if slick.left_s <= 0.0 {
            commands.entity(owner).try_remove::<Slick>();
            continue;
        }
        let area = ae::Aabb::new(slick.center, ae::Vec2::from(slick.params.half));
        let mut now = Vec::new();
        for (entity, id, mut kin, motion, ground, combat, their_team) in &mut bodies {
            let on_it = ground.on_ground && ae::Aabb::new(kin.pos, kin.half_extent()).strict_intersects(area);
            if entity == owner || !on_it || combat.hitstop_timer > 0.0 || !is_foe(team, their_team) || !scopes.share(owner, entity) {
                continue;
            }
            if let Some((_, before)) = slick.slides.iter().find(|(who, _)| who == id) {
                motion.steer(&mut kin, |v| ae::Vec2::new(slid(*before, v.x, slick.params.grip), v.y));
            }
            now.push((id.clone(), kin.vel.x));
        }
        now.sort_by(|a, b| a.0.cmp(&b.0));
        slick.slides = now;
    }
}

/// Is `team` a foe of `mine`? With no teams everybody is.
fn is_foe(mine: Option<&MatchTeam>, team: Option<&MatchTeam>) -> bool {
    mine.is_none() || mine != team
}

fn pull(
    scopes: ExecutionScopes,
    mut commands: Commands,
    time: Res<engine::time::WorldTime>,
    mut wells: Query<(Entity, &mut GravityWell, Option<&MatchTeam>, Option<&InRoomInstance>)>,
    mut bodies: Query<(Entity, &mut ae::BodyKinematics, &ae::MotionModel, &BodyHealth, &BodyCombat, Option<&MatchTeam>), With<ActorFaction>>,
    mut shots: ProjectileWriter,
) {
    let dt = time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    for (owner, mut well, team, room) in &mut wells {
        if well.room.as_ref() != room {
            commands.entity(owner).try_remove::<GravityWell>();
            continue;
        }
        let params = well.params.clone();
        well.age_s += dt;
        let ends = well.age_s >= params.seconds;
        for (entity, mut kin, motion, health, combat, their_team) in &mut bodies {
            let gap = well.at - kin.pos;
            let far = gap.length();
            if entity == owner || !health.alive() || combat.hitstop_timer > 0.0 || !is_foe(team, their_team) || far > params.radius || !scopes.share(owner, entity) {
                continue;
            }
            if ends {
                motion.steer(&mut kin, |v| v + ae::Vec2::Y * params.end_push);
            } else if far > 6.0 {
                let way = gap / far;
                let now = kin.vel.dot(way);
                motion.steer(&mut kin, |v| v + way * (params.speed - now).clamp(0.0, params.accel * dt));
            }
        }
        if let Some(shot) = params.drops.as_ref().filter(|shot| !well.dropped && well.age_s >= shot.after_s) {
            well.dropped = true;
            shots.write(ProjectileSpawnRequest::open(
                owner,
                engine::projectiles::ProjectileSpawn {
                    reply: None,
                    properties: Default::default(),
                    guard: Default::default(),
                    origin: well.at,
                    dir: ae::Vec2::Y,
                    speed: 40.0,
                    damage: shot.damage,
                    max_lifetime: 1.6,
                    half_extent: ae::Vec2::splat(shot.half),
                    gravity: shot.gravity,
                    visual_id: shot.visual.clone(),
                    bounces: 0,
                    bounce_on_world_contact: false,
                    boomerang_return_s: None,
                    splash_half_extent: 0.0,
                },
                ProjectileStart::StepNextTick,
            ));
        }
        if ends {
            commands.entity(owner).try_remove::<GravityWell>();
        }
    }
}

#[allow(clippy::type_complexity)]
fn carry(
    scopes: ExecutionScopes,
    mut commands: Commands,
    time: Res<engine::time::WorldTime>,
    mut doors: Query<(Entity, &mut TwoDoors, Option<&MatchTeam>, Option<&InRoomInstance>)>,
    mut bodies: Query<(Entity, &SimId, ae::BodyClusterQueryData, &mut ae::movement::MotionModel, &BodyHealth, Option<&MatchTeam>), With<ActorFaction>>,
    mut vfx: engine::vfx::vfx::VfxWriter,
) {
    let dt = time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    for (owner, mut doors, team, room) in &mut doors {
        if doors.room.as_ref() != room {
            commands.entity(owner).try_remove::<TwoDoors>();
            continue;
        }
        let params = doors.params.clone();
        doors.age_s += dt;
        let Ok(me) = bodies.get(owner).map(|(_, _, body, ..)| body.kinematics.pos) else { continue };
        let Some(second) = doors.second else {
            if doors.age_s >= params.rises_s {
                doors.second = Some(me);
                show(&mut vfx, room, me, &params.vfx, params.vfx_scale);
            }
            continue;
        };
        if doors.age_s >= params.rises_s + params.seconds {
            if doors.turned.is_empty() {
                commands.entity(owner).try_remove::<TwoDoors>();
            }
            continue;
        }
        let door = ae::Aabb::new(doors.first, ae::Vec2::from(params.half));
        for (entity, id, mut body, mut model, health, their_team) in &mut bodies {
            let touches = ae::Aabb::new(body.kinematics.pos, body.kinematics.half_extent()).strict_intersects(door);
            if entity == owner || !touches || !health.alive() || !is_foe(team, their_team) || doors.been.contains(id) || !scopes.share(owner, entity) {
                continue;
            }
            doors.been.push(id.clone());
            doors.turned.push((id.clone(), params.holds_s));
            let mut clusters = body.as_clusters_mut();
            ae::movement::transit_body(&mut model, &mut clusters, second, ae::movement::TransitVelocity::Zero);
            // The strike is the door's, and it is where the foe comes out.
            let strike = spawn_body_strike(
                &mut commands, owner, StrikeOrigin::Independent, second - me, 1.0, ae::Vec2::from(params.half), params.damage, 0.3, STRIKE_S, None,
            );
            commands.entity(strike).insert(DepictedByOwner);
            let seconds = params.holds_s;
            if seconds > 0.0 {
                commands.entity(strike).entry::<Hitbox>().and_modify(move |mut hitbox| {
                    hitbox.status = Some(HitStatus { kind: HitStatusKind::Paralyze, duration_s: seconds });
                });
            }
        }
        doors.been.sort_unstable();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feet_on_oil_brake_badly_and_a_push_still_moves_them() {
        assert_eq!(slid(0.0, 120.0, 0.06), 120.0);
        assert_eq!(slid(-50.0, -90.0, 0.06), -90.0);
        assert!((slid(120.0, 100.0, 0.06) - 118.8).abs() < 1e-3);
        assert!(slid(-120.0, 80.0, 0.06) < -100.0, "it turned at once");
    }

    #[test]
    fn the_systems_take_their_parameters() {
        bevy::ecs::system::assert_is_system(open);
        bevy::ecs::system::assert_is_system(pull);
        bevy::ecs::system::assert_is_system(carry);
        bevy::ecs::system::assert_is_system(strike_again);
        bevy::ecs::system::assert_is_system(slide);
    }
}
