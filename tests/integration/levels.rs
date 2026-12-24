//! Z-levels on the demo station (levels −1 to +1).
//!
//! - Phase 2: every system works on levels −1 and +1, not only on level 0.
//!   Those tests place the player or things on a level directly.
//! - Phase 3: moving between levels: the stairs, the ladder, falling, and
//!   crew paths across levels.
//! - Phase 4: air and light between levels, through the upper deck's hole.

use bevy_ecs::entity::Entity;
use starstrata::game::demo_levels::{LADDER, LOWER_DECK, STAIRWELL, UPPER_DECK_HOLE};
use starstrata::game::engine::GameEngine;
use starstrata::game::pathfinding::find_path_across;
use starstrata::game::world::{
    Decoration, Heading, MoveIntent, Path, PersistId, PlayerCommand, Position, TileKind, TileState,
    Underlay,
};
use starstrata::game::{ConstructionSite, GridId, SiteAction};
use starstrata::render::build_snapshot;

/// The demo scene with the player moved to `(x, y)` on level `z`, facing
/// `facing`.
fn demo_with_player_at(x: u16, y: u16, z: i16, facing: Heading) -> GameEngine {
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().expect("the demo has a player");
    *engine.ecs.get_mut::<Position>(player).unwrap() = Position::new(GridId::PRIMARY, x, y, z);
    *engine.ecs.get_mut::<Heading>(player).unwrap() = facing;
    engine
}

fn tile(engine: &GameEngine, x: u16, y: u16, z: i16) -> Option<TileKind> {
    engine
        .grids()
        .primary()
        .level(z)
        .and_then(|l| l.tile_map.tile(x, y))
}

#[test]
fn the_demo_station_has_three_levels() {
    let engine = GameEngine::new_demo_scene();
    let levels = &engine.grids().primary().levels;
    assert_eq!((levels.lowest(), levels.highest()), (-1, 1));
    let upper = &levels.get(1).unwrap().tile_map;
    assert_eq!(upper.underlay(), Underlay::Open);
    let (hx, hy) = UPPER_DECK_HOLE.min;
    assert_eq!(upper.tile(hx, hy), Some(TileKind::Open));
    // The deck has air at the start, like the base level.
    let air = levels.get(1).unwrap().atmos.mix(78, 83).pressure_pa();
    assert!(air > 90_000, "upper deck air {air} Pa");
}

#[test]
fn taking_up_a_floor_on_the_upper_deck_leaves_a_hole() {
    // Player on the upper deck, facing the floor at (79, 83).
    let mut engine = demo_with_player_at(78, 83, 1, Heading::E);
    let below = tile(&engine, 79, 83, 0);
    for _ in 0..2 {
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Deconstruct,
        });
        engine.tick();
        assert_eq!(engine.construction_sites_on(GridId::PRIMARY, 1).len(), 1);
        assert!(engine.construction_sites_on(GridId::PRIMARY, 0).is_empty());
        for _ in 0..25 {
            engine.tick();
        }
    }
    // Floor, then subfloor, came up: what is left is the Open underlay.
    assert_eq!(tile(&engine, 79, 83, 1), Some(TileKind::Open));
    // The level below is untouched.
    assert_eq!(tile(&engine, 79, 83, 0), below);
    // The refund landed in the player's hands.
    let player = engine.player().unwrap();
    let held = engine.carried_list(player).len();
    let outfit = starstrata::game::Defs::builtin()
        .outfit(starstrata::game::defs::Who::Player, None)
        .map_or(0, |o| o.worn.len());
    assert!(held > outfit, "something was refunded into the hands");
}

#[test]
fn items_are_picked_up_only_on_the_players_level() {
    // Player on the lower deck at (80, 95), facing east.
    let mut engine = demo_with_player_at(80, 95, -1, Heading::E);
    let spawn = |engine: &mut GameEngine, z: i16| {
        let item = engine.defs().new_item(1, 1);
        let e = engine.spawn_with_id((Position::new(GridId::PRIMARY, 81, 95, z), item));
        engine.ecs.get::<PersistId>(e).unwrap().0
    };
    let above = spawn(&mut engine, 0);
    let here = spawn(&mut engine, -1);
    let on_floor = |engine: &mut GameEngine, id: u64| {
        engine
            .ecs
            .query::<(&PersistId, &Position)>()
            .iter(&engine.ecs)
            .any(|(p, _)| p.0 == id)
    };
    // The item on level 0, at the same (x, y), is out of reach.
    engine.enqueue(PlayerCommand::PickUp {
        item: above,
        count: 1,
    });
    engine.tick();
    assert!(on_floor(&mut engine, above));
    engine.enqueue(PlayerCommand::PickUp {
        item: here,
        count: 1,
    });
    engine.tick();
    assert!(!on_floor(&mut engine, here), "picked up from its own level");
}

#[test]
fn air_escapes_only_from_the_breached_level() {
    let mut engine = GameEngine::new_demo_scene();
    // Breach the lower deck's east wall, far from the ladder, into space.
    let wall = (LOWER_DECK.max.0, 98);
    let lower = engine.grids_mut().primary_mut().level_mut(-1).unwrap();
    lower
        .tile_map
        .set_tile(wall.0, wall.1, TileKind::Floor)
        .unwrap();
    let pressure = |engine: &GameEngine, z: i16| {
        let level = engine.grids().primary().level(z).unwrap();
        level.atmos.mix(wall.0 - 1, wall.1).pressure_pa()
    };
    let level0_before = pressure(&engine, 0);
    for _ in 0..60 {
        engine.tick();
    }
    let vented = pressure(&engine, -1);
    assert!(
        vented + 10_000 < level0_before,
        "the lower deck vents: {vented} Pa"
    );
    assert_eq!(pressure(&engine, 0), level0_before, "level 0 is untouched");
}

#[test]
fn power_and_light_stay_on_their_level() {
    let mut engine = GameEngine::new_demo_scene();
    // A reactor, a cable and a lamp on the lower deck.
    {
        let lower = engine.grids_mut().primary_mut().level_mut(-1).unwrap();
        lower
            .tile_map
            .lay(78, 95, starstrata::game::world::SubfloorKind::Cable)
            .unwrap();
        lower.tile_map.set_tile(79, 95, TileKind::Lamp).unwrap();
    }
    engine.spawn_with_id((
        Position::new(GridId::PRIMARY, 76, 95, -1),
        Decoration { kind: 1 },
    ));
    let level0_powered = engine
        .grids()
        .primary()
        .level(0)
        .unwrap()
        .power
        .powered
        .clone();
    engine.tick();
    let lower = engine.grids().primary().level(-1).unwrap();
    assert!(
        lower.power.powered.contains(&(79, 95)),
        "the lamp is powered"
    );
    assert!(lower.light.light(79, 95).level > 0, "and lights the deck");
    let base = engine.grids().primary().level(0).unwrap();
    assert_eq!(base.power.powered, level0_powered);
}

#[test]
fn crew_paths_stay_on_their_level_and_never_cross_open() {
    let engine = GameEngine::new_demo_scene();
    let on = |x, y, z| Position::new(GridId::PRIMARY, x, y, z);
    let path = find_path_across(
        engine.grids(),
        engine.defs(),
        on(76, 95, -1),
        on(LADDER.0, LADDER.1, -1),
    )
    .expect("the lower deck is one room");
    assert!(path.iter().all(|p| p.z == -1));
    // Across the upper deck, around the hole.
    let hole = UPPER_DECK_HOLE;
    let (y, from, to) = (hole.min.1, hole.min.0 - 1, hole.max.0 + 1);
    let path = find_path_across(engine.grids(), engine.defs(), on(from, y, 1), on(to, y, 1))
        .expect("there is a way round the hole");
    for step in &path {
        assert_eq!(step.z, 1);
        assert_ne!(tile(&engine, step.x, step.y, 1), Some(TileKind::Open));
    }
    assert!(
        path.len() > usize::from(to - from),
        "it goes round, not across"
    );
}

#[test]
fn the_view_follows_the_players_level() {
    let engine = demo_with_player_at(78, 83, 1, Heading::S);
    let snapshot = build_snapshot(&engine);
    assert_eq!(snapshot.level, 1);
    let (hx, hy) = UPPER_DECK_HOLE.min;
    let idx = usize::from(hy) * snapshot.width as usize + usize::from(hx);
    assert_eq!(snapshot.tiles[idx], TileKind::Open);
    // Only the player and the lounge's wall lights are drawn: the crew are
    // on level 0.
    let lights = engine
        .grids()
        .primary()
        .level(1)
        .unwrap()
        .tile_map
        .fixtures()
        .len();
    assert_eq!(snapshot.entities.len(), 1 + lights);
    let look = engine.look_at(hx, hy).expect("on the map");
    assert_eq!((look.z, look.tile), (1, TileKind::Open));
}

// ---- Phase 3: moving between levels ----

fn player_at(engine: &GameEngine) -> Position {
    engine.player_position().expect("the demo has a player")
}

/// The player's `command`, then the wait after a step (crew pace) waited
/// out.
fn step(engine: &mut GameEngine, command: PlayerCommand) {
    engine.enqueue(command);
    engine.tick();
    let player = engine.player().expect("the demo has a player");
    for _ in 0..10 {
        let waiting = engine
            .ecs
            .get::<starstrata::game::world::StepCooldown>(player)
            .is_some_and(|c| c.0 > 0);
        if !waiting {
            break;
        }
        engine.tick();
    }
}

#[test]
fn the_player_walks_up_the_stairs_and_drops_back_down_the_stairwell() {
    let (sx, sy) = STAIRWELL;
    // On the stairs, which climb north.
    let mut engine = demo_with_player_at(sx, sy, 0, Heading::N);
    step(&mut engine, PlayerCommand::Move(MoveIntent::up()));
    assert_eq!(
        player_at(&engine),
        Position::new(GridId::PRIMARY, sx, sy - 1, 1),
        "up on the landing"
    );
    // Back south from the landing: straight down onto the stairs.
    step(&mut engine, PlayerCommand::Move(MoveIntent::down()));
    assert_eq!(
        player_at(&engine),
        Position::new(GridId::PRIMARY, sx, sy, 0)
    );
    // Walking off the stairs downhill stays on level 0.
    step(&mut engine, PlayerCommand::Move(MoveIntent::down()));
    assert_eq!(
        player_at(&engine),
        Position::new(GridId::PRIMARY, sx, sy + 1, 0)
    );
}

#[test]
fn the_player_climbs_the_ladder_both_ways_and_the_menu_offers_it() {
    let (lx, ly) = LADDER;
    let mut engine = demo_with_player_at(lx, ly, 0, Heading::S);
    let look = engine.look_at(lx, ly).unwrap();
    assert_eq!(look.climb, (false, true), "the top end only goes down");
    // Climbing up from the top end goes nowhere.
    step(&mut engine, PlayerCommand::Climb { up: true });
    assert_eq!(player_at(&engine).z, 0);
    step(&mut engine, PlayerCommand::Climb { up: false });
    assert_eq!(
        player_at(&engine),
        Position::new(GridId::PRIMARY, lx, ly, -1)
    );
    let look = engine.look_at(lx, ly).unwrap();
    assert_eq!(look.climb, (true, false));
    let menu = starstrata::render::mouse::ContextMenu::open(&look, (0, 0), &[]);
    assert!(menu.rows.iter().any(|(label, _)| label == "Climb up"));
    step(&mut engine, PlayerCommand::Climb { up: true });
    assert_eq!(
        player_at(&engine),
        Position::new(GridId::PRIMARY, lx, ly, 0)
    );
}

#[test]
fn items_dropped_into_the_hole_fall_to_the_level_below() {
    let mut engine = GameEngine::new_demo_scene();
    let (hx, hy) = UPPER_DECK_HOLE.min;
    let item = engine.defs().new_item(1, 1);
    let e = engine.spawn_with_id((Position::new(GridId::PRIMARY, hx, hy, 1), item));
    engine.tick();
    assert_eq!(
        *engine.ecs.get::<Position>(e).unwrap(),
        Position::new(GridId::PRIMARY, hx, hy, 0)
    );
}

#[test]
fn crew_paths_use_the_ladder_and_the_stairs() {
    let engine = GameEngine::new_demo_scene();
    let on = |x, y, z| Position::new(GridId::PRIMARY, x, y, z);
    let (lx, ly) = LADDER;
    // From the lower deck up into engineering: by the ladder.
    let path = find_path_across(
        engine.grids(),
        engine.defs(),
        on(76, 95, -1),
        on(lx + 3, ly - 1, 0),
    )
    .expect("the ladder joins the lower deck to engineering");
    let up = path.iter().position(|p| p.z == 0).expect("reaches level 0");
    assert_eq!(path[up], on(lx, ly, 0), "it goes up the ladder");
    // From the crew quarters up to the upper deck: by the stairs.
    let (sx, sy) = STAIRWELL;
    let path = find_path_across(
        engine.grids(),
        engine.defs(),
        on(sx, sy + 1, 0),
        on(80, 80, 1),
    )
    .expect("the stairs join the quarters to the upper deck");
    let up = path
        .iter()
        .position(|p| p.z == 1)
        .expect("reaches level +1");
    assert_eq!(path[up - 1], on(sx, sy, 0), "from the stairs");
    assert_eq!(path[up], on(sx, sy - 1, 1), "to their landing");
    // Never through the hole or onto the stairwell.
    for step in &path {
        assert_ne!(tile(&engine, step.x, step.y, step.z), Some(TileKind::Open));
    }
}

#[test]
fn a_crew_member_walks_a_path_up_the_ladder() {
    let mut engine = GameEngine::new_demo_scene();
    let (lx, ly) = LADDER;
    let crew = engine
        .ecs
        .query::<(bevy_ecs::entity::Entity, &Path)>()
        .iter(&engine.ecs)
        .map(|(e, _)| e)
        .next()
        .expect("the demo has crew");
    let start = Position::new(GridId::PRIMARY, lx + 3, ly - 2, -1);
    let goal = Position::new(GridId::PRIMARY, lx, ly - 2, 0);
    *engine.ecs.get_mut::<Position>(crew).unwrap() = start;
    let path = find_path_across(engine.grids(), engine.defs(), start, goal).unwrap();
    engine.ecs.get_mut::<Path>(crew).unwrap().0 = path;
    let mut reached = false;
    for _ in 0..200 {
        engine.tick();
        if *engine.ecs.get::<Position>(crew).unwrap() == goal {
            reached = true;
            break;
        }
    }
    assert!(reached, "the crew member climbed up and walked on");
}

#[test]
fn the_snapshot_draws_each_ladder_end_by_what_it_joins() {
    use starstrata::render::LadderLook;
    let (lx, ly) = LADDER;
    let engine = demo_with_player_at(lx, ly, 0, Heading::S);
    let snapshot = build_snapshot(&engine);
    assert_eq!(
        snapshot.ladder_look_at(u32::from(lx), u32::from(ly)),
        LadderLook::Down
    );
    let engine = demo_with_player_at(lx, ly, -1, Heading::S);
    let snapshot = build_snapshot(&engine);
    assert_eq!(
        snapshot.ladder_look_at(u32::from(lx), u32::from(ly)),
        LadderLook::Up
    );
}

// ---- Phase 4: air and light between levels ----

#[test]
fn a_breach_below_drains_the_upper_deck_through_its_hole() {
    let mut engine = GameEngine::new_demo_scene();
    // Breach the crew quarters' north hull on level 0.
    engine
        .grids_mut()
        .primary_mut()
        .level_mut(0)
        .unwrap()
        .tile_map
        .set_tile(86, 78, TileKind::Floor)
        .unwrap();
    // The upper deck at its hole, and at a corner far from it.
    let (hx, hy) = UPPER_DECK_HOLE.min;
    let upper = |engine: &GameEngine, x, y| {
        let level = engine.grids().primary().level(1).unwrap();
        level.atmos.mix(x, y).pressure_pa()
    };
    let lower_deck = |engine: &GameEngine| {
        let level = engine.grids().primary().level(-1).unwrap();
        level.atmos.mix(81, 95).pressure_pa()
    };
    let (upper_before, lower_before) = (upper(&engine, hx, hy), lower_deck(&engine));
    for _ in 0..300 {
        engine.tick();
    }
    // The quarters vent slowly (a big room), and the deck follows them
    // through the hole, from the hole outward.
    let (at_hole, corner) = (upper(&engine, hx, hy), upper(&engine, 74, 86));
    assert!(at_hole < upper_before, "the deck vents down its hole");
    assert!(
        at_hole < corner,
        "starting at the hole: {at_hole} < {corner}"
    );
    // The lower deck is under engineering, sealed off from the quarters.
    assert_eq!(lower_deck(&engine), lower_before);
}

#[test]
fn the_player_under_the_hole_lights_the_deck_above() {
    let (hx, hy) = UPPER_DECK_HOLE.min;
    let mut engine = demo_with_player_at(hx, hy + 5, 0, Heading::N);
    // Every wall light switched off, so only the player lights the hole.
    for z in [0, 1] {
        let map = &mut engine
            .grids_mut()
            .primary_mut()
            .level_mut(z)
            .unwrap()
            .tile_map;
        let lights: Vec<_> = map.fixtures().keys().copied().collect();
        for at in lights {
            let mut light = map.fixture(at).unwrap();
            light.on = false;
            map.set_fixture(at, Some(light)).unwrap();
        }
    }
    engine.tick();
    let light = |engine: &GameEngine, x, y, z| {
        engine
            .grids()
            .primary()
            .level(z)
            .unwrap()
            .light
            .light(x, y)
            .level
    };
    // Four tiles from the hole's south row (hy + 1): too far to reach up.
    assert_eq!(light(&engine, hx, hy + 1, 1), 0);
    *engine
        .ecs
        .get_mut::<Position>(engine.player().unwrap())
        .unwrap() = Position::new(GridId::PRIMARY, hx, hy + 1, 0);
    engine.tick();
    // Right under the hole: 5 on level 0, 4 just above, 3 one tile on.
    assert_eq!(light(&engine, hx, hy + 1, 0), 5);
    assert_eq!(light(&engine, hx, hy + 1, 1), 4);
    assert_eq!(light(&engine, hx, hy + 2, 1), 3);
}

// ---- Doors and work across levels ----

/// The demo scene with a closed door on the stairs' landing, `(84, 84)` on
/// level +1.
fn demo_with_door_on_landing() -> (GameEngine, Position) {
    let mut engine = GameEngine::new_demo_scene();
    let (sx, sy) = STAIRWELL;
    let door = Position::new(GridId::PRIMARY, sx, sy - 1, 1);
    let level = engine.grids_mut().get_mut(GridId::PRIMARY).unwrap();
    let map = &mut level.level_mut(1).unwrap().tile_map;
    map.set_tile(door.x, door.y, TileKind::Door).unwrap();
    (engine, door)
}

fn door_open(engine: &GameEngine, door: Position) -> bool {
    let map = &engine.grids().primary().level(door.z).unwrap().tile_map;
    map.state(door.x, door.y) == Some(TileState::Door { open: true })
}

/// The demo's first crew member, sent from `start` along a path to `goal`.
fn crew_walking(engine: &mut GameEngine, start: Position, goal: Position) -> Entity {
    let crew = engine
        .ecs
        .query::<(Entity, &Path)>()
        .iter(&engine.ecs)
        .map(|(e, _)| e)
        .next()
        .expect("the demo has crew");
    *engine.ecs.get_mut::<Position>(crew).unwrap() = start;
    // Only this path moves them: no routine sends them elsewhere.
    engine
        .ecs
        .entity_mut(crew)
        .remove::<starstrata::game::world::Routine>();
    let path = find_path_across(engine.grids(), engine.defs(), start, goal).unwrap();
    engine.ecs.get_mut::<Path>(crew).unwrap().0 = path;
    crew
}

#[test]
fn walking_up_the_stairs_into_a_closed_door_opens_it_first() {
    let (sx, sy) = STAIRWELL;
    let (mut engine, door) = demo_with_door_on_landing();
    let player = engine.player().unwrap();
    *engine.ecs.get_mut::<Position>(player).unwrap() = Position::new(GridId::PRIMARY, sx, sy, 0);
    *engine.ecs.get_mut::<Heading>(player).unwrap() = Heading::N;
    engine.enqueue_move(MoveIntent::up());
    engine.tick();
    assert_eq!(player_at(&engine).z, 0, "still on the stairs");
    assert!(door_open(&engine, door), "the step opened the door");
    engine.enqueue_move(MoveIntent::up());
    engine.tick();
    assert_eq!(player_at(&engine), door, "then walks through");
}

#[test]
fn crew_open_a_closed_door_at_the_top_of_the_stairs_and_close_it_behind() {
    let (sx, sy) = STAIRWELL;
    let (mut engine, door) = demo_with_door_on_landing();
    let goal = Position::new(GridId::PRIMARY, sx, sy - 2, 1);
    let crew = crew_walking(
        &mut engine,
        Position::new(GridId::PRIMARY, sx, sy + 1, 0),
        goal,
    );
    let mut through = false;
    for _ in 0..200 {
        engine.tick();
        let at = *engine.ecs.get::<Position>(crew).unwrap();
        if at == door {
            assert!(door_open(&engine, door), "never inside a closed door");
            through = true;
        }
        if at == goal && !door_open(&engine, door) {
            break;
        }
    }
    assert!(through, "the crew member went through the door");
    assert_eq!(*engine.ecs.get::<Position>(crew).unwrap(), goal);
    assert!(!door_open(&engine, door), "and closed it behind");
}

#[test]
fn crew_close_a_door_left_on_the_level_above() {
    let (sx, sy) = STAIRWELL;
    let (mut engine, door) = demo_with_door_on_landing();
    let below = (sx, sy - 1);
    let state_below = |engine: &GameEngine| {
        let map = &engine.grids().primary().level(0).unwrap().tile_map;
        (map.tile(below.0, below.1), map.state(below.0, below.1))
    };
    let before = state_below(&engine);
    // From above the landing down to the quarters: through the door, then
    // straight down the stairs whose landing it is.
    let goal = Position::new(GridId::PRIMARY, sx, sy + 1, 0);
    let crew = crew_walking(
        &mut engine,
        Position::new(GridId::PRIMARY, sx, sy - 2, 1),
        goal,
    );
    let path = engine.ecs.get::<Path>(crew).unwrap().0.clone();
    assert_eq!(path[0], door, "through the door");
    assert_eq!(path[1].z, 0, "then down the stairs");
    for _ in 0..200 {
        engine.tick();
        if *engine.ecs.get::<Position>(crew).unwrap() == goal && !door_open(&engine, door) {
            break;
        }
    }
    assert_eq!(*engine.ecs.get::<Position>(crew).unwrap(), goal);
    assert!(!door_open(&engine, door), "the door above is closed");
    assert_eq!(state_below(&engine), before, "level 0 is untouched");
}

#[test]
fn work_goes_on_only_from_the_sites_own_level() {
    // Start taking up the upper deck's floor at (79, 83).
    let mut engine = demo_with_player_at(78, 83, 1, Heading::E);
    engine.enqueue(PlayerCommand::PlaceSite {
        action: SiteAction::Deconstruct,
    });
    engine.tick();
    let progress = |engine: &mut GameEngine, z: i16| {
        engine
            .construction_sites_on(GridId::PRIMARY, z)
            .into_iter()
            .find(|s| (s.0, s.1) == (79, 83))
            .map(|s| s.3)
    };
    let upper = progress(&mut engine, 1).expect("the site is placed");
    // A site at the same tile one level down, and the player there.
    engine.spawn_with_id((
        Position::new(GridId::PRIMARY, 79, 83, 0),
        ConstructionSite {
            action: SiteAction::Deconstruct,
            progress: 0,
        },
    ));
    let player = engine.player().unwrap();
    *engine.ecs.get_mut::<Position>(player).unwrap() = Position::new(GridId::PRIMARY, 78, 83, 0);
    for _ in 0..3 {
        engine.tick();
    }
    assert_eq!(progress(&mut engine, 0), Some(0), "not the site below");
    assert_eq!(progress(&mut engine, 1), Some(upper), "nor the one above");
    assert!(engine.player_action().is_none());
}
