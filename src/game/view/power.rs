//! Read-only views of power for viewports to show: producers (reactors),
//! where each stands and how hard it works (the reactor's distortion), and
//! the powered lights and how loaded their networks are (lights flicker on
//! a strained network).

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

/// One powered light (a lamp, a machine, a wall light) and its network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LightLoad {
    /// Where its light shines from (a wall light's: the tile in front of
    /// its wall).
    pub x: u16,
    /// Its row.
    pub y: u16,
    /// Its light level.
    pub level: u8,
    /// How much of its network's supply is drawn, in thousandths, as
    /// [`GeneratorView::load_permille`].
    pub load_permille: u16,
}

/// How much of network `n`'s supply is drawn, in thousandths (0 to 1000):
/// 0 when it supplies nothing.
fn load_of(power: &crate::game::power::PowerStatus, n: Option<usize>) -> u16 {
    n.and_then(|n| power.networks.get(n))
        .map_or(0, crate::game::power::NetworkPower::load_permille)
}

impl GameEngine {
    /// Every powered light on level `z` of `grid` that is on, with how
    /// loaded its network is this tick: tiles first, then wall lights,
    /// each sorted. A wall light's network is that of the tile in front of
    /// it, or of its wall.
    pub fn light_loads(&self, grid: GridId, z: i16) -> Vec<LightLoad> {
        let Some(level) = self.grids().get(grid).and_then(|g| g.level(z)) else {
            return Vec::new();
        };
        let (map, defs, power) = (&level.tile_map, self.defs(), &level.power);
        let mut out = Vec::new();
        for &(x, y) in &power.powered {
            let Some(kind) = map.tile(x, y) else { continue };
            let off = matches!(
                map.state(x, y),
                Some(crate::game::world::TileState::Machine { on: false })
            );
            let light = defs.tile(kind).light;
            if light > 0 && !off {
                let load_permille = load_of(power, power.tiles.network_of(x, y));
                out.push(LightLoad {
                    x,
                    y,
                    level: light,
                    load_permille,
                });
            }
        }
        for &(x, y, wall) in &power.powered_fixtures {
            let Some(fixture) = map.fixture((x, y, wall)) else {
                continue;
            };
            let light = defs.fixture(fixture.kind).light;
            if light == 0 || !fixture.on {
                continue;
            }
            let (dx, dy) = wall.offset();
            let behind = (i32::from(x) + i32::from(dx), i32::from(y) + i32::from(dy));
            let wall_network = u16::try_from(behind.0)
                .ok()
                .zip(u16::try_from(behind.1).ok())
                .and_then(|(wx, wy)| power.tiles.network_of(wx, wy));
            let network = power.tiles.network_of(x, y).or(wall_network);
            out.push(LightLoad {
                x,
                y,
                level: light,
                load_permille: load_of(power, network),
            });
        }
        out
    }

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
                let load = load_of(&level.power, level.power.tiles.network_of(p.x, p.y));
                let object = crate::game::objects::object_at(&self.ecs, p);
                let its = object.and_then(|o| self.ecs.get(o.entity));
                GeneratorView {
                    x: p.x,
                    y: p.y,
                    size: (u16::from(w), u16::from(h)),
                    output: crate::game::power::output_of(its, defs.power_output(kind)),
                    load_permille: load,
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

    #[test]
    fn the_demo_lights_are_seen_with_their_network_load() {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let lights = engine.light_loads(GridId::PRIMARY, 0);
        assert!(!lights.is_empty(), "the demo has powered lights");
        let reactor = engine.generators(GridId::PRIMARY, 0)[0];
        // The machines share the reactor's network and its load.
        assert!(lights
            .iter()
            .any(|l| l.load_permille == reactor.load_permille));
        assert!(lights
            .iter()
            .all(|l| l.level > 0 && l.load_permille <= 1000));
    }
}
