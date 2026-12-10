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
//! - A settled receipt is kept for `keep_ticks` simulation ticks after it
//!   settles, so a requester that reads once a frame sees it, and is then
//!   forgotten. A requester acts on it within that time.
//!
//! The book is simulation state: its owner registers it for rollback (with
//! the owner's resource), and advances its clock once a step ([`Self::tick`]).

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
    clock: u32,
    capacity: usize,
    keep_ticks: u32,
}

impl<K: Ord + Clone, V> Receipts<K, V> {
    /// An empty book of at most `capacity` receipts, each kept `keep_ticks`
    /// after it settles.
    pub fn new(capacity: usize, keep_ticks: u32) -> Self {
        Self { entries: BTreeMap::new(), clock: 0, capacity, keep_ticks }
    }

    /// Open a receipt for a new request with its first answer.
    pub fn open(&mut self, key: K, answer: V, settled: bool) -> Result<(), ReceiptRefusal> {
        if self.entries.contains_key(&key) {
            return Err(ReceiptRefusal::KeyInUse);
        }
        if self.entries.len() >= self.capacity {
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

    /// The requests not yet settled, oldest key first.
    pub fn outstanding(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().filter(|(_, receipt)| !receipt.settled()).map(|(key, receipt)| (key, &receipt.answer))
    }

    /// Every receipt, in key order.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &Receipt<V>)> {
        self.entries.iter()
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
}
