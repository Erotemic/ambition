//! Stable randomness for generated rooms.
//!
//! A room source must give the same room for the same admitted inputs on
//! every peer, target and run ([`super::RoomSource`]). Its random choices
//! come from here: a seed derived with a specified hash from the world seed,
//! a domain name and the canonical bytes of the address, and a specified
//! generator over that seed. Neither depends on the platform, the visit
//! order or a cache.
//!
//! ⛔ The algorithms are part of every saved generated world. A change to
//! them changes every generated room; change [`SEED_CONTEXT`] with it, so a
//! source states the change in its identity.

/// The derivation context: BLAKE3 in key-derivation mode with this string.
pub const SEED_CONTEXT: &str = "ambition room seed v1";

/// A 64-bit seed of one generated choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RoomSeed(pub u64);

impl RoomSeed {
    /// The seed of `parts` in `domain` of the world seeded `world`.
    ///
    /// The input is unambiguous: the world seed as 8 little-endian bytes,
    /// then the domain and each part, each prefixed by its length as 8
    /// little-endian bytes. Two domains never share a seed by concatenation.
    pub fn derive(world: u64, domain: &str, parts: &[&[u8]]) -> Self {
        let mut hasher = blake3::Hasher::new_derive_key(SEED_CONTEXT);
        hasher.update(&world.to_le_bytes());
        for part in std::iter::once(domain.as_bytes()).chain(parts.iter().copied()) {
            hasher.update(&(part.len() as u64).to_le_bytes());
            hasher.update(part);
        }
        let digest = hasher.finalize();
        let mut first = [0u8; 8];
        first.copy_from_slice(&digest.as_bytes()[..8]);
        Self(u64::from_le_bytes(first))
    }

    /// A generator that starts at this seed.
    pub fn rng(self) -> SeededRng {
        SeededRng { state: self.0 }
    }
}

/// SplitMix64 (Steele, Lea and Flood, 2014): a small, specified generator.
#[derive(Clone, Debug)]
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A uniform value in `0..bound`, without modulo bias (rejection).
    /// `bound` must not be zero.
    pub fn below(&mut self, bound: u64) -> u64 {
        assert!(bound > 0, "a choice among no values");
        let zone = u64::MAX - (u64::MAX % bound);
        loop {
            let value = self.next_u64();
            if value < zone {
                return value % bound;
            }
        }
    }

    /// The index chosen in proportion to `weights`; `None` when every
    /// weight is zero.
    pub fn weighted(&mut self, weights: &[u32]) -> Option<usize> {
        let total: u64 = weights.iter().map(|&weight| u64::from(weight)).sum();
        if total == 0 {
            return None;
        }
        let mut pick = self.below(total);
        for (index, &weight) in weights.iter().enumerate() {
            if pick < u64::from(weight) {
                return Some(index);
            }
            pick -= u64::from(weight);
        }
        unreachable!("the pick is below the total weight")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pinned vectors: a change to the derivation or the generator moves
    /// every generated room, and must be a deliberate one.
    #[test]
    fn the_seed_and_the_generator_are_the_specified_algorithms() {
        // SplitMix64 from 0: the published first outputs.
        let mut rng = RoomSeed(0).rng();
        assert_eq!(rng.next_u64(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(rng.next_u64(), 0x6E78_9E6A_A1B9_65F4);
        let seed = RoomSeed::derive(7, "hotel.guest", &[b"1729"]);
        assert_eq!(seed, RoomSeed::derive(7, "hotel.guest", &[b"1729"]), "a pure function");
        assert_ne!(seed, RoomSeed::derive(8, "hotel.guest", &[b"1729"]), "the world seed counts");
        assert_ne!(seed, RoomSeed::derive(7, "hotel.gues", &[b"t1729"]), "no concatenation aliases");
        assert_ne!(seed, RoomSeed::derive(7, "hotel.guest", &[b"17", b"29"]), "parts are delimited");
    }

    #[test]
    fn a_choice_stays_in_range_and_follows_its_weights() {
        let mut rng = RoomSeed::derive(1, "test", &[]).rng();
        let mut counts = [0u32; 3];
        for _ in 0..3000 {
            assert!(rng.below(5) < 5);
            counts[rng.weighted(&[1, 0, 2]).unwrap()] += 1;
        }
        assert_eq!(counts[1], 0, "a zero weight is never chosen");
        assert!(counts[2] > counts[0], "a heavier weight is chosen more: {counts:?}");
        assert_eq!(rng.weighted(&[0, 0]), None);
    }
}
