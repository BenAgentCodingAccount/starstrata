//! Opening and shutting, sealing and unsealing, switching on and off: the
//! one rule for a tile that has two ways to be, whoever or whatever does it.

use bevy_ecs::world::World;

use crate::game::systems::{person_at, push_items_off};
use crate::game::world::{Position, TileKind, TileMap, TileState};

/// Whether the tile at `(x, y)` is on: a door open, an airlock unsealed, a
/// machine running (as one is that nobody switched).
pub fn is_on(map: &TileMap, x: u16, y: u16) -> bool {
    match map.state(x, y) {
        Some(TileState::Door { open }) => open,
        Some(TileState::Airlock { sealed }) => !sealed,
        Some(TileState::Machine { on } | TileState::Working { on }) => on,
        None => !matches!(
            map.tile(x, y),
            Some(TileKind::Door | TileKind::Airlock | TileKind::SignalSwitch)
        ),
    }
}

/// Turn the tile at `at`, on `map`, `on` or off. A door with a person in it
/// stays open and an airlock unsealed; items in the way are pushed out.
/// What has no such ways to be stays as it is. Returns whether it is as
/// asked.
pub(crate) fn turn(world: &mut World, map: &mut TileMap, at: Position, on: bool) -> bool {
    let (x, y) = at.xy();
    if is_on(map, x, y) == on {
        return true;
    }
    let state = match map.tile(x, y) {
        Some(TileKind::Door) => TileState::Door { open: on },
        Some(TileKind::Airlock) => TileState::Airlock { sealed: !on },
        // Their own system says when they work.
        Some(TileKind::MorgueDrawers | TileKind::Incinerator | TileKind::EjectionChute) => {
            return false
        }
        Some(_) => TileState::Machine { on },
        None => return false,
    };
    let shuts = !on && !matches!(state, TileState::Machine { .. });
    if shuts && person_at(world, at) {
        return false;
    }
    let _ = map.set_state(x, y, state);
    if shuts {
        push_items_off(world, at, map);
    }
    true
}
