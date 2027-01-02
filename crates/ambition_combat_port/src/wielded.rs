//! The held-item domain's extension ports: a body uses the item it holds,
//! pays for it from its resource bank, and is heard doing it.

use ambition_extension_sdk::wire::{self, WireError, WireReader};
use ambition_extension_sdk::{Port, PortKey, PortRole};

/// The trigger port marker for a wielded item's use.
///
/// Port card (`docs/planning/engine/extension-domain-contracts.md`):
///
/// * **Operation** — a body holds an item and may use it. The entry's
///   selector is the `script` of the held item, or its id when it has none
///   (`HeldItemSpec::script_selector`, for example `shockwave`).
/// * **Owner** — `ambition_abilities::extension`, which reads the body's
///   resolved control frame (`ActorControl`, written alike by a player's input
///   and by an NPC brain), its kinematics, gravity frame and resource bank.
/// * **Scope** — one invocation for EACH body holding a bound item, EACH tick
///   the phase runs. An invocation is IDLE when [`Wielder::pressed`] is false.
/// * **Time** — `wielded_use`; every value is this tick's settled value.
/// * **Read model** — world units, +Y down. `frame_side` and `frame_down` are
///   the body's gravity basis: a body-local vector `(x, y)` is
///   `frame_side * x + frame_down * y` in the world ([`Wielder::to_world`]).
///   `aim_local` is body-local: the aim stick, else the movement stick, else
///   the facing.
/// * **Absence** — `mana` is `None` when the body has no mana pool.
///   `names_spawns` is false when the body has no simulation identity or no
///   mint stream: a spawn it asks for is refused (ADR 0030).
///   `cooldown_ready` is true when the body has no movement cooldown yet.
/// * **Replay** — derived each tick from rollback state.
pub struct WieldedUsePort;

/// The body that holds the item, at the read cut.
#[derive(Clone, Debug, PartialEq)]
pub struct Wielder {
    /// The id of the item. Empty for a technique, which is no item.
    pub item: String,
    /// Attack pressed this tick, and not as the throw gesture (Shield held).
    pub pressed: bool,
    /// True when a seat drives the body (a player), not a brain.
    pub driven: bool,
    pub position: [f32; 2],
    /// The body's full size.
    pub size: [f32; 2],
    /// `1.0` faces +x (body-local), `-1.0` faces -x.
    pub facing: f32,
    pub frame_side: [f32; 2],
    pub frame_down: [f32; 2],
    pub aim_local: [f32; 2],
    /// The body's mana now, before any use this tick.
    pub mana: Option<f32>,
    /// The body can name what it spawns (it has a `SimId` and a
    /// `SimIdCounter`). A module that asked is never refused by
    /// `ambition.world.spawn_module_entity`.
    pub names_spawns: bool,
    /// The shared movement-ability cooldown does not run (after it ticks
    /// this tick). A module that asked is never refused by
    /// `ambition.abilities.movement_cooldown`.
    pub cooldown_ready: bool,
    /// The body moves by the swept kernel (`MotionModel::AxisSwept`).
    pub swept: bool,
    /// The body hangs on a held rope (`ambition.motion.hang_on_rope`).
    pub on_rope: bool,
}

/// A bank pays a cost when it holds at least the cost less this. The bank's
/// own rule (`ActorResources::can_pay`); `ambition_abilities::extension` tests
/// that the two agree.
pub const PAY_EPSILON: f32 = 1e-6;

impl Wielder {
    /// A body-local vector in the world.
    pub fn to_world(&self, local: [f32; 2]) -> [f32; 2] {
        [
            self.frame_side[0] * local[0] + self.frame_down[0] * local[1],
            self.frame_side[1] * local[0] + self.frame_down[1] * local[1],
        ]
    }

    /// A body-local box half size in the world (the axis-aligned box that
    /// holds the turned box).
    pub fn to_world_half(&self, half: [f32; 2]) -> [f32; 2] {
        [
            (self.frame_side[0] * half[0]).abs() + (self.frame_down[0] * half[1]).abs(),
            (self.frame_side[1] * half[0]).abs() + (self.frame_down[1] * half[1]).abs(),
        ]
    }

    /// True when the body's mana pays `cost`.
    pub fn can_pay_mana(&self, cost: f32) -> bool {
        self.mana.is_some_and(|mana| mana + PAY_EPSILON >= cost)
    }
}

impl Port for WieldedUsePort {
    const KEY: PortKey = PortKey::new("ambition.items.wielded_use", 6);
    const ROLE: PortRole = PortRole::Trigger;
    type Value = Wielder;

    fn encode(v: &Wielder, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<Wielder, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    Wielder {
        /// The id of the held item: many items can have one script, which then
        /// reads the row of this one in a table. Empty for `technique_use`.
        item: String,
        /// Attack was pressed this tick. For `technique_use`, this is the
        /// technique's slot. The alternate-use trigger still reports Attack.
        pressed: bool,
        /// A participant drives this body.
        driven: bool,
        /// The body's centre in world units, +Y down.
        position: [f32; 2],
        /// The body's width and height in world units.
        size: [f32; 2],
        /// The body's facing: +1 or -1 in its local frame.
        facing: f32,
        /// The side axis of the body's gravity frame.
        frame_side: [f32; 2],
        /// The down axis of the body's gravity frame.
        frame_down: [f32; 2],
        /// The aim in the body's local frame.
        aim_local: [f32; 2],
        /// The available mana, or `()` when the body has no mana pool.
        mana: Option<f32>,
        /// The body can give its spawns a simulation identity.
        names_spawns: bool,
        /// The shared movement cooldown is ready.
        cooldown_ready: bool,
        /// The body uses the swept motion model.
        swept: bool,
        /// The body hangs on a held rope (a grapple's).
        on_rope: bool,
    }
}

ambition_extension_sdk::script_port!(WieldedUsePort);

/// The trigger port marker for the alternate use of a wielded item: the
/// Blink press.
///
/// Port card (`docs/planning/engine/extension-domain-contracts.md`):
///
/// * **Operation** — a body holds an item and presses Blink. The selector is
///   the held item's id. The value is the same [`Wielder`] as
///   [`WieldedUsePort`]'s: `pressed` says whether Attack is pressed in the
///   same tick.
/// * **Owner** — `ambition_abilities::extension`.
/// * **Scope** — one invocation for EACH body holding a bound item, EACH tick
///   the phase runs. An invocation is IDLE when Blink is not pressed.
/// * **Time** — `wielded_use`; every value is this tick's settled value.
/// * **Replay** — derived each tick from rollback state.
pub struct WieldedAlternatePort;

impl Port for WieldedAlternatePort {
    const KEY: PortKey = PortKey::new("ambition.items.wielded_alternate", 3);
    const ROLE: PortRole = PortRole::Trigger;
    type Value = Wielder;

    fn encode(v: &Wielder, out: &mut Vec<u8>) {
        WieldedUsePort::encode(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<Wielder, WireError> {
        WieldedUsePort::decode(r)
    }
}

ambition_extension_sdk::script_port!(WieldedAlternatePort);

/// The observation port marker for a body's mark: the place a mark/recall
/// item marked.
///
/// Port card:
///
/// * **Operation** — where the body's mark is, if it has one in the live room
///   the body is in now. A mark is a place in ONE live room: a mark of
///   another room is no mark here (`PlayerMark::room`).
/// * **Owner** — `ambition_abilities::extension` (`PlayerMark`).
/// * **Time** — `wielded_use`, at the read cut.
/// * **Absence** — never absent for a body: `at` is `None` when it has no
///   mark here.
pub struct MarkPort;

#[derive(Clone, Debug, PartialEq)]
pub struct MarkView {
    pub at: Option<[f32; 2]>,
}

impl Port for MarkPort {
    const KEY: PortKey = PortKey::new("ambition.items.mark", 1);
    const ROLE: PortRole = PortRole::Observation;
    type Value = MarkView;

    fn encode(v: &MarkView, out: &mut Vec<u8>) {
        wire::put_opt(out, v.at, wire::put_vec2);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<MarkView, WireError> {
        Ok(MarkView { at: r.opt(WireReader::vec2)? })
    }
}

/// How far the host casts along a body's aim for [`AimCastPort`]. A module
/// that reaches less far reads [`AimHit::distance`].
pub const AIM_CAST_REACH: f32 = 600.0;

/// The observation port marker for what a line along a body's aim meets.
///
/// Port card:
///
/// * **Operation** — the first solid of the live room the body is in, along
///   the body's aim (`Wielder::aim_local` in the world, made unit) from its
///   position, within [`AIM_CAST_REACH`]: where the line meets it and how
///   far that is. The composed walls: a moving platform or an ECS solid
///   stops the line; a one-way platform does not. `body` is the first other
///   body with health in the same room the line crosses before the wall
///   (where it enters the body's box), and `item` the first loose item there
///   (a held item lying in the world).
/// * **Owner** — `ambition_abilities::extension` (the collision world).
/// * **Time** — `wielded_use`, at the read cut. The host casts only for an
///   entry that runs, so an idle tick costs nothing.
/// * **Absence** — never absent for a body: `hit` is `None` when the aim has
///   no direction or meets no solid within the reach; `body` and `item` are
///   `None` when the line crosses none before the wall.
pub struct AimCastPort;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AimHit {
    pub at: [f32; 2],
    pub distance: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AimCast {
    pub hit: Option<AimHit>,
    pub body: Option<AimHit>,
    pub item: Option<AimHit>,
}

impl Port for AimCastPort {
    const KEY: PortKey = PortKey::new("ambition.items.aim_cast", 2);
    const ROLE: PortRole = PortRole::Observation;
    type Value = AimCast;

    fn encode(v: &AimCast, out: &mut Vec<u8>) {
        for hit in [v.hit, v.body, v.item] {
            wire::put_opt(out, hit, |out, hit| {
                wire::put_vec2(out, hit.at);
                wire::put_f32(out, hit.distance);
            });
        }
    }

    fn decode(r: &mut WireReader<'_>) -> Result<AimCast, WireError> {
        let mut hit = || r.opt(|r| Ok(AimHit { at: r.vec2()?, distance: r.f32()? }));
        Ok(AimCast { hit: hit()?, body: hit()?, item: hit()? })
    }
}

/// The request port marker for reeling a loose item in.
///
/// Port card:
///
/// * **Operation** — the loose item (a held item lying in the world) in the
///   live room the body is in whose box holds `at` (the nearest, if two do)
///   is thrown back to the body: it flies on an arc under its own gravity
///   that reaches the body's position in `flight_s` seconds, and the body
///   takes it as it takes any item lying at its feet.
/// * **Owner** — `ambition_abilities::extension` (the item's motion).
/// * **Refusal** — no loose item holds `at`: nothing moves.
/// * **Time** — `wielded_use`, after the body stepped: the item flies from
///   the next tick.
pub struct ReelInItemPort;

#[derive(Clone, Debug, PartialEq)]
pub struct ReelInItem {
    pub at: [f32; 2],
    pub flight_s: f32,
}

impl Port for ReelInItemPort {
    const KEY: PortKey = PortKey::new("ambition.items.reel_in", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = ReelInItem;

    fn encode(v: &ReelInItem, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<ReelInItem, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    ReelInItem {
        /// A point in the item's box: where the line caught it (world frame).
        at: [f32; 2],
        /// How long the item flies back to the body, in seconds.
        flight_s: f32,
    }
}

ambition_extension_sdk::script_port!(ReelInItemPort);

/// The request port marker for setting a body's mark.
///
/// Port card:
///
/// * **Operation** — put the body's mark at `at`, in the live room the body
///   is in (its stamp), in place of any mark it had.
/// * **Owner** — `ambition_abilities::extension` (`PlayerMark`, which the
///   beacon visual, the session reset and the simulation view read).
/// * **Time** — `wielded_use`, this tick.
pub struct SetMarkPort;

#[derive(Clone, Debug, PartialEq)]
pub struct SetMark {
    pub at: crate::Where,
}

impl Port for SetMarkPort {
    const KEY: PortKey = PortKey::new("ambition.items.set_mark", 2);
    const ROLE: PortRole = PortRole::Request;
    type Value = SetMark;

    fn encode(v: &SetMark, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(&v.at, out);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<SetMark, WireError> {
        Ok(SetMark { at: ambition_extension_sdk::structure::read(r)? })
    }
}

/// The request port marker for paying mana.
///
/// Port card:
///
/// * **Operation** — take `amount` from the body's mana pool.
/// * **Owner** — `ambition_abilities::extension` (the bank's `pay`).
/// * **Scope** — the body the invocation ran for.
/// * **Time** — `wielded_use` and `technique_execution`, settled before any
///   request of the phase is lowered.
/// * **Result** — a COST: the invocation's costs are paid together or not at
///   all. A body that cannot pay pays nothing, and the whole invocation is
///   refused: none of its requests is lowered, and the refusal is logged.
///   [`Wielder::mana`] is a snapshot, not a reservation: two entries bound to
///   one item both read the same mana, and the bank pays them in invocation
///   order.
pub struct SpendManaPort;

#[derive(Clone, Debug, PartialEq)]
pub struct SpendMana {
    pub amount: f32,
}

impl Port for SpendManaPort {
    const KEY: PortKey = PortKey::new("ambition.resources.spend_mana", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = SpendMana;

    fn encode(v: &SpendMana, out: &mut Vec<u8>) {
        wire::put_f32(out, v.amount);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<SpendMana, WireError> {
        Ok(SpendMana { amount: r.f32()? })
    }
}

ambition_extension_sdk::port_record! {
    SpendMana {
        /// The mana this invocation pays before its requests are applied.
        amount: f32,
    }
}

ambition_extension_sdk::script_port!(SpendManaPort);

/// The request port marker for a sound a body makes.
///
/// Port card:
///
/// * **Operation** — play the cue `cue` (an authored sound id, for example
///   `world.rock.hit`) at `at`, as the body's sound. `Where::Body` is where
///   the body is when the request is lowered (after a transit of this tick).
/// * **Owner** — `ambition_abilities::extension` (the body's sound writer).
/// * **Time** — `wielded_use`. Presentation: no simulation state reads it.
pub struct BodySoundPort;

#[derive(Clone, Debug, PartialEq)]
pub struct BodySound {
    pub cue: String,
    pub at: crate::Where,
}

impl Port for BodySoundPort {
    const KEY: PortKey = PortKey::new("ambition.feedback.body_sound", 3);
    const ROLE: PortRole = PortRole::Request;
    type Value = BodySound;

    fn encode(v: &BodySound, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<BodySound, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    BodySound {
        /// The sound cue's id in the game's sound registry
        /// (`world.rock.hit`).
        cue: String,
        /// Where it plays.
        at: crate::Where = crate::Where::Body,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_and_a_set_mark_survive_the_wire() {
        for view in [MarkView { at: Some([5.0, -6.0]) }, MarkView { at: None }] {
            let mut out = Vec::new();
            MarkPort::encode(&view, &mut out);
            let mut r = WireReader::new(&out);
            assert_eq!(MarkPort::decode(&mut r).unwrap(), view);
            r.finish().unwrap();
        }
        let set = SetMark { at: crate::Where::World([1.0, 2.0]) };
        let mut out = Vec::new();
        SetMarkPort::encode(&set, &mut out);
        let mut r = WireReader::new(&out);
        assert_eq!(SetMarkPort::decode(&mut r).unwrap(), set);
        r.finish().unwrap();
    }

    #[test]
    fn an_aim_cast_survives_the_wire() {
        let at = |x: f32, distance: f32| Some(AimHit { at: [x, 300.0], distance });
        for cast in [
            AimCast { hit: at(380.0, 230.0), body: at(250.0, 100.0), item: None },
            AimCast { hit: None, body: None, item: at(200.0, 50.0) },
            AimCast { hit: None, body: None, item: None },
        ] {
            let mut out = Vec::new();
            AimCastPort::encode(&cast, &mut out);
            let mut r = WireReader::new(&out);
            assert_eq!(AimCastPort::decode(&mut r).unwrap(), cast);
            r.finish().unwrap();
        }
    }

    #[test]
    fn a_wielder_survives_the_wire() {
        let w = Wielder {
            item: "grapple".into(),
            pressed: true,
            driven: false,
            position: [1.0, 2.0],
            size: [20.0, 30.0],
            facing: -1.0,
            frame_side: [0.0, -1.0],
            frame_down: [1.0, 0.0],
            aim_local: [0.5, 0.5],
            mana: Some(42.0),
            names_spawns: true,
            cooldown_ready: false,
            swept: true,
            on_rope: true,
        };
        let mut out = Vec::new();
        WieldedUsePort::encode(&w, &mut out);
        let mut expected = Vec::new();
        wire::put_str(&mut expected, &w.item);
        wire::put_bool(&mut expected, w.pressed);
        wire::put_bool(&mut expected, w.driven);
        wire::put_vec2(&mut expected, w.position);
        wire::put_vec2(&mut expected, w.size);
        wire::put_f32(&mut expected, w.facing);
        wire::put_vec2(&mut expected, w.frame_side);
        wire::put_vec2(&mut expected, w.frame_down);
        wire::put_vec2(&mut expected, w.aim_local);
        wire::put_opt(&mut expected, w.mana, wire::put_f32);
        wire::put_bool(&mut expected, w.names_spawns);
        wire::put_bool(&mut expected, w.cooldown_ready);
        wire::put_bool(&mut expected, w.swept);
        wire::put_bool(&mut expected, w.on_rope);
        assert_eq!(out, expected, "the structural description keeps the published wire format");
        let mut r = WireReader::new(&out);
        assert_eq!(WieldedUsePort::decode(&mut r).unwrap(), w);
        r.finish().unwrap();
        // Gravity to +x: body-local "down" is world +x.
        assert_eq!(w.to_world([0.0, 1.0]), [1.0, 0.0]);
        assert_eq!(w.to_world_half([10.0, 2.0]), [2.0, 10.0]);
    }
}

ambition_extension_sdk::script_port!(BodySoundPort);
