//! Who is winning the exchange: combos and frame advantage, read from the
//! bodies tick by tick, as a training display prints them.
//!
//! A combo is a run of hits with no tick between them on which the victim
//! could act. Frame advantage is the ticks the attacker is free before its
//! victim, after a hit or a block; it is negative when the victim is free
//! first.
//!
//! An observer. It writes nothing that the simulation reads, and a tick that a
//! rollback plays again is not counted again.

use std::collections::BTreeMap;

use ambition_characters::actor::{BodyCombat, BodyHealth};
use ambition_platformer2d_core as ae;
use bevy::prelude::*;

/// A hit this many ticks or fewer after its victim was free again is reported
/// as a near miss of a combo.
const NEAR_COMBO_TICKS: u64 = 20;

/// What the log reads of one fighter on one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FighterTick {
    pub damage_taken: i32,
    /// It can start a new action: no stun, freeze, lag, floor game or hold.
    /// A tumble with its hitstun spent can act.
    pub can_act: bool,
    /// It plays a move.
    pub attacking: bool,
    /// The ticks of blocked-hit stun left are more than none.
    pub block_stunned: bool,
    /// Guard integrity from 0 to 1. `None`: its shield is not a resource.
    pub shield: Option<f32>,
}

/// One run of hits on one victim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Combo {
    pub hits: u32,
    pub damage: i32,
    /// The ticks its victim was free before the first hit of this run, when
    /// that is short enough that the run nearly continued the one before.
    pub late_by: Option<u64>,
}

/// The last contact that both sides have recovered from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Advantage {
    pub attacker: usize,
    pub victim: usize,
    pub blocked: bool,
    /// Ticks the attacker was free before the victim.
    pub ticks: i64,
}

#[derive(Clone, Copy, Debug)]
struct Contact {
    attacker: usize,
    victim: usize,
    blocked: bool,
    attacker_free: Option<u64>,
    victim_free: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Seat {
    was: FighterTick,
    /// The last tick it came free of a hit or of its own action. An entrance is
    /// not one.
    freed_at: Option<u64>,
    combo: Combo,
}

/// The exchange log of one fight, by seat.
#[derive(Resource, Clone, Debug, Default)]
pub struct ExchangeLog {
    tick: Option<u64>,
    seats: BTreeMap<usize, Seat>,
    contact: Option<Contact>,
    /// Every finished run of two hits or more, in order.
    pub combos: Vec<(usize, Combo)>,
    /// Every resolved contact, in order.
    pub advantages: Vec<Advantage>,
}

impl ExchangeLog {
    /// The run of hits on `seat`: the live one, else the last.
    pub fn combo(&self, seat: usize) -> Combo {
        self.seats.get(&seat).map(|seat| seat.combo).unwrap_or_default()
    }

    pub fn last_advantage(&self) -> Option<Advantage> {
        self.advantages.last().copied()
    }

    /// Record one tick of every fighter in play. A tick at or before the last
    /// is a replay and is ignored; a fight that starts again starts at zero.
    pub fn observe(&mut self, tick: u64, fighters: &BTreeMap<usize, FighterTick>) {
        if self.tick.is_some_and(|last| tick <= last) {
            return;
        }
        if fighters.is_empty() {
            *self = Self::default();
        }
        self.tick = Some(tick);
        self.seats.retain(|seat, _| fighters.contains_key(seat));
        for (&index, &now) in fighters {
            let Some(seat) = self.seats.get_mut(&index) else {
                self.seats.insert(index, Seat { was: now, ..Default::default() });
                continue;
            };
            let was = seat.was;
            seat.was = now;
            // A knockout puts the meter back.
            if now.damage_taken < was.damage_taken {
                Self::close(&mut self.combos, index, &mut seat.combo);
            }
            let hit = now.damage_taken > was.damage_taken;
            let blocked = !hit && now.block_stunned && !was.block_stunned;
            if hit {
                if was.can_act {
                    Self::close(&mut self.combos, index, &mut seat.combo);
                    let free = seat.freed_at.map(|at| tick - at);
                    seat.combo.late_by = free.filter(|free| *free <= NEAR_COMBO_TICKS);
                }
                seat.combo.hits += 1;
                seat.combo.damage += now.damage_taken - was.damage_taken;
            }
            if now.can_act && !was.can_act {
                seat.freed_at = Some(tick);
            }
            if hit || blocked {
                // The attacker is the one opponent that plays a move. Two who
                // both do, or none (a shot, a hazard), state no advantage.
                let mut others = fighters.iter().filter(|(other, state)| **other != index && state.attacking);
                self.contact = match (others.next(), others.next()) {
                    (Some((&attacker, _)), None) => {
                        Some(Contact { attacker, victim: index, blocked, attacker_free: None, victim_free: None })
                    }
                    _ => None,
                };
            }
        }
        let Some(mut contact) = self.contact else { return };
        let (Some(attacker), Some(victim)) = (fighters.get(&contact.attacker), fighters.get(&contact.victim)) else {
            self.contact = None;
            return;
        };
        if attacker.can_act {
            contact.attacker_free.get_or_insert(tick);
        }
        if victim.can_act {
            contact.victim_free.get_or_insert(tick);
        }
        self.contact = Some(contact);
        if let (Some(attacker_free), Some(victim_free)) = (contact.attacker_free, contact.victim_free) {
            self.advantages.push(Advantage {
                attacker: contact.attacker,
                victim: contact.victim,
                blocked: contact.blocked,
                ticks: victim_free as i64 - attacker_free as i64,
            });
            self.contact = None;
        }
    }

    fn close(combos: &mut Vec<(usize, Combo)>, seat: usize, combo: &mut Combo) {
        if combo.hits > 1 {
            combos.push((seat, *combo));
        }
        *combo = Combo::default();
    }
}

/// Record the tick that the simulation just ran. A host runs it after the
/// simulation, and only where somebody reads the log.
pub fn observe_exchange(world: &mut World) {
    let Some(tick) = world.get_resource::<ambition_time::SimTick>().map(|tick| tick.get()) else { return };
    let fighters = sample(world);
    world.resource_mut::<ExchangeLog>().observe(tick, &fighters);
}

/// Every seated fighter in play, as the log reads it.
pub fn sample(world: &mut World) -> BTreeMap<usize, FighterTick> {
    world
        .query_filtered::<(
            &ambition_platformer2d_shared_tangle::markers::MatchSeat,
            &BodyHealth,
            &BodyCombat,
            Option<&super::moveset::MovePlayback>,
            Option<&ae::BodyMotionFacts>,
            Option<&ae::BodyShieldState>,
            Option<&ae::MotionModel>,
            Has<super::capture::CapturedBy>,
        ), Without<super::death_rules::OutOfPlay>>()
        .iter(world)
        .map(|(seat, health, combat, playback, facts, shield, model, held)| {
            let stunned = shield.is_some_and(|shield| shield.stun_timer > 0.0);
            let broken = shield.is_some_and(|shield| shield.break_timer > 0.0);
            let floored = facts.is_some_and(|facts| {
                facts.knocked_down || facts.getup.is_some() || facts.evade_committed
            });
            let shield_rules = match model {
                Some(ae::MotionModel::AxisSwept(axis)) => Some(axis.params.abilities.shield),
                _ => None,
            };
            let free_of_hits = combat.hard_lock_timer() <= 0.0
                && !combat.is_in_hitstun()
                && !combat.is_in_hitlag();
            (seat.0, FighterTick {
                damage_taken: health.damage_taken(),
                can_act: free_of_hits && playback.is_none() && !stunned && !broken && !floored && !held,
                attacking: playback.is_some(),
                block_stunned: stunned,
                shield: shield.zip(shield_rules)
                    .filter(|(_, rules)| rules.max_health > 0.0)
                    .map(|(shield, rules)| shield.integrity_fraction(rules)),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Play `(damage, victim can act, attacker can act)` rows from tick 1.
    fn play(rows: &[(i32, bool, bool)]) -> ExchangeLog {
        let mut log = ExchangeLog::default();
        for (index, &(damage_taken, victim, attacker)) in rows.iter().enumerate() {
            log.observe(index as u64 + 1, &BTreeMap::from([
                (0, FighterTick { can_act: attacker, attacking: !attacker, ..Default::default() }),
                (1, FighterTick { damage_taken, can_act: victim, ..Default::default() }),
            ]));
        }
        log
    }

    #[test]
    fn a_combo_ends_on_the_tick_its_victim_can_act_and_the_freer_side_has_the_advantage() {
        let log = play(&[
            (0, true, false),
            (5, false, false),
            (9, false, false), // Held through both hits: one combo.
            (9, false, true),  // The attacker is free.
            (9, false, true),
            (9, true, true),   // The victim, two ticks after.
            (12, false, false), // It could have acted: a new run.
        ]);
        assert_eq!(log.combos, [(1, Combo { hits: 2, damage: 9, late_by: None })]);
        assert_eq!(log.combo(1), Combo { hits: 1, damage: 3, late_by: Some(1) });
        assert_eq!(log.advantages, [Advantage { attacker: 0, victim: 1, blocked: false, ticks: 2 }]);
    }
}
