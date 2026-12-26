//! The brain's action stream, routed around the moveset.
//!
//! A brain's intent resolves through the body's `ActionSet` into flat
//! `ActorActionMessage`s, except where the body's moveset authors the move: a
//! `ranged` verb in the live moveset owns the ranged press (its timed event
//! re-emits the request with live aim), so the flat emission and the charge
//! stream stand aside. That decision reads the moveset itself, which is why
//! these systems live beside it rather than with the brain.

use bevy::prelude::*;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;

use ambition_characters::brain::{
    action_set, ActionSet, ActorActionMessage, BrainActionCounter, ChargesProjectiles,
};

use crate::moveset::{routes_ranged, ActorMoveset};

/// Does the charge stream (the fireball road) own this body's ranged press?
///
/// ⛔ ONE PRESS, ONE OWNER, DECIDED ON THE EFFECTIVE REPERTOIRE. Charging is
/// a CHARACTER fact (`ChargesProjectiles`), but the hand replaces the ranged
/// slot after it (`ambition_characters::repertoire`): a held item is the whole
/// ranged vocabulary, whatever it brings. An item with a shot routes the press
/// to its `ranged` move; an item with none (a bomb, a melee-only axe) leaves
/// the body with no ranged press at all. Its explicit empty slot is a
/// selected answer, not permission to fall back on the character's charge.
/// The charge path hears the press again when the hand lets go. A worn
/// ranged grant routes it to its move the same way.
///
/// The emitter below, the charge consumer and the readiness read model all
/// ask this, so the weapon a prompt reads is the weapon a press reaches.
pub fn charge_stream_owns_the_press(charges: bool, holding: bool, moveset: Option<&ActorMoveset>) -> bool {
    charges && !holding && !moveset.is_some_and(routes_ranged)
}

/// Can a release still reach this body's charge stream (IN5)? The stream
/// must own the press ([`charge_stream_owns_the_press`]), and the body's
/// scheme must not route the Projectile slot to a technique: a technique
/// takes the edges and clears the raw verbs
/// (`ambition_characters::action_scheme::resolve_control_slots`), so an
/// equipped Eye Laser leaves a pending Fireball charge with no release.
/// A scheme not yet derived withdraws nothing. An unrelated equip that leaves
/// the Projectile binding as it was keeps the route.
pub fn charge_route_is_bound(
    charges: bool,
    holding: bool,
    moveset: Option<&ActorMoveset>,
    scheme: Option<&ambition_characters::action_scheme::DerivedActionScheme>,
) -> bool {
    use ambition_entity_catalog::action_scheme::{ActionGate, ControlSlot};
    charge_stream_owns_the_press(charges, holding, moveset)
        && !scheme
            .and_then(|derived| derived.scheme.as_ref())
            .and_then(|scheme| scheme.action_for_slot(ControlSlot::Projectile))
            .is_some_and(|action| matches!(action.gate, ActionGate::Technique(_)))
}

/// Bevy system: walk every actor entity that has a Brain +
/// ActionSet + ambition_characters::control::ActorControl + BodyKinematics and emit one
/// `ActorActionMessage` per resolved action request. Runs after the
/// brain-driver systems (tick_controlled_brains, update_ecs_actors's
/// runtime tick) so the frame is current.
///
/// The origin is the body's own position (`BodyKinematics`), never Bevy
/// `Transform`, which belongs to presentation.
pub fn emit_brain_action_messages(
    controls: Query<
        (Entity, &ambition_characters::control::ActorControl),
        (With<ActionSet>, With<ambition_platformer2d_core::BodyKinematics>),
    >,
    bodies: Query<(
        &ActionSet,
        &ambition_platformer2d_core::BodyKinematics,
        Option<&ActorMoveset>,
        bevy::prelude::Has<ChargesProjectiles>,
    )>,
    mut writer: MessageWriter<ActorActionMessage>,
) {
    for (entity, control) in &controls {
        if !action_set::requests_action(&control.0) {
            continue;
        }
        let Ok((action_set, kin, moveset, charges)) = bodies.get(entity) else {
            continue;
        };
        for request in action_set::resolve(action_set, &control.0, kin) {
            // A body whose ranged shot is a moveset `"ranged"` move fires through the
            // move's timed event (`MoveEventKind::Ranged`), not this flat
            // `frame.fire → Ranged` path — skip the flat emission so it doesn't fire
            // TWICE (the moveset subsumes ranged just as it did melee/specials). The
            // move's fire event re-emits an identical `Ranged` request downstream.
            //
            // A CHARGE body's ranged intent belongs to the charge path
            // (`emit_player_projectile_tick_messages` hands it over as a press,
            // a release, or an autonomous tap), so it is skipped here for the
            // same reason: one intent, one owner.
            // The verb lookup only for a ranged request: most ticks have none.
            if matches!(request, action_set::ActionRequest::Ranged { .. })
                && (charges || moveset.is_some_and(routes_ranged))
            {
                continue;
            }
            writer.write(ActorActionMessage { action_interval: None,
                actor: entity,
                request,
                move_instance: None,
            });
        }
    }
}

/// Bevy system: emit one `ActorActionMessage::PlayerProjectileTick`
/// per charge-capable actor per tick. The charge-projectile input
/// consumer (`charge_projectile_input` in `ambition_platformer2d_actor`) drives its
/// motion-recognition buffer + Fireball charge state machine from
/// this stream from the already translated `ambition_characters::control::ActorControl` rather than raw slot input.
///
/// Emitted every tick — even on neutral input — because the
/// motion-recognition buffer needs continuous axis samples to detect
/// QCF / half-circle gestures (a "down → down-right → right → press"
/// sequence needs samples from every frame of the rotation, not just
/// the press frame). The consumer cheaply pushes the axis sample
/// into the buffer on idle ticks.
pub fn emit_player_projectile_tick_messages(
    actors: Query<
        (Entity, &ambition_characters::control::ActorControl, Option<&ActorMoveset>),
        (With<ChargesProjectiles>, Without<crate::held_items::HeldItem>),
    >,
    mut writer: MessageWriter<ActorActionMessage>,
) {
    for (entity, control, moveset) in &actors {
        // Capability gate, not an identity gate: emit the charge-tick stream for
        // any actor that carries the chargeable-projectile ability — the player
        // today, a possessed body that adopts the player's kit tomorrow. (Was
        // `brain.is_player()`; bosses/enemies carry a `ranged` ActionSet for their
        // OWN projectiles, so this stays a dedicated opt-in marker, pay-for-use.)
        if !charge_stream_owns_the_press(true, false, moveset) {
            continue;
        }
        let frame = &control.0;
        writer.write(ActorActionMessage { action_interval: None,
            actor: entity,
            request: action_set::ActionRequest::PlayerProjectileTick {
                axis: frame.locomotion.vec(),
                aim: frame.aim.vec(),
                press: frame.projectile_pressed(),
                held: frame.projectile_held(),
                released: frame.projectile_released(),
                intent: frame.fire.is_some()
                    && !frame.projectile_pressed()
                    && !frame.projectile_held()
                    && !frame.projectile_released(),
            },
            move_instance: None,
        });
    }
}

/// Bevy system: observe the `ActorActionMessage` stream and update
/// the counter. Runs after the emitters above. Doesn't consume the
/// messages — other readers still see them.
pub fn observe_brain_action_counter(
    mut counter: ResMut<BrainActionCounter>,
    mut reader: ReplayMessageReader<ActorActionMessage>,
) {
    let this_frame = reader.read().count() as u32;
    counter.last_frame = this_frame;
    counter.total = counter.total.wrapping_add(this_frame as u64);
}

#[cfg(test)]
mod tests;
