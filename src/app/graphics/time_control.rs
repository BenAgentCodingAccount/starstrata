//! How fast the game runs: paused, or at one of three speeds. A choice of
//! the window's, never part of the simulation or its saves: every tick is
//! the same tick, the window only runs more or fewer of them a second
//! ([`super::clock::TickClock::set_speed`]).

/// A speed the game can run at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum SimSpeed {
    /// No ticks run.
    Paused,
    /// The tick rate of the options file.
    #[default]
    Normal,
    /// Twice that.
    Fast,
    /// Three times that.
    SuperFast,
}

impl SimSpeed {
    /// How many times the normal tick rate it is.
    pub(super) fn factor(self) -> u32 {
        match self {
            SimSpeed::Paused => 0,
            SimSpeed::Normal => 1,
            SimSpeed::Fast => 2,
            SimSpeed::SuperFast => 3,
        }
    }
}

/// The speed the player picked, and whether they paused it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct TimeControl {
    /// The speed while not paused (never [`SimSpeed::Paused`]).
    running: SimSpeed,
    paused: bool,
}

impl TimeControl {
    /// The speed now.
    pub(super) fn speed(&self) -> SimSpeed {
        if self.paused {
            SimSpeed::Paused
        } else {
            self.running
        }
    }

    /// Pause, or go on at the speed from before.
    pub(super) fn toggle_pause(&mut self) {
        self.paused = !self.paused;
    }

    /// Run at `speed` from now on, paused or not before. Setting
    /// [`SimSpeed::Paused`] keeps the speed to go on at.
    pub(super) fn set(&mut self, speed: SimSpeed) {
        self.paused = speed == SimSpeed::Paused;
        if !self.paused {
            self.running = speed;
        }
    }

    /// The speed number key `n` picks (counted from 0, as the keys' inputs
    /// are), if it is one of the three.
    pub(super) fn of_key(n: u8) -> Option<SimSpeed> {
        [SimSpeed::Normal, SimSpeed::Fast, SimSpeed::SuperFast]
            .get(usize::from(n))
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pausing_comes_back_to_the_speed_before() {
        let mut time = TimeControl::default();
        assert_eq!(time.speed(), SimSpeed::Normal);
        time.set(SimSpeed::SuperFast);
        time.toggle_pause();
        assert_eq!(time.speed(), SimSpeed::Paused);
        time.toggle_pause();
        assert_eq!(time.speed(), SimSpeed::SuperFast);
        time.set(SimSpeed::Paused);
        time.toggle_pause();
        assert_eq!(time.speed(), SimSpeed::SuperFast);
    }

    #[test]
    fn picking_a_speed_unpauses() {
        let mut time = TimeControl::default();
        time.toggle_pause();
        time.set(SimSpeed::Fast);
        assert_eq!(time.speed(), SimSpeed::Fast);
    }

    #[test]
    fn keys_1_to_3_are_the_speeds() {
        let factors = [0, 1, 2, 3].map(|n| TimeControl::of_key(n).map(SimSpeed::factor));
        assert_eq!(factors, [Some(1), Some(2), Some(3), None]);
    }
}
