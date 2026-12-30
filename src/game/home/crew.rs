//! Who lives on the station at the start.

use crate::game::routine::{CrewRole, Station};
use crate::game::scene::spawn_crew;
use crate::game::world::Position;
use crate::game::GameEngine;

/// Where the game starts: in the core, by the one it starts in.
const START: (u16, u16) = (90, 94);

/// One of the crew for every routine there is for this station, each at
/// their bunk. The game starts in the Assistant, in the core: the first of
/// them, who so keeps the day shift.
pub(super) fn move_in(engine: &mut GameEngine) {
    let routines = engine.defs().routines.clone();
    let all = (0u8..).zip(routines);
    let mut ours: Vec<_> = all.filter(|(_, r)| r.station == Station::Home).collect();
    ours.sort_by_key(|(_, r)| r.role != CrewRole::Assistant);
    let mut player = None;
    for (index, routine) in ours {
        let played = player.is_none();
        let at = match played {
            true => Position::primary(START.0, START.1),
            false => routine.home.position(),
        };
        let who = spawn_crew(&mut engine.ecs, at, routine.role, index, played);
        if played {
            player = Some(who);
        }
    }
    engine.set_player(player.expect("routines for this station"));
}
