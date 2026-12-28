//! The buttons of a body whose brain is a module.

use ambition_extension_sdk::action::{ActionSubmission, ReplyTo};
use ambition_extension_sdk::wire::{WireError, WireReader};
use ambition_extension_sdk::{Port, PortKey, PortRole};

use crate::place::Toward;

ambition_extension_sdk::port_choices! {
    /// A button of a body. What it does is the body's own answer.
    pub enum Verb {
        Jump = 0 => "jump",
        /// The shared press of a dodge or a dash.
        Burst = 1 => "burst",
        Blink = 2 => "blink",
        FlyToggle = 3 => "fly_toggle",
        FastFall = 4 => "fast_fall",
        Attack = 5 => "attack",
        Special = 6 => "special",
        Projectile = 7 => "projectile",
        Shield = 8 => "shield",
        Grab = 9 => "grab",
        Interact = 10 => "interact",
        Taunt = 11 => "taunt",
        Pogo = 12 => "pogo",
        Modifier = 13 => "modifier",
    }
}

/// The request port marker for a body's intent.
///
/// Port card:
///
/// * **Operation** — the control frame of the body for this whole tick, as a
///   player's hands give it. What the request leaves out is not pressed, so a
///   native brain below it does nothing. The last intent of a tick stands.
/// * **Control** — a body that a player drives does not take one. A
///   restriction on the body (a script that holds it, a capture) removes it as
///   it removes a brain's.
/// * **Owner** — `ambition_combat::extension::intent` (`ActorControl`).
/// * **Time** — `actor_think`, before `fire` and before the control gate.
/// * **Result** — a press is not a move: the body's locks, windows and costs
///   answer it as they answer a press of a player. Nothing is kept: a button
///   is down only while each tick asks for it. `start_move` names a move of the
///   body's table, and the same locks and costs answer it; a move that plays
///   is not cancelled. Its reply, in the domain [`INTENT_DOMAIN`], is
///   `started`, or the reason for the refusal.
pub struct IntentPort;

/// The action domain of an ordered move.
pub const INTENT_DOMAIN: &str = "actor.intent";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Intent {
    pub stick: [f32; 2],
    pub face: f32,
    pub aim: Option<Toward>,
    pub press: Vec<Verb>,
    pub hold: Vec<Verb>,
    pub release: Vec<Verb>,
    pub start_move: Option<String>,
    pub reply: Option<ReplyTo>,
}

impl Port for IntentPort {
    const KEY: PortKey = PortKey::new("ambition.actor.intent", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = Intent;

    fn action(value: &Intent) -> Option<ActionSubmission<'_>> {
        value.start_move.as_ref()?;
        Some(ActionSubmission::encoded::<Self>(value, INTENT_DOMAIN, value.reply.as_ref()?))
    }

    fn encode(v: &Intent, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<Intent, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    Intent {
        /// Where to go, in the body's own frame: x is its right (world right
        /// in normal gravity), y is toward its feet. A length of 1 is full speed.
        stick: [f32; 2] = [0.0, 0.0],
        /// `1.0` faces right, `-1.0` left. `0.0` leaves it to the movement.
        face: f32 = 0.0,
        /// The direction of an attack or a special. Without it, the stick.
        aim: Option<Toward> = None,
        /// Buttons that go down in this tick.
        press: Vec<Verb> = Vec::new(),
        /// Buttons that are down. A jump that depends on the hold rises while it is held.
        hold: Vec<Verb> = Vec::new(),
        /// Buttons that come up in this tick.
        release: Vec<Verb> = Vec::new(),
        /// A move of the body's own table, by its id, to start in this tick.
        start_move: Option<String> = None,
        /// Who hears whether `start_move` started.
        reply: Option<ReplyTo> = None,
    }
}

ambition_extension_sdk::script_port!(IntentPort);
