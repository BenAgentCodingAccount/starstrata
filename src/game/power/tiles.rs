//! [`TileNetworks`]: which power network each tile of a level belongs to,
//! found with the networks and looked up in O(log n) by tile.

use super::GridNetworks;
use crate::game::world::Position;

/// The network of every tile that has one on a level: its cables and
/// consumers, and each producer's tile (a producer counts on the first
/// network beside it). Network numbers index the level's
/// [`super::PowerStatus::networks`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TileNetworks {
    /// `((y, x), network)`, sorted by tile, one entry per tile.
    tiles: Vec<((u16, u16), u16)>,
}

impl TileNetworks {
    /// The tiles of `networks` and of the `producers` beside them.
    pub fn new(networks: &GridNetworks, producers: &[(Position, u32)]) -> Self {
        let mut tiles: Vec<((u16, u16), u16)> = Vec::new();
        for (i, net) in networks.nets.iter().enumerate() {
            let i = u16::try_from(i).unwrap_or(u16::MAX);
            tiles.extend(net.cables.iter().map(|&(x, y)| ((y, x), i)));
            tiles.extend(net.consumers.iter().map(|c| ((c.y, c.x), i)));
        }
        // Cables and consumers first: a producer standing on one keeps
        // that tile's network.
        tiles.sort_by_key(|&(tile, _)| tile);
        tiles.dedup_by_key(|&mut (tile, _)| tile);
        let mut beside: Vec<((u16, u16), u16)> = producers
            .iter()
            .filter(|(p, _)| {
                tiles
                    .binary_search_by_key(&(p.y, p.x), |&(t, _)| t)
                    .is_err()
            })
            .filter_map(|(p, _)| {
                let net = *networks.touching(p.x, p.y).first()?;
                Some(((p.y, p.x), u16::try_from(net).ok()?))
            })
            .collect();
        tiles.append(&mut beside);
        tiles.sort_by_key(|&(tile, _)| tile);
        tiles.dedup_by_key(|&mut (tile, _)| tile);
        TileNetworks { tiles }
    }

    /// The network tile `(x, y)` belongs to, if any.
    pub fn network_of(&self, x: u16, y: u16) -> Option<usize> {
        self.tiles
            .binary_search_by_key(&(y, x), |&(tile, _)| tile)
            .ok()
            .map(|i| usize::from(self.tiles[i].1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::{TileKind, TileMap};

    #[test]
    fn cables_consumers_and_producers_beside_them_have_a_network() {
        // Two cable runs: x 1..=3 on row 1, x 1..=3 on row 5. A machine
        // above the first; a reactor below the second, and one on nothing.
        let mut map = TileMap::filled(8, 8, TileKind::Floor);
        for x in 1..=3 {
            map.set_tile(x, 1, TileKind::Cable).unwrap();
            map.set_tile(x, 5, TileKind::Cable).unwrap();
        }
        map.set_tile(2, 0, TileKind::Machine).unwrap();
        let producers = [(Position::primary(2, 6), 20), (Position::primary(6, 6), 20)];
        let defs = crate::game::defs::Defs::builtin();
        let networks = crate::game::power::grid_networks(&map, &producers, |_, _, kind| {
            defs.tile(kind).power_draw
        });
        let tiles = TileNetworks::new(&networks, &producers);
        assert_eq!(tiles.network_of(1, 1), Some(0));
        assert_eq!(tiles.network_of(2, 0), Some(0), "the machine");
        assert_eq!(tiles.network_of(3, 5), Some(1));
        assert_eq!(tiles.network_of(2, 6), Some(1), "the reactor beside it");
        assert_eq!(tiles.network_of(6, 6), None, "a reactor on no network");
        assert_eq!(tiles.network_of(5, 3), None, "bare floor");
    }
}
