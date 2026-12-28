//! Where a loose item is carried to: [`Stockpiles::target`], from a
//! survey of every stockpile on the player's grids taken once a tick.
//!
//! Of the stockpile tiles that take the item, the best tier there is:
//!
//! 1. a storage unit with room for it (counting what is already on its way
//!    there), delivered into the unit;
//! 2. an empty floor tile (nothing lying there or on its way);
//! 3. a floor tile already holding a stack of the same kind;
//! 4. any other floor tile.
//!
//! Within the tier, the one nearest the item by steps, across docks
//! (a unit nobody can stand before is not used); ties go to the tile reached first,
//! then by `(grid, z, y, x)`. Floor drops don't merge stacks: tier 3 only
//! keeps like with like.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::nearest::{nearest, KnownPiles};
use super::{zones, StockpileFilter};
use crate::game::equipment::{room_ahead, StorageUnit};
use crate::game::fast_hash::{FastMap, FastSet};
use crate::game::grid::Grids;
use crate::game::pawn_orders::can_stand;
use crate::game::read;
use crate::game::world::{Item, Position};
use crate::game::Defs;

/// The stockpiles on the player's grids as they are now, and what is on
/// its way to them. Lookups only: nothing here is iterated but `tiles`.
#[derive(Debug, Default)]
pub struct Stockpiles {
    /// Every stockpile tile, what it takes and its storage unit, by
    /// `(grid, z, y, x)`.
    tiles: Vec<(Position, StockpileFilter, Option<Entity>)>,
    /// The kinds of the loose items on each stockpile tile.
    loose: FastMap<Position, Vec<u16>>,
    /// Volume on its way to each tile, in ml (any at all takes a floor
    /// tile out of tier 2).
    incoming: FastMap<Position, u64>,
}

impl Stockpiles {
    /// The stockpiles as they are now, nothing on its way yet.
    pub fn survey(world: &World, grids: &Grids) -> Self {
        let zoned = zones(grids);
        // Every unit looked up once, not one search per tile.
        let units: FastMap<Position, Entity> = if zoned.is_empty() {
            FastMap::default()
        } else {
            read::with::<StorageUnit>(world)
                .filter_map(|(e, _)| Some((*e.get::<Position>()?, e.id())))
                .collect()
        };
        let tiles: Vec<_> = zoned
            .into_iter()
            .map(|(p, f)| (p, f, units.get(&p).copied()))
            .collect();
        let index: FastSet<Position> = tiles.iter().map(|t| t.0).collect();
        let mut loose: FastMap<Position, Vec<u16>> = FastMap::default();
        if !tiles.is_empty() {
            for (_, item, at) in read::with_both::<Item, Position>(world) {
                if index.contains(at) {
                    loose.entry(*at).or_default().push(item.item_type_id);
                }
            }
        }
        Self {
            tiles,
            loose,
            incoming: FastMap::default(),
        }
    }

    /// Whether there are no stockpiles at all.
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// `count` of `item` are on their way to `to`.
    pub fn bring(&mut self, world: &World, item: Entity, to: Position, count: u16) {
        let defs = world.resource::<Defs>();
        let kind = world
            .get::<Item>(item)
            .and_then(|i| defs.item(i.item_type_id));
        let ml = kind.map_or(0, |d| u64::from(d.volume_ml) * u64::from(count));
        *self.incoming.entry(to).or_default() += ml.max(1);
    }

    /// Where to carry `item`, lying loose at `from`, by the tiers above;
    /// `None` when no stockpile that takes it has room or can be reached.
    pub fn target(
        &self,
        world: &World,
        grids: &Grids,
        item: Entity,
        from: Position,
    ) -> Option<Position> {
        let defs = world.resource::<Defs>();
        let tiers = self.tiers(world, grids, item)?;
        let mut tiers = tiers.iter().filter(|tier| !tier.is_empty());
        tiers.find_map(|tier| nearest(defs, grids, from, tier))
    }

    /// [`Self::target`] for something that lies inside, with what is `known`
    /// of the ways from there ([`Self::refresh`]ed since anything changed).
    pub fn target_known(
        &self,
        world: &World,
        grids: &Grids,
        (item, from): (Entity, Position),
        known: &mut KnownPiles,
    ) -> Option<Position> {
        let defs = world.resource::<Defs>();
        let kind = world.get::<Item>(item)?.item_type_id;
        let all = || {
            let takes = |t: &&(Position, StockpileFilter, _)| defs.stockpile_takes(t.1, kind);
            self.tiles.iter().filter(takes).map(|t| t.0).collect()
        };
        let tiers = self.tiers(world, grids, item)?;
        let mut tiers = tiers.iter().filter(|tier| !tier.is_empty());
        tiers.find_map(|tier| known.nearest(defs, grids, (from, kind), tier, all))
    }

    /// Have `known` forget what no longer holds.
    pub fn refresh(&self, grids: &Grids, known: &mut KnownPiles) {
        known.refresh(
            grids,
            self.tiles.iter().map(|&(at, filter, _)| (at, filter)),
        );
    }

    /// The tiles that take `item` now, by the tiers above.
    fn tiers(&self, world: &World, grids: &Grids, item: Entity) -> Option<[Vec<Position>; 4]> {
        let kind = world.get::<Item>(item)?.item_type_id;
        let defs = world.resource::<Defs>();
        let mut tiers: [Vec<Position>; 4] = Default::default();
        for &(at, filter, unit) in &self.tiles {
            if !defs.stockpile_takes(filter, kind) {
                continue;
            }
            let coming = self.incoming.get(&at).copied();
            let tier = match (unit, self.loose.get(&at)) {
                (Some(unit), _) if !super::super::can_be_used(world, grids, unit) => None,
                (Some(unit), _) => {
                    let room = room_ahead(world, item, unit, coming.unwrap_or(0));
                    (room > 0).then_some(0)
                }
                _ if !can_stand(defs, grids, at) => None,
                (None, None) if coming.is_none() => Some(1),
                (None, Some(kinds)) if kinds.contains(&kind) => Some(2),
                (None, _) => Some(3),
            };
            if let Some(tier) = tier {
                tiers[tier].push(at);
            }
        }
        Some(tiers)
    }

    /// How many of `item` the storage unit on `at` takes now, if there is
    /// one: a haul there brings no more.
    pub fn unit_room(world: &World, item: Entity, at: Position) -> Option<u16> {
        let unit = crate::game::storage::unit_at(world, at)?;
        Some(room_ahead(world, item, unit, 0))
    }
}
