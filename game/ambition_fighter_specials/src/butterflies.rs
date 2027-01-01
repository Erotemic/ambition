//! Bifurcation: a chaos butterfly that becomes two when it is struck.
//!
//! A move authors `smash.butterflies`. The first use sets one; the next use
//! bursts all of them, and so does the end of their time or the last doubling.
//! The blow of any fighter splits one, and so does a shot, so a foe who swings
//! at it makes more of them. A grab closes one with no harm.
//!
//! They are a list on their fighter ([`Butterflies`]), rollback state, and not
//! bodies: nothing can stand on one, target one or be credited for one.

use ambition_platformer2d as engine;
use bevy::prelude::*;
use engine::abilities::module_entity::ModuleEntity;
use engine::characters::actor::{ActorFaction, BodyHealth};
use engine::characters::brain::{ActionRequest, ActorActionMessage, SpecialActionSpec};
use engine::combat::{
    death_rules::OutOfPlay,
    hitbox::Hitbox,
    moveset::AttackerMoveInstance,
    strike::{spawn_body_strike, StrikeOrigin},
    targeting::MatchTeam,
    technique::{NestedReferences, TechniqueDelivery, TechniqueOffer, TechniqueParams},
};
use engine::engine_core::{
    self as ae,
    replay_messages::ReplayMessageReader,
    snapshot::{DomainDeclaration, RollbackRegistrar, SessionRegistrar},
    AabbExt,
};
use engine::entity_catalog::{smash_butterflies as catalog, smash_capture};
use engine::platformer::{lifecycle::{ExecutionScope, ExecutionScopes, InRoomInstance}, sim_id::SimId};
use engine::projectiles::LiveProjectile;
use engine::vfx::{fx::FxId, vfx::VfxMessage, FxPose};

/// How long the two take to fly apart.
const PARTS_S: f32 = 0.3;
/// One stroke of the pen goes round the figure in two of these.
const STROKE_S: f32 = 0.32;
const TRAIL_S: f32 = 0.05;
const FIGURE_SCALE: f32 = 1.5;
/// A foe that stays in one is hurt this often.
const TOUCH_REST_S: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Butterfly {
    pub at: ae::Vec2,
    /// Its flight: the way that is left, and for how long.
    away: ae::Vec2,
    flies_s: f32,
    /// A blow is in it now, and it has answered that blow.
    struck: bool,
    rest_s: f32,
    draws_in_s: f32,
}

impl Butterfly {
    fn new(at: ae::Vec2, away: ae::Vec2) -> Self {
        let flies_s = if away == ae::Vec2::ZERO { 0.0 } else { PARTS_S };
        Self { at, away, flies_s, struck: flies_s > 0.0, rest_s: 0.0, draws_in_s: 0.0 }
    }

    /// The two that it becomes: each at 45 degrees to the blow, `apart` from the other.
    fn split(&self, blow: f32, apart: f32) -> [Self; 2] {
        let way = apart * 0.5;
        [-1.0, 1.0].map(|side| Self::new(self.at, ae::Vec2::new(way * blow, way * side)))
    }

    fn fly(&mut self, dt: f32) {
        if self.flies_s <= 0.0 {
            return;
        }
        // Fast and then slow: what is left goes with the square of the time that is left.
        let left = ((self.flies_s - dt).max(0.0) / self.flies_s).powi(2);
        self.at += self.away * (1.0 - left);
        self.away *= left;
        self.flies_s = (self.flies_s - dt).max(0.0);
    }
}

#[derive(Component, Clone, Debug)]
pub struct Butterflies {
    scope: Option<ExecutionScope>,
    params: std::sync::Arc<catalog::ButterfliesParams>,
    pub list: Vec<Butterfly>,
    pub left_s: f32,
}

impl Butterflies {
    fn checksum(&self) -> u64 {
        let each = self.list.iter().flat_map(|one| {
            [one.at.x.to_bits(), one.at.y.to_bits(), one.flies_s.to_bits(), one.rest_s.to_bits(), u32::from(one.struck)]
        });
        let room = match self.scope {
            Some(ExecutionScope::Room(_, room)) => room.ordinal(),
            _ => u32::MAX,
        };
        [room, self.left_s.to_bits()].into_iter()
            .chain(each)
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, value| (hash ^ u64::from(value)).wrapping_mul(0x0000_0100_0000_01b3))
    }
}

pub struct ButterfliesDomain;

impl DomainDeclaration for ButterfliesDomain {
    fn rollback_rows<R: RollbackRegistrar>(registrar: &mut R) {
        registrar.rollback_component_clone_checksum::<Butterflies>(
            "ambition_fighter_specials",
            "specials.butterflies",
            "the butterflies of a fighter: where each is, its flight and the time that is left",
            Butterflies::checksum,
        );
    }

    fn session<S: SessionRegistrar>(_: &mut S) {}
}

pub(crate) fn install(app: &mut App) {
    use engine::platformer::schedule::{CombatSet, GameplayGated, SimScheduleExt};
    engine::engine::declare_domain_rows::<ButterfliesDomain>(app);
    engine::platformer::lifecycle::declare_session::<ButterfliesDomain>(app);
    engine::runtime::install_techniques(
        app,
        &[(
            catalog::BUTTERFLIES,
            TechniqueOffer {
                owner: "ambition_fighter_specials::butterflies",
                params: TechniqueParams::Checked(catalog::check_butterflies_params),
                references: NestedReferences::None,
                delivery: TechniqueDelivery::Action,
            },
        )],
        answer.in_set(CombatSet::Materialize).in_set(GameplayGated),
    );
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        hover
            .run_if(any_with_component::<Butterflies>)
            .after(answer)
            .in_set(CombatSet::Materialize)
            .in_set(GameplayGated),
    );
}

/// Set the first one, burst all of them, or close the one that a grab reaches.
fn answer(
    scopes: ExecutionScopes,
    mut commands: Commands,
    mut actions: ReplayMessageReader<ActorActionMessage>,
    bodies: Query<&ae::BodyKinematics>,
    mut sets: Query<(Entity, &SimId, &mut Butterflies)>,
) {
    for message in actions.read() {
        let ActionRequest::Special { spec: SpecialActionSpec::Special(key), params } = &message.request else { continue };
        let Ok(kin) = bodies.get(message.actor) else { continue };
        let facing = if kin.facing < 0.0 { -1.0 } else { 1.0 };
        match key.as_str() {
            catalog::BUTTERFLIES => {
                let scope = scopes.of(message.actor);
                if let Ok((.., mut set)) = sets.get_mut(message.actor) {
                    if ExecutionScope::shared(scope, set.scope) {
                        set.left_s = 0.0;
                        continue;
                    }
                }
                let Ok(params) = params.hydrate::<catalog::ButterfliesParams>() else { continue };
                let at = kin.pos + ae::Vec2::new(params.offset.0 * facing, params.offset.1);
                commands.entity(message.actor).insert(Butterflies {
                    scope,
                    left_s: params.seconds,
                    list: vec![Butterfly::new(at, ae::Vec2::ZERO)],
                    params: std::sync::Arc::new(params),
                });
            }
            smash_capture::CAPTURE_ATTEMPT => {
                let Ok(grab) = params.hydrate::<smash_capture::CaptureAttemptParams>() else { continue };
                let middle = kin.pos + ae::Vec2::new(grab.offset.0 * facing, grab.offset.1);
                let reach = ae::Vec2::from(grab.half_extents);
                // The nearest one, and of two as near that of the first fighter.
                let scope = scopes.of(message.actor);
                let nearest = sets
                    .iter()
                    .filter(|(_, _, set)| ExecutionScope::shared(scope, set.scope))
                    .flat_map(|(entity, id, set)| {
                        let half = set.params.half;
                        set.list.iter().enumerate().map(move |(n, one)| (one.at - middle, half, id, entity, n))
                    })
                    .filter(|(gap, half, ..)| gap.x.abs() < reach.x + half && gap.y.abs() < reach.y + half)
                    .min_by(|a, b| a.0.length_squared().total_cmp(&b.0.length_squared()).then(a.2.cmp(b.2)).then(a.4.cmp(&b.4)))
                    .map(|(.., entity, n)| (entity, n));
                if let Some((.., mut set)) = nearest.and_then(|(entity, _)| sets.get_mut(entity).ok()) {
                    set.list.remove(nearest.map_or(0, |(_, n)| n));
                }
            }
            _ => {}
        }
    }
}

/// One tick of each set.
#[allow(clippy::type_complexity)]
fn hover(
    scopes: ExecutionScopes,
    mut commands: Commands,
    time: Res<engine::time::WorldTime>,
    mut sets: Query<(Entity, &mut Butterflies, Option<&MatchTeam>, Option<&InRoomInstance>, Has<OutOfPlay>)>,
    bodies: Query<(Entity, &SimId, &ae::BodyKinematics, &BodyHealth, Option<&MatchTeam>), With<ActorFaction>>,
    strikes: Query<(&Hitbox, Option<&InRoomInstance>, Entity), With<AttackerMoveInstance>>,
    shots: Query<(Entity, &ae::BodyKinematics), With<LiveProjectile>>,
    made: Query<(Entity, &ModuleEntity)>,
    mut vfx: engine::vfx::vfx::VfxWriter,
) {
    let dt = time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    // What can split one: its box, and the way that it goes.
    let mut blows = Vec::new();
    for (strike, room, entity) in &strikes {
        let owner = bodies.get(strike.owner).ok().map(|(_, _, kin, ..)| kin);
        if let Ok(area) = strike.world_aabb(owner) {
            let source = if room.is_some() { entity } else { strike.owner };
            blows.push((area, if strike.facing < 0.0 { -1.0_f32 } else { 1.0 }, scopes.of(source)));
        }
    }
    blows.extend(shots.iter().map(|(entity, shot)| {
        (ae::Aabb::new(shot.pos, shot.half_extent()), if shot.vel.x < 0.0 { -1.0 } else { 1.0 }, scopes.of(entity))
    }));
    blows.extend(made.iter().filter(|(_, made)| made.kind == SEED).map(|(entity, made)| {
        let facing = made.params.iter().find_map(|(name, value)| match value {
            engine::extension::combat::SpecialParam::Number(value) if name == "facing" => Some(*value),
            _ => None,
        });
        (ae::Aabb::new(made.pos, made.half_extents), facing.unwrap_or(1.0).signum(), scopes.of(entity))
    }));
    // The order of a query is not the order of a replay.
    blows.sort_by(|a, b| a.0.min.x.total_cmp(&b.0.min.x).then(a.0.min.y.total_cmp(&b.0.min.y)).then(a.1.total_cmp(&b.1)));

    for (owner, mut set, team, room, out) in &mut sets {
        let Ok((.., me, health, _)) = bodies.get(owner) else { continue };
        let scope = set.scope;
        if out || !health.alive() || !ExecutionScope::shared(scope, scopes.of(owner)) {
            commands.entity(owner).try_remove::<Butterflies>();
            continue;
        }
        let params = set.params.clone();
        let mut show = |name: String, pos: ae::Vec2| {
            // The figure and the burst are drawn half as large again as a bead of the trail.
            let scale = if name == params.trail_vfx { 1.0 } else { FIGURE_SCALE };
            vfx.for_room(room.map(|room| room.0)).write(VfxMessage::Effect { pos, fx: FxId::new(&name), scale, pose: FxPose::UPRIGHT });
        };
        let mut foes: Vec<_> = bodies
            .iter()
            .filter(|(entity, _, _, health, their_team)| *entity != owner && health.alive() && (team.is_none() || *their_team != team) && ExecutionScope::shared(scope, scopes.of(*entity)))
            .collect();
        foes.sort_by(|a, b| a.1.cmp(b.1));
        set.left_s -= dt;
        let room_for = (params.most as usize).saturating_sub(set.list.len());
        let mut children = Vec::new();
        let mut kept = Vec::new();
        for mut one in std::mem::take(&mut set.list) {
            one.fly(dt);
            let body = ae::Aabb::new(one.at, ae::Vec2::splat(params.half));
            let blow = blows.iter().find(|(area, _, source)| {
                ExecutionScope::shared(scope, *source) && area.strict_intersects(body)
            }).map(|(_, way, _)| *way);
            if let Some(way) = blow.filter(|_| !one.struck && children.len() / 2 < room_for) {
                show(format!("{}_burst", params.vfx), one.at);
                children.extend(one.split(way, params.apart));
                continue;
            }
            one.struck = blow.is_some();
            one.rest_s -= dt;
            if one.rest_s <= 0.0 && blow.is_none() {
                if let Some((_, _, foe, ..)) = foes.iter().find(|(_, _, foe, ..)| ae::Aabb::new(foe.pos, foe.half_extent()).strict_intersects(body)) {
                    one.rest_s = TOUCH_REST_S;
                    let facing = if foe.pos.x < one.at.x { -1.0 } else { 1.0 };
                    spawn_body_strike(
                        &mut commands, owner, StrikeOrigin::Independent, one.at - me.pos, facing, ae::Vec2::splat(params.half),
                        params.touch_damage, 0.4, 0.05, None,
                    );
                }
            }
            one.draws_in_s -= dt;
            if one.draws_in_s <= 0.0 {
                let flies = one.flies_s > 0.0;
                one.draws_in_s = if flies { TRAIL_S } else { STROKE_S };
                show(if flies { params.trail_vfx.clone() } else { format!("{}_stroke", params.vfx) }, one.at);
            }
            kept.push(one);
        }
        kept.extend(children);
        set.list = kept;
        // The last doubling flies apart before it bursts.
        let full = set.list.len() >= params.most as usize && set.list.iter().all(|one| one.flies_s <= 0.0);
        if set.left_s <= 0.0 || full {
            for one in &set.list {
                show(format!("{}_burst", params.vfx), one.at);
            }
            for (_, _, foe, ..) in foes {
                let near: Vec<_> = set.list.iter().filter(|one| one.at.distance(foe.pos) <= params.radius + foe.half_extent().x).collect();
                let bursts = near.len().min(params.most_bursts as usize) as i32;
                let Some(first) = near.first() else { continue };
                let facing = if foe.pos.x < first.at.x { -1.0 } else { 1.0 };
                spawn_body_strike(
                    &mut commands, owner, StrikeOrigin::Independent, foe.pos - me.pos, facing, foe.half_extent() * 0.5,
                    params.damage * bursts, params.knockback, 0.05, None,
                );
            }
            commands.entity(owner).try_remove::<Butterflies>();
        } else if set.list.is_empty() {
            commands.entity(owner).try_remove::<Butterflies>();
        }
    }
}

/// The kind of the made object that a seed of hers is.
const SEED: &str = "smash.diverging_seed";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_systems_take_their_parameters() {
        bevy::ecs::system::assert_is_system(answer);
        bevy::ecs::system::assert_is_system(hover);
    }

    #[test]
    fn the_two_fly_apart_and_stop() {
        let one = Butterfly::new(ae::Vec2::new(10.0, 20.0), ae::Vec2::ZERO);
        let [mut up, mut down] = one.split(1.0, 70.0);
        for _ in 0..30 {
            up.fly(1.0 / 60.0);
            down.fly(1.0 / 60.0);
        }
        assert!((up.at - ae::Vec2::new(45.0, -15.0)).length() < 0.01, "{:?}", up.at);
        assert!((down.at.distance(up.at) - 70.0).abs() < 0.01);
        assert_eq!(up.flies_s, 0.0);
        assert!(up.struck, "the blow that made it does not split it again");
    }
}
