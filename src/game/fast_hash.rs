//! Hash maps for the simulation's hot lookups: [`FastMap`] and [`FastSet`]
//! hash a small key in a few instructions, where the standard hasher guards
//! against hostile keys, which there are none of here. Lookups only, never
//! iterated, like every hash map in the simulation (AGENTS.md Rule #5).

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

pub type FastMap<K, V> = HashMap<K, V, BuildHasherDefault<FastHasher>>;
pub type FastSet<K> = HashSet<K, BuildHasherDefault<FastHasher>>;

const MULTIPLIER: u64 = 0xf135_7aea_2e62_a9c5;

/// Each word added and multiplied in, the well-mixed high bits brought down
/// at the end (the table picks its bucket by the low ones).
#[derive(Debug, Default, Clone, Copy)]
pub struct FastHasher(u64);

impl Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0.rotate_left(26)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(u64::from(b));
        }
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = self.0.wrapping_add(n).wrapping_mul(MULTIPLIER);
    }

    fn write_u8(&mut self, n: u8) {
        self.write_u64(u64::from(n));
    }

    fn write_u16(&mut self, n: u16) {
        self.write_u64(u64::from(n));
    }

    fn write_i16(&mut self, n: i16) {
        self.write_u64(n as u64);
    }

    fn write_u32(&mut self, n: u32) {
        self.write_u64(u64::from(n));
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::Position;

    #[test]
    fn tiles_near_each_other_spread_over_the_buckets() {
        let mut used = std::collections::BTreeSet::new();
        for i in 0..1024u16 {
            let mut hasher = FastHasher::default();
            let at = Position::primary(i % 32, i / 32);
            std::hash::Hash::hash(&at, &mut hasher);
            used.insert(hasher.finish() % 1024);
        }
        // Thrown at random, 1024 keys fill about 647 of 1024 buckets.
        assert!(used.len() > 550, "{} buckets", used.len());
    }
}
