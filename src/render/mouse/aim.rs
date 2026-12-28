//! Shooting with the mouse (`docs/design/projectiles.md`, decision 6): with
//! a gun in the active hand, a left click anywhere in the world fires at
//! the exact point clicked. The simulation settles the rest: whether the
//! gun can shoot, point blank, the player's own tile.

use crate::game::view::StanceView;
use crate::game::world::PlayerCommand;
use crate::game::TRANSFORM_UNITS_PER_TILE;

use super::ClickEffect;

/// Said when the trigger is pulled on an empty gun.
pub const EMPTY: &str = "Empty (F reloads)";

/// A left click at `point` (tiles of the player's grid, as the camera gives
/// it; off the map is fine) with the gun `held`. A gun that is not ready
/// does nothing.
pub fn shoot(held: &StanceView, point: (f32, f32)) -> ClickEffect {
    if !held.ready {
        return ClickEffect::None;
    }
    if !held.loaded {
        return ClickEffect::Enqueue {
            commands: Vec::new(),
            message: Some(EMPTY),
        };
    }
    let units = |v: f32| (f64::from(v) * TRANSFORM_UNITS_PER_TILE as f64).floor() as i64;
    ClickEffect::Enqueue {
        commands: vec![PlayerCommand::Fire {
            x: units(point.0),
            y: units(point.1),
        }],
        message: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELD: StanceView = StanceView {
        gun: 1,
        wielded: false,
        ready: true,
        loaded: true,
        cutter: false,
        spread: 0,
    };

    #[test]
    fn a_click_fires_at_the_exact_point_even_off_the_map() {
        let fire = |x, y| ClickEffect::Enqueue {
            commands: vec![PlayerCommand::Fire { x, y }],
            message: None,
        };
        assert_eq!(shoot(&HELD, (3.25, 2.5)), fire(3 * 65536 + 16384, 163840));
        assert_eq!(shoot(&HELD, (-0.5, -2.0)), fire(-32768, -131072));
    }

    #[test]
    fn an_empty_gun_says_so_and_an_unready_one_does_nothing() {
        let empty = StanceView {
            loaded: false,
            ..HELD
        };
        let said = ClickEffect::Enqueue {
            commands: Vec::new(),
            message: Some(EMPTY),
        };
        assert_eq!(shoot(&empty, (1.0, 1.0)), said);
        let raising = StanceView {
            ready: false,
            ..HELD
        };
        assert_eq!(shoot(&raising, (1.0, 1.0)), ClickEffect::None);
    }
}
