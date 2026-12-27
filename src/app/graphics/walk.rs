//! [`Walk`]: turning WASD into steps of the possessed person.
//!
//! - A press is one step, however short it is.
//! - A key held for [`REPEAT_AFTER`] goes on walking until it is let go.
//! - A step is only sent when they can take it on the next tick. It never
//!   waits in their queue while they finish the last one: it would still
//!   come after the key was let go.
//! - Outside, a key held towards open space for a moment
//!   (`push_off_hold_ticks`) lets go of the hull with a push that way.

use std::time::Duration;

use starstrata::game::world::PlayerCommand;
use starstrata::game::{GameEngine, MoveIntent};
use starstrata::render::{held_move_to_enqueue, StarstrataInput};

/// How long a key is held before it walks on. A tap is let go well before
/// this, and a crew member's step takes longer, so walking has no pause
/// after the first step.
const REPEAT_AFTER: Duration = Duration::from_millis(200);

/// A tick of `push_off_hold_ticks`, in real time at any speed of the game.
const HOLD_TICK: Duration = Duration::from_millis(100);

/// The WASD walk between updates.
#[derive(Debug, Default)]
pub(super) struct Walk {
    /// The latest press whose step is still to be sent.
    tapped: Option<StarstrataInput>,
    /// How long ago the latest press was.
    since_press: Duration,
    /// The key held to push off the hull, and for how long.
    pushing: Option<(StarstrataInput, Duration)>,
}

impl Walk {
    /// Send the possessed person's next step, if one is due. `tapped` is the
    /// key pressed since the last update, `held` the one held now, and
    /// `elapsed` the time since that update.
    pub(super) fn update(
        &mut self,
        engine: &mut GameEngine,
        tapped: Option<StarstrataInput>,
        held: Option<StarstrataInput>,
        paused: bool,
        elapsed: Duration,
    ) {
        if tapped.is_some() {
            self.tapped = tapped;
            self.since_press = Duration::ZERO;
        } else {
            self.since_press = self.since_press.saturating_add(elapsed);
        }
        // Pressing keys at a still picture must not become a walk.
        if paused && engine.queued_intents() > 0 {
            self.tapped = None;
        }
        let elapsed = if paused { Duration::ZERO } else { elapsed };
        if let Some(push) = self.push(engine, held, elapsed) {
            self.tapped = None;
            engine.enqueue(push);
            return;
        }
        if let Some(step) = self.next_step(engine, held) {
            self.tapped = None;
            engine.enqueue_tree_move(step);
        }
    }

    /// The push off the hull, once `held` was held towards open space long
    /// enough. Letting go, another key or a hull that way starts it afresh.
    fn push(
        &mut self,
        engine: &GameEngine,
        held: Option<StarstrataInput>,
        elapsed: Duration,
    ) -> Option<PlayerCommand> {
        let was = self.pushing.take();
        let key = held?;
        let push = engine.push_off_towards(held_move_to_enqueue(0, held)?)?;
        let before = was.filter(|(k, _)| *k == key).map(|(_, long)| long);
        let long = before.map_or(Duration::ZERO, |long| long + elapsed);
        if long >= HOLD_TICK * u32::from(engine.defs().spacewalk.push_off_hold_ticks) {
            return Some(push);
        }
        self.pushing = Some((key, long));
        None
    }

    /// The step to send now: the press still to be sent, else the held key's.
    fn next_step(&self, engine: &GameEngine, held: Option<StarstrataInput>) -> Option<MoveIntent> {
        let who = engine.player()?;
        if engine.load_of(who).step_wait > 0 {
            return None;
        }
        let held = held.filter(|_| self.since_press >= REPEAT_AFTER);
        held_move_to_enqueue(engine.queued_intents(), self.tapped.or(held))
    }
}

#[cfg(test)]
mod tests {
    use super::super::clock::TickClock;
    use super::*;
    use starstrata::game::world::Path;
    use StarstrataInput as I;

    const TICK: Duration = Duration::from_millis(100);
    const FRAME: Duration = Duration::from_millis(5);

    /// Presses of a key, each from and to a time in ms.
    type Presses<'a> = &'a [(u64, u64, I)];

    /// A game with the player, or a crew member (who takes a few ticks a
    /// step), possessed in the middle of the corridor.
    fn corridor(crew: bool) -> GameEngine {
        let mut engine = GameEngine::new_demo_scene();
        if crew {
            let who = (1..)
                .filter_map(|id| engine.body_by_id(id))
                .find(|&who| engine.ecs.get::<Path>(who).is_some())
                .expect("the demo has crew");
            engine.set_player(who);
        }
        engine
    }

    /// From the middle of the corridor, play `presses` for `ms`, the first
    /// tick due `phase` ms in, and count the tiles walked at normal speed.
    fn tiles_walked(engine: &mut GameEngine, phase: u64, presses: Presses, ms: u64) -> usize {
        tiles_walked_at(engine, 1, phase, presses, ms)
    }

    /// [`tiles_walked`] at `speed` times normal speed.
    fn tiles_walked_at(
        engine: &mut GameEngine,
        speed: u32,
        phase: u64,
        presses: Presses,
        ms: u64,
    ) -> usize {
        let who = engine.player().unwrap();
        let start = engine.player_position().unwrap().with_xy(75, 90);
        engine.ecs.entity_mut(who).insert(start);
        let mut walk = Walk::default();
        let mut clock = TickClock::new(TICK);
        clock.add(TICK - Duration::from_millis(phase));
        clock.set_speed(speed);
        let mut at = engine.player_position();
        let mut tiles = 0;
        for now in (0..ms).step_by(FRAME.as_millis() as usize) {
            clock.add(FRAME);
            let on = |&&(from, to, _): &&(u64, u64, I)| (from..to).contains(&now);
            let tapped = presses.iter().find(|p| p.0 == now).map(|p| p.2);
            let held = presses.iter().find(on).map(|p| p.2);
            walk.update(engine, tapped, held, false, FRAME);
            while clock.take_tick() {
                engine.tick();
                tiles += usize::from(engine.player_position() != at);
                at = engine.player_position();
            }
        }
        tiles
    }

    #[test]
    fn a_tap_is_one_tile_at_every_speed_whenever_the_tick_falls() {
        for crew in [false, true] {
            let mut engine = corridor(crew);
            for (speed, phase, held_for) in (1..=3).flat_map(|speed| {
                (5..=100)
                    .step_by(5)
                    .flat_map(move |phase| [5, 60, 120, 180].map(|held| (speed, phase, held)))
            }) {
                let presses = [(0, held_for, I::Left)];
                assert_eq!(
                    tiles_walked_at(&mut engine, speed, phase, &presses, 800),
                    1,
                    "crew {crew}, speed {speed}, tick at {phase} ms, held {held_for} ms"
                );
            }
        }
    }

    #[test]
    fn two_taps_are_two_tiles() {
        let presses = [(0, 80, I::Left), (160, 240, I::Left)];
        for crew in [false, true] {
            let tiles = tiles_walked(&mut corridor(crew), 50, &presses, 1500);
            assert_eq!(tiles, 2, "crew {crew}");
        }
    }

    #[test]
    fn holding_walks_on_at_full_pace_and_stops_on_release() {
        // A step every 3 ticks: at 50, 350, 650 and 950 ms.
        let mut engine = corridor(true);
        let walked = tiles_walked(&mut engine, 50, &[(0, 1000, I::Left)], 1000);
        assert_eq!(walked, 4, "no pause after the first step");
        let after = tiles_walked(&mut corridor(true), 50, &[(0, 1000, I::Left)], 3000);
        assert_eq!(after, walked, "nothing left over once let go");
    }

    #[test]
    fn outside_a_key_held_towards_open_space_pushes_off_and_a_tap_does_not() {
        use starstrata::game::world::Position;
        let hold = |ms: u64, way: I| {
            let mut engine = GameEngine::new_demo_scene();
            let who = engine.player().unwrap();
            let west = starstrata::game::demo_scene::STATION_MIN_X - 1;
            let at = Position::primary(west, 80);
            engine.ecs.entity_mut(who).insert(at);
            let mut walk = Walk::default();
            for now in (0..900).step_by(50) {
                let held = (now < ms).then_some(way);
                let tapped = if now == 0 { held } else { None };
                walk.update(&mut engine, tapped, held, false, TICK / 2);
                if now % 100 == 50 {
                    engine.tick();
                }
            }
            engine.player_adrift().is_some()
        };
        assert!(hold(700, I::Left));
        assert!(!hold(300, I::Left), "let go too soon");
        assert!(!hold(900, I::Up), "along the hull is a walk");
        assert!(!hold(900, I::Right), "the hull is there");
    }

    #[test]
    fn paused_presses_queue_one_step() {
        let mut engine = GameEngine::new_demo_scene();
        let mut walk = Walk::default();
        for _ in 0..5 {
            walk.update(&mut engine, Some(I::Left), Some(I::Left), true, TICK);
        }

        assert_eq!((engine.queued_intents(), walk.tapped), (1, None));
    }
}
