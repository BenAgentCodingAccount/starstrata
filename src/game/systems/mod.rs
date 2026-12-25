//! Tick systems, one file per area. `crate::game::schedule::default_schedule`
//! registers them in a fixed order.

mod atmosphere;
mod construction;
mod crew;
mod damage;
mod dock;
mod fall;
mod flight;
mod interact;
mod items;
mod movement;
mod power;

pub use atmosphere::{atmosphere_system, AtmosphereState};
pub(crate) use construction::clear_site;
pub use construction::{cancel_site_system, place_site_system, work_system};
pub use crew::{crew_move_system, crew_plan_system, flee};
pub use damage::tile_damage_system;
pub(crate) use dock::undock_ship;
pub use dock::{board_system, dock_system};
pub use fall::fall_system;
pub use flight::{flight_system, FLIGHT_SPEED};
pub use interact::interact_system;
pub use items::item_system;
pub use movement::{face_system, movement_system};
pub use power::{power_system, PowerState};

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::engine::PossessedActor;

/// A short message for the player about what their last command did ("Docked",
/// "At the helm", ...): a presentation resource, not saved or hashed. Taken
/// by [`crate::game::GameEngine::take_notice`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, bevy_ecs::system::Resource)]
pub struct Notice(pub &'static str);

/// Tell the player what `actor`'s command did, when it is them they possess:
/// what anyone else does under orders is not news.
pub(crate) fn notify(world: &mut World, actor: Entity, text: &'static str) {
    let possessed = world.get_resource::<PossessedActor>().and_then(|p| p.0);
    if possessed == Some(actor) {
        world.insert_resource(Notice(text));
    }
}

/// The notice for a helm-menu command given away from the helm.
pub const TAKE_THE_HELM: &str = "Take the helm first";

use crate::game::world::{Decoration, Item, Position, TileMap};

/// Put `items` (`(item kind, count)`) down at `at`, on `map` (its level's),
/// or, where `at` blocks, on the nearest tile that does not
/// ([`nearest_walkable`]): what a broken tile or a cancelled site leaves.
pub(crate) fn put_down_near(
    world: &mut bevy_ecs::world::World,
    map: &TileMap,
    at: Position,
    items: Vec<(u16, u16)>,
) {
    let ground = if map.is_blocked(at.x, at.y) {
        nearest_walkable(map, at.x, at.y).map(|(x, y)| at.with_xy(x, y))
    } else {
        Some(at)
    };
    if let Some(ground) = ground {
        for (item, count) in items {
            crate::game::equipment::stock::put_down(world, ground, item, count);
        }
    }
}

/// Nearest walkable (not blocked) tile to `(sx, sy)`, searching outward ring
/// by ring with a fixed tie order of (y, x). `None` on a map with no tiles.
pub(crate) fn nearest_walkable(tile_map: &TileMap, sx: u16, sy: u16) -> Option<(u16, u16)> {
    let size = (tile_map.width(), tile_map.height());
    nearest_free(size, (sx, sy), |x, y| !tile_map.is_blocked(x, y))
}

/// Nearest tile to `(sx, sy)` on a map of `size` that is `free`, in the same
/// order as [`nearest_walkable`].
pub(crate) fn nearest_free(
    (width, height): (u16, u16),
    (sx, sy): (u16, u16),
    free: impl Fn(u16, u16) -> bool,
) -> Option<(u16, u16)> {
    if width == 0 || height == 0 {
        return None;
    }
    let max_radius = width.max(height) as u32;
    for radius in 1u32..=max_radius {
        let y_start = sy.saturating_sub(radius as u16);
        let y_end = (sy as u32 + radius).min(height as u32 - 1) as u16;
        for y in y_start..=y_end {
            let x_start = sx.saturating_sub(radius as u16);
            let x_end = (sx as u32 + radius).min(width as u32 - 1) as u16;
            for x in x_start..=x_end {
                // Only cells on the boundary of this radius square.
                if (x as i32 - sx as i32).abs() != radius as i32
                    && (y as i32 - sy as i32).abs() != radius as i32
                {
                    continue;
                }
                if free(x, y) {
                    return Some((x, y));
                }
            }
        }
    }
    None
}

/// Whether a person ([`crate::game::people`]) stands at `at`. Only
/// people keep a tile from turning blocking: a door stays open, an airlock
/// unsealed, a port undocked while one stands in it. Items do not; they are
/// pushed out ([`push_items_off`]).
pub(crate) fn person_at(world: &mut World, at: Position) -> bool {
    let mut query = world.query_filtered::<&Position, crate::game::people::AnyPerson>();
    query.iter(world).any(|p| *p == at)
}

/// What follows any change of the tile at `at` (its level's map is
/// `tile_map`, already changed), built, taken down or broken: wall
/// fixtures that lost their wall or the floor in front come down; a new
/// storage tile gets its unit, one that went drops what its unit held on
/// the tile; then a tile that now blocks pushes its items out
/// ([`push_items_off`]). Whatever that leaves with nothing holding it falls
/// at the end of the tick ([`crate::game::collapse`]). Returns the cost of
/// the fixtures that came down, for the caller to hand back.
pub(crate) fn settle_changed_tile(
    world: &mut World,
    tile_map: &mut TileMap,
    at: Position,
) -> Vec<(u16, u16)> {
    let defs = world.resource::<crate::game::defs::Defs>();
    let refund = crate::game::fixtures::prune_around(defs, tile_map, at.x, at.y);
    crate::game::storage::sync_tile(world, at, crate::game::storage::Stands::on(tile_map, &at));
    push_items_off(world, at, tile_map);
    let mut changed =
        world.get_resource_or_insert_with(crate::game::collapse::ChangedTiles::default);
    changed.0.push(at);
    refund
}

/// Items never rest on a blocking tile. When `at` blocks (its level's map is
/// `tile_map`, already changed): a closed door, a sealed airlock, a new wall,
/// a tile taken down to Space; move every item on it to the nearest tile
/// of that level that does not block, searching outward ring by ring with
/// tie order (y, x). Several items, and items and non-blocking things like
/// most machines, share a tile freely: this only acts on blocking tiles.
pub(crate) fn push_items_off(world: &mut World, at: Position, tile_map: &TileMap) {
    if !tile_map.is_blocked(at.x, at.y) {
        return;
    }
    let Some((tx, ty)) = nearest_walkable(tile_map, at.x, at.y) else {
        return;
    };
    let mut query = world.query_filtered::<&mut Position, bevy_ecs::query::With<Item>>();
    for mut pos in query.iter_mut(world) {
        if *pos == at {
            pos.x = tx;
            pos.y = ty;
        }
    }
}

/// Every power producer with its output (its definition's, or its own
/// override) and footprint, in the same fixed order as [`decorations`].
/// Decorations that put out nothing are left out.
pub(crate) fn producers(world: &World) -> Vec<crate::game::power::Producer> {
    let defs = world.resource::<crate::game::defs::Defs>();
    let mut all: Vec<(Position, u16, u32)> = crate::game::read::with::<Decoration>(world)
        .filter_map(|(entity, d)| {
            let output = crate::game::defs::StatOverrides::u32_or(
                entity.get(),
                crate::game::defs::Stat::PowerOutput,
                defs.power_output(d.kind),
            );
            // Out of fuel, it puts out nothing.
            let output = if crate::game::power::fuel::is_out(world, entity.id()) {
                0
            } else {
                output
            };
            Some((*entity.get::<Position>()?, d.kind, output))
        })
        .filter(|(_, _, output)| *output > 0)
        .collect();
    all.sort_by_key(|(p, kind, output)| (p.grid, p.z, p.y, p.x, *kind, *output));
    all.into_iter()
        .map(|(at, kind, output)| crate::game::power::Producer {
            at,
            size: crate::game::objects::size(defs, kind),
            output,
        })
        .collect()
}

/// Every decoration (reactors and the like) with its position, in a fixed
/// order (grid, z, y, x, kind): never the query's, which save and load
/// change.
pub(crate) fn decorations(world: &World) -> Vec<(Position, u16)> {
    let mut all: Vec<(Position, u16)> = crate::game::read::with::<Decoration>(world)
        .filter_map(|(entity, d)| Some((*entity.get::<Position>()?, d.kind)))
        .collect();
    all.sort_by_key(|(p, kind)| (p.grid, p.z, p.y, p.x, *kind));
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::grid::GridId;
    use crate::game::world::Decoration;

    #[test]
    fn decorations_on_one_tile_sort_by_level_not_spawn_order() {
        let mut world = World::new();
        for z in [1, 0, -1] {
            world.spawn((Position::new(GridId(0), 4, 4, z), Decoration { kind: 1 }));
        }
        let levels: Vec<i16> = decorations(&world).iter().map(|(p, _)| p.z).collect();
        assert_eq!(levels, [-1, 0, 1]);
    }

    #[test]
    fn an_empty_map_has_no_walkable_tile() {
        for (w, h) in [(0, 0), (0, 5), (5, 0)] {
            assert_eq!(nearest_walkable(&TileMap::new(w, h), 0, 0), None);
        }
    }
}
