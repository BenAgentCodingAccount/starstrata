//! [`TickClock`]: when the window loop runs simulation ticks. A fixed
//! timestep with an accumulator: real time is added up as it passes, and
//! each whole tick's worth runs one tick, so the game keeps its tick rate
//! whatever the frame rate (no time is lost to a frame that overshoots).
//! The game's speed ([`TickClock::set_speed`]) makes real time count double
//! or triple, or not at all.

use std::time::Duration;

/// The most ticks a long stall (a dragged window, a breakpoint) may owe:
/// past it the debt is dropped, so the game slows down instead of running
/// a burst of catch-up ticks that each make the next frame later still.
pub(super) const MAX_TICKS_OWED: u32 = 4;

/// Real time owed to the simulation, in whole ticks and the part of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TickClock {
    tick: Duration,
    /// Game time owed: real time, times the speed it passed at.
    owed: Duration,
    /// How many times real time counts; 0 is paused.
    speed: u32,
}

impl TickClock {
    /// A clock for ticks `tick` long (at least a nanosecond), owing
    /// nothing.
    pub(super) fn new(tick: Duration) -> Self {
        TickClock {
            tick: tick.max(Duration::from_nanos(1)),
            owed: Duration::ZERO,
            speed: 1,
        }
    }

    /// Count real time `speed` times from now on (0: not at all). Add the
    /// time that passed at the old speed first.
    pub(super) fn set_speed(&mut self, speed: u32) {
        self.speed = speed;
    }

    /// How long a tick takes in real time; `None` while paused.
    pub(super) fn real_tick(&self) -> Option<Duration> {
        self.tick.checked_div(self.speed)
    }

    /// `real` time as game time, at the speed now.
    fn game_time(&self, real: Duration) -> Duration {
        real.saturating_mul(self.speed)
    }

    /// Add `elapsed` real time, capped at [`MAX_TICKS_OWED`] ticks owed
    /// whatever the speed.
    pub(super) fn add(&mut self, elapsed: Duration) {
        self.owed = self
            .owed
            .saturating_add(self.game_time(elapsed))
            .min(self.tick * MAX_TICKS_OWED);
    }

    /// Take one tick's worth if a whole tick is owed: `true` means run a
    /// tick now.
    pub(super) fn take_tick(&mut self) -> bool {
        if self.owed >= self.tick {
            self.owed -= self.tick;
            true
        } else {
            false
        }
    }

    /// How much real time until the next tick is owed, counting `since`
    /// real time not yet added; `None` while paused.
    pub(super) fn until_next(&self, since: Duration) -> Option<Duration> {
        let owed = self.owed.saturating_add(self.game_time(since));
        self.tick.saturating_sub(owed).checked_div(self.speed)
    }

    /// How far into the next tick the owed time is, as a blend for
    /// drawing (0 to 65536, see `tick_blend`).
    #[cfg(test)]
    pub(super) fn blend(&self) -> u32 {
        self.blend_after(Duration::ZERO)
    }

    /// [`Self::blend`], counting `since` real time not yet added (a frame
    /// drawn a little after the last tick check).
    pub(super) fn blend_after(&self, since: Duration) -> u32 {
        starstrata::render::snapshot::tick_blend(
            self.owed.saturating_add(self.game_time(since)).as_nanos(),
            self.tick.as_nanos(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: Duration = Duration::from_millis(100);

    fn ticks(clock: &mut TickClock) -> u32 {
        let mut n = 0;
        while clock.take_tick() {
            n += 1;
        }
        n
    }

    #[test]
    fn overshoot_carries_into_the_next_tick() {
        // Frames of 70 ms: 10 frames are 700 ms, so exactly 7 ticks, where
        // resetting the timer at each tick would lose 40 ms every tick.
        let mut clock = TickClock::new(TICK);
        let mut total = 0;
        for _ in 0..10 {
            clock.add(Duration::from_millis(70));
            total += ticks(&mut clock);
        }
        assert_eq!(total, 7);
        assert_eq!(clock.blend(), 0, "700 ms is a whole number of ticks");
    }

    #[test]
    fn a_long_stall_owes_at_most_the_cap() {
        let mut clock = TickClock::new(TICK);
        clock.add(Duration::from_secs(5));
        assert_eq!(ticks(&mut clock), MAX_TICKS_OWED);
        assert_eq!(clock.blend(), 0);
    }

    #[test]
    fn blend_and_wait_follow_the_owed_part_of_a_tick() {
        let mut clock = TickClock::new(TICK);
        clock.add(Duration::from_millis(125));
        assert!(clock.take_tick());
        assert!(!clock.take_tick());
        assert_eq!(clock.blend(), 65536 / 4);
        assert_eq!(
            clock.until_next(Duration::ZERO),
            Some(Duration::from_millis(75))
        );
        assert_eq!(
            clock.until_next(Duration::from_millis(80)),
            Some(Duration::ZERO),
            "due already"
        );
    }

    #[test]
    fn a_faster_clock_runs_that_many_times_the_ticks() {
        for speed in 1..=3 {
            let mut clock = TickClock::new(TICK);
            clock.set_speed(speed);
            let mut total = 0;
            for _ in 0..100 {
                clock.add(Duration::from_millis(16));
                total += ticks(&mut clock);
            }
            assert_eq!(total, 16 * speed, "1.6 s at {speed}x");
        }
    }

    #[test]
    fn the_blend_and_the_wait_follow_the_speed() {
        let mut clock = TickClock::new(TICK);
        clock.set_speed(2);
        clock.add(Duration::from_millis(10));
        let since = Duration::from_millis(15);
        assert_eq!(clock.blend_after(since), 65536 / 2, "50 of 100 ms");
        assert_eq!(clock.until_next(since), Some(Duration::from_millis(25)));
        assert_eq!(clock.real_tick(), Some(TICK / 2));
    }

    #[test]
    fn a_stall_at_full_speed_owes_no_more_than_at_normal() {
        let mut clock = TickClock::new(TICK);
        clock.set_speed(3);
        clock.add(Duration::from_secs(5));
        assert_eq!(ticks(&mut clock), MAX_TICKS_OWED);
    }

    #[test]
    fn paused_time_is_never_owed() {
        let mut clock = TickClock::new(TICK);
        clock.add(Duration::from_millis(25));
        clock.set_speed(0);
        clock.add(Duration::from_secs(60));
        assert!(!clock.take_tick());
        let hour = Duration::from_secs(3600);
        assert_eq!(clock.blend_after(hour), 65536 / 4, "the picture stands");
        assert_eq!(clock.until_next(hour), None);
        // Going on carries on mid-tick, with no burst.
        clock.set_speed(1);
        assert_eq!(
            clock.until_next(Duration::ZERO),
            Some(Duration::from_millis(75))
        );
    }
}
