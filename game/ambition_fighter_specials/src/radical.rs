//! Radical Ascent: Galwah climbs three roots, and each is a real step.
//!
//! The move authors `smash.radical_ascent`. At each vault the stick picks the
//! sign of the next root: toward where it points is plus, where it pointed at
//! the press. The step is one-way ground for anybody, and it does no harm. The
//! steps are state of the climber ([`Radicals`]), and each tick they are added
//! to the room's collision overlay, as a lock wall is.
//!
//! He cannot climb from his own tower: until he stands on other ground a new
//! ascent makes nothing.

use ambition_platformer2d as engine;
use bevy::prelude::*;
use engine::characters::actor::BodyCombat;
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
use engine::entity_catalog::smash_radical as catalog;
use engine::platformer::{feature_overlay::RoomOverlays, lifecycle::InRoomInstance, sim_id::SimId};
use engine::vfx::{fx::FxId, vfx::VfxMessage, FxPose};

const TILT: f32 = 0.3;
const THICK: f32 = 8.0;

/// One root that stands.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    /// The middle of its top.
    pub at: ae::Vec2,
    pub left_s: f32,
}

/// The climb of a body, and the steps that it made.
#[derive(Component, Clone, Debug)]
pub struct Radicals {
    params: std::sync::Arc<catalog::RadicalAscentParams>,
    pub steps: Vec<Step>,
    /// The use of the move that climbs, while it climbs.
    climbs: Option<u32>,
    /// The feet at the press, and which way is plus.
    origin: ae::Vec2,
    plus: f32,
    /// The root that he stands for, and how many he has taken.
    x: f32,
    taken: u32,
    /// The vault: from where, and for how long.
    from: ae::Vec2,
    t: f32,
}

impl Radicals {
    fn checksum(&self) -> u64 {
        let steps = self.steps.iter().flat_map(|step| [step.at.x.to_bits(), step.at.y.to_bits(), step.left_s.to_bits()]);
        [self.climbs.unwrap_or(u32::MAX), self.x.to_bits(), self.taken, self.t.to_bits(), self.origin.x.to_bits()]
            .into_iter()
            .chain(steps)
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, value| (hash ^ u64::from(value)).wrapping_mul(0x0000_0100_0000_01b3))
    }
}

pub struct RadicalDomain;

impl DomainDeclaration for RadicalDomain {
    fn rollback_rows<R: RollbackRegistrar>(registrar: &mut R) {
        registrar.rollback_component_clone_checksum::<Radicals>(
            "ambition_fighter_specials",
            "specials.radicals",
            "a climb up three roots: its signs, its vault and the steps that stand",
            Radicals::checksum,
        );
    }

    fn session<S: SessionRegistrar>(_: &mut S) {}
}

pub(crate) fn install(app: &mut App) {
    use engine::platformer::schedule::{CombatSet, FeatureWorldOverlayContributions, GameplayGated, SimScheduleExt};
    engine::engine::declare_domain_rows::<RadicalDomain>(app);
    engine::platformer::lifecycle::declare_session::<RadicalDomain>(app);
    engine::runtime::install_techniques(
        app,
        &[(
            catalog::RADICAL_ASCENT,
            TechniqueOffer {
                owner: "ambition_fighter_specials::radical",
                params: TechniqueParams::Checked(catalog::check_radical_ascent_params),
                references: NestedReferences::None,
                delivery: TechniqueDelivery::Action,
            },
        )],
        begin.in_set(CombatSet::Materialize).in_set(GameplayGated),
    );
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        climb
            .run_if(any_with_component::<Radicals>)
            .after(begin)
            .in_set(CombatSet::Materialize)
            .in_set(GameplayGated),
    );
    app.add_systems(
        sim,
        stand.run_if(any_with_component::<Radicals>).in_set(FeatureWorldOverlayContributions),
    );
}

/// The steps are ground.
fn stand(climbers: Query<(&SimId, &Radicals, Option<&InRoomInstance>)>, mut overlays: RoomOverlays) {
    let mut climbers: Vec<_> = climbers.iter().collect();
    climbers.sort_by(|a, b| a.0.cmp(b.0));
    for (id, radicals, room) in climbers {
        let Some(mut overlay) = overlays.for_room(room) else { continue };
        let width = radicals.params.step_width;
        // The step that he is on his way to is not ground yet: to land on it would end his climb.
        let ground = radicals.steps.len().saturating_sub(usize::from(radicals.climbs.is_some()));
        overlay.gate_solids.extend(radicals.steps[..ground].iter().enumerate().map(|(n, step)| {
            ae::Block::one_way(format!("root:{}:{n}", id.as_str()), step.at - ae::Vec2::new(width * 0.5, 0.0), ae::Vec2::new(width, THICK))
        }));
    }
}

fn begin(
    mut commands: Commands,
    mut actions: ReplayMessageReader<ActorActionMessage>,
    mut bodies: Query<(&mut ae::BodyKinematics, &ae::MotionModel, &MovePlayback, Has<Radicals>)>,
) {
    for message in actions.read() {
        let ActionRequest::Special { spec: SpecialActionSpec::Special(key), params } = &message.request else { continue };
        if key != catalog::RADICAL_ASCENT {
            continue;
        }
        let (Ok(params), Ok((mut kin, motion, playback, spent))) = (params.hydrate::<catalog::RadicalAscentParams>(), bodies.get_mut(message.actor)) else { continue };
        if spent {
            // His last tower has not let him go.
            motion.steer(&mut kin, |v| ae::Vec2::new(v.x, v.y.max(-120.0)));
            continue;
        }
        let ahead = if kin.facing < 0.0 { -1.0 } else { 1.0 };
        let stick = playback.recent_sticks.iter().map(|stick| stick.x).find(|x| x.abs() > TILT);
        let feet = kin.pos + ae::Vec2::new(0.0, kin.half_extent().y);
        commands.entity(message.actor).insert(Radicals {
            params: std::sync::Arc::new(params),
            steps: Vec::new(),
            climbs: Some(playback.instance),
            origin: feet,
            plus: stick.map_or(ahead, f32::signum),
            x: 0.0,
            taken: 0,
            from: feet,
            t: 0.0,
        });
    }
}

#[allow(clippy::type_complexity)]
fn climb(
    mut commands: Commands,
    time: Res<engine::time::WorldTime>,
    mut bodies: Query<(
        Entity,
        &mut Radicals,
        &mut ae::BodyKinematics,
        &ae::BodyMotionFacts,
        &ae::BodyGroundState,
        &BodyCombat,
        Option<&MovePlayback>,
        Option<&InRoomInstance>,
        (&mut ae::MotionModel, &mut ae::BodyEffects),
    )>,
    mut vfx: engine::vfx::vfx::VfxWriter,
) {
    let dt = time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    for (entity, mut me, mut kin, facts, ground, combat, playback, room, (mut motion, mut effects)) in &mut bodies {
        // They go out from the bottom up.
        for step in &mut me.steps {
            step.left_s -= dt;
        }
        me.steps.retain(|step| step.left_s > 0.0);
        let playback = playback.filter(|playback| Some(playback.instance) == me.climbs && !facts.tumbling);
        let Some(playback) = playback else {
            me.climbs = None;
            if me.steps.is_empty() && ground.on_ground {
                commands.entity(entity).try_remove::<Radicals>();
            }
            continue;
        };
        if combat.hitstop_timer > 0.0 {
            continue;
        }
        let params = me.params.clone();
        if me.t == 0.0 {
            // His foot leaves the step: the sign is chosen.
            let stick = playback.recent_sticks[0].x;
            let plus = if stick.abs() > TILT { stick.signum() == me.plus } else { me.taken % 2 == 0 };
            let show = |plus: bool, name: &str, at: ae::Vec2, vfx: &mut engine::vfx::vfx::VfxWriter| {
                vfx.for_room(room.map(|room| room.0)).write(VfxMessage::Effect {
                    pos: at,
                    fx: FxId::new(&format!("{}_{name}_{}", params.vfx, if plus { "plus" } else { "minus" })),
                    scale: params.vfx_scale,
                    pose: FxPose::UPRIGHT,
                });
            };
            let place = |x: f32| me.origin + ae::Vec2::new(x * params.unit * me.plus, -params.rise * (me.taken + 1) as f32);
            let (old, taken) = (me.x, me.taken + 1);
            // The way that he does not take shows for a moment and goes out.
            show(!plus, "choice", place(catalog::next_root(old, !plus)), &mut vfx);
            let x = catalog::next_root(old, plus);
            let at = place(x);
            show(plus, &taken.to_string(), at, &mut vfx);
            let left_s = params.stays_s + params.vault_s;
            me.steps.push(Step { at, left_s });
            me.from = kin.pos + ae::Vec2::new(0.0, kin.half_extent().y);
            (me.x, me.taken) = (x, taken);
            if (at.x - me.from.x).abs() > 1.0 {
                kin.facing = (at.x - me.from.x).signum();
            }
        }
        // A vault: over to the step, and a little higher than it on the way.
        let to = me.origin + ae::Vec2::new(me.x * params.unit * me.plus, -params.rise * me.taken as f32);
        let from = me.from;
        let at = |t: f32| {
            let part = (t / params.vault_s).min(1.0);
            from.lerp(to, part) - ae::Vec2::new(0.0, 22.0 * (std::f32::consts::PI * part).sin() + 2.0)
        };
        motion.steer(&mut kin, |_| (at(me.t + dt) - at(me.t)) / dt);
        motion.set_gravity_modifier(&mut effects, 0.0, dt * 2.0);
        motion.hold_velocity(dt * 2.0);
        me.t += dt;
        if me.t + dt * 0.5 < params.vault_s {
            continue;
        }
        me.t = 0.0;
        if me.taken as usize == catalog::STEPS {
            me.climbs = None;
            // The last kick off the bar.
            motion.steer(&mut kin, |_| ae::Vec2::new(0.0, -160.0));
            motion.set_gravity_modifier(&mut effects, 1.0, 0.0);
            motion.hold_velocity(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_systems_take_their_parameters() {
        bevy::ecs::system::assert_is_system(stand);
        bevy::ecs::system::assert_is_system(begin);
        bevy::ecs::system::assert_is_system(climb);
    }
}
