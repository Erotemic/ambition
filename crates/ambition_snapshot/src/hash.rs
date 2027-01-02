//! Stable hashing of byte sequences.

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// Incremental FNV-1a for bytes. The caller specifies the byte order and
/// boundaries between values.
#[derive(Clone, Copy, Debug)]
pub struct StateHasher(u64);

impl Default for StateHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl StateHasher {
    pub const fn new() -> Self {
        Self(OFFSET)
    }

    pub const fn write(&mut self, bytes: &[u8]) {
        let mut index = 0;
        while index < bytes.len() {
            self.0 = (self.0 ^ bytes[index] as u64).wrapping_mul(PRIME);
            index += 1;
        }
    }

    pub const fn finish(self) -> u64 {
        self.0
    }
}

/// A [`std::hash::Hasher`] for a checksum that peers compare: FNV-1a, with
/// `usize` and `isize` as 64 bits. `DefaultHasher` hashes a length and an
/// enum's discriminant in the word size of the machine, so a 32-bit web peer
/// and a 64-bit desktop peer would report a desync that is not real.
#[derive(Clone, Copy, Debug, Default)]
pub struct PortableHasher(StateHasher);

impl PortableHasher {
    /// Read all fields of a value for a rollback probe.
    pub fn of<T: std::hash::Hash>(value: &T) -> u64 {
        let mut hasher = Self::new();
        value.hash(&mut hasher);
        std::hash::Hasher::finish(&hasher)
    }

    pub const fn new() -> Self {
        Self(StateHasher::new())
    }
}

impl std::hash::Hasher for PortableHasher {
    fn write(&mut self, bytes: &[u8]) {
        self.0.write(bytes);
    }

    fn write_usize(&mut self, value: usize) {
        self.0.write(&(value as u64).to_ne_bytes());
    }

    fn write_isize(&mut self, value: isize) {
        self.0.write(&(value as i64).to_ne_bytes());
    }

    fn finish(&self) -> u64 {
        self.0.finish()
    }
}

pub const fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = StateHasher::new();
    hash.write(bytes);
    hash.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list, a string and an enum hash their length and their discriminant
    /// as 64 bits: the value is the one a 32-bit machine gives too.
    #[test]
    fn a_portable_hash_does_not_depend_on_the_word_size() {
        use std::hash::{Hash as _, Hasher as _};
        let mut hashed = PortableHasher::new();
        (vec![7_u32], Some(3_usize)).hash(&mut hashed);
        let mut by_hand = StateHasher::new();
        for part in [&1_u64.to_ne_bytes()[..], &7_u32.to_ne_bytes(), &1_i64.to_ne_bytes(), &3_u64.to_ne_bytes()] {
            by_hand.write(part);
        }
        assert_eq!(hashed.finish(), by_hand.finish());
    }

    #[test]
    fn the_const_and_incremental_hash_match_known_fnv1a_values() {
        const FOOBAR: u64 = fnv1a(b"foobar");
        assert_eq!(FOOBAR, 0x8594_4171_f739_67e8);
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        let mut incremental = StateHasher::new();
        incremental.write(b"foo");
        incremental.write(b"bar");
        assert_eq!(incremental.finish(), FOOBAR);
    }
}
