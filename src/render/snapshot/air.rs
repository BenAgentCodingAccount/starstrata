//! How the air looks, worked out from the level's pressures: where it
//! moves (for drawn wisps) and where it is thin (for haze). Drawing only.
//!
//! Air moves as the simulation moves it (`crate::game::atmosphere::step`):
//! between side neighbours that both hold air, from the higher pressure to
//! the lower, and out of any tile beside Space. Each tile's flow is the sum
//! of those pushes, as a vector.

use crate::game::atmosphere::is_open_to_space;
use crate::game::world::{blocks_movement, TileKind, TileMap, TileState};

/// The push drawn as the strongest flow, in pascals. Weaker pushes are
/// drawn on a square-root scale, so the gentle drift far from a breach
/// (a few hundred pascals) still shows.
pub const FULL_FLOW_PA: i64 = 10_000;
/// Air at or above this pressure is not thin, in pascals.
pub const THIN_BELOW_PA: u32 = 80_000;
/// Air at or below this pressure is as thin as it is drawn.
pub const VACUUM_PA: u32 = 10_000;
/// The comfortable band, in hundredths of a kelvin (10 to 35 Celsius):
/// air inside it looks neither hot nor cold.
pub const COMFORT_LOW_CK: u32 = 28_315;
/// The top of the comfortable band.
pub const COMFORT_HIGH_CK: u32 = 30_815;
/// Air this hot or hotter shimmers fully (100 Celsius).
pub const HOT_FULL_CK: u32 = 37_315;
/// Air this cold or colder frosts fully (-40 Celsius).
pub const COLD_FULL_CK: u32 = 23_315;

/// How the air looks on a level, row-major; each list is empty when it is
/// zero everywhere.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AirLook {
    /// Each tile's flow (`x`, `y`, at most 127 each way at
    /// [`FULL_FLOW_PA`]).
    pub flow: Vec<[i8; 2]>,
    /// How thin each tile's air is: 0 normal to 255 at [`VACUUM_PA`] or
    /// less; 0 where a tile holds no air.
    pub thin: Vec<u8>,
    /// How hot (up to 127 at [`HOT_FULL_CK`]) or cold (down to -127 at
    /// [`COLD_FULL_CK`]) each tile's air is past the comfortable band; 0
    /// within it, or where a tile holds no air.
    pub heat: Vec<i8>,
}

/// The air of a level from `pressure_pa` and `temperature_ck` (row-major,
/// 0 where no air). Air that is `settled` (the simulation moves none) has
/// no flow, and is not looked at for it: the common case costs one pass
/// over `airy`, the tiles that hold air ([`airy`]).
pub fn air_look(
    tile_map: &TileMap,
    airy: &[u32],
    pressure_pa: &[u32],
    temperature_ck: &[u32],
    settled: bool,
) -> AirLook {
    let flow = if settled {
        Vec::new()
    } else {
        air_flow(tile_map, pressure_pa)
    };
    let (thin, heat) = air_feel(airy, pressure_pa, temperature_ck);
    AirLook { flow, thin, heat }
}

/// Every tile of `map` that holds air, row-major. Not a shaped one whose open
/// part lies in space: nobody looks for air there.
pub fn airy(map: &TileMap) -> Vec<u32> {
    let (kinds, states) = map.cells();
    let tiles = (0..).zip(kinds.iter().zip(states));
    let mut airy: Vec<u32> = tiles
        .filter(|&(_, (&kind, &state))| holds(kind, state))
        .map(|(idx, _)| idx)
        .collect();
    let shaped = map.shapes().keys();
    let shaped = shaped.filter(|&&(x, y)| map.is_blocked(x, y) && !is_open_to_space(map, x, y));
    airy.extend(shaped.map(|&(x, y)| u32::from(y) * map.width_u32() + u32::from(x)));
    airy.sort_unstable();
    airy
}

/// Whether a tile of `kind` in `state` holds air: as
/// [`crate::game::atmosphere::holds_air`], for a tile in bounds.
pub(super) fn holds(kind: TileKind, state: Option<TileState>) -> bool {
    kind != TileKind::Space && !blocks_movement(kind, state)
}

/// How thin and how hot or cold the air is on each of the `airy` tiles
/// ([`AirLook`]); each empty when it is normal everywhere.
fn air_feel(airy: &[u32], pressure_pa: &[u32], temperature_ck: &[u32]) -> (Vec<u8>, Vec<i8>) {
    let (mut thin, mut heat) = (Vec::new(), Vec::new());
    for idx in airy.iter().map(|&idx| idx as usize) {
        let (pa, ck) = (pressure_pa[idx], temperature_ck[idx]);
        let comfortable = (COMFORT_LOW_CK..=COMFORT_HIGH_CK).contains(&ck);
        if pa >= THIN_BELOW_PA && comfortable {
            continue;
        }
        if pa < THIN_BELOW_PA {
            if thin.is_empty() {
                thin = vec![0u8; pressure_pa.len()];
            }
            thin[idx] = thinness(pa);
        }
        if !comfortable {
            if heat.is_empty() {
                heat = vec![0i8; pressure_pa.len()];
            }
            heat[idx] = heat_level(ck);
        }
    }
    (thin, heat)
}

/// Each tile's flow ([`air_look`]); empty when the air is still.
fn air_flow(tile_map: &TileMap, pressure_pa: &[u32]) -> Vec<[i8; 2]> {
    let (w, h) = (tile_map.width(), tile_map.height());
    let width = usize::from(w);
    // Each tile once: holds air, is open space, or neither.
    let (kinds, states) = tile_map.cells();
    let cell: Vec<Cell> = kinds
        .iter()
        .zip(states)
        .map(|(&kind, &state)| {
            if holds(kind, state) {
                Cell::Air
            } else if kind == TileKind::Space {
                Cell::Space
            } else {
                Cell::Shut
            }
        })
        .collect();
    let mut cell = cell;
    for &(x, y) in tile_map.shapes().keys() {
        cell[usize::from(y) * width + usize::from(x)] = Cell::Air;
    }
    let mut flow = vec![[0i8; 2]; pressure_pa.len()];
    let mut any_flow = false;
    for y in 0..h {
        for x in 0..w {
            let idx = usize::from(y) * width + usize::from(x);
            if cell[idx] != Cell::Air {
                continue;
            }
            let p = i64::from(pressure_pa[idx]);
            let mut push = (0i64, 0i64);
            for (side, dx, dy) in [(1, 1i32, 0i32), (3, -1, 0), (2, 0, 1), (0, 0, -1)] {
                let (nx, ny) = (i32::from(x) + dx, i32::from(y) + dy);
                if nx < 0 || ny < 0 || nx >= i32::from(w) || ny >= i32::from(h) {
                    continue;
                }
                if tile_map.gap(x, y, side) == 0 {
                    continue;
                }
                let n = ny as usize * width + nx as usize;
                let toward = match cell[n] {
                    Cell::Air => (p - i64::from(pressure_pa[n])) / 2,
                    Cell::Space => p / 2,
                    Cell::Shut => continue,
                };
                push.0 += toward * i64::from(dx);
                push.1 += toward * i64::from(dy);
            }
            flow[idx] = [flow_level(push.0), flow_level(push.1)];
            any_flow |= flow[idx] != [0, 0];
        }
    }
    if any_flow {
        flow
    } else {
        Vec::new()
    }
}

/// What a tile is to moving air.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cell {
    Air,
    Space,
    Shut,
}

/// A push of `pa` pascals as a flow level, -127 to 127: the square root
/// of its share of [`FULL_FLOW_PA`].
fn flow_level(pa: i64) -> i8 {
    let share = (pa.unsigned_abs() as f64 / FULL_FLOW_PA as f64).min(1.0);
    let level = (share.sqrt() * 127.0) as i8;
    if pa < 0 {
        -level
    } else {
        level
    }
}

/// How hot (positive) or cold (negative) air at `ck` is drawn: 0 inside
/// the comfortable band, 127 at [`HOT_FULL_CK`], -127 at [`COLD_FULL_CK`].
fn heat_level(ck: u32) -> i8 {
    if ck > COMFORT_HIGH_CK {
        let over = (ck.min(HOT_FULL_CK) - COMFORT_HIGH_CK) * 127 / (HOT_FULL_CK - COMFORT_HIGH_CK);
        over.max(1) as i8
    } else if ck < COMFORT_LOW_CK {
        let under = (COMFORT_LOW_CK - ck.max(COLD_FULL_CK)) * 127 / (COMFORT_LOW_CK - COLD_FULL_CK);
        -(under.max(1) as i8)
    } else {
        0
    }
}

/// How thin air at `pa` pascals is drawn: 0 at [`THIN_BELOW_PA`] and up,
/// 255 at [`VACUUM_PA`] and down.
fn thinness(pa: u32) -> u8 {
    if pa >= THIN_BELOW_PA {
        return 0;
    }
    let below = THIN_BELOW_PA - pa.max(VACUUM_PA);
    (below * 255 / (THIN_BELOW_PA - VACUUM_PA)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Room temperature (20 Celsius) on every tile.
    fn warm(p: &[u32]) -> Vec<u32> {
        vec![29_315; p.len()]
    }

    /// A map from rows of `.` (floor), `#` (wall) and ` ` (space).
    fn map(rows: &[&str]) -> TileMap {
        let mut m = TileMap::new(rows[0].len() as u16, rows.len() as u16);
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                let kind = match c {
                    '#' => TileKind::Wall,
                    ' ' => TileKind::Space,
                    _ => TileKind::Floor,
                };
                m.set_tile(x as u16, y as u16, kind).unwrap();
            }
        }
        m
    }

    #[test]
    fn still_air_at_normal_pressure_looks_like_nothing() {
        let m = map(&["#...#"]);
        let p = [0, 101_325, 101_325, 101_325, 0];
        let AirLook { flow, thin, .. } = air_look(&m, &airy(&m), &p, &warm(&p), false);
        assert!(flow.is_empty() && thin.is_empty());
    }

    #[test]
    fn air_flows_from_high_to_low_and_out_to_space() {
        let m = map(&["#.. "]);
        let p = [0, 60_000, 40_000, 0];
        let flow = air_look(&m, &airy(&m), &p, &warm(&p), false).flow;
        // The high tile pushes right, toward the lower one; a wall to its
        // left pushes nothing.
        assert!(flow[1][0] > 0 && flow[1][1] == 0);
        // The low tile leaks right into space and is pushed from the left:
        // its net push is still to the right.
        assert!(flow[2][0] > 0);
        assert_eq!(flow[3], [0, 0], "space holds no air");
    }

    #[test]
    fn settled_air_has_no_flow_but_can_be_thin() {
        let m = map(&["#.. "]);
        let p = [0, 60_000, 40_000, 0];
        let AirLook { flow, thin, .. } = air_look(&m, &airy(&m), &p, &warm(&p), true);
        assert!(flow.is_empty());
        assert!(thin[1] > 0 && thin[2] > thin[1]);
    }

    #[test]
    fn hot_and_cold_air_show_past_the_comfortable_band() {
        assert_eq!(heat_level(29_315), 0);
        assert_eq!(heat_level(HOT_FULL_CK + 5_000), 127);
        assert_eq!(heat_level(COLD_FULL_CK - 5_000), -127);
        assert!(heat_level(COMFORT_HIGH_CK + 1) > 0, "just past still shows");
        assert!(heat_level(COMFORT_LOW_CK - 1) < 0);
        // A wall's air is never cold, though it holds none (0 K).
        let m = map(&["#.."]);
        let p = [0, 101_325, 101_325];
        let look = air_look(&m, &airy(&m), &p, &[0, 29_315, HOT_FULL_CK], false);
        assert_eq!(look.heat, [0, 0, 127]);
        assert!(air_look(&m, &airy(&m), &p, &[0, 29_315, 29_315], false)
            .heat
            .is_empty());
    }

    #[test]
    fn gentle_flow_still_shows_and_strong_flow_tops_out() {
        assert_eq!(flow_level(0), 0);
        assert_eq!(flow_level(FULL_FLOW_PA), 127);
        assert_eq!(flow_level(-FULL_FLOW_PA * 4), -127);
        assert_eq!(flow_level(FULL_FLOW_PA / 4), 63, "half way at a quarter");
        assert!(flow_level(300) >= 20, "a gentle drift shows");
    }

    #[test]
    fn thin_air_fades_from_normal_to_vacuum() {
        assert_eq!(thinness(101_325), 0);
        assert_eq!(thinness(THIN_BELOW_PA), 0);
        assert_eq!(thinness(VACUUM_PA), 255);
        assert_eq!(thinness(0), 255);
        let mid = thinness((THIN_BELOW_PA + VACUUM_PA) / 2);
        assert!((120..=135).contains(&mid), "{mid}");
        // A wall holds no air: never thin.
        let m = map(&["#."]);
        let thin = air_look(&m, &airy(&m), &[0, 0], &[0, 0], false).thin;
        assert_eq!(thin, [0, 255]);
    }
}
