//! An asteroid field: lumps of rock round the place ships arrive, made from
//! a seed. The same seed always makes the same field.

use crate::game::grid::GridTransform;
use crate::game::rng::SimRng;
use crate::game::trig::rotate;
use crate::game::world::{TileKind, TileMap, Underlay};

/// The seed of the field every game has.
pub const BELT_SEED: u64 = 0x5EC7_0001;

/// How many asteroids there are.
pub const ASTEROIDS: u16 = 5;

/// How far their middles lie from the sector's zero point, in tiles: past
/// the ship arriving there, and near enough to fly to.
const RING: (u32, u32) = (26, 36);

/// The radius of an asteroid's body, in tiles.
const BODY: (u32, u32) = (4, 6);

/// The radius of the lumps on its edge.
const LUMP: (u32, u32) = (2, 3);

/// Lumps on each asteroid.
const LUMPS: usize = 5;

/// The tiles each vein wanders over.
const VEIN_STEPS: usize = 7;

/// The asteroids of the field `seed` makes: their tiles and where each lies,
/// spread evenly round the sector's zero point, with `veins` of rare ore in
/// each.
pub fn asteroid_belt(seed: u64, veins: u16) -> Vec<(TileMap, GridTransform)> {
    let mut rng = SimRng::new(seed);
    let apart = 65536 / u32::from(ASTEROIDS);
    (0..u32::from(ASTEROIDS))
        .map(|n| {
            let map = asteroid(&mut rng, veins);
            // Its own part of the ring, with room either side.
            let round = (n * apart + rng.range(0, apart / 4)) as u16;
            let (x, y) = rotate(i64::from(rng.range(RING.0, RING.1)), 0, round);
            let half = i64::from(map.width() / 2);
            (map, GridTransform::at_tile(x - half, y - half, 0))
        })
        .collect()
}

/// One asteroid: a round body with lumps on its edge, and `veins` of rare
/// ore wandering out from near its middle.
fn asteroid(rng: &mut SimRng, veins: u16) -> TileMap {
    let body = rng.range(BODY.0, BODY.1) as i32;
    let mid = body + LUMP.1 as i32;
    let size = (2 * mid + 1) as u16;
    let mut map = TileMap::filled(size, size, TileKind::Space);
    map.set_underlay(Underlay::Space);
    for y in 0..size {
        for x in 0..size {
            let _ = map.set_subfloor(x, y, false);
        }
    }
    disc(&mut map, (mid, mid), body);
    for _ in 0..LUMPS {
        let angle = rng.range(0, 65535) as u16;
        let (x, y) = rotate(i64::from(body), 0, angle);
        let lump = rng.range(LUMP.0, LUMP.1) as i32;
        disc(&mut map, (mid + x as i32, mid + y as i32), lump);
    }
    for _ in 0..veins {
        vein(&mut map, rng, mid, body);
    }
    map
}

/// Fill the disc of rock of `radius` tiles round `(cx, cy)`.
fn disc(map: &mut TileMap, (cx, cy): (i32, i32), radius: i32) {
    for y in cy - radius..=cy + radius {
        for x in cx - radius..=cx + radius {
            let (dx, dy) = (x - cx, y - cy);
            if dx * dx + dy * dy <= radius * radius {
                put(map, (x, y), TileKind::AsteroidRock);
            }
        }
    }
}

/// Turn rock to rare ore along a wander that starts inside the body.
fn vein(map: &mut TileMap, rng: &mut SimRng, mid: i32, body: i32) {
    let near = (body / 2) as u32;
    let mut start = || mid - near as i32 + rng.range(0, 2 * near) as i32;
    let (mut x, mut y) = (start(), start());
    for _ in 0..VEIN_STEPS {
        let here = u16::try_from(x).ok().zip(u16::try_from(y).ok());
        if here.and_then(|(x, y)| map.tile(x, y)) == Some(TileKind::AsteroidRock) {
            put(map, (x, y), TileKind::RareOreVein);
        }
        match rng.range(0, 3) {
            0 => x += 1,
            1 => x -= 1,
            2 => y += 1,
            _ => y -= 1,
        }
    }
}

fn put(map: &mut TileMap, (x, y): (i32, i32), kind: TileKind) {
    if let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) {
        let _ = map.set_tile(x, y, kind);
    }
}
