//! What lies under one tile's floor, for the window that lists it.

use crate::game::engine::GameEngine;
use crate::game::look::{network, LookNetwork};
use crate::game::view::pipes::GasView;
use crate::game::world::{subfloor_exposed, Position, SubfloorKind};

/// One thing laid under a tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaidThing {
    pub kind: SubfloorKind,
    pub name: String,
    /// The colour that tells it from the others.
    pub color: (u8, u8, u8),
    /// The power network a cable is part of.
    pub network: Option<LookNetwork>,
    /// What is in a pipe.
    pub gas: Option<GasView>,
    /// What a signal wire carries.
    pub signal: Option<i32>,
}

impl GameEngine {
    /// What is laid under the floor of `at`, in kind order.
    pub fn under_floor(&self, at: Position) -> Vec<LaidThing> {
        let Some(grid) = self.grids().get(at.grid) else {
            return Vec::new();
        };
        let Some(level) = grid.level(at.z) else {
            return Vec::new();
        };
        let laid = level.tile_map.laid(at.x, at.y).kinds();
        let things = laid.map(|kind| {
            let def = self.defs().subfloor(kind);
            let on = kind.power_layer();
            let on = on.and_then(|layer| level.power.tiles.cable_network(at.x, at.y, layer));
            let pipe = kind.pipe_layer();
            let pipe = pipe.and_then(|layer| grid.pipes.net_at(at.z, at.xy(), layer));
            let wire = kind.signal_layer();
            LaidThing {
                kind,
                signal: wire.and_then(|layer| grid.signals.on(at.z, at.xy(), layer)),
                name: def.name.clone(),
                color: def.color,
                network: on.and_then(|index| network(level, index)),
                gas: pipe.map(|net| GasView::of_net(net, self.defs())),
            }
        });
        things.collect()
    }

    /// Whether there is something under the floor of `at` to look at: laid
    /// where no floor covers it, or anywhere with `through` (the subfloor
    /// view). Someone possessed has to stand on the tile or beside it.
    pub fn can_look_under(&self, at: Position, through: bool) -> bool {
        let near = self.player_position().is_none_or(|p| {
            (p.grid, p.z) == (at.grid, at.z) && p.x.abs_diff(at.x) <= 1 && p.y.abs_diff(at.y) <= 1
        });
        let level = self.grids().get(at.grid).and_then(|g| g.level(at.z));
        near && level.is_some_and(|level| {
            let map = &level.tile_map;
            let bare = map.tile(at.x, at.y).is_some_and(subfloor_exposed);
            (bare || through) && !map.laid(at.x, at.y).is_empty()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::TileKind;

    /// Cables of two layers on one tile are listed each with its own
    /// network, but only where they can be seen.
    #[test]
    fn each_cable_is_listed_with_its_own_network() {
        let mut engine = GameEngine::new_demo_scene();
        engine.release_player();
        let at = Position::primary(75, 96);
        let map = engine.tile_map_mut();
        for x in 73..78 {
            map.lay(x, 96, SubfloorKind::Cable2).unwrap();
        }
        map.lay(75, 96, SubfloorKind::Cable3).unwrap();
        assert!(!engine.can_look_under(at, false), "a floor covers them");
        assert!(engine.can_look_under(at, true));
        engine
            .tile_map_mut()
            .set_tile(75, 96, TileKind::Subfloor)
            .unwrap();
        assert!(engine.can_look_under(at, false));
        engine.tick();
        let seen = engine.under_floor(at);
        let cables = seen.iter().filter(|t| t.kind.power_layer().is_some());
        let kinds: Vec<_> = cables.clone().map(|t| t.kind).collect();
        use SubfloorKind::{Cable, Cable2, Cable3};
        assert_eq!(
            kinds,
            [Cable, Cable2, Cable3],
            "the station's own is there too"
        );
        let nets: Vec<_> = cables.map(|t| t.network.unwrap().index).collect();
        assert!(nets[0] != nets[1] && nets[1] != nets[2] && nets[0] != nets[2]);
    }

    #[test]
    fn someone_possessed_has_to_be_near() {
        let mut engine = GameEngine::new_demo_scene();
        let here = engine.player_position().unwrap();
        for d in [1, 2] {
            let at = here.with_xy(here.x + d, here.y);
            let map = engine.tile_map_mut();
            map.lay(at.x, at.y, SubfloorKind::Cable3).unwrap();
            assert_eq!(engine.can_look_under(at, true), d == 1);
        }
    }
}
