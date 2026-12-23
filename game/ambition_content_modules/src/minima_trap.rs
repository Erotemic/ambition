//! Minima trap: the telegraph lights the floor where the boss's target stood
//! when it began. On the first strike tick a pit of damage opens there, lit
//! for as long as it hurts, and a crawler appears beside it, on the boss's side.
//! Migrated from the native system (fast-iteration I4/I7).

use ambition_boss_special_port::{BossCaster, BossSpecialCast, BossSummon, BossSummonPort};
use ambition_combat_port::{AttackMark, AttackMarkPort, DamageBox, DamageBoxPort};
use ambition_extension_sdk::{
    phases::TECHNIQUE_EXECUTION, CodeIdentity, EntryCode, EntryDescriptor, Fault, IdlePolicy, Invocation,
    Limits, ModuleDescriptor, ModuleKey, Port, SchemaKey, TriggerBinding, API_VERSION,
};

use crate::{danger, strike};

/// The special-action key in `boss_profiles.ron`.
pub const KEY: &str = "minima_trap";

const HAZARD_DURATION_S: f32 = 5.0;
const DAMAGE: i32 = 2;
const HALF_EXTENT: [f32; 2] = [56.0, 24.0];
const KNOCKBACK: f32 = 1.4;
/// The summon id namespace (kept from the native trap, so saves and the
/// inspector see the same ids).
const MINION_LABEL: &str = "gradient_sentinel_minima_minion";
/// The pacifist crawler. A character id that names nothing makes a generic
/// body, so this must name a real character.
const MINION_CHARACTER: &str = "npc_puppy_slug";
const MINION_HALF_SIZE: [f32; 2] = [24.0, 11.0];
/// The crawler appears this far from the pit centre, toward the boss: outside
/// the pit's half width and the player's body, so it never appears on the
/// player.
const MINION_SPAWN_OFFSET: f32 = 90.0;

pub const STRIKE: SchemaKey = SchemaKey::new(crate::PROVIDER, "minima_trap.strike", 3);
/// The strike counter: it names the summons and continues across strikes.
pub const NUMBER: SchemaKey = SchemaKey::new(crate::PROVIDER, "minima_trap.number", 1);

pub fn module() -> ModuleDescriptor {
    ModuleDescriptor {
        key: ModuleKey::new(crate::PROVIDER, "minima_trap"),
        api: API_VERSION,
        code: CodeIdentity::StaticNative {
            build: None,
            crate_name: env!("CARGO_PKG_NAME").into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        schemas: vec![strike::locked_schema(STRIKE), strike::number_schema(NUMBER)],
        entries: vec![EntryDescriptor {
            replies: Vec::new(),
            key: "trap".into(),
            phase: TECHNIQUE_EXECUTION,
            trigger: TriggerBinding {
                port: BossSpecialCast::KEY,
                selector: KEY.into(),
            },
            reads: Vec::new(),
            writes: vec![STRIKE, NUMBER],
            requests: vec![DamageBoxPort::KEY, BossSummonPort::KEY, AttackMarkPort::KEY],
            after: Vec::new(),
            limits: Limits { max_requests: 3 },
            // An idle tick ends the strike; the number continues.
            on_idle: IdlePolicy::ResetStateExcept(vec![NUMBER]),
            run: EntryCode::Native(trap),
        }],
    }
}

fn trap(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let caster: BossCaster = inv.trigger::<BossSpecialCast>()?.clone();
    let Some(pit) = strike::locked(inv, &STRIKE, &caster)? else {
        if let Some(pit) = strike::lock(inv, &STRIKE)?.filter(|_| caster.telegraphing) {
            inv.submit::<AttackMarkPort>(danger::technique(0, (pit.into(), HALF_EXTENT.into()), caster.telegraph_progress, "ground", false))?;
        }
        return Ok(());
    };
    let number = strike::next_number(inv, &NUMBER)?;
    inv.submit::<AttackMarkPort>(AttackMark {
        hold_s: HAZARD_DURATION_S,
        ..danger::technique(1, (pit.into(), HALF_EXTENT.into()), 0.0, "ground", true)
    })?;
    inv.submit::<DamageBoxPort>(DamageBox {
        center: pit,
        half_extent: HALF_EXTENT,
        damage: DAMAGE,
        knockback: KNOCKBACK,
        lifetime_s: HAZARD_DURATION_S.max(0.05),
    })?;
    let to_boss_x = caster.position[0] - pit[0];
    // Boss straight above or below the pit: the left side, so the crawler is
    // never at the pit centre.
    let side = if to_boss_x.abs() < f32::EPSILON { -1.0 } else { to_boss_x.signum() };
    inv.submit::<BossSummonPort>(BossSummon {
        label: MINION_LABEL.into(),
        serial: vec![number],
        position: [pit[0] + side * MINION_SPAWN_OFFSET, pit[1]],
        half_size: MINION_HALF_SIZE,
        character_id: MINION_CHARACTER.into(),
        health: None,
        keeps_contact_damage: true,
        side: ambition_boss_special_port::SummonSide::Enemy,
        holds: Vec::new(),
    })?;
    Ok(())
}
