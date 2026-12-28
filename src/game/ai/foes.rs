//! Who is on whose side, alive, and in sight of whom.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::allegiance::allegiance_of;
use crate::game::defs::Defs;
use crate::game::grid::{GridOwner, Grids};
use crate::game::medical::Body;
use crate::game::people::people;
use crate::game::read;
use crate::game::sight::in_sight;
use crate::game::spacewalk::drift::Drifting;
use crate::game::world::{PersistId, Position};

/// One living person, as the combat AI sees them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fighter {
    pub who: Entity,
    pub id: u64,
    pub at: Position,
    pub side: GridOwner,
    /// How far they see, in tiles.
    pub sight: u16,
}

/// How far `who` sees, in tiles: as well as their eyes do.
pub fn sight_of(world: &World, who: Entity) -> u16 {
    let eyes = world.get::<Body>(who).map_or(1000, |b| b.abilities.sight);
    let plain = world.resource::<Defs>().handling.ai.sight_tiles;
    // Blind, they still hear who is on top of them.
    let sees = u32::from(plain) * u32::from(eyes) / 1000;
    u16::try_from(sees).unwrap_or(u16::MAX).max(1)
}

/// Everyone alive with a body and a place, by `PersistId`.
pub fn everyone(world: &World) -> Vec<Fighter> {
    let mut found: Vec<Fighter> = people(world)
        .filter(|e| e.get::<Body>().is_some_and(|b| !b.dead))
        .filter_map(|e| {
            Some(Fighter {
                who: e.id(),
                id: e.get::<PersistId>()?.0,
                at: *e.get::<Position>()?,
                side: allegiance_of(world, e.id()),
                sight: sight_of(world, e.id()),
            })
        })
        .collect();
    found.sort_unstable_by_key(|f| f.id);
    found
}

/// One living person adrift, on no tile: what turrets shoot at besides
/// [`everyone`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drifter {
    pub who: Entity,
    pub id: u64,
    pub side: GridOwner,
    pub body: Drifting,
}

/// Everyone alive adrift, by `PersistId`.
pub fn everyone_adrift(world: &World) -> Vec<Drifter> {
    let mut found: Vec<Drifter> = read::with::<Drifting>(world)
        .filter(|(e, _)| e.get::<Body>().is_some_and(|b| !b.dead))
        .filter_map(|(e, body)| {
            Some(Drifter {
                who: e.id(),
                id: e.get::<PersistId>()?.0,
                side: allegiance_of(world, e.id()),
                body: *body,
            })
        })
        .collect();
    found.sort_unstable_by_key(|f| f.id);
    found
}

/// Whether any two of `fighters` are hostile: without, there is nothing
/// for the combat AI to do.
pub fn any_hostile(fighters: &[Fighter]) -> bool {
    let sides: Vec<GridOwner> = fighters.iter().map(|f| f.side).collect();
    sides
        .iter()
        .any(|a| sides.iter().any(|b| a.is_hostile_to(*b)))
}

/// Whether `b` is in `a`'s sight: on the same level of the same grid,
/// within `range` tiles, with nothing opaque between
/// ([`crate::game::sight::in_sight`]).
pub fn sees(defs: &Defs, grids: &Grids, a: Position, b: Position, range: u16) -> bool {
    if a.grid != b.grid || a.z != b.z {
        return false;
    }
    let (dx, dy) = (
        i32::from(a.x) - i32::from(b.x),
        i32::from(a.y) - i32::from(b.y),
    );
    let range = i32::from(range);
    if dx * dx + dy * dy > range * range {
        return false;
    }
    grids
        .get(a.grid)
        .and_then(|g| g.level(a.z))
        .is_some_and(|level| in_sight(defs, level, a.xy(), b.xy()))
}

/// `me`'s enemies among `fighters` that they see, nearest first (the
/// lowest `PersistId` of equals).
pub fn foes_in_sight<'a>(
    defs: &Defs,
    grids: &Grids,
    fighters: &'a [Fighter],
    me: &Fighter,
) -> Vec<&'a Fighter> {
    let range = me.sight;
    let mut seen: Vec<&Fighter> = fighters
        .iter()
        .filter(|f| me.side.is_hostile_to(f.side))
        .filter(|f| sees(defs, grids, me.at, f.at, range))
        .collect();
    seen.sort_by_key(|f| (distance_sq(me.at, f.at), f.id));
    seen
}

/// The squared distance between two tiles of one level.
pub fn distance_sq(a: Position, b: Position) -> i64 {
    let dx = i64::from(a.x) - i64::from(b.x);
    let dy = i64::from(a.y) - i64::from(b.y);
    dx * dx + dy * dy
}
