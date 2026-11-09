//! Deterministic simulation random number generator (SplitMix64).
//!
//! This module is part of the pure simulation layer: no rendering, no input
//! libraries, no delta time (AGENTS.md Rule #1 and #2).
//!
//! Every source of randomness in `game/` must come from this resource. No
//! `rand` crate, no system time, no `HashMap` iteration order.

use bevy_ecs::system::Resource;

/// Deterministic, savable random number generator for the simulation.
///
/// Uses the SplitMix64 mixing function. The state is part of
/// [`crate::game::state::SimState`] (`rng_state`), so it is hashed by
/// `canonical_hash()` and preserved by save/load: runs that start from the
/// same seed replay identically.
///
/// **Every source of randomness in `game/` must come from this resource.**
/// No `rand` crate, no system time, no `HashMap` iteration order.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct SimRng {
    state: u64,
}

impl SimRng {
    /// Create a `SimRng` from `seed`.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Return the next 64-bit value using the SplitMix64 mixing function.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }

    /// Return a value in `lo..=hi_inclusive`.
    ///
    /// Uses `lo + (next_u64() % (hi_inclusive - lo + 1))`. When `lo == hi`
    /// the divisor is `1`, so this always returns `lo` and never panics.
    pub fn range(&mut self, lo: u32, hi_inclusive: u32) -> u32 {
        lo + (self.next_u64() % (hi_inclusive - lo + 1) as u64) as u32
    }

    /// Return the current internal state (used for save/load and hashing).
    pub fn state(&self) -> u64 {
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_same_seed_identical() {
        let mut a = SimRng::new(1);
        let mut b = SimRng::new(1);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn rng_different_seed_differs() {
        let mut a = SimRng::new(0);
        let mut b = SimRng::new(1);
        assert_ne!(a.next_u64(), b.next_u64());
    }

    #[test]
    fn rng_range_lo_equals_hi() {
        let mut rng = SimRng::new(0x1234);
        for _ in 0..100 {
            assert_eq!(rng.range(5, 5), 5);
        }
    }

    #[test]
    fn rng_range_stays_within_bounds() {
        let mut rng = SimRng::new(0x1234);
        let mut seen = [false; 4];
        for _ in 0..1000 {
            let v = rng.range(0, 3);
            assert!(v <= 3);
            seen[v as usize] = true;
        }
        assert!(
            seen.iter().all(|&s| s),
            "each value should appear at least once: {:?}",
            seen
        );
    }

    #[test]
    fn rng_pinned_first_values() {
        // Pin the first 3 values of SimRng::new(0) so the algorithm can never
        // change silently. Values computed once from the SplitMix64 definition.
        let mut rng = SimRng::new(0);
        assert_eq!(rng.next_u64(), 16294208416658607535);
        assert_eq!(rng.next_u64(), 7960286522194355700);
        assert_eq!(rng.next_u64(), 487617019471545679);
    }
}
