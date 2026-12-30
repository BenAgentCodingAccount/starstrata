//! Taking a ship's controls with nobody possessed: a crew member stands at
//! the helm for the player, who flies through them.
//!
//! They are there by an order ([`PawnOrder::Fly`]) that is never done, so
//! they stay past their shift, and pilot as anyone does
//! ([`crate::game::world::Piloting`]). It ends when the player hands the
//! controls back ([`crate::game::GameEngine::hand_back_controls`]), or with
//! them down, broken down, in air that hurts them ([`lose`]), or without a
//! helm or a way to it ([`mind`]).

use bevy_ecs::prelude::*;

use crate::game::activity::other as news;
use crate::game::engine::PossessedActor;
use crate::game::grid::Grids;
use crate::game::medical::is_downed;
use crate::game::mood::breakdown::is_broken;
use crate::game::pawn_orders::{OrderQueue, PawnOrder};
use crate::game::read;
use crate::game::world::{Path, Piloting, Position, TileKind};

/// Who stands at a helm for the player, or is on their way to it: whoever
/// has a [`PawnOrder::Fly`] as their first order. Not saved: a load finds
/// them by it ([`restore`]).
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Controls(pub Option<Entity>);

/// Why the player loses the controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lost {
    Down,
    BrokenDown,
    BadAir,
    NoHelm,
    NoWay,
}

impl Lost {
    fn words(self) -> &'static str {
        match self {
            Self::Down => "is down: the helm is unmanned",
            Self::BrokenDown => "broke down and left the helm",
            Self::BadAir => "left the helm: the air is bad",
            Self::NoHelm => "has no helm left to stand at",
            Self::NoWay => "can't get to the helm",
        }
    }
}

/// Who holds the controls for the player, at the helm or on their way.
pub(crate) fn holder(world: &World) -> Option<Entity> {
    world.get_resource::<Controls>()?.0
}

/// Who the player flies through: the possessed person, else whoever holds
/// the controls for them, while they are at a helm.
pub(crate) fn pilot(world: &World) -> Option<Entity> {
    let possessed = world.get_resource::<PossessedActor>().and_then(|p| p.0);
    let who = possessed.or_else(|| holder(world))?;
    world.get::<Piloting>(who).map(|_| who)
}

/// Whether what `who`'s commands come to is the player's own doing.
pub(crate) fn acts_for_player(world: &World, who: Entity) -> bool {
    let possessed = world.get_resource::<PossessedActor>().and_then(|p| p.0);
    possessed == Some(who) || holder(world) == Some(who)
}

/// The helm `who` is ordered to.
fn ordered_to(world: &World, who: Entity) -> Option<Position> {
    match world.get::<OrderQueue>(who)?.orders.front()? {
        PawnOrder::Fly(at) => Some(*at),
        _ => None,
    }
}

/// Whether a helm is at `at`.
pub(crate) fn is_helm(grids: &Grids, at: Position) -> bool {
    let level = grids.get(at.grid).and_then(|g| g.level(at.z));
    level.and_then(|l| l.tile_map.tile(at.x, at.y)) == Some(TileKind::Helm)
}

/// Whether `who` flies from the helm at `at`.
pub(crate) fn is_at(world: &World, who: Entity, at: Position) -> bool {
    let piloting = world.get::<Piloting>(who);
    piloting.is_some_and(|p| (p.grid, p.z, p.helm) == (at.grid, at.z, at.xy()))
}

/// Who flies from the helm at `at`, by the lowest `PersistId`.
pub(crate) fn at_helm(world: &World, at: Position) -> Option<Entity> {
    read::with::<Piloting>(world)
        .map(|(e, _)| e.id())
        .filter(|&who| is_at(world, who, at))
        .min_by_key(|&who| {
            world
                .get::<crate::game::world::PersistId>(who)
                .map(|id| id.0)
        })
}

/// Take the controls away when whoever holds them can't, or no longer has
/// the order. Before anyone's orders are carried out.
pub(crate) fn mind(world: &mut World, grids: &Grids) {
    let Some(who) = holder(world) else {
        return;
    };
    if world.get_entity(who).is_none() {
        world.insert_resource(Controls(None));
        return;
    }
    let lost = match ordered_to(world, who) {
        _ if is_downed(world, who) => Lost::Down,
        _ if is_broken(world, who) => Lost::BrokenDown,
        Some(at) if is_helm(grids, at) => return,
        Some(_) => Lost::NoHelm,
        None => Lost::NoWay,
    };
    lose(world, who, lost);
}

/// `who` holds the controls no longer, and the player is told why.
pub(crate) fn lose(world: &mut World, who: Entity, why: Lost) {
    world.insert_resource(Controls(None));
    let ordered = ordered_to(world, who).is_some();
    let mut person = world.entity_mut(who);
    person.remove::<Piloting>();
    if ordered {
        person.remove::<OrderQueue>();
        if let Some(mut path) = person.get_mut::<Path>() {
            path.0.clear();
        }
    }
    news::left_helm(world, who, why.words());
}

/// Find who held the controls in a game just loaded.
pub(crate) fn restore(world: &mut World) {
    let held = read::with::<OrderQueue>(world).map(|(e, _)| e.id());
    let held = held.filter(|&who| ordered_to(world, who).is_some());
    let held = held.min_by_key(|&who| {
        world
            .get::<crate::game::world::PersistId>(who)
            .map(|id| id.0)
    });
    world.insert_resource(Controls(held));
}
