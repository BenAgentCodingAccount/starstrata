//! What a rock holds ([`holds`]) and how good that is: its grade
//! ([`crate::game::crafting::grade`]). Each asteroid has one for each of its ores, better on the whole the
//! farther the field is from home. Worked out from the field's seed when
//! asked, never kept.

use bevy_ecs::world::World;

use crate::game::crafting::grade::FINEST;
use crate::game::defs::Defs;
use crate::game::grid::{GridId, Grids};
use crate::game::rng::SimRng;
use crate::game::sector::{SectorId, SectorMap};
use crate::game::world::{Richness, TileKind, TileMap, Vein};

/// What there is in one tile of rock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holds {
    pub kind: TileKind,
    /// The vein it is of; none in plain rock.
    pub vein: Option<Vein>,
    /// How many pieces it gives, all of one ore.
    pub count: u16,
    /// Which that may be, each with its share.
    pub ores: Vec<(u16, u32)>,
}

impl Holds {
    /// Whether it is of a rich vein.
    pub fn is_rich(&self) -> bool {
        self.vein.is_some_and(|v| v.rich == Richness::Rich)
    }
}

/// What the rock at `(x, y)` of `map` holds; `None` where there is none.
pub fn holds(defs: &Defs, map: &TileMap, x: u16, y: u16) -> Option<Holds> {
    let kind = map.tile(x, y).filter(|&k| defs.is_ore_rock(k))?;
    let vein = map.vein(x, y);
    let def = &defs.sectors.asteroids;
    Some(Holds {
        kind,
        vein,
        count: vein.map_or(def.rock_gives, |v| def.gives.of(v.rich)),
        ores: match vein {
            Some(vein) => vec![(vein.ore, 1)],
            None => defs.tile(kind).ores.clone(),
        },
    })
}

/// The grade of `ore` in the rock of `grid`, from a rich vein or not.
pub fn vein_grade(world: &World, grids: &Grids, grid: GridId, ore: u16, rich: bool) -> u8 {
    let sectors = &world.resource::<Defs>().sectors;
    let def = sectors.veins;
    let map = world.resource::<SectorMap>();
    let site = grids.get(grid).and_then(|g| map.get(g.sector));
    let seed = site.map_or(0, |s| s.seed);
    let trip = site.and_then(|s| map.trip(sectors, SectorId::HOME, s.id));
    let away = trip.unwrap_or(0) / u32::from(def.one_more_every);
    // The same for the same asteroid and ore, whoever asks and when.
    let its = u64::from(grid.0) << 16 | u64::from(ore);
    let mut rng = SimRng::new(seed ^ its.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let spread = u32::from(def.spread);
    // Most are near the middle: the difference of two throws.
    let (up, down) = (rng.range(0, spread), rng.range(0, spread));
    let rich = if rich { u32::from(def.rich) } else { 0 };
    let grade = (u32::from(def.grade) + away + up + rich).saturating_sub(down);
    grade.clamp(1, FINEST.into()) as u8
}

/// The ores of rock on `grid` that `held` lists, each with its grade. Those
/// that come in no grades are left out.
pub fn vein_grades(world: &World, grids: &Grids, grid: GridId, held: &Holds) -> Vec<(u16, u8)> {
    let defs = world.resource::<Defs>();
    let graded = |ore: &u16| defs.crafting.material(*ore).is_some_and(|m| m.graded);
    let ores = held.ores.iter().map(|&(ore, _)| ore);
    ores.filter(graded)
        .map(|ore| (ore, vein_grade(world, grids, grid, ore, held.is_rich())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GameEngine;

    const IRON: u16 = 105;

    #[test]
    fn an_asteroid_has_a_grade_for_each_ore_near_the_middle_and_better_far_out() {
        let mut engine = GameEngine::new_demo_scene();
        let field = engine.grids().iter().map(|g| g.id).last().unwrap();
        engine.grids_mut().get_mut(field).unwrap().sector = SectorId::ASTEROID_BELT;
        let of = |e: &GameEngine, id, ore| vein_grade(&e.ecs, e.grids(), id, ore, false);
        assert_eq!(of(&engine, field, IRON), of(&engine, field, IRON));
        let mean = |e: &GameEngine| {
            let ids = (0..200).map(|n| u32::from(of(e, field, n)));
            ids.sum::<u32>() / 200
        };
        let near = mean(&engine);
        assert!((3..=5).contains(&near), "{near}");
        let sector = engine.grids().get(field).unwrap().sector;
        let mut map = engine.ecs.resource_mut::<SectorMap>();
        map.get_mut(sector).unwrap().coords = (16000, 12000);
        assert!(mean(&engine) >= near + 3);
        let rock = TileMap::filled(1, 1, TileKind::AsteroidRock);
        let rock = holds(engine.defs(), &rock, 0, 0).unwrap();
        let all = vein_grades(&engine.ecs, engine.grids(), field, &rock);
        assert!(all.iter().all(|&(ore, _)| ore != 116), "ice has none");
        assert!(all.iter().any(|&(ore, _)| ore == IRON));
    }
}
