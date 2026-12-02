//! Tell when a field has stopped changing.

/// How many past generations a [`Watch`] remembers: a field that repeats
/// with a period this long or shorter is still.
pub const MEMORY: usize = 16;

/// Remembers the last [`MEMORY`] fingerprints of a field
/// ([`crate::Field::fingerprint`]), and counts the generations for which
/// the field has only repeated itself.
///
/// A soup of Life settles into still lifes and blinkers. A presenter that
/// wants a field that is always alive seeds it again when it has been
/// still for long enough.
#[derive(Clone, Debug, Default)]
pub struct Watch {
    seen: [u64; MEMORY],
    len: usize,
    next: usize,
    still: u32,
}

impl Watch {
    /// Forget the past: the field was seeded again.
    pub fn reset(&mut self) {
        *self = Watch::default();
    }

    /// See one more generation, and give the number of generations in a row
    /// that were each one of the generations seen before them.
    pub fn observe(&mut self, fingerprint: u64) -> u32 {
        let repeats = self.seen[..self.len].contains(&fingerprint);
        self.still = if repeats { self.still + 1 } else { 0 };
        self.seen[self.next] = fingerprint;
        self.next = (self.next + 1) % MEMORY;
        self.len = (self.len + 1).min(MEMORY);
        self.still
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Edges, Field, Pattern, Rule};

    #[test]
    fn a_watch_sees_a_field_settle() {
        let mut field = Field::new(48, 48, Rule::LIFE, Edges::Dead);
        // The R-pentomino has not settled in 20 generations; a blinker is
        // still (period 2) at once.
        field.place(&Pattern::parse("r_pentomino").unwrap(), 22, 22);
        let mut watch = Watch::default();
        let mut still = 0;
        for _ in 0..20 {
            field.step();
            still = watch.observe(field.fingerprint());
        }
        assert_eq!(still, 0);
        field.clear();
        watch.reset();
        field.place(&Pattern::parse("blinker").unwrap(), 4, 4);
        for _ in 0..10 {
            field.step();
            still = watch.observe(field.fingerprint());
        }
        assert_eq!(still, 8, "each generation after the first two repeats one before it");
    }
}
