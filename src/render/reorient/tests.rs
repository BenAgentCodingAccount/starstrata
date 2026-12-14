use std::time::{Duration, Instant};

use super::{Reorient, REORIENT_TIME};
use crate::game::GameEngine;
use crate::render::snapshot::{build_snapshot, RenderSnapshot, TileFade};

/// A ship's turn in the frame: not a quarter turn, as a free ship flies.
const SHIP_TURN: u16 = 0x1234;
const HALF: u16 = 0x8000;
const QUARTER: u16 = 0x4000;

/// The demo, seen from the station, with the first other grid (the ship)
/// at `SHIP_TURN` and its up `up` against its own frame.
fn seen_from_outside(up: u16) -> RenderSnapshot {
    let mut s = build_snapshot(&GameEngine::new_demo_scene());
    s.grids.sprite_up = 0;
    s.grids.tile_up = 0;
    let ship = &mut s.grids.others[0];
    ship.pose.angle = SHIP_TURN;
    ship.sprite_up = SHIP_TURN.wrapping_add(up);
    ship.tile_up = ship.sprite_up;
    s
}

/// The demo seen from aboard the player's grid, its up `up`.
fn aboard(up: u16) -> RenderSnapshot {
    let mut s = build_snapshot(&GameEngine::new_demo_scene());
    for other in &mut s.grids.others {
        other.sprite_up = up;
        other.tile_up = up;
        other.pose.angle = 0;
    }
    s.grids.sprite_up = up;
    s.grids.tile_up = up;
    s
}

fn after(t0: Instant, ms: u64) -> Instant {
    t0 + Duration::from_millis(ms)
}

#[test]
fn a_grid_seen_for_the_first_time_starts_settled() {
    let mut reorient = Reorient::default();
    let built = seen_from_outside(HALF);
    let mut s = built.clone();
    reorient.apply(&mut s, Instant::now());
    assert_eq!(s, built);
    assert!(!reorient.swinging());
}

#[test]
fn docking_upside_down_swings_the_ship_half_round_and_fades_its_tiles() {
    let mut reorient = Reorient::default();
    let t0 = Instant::now();
    reorient.apply(&mut seen_from_outside(0), t0);

    // The dock: the ship's up is now half a turn from its own.
    let mut s = seen_from_outside(HALF);
    reorient.apply(&mut s, t0);
    let ship = &s.grids.others[0];
    assert_eq!(ship.sprite_up, SHIP_TURN, "starts where it was");
    assert_eq!(ship.tile_up, SHIP_TURN.wrapping_add(HALF), "new tiles");
    assert_eq!(
        ship.tile_fade,
        Some(TileFade {
            from_up: SHIP_TURN,
            alpha: 255
        }),
        "old tiles over them"
    );
    assert!(reorient.swinging());

    let mut s = seen_from_outside(HALF);
    reorient.apply(&mut s, after(t0, 200));
    let ship = &s.grids.others[0];
    assert_eq!(
        ship.sprite_up,
        SHIP_TURN.wrapping_add(QUARTER),
        "half way: a quarter turn, clockwise"
    );
    assert_eq!(ship.tile_fade.map(|f| f.alpha), Some(128));

    let built = seen_from_outside(HALF);
    let mut s = built.clone();
    reorient.apply(&mut s, after(t0, 400));
    assert_eq!(s, built, "settled: drawn as built");
    assert!(!reorient.swinging());
}

#[test]
fn aboard_the_view_swings_with_the_ship() {
    let mut reorient = Reorient::default();
    let t0 = Instant::now();
    reorient.apply(&mut aboard(0), t0);
    reorient.apply(&mut aboard(HALF), after(t0, 100));
    let mut s = aboard(HALF);
    reorient.apply(&mut s, after(t0, 300));
    assert_eq!(s.grids.view_turn(), QUARTER.wrapping_neg());
    assert!(s.grids.tile_fade.is_some());
    // Undocking swings it back the same way round, nose up again.
    let mut s = aboard(0);
    reorient.apply(&mut s, after(t0, 1000));
    assert_eq!(
        s.grids.view_turn(),
        HALF.wrapping_neg(),
        "from where it was"
    );
    let mut s = aboard(0);
    reorient.apply(&mut s, after(t0, 1000 + REORIENT_TIME.as_millis() as u64));
    assert_eq!(s.grids.view_turn(), 0);
}

#[test]
fn flying_and_changing_grids_start_no_swing() {
    let mut reorient = Reorient::default();
    let t0 = Instant::now();
    reorient.apply(&mut seen_from_outside(0), t0);
    // The ship turns as it flies: its up turns with it.
    let mut s = seen_from_outside(0);
    let ship = &mut s.grids.others[0];
    ship.pose.angle = 0x7777;
    ship.sprite_up = 0x7777;
    ship.tile_up = 0x7777;
    let built = s.clone();
    reorient.apply(&mut s, after(t0, 16));
    assert_eq!(s, built);
    // The whole frame turns (the player crossed into a turned grid).
    let mut s = aboard(QUARTER);
    let built = s.clone();
    let mut reorient = Reorient::default();
    reorient.apply(&mut aboard(QUARTER), t0);
    reorient.apply(&mut s, after(t0, 16));
    assert_eq!(s, built);
    assert!(!reorient.swinging());
}

#[test]
fn undocking_mid_swing_turns_back_from_where_it_is() {
    let mut reorient = Reorient::default();
    let t0 = Instant::now();
    reorient.apply(&mut seen_from_outside(0), t0);
    reorient.apply(&mut seen_from_outside(HALF), t0);
    let mut s = seen_from_outside(0);
    reorient.apply(&mut s, after(t0, 200));
    let ship = &s.grids.others[0];
    assert_eq!(ship.sprite_up, SHIP_TURN.wrapping_add(QUARTER), "no jump");
    assert_eq!(
        ship.tile_fade,
        Some(TileFade {
            from_up: SHIP_TURN.wrapping_add(HALF),
            alpha: 255
        }),
        "the picture that showed more fades"
    );
    let mut s = seen_from_outside(0);
    reorient.apply(&mut s, after(t0, 600));
    assert_eq!(s.grids.others[0].sprite_up, SHIP_TURN);
}

#[test]
fn a_grid_out_of_view_is_forgotten() {
    let mut reorient = Reorient::default();
    let t0 = Instant::now();
    reorient.apply(&mut seen_from_outside(0), t0);
    let mut gone = seen_from_outside(0);
    gone.grids.others.remove(0);
    reorient.apply(&mut gone, t0);
    // Back in view, docked: no swing for a change it was not seen making.
    let built = seen_from_outside(HALF);
    let mut s = built.clone();
    reorient.apply(&mut s, after(t0, 16));
    assert_eq!(s, built);
}

#[test]
fn a_hair_off_a_quarter_turn_is_that_quarter_turn() {
    // Blending a moving tree's poses can leave the up a step off.
    let mut reorient = Reorient::default();
    let t0 = Instant::now();
    reorient.apply(&mut seen_from_outside(HALF), t0);
    let mut s = seen_from_outside(HALF.wrapping_add(3));
    let built = s.clone();
    reorient.apply(&mut s, after(t0, 16));
    assert_eq!(s, built);
}
