//! The adapters of a reaction to a hit: `ambition.combat.parried`,
//! `ambition.combat.answer_parry` and `ambition.combat.struck`. See the port
//! cards in `ambition_combat_port::reaction`.
//!
//! A counter is a parry caught inside a stance. The engine says which parry
//! was caught in which stance, and presses the technique a module answers
//! with; what a stance answers with, and on whom, is the module's. A strike
//! that carries an effect is said to the effect's module on the body it
//! struck, which holds what the effect leaves there.

use ambition_characters::brain::action_set::{ActionRequest, SpecialActionSpec};
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use ambition_characters::brain::ActorActionMessage;
use ambition_combat_port::{AnswerParryPort, MendPort, RecoilPort, SeizeStruckPort, Parried, ParriedPort, Struck};
pub use ambition_combat_port::StruckPort;
use ambition_entity_catalog::ParamValue;
use ambition_extension_host::{AdmittedExtensions, ExtensionAppExt, ExtensionInvocations, ExtensionOutbox};
use ambition_extension_sdk::phases::HIT_REACTION;
use ambition_extension_sdk::Port as _;
use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::sim_id::SimId;

use crate::hitbox::ParriedBodyHit;
use crate::moveset::MovePlayback;
use crate::on_hit::OnHitEffectMessage;

/// Install the parry trigger and the answer in `hit_reaction`.
pub fn install_for_hit_reaction(app: &mut App) {
    // The adapters read the parries and write the presses, so a composition
    // without combat's own schedule (a module harness) still has both.
    app.add_message::<ParriedBodyHit>();
    app.add_message::<OnHitEffectMessage>();
    app.add_message::<ActorActionMessage>();
    app.init_resource::<TickParries>();
    app.install_extension_trigger::<ParriedPort, _>(
        HIT_REACTION,
        "ambition_combat",
        queue_parries.run_if(ambition_extension_host::trigger_is_bound::<ParriedPort>),
    );
    app.install_extension_submitted_request::<AnswerParryPort, _>(HIT_REACTION, "ambition_combat", lower_parry_answers);
    app.install_extension_trigger::<StruckPort, _>(
        HIT_REACTION,
        "ambition_combat",
        queue_strikes.run_if(ambition_extension_host::trigger_is_bound::<StruckPort>),
    );
    app.install_extension_submitted_request::<MendPort, _>(HIT_REACTION, "ambition_combat", lower_mends);
    app.install_extension_submitted_request::<RecoilPort, _>(HIT_REACTION, "ambition_combat", lower_recoils);
    app.add_message::<crate::capture::CaptureAttemptRequested>();
    app.install_extension_submitted_request::<SeizeStruckPort, _>(HIT_REACTION, "ambition_combat", lower_struck_seizes);
    super::status::install_for_hit_reaction(app);
}

/// Seize each struck body for the striker a module named (see the port card):
/// a grab aimed at that one body, judged by the grab's rules in this tick's
/// acquisition. The struck body is not changed here. A granted hold replaces
/// the hit's reaction (`CaptureAttemptRequested::replaces_reaction`); a seize
/// the grab rules refuse, or one that loses the body to another captor,
/// leaves the hit as it was.
pub fn lower_struck_seizes(
    mut outbox: ResMut<ExtensionOutbox>,
    strikers: Query<(Entity, &ambition_platformer2d_shared_tangle::sim_id::SimId)>,
    mut attempts: MessageWriter<crate::capture::CaptureAttemptRequested>,
) {
    for submitted in outbox.drain::<SeizeStruckPort>(&HIT_REACTION) {
        let ambition_combat_port::SeizeStruck { striker, hold_offset } = submitted.value;
        let victim = submitted.scope;
        let Some((captor, _)) = strikers.iter().find(|(_, id)| super::blast::credit_of(id) == striker) else {
            warn!("extension entry {} asked a credit that names no body to seize; refused", submitted.entry);
            continue;
        };
        if captor == victim {
            continue;
        }
        attempts.write(crate::capture::CaptureAttemptRequested {
            tether: false,
            captor,
            offset: ambition_platformer2d_core::Vec2::ZERO,
            half_extents: ambition_platformer2d_core::Vec2::ZERO,
            hold_offset: ambition_platformer2d_core::Vec2::from(hold_offset),
            move_instance: None,
            target: Some(victim),
            replaces_reaction: true,
        });
    }
}

/// Mend each body a module named by its credit (see the port card): its pool
/// and its damage meter, as `BodyHealth::heal` repays them. A body out of
/// play is not mended.
pub fn lower_mends(
    mut outbox: ResMut<ExtensionOutbox>,
    mut bodies: Query<(
        &ambition_platformer2d_shared_tangle::sim_id::SimId,
        &mut ambition_characters::actor::BodyHealth,
        Has<crate::death_rules::OutOfPlay>,
    )>,
) {
    for submitted in outbox.drain::<MendPort>(&HIT_REACTION) {
        let ambition_combat_port::Mend { body, amount } = submitted.value;
        if amount <= 0 {
            warn!("extension entry {} asked to mend {amount}; refused", submitted.entry);
            continue;
        }
        let Some((_, mut health, out_of_play)) =
            bodies.iter_mut().find(|(id, _, _)| super::blast::credit_of(id) == body)
        else {
            warn!("extension entry {} asked to mend a credit that names no body; refused", submitted.entry);
            continue;
        };
        if !out_of_play {
            health.heal(amount);
        }
    }
}

/// Charge each body a module named by its credit its strike's cost (see the
/// port card): a price paid through `BodyHealth::spend`, which advances the
/// meter and leaves the pool at least 1. A body out of play does not pay.
pub fn lower_recoils(
    mut outbox: ResMut<ExtensionOutbox>,
    mut bodies: Query<(
        &ambition_platformer2d_shared_tangle::sim_id::SimId,
        &mut ambition_characters::actor::BodyHealth,
        Has<crate::death_rules::OutOfPlay>,
    )>,
) {
    for submitted in outbox.drain::<RecoilPort>(&HIT_REACTION) {
        let ambition_combat_port::Recoil { body, amount } = submitted.value;
        if amount <= 0 {
            warn!("extension entry {} asked a recoil of {amount}; refused", submitted.entry);
            continue;
        }
        let Some((_, mut health, out_of_play)) =
            bodies.iter_mut().find(|(id, _, _)| super::blast::credit_of(id) == body)
        else {
            warn!("extension entry {} asked a credit that names no body to pay a recoil; refused", submitted.entry);
            continue;
        };
        if !out_of_play {
            health.spend(amount, 1);
        }
    }
}

/// The parries of this tick that a bound stance caught: the defender, the
/// attacker and the stance's params. An answer names a parry by its index
/// here.
///
/// Derived: written again in each tick's collect from that tick's parries,
/// and read only by the lowering of the same tick.
#[derive(Resource, Default, Debug)]
pub struct TickParries(pub Vec<(Entity, Entity, ParamValue)>);

/// The sustained effects of the windows under a move's clock, in window
/// order. A window outside the clock does not count: a stance counters only
/// while it is live, never in its startup or recovery.
fn live_sustained(playback: &MovePlayback) -> impl Iterator<Item = &ambition_entity_catalog::EffectRef> {
    playback
        .spec
        .windows
        .iter()
        .filter(|w| w.start_s <= playback.t && playback.t < w.end_s)
        .filter_map(|w| w.sustain_effect.as_ref())
}

/// One invocation for each parry caught in a live window whose sustained
/// effect a module binds, in the order the parries were caught.
pub fn queue_parries(
    admitted: Res<AdmittedExtensions>,
    mut parries: ReplayMessageReader<ParriedBodyHit>,
    playbacks: Query<&MovePlayback>,
    mut table: ResMut<TickParries>,
    mut invocations: ResMut<ExtensionInvocations>,
) {
    table.0.clear();
    let bound = admitted.0.bound_on(&ParriedPort::KEY);
    for parry in parries.read() {
        let Ok(playback) = playbacks.get(parry.defender) else {
            continue;
        };
        let Some(stance) = live_sustained(playback).find(|effect| bound.contains(effect.key.as_str())) else {
            continue;
        };
        let index = table.0.len() as u32;
        table.0.push((parry.defender, parry.attacker, stance.params.clone()));
        invocations.trigger::<ParriedPort>(
            &HIT_REACTION,
            stance.key.clone(),
            parry.defender,
            None,
            false,
            Parried {
                parry: index,
                contact: [parry.contact.x, parry.contact.y],
                params: super::special::special_params(&stance.params),
            },
        );
    }
}

/// One invocation for each strike whose on-hit effect a module binds, on the
/// body it struck, in the order the strikes landed.
pub fn queue_strikes(
    admitted: Res<AdmittedExtensions>,
    mut strikes: ReplayMessageReader<OnHitEffectMessage>,
    identities: Query<&SimId>,
    mut invocations: ResMut<ExtensionInvocations>,
) {
    let bound = admitted.0.bound_on(&StruckPort::KEY);
    for strike in strikes.read() {
        // The host routes a selector no entry binds to nothing anyway; this
        // spares reading the params of every other on-hit effect.
        if !bound.contains(strike.effect.key.as_str()) {
            continue;
        }
        let mut params = super::special::special_params(&strike.effect.params);
        super::special::fill_declared(&admitted.0, &HIT_REACTION, &StruckPort::KEY, &strike.effect.key, &mut params);
        invocations.trigger::<StruckPort>(
            &HIT_REACTION,
            strike.effect.key.clone(),
            strike.victim,
            None,
            false,
            Struck {
                contact: [strike.contact.x, strike.contact.y],
                striker: identities.get(strike.owner).map(super::blast::credit_of).unwrap_or(0),
                params,
            },
        );
    }
}

/// The answers of parries that this body presses at the head of the next tick
/// ([`press_parry_answers`]). The hits of a tick are resolved after its
/// specials, and a press is a message that a rewind clears, so a press written
/// here would never be read. It is held as rollback state.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct PressedAnswers(Vec<(String, ParamValue)>);

impl PressedAnswers {
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot as wire;
        let mut bytes = Vec::new();
        for (key, params) in &self.0 {
            wire::put_str(&mut bytes, key);
            wire::put_str(&mut bytes, &format!("{params:?}"));
        }
        wire::checksum_bytes(&bytes)
    }
}

/// Press the answers that the parries of the last tick gave. It runs where the
/// other presses are made, before each reader of them.
pub fn press_parry_answers(
    mut commands: Commands,
    bodies: Query<(Entity, &PressedAnswers)>,
    mut actions: MessageWriter<ActorActionMessage>,
) {
    for (actor, answers) in &bodies {
        for (key, params) in &answers.0 {
            actions.write(ActorActionMessage { action_interval: None,
                actor,
                request: ActionRequest::Special { spec: SpecialActionSpec::Special(key.clone()), params: params.clone() },
                move_instance: None,
            });
        }
        commands.entity(actor).remove::<PressedAnswers>();
    }
}

/// Hold each answer a module asked for, on the body it named, with the part
/// of the stance's params it named.
pub fn lower_parry_answers(
    mut outbox: ResMut<ExtensionOutbox>,
    table: Res<TickParries>,
    mut commands: Commands,
) {
    for submitted in outbox.drain::<AnswerParryPort>(&HIT_REACTION) {
        let answer = submitted.value;
        let Some((defender, attacker, stance)) = table.0.get(answer.parry as usize) else {
            warn!("extension entry {} answered parry {}, which this tick did not catch; refused", submitted.entry, answer.parry);
            continue;
        };
        // A module names only a parry of its own scope (see the port card).
        if *defender != submitted.scope {
            warn!("extension entry {} answered a parry another body caught; refused", submitted.entry);
            continue;
        }
        let params = if answer.params_at.is_empty() {
            ParamValue::default()
        } else {
            match stance.at(&answer.params_at) {
                Some(params) => params,
                None => {
                    warn!(
                        "extension entry {} answered with the params at `{}`, which the stance does not state; refused",
                        submitted.entry, answer.params_at
                    );
                    continue;
                }
            }
        };
        let Ok(mut body) = commands.get_entity(if answer.on_attacker { *attacker } else { *defender }) else { continue };
        body.entry::<PressedAnswers>().or_default().and_modify(move |mut held| held.0.push((answer.key, params)));
    }
}

#[cfg(test)]
mod tests;
