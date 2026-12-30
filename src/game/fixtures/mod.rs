//! Rules of wall fixtures (wall lights): where one can hang, what building
//! one offers, what a change of tiles takes down, and switching one.
//!
//! The data lives in the tile map ([`crate::game::world::fixtures`]); the
//! stats in `assets/defs/fixtures.ron`. A fixture hangs at `(x, y, wall)`:
//! on the wall one step from `(x, y)` toward `wall`, over the walkable tile
//! `(x, y)`.
//!
//! - **Building.** The builder stands on the tile in front, faces the wall
//!   and places a `Mount` site on the wall ([`options`]); a fixture already
//!   there offers `Unmount` instead. The site remembers the side.
//! - **Staying up.** A fixture needs its wall (a kind it `mounts_on`) and a
//!   walkable tile in front. When a tile changes, [`prune_around`] takes
//!   down the fixtures that lost either, for their cost to be refunded.
//! - **Power and light.** A switched-on fixture draws its `power_draw` from
//!   a cable touching its wall or the tile in front, or lying on that tile
//!   (`crate::game::power`); powered, it lights the tile in front.
//! - **Switching.** Using a wall from the tile in front, or using the tile
//!   a fixture hangs over, switches it ([`use_target`], [`toggle`]).
//!
//! Pure simulation: no rendering.

use crate::game::building::{paid, Layer, MadeOf, Wares};
use crate::game::construction::SiteAction;
use crate::game::defs::Defs;
use crate::game::world::{
    wall_of, Fixture, FixtureAt, FixtureKind, Heading, MadeAt, Position, TileMap,
};

/// Whether a fixture of `kind` can hang at `at` on `map`: its wall is a
/// kind it `mounts_on`, flat on that side, and the tile in front is walkable.
pub fn can_hang(defs: &Defs, map: &TileMap, kind: FixtureKind, at: FixtureAt) -> bool {
    let Some(front) = map.tile(at.0, at.1) else {
        return false;
    };
    let Some((wall_at, wall)) = wall_of(at).and_then(|at| Some((at, map.tile(at.0, at.1)?))) else {
        return false;
    };
    if !map.is_flush(wall_at, at.2.opposite()) {
        return false;
    }
    defs.tile(front).walkable && defs.fixture(kind).mounts_on.contains(&wall)
}

/// Where a fixture on side `side` of the wall at `(wx, wy)` hangs: over
/// the tile one step toward `side`. `None` past the map's top or left.
pub fn on_side(wx: u16, wy: u16, side: Heading) -> Option<FixtureAt> {
    let x = u16::try_from(i32::from(wx) + i32::from(side.dx())).ok()?;
    let y = u16::try_from(i32::from(wy) + i32::from(side.dy())).ok()?;
    Some((x, y, side.opposite()))
}

/// The fixture site actions for side `side` of the wall at `(wx, wy)`,
/// the side its builder stands on: `Unmount` when a fixture hangs there,
/// else a `Mount` of every kind that can hang there, in kind order.
pub fn options(defs: &Defs, map: &TileMap, wx: u16, wy: u16, side: Heading) -> Vec<SiteAction> {
    let Some(at) = on_side(wx, wy, side) else {
        return Vec::new();
    };
    if map.fixture(at).is_some() {
        return vec![SiteAction::Unmount { side }];
    }
    let kinds = defs.fixtures.iter().map(|d| d.kind);
    kinds
        .filter(|&kind| can_hang(defs, map, kind, at))
        .map(|kind| SiteAction::Mount { kind, side })
        .collect()
}

/// Finish a fixture site on the wall at `(wx, wy)`: hang a new fixture,
/// switched on, or take one down. Returns what to refund (a taken-down
/// fixture's cost). A mount that no longer fits does nothing and refunds
/// its cost.
pub fn finish(
    defs: &Defs,
    map: &mut TileMap,
    wx: u16,
    wy: u16,
    action: SiteAction,
    made: &MadeOf,
) -> Wares {
    match action {
        SiteAction::Mount { kind, side } => match on_side(wx, wy, side) {
            Some(at) if map.fixture(at).is_none() && can_hang(defs, map, kind, at) => {
                let _ = map.set_fixture(at, Some(Fixture::new(kind)));
                let _ = map.set_made(layer(at), made.clone());
                Vec::new()
            }
            _ => made.wares(&defs.fixture(kind).cost),
        },
        SiteAction::Unmount { side } => {
            let Some(at) = on_side(wx, wy, side) else {
                return Vec::new();
            };
            match map.fixture(at) {
                Some(f) => {
                    let back = paid_for(defs, map, at, f);
                    let _ = map.set_fixture(at, None);
                    back
                }
                None => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

/// Take down every fixture that a change of tile `(x, y)` left without its
/// wall or its walkable tile in front: those hanging over `(x, y)` and
/// those hanging on it. Returns their costs, to refund.
pub fn prune_around(defs: &Defs, map: &mut TileMap, x: u16, y: u16) -> Wares {
    let mut touched: Vec<FixtureAt> = Heading::ALL.into_iter().map(|w| (x, y, w)).collect();
    touched.extend(
        Heading::ALL
            .into_iter()
            .filter_map(|side| on_side(x, y, side)),
    );
    let mut refund = Vec::new();
    for at in touched {
        let Some(f) = map.fixture(at) else { continue };
        if !can_hang(defs, map, f.kind, at) {
            refund.extend(paid_for(defs, map, at, f));
            let _ = map.set_fixture(at, None);
        }
    }
    refund
}

/// Where what the fixture at `at` is made of is kept.
fn layer((x, y, wall): FixtureAt) -> MadeAt {
    (x, y, Layer::On(wall))
}

/// What the fixture `f` at `at` was built from.
fn paid_for(defs: &Defs, map: &TileMap, at: FixtureAt, f: Fixture) -> Wares {
    let (x, y, layer) = layer(at);
    paid(map.made(x, y, layer), &defs.fixture(f.kind).cost)
}

/// What taking down the fixture at `at` gives back.
pub fn refund_at(defs: &Defs, map: &TileMap, at: FixtureAt) -> Wares {
    map.fixture(at)
        .map_or(Vec::new(), |f| paid_for(defs, map, at, f))
}

/// Whether using `fixture` switches it: a light, not a sign, nor a screen,
/// which is looked at.
pub fn is_switched(defs: &Defs, fixture: Fixture) -> bool {
    let def = defs.fixture(fixture.kind);
    def.is_powered() && !def.screen
}

/// The fixture someone at `user` switches by using tile `target`: on a
/// wall beside them, the one hanging over their own tile on that side;
/// otherwise the first (by wall side) hanging over `target`. Both must be
/// on the same grid and level.
pub fn use_target(
    defs: &Defs,
    map: &TileMap,
    user: Position,
    target: Position,
) -> Option<FixtureAt> {
    if (user.grid, user.z) != (target.grid, target.z) {
        return None;
    }
    let dx = i32::from(target.x) - i32::from(user.x);
    let dy = i32::from(target.y) - i32::from(user.y);
    let beside = i8::try_from(dx)
        .ok()
        .zip(i8::try_from(dy).ok())
        .and_then(|(dx, dy)| Heading::from_offset(dx, dy));
    if let Some(side) = beside {
        let at = (user.x, user.y, side);
        if map.fixture(at).is_some_and(|f| is_switched(defs, f)) {
            return Some(at);
        }
    }
    map.fixtures()
        .range((target.x, target.y, Heading::S)..=(target.x, target.y, Heading::W))
        .find(|(_, &f)| is_switched(defs, f))
        .map(|(&at, _)| at)
}

/// Switch the fixture at `at` on or off. Returns whether it is now on, or
/// `None` when nothing hangs there.
pub fn toggle(map: &mut TileMap, at: FixtureAt) -> Option<bool> {
    let mut f = map.fixture(at)?;
    f.on = !f.on;
    let _ = map.set_fixture(at, Some(f));
    Some(f.on)
}

#[cfg(test)]
mod tests;
