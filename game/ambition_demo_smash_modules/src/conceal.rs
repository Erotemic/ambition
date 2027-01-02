//! A fighter goes out of sight for a moment.
//!
//! When a move authors `smash.conceal`, the body holds the engine's status
//! [`CONCEALED`]: it is drawn as bent light, it has no name tag, and a
//! computer player that is not beside it loses it from view. It is not
//! protected: a blow that finds it hits.
//!
//! The body comes into view when its time is over, when its move ends for any
//! reason (or, if the hiding outlasts the move, when it starts another one),
//! when it is hit, and when a move asks for 0 seconds. The clock is a record
//! on the body, so a rewind restores it, and no toggle can stay on.

use ambition_combat_port::BodyPort;
use ambition_combat_port::status::CONCEALED;
use ambition_combat_port::{HitReceptionsPort, HoldStatus, HoldStatusPort, MoveEffect, MoveEffectPort, StatusTickPort};
use ambition_extension_sdk::{
    native_module,
    phases::{HIT_REACTION, TECHNIQUE_EXECUTION},
    record, EntryDescriptor, Fault, Invocation, Limits, ModuleDescriptor, Port, SchemaKey, TriggerBinding,
};

/// The effect key a move authors to hide its fighter.
pub const CONCEAL: &str = "smash.conceal";

const TICK: &str = "smash.concealed_tick";
const STRUCK: &str = "smash.concealed_struck";

record! {
    /// What is left of a body's concealment.
    pub struct Hidden = SchemaKey::new(crate::PROVIDER, "conceal.hidden", 1);
    /// World seconds left.
    1 remaining_s: f32,
    /// The use of the move that hid it.
    2 cast: Option<u32>,
    /// It stays hidden after that move.
    3 outlasts_move: bool,
}

pub fn module() -> ModuleDescriptor {
    let module = native_module!(crate::PROVIDER, "conceal");
    let tick_path = format!("{}/{TICK}", module.key);
    let entry = |key, phase, port, selector: &str, run| EntryDescriptor {
        requests: vec![HoldStatusPort::KEY],
        limits: Limits { max_requests: 1 },
        ..EntryDescriptor::new(key, phase, TriggerBinding { port, selector: selector.to_owned().into() }, run)
    };
    ModuleDescriptor {
        schemas: vec![Hidden::schema()],
        entries: vec![
            EntryDescriptor {
                writes: vec![Hidden::KEY],
                reads: vec![BodyPort::KEY],
                ..entry(TICK, TECHNIQUE_EXECUTION, StatusTickPort::KEY, CONCEALED, spend)
            },
            EntryDescriptor {
                writes: vec![Hidden::KEY],
                reads: vec![BodyPort::KEY],
                // A new concealment on the tick that an old one ends stays.
                after: vec![tick_path.into()],
                ..entry(CONCEAL, TECHNIQUE_EXECUTION, MoveEffectPort::KEY, CONCEAL, hide)
            },
            entry(STRUCK, HIT_REACTION, HitReceptionsPort::KEY, CONCEALED, struck),
        ],
        ..module
    }
}

fn status(held: bool) -> HoldStatus {
    HoldStatus { kind: CONCEALED.into(), held }
}

fn hidden_of(special: &MoveEffect, cast: Option<u32>) -> Result<Hidden, Fault> {
    Ok(Hidden { remaining_s: special.need("seconds")?, cast, outlasts_move: special.flag("outlasts_move").unwrap_or(false) })
}

fn hide(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let special = inv.trigger::<MoveEffectPort>()?.clone();
    let cast = inv.observe::<BodyPort>()?.as_ref().and_then(|b| b.r#move.as_ref().map(|m|m.occurrence));
    let hidden = hidden_of(&special, cast)?;
    let held = hidden.remaining_s > 0.0;
    hidden.store(inv)?;
    inv.submit::<HoldStatusPort>(status(held))
}

/// Does `hidden` go on while the body plays `playing`?
fn stays(hidden: &Hidden, playing: Option<u32>) -> bool {
    hidden.remaining_s > 0.0 && (playing == hidden.cast || (hidden.outlasts_move && playing.is_none()))
}

fn spend(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let mut hidden = Hidden::load(inv)?;
    hidden.remaining_s -= inv.dt();
    let playing = inv.observe::<BodyPort>()?.as_ref().and_then(|b| b.r#move.as_ref().map(|m|m.occurrence));
    let stays = stays(&hidden, playing);
    hidden.store(inv)?;
    if stays { Ok(()) } else { inv.submit::<HoldStatusPort>(status(false)) }
}

/// A blow that lands shows her.
fn struck(inv: &mut Invocation<'_>) -> Result<(), Fault> {
    let hit = inv.trigger::<HitReceptionsPort>()?.events.iter().any(|event| event.incoming && event.damage > 0);
    if hit { inv.submit::<HoldStatusPort>(status(false)) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_combat_port::SpecialParam;

    #[test]
    fn a_concealment_ends_with_its_time_its_move_or_the_next_move() {
        let within = Hidden { remaining_s: 0.2, cast: Some(4), outlasts_move: false };
        assert!(stays(&within, Some(4)));
        assert!(!stays(&within, None), "the move was cut off and she stayed hidden");
        assert!(!stays(&Hidden { remaining_s: 0.0, ..within.clone() }, Some(4)));
        let after = Hidden { outlasts_move: true, ..within };
        assert!(stays(&after, Some(4)) && stays(&after, None));
        assert!(!stays(&after, Some(5)), "a strike from hiding shows her");
    }

    #[test]
    fn a_move_with_no_time_is_a_fault() {
        let effect = |params| MoveEffect { position: [0.0, 0.0], facing: 1.0, params, ..Default::default() };
        assert!(hidden_of(&effect(Vec::new()), None).is_err());
        let hidden = hidden_of(&effect(vec![("seconds".into(), SpecialParam::Number(0.4))]), Some(2)).unwrap();
        assert_eq!((hidden.remaining_s, hidden.cast, hidden.outlasts_move), (0.4, Some(2), false));
    }
}
