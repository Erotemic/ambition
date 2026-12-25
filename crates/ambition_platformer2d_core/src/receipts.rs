//! Receipts: what became of each request an operation's owner answers.
//!
//! The owner of an operation keeps a receipt for each request a requester
//! names with a key. The contract:
//!
//! - A key names one request. While the book holds a receipt for a key, a new
//!   request with that key is refused ([`ReceiptRefusal::KeyInUse`]): the
//!   receipt stays the answer to the first one. A requester uses a fresh key
//!   for each request.
//! - An outstanding receipt (the request is not settled) is never forgotten.
//!   The book holds at most `capacity` receipts; a new request when it is full
//!   is refused ([`ReceiptRefusal::Full`]), and no receipt is evicted.
//! - The owner opens the receipt before the request has an effect: a request
//!   that gets no receipt has no effect.
//! - A [`ReceiptRefusal::Full`] refusal is noted under its key, so the
//!   requester can read it ([`Receipts::refusal_of`]). A note is kept as a settled
//!   receipt is, and the book keeps at most `capacity` notes (a new note
//!   replaces the oldest). A requester that finds no receipt and no note for
//!   its key after `keep_ticks` takes the request as lost.
//! - An owner can forget a requester's settled receipts to make room for that
//!   requester's new request ([`Receipts::forget_settled`]): the requester asked
//!   again, and reads its latest.
//! - A settled receipt is kept for `keep_ticks` simulation ticks after it
//!   settles, so a requester that reads once a frame sees it, and is then
//!   forgotten. A requester acts on it within that time.
//!
//! The book is simulation state: its owner registers it for rollback (with
//! the owner's resource), and advances its clock once a step ([`Receipts::tick`]).

use std::collections::BTreeMap;

/// One receipt: the request's latest answer and, once it is settled, the tick
/// it settled on.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Receipt<V> {
    pub answer: V,
    settled_on: Option<u32>,
}

impl<V> Receipt<V> {
    /// Whether nothing more will happen to the request.
    pub fn settled(&self) -> bool {
        self.settled_on.is_some()
    }
}

/// Why a request got no receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReceiptRefusal {
    /// The book holds a receipt for this key.
    KeyInUse,
    /// The book holds as many receipts as it may.
    Full,
}

/// The receipts of one owner's requests, by key.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Receipts<K: Ord, V> {
    entries: BTreeMap<K, Receipt<V>>,
    /// The keys refused as [`ReceiptRefusal::Full`], with the tick of each.
    turned_away: BTreeMap<K, u32>,
    clock: u32,
    capacity: usize,
    keep_ticks: u32,
}

impl<K: Ord + Clone, V> Receipts<K, V> {
    /// An empty book of at most `capacity` receipts, each kept `keep_ticks`
    /// after it settles.
    pub fn new(capacity: usize, keep_ticks: u32) -> Self {
        Self { entries: BTreeMap::new(), turned_away: BTreeMap::new(), clock: 0, capacity, keep_ticks }
    }

    /// Open a receipt for a new request with its first answer.
    pub fn open(&mut self, key: K, answer: V, settled: bool) -> Result<(), ReceiptRefusal> {
        if self.entries.contains_key(&key) {
            return Err(ReceiptRefusal::KeyInUse);
        }
        if self.entries.len() >= self.capacity {
            if self.turned_away.len() >= self.capacity.max(1) && !self.turned_away.contains_key(&key) {
                let clock = self.clock;
                let oldest = self.turned_away.iter().max_by_key(|(_, on)| clock.wrapping_sub(**on)).map(|(key, _)| key.clone());
                if let Some(oldest) = oldest {
                    self.turned_away.remove(&oldest);
                }
            }
            self.turned_away.insert(key, self.clock);
            return Err(ReceiptRefusal::Full);
        }
        let settled_on = settled.then_some(self.clock);
        self.entries.insert(key, Receipt { answer, settled_on });
        Ok(())
    }

    /// Give an open request a new answer. A settled receipt does not change:
    /// returns `false`, as for a key with no receipt.
    pub fn answer(&mut self, key: &K, answer: V, settled: bool) -> bool {
        let clock = self.clock;
        match self.entries.get_mut(key) {
            Some(receipt) if !receipt.settled() => {
                receipt.answer = answer;
                receipt.settled_on = settled.then_some(clock);
                true
            }
            _ => false,
        }
    }

    /// The receipt of `key`, if the book holds it.
    pub fn get(&self, key: &K) -> Option<&Receipt<V>> {
        self.entries.get(key)
    }

    /// The latest answer to `key`, if the book holds it.
    pub fn answer_of(&self, key: &K) -> Option<&V> {
        self.entries.get(key).map(|receipt| &receipt.answer)
    }

    /// Why the request of `key` got no receipt, if the book noted it.
    pub fn refusal_of(&self, key: &K) -> Option<ReceiptRefusal> {
        self.turned_away.contains_key(key).then_some(ReceiptRefusal::Full)
    }

    /// Forget each settled receipt whose key `of` names: the requester asks
    /// again and reads only its new receipt. Outstanding receipts stay.
    pub fn forget_settled(&mut self, of: impl Fn(&K) -> bool) {
        self.entries.retain(|key, receipt| !(receipt.settled() && of(key)));
    }

    /// The book's clock: the ticks it has advanced.
    pub fn clock(&self) -> u32 {
        self.clock
    }

    /// The requests not yet settled, oldest key first.
    pub fn outstanding(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().filter(|(_, receipt)| !receipt.settled()).map(|(key, receipt)| (key, &receipt.answer))
    }

    /// Every receipt, in key order.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &Receipt<V>)> {
        self.entries.iter()
    }

    /// Whether a new request would be refused as [`ReceiptRefusal::Full`].
    pub fn is_full(&self) -> bool {
        self.entries.len() >= self.capacity
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Advance one simulation tick, and forget each settled receipt kept for
    /// its time.
    pub fn tick(&mut self) {
        self.clock = self.clock.wrapping_add(1);
        let (clock, keep) = (self.clock, self.keep_ticks);
        self.entries.retain(|_, receipt| receipt.settled_on.is_none_or(|on| clock.wrapping_sub(on) <= keep));
        self.turned_away.retain(|_, on| clock.wrapping_sub(*on) <= keep);
    }

    /// Feed the book's state to a checksum: the clock, then each key, answer
    /// and settle tick, by the caller's writers.
    pub fn write_checksum(
        &self,
        out: &mut Vec<u8>,
        mut key: impl FnMut(&mut Vec<u8>, &K),
        mut answer: impl FnMut(&mut Vec<u8>, &V),
    ) {
        use crate::snapshot::{put_bool, put_u32, put_u64};
        put_u32(out, self.clock);
        put_u64(out, self.entries.len() as u64);
        for (k, receipt) in &self.entries {
            key(out, k);
            answer(out, &receipt.answer);
            put_bool(out, receipt.settled_on.is_some());
            put_u32(out, receipt.settled_on.unwrap_or(0));
        }
        put_u64(out, self.turned_away.len() as u64);
        for (k, on) in &self.turned_away {
            key(out, k);
            put_u32(out, *on);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outstanding_receipt_stays_and_a_settled_one_is_kept_for_its_time() {
        let mut book = Receipts::new(2, 3);
        book.open(1, "waiting", false).unwrap();
        book.open(2, "refused", true).unwrap();
        assert_eq!(book.open(3, "x", false), Err(ReceiptRefusal::Full), "a full book evicts nothing");
        assert_eq!(book.open(1, "again", false), Err(ReceiptRefusal::KeyInUse));
        for _ in 0..3 {
            book.tick();
        }
        assert_eq!(book.answer_of(&2), Some(&"refused"), "kept for its time");
        book.tick();
        assert_eq!(book.answer_of(&2), None, "then forgotten");
        for _ in 0..100 {
            book.tick();
        }
        assert_eq!(book.answer_of(&1), Some(&"waiting"), "an outstanding receipt is never forgotten");
        assert!(book.answer(&1, "done", true));
        assert!(!book.answer(&1, "changed", true), "a settled receipt does not change");
        assert_eq!(book.answer_of(&1), Some(&"done"));
    }

    #[test]
    fn a_full_book_notes_its_refusal_and_a_requester_forgets_its_settled_receipts() {
        let mut book = Receipts::new(2, 3);
        book.open((7, 1), "answered", true).unwrap();
        book.open((8, 1), "waiting", false).unwrap();
        assert_eq!(book.open((9, 1), "x", false), Err(ReceiptRefusal::Full));
        assert_eq!(book.refusal_of(&(9, 1)), Some(ReceiptRefusal::Full), "the requester can read the refusal");
        assert_eq!(book.refusal_of(&(7, 1)), None);
        book.forget_settled(|key| key.0 == 7);
        book.forget_settled(|key| key.0 == 8);
        assert_eq!(book.answer_of(&(8, 1)), Some(&"waiting"), "an outstanding receipt is not forgotten");
        book.open((7, 2), "again", true).unwrap();
        for _ in 0..4 {
            book.tick();
        }
        assert_eq!(book.refusal_of(&(9, 1)), None, "a note is kept as a settled receipt is");
        // Notes are bounded: the oldest goes.
        let mut full = Receipts::new(1, 100);
        full.open(0, "a", false).unwrap();
        for key in 1..=3 {
            assert_eq!(full.open(key, "b", false), Err(ReceiptRefusal::Full));
            full.tick();
        }
        assert_eq!((full.refusal_of(&1), full.refusal_of(&3)), (None, Some(ReceiptRefusal::Full)));
    }
}
