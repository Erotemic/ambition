//! The adapter of `ambition.actor.intent`: a module presses the buttons of its
//! body. See the port card in `ambition_combat_port::intent`.

use ambition_characters::actor::control::{ActorControlFrame, BodyVerb};
use ambition_characters::control::{ActorControl, ControlHolds, DrivingParticipant};
use ambition_characters::perception::{ModuleObservation, PerceptionRequirement};
use ambition_combat_port::{Intent, IntentPort, Toward, Verb, INTENT_DOMAIN};
use ambition_extension_host::{ExtensionAppExt, ExtensionOutbox, Submitted};
use ambition_extension_sdk::action::ActionStage;
use ambition_extension_sdk::phases::ACTOR_THINK;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::action_results::{
    begin_action_request, declare_action_domain, publish_action_result, ActionCancellationPolicy, ActionOutcome, ActionReply,
};
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::*;

use crate::components::ActorTarget;
use crate::moveset::{ActorMoveset, MoveOccurrence, MovePlayback};

/// Install it before `fire`, so that both in one tick work.
pub fn install_for_actor_think(app: &mut App) {
    declare_action_domain(app, INTENT_DOMAIN, ActionCancellationPolicy::Unsupported, OUTCOMES);
    app.install_extension_submitted_request::<IntentPort, _>(ACTOR_THINK, "ambition_combat", lower_intents);
}

pub(super) fn body_verb(verb: Verb) -> BodyVerb {
    match verb {
        Verb::Jump => BodyVerb::Jump,
        Verb::Burst => BodyVerb::Burst,
        Verb::Blink => BodyVerb::Blink,
        Verb::FlyToggle => BodyVerb::FlyToggle,
        Verb::FastFall => BodyVerb::FastFall,
        Verb::Attack => BodyVerb::Melee,
        Verb::Special => BodyVerb::Special,
        Verb::Projectile => BodyVerb::Projectile,
        Verb::Shield => BodyVerb::Shield,
        Verb::Grab => BodyVerb::Grab,
        Verb::Interact => BodyVerb::Interact,
        Verb::Taunt => BodyVerb::Taunt,
        Verb::Pogo => BodyVerb::Pogo,
        Verb::Modifier => BodyVerb::Modifier,
    }
}

/// The whole control frame of one tick.
fn frame_of(intent: &Intent, aim: Option<ae::LocalAxes>) -> ActorControlFrame {
    let stick = ae::LocalAxes::new(intent.stick[0], intent.stick[1]).clamp_length_max(1.0);
    let mut frame = ActorControlFrame {
        locomotion: stick,
        facing: if intent.face == 0.0 { 0.0 } else { intent.face.signum() },
        attack_axis: aim.unwrap_or(stick),
        attack_axis_from_aim_stick: aim.is_some(),
        aim: aim.unwrap_or(ae::LocalAxes::ZERO),
        ..ActorControlFrame::neutral()
    };
    for verb in &intent.press {
        frame.verbs.set_pressed(body_verb(*verb), true);
        // A button that goes down is down.
        frame.verbs.set_held(body_verb(*verb), true);
    }
    for verb in &intent.hold {
        frame.verbs.set_held(body_verb(*verb), true);
    }
    for verb in &intent.release {
        frame.verbs.set_released(body_verb(*verb), true);
        frame.verbs.set_held(body_verb(*verb), false);
    }
    frame
}

/// A move that a module ordered in this tick. `lower_intents` puts it on and
/// [`settle_ordered_moves`] takes it off in the same tick, so it is not
/// rollback state.
#[derive(Component, Clone, Debug)]
pub struct OrderedMove {
    pub id: String,
    reply: Option<ActionReply>,
    /// The number of the body's last move before the order.
    after: Option<u32>,
}

/// The answers of [`INTENT_DOMAIN`].
const OUTCOMES: &[ActionOutcome] = &[
    ActionOutcome::ends("started", ActionStage::Applied, "the move started"),
    ActionOutcome::refusal("driven", "a player drives the body"),
    ActionOutcome::refusal("unknown_move", "the body's table has no such move"),
    ActionOutcome::refusal("held", "something holds the control of the body"),
    ActionOutcome::refusal("busy", "a move plays"),
    ActionOutcome::refusal("locked", "a reaction, a stance, a cost or a cooldown refuses the move"),
];

/// Order each asked move, and press the buttons of each intent.
fn lower_intents(world: &mut World) {
    let intents = world.resource_mut::<ExtensionOutbox>().drain::<IntentPort>(&ACTOR_THINK);
    if intents.is_empty() {
        return;
    }
    for submitted in &intents {
        let Some(id) = submitted.value.start_move.clone() else { continue };
        let dispatch =
            begin_action_request::<IntentPort>(world, submitted.state_scope, &submitted.entry, &submitted.value);
        if !dispatch.execute {
            continue;
        }
        let body = world.entity(submitted.scope);
        let refused = if body.contains::<DrivingParticipant>() {
            Some("driven")
        } else if !body.get::<ActorMoveset>().is_some_and(|moveset| moveset.0.move_by_id(&id).is_some()) {
            Some("unknown_move")
        } else {
            None
        };
        match refused {
            Some(code) => answer(world, dispatch.reply.as_ref(), code, &id),
            None => {
                let after = body.get::<MoveOccurrence>().map(|occurrence| occurrence.0);
                world.entity_mut(submitted.scope).insert(OrderedMove { id, reply: dispatch.reply, after });
            }
        }
    }
    if let Err(problem) = world.run_system_cached_with(press_buttons, intents) {
        warn!("the intents of this tick were not lowered: {problem}");
    }
}

/// Take off each order and say what became of it, after the body's moves had
/// their chance to start.
pub fn settle_ordered_moves(world: &mut World, mut orders: Local<Option<QueryState<(Entity, Option<&'static SimId>), With<OrderedMove>>>>) {
    let orders = orders.get_or_insert_with(|| world.query_filtered());
    let mut bodies: Vec<_> = orders.iter(world).map(|(body, id)| (id.map(|id| id.as_str().to_owned()), body)).collect();
    bodies.sort();
    for (_, body) in bodies {
        let Some(order) = world.entity_mut(body).take::<OrderedMove>() else { continue };
        let entity = world.entity(body);
        let code = if entity.get::<MoveOccurrence>().map(|occurrence| occurrence.0) != order.after {
            "started"
        } else if entity.contains::<ControlHolds>() {
            "held"
        } else if entity.contains::<MovePlayback>() {
            "busy"
        } else {
            "locked"
        };
        answer(world, order.reply.as_ref(), code, &order.id);
    }
}

fn answer(world: &mut World, reply: Option<&ActionReply>, code: &str, id: &str) {
    let stage = if code == "started" { ActionStage::Applied } else { ActionStage::Rejected };
    publish_action_result(world, reply, stage, true, code, id, Vec::new());
}

fn press_buttons(
    In(intents): In<Vec<Submitted<Intent>>>,
    mut bodies: Query<(
        &mut ActorControl,
        &ae::BodyKinematics,
        Option<&ResolvedMotionFrame>,
        Option<&ActorTarget>,
        Option<&ModuleObservation>,
        Has<DrivingParticipant>,
    )>,
    places: Query<&ae::BodyKinematics>,
) {
    for submitted in intents {
        let Ok((mut control, kin, frame, target, observation, driven)) = bodies.get_mut(submitted.scope) else {
            warn!("{}: `intent` needs a body with a brain; refused", submitted.entry);
            continue;
        };
        if driven {
            continue;
        }
        let basis = frame.map_or_else(|| ae::AccelerationFrame::new(ae::DEFAULT_GRAVITY_DIR), ResolvedMotionFrame::basis);
        let aim = match submitted.value.aim {
            None => None,
            Some(Toward::Aim) => Some(control.0.aim),
            Some(Toward::World(to)) => Some(ae::LocalAxes::from_vec(basis.to_local(to.into()))),
            Some(Toward::Ahead([ahead, down])) => Some(ae::LocalAxes::new(ahead * kin.facing, down)),
            Some(Toward::Target) => {
                // A brain that sees aims at what it believes, never at the
                // live place of a target that it does not see.
                let sighted = observation.filter(|seen| seen.demand == PerceptionRequirement::TargetBelief);
                let at = match sighted {
                    Some(seen) => seen.decision.and_then(|decision| decision.believed),
                    None => target.and_then(|t| t.entity).and_then(|body| places.get(body).ok()).map(|body| body.pos),
                };
                let Some(at) = at else {
                    warn!("{}: `intent` aims at \"target\", and the body has none; refused", submitted.entry);
                    continue;
                };
                Some(ae::LocalAxes::from_vec(basis.to_local(at - kin.pos)))
            }
        };
        control.0 = frame_of(&submitted.value, aim.map(ae::LocalAxes::normalize_or_zero));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An intent is the whole tick: what it leaves out is up.
    #[test]
    fn an_intent_presses_what_it_names_and_nothing_else() {
        let intent = Intent {
            stick: [3.0, 0.0],
            face: -0.5,
            press: vec![Verb::Attack],
            hold: vec![Verb::Jump],
            release: vec![Verb::Shield],
            ..Default::default()
        };
        let frame = frame_of(&intent, Some(ae::LocalAxes::new(0.0, -1.0)));
        assert_eq!((frame.locomotion.x, frame.facing), (1.0, -1.0));
        assert_eq!(frame.attack_axis.y, -1.0);
        assert!(frame.melee_pressed() && frame.melee_held() && frame.jump_held() && !frame.jump_pressed());
        for verb in BodyVerb::ALL {
            let named = matches!(verb, BodyVerb::Melee | BodyVerb::Jump);
            assert_eq!(frame.verbs.held(verb), named, "{verb:?}");
            assert_eq!(frame.verbs.released(verb), verb == BodyVerb::Shield, "{verb:?}");
        }
        assert_eq!(frame_of(&Intent::default(), None), ActorControlFrame::neutral());
    }
}
