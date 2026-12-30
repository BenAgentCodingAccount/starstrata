//! An asteroid field: lumps of rock round the place ships arrive, made from
//! a seed. The same seed always makes the same field.
//!
//! An asteroid is a round body with lumps on its edge and bites out of it.
//! It is mainly of one ore, in a few large veins, and has at least a small
//! vein of every other. Numbers: `asteroids` in `sectors.ron`.

use crate::game::defs::{AsteroidsDef, Span, VeinDef};
use crate::game::grid::GridTransform;
use crate::game::mining::pieces_in;
use crate::game::rng::SimRng;
use crate::game::trig::rotate;
use crate::game::world::{
    corner_turn, Richness, ShapeForm, TileKind, TileMap, TileShape, Underlay, Vein, BESIDE,
};

/// The seed of the field every game has.
pub const BELT_SEED: u64 = 0x5EC7_0001;

/// How often a shape or a set of veins is thrown again until it is of the
/// size it should be.
const THROWS: usize = 40;

/// The asteroids of the field `seed` makes: their tiles and where each lies,
/// spread evenly round the sector's zero point. `richness` is the field's.
pub fn asteroid_belt(
    def: &AsteroidsDef,
    seed: u64,
    richness: u16,
) -> Vec<(TileMap, GridTransform)> {
    let mut rng = SimRng::new(seed);
    let apart = 65536 / u32::from(def.count);
    (0..u32::from(def.count))
        .map(|n| {
            let map = asteroid(def, &mut rng, richness);
            // Its own part of the ring, with room either side.
            let round = (n * apart + rng.range(0, apart / 4)) as u16;
            let (x, y) = rotate(i64::from(pick(&mut rng, def.ring)), 0, round);
            let half = i64::from(map.width() / 2);
            (map, GridTransform::at_tile(x - half, y - half, 0))
        })
        .collect()
}

/// How many pieces of ore `map` holds in all.
pub fn pieces(def: &AsteroidsDef, map: &TileMap) -> u32 {
    let tiles = (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y)));
    let rock = [TileKind::AsteroidRock, TileKind::OreVein];
    tiles
        .filter(|&(x, y)| map.tile(x, y).is_some_and(|k| rock.contains(&k)))
        .map(|at| u32::from(pieces_in(def, map, at, map.vein(at.0, at.1))))
        .sum()
}

fn pick(rng: &mut SimRng, (least, most): Span) -> i32 {
    rng.range(least.into(), most.into()) as i32
}

fn asteroid(def: &AsteroidsDef, rng: &mut SimRng, richness: u16) -> TileMap {
    let bare = thrown(rng, |rng| shape(def, rng), |rock| def.fits(rock.len()));
    let whole = |map: &TileMap| {
        let holds = pieces(def, map);
        holds >= def.pieces.0.into() && holds <= def.most(richness)
    };
    thrown(rng, |rng| fill(def, rng, &bare, richness), whole)
}

/// The first of what `make` makes that is `right`, or the last.
fn thrown<T>(rng: &mut SimRng, make: impl Fn(&mut SimRng) -> T, right: impl Fn(&T) -> bool) -> T {
    let mut made = make(rng);
    for _ in 1..THROWS {
        if right(&made) {
            break;
        }
        made = make(rng);
    }
    made
}

impl AsteroidsDef {
    /// Whether an asteroid may be of `tiles` tiles.
    fn fits(&self, tiles: usize) -> bool {
        (usize::from(self.tiles.0)..=usize::from(self.tiles.1)).contains(&tiles)
    }
}

/// The tiles of rock, by `(y, x)`, and how wide their map is.
struct Shape {
    size: u16,
    rock: Vec<bool>,
}

impl Shape {
    fn idx(&self, (x, y): (i32, i32)) -> Option<usize> {
        let on = |v: i32| (0..i32::from(self.size)).contains(&v);
        (on(x) && on(y)).then(|| y as usize * usize::from(self.size) + x as usize)
    }

    fn len(&self) -> usize {
        self.rock.iter().filter(|&&r| r).count()
    }

    /// Set the disc of `radius` round `(cx, cy)` to `rock`.
    fn disc(&mut self, (cx, cy): (i32, i32), radius: i32, rock: bool) {
        for y in cy - radius..=cy + radius {
            for x in cx - radius..=cx + radius {
                let (dx, dy) = (x - cx, y - cy);
                // A little over the radius, so that none has a lone tip.
                if dx * dx + dy * dy <= radius * radius + radius / 2 {
                    if let Some(i) = self.idx((x, y)) {
                        self.rock[i] = rock;
                    }
                }
            }
        }
    }

    /// Keep only what hangs together with the tile at `from`.
    fn keep_one_piece(&mut self, from: (i32, i32)) {
        let mut kept = vec![false; self.rock.len()];
        let mut open = vec![from];
        while let Some((x, y)) = open.pop() {
            match self.idx((x, y)) {
                Some(i) if self.rock[i] && !kept[i] => kept[i] = true,
                _ => continue,
            }
            open.extend(SIDES.map(|(dx, dy)| (x + dx, y + dy)));
        }
        self.rock = kept;
    }
}

const SIDES: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// The bare rock of an asteroid: a body, lumps on its edge, bites out of it.
fn shape(def: &AsteroidsDef, rng: &mut SimRng) -> Shape {
    let body = pick(rng, def.body);
    let mid = i32::from(def.body.1 + def.lump.1);
    let size = (2 * mid + 1) as u16;
    let mut shape = Shape {
        size,
        rock: vec![false; usize::from(size) * usize::from(size)],
    };
    shape.disc((mid, mid), body, true);
    let mut round = |shape: &mut Shape, count: u16, of: Span, out: i32, rock: bool| {
        for _ in 0..count {
            let angle = rng.range(0, 65535) as u16;
            let (x, y) = rotate(i64::from(body + out), 0, angle);
            let radius = pick(rng, of);
            shape.disc((mid + x as i32, mid + y as i32), radius, rock);
        }
    };
    round(&mut shape, def.lumps, def.lump, 0, true);
    round(&mut shape, def.bites, def.bite, 2, false);
    shape.keep_one_piece((mid, mid));
    shape
}

/// `shape` as tiles, with its veins.
fn fill(def: &AsteroidsDef, rng: &mut SimRng, shape: &Shape, richness: u16) -> TileMap {
    let mut map = TileMap::filled(shape.size, shape.size, TileKind::Space);
    map.set_underlay(Underlay::Space);
    let mut plain = Vec::new();
    for y in 0..shape.size {
        for x in 0..shape.size {
            let _ = map.set_subfloor(x, y, false);
            if shape.rock[usize::from(y) * usize::from(shape.size) + usize::from(x)] {
                let _ = map.set_tile(x, y, TileKind::AsteroidRock);
                plain.push((x, y));
            }
        }
    }
    let main = main_ore(def, rng, richness);
    map.set_main_ore(Some(main.ore));
    let each = pick(rng, def.main) / i32::from(def.main_veins);
    for _ in 0..def.main_veins {
        vein(def, &mut map, rng, &mut plain, (main.ore, each, richness));
    }
    for other in def.veins.iter().filter(|v| v.ore != main.ore) {
        let tiles = pick(rng, other.tiles);
        vein(def, &mut map, rng, &mut plain, (other.ore, tiles, richness));
    }
    slant_edges(&mut map, &plain);
    map
}

/// Slant the corners of the asteroid's edge, where they are `plain` rock:
/// ore keeps its whole tile.
fn slant_edges(map: &mut TileMap, plain: &[(u16, u16)]) {
    for &(x, y) in plain {
        let rock = BESIDE.map(|(dx, dy)| {
            let beside = x.checked_add_signed(dx).zip(y.checked_add_signed(dy));
            beside.is_some_and(|(x, y)| map.tile(x, y).is_some_and(|k| k != TileKind::Space))
        });
        if let Some(turn) = corner_turn(rock) {
            let _ = map.set_shape(x, y, Some(TileShape::new(ShapeForm::Slant, turn, false)));
        }
    }
}

/// What an asteroid is mainly of. The rare ones are likelier in a rich field.
fn main_ore<'a>(def: &'a AsteroidsDef, rng: &mut SimRng, richness: u16) -> &'a VeinDef {
    let weight = |v: &VeinDef| u32::from(v.main_weight) + u32::from(v.far_weight * richness);
    let mut left = rng.range(1, def.veins.iter().map(weight).sum());
    let found = def.veins.iter().find(|v| {
        let here = left <= weight(v);
        left = left.saturating_sub(weight(v));
        here
    });
    found.unwrap_or(&def.veins[0])
}

/// Turn `tiles` of the `plain` rock left into one vein of `ore`, all as rich:
/// it mostly goes on from its newest tile, now and then from an older one,
/// and where there is no more room starts again elsewhere.
fn vein(
    def: &AsteroidsDef,
    map: &mut TileMap,
    rng: &mut SimRng,
    plain: &mut Vec<(u16, u16)>,
    (ore, tiles, richness): (u16, i32, u16),
) {
    let more = u32::from(def.richer_percent * richness);
    let rich = match rng.range(1, 100) {
        r if r <= u32::from(def.rich_percent) + more => Richness::Rich,
        r if r > 100 - u32::from(def.poor_percent).saturating_sub(more) => Richness::Poor,
        _ => Richness::Normal,
    };
    let mut edge: Vec<(u16, u16)> = Vec::new();
    for _ in 0..tiles {
        edge.retain(|at| {
            plain
                .binary_search_by_key(&(at.1, at.0), |p| (p.1, p.0))
                .is_ok()
        });
        let last = edge.len().saturating_sub(1) as u32;
        let from = match rng.range(0, 2) {
            0 => 0,
            _ => last.saturating_sub(2),
        };
        let at = match edge.is_empty() {
            false => edge[rng.range(from, last) as usize],
            true if plain.is_empty() => return,
            true => plain[rng.range(0, plain.len() as u32 - 1) as usize],
        };
        plain.retain(|&p| p != at);
        let _ = map.set_vein(at.0, at.1, Vein { ore, rich });
        let (x, y) = (i32::from(at.0), i32::from(at.1));
        let beside = SIDES.map(|(dx, dy)| (x + dx, y + dy));
        let on = |(x, y)| Some((u16::try_from(x).ok()?, u16::try_from(y).ok()?));
        edge.extend(beside.into_iter().filter_map(on));
    }
}
