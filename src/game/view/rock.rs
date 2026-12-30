//! What the player is told of the rock they point at.

use crate::game::engine::GameEngine;
use crate::game::mining::{holds, vein_grades, Holds};
use crate::game::world::{PlayerCommand, Position, Richness, TileKind};
use crate::game::TRANSFORM_UNITS_PER_TILE as TILE;

impl GameEngine {
    /// Whether the player can tell what the rock at `at` holds: at the helm
    /// of a ship in mining mode. A scanner of asteroids would go here.
    fn reads_rock(&self, _at: Position) -> bool {
        self.mining_switch() == Some(true)
    }

    /// The rock at `point` of the view (in 1/65536 tiles of the grid in view)
    /// that the ship the player flies could mine; `None` where its own tiles
    /// are.
    pub fn rock_at(&self, point: (i64, i64)) -> Option<Position> {
        let (ship, z) = (self.view_grid(), self.view_z());
        let tile = |(x, y): (i64, i64)| {
            let tile = |v: i64| u16::try_from(v.div_euclid(TILE)).ok();
            Some((tile(x)?, tile(y)?))
        };
        let own = tile(point).and_then(|(x, y)| ship.level(z)?.tile_map.tile(x, y));
        if own.is_some_and(|k| k != TileKind::Space) {
            return None;
        }
        let there = ship.transform.to_parent(point.0, point.1);
        let level = i32::from(ship.transform.level) + i32::from(z);
        self.grids().in_sector(ship.sector).find_map(|other| {
            let z = i16::try_from(level - i32::from(other.transform.level)).ok()?;
            let (x, y) = tile(other.transform.from_parent(there.0, there.1))?;
            let kind = other.level(z)?.tile_map.tile(x, y)?;
            let at = Position::new(other.id, x, y, z);
            self.defs().is_ore_rock(kind).then_some(at)
        })
    }

    /// The order a click on the rock at `at` gives: to mark it, or clear it.
    pub fn mark_toggle(&self, at: Position) -> PlayerCommand {
        let level = self.grids().get(at.grid).and_then(|g| g.level(at.z));
        let on = level.is_some_and(|l| !l.tile_map.is_marked(at.x, at.y));
        PlayerCommand::MarkRock { at, on }
    }

    /// Every tile marked to be mined in the sector in view, while the
    /// player's helm shows them.
    pub fn marked_rock(&self) -> Vec<Position> {
        if self.mining_switch() != Some(true) {
            return Vec::new();
        }
        let mut found = Vec::new();
        for grid in self.grids().in_sector(self.view_grid().sector) {
            for (z, level) in grid.levels.iter() {
                let marked = level.tile_map.veins().marked.iter();
                found.extend(marked.map(|&(x, y)| Position::new(grid.id, x, y, z)));
            }
        }
        found
    }

    /// What the rock at `at` holds, how much and how good, a line each;
    /// nothing where there is none or the player can't tell.
    pub fn rock_lines(&self, at: Position) -> Vec<String> {
        if !self.reads_rock(at) {
            return Vec::new();
        }
        let map = self.grids().get(at.grid).and_then(|g| g.level(at.z));
        let Some(map) = map.map(|l| &l.tile_map) else {
            return Vec::new();
        };
        let Some(held) = holds(self.defs(), map, at.x, at.y) else {
            return Vec::new();
        };
        let mut lines = vec![self.rock_name(&held)];
        let names = held.ores.iter().map(|&(ore, _)| self.defs().item_name(ore));
        let names = names.collect::<Vec<_>>().join(" or ");
        lines.push(format!("Holds: {} {names}", held.count));
        let grades = vein_grades(&self.ecs, self.grids(), at.grid, &held);
        if let Some(&(ore, grade)) = grades.first() {
            lines.push(match held.vein {
                Some(_) => format!("Grade: {grade}"),
                None => format!("Grade: {grade} ({})", self.defs().item_name(ore)),
            });
        }
        lines.push(match map.is_marked(at.x, at.y) {
            true => "Marked to be mined. Click to clear it.".into(),
            false => "Click to mark it to be mined.".into(),
        });
        lines
    }

    /// What `held` is called: "Rich iron vein".
    pub fn rock_name(&self, held: &Holds) -> String {
        let Some(vein) = held.vein else {
            return "Plain rock".into();
        };
        let def = self.defs().sectors.asteroids.vein(vein.ore);
        let name = def.map_or("ore", |d| d.name.as_str());
        match vein.rich {
            Richness::Poor => format!("Poor {name} vein"),
            Richness::Normal => format!("{}{} vein", name[..1].to_uppercase(), &name[1..]),
            Richness::Rich => format!("Rich {name} vein"),
        }
    }
}
