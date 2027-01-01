//! Eve's prism: a shot that meets the pane comes out as three.
//!
//! The move's `ReflectProjectiles` window sends the shot back and makes it
//! hers. A move that authors `smash.prism` then bends it: it turns by 45
//! degrees, and two more of it leave at its sides, each with a part of the
//! damage.

use ambition_platformer2d as engine;
use bevy::prelude::*;
use engine::characters::brain::{ActionRequest, ActorActionMessage, SpecialActionSpec};
use engine::combat::{
    moveset::MovePlayback,
    technique::{NestedReferences, TechniqueDelivery, TechniqueOffer, TechniqueParams},
};
use engine::engine_core::{
    self as ae,
    replay_messages::ReplayMessageReader,
    snapshot::{DomainDeclaration, RollbackRegistrar, SessionRegistrar},
};
use engine::entity_catalog::smash_prism as catalog;
use engine::platformer::{lifecycle::InRoomInstance, projectile::ProjectileGameplay};
use engine::projectiles::{LiveProjectile, ProjectileOwner, ProjectileSpawn, ProjectileSpawnRequest, ProjectileStart, ProjectileVisualId, ProjectileWriter};
use engine::vfx::{fx::FxId, vfx::VfxMessage, FxPose};

#[derive(Component, Clone, Debug)]
pub struct Prism {
    params: std::sync::Arc<catalog::PrismParams>,
    left_s: f32,
    /// `-1.0` bends up, `1.0` down.
    side: f32,
}

pub struct PrismDomain;

impl DomainDeclaration for PrismDomain {
    fn rollback_rows<R: RollbackRegistrar>(registrar: &mut R) {
        registrar.rollback_component_clone_checksum::<Prism>(
            "ambition_fighter_specials",
            "specials.prism",
            "a pane that bends the shots that its fighter sends back",
            |prism| u64::from(prism.left_s.to_bits()) ^ (u64::from(prism.side.to_bits()) << 32),
        );
    }

    fn session<S: SessionRegistrar>(_: &mut S) {}
}

pub(crate) fn install(app: &mut App) {
    use engine::platformer::schedule::{CombatSet, GameplayGated, SimScheduleExt};
    engine::engine::declare_domain_rows::<PrismDomain>(app);
    engine::platformer::lifecycle::declare_session::<PrismDomain>(app);
    engine::runtime::install_techniques(
        app,
        &[(
            catalog::PRISM,
            TechniqueOffer {
                owner: "ambition_fighter_specials::prism",
                params: TechniqueParams::Checked(catalog::check_prism_params),
                references: NestedReferences::None,
                delivery: TechniqueDelivery::Action,
            },
        )],
        open.in_set(CombatSet::Materialize).in_set(GameplayGated),
    );
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        bend.run_if(any_with_component::<Prism>).after(open).in_set(CombatSet::Materialize).in_set(GameplayGated),
    );
}

fn open(mut commands: Commands, mut actions: ReplayMessageReader<ActorActionMessage>, bodies: Query<&MovePlayback>) {
    for message in actions.read() {
        let ActionRequest::Special { spec: SpecialActionSpec::Special(key), params } = &message.request else { continue };
        if key != catalog::PRISM {
            continue;
        }
        let Ok(params) = params.hydrate::<catalog::PrismParams>() else { continue };
        let down = bodies.get(message.actor).is_ok_and(|playback| playback.recent_sticks.iter().any(|stick| stick.y > 0.3));
        commands.entity(message.actor).insert(Prism { left_s: params.seconds, side: if down { 1.0 } else { -1.0 }, params: std::sync::Arc::new(params) });
    }
}

/// The ways of the three: the middle one first. `None` for a shot that is bent already.
fn bent(vel: ae::Vec2, side: f32, params: &catalog::PrismParams) -> Option<[ae::Vec2; 3]> {
    let speed = vel.length();
    if speed < 1.0 || vel.y.abs() > vel.x.abs() * catalog::STRAIGHT_DEG.to_radians().tan() {
        return None;
    }
    let ahead = vel.x.signum();
    Some([0.0, -1.0, 1.0].map(|which: f32| {
        let angle = (params.turn_deg + which * params.spread_deg).to_radians();
        ae::Vec2::new(angle.cos() * ahead, angle.sin() * side) * speed
    }))
}

fn bend(
    mut commands: Commands,
    time: Res<engine::time::WorldTime>,
    mut panes: Query<(Entity, &mut Prism, Option<&InRoomInstance>)>,
    mut flying: Query<(&ProjectileOwner, &mut ae::BodyKinematics, &mut ProjectileGameplay, Option<&ProjectileVisualId>), With<LiveProjectile>>,
    mut shots: ProjectileWriter,
    mut vfx: engine::vfx::vfx::VfxWriter,
) {
    let dt = time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    for (owner, mut pane, room) in &mut panes {
        pane.left_s -= dt;
        if pane.left_s <= 0.0 {
            commands.entity(owner).try_remove::<Prism>();
            continue;
        }
        for (whose, mut kin, mut shot, look) in &mut flying {
            let Some(ways) = bent(kin.vel, pane.side, &pane.params).filter(|_| whose.0 == owner) else { continue };
            ae::movement::propel_object(&mut kin, ways[0]);
            shot.damage = ((shot.damage as f32 * pane.params.part).ceil() as i32).max(1);
            vfx.for_room(room.map(|room| room.0)).write(VfxMessage::Effect { pos: kin.pos, fx: FxId::new(&pane.params.vfx), scale: 1.2, pose: FxPose::UPRIGHT });
            for way in &ways[1..] {
                shots.write(ProjectileSpawnRequest::open(
                    owner,
                    ProjectileSpawn {
                        reply: None,
                        properties: shot.properties,
                        guard: shot.guard,
                        origin: kin.pos,
                        dir: way.normalize_or_zero(),
                        speed: way.length(),
                        damage: shot.damage,
                        max_lifetime: (shot.max_lifetime - shot.age).clamp(0.2, 2.0),
                        half_extent: kin.half_extent() * 0.8,
                        gravity: shot.gravity,
                        visual_id: look.map(|look| look.0.clone()).unwrap_or_default(),
                        bounces: 0,
                        bounce_on_world_contact: false,
                        boomerang_return_s: None,
                        splash_half_extent: 0.0,
                    },
                    ProjectileStart::StepNextTick,
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_systems_take_their_parameters() {
        bevy::ecs::system::assert_is_system(open);
        bevy::ecs::system::assert_is_system(bend);
    }

    #[test]
    fn a_level_shot_becomes_three_and_none_of_them_is_bent_again() {
        let params = catalog::PrismParams { seconds: 0.4, turn_deg: 45.0, spread_deg: 20.0, part: 0.34, vfx: String::new() };
        let ways = bent(ae::Vec2::new(-300.0, 10.0), -1.0, &params).expect("it is level");
        assert!(ways.iter().all(|way| way.x < 0.0 && way.y < 0.0 && (way.length() - 300.17).abs() < 0.1), "{ways:?}");
        assert!(ways.iter().all(|way| bent(*way, -1.0, &params).is_none()));
    }
}
