//! The strike rules that several boss techniques share.
//!
//! A STRIKE is a run of ticks on which the boss presses the technique's key.
//!
//! [`once`]: fire on the first tick of a strike the boss is alive; a tick
//! with no press ends the strike.
//!
//! [`once_numbered`]: [`once`], and each strike that fires gets the next
//! number, from 0, in a record of its own. The number continues across
//! strikes (the entry keeps it on an idle tick): it names what the strike
//! makes (a summon's id).
//!
//! [`locked`]: the same, and the target is locked during the telegraph. Each
//! tick, for one boss:
//!
//! * dead: forget the lock and the strike;
//! * telegraphing this technique: lock the tracked target once, if there is
//!   one, and arm a new strike;
//! * not pressing: forget the lock and the strike;
//! * pressing, and the strike has not fired: FIRE at the lock, else at the
//!   tracked target, else at the boss itself; then forget the lock.
//!
//! The record lives under each technique's OWN schema key, so two techniques
//! never share a lock.

use ambition_boss_special_port::BossCaster;
use ambition_extension_sdk::{
    Attachment, Fault, FieldDecl, FieldKind, FieldRef, Invocation, SaveEligibility, SchemaKey,
    StateSchema, Value,
};

const LOCKED_TARGET: FieldRef = FieldRef(0);
const FIRED_THIS_STRIKE: FieldRef = FieldRef(1);
const ONCE_FIRED: FieldRef = FieldRef(0);

/// The record schema for [`once`].
pub fn once_schema(key: SchemaKey) -> StateSchema {
    StateSchema {
        key,
        attachment: Attachment::Body,
        save: SaveEligibility::Transient,
        fields: vec![FieldDecl::new(1, "fired_this_strike", FieldKind::Bool)],
    }
}

/// Advance the once-per-strike rule. `true` means: fire now.
pub fn once(inv: &mut Invocation<'_>, key: &SchemaKey, caster: &BossCaster) -> Result<bool, Fault> {
    let record = inv.state(key)?;
    let schema_fault = |error| Fault::Schema { schema: key.clone(), error };
    if !caster.pressed {
        record.set(ONCE_FIRED, Value::Bool(false)).map_err(schema_fault)?;
        return Ok(false);
    }
    let fired = record.get(ONCE_FIRED).map_err(schema_fault)?.as_bool().unwrap_or(false);
    if !caster.alive || fired {
        return Ok(false);
    }
    record.set(ONCE_FIRED, Value::Bool(true)).map_err(schema_fault)?;
    Ok(true)
}

/// The point [`locked`] holds now, before the strike fires at it.
pub fn lock(inv: &mut Invocation<'_>, key: &SchemaKey) -> Result<Option<[f32; 2]>, Fault> {
    let held = inv.state(key)?.get(LOCKED_TARGET).map_err(|error| Fault::Schema { schema: key.clone(), error })?;
    Ok(held.as_opt().flatten().and_then(Value::as_vec2))
}

const NEXT_NUMBER: FieldRef = FieldRef(0);

/// The record schema of [`once_numbered`]'s number. An entry keeps it on an
/// idle tick (`IdlePolicy::ResetStateExcept`): it continues across strikes.
pub fn number_schema(key: SchemaKey) -> StateSchema {
    StateSchema {
        key,
        attachment: Attachment::Body,
        save: SaveEligibility::Transient,
        fields: vec![FieldDecl::new(1, "next_number", FieldKind::U32)],
    }
}

/// Advance [`once`] under `strike`, and number each strike that fires, from
/// 0, under `number`. `Some(n)` means: fire now; this is strike `n`.
pub fn once_numbered(
    inv: &mut Invocation<'_>,
    strike: &SchemaKey,
    number: &SchemaKey,
    caster: &BossCaster,
) -> Result<Option<u32>, Fault> {
    if !once(inv, strike, caster)? {
        return Ok(None);
    }
    Ok(Some(next_number(inv, number)?))
}

/// The next number of the entry, from 0, under `number`.
pub fn next_number(inv: &mut Invocation<'_>, number: &SchemaKey) -> Result<u32, Fault> {
    let record = inv.state(number)?;
    let schema_fault = |error| Fault::Schema { schema: number.clone(), error };
    let n = record.get(NEXT_NUMBER).map_err(schema_fault)?.as_u32().unwrap_or(0);
    record.set(NEXT_NUMBER, Value::U32(n.wrapping_add(1))).map_err(schema_fault)?;
    Ok(n)
}

/// The record schema for [`locked`].
pub fn locked_schema(key: SchemaKey) -> StateSchema {
    StateSchema {
        key,
        attachment: Attachment::Body,
        save: SaveEligibility::Transient,
        fields: vec![
            FieldDecl::new(1, "locked_target", FieldKind::opt(FieldKind::Vec2)),
            FieldDecl::new(2, "fired_this_strike", FieldKind::Bool),
        ],
    }
}

/// Advance the locked-strike rule. `Some(point)` means: fire now, at `point`.
pub fn locked(
    inv: &mut Invocation<'_>,
    key: &SchemaKey,
    caster: &BossCaster,
) -> Result<Option<[f32; 2]>, Fault> {
    locked_when(inv, key, caster, true)
}

/// [`locked`], for a technique that cannot always fire. When the strike
/// would fire and `can_fire` is false, nothing changes: the strike stays
/// armed and fires on a later tick of it.
pub fn locked_when(
    inv: &mut Invocation<'_>,
    key: &SchemaKey,
    caster: &BossCaster,
    can_fire: bool,
) -> Result<Option<[f32; 2]>, Fault> {
    let record = inv.state(key)?;
    let field = |f| record.get(f).map_err(|error| Fault::Schema { schema: key.clone(), error });
    let locked = field(LOCKED_TARGET)?
        .as_opt()
        .flatten()
        .and_then(Value::as_vec2);
    let fired = field(FIRED_THIS_STRIKE)?.as_bool().unwrap_or(false);

    let (locked, fired, fire_at) = if !caster.alive {
        (None, false, None)
    } else if caster.telegraphing {
        (locked.or(caster.target), false, None)
    } else if !caster.pressed {
        (None, false, None)
    } else if fired {
        (locked, true, None)
    } else if !can_fire {
        (locked, false, None)
    } else {
        let at = locked.or(caster.target).unwrap_or(caster.position);
        (None, true, Some(at))
    };

    let record = inv.state(key)?;
    let set = |record: &mut ambition_extension_sdk::Record, f, v| {
        record.set(f, v).map_err(|error| Fault::Schema { schema: key.clone(), error })
    };
    set(record, LOCKED_TARGET, Value::Opt(locked.map(|v| Box::new(Value::Vec2(v)))))?;
    set(record, FIRED_THIS_STRIKE, Value::Bool(fired))?;
    Ok(fire_at)
}
