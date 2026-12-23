//! Chance from a seeded stream, and from nothing else.
//!
//! The core can run inside a simulation that every peer must agree on, so it
//! links no generator that can seed itself. Every draw here takes the stream
//! its caller seeded.

use rand_chacha::rand_core::RngCore;

/// A number in `0..n`, each as likely as the others.
pub fn below(rng: &mut impl RngCore, n: usize) -> usize {
    let n = n as u32;
    debug_assert!(n > 0);
    // The products under this mark would favour some numbers: draw again.
    let mark = n.wrapping_neg() % n;
    loop {
        let wide = u64::from(rng.next_u32()) * u64::from(n);
        if wide as u32 >= mark {
            return (wide >> 32) as usize;
        }
    }
}

/// A number in `0.0..1.0`.
pub fn unit(rng: &mut impl RngCore) -> f32 {
    (rng.next_u32() >> 8) as f32 / (1u32 << 24) as f32
}

/// A number in `low..high`.
pub fn between(rng: &mut impl RngCore, low: f32, high: f32) -> f32 {
    low + (high - low) * unit(rng)
}

/// Put `count` items, drawn at random from the whole slice, at its front.
/// Returns them.
pub fn draw_to_front<'a, T>(rng: &mut impl RngCore, items: &'a mut [T], count: usize) -> &'a mut [T] {
    let count = count.min(items.len());
    for i in 0..count {
        let j = i + below(rng, items.len() - i);
        items.swap(i, j);
    }
    &mut items[..count]
}

pub fn shuffle<T>(rng: &mut impl RngCore, items: &mut [T]) {
    let all = items.len();
    draw_to_front(rng, items, all);
}
