//! A body's statuses: state a module puts on a body and ticks there.
//!
//! A move that leaves something on a body for a while (a slowed clock, a dash
//! that carries, a fuse) keeps that state in its module's records on the
//! body, and holds a status of its own kind there. The world ticks each body
//! that holds a status through the entries bound to that kind
//! ([`StatusTickPort`]), so the module spends its clock and decides the end;
//! the engine keeps no component per move.
//!
//! The verbs a status's module needs that are not elsewhere live here too: a
//! body's clock scale ([`TimeScalePort`]), how much of a status is left for a
//! player to read ([`StatusClockPort`]), and whether the body is in play
//! ([`InPlayPort`]).

/// The status of a body that is hard to see. The engine knows this one name:
/// a body that holds it is drawn as bent light, has no name tag, and is lost
/// to an autonomous fighter that is not beside it.
pub const CONCEALED: &str = "ambition.concealed";

use ambition_extension_sdk::wire::{self, WireError, WireReader};
use ambition_extension_sdk::{Port, PortKey, PortRole};

/// The request port marker for holding or letting go of a status.
///
/// Port card:
///
/// * **Operation** — with `held`, the body the invocation ran for holds the
///   status `kind` (holding one it holds already changes nothing); without
///   it, the body lets go of it (letting go of one it does not hold changes
///   nothing). A kind is a module's own name (`smash.dilated`). An empty kind
///   is refused.
/// * **Owner** — `ambition_combat::extension::status` (`BodyStatuses`, rollback
///   state).
/// * **Scope** — the body the invocation ran for.
/// * **Time** — `technique_execution`, `hit_reaction` (a strike leaves a
///   status on the body it struck) and `actor_think` (a controller puts one
///   on its own body). Requests of one phase apply in the order they were
///   submitted, across invocations, so an entry that lets go of a status and
///   a later entry that holds it again leave it held. A status held this
///   tick is first ticked on the next tick.
pub struct HoldStatusPort;

#[derive(Clone, Debug, PartialEq)]
pub struct HoldStatus {
    pub kind: String,
    pub held: bool,
}

impl Port for HoldStatusPort {
    const KEY: PortKey = PortKey::new("ambition.body.hold_status", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = HoldStatus;

    fn encode(v: &HoldStatus, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<HoldStatus, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    HoldStatus {
        /// The status: a module's own name (`smash.dilated`).
        kind: String,
        /// `true` to hold it, `false` to let go of it.
        held: bool,
    }
}

ambition_extension_sdk::script_port!(HoldStatusPort);

/// The trigger port marker for one tick of a status a body holds.
///
/// Port card:
///
/// * **Operation** — a body holds the status whose kind is the selector this
///   tick. The entry's records are the body's, so it reads and spends the
///   state its module left there.
/// * **Control** — a status is a behaviour attached to the body, not a
///   controller: it is ticked whoever drives the body (its own brain, a
///   player, a script that holds it), and a change of controller neither
///   ends it nor skips a tick. A controller's hook is `actor_think`, which a
///   driven body leaves.
/// * **Owner** — `ambition_combat::extension::status`.
/// * **Scope** — the body. One invocation for EACH body that holds a bound
///   kind, EACH tick with a gameplay step greater than zero (a paused world
///   ticks no status), in the order of the bodies' simulation identity, then
///   their entity.
/// * **Time** — `technique_execution`. An entry that must run before another
///   entry of its module on the same tick (spend an old clock before a new
///   one is set) names it in `after`.
/// * **Read model** — world units, +Y down. `facing` is the sign of the
///   body's facing (`1.0` or `-1.0`). `Invocation::dt` is the world's step,
///   not the body's own clock, so a clock a status spends is not stretched by
///   a slow it put on the body.
pub struct StatusTickPort;

#[derive(Clone, Debug, PartialEq)]
pub struct StatusTick {
    pub position: [f32; 2],
    pub facing: f32,
}

impl Port for StatusTickPort {
    const KEY: PortKey = PortKey::new("ambition.body.status_tick", 1);
    const ROLE: PortRole = PortRole::Trigger;
    type Value = StatusTick;

    fn encode(v: &StatusTick, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<StatusTick, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    StatusTick {
        /// The body's centre (world units, +Y down).
        position: [f32; 2],
        /// The sign of the way it faces (`1.0` or `-1.0`).
        facing: f32,
    }
}

ambition_extension_sdk::script_port!(StatusTickPort);

/// The request port marker for a body's clock scale.
///
/// Port card:
///
/// * **Operation** — the body the invocation ran for runs at `scale` of the
///   world's clock (its `ProperTimeScale`), until a later request sets
///   another; `1.0` is its own clock. A scale that is not finite or not more
///   than 0 is refused: a body's clock does not stop or run backwards here.
///   Two requests of one tick apply in the order they were submitted.
/// * **Owner** — `ambition_combat::extension::status`.
/// * **Scope** — the body the invocation ran for.
/// * **Time** — `technique_execution`. The body's own step reads it from the
///   next tick.
pub struct TimeScalePort;

#[derive(Clone, Debug, PartialEq)]
pub struct TimeScale {
    pub scale: f32,
}

impl Port for TimeScalePort {
    const KEY: PortKey = PortKey::new("ambition.body.time_scale", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = TimeScale;

    fn encode(v: &TimeScale, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<TimeScale, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

/// The request port marker for how much of a status is left.
///
/// Port card:
///
/// * **Operation** — the status `kind` of the body the invocation ran for has
///   `remaining` of it left, `1.0` fresh down to `0.0` (clamped), until a
///   later request says another. A player reads it as a clock drawn on the
///   body while the body holds the status; letting go of the status takes
///   its clock away. An empty kind and a `remaining` that is not finite are
///   refused.
/// * **Owner** — `ambition_combat::extension::status` (`StatusClocks`), read
///   by the body-clock view.
/// * **Scope** — the body the invocation ran for.
/// * **Time** — `technique_execution`.
pub struct StatusClockPort;

#[derive(Clone, Debug, PartialEq)]
pub struct StatusClock {
    pub kind: String,
    pub remaining: f32,
}

impl Port for StatusClockPort {
    const KEY: PortKey = PortKey::new("ambition.body.status_clock", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = StatusClock;

    fn encode(v: &StatusClock, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<StatusClock, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

/// The observation port marker for whether a body is in play.
///
/// Port card:
///
/// * **Operation** — `true` while the body the invocation ran for is in play;
///   `false` while it is out of it (knocked out and waiting for its next
///   stock, or out of the match), when a status that lives as long as a
///   stock ends.
/// * **Owner** — `ambition_combat::extension::status` (`OutOfPlay`).
/// * **Scope** — the body the invocation ran for.
/// * **Time** — offered in `technique_execution`; read when the entry runs.
/// * **Absence** — absent for a scope that is not a body.
pub struct InPlayPort;

ambition_extension_sdk::port_record! {
    TimeScale {
        /// The body's clock rate from the next tick. It must be finite and positive.
        scale: f32,
    }
}
ambition_extension_sdk::port_record! {
    StatusClock {
        kind: String,
        /// The remaining fraction, clamped to 0 through 1.
        remaining: f32,
    }
}
ambition_extension_sdk::script_port!(TimeScalePort);
ambition_extension_sdk::script_port!(StatusClockPort);
ambition_extension_sdk::script_port!(InPlayPort);

impl Port for InPlayPort {
    const KEY: PortKey = PortKey::new("ambition.body.in_play", 1);
    const ROLE: PortRole = PortRole::Observation;
    type Value = bool;

    fn encode(v: &bool, out: &mut Vec<u8>) {
        wire::put_bool(out, *v);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<bool, WireError> {
        r.bool()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip<P: Port + ambition_extension_sdk::script::ScriptPort>(value: P::Value) -> P::Value {
        let mut bytes = Vec::new();
        P::encode(&value, &mut bytes);
        let scripted = P::from_script(&P::to_script(&value)).unwrap();
        let mut script_bytes = Vec::new();
        P::encode(&scripted, &mut script_bytes);
        assert_eq!(script_bytes, bytes);
        P::decode(&mut WireReader::new(&bytes)).unwrap()
    }

    /// Each status value decodes to what was encoded.
    #[test]
    fn status_values_cross_the_wire_unchanged() {
        let hold = HoldStatus { kind: "smash.dilated".into(), held: true };
        assert_eq!(round_trip::<HoldStatusPort>(hold.clone()), hold);
        let tick = StatusTick { position: [3.0, -4.5], facing: -1.0 };
        assert_eq!(round_trip::<StatusTickPort>(tick.clone()), tick);
        assert_eq!(round_trip::<TimeScalePort>(TimeScale { scale: 0.35 }), TimeScale { scale: 0.35 });
        let clock = StatusClock { kind: "smash.marked".into(), remaining: 0.5 };
        assert_eq!(round_trip::<StatusClockPort>(clock.clone()), clock);
        assert!(!round_trip::<InPlayPort>(false) && round_trip::<InPlayPort>(true));
    }

    /// Described structurally, the hold and the tick keep the bytes their
    /// hand-written codecs published: built modules read them.
    #[test]
    fn the_described_status_ports_keep_their_bytes() {
        let hold = HoldStatus { kind: "smash.dilated".into(), held: true };
        let (mut described, mut by_hand) = (Vec::new(), Vec::new());
        HoldStatusPort::encode(&hold, &mut described);
        wire::put_str(&mut by_hand, &hold.kind);
        wire::put_bool(&mut by_hand, hold.held);
        assert_eq!(described, by_hand);
        let tick = StatusTick { position: [3.0, -4.5], facing: -1.0 };
        let (mut described, mut by_hand) = (Vec::new(), Vec::new());
        StatusTickPort::encode(&tick, &mut described);
        wire::put_f32(&mut by_hand, tick.position[0]);
        wire::put_f32(&mut by_hand, tick.position[1]);
        wire::put_f32(&mut by_hand, tick.facing);
        assert_eq!(described, by_hand);
    }
}
