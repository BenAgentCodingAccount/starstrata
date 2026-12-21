//! Something read from the engine for the window and kept a few ticks,
//! because finding it afresh every frame would cost too much.

/// The value last found and the tick it was found on. Never saved.
#[derive(Debug, Default)]
pub(super) struct TickCache<T> {
    found_at: Option<u64>,
    value: T,
}

impl<T> TickCache<T> {
    /// Find the value again if it is `every` ticks old at tick `now` (or
    /// from another game: the tick went back).
    pub fn refresh(&mut self, now: u64, every: u64, find: impl FnOnce() -> T) {
        let stale = self.found_at.is_none_or(|at| now < at || now >= at + every);
        if stale {
            self.value = find();
            self.found_at = Some(now);
        }
    }

    /// Find it again at the next refresh, however fresh: something it
    /// depends on changed between ticks.
    pub fn forget(&mut self) {
        self.found_at = None;
    }

    /// The value last found.
    pub fn get(&self) -> &T {
        &self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_kept_until_old_forgotten_or_from_another_game() {
        let mut cache = TickCache::default();
        cache.refresh(20, 10, || 1);
        cache.refresh(29, 10, || 2);
        assert_eq!(*cache.get(), 1, "kept");
        cache.refresh(30, 10, || 3);
        assert_eq!(*cache.get(), 3, "old");
        cache.refresh(5, 10, || 4);
        assert_eq!(*cache.get(), 4, "the tick went back");
        cache.forget();
        cache.refresh(5, 10, || 5);
        assert_eq!(*cache.get(), 5);
    }
}
