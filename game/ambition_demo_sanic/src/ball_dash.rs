//! Sanic ball-dash technique implemented entirely in content code.
//!
//! While crouched, melee-press edges add charge; releasing crouch launches along the
//! body's gravity-relative facing direction. Grounded launch writes surface `v_t`;
//! airborne launch resolves the local side axis from gravity. Rolling shrinks
//! `BodyKinematics::size` while leaving `BodyBaseSize` as the standing reference.

use ambition_platformer2d::engine_core as ae;
use bevy::prelude::*;

/// Feel knobs: the `spin_dash` row of the demo's rules
/// (`assets/data/sanic_rules.ron`, where each value says why it is that
/// value). The systems read it where they use it ([`spin_dash_tuning`]), so
/// an edit to the file reaches the game with no build.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BallDashTuning {
    /// Charge added per rev tap.
    pub rev_per_tap: f32,
    /// Charge bled off per second while crouched.
    pub decay_per_s: f32,
    /// Launch speed (px/s) at `charge == 1.0`.
    pub launch_speed: f32,
    /// Below this charge a crouch-release is just standing up.
    pub min_launch_charge: f32,
    /// The side of the balled-up body box. One side, so the box is square
    /// and the kernel's circle proxy is exact.
    pub ball_side: f32,
    /// Roll ends when tangential speed falls below this (px/s).
    pub exit_speed: f32,
    /// `locomotion.y` past this reads as a crouch (local down is `+y`).
    pub crouch_threshold: f32,
    /// Grace (s) after losing a ride contact while a rev is already armed.
    pub contact_grace_s: f32,
    /// The charges at which the rev sound climbs to its second and to its
    /// third tier ([`crate::rev_tier_id`]).
    pub rev_tiers: [f32; 2],
    /// A rolling ball's hands-off friction, as a share of his run's.
    pub roll_friction_scale: f32,
    /// A rolling ball's braking (the stick held against the roll), as a
    /// share of his run's.
    pub roll_brake_scale: f32,
}

impl BallDashTuning {
    /// The balled-up body box.
    pub fn ball_size(&self) -> ae::Vec2 {
        ae::Vec2::splat(self.ball_side)
    }
}

/// The roll's own law ([`hold_roll_law`]): one effect source, so the law is
/// one application the kernel resolves over his momentum params.
pub const ROLL_LAW: ae::EffectSource = ae::EffectSource::named("sanic.roll_law");

/// The spin dash tuning the demo plays: its pack's `spin_dash` row.
pub fn spin_dash_tuning(packs: &ambition_platformer2d::content::SelectedPacks) -> ambition_platformer2d::content::PackRow<BallDashTuning> {
    spin_dash_tuning_of(packs.of(&crate::pack::PACK))
}

/// [`spin_dash_tuning`] in `generation`.
pub fn spin_dash_tuning_of(generation: ambition_platformer2d::content::PackGeneration) -> ambition_platformer2d::content::PackRow<BallDashTuning> {
    generation.row(|pack| &crate::rules::sanic_rules_in(pack).spin_dash)
}

/// Per-body charge state. Attached to whichever body is being driven; a possessed
/// Sanic revs, and the vacated body does not.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct BallDash {
    /// `0..=1`.
    pub charge: f32,
    /// Was the body crouched at the end of last tick? The release edge.
    pub crouched: bool,
    /// This is refreshed only by a real riding contact.
    pub contact_grace: f32,
}

/// Mode-local input latched before the generic worn-kit gate strips peaceful
/// personas' combat verbs. This is not a second device map: it is a content-side
/// interpretation of the same controller-neutral `ActorControl` frame.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct BallDashInput {
    /// Local-down is held past the authored threshold.
    pub crouch_held: bool,
    /// Falling edge of local-down, captured at the same controller-neutral seam as the rev.
    pub crouch_released: bool,
    /// Rising edge of the default attack verb (X in arrows + Z/X/C).
    pub rev_pressed: bool,
    /// Whether the body had support when input was captured, before crouch
    /// compaction or movement could transiently detach it from a flat block.
    pub grounded_at_capture: bool,
}

/// The body's action scheme declares `spin_dash` on the Attack slot
/// (`ActorTechniques`), so `gate_body_control` routes the Attack edge into
/// `ResolvedTechniqueEdges["spin_dash"]` and clears the raw melee verb; this
/// reads that edge. Runs after the gate. Vacated bodies are reset so a
/// possession handoff cannot replay a stale rev edge.
pub fn capture_ball_dash_input(
    subject: Option<Res<ambition_platformer2d::platformer::markers::ControlledSubject>>,
    mut bodies: Query<
        (
            Entity,
            &ambition_platformer2d::characters::control::ActorControl,
            &ambition_platformer2d::characters::action_scheme::ResolvedTechniqueEdges,
            &ambition_platformer2d::actor::MotionModel,
            &ambition_platformer2d::engine_core::BodyGroundState,
            &mut BallDashInput,
        ),
        With<BallDash>,
    >,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let controlled = subject.and_then(|subject| subject.0);
    let tuning = spin_dash_tuning(&packs);
    for (entity, control, techniques, motion, ground, mut input) in &mut bodies {
        *input = if Some(entity) == controlled {
            let grounded_at_capture = ground.on_ground
                || matches!(
                    motion,
                    ambition_platformer2d::actor::MotionModel::SurfaceMomentum(momentum)
                        if matches!(momentum.state, ae::SurfaceMotion::Riding { .. })
                );
            let crouch_held = control.0.locomotion.y >= tuning.crouch_threshold;
            BallDashInput {
                crouch_released: input.crouch_held && !crouch_held,
                crouch_held,
                rev_pressed: techniques.pressed("spin_dash"),
                grounded_at_capture,
            }
        } else {
            BallDashInput::default()
        };
    }
}

/// The rolling flag: the body is a ball.
///
/// Standing up gives the body back its `BodyBaseSize`, the one record of how
/// big it stands, so the flag keeps no copy of that size. A form change during
/// a roll re-templates the record, and a copy would put back the old form's
/// size.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Rolling {
    /// What ends the roll.
    pub ends: RollEnd,
}

/// What ends a roll ([`tick_rolling`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RollEnd {
    /// The spin dash's roll: the ball stands up when it runs out of speed.
    #[default]
    Slow,
    /// A jump's ball: it stands up when it lands. Speed does not end it, or a
    /// jump straight up would stand up at its apex.
    Landing,
}

/// A jump balls the body up, as in the classic games: the spin of the jump is
/// the ball, and it lasts until the body lands. It reads this tick's jump from
/// the movement step's events, so a jump by any input (a device, a replay, a
/// brain) is the same jump.
pub fn ball_up_on_jump(
    mut commands: Commands,
    mut bodies: Query<
        (
            Entity,
            &ambition_platformer2d::actors::body::BodyFrameOutput,
            &mut ae::BodyKinematics,
            Option<&mut Rolling>,
        ),
        bevy::prelude::With<BallDash>,
    >,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let tuning = spin_dash_tuning(&packs);
    for (entity, output, mut kin, rolling) in &mut bodies {
        let jumped = output
            .events
            .operations
            .iter()
            .any(|op| matches!(op, ae::MovementOp::Jump | ae::MovementOp::WallJump));
        if !jumped {
            continue;
        }
        // A roll that jumps lands as a ball too: its speed must not stand it
        // up at the apex.
        match rolling {
            Some(mut rolling) => rolling.ends = RollEnd::Landing,
            None => {
                commands.entity(entity).insert(Rolling { ends: RollEnd::Landing });
                kin.canonical_size = tuning.ball_size();
            }
        }
    }
}

/// What one tick of the charge machine decided. Pure, so the feel is testable
/// without a world: this is where the verb actually lives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BallDashStep {
    /// Nothing to do.
    Idle,
    /// Revving. Carries the charge after this tick, for a HUD or a rev SFX pitch.
    Charging(f32),
    /// Released above the floor. Carries the charge that was spent.
    Launch(f32),
}

/// One tick of the charge machine. `grounded` is the support state sampled at
/// the PlayerInput seam — you cannot start a rev in mid-air, which is Sonic's
/// rule and also the only one that makes the launch's `v_t` meaningful.
///
/// A body must be genuinely riding to add charge. Once a charge exists, a short
/// contact grace tolerates the one-tick airborne seams produced by block/chain
/// hand-offs and ramp lips. Staying airborne past that grace still clears the rev,
/// so the player cannot bank a dash across an actual jump.
pub fn ball_dash_step(
    state: &mut BallDash,
    grounded: bool,
    crouch: bool,
    crouch_released: bool,
    rev_pressed: bool,
    dt: f32,
    tuning: &BallDashTuning,
) -> BallDashStep {
    // Release is an input edge, not a statement about the contact resolver. Once
    // a grounded rev has armed charge, the falling edge must spend it exactly
    // once even if body-mode expansion or a surface hand-off changes support in
    // this tick. This is also what makes a ramp lip launch rather than eat the
    // spin dash.
    if crouch_released || (state.crouched && !crouch) {
        state.crouched = false;
        state.contact_grace = 0.0;
        let charge = std::mem::take(&mut state.charge);
        return if charge >= tuning.min_launch_charge {
            BallDashStep::Launch(charge)
        } else {
            BallDashStep::Idle
        };
    }

    if grounded {
        state.contact_grace = tuning.contact_grace_s;
    } else {
        state.contact_grace = (state.contact_grace - dt).max(0.0);
    }
    let contact_is_credible = grounded || state.contact_grace > 0.0;

    if crouch {
        // A rev may only start from a real ride contact. Once armed, a tiny
        // airborne seam is tolerated so crossing a block/chain boundary or a
        // ramp lip cannot delete the charge before the release tick arrives.
        if rev_pressed && grounded {
            state.charge = (state.charge + tuning.rev_per_tap).min(1.0);
        }
        if !contact_is_credible {
            *state = BallDash::default();
            return BallDashStep::Idle;
        }
        state.charge = (state.charge - tuning.decay_per_s * dt).max(0.0);
        state.crouched = true;
        return BallDashStep::Charging(state.charge);
    }

    // No crouch and no falling edge: neutral. The explicit edge above owns
    // launch, so a stale level cannot fire twice.
    if !contact_is_credible {
        state.contact_grace = 0.0;
    }
    BallDashStep::Idle
}

/// Rev, launch, roll. [`BallDashInput`] was sampled from the controlled body's
/// actor-control frame before the peaceful-kit gate; this system only consumes the
/// mode-local technique input and never reopens generic combat.
#[allow(clippy::type_complexity)]
pub fn tick_ball_dash(
    mut commands: Commands,
    time: Res<ambition_platformer2d::time::WorldTime>,
    mut sfx: ambition_platformer2d::sfx::BodySfxWriter,
    mut bodies: Query<(
        Entity,
        &BallDashInput,
        // The body's per-tick resolved frame (ADR 0024): the airborne launch
        // direction is the same frame the momentum kernel integrates under.
        &ambition_platformer2d::world::ResolvedMotionFrame,
        &mut ambition_platformer2d::actor::MotionModel,
        &mut ae::BodyKinematics,
        &mut BallDash,
        Option<&Rolling>,
        Option<&mut ambition_platformer2d::characters::actor::BodyAnimFacts>,
    )>,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let tuning = spin_dash_tuning(&packs);
    for (entity, input, resolved_frame, mut motion, mut kin, mut state, rolling, mut anim) in
        &mut bodies
    {
        let frame = resolved_frame.basis();
        let ambition_platformer2d::actor::MotionModel::SurfaceMomentum(m) = &mut *motion else {
            // A Sanic on the AABB path is a Sanic in a different demo. Nothing
            // here reaches for `MotionModel::AxisSwept`, on purpose: the verb is
            // defined against the momentum kernel's `v_t`, and faking it with a
            // velocity write would produce a dash that ignores slopes.
            continue;
        };
        // Use the contact sampled in PlayerInput. Generic crouch compaction and
        // the momentum step run after that seam and can briefly detach a body
        // from a flat block during the same tick. Rev eligibility belongs to the
        // contact the player actually pressed X on, not that later artifact.
        let grounded = input.grounded_at_capture;

        match ball_dash_step(
            &mut state,
            grounded,
            input.crouch_held,
            input.crouch_released,
            input.rev_pressed,
            time.sim_dt(),
            &tuning,
        ) {
            BallDashStep::Idle => {}
            BallDashStep::Charging(charge) => {
                // Reuse the shared dash-startup pose. A Sanic sheet with a
                // dedicated row plays it; a lean sheet walks the standard
                // fallback chain DashStartup -> Dash -> Run -> Walk -> Idle.
                // This is presentation-only state already consumed by the one
                // body animation picker, not a demo-local rendering branch.
                if let Some(anim) = anim.as_deref_mut() {
                    anim.dash_startup_timer = anim.dash_startup_timer.max(0.10);
                }
                if input.rev_pressed {
                    // The rev climbs: the post-tap charge picks one of three
                    // ascending tiers, so a full three-tap rev reads as the
                    // classic "reh-reh-REH" without per-play pitch.
                    sfx.write_for(
                        entity,
                        ambition_platformer2d::sfx::SfxMessage::Play {
                            id: ambition_platformer2d::sfx::SfxId::from_static(crate::rev_tier_id(
                                &tuning, charge,
                            )),
                            emitter: (kin.pos).into(),
                        },
                    );
                }
            }
            BallDashStep::Launch(charge) => {
                let speed = tuning.launch_speed * charge;
                let facing = if kin.facing == 0.0 { 1.0 } else { kin.facing };
                // `set_tangential_speed` owns the sign convention (`v_t`
                // shares facing's sign). `false` means airborne, which this
                // launch handles below.
                if !m.set_tangential_speed(facing * speed) {
                    // No tangent to speak of; the local side axis is the
                    // kernel's own airborne convention.
                    kin.vel = frame.side * facing * speed;
                }
                // The release whoosh — distinct from the generic dash cue.
                sfx.write_for(
                    entity,
                    ambition_platformer2d::sfx::SfxMessage::Play {
                        id: ambition_platformer2d::sfx::SfxId::from_static(crate::SFX_LAUNCH),
                        emitter: (kin.pos).into(),
                    },
                );
                if rolling.is_none() {
                    commands.entity(entity).insert(Rolling::default());
                    kin.canonical_size = tuning.ball_size();
                }
            }
        }
    }
}

/// Stand back up when the roll ends ([`RollEnd`]): a spin dash's roll when it
/// runs out of speed, a jump's ball when it lands. Separate from the launch so
/// a body that gains speed some other way (a booster, a slope) keeps rolling.
/// The stand-up is the body's to admit (`try_resize_feet_planted`): under a
/// ceiling lower than he stands, the ball keeps rolling and stands up where
/// there is room.
#[allow(clippy::type_complexity)]
pub fn tick_rolling(
    mut commands: Commands,
    collision: ambition_platformer2d::world::collision::CollisionWorld,
    mut bodies: Query<
        (
            Entity,
            &ambition_platformer2d::actor::MotionModel,
            &mut ae::BodyKinematics,
            &ae::BodyBaseSize,
            &Rolling,
            &ambition_platformer2d::world::ResolvedMotionFrame,
            Option<&ambition_platformer2d::platformer::lifecycle::InRoomInstance>,
        ),
    >,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    let tuning = spin_dash_tuning(&packs);
    let mut composed = ambition_platformer2d::world::collision::ComposedRooms::default();
    for (entity, motion, mut kin, base, rolling, frame, room) in &mut bodies {
        let ambition_platformer2d::actor::MotionModel::SurfaceMomentum(m) = motion else {
            continue;
        };
        // Airborne, speed is the world velocity's magnitude; riding, it is |v_t|.
        // A ball flying off a ramp must not un-ball at the apex just because its
        // tangential speed no longer exists.
        let speed = match m.state {
            ae::SurfaceMotion::Riding { v_t, .. } => v_t.abs(),
            ae::SurfaceMotion::Airborne => kin.vel.length(),
        };
        let ends = match rolling.ends {
            RollEnd::Slow => speed < tuning.exit_speed,
            RollEnd::Landing => matches!(m.state, ae::SurfaceMotion::Riding { .. }),
        };
        if !ends {
            continue;
        }
        // The walls as this body meets them. No live room (a bare test app):
        // nothing to clear.
        let stood = match composed.solids_for(&collision, room, entity) {
            Some(solids) => ae::try_resize_feet_planted(&mut kin, base.base_size, &solids, frame.down(),
                |block| matches!(block.kind, ae::BlockKind::Solid)),
            None => {
                kin.canonical_size = base.base_size;
                true
            }
        };
        if stood {
            commands.entity(entity).remove::<Rolling>();
        }
    }
}

/// A roll is not a run (Q181, a committed classic roll): while a spin dash's
/// ball rolls, the stick does not drive it, friction is a share of the run's
/// so it coasts, and holding back brakes it at a share of the run's brake.
/// The law is an effect on the momentum params the kernel reads
/// ([`ROLL_LAW`]), held while the ball is a [`RollEnd::Slow`] roll and
/// ended the tick it is not, so it follows the [`Rolling`] authority through
/// a stand-up, a restart or a rewind. A jump's ball keeps the run's law: it
/// stands up on landing, so a ground law would never apply to it.
pub fn hold_roll_law(mut bodies: Query<(Option<&Rolling>, &mut ae::BodyEffects), With<BallDash>>, packs: ambition_platformer2d::content::SelectedPacks) {
    let tuning = spin_dash_tuning(&packs);
    for (rolling, mut effects) in &mut bodies {
        let rolls = rolling.is_some_and(|rolling| rolling.ends == RollEnd::Slow);
        if rolls && !effects.holds(ROLL_LAW) {
            effects.grant(ROLL_LAW, &roll_law(&tuning), f32::MAX);
        } else if !rolls && effects.holds(ROLL_LAW) {
            effects.end(ROLL_LAW);
        }
    }
}

/// The terms of the roll's law: no drive, the tuning's shares of friction
/// and brake.
pub fn roll_law(tuning: &BallDashTuning) -> [(ae::NumericAttribute, ae::NumericOp); 3] {
    [
        (ae::NumericAttribute::GroundAccel, ae::NumericOp::Mul(0.0)),
        (ae::NumericAttribute::GroundFriction, ae::NumericOp::Mul(tuning.roll_friction_scale)),
        (ae::NumericAttribute::GroundBrake, ae::NumericOp::Mul(tuning.roll_brake_scale)),
    ]
}

/// Sanic's answer to "this body starts again".
///
/// The engine's reset clears only engine state. The charge in [`BallDash`],
/// the crouch edge in [`BallDashInput`], and the [`Rolling`] form are Sanic's
/// state, so without this a restarted body could keep a charge and fire it on
/// the next release, or stay balled up.
///
/// An observer, so it runs inside whichever tick did the restart. It is inert
/// for non-Sanic bodies, so it is registered unconditionally.
///
/// Standing up gives back the body's `BodyBaseSize`, as [`tick_rolling`] does.
pub fn clear_ball_dash_on_restart(
    restart: On<ae::BodyRestarted>,
    mut commands: Commands,
    mut charges: Query<(&mut BallDash, &mut BallDashInput)>,
    mut rolls: Query<(&ae::BodyBaseSize, &mut ae::BodyKinematics), With<Rolling>>,
) {
    let body = restart.entity;
    if let Ok((mut dash, mut input)) = charges.get_mut(body) {
        *dash = BallDash::default();
        *input = BallDashInput::default();
    }
    if let Ok((base, mut kin)) = rolls.get_mut(body) {
        kin.canonical_size = base.base_size;
        commands.entity(body).remove::<Rolling>();
    }
}

/// Mirror the physical roll authority (the [`Rolling`] component that shrinks
/// the body) onto the presentation fact the animation picker reads, so a
/// balled-up Sanic plays his looping `ball` row. Re-derived every frame, like
/// `aim_anim_active`: `BodyAnimFacts` booleans mirror live state. `Rolling`
/// (owned by `tick_ball_dash`/`tick_rolling`) is the one authority.
pub fn mirror_ball_anim_fact(
    mut bodies: Query<(
        Option<&Rolling>,
        &mut ambition_platformer2d::characters::actor::BodyAnimFacts,
    )>,
) {
    for (rolling, mut anim) in &mut bodies {
        let is_rolling = rolling.is_some();
        // Change-detection courtesy: only touch the component on a real edge.
        if anim.rolling != is_rolling {
            anim.rolling = is_rolling;
        }
    }
}

/// The spin dash's action-scheme declaration: it claims Sanic's Attack slot
/// and labels the button "Spin Dash". The behavior stays in this module (the
/// crouch-rev-release chord on `ActorControl`).
///
/// Sanic's rules give it to the driven body as a `DrivenTechniques` rule.
pub(crate) fn spin_dash_technique(
) -> ambition_platformer2d::entity_catalog::action_scheme::ActionSpec {
    use ambition_platformer2d::entity_catalog::action_scheme as sch;
    sch::ActionSpec {
        id: sch::ActionId::new("spin_dash"),
        slot: sch::ControlSlot::Attack,
        display_name: Some("Spin Dash".to_string()),
        visual: None,
        gate: sch::ActionGate::Technique("spin_dash".to_string()),
    }
}

/// Give the controlled body its charge state. Idempotent; runs every tick because
/// possession can hand control to a body that has never revved.
pub fn attach_ball_dash(
    mut commands: Commands,
    subject: Option<Res<ambition_platformer2d::platformer::markers::ControlledSubject>>,
    without: Query<(), (With<ae::BodyKinematics>, Without<BallDash>)>,
) {
    let Some(entity) = subject.and_then(|s| s.0) else {
        return;
    };
    if without.get(entity).is_ok() {
        commands
            .entity(entity)
            .insert((BallDash::default(), BallDashInput::default()));
    }
}

#[cfg(test)]
mod tests;
