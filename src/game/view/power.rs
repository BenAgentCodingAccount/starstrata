//! Read-only view of power producers (reactors): where each stands and how
//! hard it works, for viewports to show (the reactor's distortion).

use crate::game::engine::GameEngine;
use crate::game::grid::GridId;

/// One power producer on a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GeneratorView {
    /// Its tile (the footprint's corner, as `Position`).
    pub x: u16,
    /// Its tile row.
    pub y: u16,
    /// Its footprint `(w, h)` in tiles (`crate::game::objects::size`).
    pub size: (u16, u16),
    /// Its power output.
    pub output: u32,
    /// How much of its network's supply is drawn, in thousandths (0 to
    /// 1000): 0 when nothing is connected, 1000 at or past full load.
    pub load_permille: u16,
}

impl GameEngine {
    /// Every producer on level `z` of `grid`, in a fixed order (y, x,
    /// kind), with how loaded its network is this tick.
    pub fn generators(&self, grid: GridId, z: i16) -> Vec<GeneratorView> {
        let Some(level) = self.grids().get(grid).and_then(|g| g.level(z)) else {
            return Vec::new();
        };
        let defs = self.defs();
        crate::game::systems::decorations(&self.ecs)
            .into_iter()
            .filter(|(p, kind)| p.grid == grid && p.z == z && defs.power_output(*kind) > 0)
            .map(|(p, kind)| {
                let (w, h) = crate::game::objects::size(defs, kind);
                let load = level
                    .power
                    .tiles
                    .network_of(p.x, p.y)
                    .and_then(|n| level.power.networks.get(n))
                    .filter(|n| n.supply > 0)
                    .map_or(0, |n| {
                        (u64::from(n.demand) * 1000 / u64::from(n.supply)).min(1000)
                    });
                GeneratorView {
                    x: p.x,
                    y: p.y,
                    size: (u16::from(w), u16::from(h)),
                    output: defs.power_output(kind),
                    load_permille: load as u16,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::game::grid::GridId;
    use crate::game::GameEngine;

    #[test]
    fn the_demo_reactor_is_seen_working() {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let gens = engine.generators(GridId::PRIMARY, 0);
        assert!(!gens.is_empty(), "the demo has a reactor");
        let r = gens[0];
        assert_eq!(r.output, engine.defs().power_output(1));
        assert!(r.load_permille > 0, "its network draws power");
        assert!(r.load_permille <= 1000);
        assert!(engine.generators(GridId::PRIMARY, 99).is_empty());
    }
}
