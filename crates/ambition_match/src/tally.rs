//! What each seat did in a match: the falls, the knockouts and the damage of
//! the results card.

use bevy::prelude::Resource;

use crate::{ActiveMatch, MatchInstance};

/// How long a hit keeps the credit for a fall, in ticks of fought match. A
/// fighter that walks off long after its last hit fell by itself.
const CREDIT_TICKS: u64 = 10 * 60;

/// One seat's line of the results.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SeatTally {
    pub knockouts: u32,
    pub falls: u32,
    /// When the last fall was. Two seats that lost their last stock are placed
    /// by it.
    pub last_fall: Option<u64>,
    /// Damage dealt to the other sides, in percent.
    pub damage_dealt: u32,
    /// The seat that last damaged this one, and when. A fall spends it.
    struck_by: Option<(usize, u64)>,
}

/// The tally of one match. Stamped with it, as
/// [`StocksMatchSettled`](crate::StocksMatchSettled) is: the next match starts
/// from nothing, and nobody clears it.
///
/// Rollback state: it accumulates messages, so a rewind must take back what
/// the rewound ticks added.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct MatchTally {
    of: Option<MatchInstance>,
    seats: Vec<SeatTally>,
}

impl MatchTally {
    /// The lines of `active`, by seat. Empty before the match is counted.
    pub fn seats(&self, active: &ActiveMatch) -> &[SeatTally] {
        if self.of == Some(active.instance()) { &self.seats } else { &[] }
    }

    /// Count for `active` from here on.
    pub fn begin(&mut self, active: &ActiveMatch) {
        if self.of != Some(active.instance()) {
            *self = Self { of: Some(active.instance()), seats: vec![SeatTally::default(); active.seats()] };
        }
    }

    /// `attacker` damaged `victim`, a seat of another side, at `now`.
    pub fn damaged(&mut self, attacker: usize, victim: usize, damage: u32, now: u64) {
        if let Some(seat) = self.seats.get_mut(attacker) {
            seat.damage_dealt = seat.damage_dealt.saturating_add(damage);
        }
        if let Some(seat) = self.seats.get_mut(victim) {
            seat.struck_by = Some((attacker, now));
        }
    }

    /// `seat` lost a stock at `now`.
    pub fn fell(&mut self, seat: usize, now: u64) {
        let Some(fallen) = self.seats.get_mut(seat) else { return };
        fallen.falls += 1;
        fallen.last_fall = Some(now);
        let credit = fallen.struck_by.take().filter(|(_, at)| now.saturating_sub(*at) <= CREDIT_TICKS);
        if let Some(by) = credit.and_then(|(by, _)| self.seats.get_mut(by)) {
            by.knockouts += 1;
        }
    }

    /// What two peers may compare: which match of the session, and the lines.
    pub fn peer_stable_checksum(&self) -> u64 {
        let mut digest = ambition_platformer2d_core::snapshot::PeerDigest::in_domain("match.tally")
            .opt_u64(self.of.as_ref().map(MatchInstance::peer_match_digest))
            .u64(self.seats.len() as u64);
        for seat in &self.seats {
            digest = digest
                .u64(u64::from(seat.knockouts))
                .u64(u64::from(seat.falls))
                .opt_u64(seat.last_fall)
                .u64(u64::from(seat.damage_dealt))
                .opt_u64(seat.struck_by.map(|(by, _)| by as u64))
                .opt_u64(seat.struck_by.map(|(_, at)| at));
        }
        digest.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fall_credits_the_last_hit_once_and_only_while_it_is_recent() {
        let active = ActiveMatch::for_test(2);
        let mut tally = MatchTally::default();
        tally.begin(&active);
        tally.damaged(0, 1, 12, 100);
        tally.fell(1, 200);
        // Back on the stage, it walks off with no hit in between.
        tally.fell(1, 260);
        tally.damaged(1, 0, 5, 300);
        tally.fell(0, 301 + CREDIT_TICKS);
        let lines = tally.seats(&active);
        assert_eq!((lines[0].knockouts, lines[0].falls, lines[0].damage_dealt), (1, 1, 12));
        assert_eq!((lines[1].knockouts, lines[1].falls, lines[1].damage_dealt), (0, 2, 5));
    }
}
