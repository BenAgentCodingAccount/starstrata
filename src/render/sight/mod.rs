//! What the possessed person can see: the window hides the rest
//! ([`SightField`]). Drawing only: nothing here is simulated or saved, and
//! the free camera sees everything.
//!
//! Sight is worked out at most once a frame ([`SightCache`]), in the tiles of the grid in view and
//! over every grid there, so it crosses docks and goes out of windows onto
//! other ships ([`look_around`]). Walls, closed doors and sealed airlocks
//! stop it ([`cast`]), as they stop light; a whole window's glass lets it on
//! less far, the more opaque the glass. The darker a tile is, the nearer
//! one must be to make it out. Open space itself needs no light: the stars
//! are behind it.

mod cast;
mod kept;
#[cfg(test)]
mod tests;

use crate::game::trig::QUARTER_TURN;
use crate::game::world::{TileKind, TileMap};
use crate::game::{GameEngine, TRANSFORM_UNITS_PER_TILE as TILE};
use crate::render::snapshot::RenderSnapshot;
use cast::{cast, Outline, UNIT};
pub use kept::SightCache;

/// How far one can see, in tiles: just past the edge of the window at the
/// least zoom there is while possessing someone.
pub const SIGHT_TILES: i32 = 42;
/// How far an unlit tile is made out, in tiles.
const DARK_TILES: i32 = 3;
/// How much further for each light level on it.
const TILES_PER_LEVEL: i32 = 3;
/// Over how many tiles sight fades out at its limit.
const FADE_TILES: i32 = 2;

/// Which tiles of the view grid's frame are in sight: a square round the
/// viewer. Everything outside it is hidden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SightField {
    /// The square's first column and row.
    pub origin: (i32, i32),
    /// Its side, in tiles.
    pub side: i32,
    /// How hidden each tile is, row-major: 0 in plain sight, 255 hidden.
    pub hidden: Vec<u8>,
}

impl SightField {
    /// How hidden tile `(x, y)` is: 0 in plain sight, 255 hidden.
    pub fn hidden_at(&self, x: i32, y: i32) -> u8 {
        let (dx, dy) = (x - self.origin.0, y - self.origin.1);
        let inside = (0..self.side).contains(&dx) && (0..self.side).contains(&dy);
        if !inside {
            return 255;
        }
        self.hidden[(dy * self.side + dx) as usize]
    }

    /// Whether anything can be made out on tile `(x, y)`.
    pub fn sees(&self, x: i32, y: i32) -> bool {
        self.hidden_at(x, y) < 255
    }
}

/// What the possessed person sees of the frame `snapshot` of `engine`.
/// `None` when everything is shown: nobody is possessed, they are at a helm
/// (they fly by its instruments, not by what is out of the window), or the
/// lighting is off (the debug view).
pub fn look_around(engine: &GameEngine, snapshot: &RenderSnapshot) -> Option<SightField> {
    let at = engine.player_tile_in_view()?;
    if engine.piloting().is_some() || !snapshot.lighting_enabled {
        return None;
    }
    let origin = (at.0 - SIGHT_TILES, at.1 - SIGHT_TILES);
    let side = 2 * SIGHT_TILES + 1;
    if engine
        .player_adrift()
        .is_some_and(|body| body.sector != engine.view_grid().sector)
    {
        // Alone in their sector: the grid in view is not there to be seen.
        return Some(SightField {
            origin,
            side,
            hidden: vec![255; (side * side) as usize],
        });
    }
    let decks = decks(engine, snapshot);
    let cells: Vec<Cell> = (0..side * side)
        .map(|i| cell_at(engine, &decks, origin.0 + i % side, origin.1 + i / side))
        .collect();
    let index = |dx: i32, dy: i32| ((dy + SIGHT_TILES) * side + dx + SIGHT_TILES) as usize;
    let reach = cast(
        SIGHT_TILES,
        |dx, dy| cells[index(dx, dy)].opacity,
        |dx, dy| cells[index(dx, dy)].outline,
    );
    let eyes = engine.eyes();
    let hidden = cells
        .iter()
        .zip(&reach)
        .zip(0..)
        .map(|((cell, &reach), i)| {
            let (dx, dy) = (i % side - SIGHT_TILES, i / side - SIGHT_TILES);
            how_hidden(cell, reach, dx * dx + dy * dy, eyes)
        })
        .collect();
    Some(SightField {
        origin,
        side,
        hidden,
    })
}

/// How hidden `cell` is, `distance_sq` square tiles away with sight
/// carrying `reach` towards it, to `eyes` this good (in all, and in the
/// dark, in 1/1000).
fn how_hidden(cell: &Cell, reach: i32, distance_sq: i32, (sight, night): (u16, u16)) -> u8 {
    if reach == 0 {
        return 255;
    }
    let Some(light) = cell.light else {
        return 0; // open space
    };
    let dark = DARK_TILES * UNIT * i32::from(night) / 1000;
    let lit = dark + TILES_PER_LEVEL * i32::from(light) * UNIT;
    // Worse eyes than a human's see less far; better ones see to the edge
    // of the window all the same.
    let far = SIGHT_TILES * UNIT * i32::from(sight.min(1000)) / 1000;
    let limit = reach.min(lit).min(far.max(UNIT));
    let distance = (distance_sq * UNIT * UNIT).isqrt();
    let fade = FADE_TILES * UNIT;
    ((distance - limit + fade) * 255 / fade).clamp(0, 255) as u8
}

/// A tile of the view frame, whichever grid is there.
struct Cell {
    /// How hard it is to see through ([`cast`]).
    opacity: u8,
    /// What is solid of it, when something fills only part of it.
    outline: Option<Outline>,
    /// Its light level; `None` for open space, which needs none.
    light: Option<u8>,
}

/// One grid's level at the viewer's height.
struct Deck<'a> {
    shown: &'a RenderSnapshot,
    map: &'a TileMap,
    /// Where it sits in the view frame; `None` for the view grid itself.
    pose: Option<crate::game::GridTransform>,
}

/// The decks in view, the viewer's own first. A grid with nothing at their
/// height hides nothing.
fn decks<'a>(engine: &'a GameEngine, snapshot: &'a RenderSnapshot) -> Vec<Deck<'a>> {
    let view = engine.view_grid();
    let height = view.transform.level + engine.view_z();
    let own = Deck {
        shown: snapshot,
        map: &engine.view_level().tile_map,
        pose: None,
    };
    let others = snapshot.grids.others.iter().filter_map(|layer| {
        let grid = engine.grids().get(layer.id)?;
        Some(Deck {
            shown: &layer.snapshot,
            map: &grid.level(height - grid.transform.level)?.tile_map,
            pose: Some(layer.pose),
        })
    });
    std::iter::once(own).chain(others).collect()
}

/// What is at tile `(x, y)` of the view frame: the first deck with more than
/// empty space there, by the middle of the tile.
fn cell_at(engine: &GameEngine, decks: &[Deck], x: i32, y: i32) -> Cell {
    let middle = |v: i32| i64::from(v) * TILE + TILE / 2;
    for deck in decks {
        let (tx, ty) = match &deck.pose {
            None => (i64::from(x), i64::from(y)),
            Some(pose) => {
                let (gx, gy) = pose.from_parent(middle(x), middle(y));
                (gx.div_euclid(TILE), gy.div_euclid(TILE))
            }
        };
        let (Ok(tx), Ok(ty)) = (u16::try_from(tx), u16::try_from(ty)) else {
            continue;
        };
        let Some(kind) = deck.map.tile(tx, ty) else {
            continue;
        };
        if matches!(kind, TileKind::Space | TileKind::Open) {
            continue;
        }
        let idx = usize::from(ty) * deck.shown.width as usize + usize::from(tx);
        let turns = deck.pose.map_or(0, |pose| {
            (pose.angle.wrapping_add(QUARTER_TURN / 2) / QUARTER_TURN) as u8
        });
        let shape = deck.map.shape(tx, ty).map(|shape| shape.turned(turns));
        return Cell {
            outline: shape.map(|shape| &shape.facts().outline[..]),
            opacity: opacity(engine, deck.map, kind, (tx, ty)),
            light: Some(deck.shown.light.get(idx).copied().unwrap_or(0)),
        };
    }
    Cell {
        opacity: 0,
        outline: None,
        light: None,
    }
}

/// How hard tile `(x, y)` of `map` is to see through: the simulation's
/// rule ([`crate::game::sight::tile_opacity`]), which the combat AI's sight
/// reads too.
fn opacity(engine: &GameEngine, map: &TileMap, _kind: TileKind, (x, y): (u16, u16)) -> u8 {
    crate::game::sight::tile_opacity(engine.defs(), map, x, y)
}
