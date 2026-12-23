//! Saddle point: on the first strike tick a damage arm appears across the
//! boss, horizontal; every period the arm turns (vertical, then horizontal
//! again), each new arm where the boss is at that moment. The arm goes when
//! the strike ends. Migrated from the native system (fast-iteration I4/I7):
//! the arm is a HELD box, so the module names a slot and a generation and the
//! combat domain owns the entity.

use ambition_boss_special_port::{BossCaster, BossSpecialCast};
use ambition_combat_port::{AttackMark, AttackMarkPort, HeldDamageBox, HeldDamageBoxPort};
use ambition_extension_sdk::{
    phases::TECHNIQUE_EXECUTION, record, CodeIdentity, EntryCode, EntryDescriptor, Fault, IdlePolicy,
    Invocation, Limits, ModuleDescriptor, ModuleKey, Port, SchemaKey, TriggerBinding, API_VERSION,
};

use bevy_math::Vec2;

use crate::danger;

/// The special-action key in `boss_profiles.ron`.
pub const KEY: &str = "saddle_point";

const ARM_LENGTH: f32 = 220.0;
const ARM_THICKNESS: f32 = 36.0;
const AXIS_PERIOD_S: f32 = 1.2;
const DAMAGE: i32 = 2;
const KNOCKBACK: f32 = 1.6;
/// How long before a turn the next arm is lit.
const TURN_WARNING_S: f32 = 0.6;
/// The module's one held box.
const ARM: u32 = 0;

record! {
    /// The strike and its arm.
    pub struct Cross = SchemaKey::new(crate::PROVIDER, "saddle_point.cross", 1);
    1 strike_active: bool,
    2 axis_horizontal: bool,
    /// Gameplay seconds until the arm turns.
    3 axis_remaining_s: f32,
    /// The arm's generation: each new arm is the next one.
    4 generation: u32,
    /// Where the current arm was put. It does not follow the boss.
    5 arm_center: [f32; 2],
    /// False after the boss died: no arm until the next turn.
    6 holding: bool,
}

pub fn module() -> ModuleDescriptor {
    ModuleDescriptor {
        key: ModuleKey::new(crate::PROVIDER, "saddle_point"),
        api: API_VERSION,
        code: CodeIdentity::StaticNative {
            build: None,
            crate_name: env!("CARGO_PKG_NAME").into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        schemas: vec![Cross::schema()],
        entries: vec![EntryDescriptor {
            replies: Vec::new(),
            key: "cross".into(),
            phase: TECHNIQUE_EXECUTION,
            trigger: TriggerBinding {
                port: BossSpecialCast::KEY,
                selector: KEY.into(),
            },
            reads: Vec::new(),
            writes: vec![Cross::KEY],
            requests: vec![HeldDamageBoxPort::KEY, AttackMarkPort::KEY],
            after: Vec::new(),
            limits: Limits { max_requests: 5 },
            // An idle tick ends the strike: the records go back to initial and,
            // with nothing submitted, the combat domain takes the arm away.
            on_idle: IdlePolicy::ResetState,
            run: EntryCode::Native(cross),
        }],
    }
}

/// Light along an arm, out from its middle both ways, in `slot` and the next.
fn arm_light(inv: &mut Invocation<'_>, slot: u32, center: [f32; 2], horizontal: bool, progress: f32, live: bool) -> Result<(), Fault> {
    let way = if horizontal { Vec2::X } else { Vec2::Y };
    for (side, out) in [way, -way].into_iter().enumerate() {
        let half = Vec2::new(ARM_LENGTH * 0.5, ARM_THICKNESS);
        inv.submit::<AttackMarkPort>(AttackMark {
            angle: out.to_angle(),
            ..danger::technique(slot + side as u32, (Vec2::from(center) + out * half.x, half), progress, "band", live)
        })?;
    }
    Ok(())
}

fn cross(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let caster: BossCaster = inv.trigger::<BossSpecialCast>()?.clone();
    let dt = inv.dt();
    let mut c = Cross::load(inv)?;
    let period = AXIS_PERIOD_S.max(0.05);
    if !caster.pressed {
        // Not pressing (a telegraph): no strike, no arm.
        c.strike_active = false;
        c.axis_remaining_s = 0.0;
        c.holding = false;
    } else if !caster.alive {
        // A dead boss holds no arm; the strike is not reset.
        c.holding = false;
    } else if !c.strike_active {
        c.axis_horizontal = true;
        c.axis_remaining_s = period;
        c.strike_active = true;
        c.generation = c.generation.wrapping_add(1);
        c.arm_center = caster.position;
        c.holding = true;
    } else {
        c.axis_remaining_s = (c.axis_remaining_s - dt).max(0.0);
        if c.axis_remaining_s <= 0.0 {
            c.axis_horizontal = !c.axis_horizontal;
            c.axis_remaining_s = period;
            c.generation = c.generation.wrapping_add(1);
            c.arm_center = caster.position;
            c.holding = true;
        }
    }

    c.store(inv)?;

    // Each arm is lit before it hurts and while it does: the first through the
    // telegraph, each next one at the end of the arm before it.
    if caster.alive && caster.telegraphing {
        arm_light(inv, 0, caster.position, true, caster.telegraph_progress, false)?;
    } else if c.holding {
        arm_light(inv, 0, c.arm_center, c.axis_horizontal, 0.0, true)?;
        if c.axis_remaining_s < TURN_WARNING_S {
            arm_light(inv, 2, caster.position, !c.axis_horizontal, 1.0 - c.axis_remaining_s / TURN_WARNING_S, false)?;
        }
    }
    if c.holding {
        let half_extent = if c.axis_horizontal {
            [ARM_LENGTH, ARM_THICKNESS]
        } else {
            [ARM_THICKNESS, ARM_LENGTH]
        };
        inv.submit::<HeldDamageBoxPort>(HeldDamageBox {
            slot: ARM,
            generation: c.generation,
            center: c.arm_center,
            half_extent,
            damage: DAMAGE,
            knockback: KNOCKBACK,
            lifetime_s: period * 2.0,
        })?;
    }
    Ok(())
}
