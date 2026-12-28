//! Lying down (`docs/design/medical.md`, decisions 7 and 17 to 18): a
//! person lies down by choice ([`Lying`], the `Rest` command) or because
//! they are down (critical, knocked down, dead). Lying, they crawl (each
//! step waits `lying_step_ticks`) and can't work, build or use what is
//! around them, but can still reach into their own pockets and treat
//! themself. A bed only heals faster for someone lying in it, and the
//! body scanner, the sleeper and surgery need their patient lying down.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::Body;
use crate::game::defs::Defs;
use crate::game::heading::Heading;
use crate::game::read;
use crate::game::world::{PersistId, PlayerCommand, Position, TileKind};

/// Lying down by choice. Saved. (Someone down lies whether or not they
/// have it.)
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Lying;

/// Whether `who` lies down: by choice, or down.
pub fn is_lying(world: &World, who: Entity) -> bool {
    world.get::<Lying>(who).is_some() || super::is_downed(world, who)
}

/// Whether `who` is low on the floor: lying, or crawling for want of legs.
pub fn is_prone(world: &World, who: Entity) -> bool {
    let body = world.get::<super::Body>(who);
    is_lying(world, who) || body.is_some_and(|b| b.is_legless())
}

/// `who` lies down (`down`) or gets up. Lying down stops any work, helm
/// or pull; getting up while down does nothing (they lie still).
pub fn rest(world: &mut World, who: Entity, down: bool) {
    let mut entity = world.entity_mut(who);
    if down {
        entity.insert(Lying).remove::<(
            crate::game::world::WorkingOn,
            crate::game::world::Piloting,
            crate::game::pull::Pulling,
        )>();
    } else {
        entity.remove::<Lying>();
    }
}

/// Who lies on `at`: the person with a body lying there, the lowest
/// `PersistId` first.
pub fn lying_on(world: &World, at: Position) -> Option<Entity> {
    let mut found: Vec<(u64, Entity)> = read::with::<Body>(world)
        .filter(|(e, _)| e.get::<Position>() == Some(&at))
        .filter(|(e, _)| is_lying(world, e.id()))
        .filter_map(|(e, _)| Some((e.get::<PersistId>()?.0, e.id())))
        .collect();
    found.sort_unstable();
    found.first().map(|&(_, e)| e)
}

/// The bed `who` lies in, if any.
pub fn bed_of(world: &World, grids: &crate::game::grid::Grids, who: Entity) -> super::life::Bed {
    use super::life::Bed;
    if !is_lying(world, who) {
        return Bed::No;
    }
    let tile = world
        .get::<Position>(who)
        .and_then(|at| grids.get(at.grid)?.level(at.z)?.tile_map.tile(at.x, at.y));
    match tile {
        Some(TileKind::Bunk) => Bed::Bunk,
        Some(TileKind::MedicalBed) => Bed::Medical,
        _ => Bed::No,
    }
}

/// Where the head of `who` points while they lie down; `None` for someone
/// up. In a bed it is on the pillow, at the back of the way the bed faces;
/// anywhere else to the east.
pub fn head_of(world: &World, grids: &crate::game::grid::Grids, who: Entity) -> Option<Heading> {
    if !is_lying(world, who) {
        return None;
    }
    let bed = world.get::<Position>(who).and_then(|at| {
        let map = &grids.get(at.grid)?.level(at.z)?.tile_map;
        let kind = map.tile(at.x, at.y)?;
        kind.is_lain_in().then(|| map.heading(at.x, at.y))
    });
    Some(bed.map_or(Heading::E, Heading::opposite))
}

/// Extra ticks a step of `who` waits while they lie (crawl).
pub fn crawl_ticks(world: &World, who: Entity) -> u16 {
    if world.get::<Lying>(who).is_none() {
        return 0;
    }
    world.resource::<Defs>().medical.lying_step_ticks
}

/// Whether the player, lying, may still do `command`: move (crawl), turn,
/// get up, handle what they carry, and treat themself.
pub fn allowed_lying(command: &PlayerCommand) -> bool {
    use PlayerCommand as C;
    match command {
        C::Move(_)
        | C::Face { .. }
        | C::Rest { .. }
        | C::PickUp { .. }
        | C::Drop { .. }
        | C::Place { .. }
        | C::MoveItem { .. }
        | C::SwapHands
        | C::ToggleInternals
        | C::ToggleHelmetSeal { .. }
        | C::TransferReagents { .. }
        | C::Fire { .. }
        | C::Wield
        | C::LoadAmmo { .. }
        | C::Unload { .. }
        | C::Reload
        | C::ToggleSuitRcs { .. }
        | C::SteerDrift { .. }
        | C::DebugHurt { .. }
        | C::DebugHeal => true,
        C::Treat { patient, .. } => patient.is_none(),
        _ => false,
    }
}
