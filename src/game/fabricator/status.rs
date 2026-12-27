//! What a fabricator is doing, for those who look at it.

use bevy_ecs::world::World;

use super::runs;
use crate::game::crafting::Ware;
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::workplace::level_of;
use crate::game::world::Position;

/// What a fabricator is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Nothing to make.
    Idle,
    /// It has no power for what it is to make (recipe `recipe`).
    NoPower { recipe: u16 },
    /// It waits for `count` of `ware`.
    Needs { recipe: u16, ware: Ware, count: u16 },
    /// All is in, `pct` percent done.
    Making { recipe: u16, pct: u32 },
}

impl Status {
    /// The recipe it is about.
    pub fn recipe(self) -> Option<u16> {
        match self {
            Status::Idle => None,
            Status::NoPower { recipe }
            | Status::Needs { recipe, .. }
            | Status::Making { recipe, .. } => Some(recipe),
        }
    }

    /// The line that says so.
    pub fn label(self, world: &World) -> String {
        let defs = world.resource::<Defs>();
        let recipe = self.recipe().and_then(|id| defs.fabricator.recipe(id));
        let name = recipe.map_or("", |r| r.name.as_str());
        match self {
            Status::Idle => "Nothing to make".to_string(),
            Status::NoPower { .. } => format!("No power to make {name}"),
            Status::Needs { ware, count, .. } => {
                format!("{name}: needs {count} {}", ware.name(world))
            }
            Status::Making { pct, .. } => format!("Making {name}: {pct}%"),
        }
    }
}

/// What the fabricator at `at` is doing; `None` where there is none.
pub fn status(grids: &Grids, defs: &Defs, at: Position) -> Option<Status> {
    let level = level_of(grids, at)?;
    level
        .tile_map
        .tile(at.x, at.y)
        .filter(|k| k.is_fabricator())?;
    let its = level.fabricators.get(&at.xy());
    let making = its.and_then(|f| Some((f, defs.fabricator.recipe(f.making.as_ref()?.recipe)?)));
    let Some((its, def)) = making else {
        return Some(Status::Idle);
    };
    let recipe = def.id;
    if !runs(level, at.xy()) {
        return Some(Status::NoPower { recipe });
    }
    Some(match its.missing(def) {
        Some((_, ware, count)) => Status::Needs {
            recipe,
            ware,
            count,
        },
        None => Status::Making {
            recipe,
            pct: its.done / def.work_ticks,
        },
    })
}
