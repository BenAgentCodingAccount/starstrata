//! Which tiles of a grid nothing holds up any more: the pieces it is in,
//! and which of them stay.

use crate::game::construction::is_built;
use crate::game::defs::{Defs, RoomPart};
use crate::game::grid::Grid;
use crate::game::heading::Heading;
use crate::game::world::{Position, TileKind, Underlay};

/// What a tile's kind means for holding things up.
#[derive(Clone, Copy)]
struct Holds {
    /// Not a hole or space.
    solid: bool,
    /// Stands from its floor to the level above, joining the two.
    up: bool,
    /// Never falls (ground, rock), nor does what is joined to it.
    fixed: bool,
}

fn holds(defs: &Defs, kind: TileKind) -> Holds {
    let solid = !matches!(kind, TileKind::Space | TileKind::Open);
    Holds {
        solid,
        up: defs.tile(kind).room == RoomPart::Bound
            || matches!(kind, TileKind::Ladder | TileKind::CableRiser),
        fixed: solid && !is_built(defs, kind),
    }
}

/// Whether what is built on `at` would be joined to something: there is a
/// tile there already, or one beside, below or above it. Built with nothing
/// round it, it is a piece of its own, and breaks up at once.
pub fn is_joined(grid: &Grid, defs: &Defs, at: Position) -> bool {
    let look = |(x, y): (u16, u16), z: i16| {
        let kind = grid.level(z).and_then(|l| l.tile_map.tile(x, y));
        kind.map(|kind| holds(defs, kind))
    };
    let solid = |place, z| look(place, z).is_some_and(|h: Holds| h.solid);
    let mut beside = Heading::ALL
        .into_iter()
        .filter_map(|way| way.step(at.x, at.y));
    solid(at.xy(), at.z)
        || beside.any(|place| solid(place, at.z))
        || look(at.xy(), at.z - 1).is_some_and(|h| h.up)
        || solid(at.xy(), at.z + 1)
}

/// One piece: tiles joined to each other and to nothing else.
#[derive(Default)]
struct Piece {
    tiles: Vec<usize>,
    fixed: bool,
}

/// The tiles of `grid` in the pieces at `near` that fall, lowest level
/// first, then by row: every such piece but the largest ([`holding`]) and
/// those with a tile that never falls. Pieces away from `near` are left alone, whatever they are.
pub fn hanging(grid: &Grid, defs: &Defs, near: &[Position]) -> Vec<Position> {
    let (width, height) = grid.levels.size();
    let (width, height) = (usize::from(width), usize::from(height));
    let (area, lowest) = (width * height, grid.levels.lowest());
    // Every tile of every level, lowest first. A grid has few kinds, so
    // each is looked up once.
    let mut known: Vec<(TileKind, Holds)> = Vec::new();
    let mut tiles: Vec<Holds> = Vec::new();
    for (_, level) in grid.levels.iter() {
        let ground = level.tile_map.underlay() == Underlay::Ground;
        for i in 0..area {
            let (x, y) = ((i % width) as u16, (i / width) as u16);
            let kind = level.tile_map.tile(x, y).unwrap_or(TileKind::Space);
            let found = known.iter().find(|(k, _)| *k == kind).map(|(_, h)| *h);
            let mut tile = found.unwrap_or_else(|| {
                let new = holds(defs, kind);
                known.push((kind, new));
                new
            });
            tile.fixed |= ground && tile.solid;
            tiles.push(tile);
        }
    }

    let mut seen = vec![false; tiles.len()];
    let mut pieces: Vec<Piece> = Vec::new();
    for start in 0..tiles.len() {
        if seen[start] || !tiles[start].solid {
            continue;
        }
        seen[start] = true;
        let mut piece = Piece {
            tiles: vec![start],
            fixed: false,
        };
        let mut next = 0;
        while let Some(&i) = piece.tiles.get(next) {
            next += 1;
            piece.fixed |= tiles[i].fixed;
            let (x, y) = (i % width, i % area / width);
            let joined = [
                (x > 0).then(|| i - 1),
                (x + 1 < width).then(|| i + 1),
                (y > 0).then(|| i - width),
                (y + 1 < height).then(|| i + width),
                (i >= area && tiles[i - area].up).then(|| i - area),
                (tiles[i].up && i + area < tiles.len()).then(|| i + area),
            ];
            for to in joined.into_iter().flatten() {
                if tiles[to].solid && !std::mem::replace(&mut seen[to], true) {
                    piece.tiles.push(to);
                }
            }
        }
        pieces.push(piece);
    }

    let stays = holding(&pieces, area);
    let mut asked = vec![false; tiles.len()];
    for p in near.iter().filter(|p| grid.levels.contains(p.z)) {
        if usize::from(p.x) < width && usize::from(p.y) < height {
            let level = (i32::from(p.z) - i32::from(lowest)) as usize;
            asked[level * area + usize::from(p.y) * width + usize::from(p.x)] = true;
        }
    }
    let mut falls: Vec<usize> = pieces
        .into_iter()
        .enumerate()
        .filter(|(i, piece)| !stays[*i] && !piece.fixed)
        .filter(|(_, piece)| piece.tiles.iter().any(|&t| asked[t]))
        .flat_map(|(_, piece)| piece.tiles)
        .collect();
    falls.sort_unstable();
    falls
        .into_iter()
        .map(|i| {
            let (x, y) = ((i % width) as u16, (i % area / width) as u16);
            Position::new(grid.id, x, y, lowest + (i / area) as i16)
        })
        .collect()
}

/// Which of `pieces` hold by their size: the largest of the grid, and the
/// one with the most tiles on each level, so a deck with no wall under it
/// loses what is cut off it and never falls whole (a lone tile does). Of
/// equals, the first by level and row. `area` is the tiles in a level.
fn holding(pieces: &[Piece], area: usize) -> Vec<bool> {
    let mut stays = vec![false; pieces.len()];
    let mut whole = (0, None);
    let mut on_level: Vec<(usize, Option<usize>)> = Vec::new();
    for (i, piece) in pieces.iter().enumerate() {
        if piece.tiles.len() > whole.0 {
            whole = (piece.tiles.len(), Some(i));
        }
        if piece.tiles.len() == 1 {
            continue;
        }
        let mut here: Vec<usize> = Vec::new();
        for tile in &piece.tiles {
            let level = tile / area;
            here.resize(here.len().max(level + 1), 0);
            here[level] += 1;
        }
        on_level.resize(on_level.len().max(here.len()), (0, None));
        for (most, count) in on_level.iter_mut().zip(here) {
            if count > most.0 {
                *most = (count, Some(i));
            }
        }
    }
    for (_, piece) in on_level.into_iter().chain([whole]) {
        if let Some(i) = piece {
            stays[i] = true;
        }
    }
    stays
}
