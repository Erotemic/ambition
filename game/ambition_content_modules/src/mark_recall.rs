//! Mark / Recall: while the body holds the mark/recall item, Attack puts its
//! mark where it stands, and Blink takes it back to the mark at once and
//! strikes there. A press of both is a mark. Driven bodies only. Migrated
//! from the native system (fast-iteration I4, body motion).
//!
//! The mark is the world's fact (`PlayerMark`): the beacon visual, the
//! session reset and the simulation view read it. The module asks to set it
//! (`ambition.items.set_mark`) and reads it (`ambition.items.mark`, which
//! gives no mark of another live room).

use ambition_combat_port::{
    BodySound, BodySoundPort, Destination, Effect, EffectPort, MarkPort, Where, SetMark, SetMarkPort, Strike,
    StrikePort, StrikeVolume, Transit, TransitPort, WieldedAlternatePort, WieldedUsePort, Wielder,
};
use ambition_extension_sdk::{native_module, 
    phases::WIELDED_USE, EntryDescriptor, EntryFn, Fault, IdlePolicy, Invocation, Limits,
    ModuleDescriptor, Port, PortKey, TriggerBinding,
};

/// The held item's id.
pub const ITEM: &str = "mark_recall";

/// The recall strike: lure enemies onto the mark, and recall in to hit them.
const STRIKE_RADIUS: f32 = 36.0;
const STRIKE_DAMAGE: i32 = 2;
const EFFECT: &str = "classic_burst";

fn entry(key: &'static str, trigger: PortKey, reads: Vec<PortKey>, requests: Vec<PortKey>, run: EntryFn) -> EntryDescriptor {
    EntryDescriptor {
        reads,
        limits: Limits { max_requests: requests.len() as u32 },
        requests,
        // Not pressed this tick: nothing to do, and no state to reset.
        on_idle: IdlePolicy::ResetState,
        ..EntryDescriptor::new(key, WIELDED_USE, TriggerBinding { port: trigger, selector: ITEM.into() }, run)
    }
}

pub fn module() -> ModuleDescriptor {
    ModuleDescriptor {
        entries: vec![
            entry(
                "mark",
                WieldedUsePort::KEY,
                Vec::new(),
                vec![SetMarkPort::KEY, BodySoundPort::KEY, EffectPort::KEY],
                mark,
            ),
            entry(
                "recall",
                WieldedAlternatePort::KEY,
                vec![MarkPort::KEY],
                vec![TransitPort::KEY, StrikePort::KEY, BodySoundPort::KEY, EffectPort::KEY],
                recall,
            ),
        ],
        ..native_module!(crate::PROVIDER, "mark_recall")
    }
}

fn mark(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let w: Wielder = inv.trigger::<WieldedUsePort>()?.clone();
    if !w.driven {
        return Ok(());
    }
    let here = Where::World(w.position);
    inv.submit::<SetMarkPort>(SetMark { at: here.clone() })?;
    inv.submit::<BodySoundPort>(BodySound {
        cue: "player.dash".into(),
        at: here.clone(),
    })?;
    inv.submit::<EffectPort>(Effect {
        at: here,
        fx: EFFECT.into(),
        scale: 0.4,
        angle: 0.0,
    })
}

fn recall(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let w: Wielder = inv.trigger::<WieldedAlternatePort>()?.clone();
    // A press of both is a mark, not a recall.
    if !w.driven || w.pressed {
        return Ok(());
    }
    let Some(at) = inv.observe::<MarkPort>()?.at else {
        return Ok(());
    };
    let there = Where::World(at);
    inv.submit::<TransitPort>(Transit {
        to: Destination::To(at),
        facing: None,
    })?;
    inv.submit::<StrikePort>(Strike {
        volume: StrikeVolume::Circle { at: there.clone(), radius: STRIKE_RADIUS },
        damage: STRIKE_DAMAGE,
        knockback: None,
    })?;
    inv.submit::<BodySoundPort>(BodySound {
        cue: "player.blink".into(),
        at: there.clone(),
    })?;
    inv.submit::<EffectPort>(Effect {
        at: there,
        fx: EFFECT.into(),
        scale: 0.6,
        angle: 0.0,
    })
}
