//! The player's production machines, wherever they are: what each is doing
//! and what it waits for, for the window that lists them.

use crate::game::engine::GameEngine;
use crate::game::fabricator::{self, stuck, Owned};
use crate::game::farming::{self, Strain};
use crate::game::grid::Grid;
use crate::game::level::Level;
use crate::game::pipes::water;
use crate::game::refining;
use crate::game::world::{Position, TileKind, TileState};

/// The kinds there are, in the order they are listed.
pub const PRODUCTION: [TileKind; 5] = [
    TileKind::Fabricator,
    TileKind::Stove,
    TileKind::Refinery,
    TileKind::WaterMelter,
    TileKind::Hydroponics,
];

/// How a production machine stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Running {
    /// At it, so far done in percent where that can be said.
    Works(Option<u32>),
    /// Someone has to bring it something or see to it.
    Waits,
    /// It can't go on: no power, switched off or the like.
    Stopped,
    /// Nothing for it to do.
    Idle,
}

/// One of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductionMachine {
    pub at: Position,
    pub kind: TileKind,
    pub name: String,
    /// The grid it is on, and where that is if not where the view is.
    pub place: String,
    pub running: Running,
    /// What it does or waits for, in words.
    pub says: String,
    /// How many runs are queued at it.
    pub queued: u32,
}

impl GameEngine {
    /// Every production machine of the player's, by kind, then place.
    pub fn production(&self) -> Vec<ProductionMachine> {
        let owned = Owned::now(&self.ecs, self.grids());
        let mut found = Vec::new();
        for grid in self.grids().iter().filter(|g| g.owner.is_player()) {
            let place = self.where_is(grid);
            for (z, level) in grid.levels.iter() {
                let map = &level.tile_map;
                for (i, &kind) in map.cells().0.iter().enumerate() {
                    if !PRODUCTION.contains(&kind) {
                        continue;
                    }
                    let wide = usize::from(map.width());
                    let at = Position::new(grid.id, (i % wide) as u16, (i / wide) as u16, z);
                    let stands = self.stands(grid, level, at, &owned);
                    let Some((running, says)) = stands else {
                        continue;
                    };
                    let queue = level.fabricators.get(&at.xy()).map(|f| &f.queue[..]);
                    found.push(ProductionMachine {
                        at,
                        kind,
                        name: self.defs().tile(kind).name.clone(),
                        place: place.clone(),
                        running,
                        says,
                        queued: queue.map_or(0, |q| q.iter().map(|o| u32::from(o.runs)).sum()),
                    });
                }
            }
        }
        // Stable: those of a kind stay by grid, level and tile.
        found.sort_by_key(|m| PRODUCTION.iter().position(|&k| k == m.kind));
        found
    }

    /// `grid`'s name, with its sector's when the view is in another.
    pub fn where_is(&self, grid: &Grid) -> String {
        let away = grid.sector != self.view_grid().sector;
        match away {
            true => format!(
                "{} ({})",
                grid.label(),
                self.sector_map().name_of(grid.sector)
            ),
            false => grid.label(),
        }
    }

    fn stands(
        &self,
        grid: &Grid,
        level: &Level,
        at: Position,
        owned: &Owned,
    ) -> Option<(Running, String)> {
        match level.tile_map.tile(at.x, at.y)? {
            TileKind::Fabricator | TileKind::Stove => self.maker_stands(level, at, owned),
            TileKind::Refinery => self.refinery_stands(level, at),
            TileKind::WaterMelter => Some(self.melter_stands(grid, level, at)),
            TileKind::Hydroponics => self.tray_stands(level, at),
            _ => None,
        }
    }

    fn maker_stands(
        &self,
        level: &Level,
        at: Position,
        owned: &Owned,
    ) -> Option<(Running, String)> {
        use fabricator::Status;
        let status = fabricator::status(self.grids(), self.defs(), at)?;
        let running = match status {
            Status::Idle => Running::Idle,
            Status::NoPower { .. } => Running::Stopped,
            Status::Making { pct, .. } => Running::Works(Some(pct)),
            // Enough of it about: crew bring it. None: it is stuck.
            Status::Needs { ware, count, .. } => match owned.of_ware(ware) < u32::from(count) {
                true => Running::Stopped,
                false => Running::Waits,
            },
        };
        if matches!(running, Running::Idle | Running::Stopped) {
            // The first queued may say more: nobody skilled enough, say.
            let first = level
                .fabricators
                .get(&at.xy())
                .and_then(|f| f.queue.first());
            let why = first.and_then(|o| Some((o, stuck(&self.ecs, self.grids(), at, o, owned)?)));
            if let Some((order, why)) = why.filter(|_| fabricator::runs(level, at.xy())) {
                let recipe = self.defs().fabricator.recipe(order.recipe)?;
                let why = self.stuck_words(order, recipe, why);
                return Some((Running::Stopped, format!("{}: {why}", recipe.name)));
            }
        }
        Some((running, status.label(&self.ecs)))
    }

    fn refinery_stands(&self, level: &Level, at: Position) -> Option<(Running, String)> {
        use refining::Status;
        let status = refining::status(self.grids(), self.defs(), at)?;
        let running = match status {
            Status::Loaded { stopped: true, .. } => Running::Stopped,
            Status::Loaded { pct, .. } => Running::Works(Some(pct)),
            Status::Empty if !refining::runs(level, at.xy()) => {
                return Some((Running::Stopped, not_running(level, at)));
            }
            Status::Empty => Running::Idle,
        };
        Some((running, status.label(self.defs())))
    }

    fn melter_stands(&self, grid: &Grid, level: &Level, at: Position) -> (Running, String) {
        let def = &self.defs().pipes;
        if !water::melter_runs(level, at.xy()) {
            return (Running::Stopped, not_running(level, at));
        }
        let net = water::net_near(&grid.pipes, def, at.z, at.xy());
        let Some(net) = net.map(|n| &grid.pipes.nets[n]) else {
            return (Running::Stopped, "No pipe to fill".to_string());
        };
        if net.water >= net.capacity(def) {
            return (Running::Idle, "Its pipes are full of water".to_string());
        }
        match level.melters.get(&at.xy()) {
            Some(1..) => (Running::Works(None), "Melting ice".to_string()),
            _ => (Running::Waits, "Needs ice".to_string()),
        }
    }

    fn tray_stands(&self, level: &Level, at: Position) -> Option<(Running, String)> {
        let defs = self.defs();
        let says = farming::label(defs, level, at.xy())?;
        let its = farming::tray(level, at.xy());
        let plant = its.and_then(|t| t.plant.as_ref());
        let strain = plant.and_then(|p| p.strains.iter().find_map(strain_word));
        if let Some(word) = strain {
            return Some((Running::Stopped, format!("{says}, {word}")));
        }
        if its.and_then(|t| farming::chore(&defs.crops, t)).is_some() {
            return Some((Running::Waits, says));
        }
        let crop = plant.and_then(|p| Some((p, defs.crops.crop(p.crop)?)));
        let running = crop.map_or(Running::Idle, |(p, crop)| {
            Running::Works(Some(p.permille(crop) / 10))
        });
        Some((running, says))
    }
}

/// Why the machine at `at` of `level` does nothing.
fn not_running(level: &Level, at: Position) -> String {
    match level.tile_map.state(at.x, at.y) {
        Some(TileState::Machine { on: false }) => "Switched off",
        _ => "No power",
    }
    .to_string()
}

/// What keeps a plant from growing, if `strain` does.
fn strain_word(strain: &Strain) -> Option<&'static str> {
    match strain {
        Strain::Dry => Some("no water"),
        Strain::Dark => Some("no power"),
        Strain::Cold => Some("too cold"),
        Strain::Hot => Some("too hot"),
        Strain::NoAir => Some("no air"),
        Strain::Untended | Strain::Rotting => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::demo_scene::STATION_FABRICATOR;

    fn at_fabricator(engine: &GameEngine) -> ProductionMachine {
        let (x, y) = STATION_FABRICATOR;
        let at = Position::primary(x, y);
        let mut all = engine.production().into_iter();
        all.find(|m| m.at == at).expect("it is listed")
    }

    #[test]
    fn every_one_of_the_players_is_listed_by_kind() {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let all = engine.production();
        let order: Vec<_> = (all.iter())
            .map(|m| PRODUCTION.iter().position(|&k| k == m.kind).unwrap())
            .collect();
        assert!(order.is_sorted());
        for kind in PRODUCTION {
            let tiles = engine.grids().iter().filter(|g| g.owner.is_player());
            let tiles = tiles.flat_map(|g| g.levels.iter());
            let count = tiles
                .flat_map(|(_, l)| l.tile_map.cells().0)
                .filter(|&&k| k == kind)
                .count();
            let listed = all.iter().filter(|m| m.kind == kind).count();
            assert_eq!(listed, count, "{kind:?}");
        }
        assert!(all
            .iter()
            .all(|m| !m.says.is_empty() && m.place == "Station"));
        // Someone else's are not.
        engine.grids_mut().primary_mut().owner = crate::game::grid::GridOwner::Neutral;
        assert!(engine.production().iter().all(|m| m.at.grid.0 != 0));
    }

    #[test]
    fn a_queue_shows_and_so_does_a_lack_of_power() {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let idle = at_fabricator(&engine);
        assert_eq!((idle.running, idle.queued), (Running::Idle, 0));
        engine.queue_fabrication(idle.at, 1, 4);
        for _ in 0..12 {
            engine.tick();
        }
        let busy = at_fabricator(&engine);
        assert!(busy.queued > 0);
        assert_ne!(busy.running, Running::Idle, "{busy:?}");
        let level = engine.base_level_mut();
        level.power.powered.clear();
        let dark = at_fabricator(&engine);
        assert_eq!(dark.running, Running::Stopped);
        assert!(dark.says.starts_with("No power"), "{}", dark.says);
    }
}
