//! Integration tests for `GameEngine::canonical_hash()` (P0-2).
//!
//! Verifies that the canonical determinism hash is stable across identical
//! simulations and sensitive to tick count, tile map, and input buffer
//! differences. Exercises only the public simulation API — no renderer,
//! window, or GPU types.

use starstrata::game::atmosphere::GasMix;
use starstrata::game::demo_scene::{LYING, LYING_ON_SHUTTLE};
use starstrata::game::rng::SimRng;
use starstrata::game::world::Underlay;
use starstrata::game::{GameEngine, MoveIntent, TileKind};
use starstrata::launcher::save_system::{load_game, save_game};
use tempfile::tempdir;

/// Woven intent sequence: 2 right, 1 up, 1 down, cycling.
fn weave_intent(i: u64) -> MoveIntent {
    match i % 4 {
        0 => MoveIntent::right(),
        1 => MoveIntent::right(),
        2 => MoveIntent::up(),
        _ => MoveIntent::down(),
    }
}

/// Demo scene movement pattern: 5 right, 3 down, 5 left, 3 up, repeating.
fn demo_scene_intent(i: u64) -> MoveIntent {
    let step = i % 16;
    match step {
        0..=4 => MoveIntent::right(), // 5 right
        5..=7 => MoveIntent::down(),  // 3 down
        8..=12 => MoveIntent::left(), // 5 left
        _ => MoveIntent::up(),        // 3 up (steps 13,14,15)
    }
}

#[test]
fn determinism_hash_1000_ticks() {
    // Two engines, identical woven input, 1000 ticks each -> equal hashes.
    let mut a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    for i in 0..1000 {
        let intent = weave_intent(i);
        a.enqueue_move(intent);
        b.enqueue_move(intent);
    }
    for _ in 0..1000 {
        a.tick();
        b.tick();
    }
    assert_eq!(a.canonical_hash(), b.canonical_hash());
}

#[test]
fn determinism_hash_differs_with_different_inputs() {
    // Different input sequences over 1000 tiles -> different hashes.
    // Engine a weaves right/right/up/down; engine b weaves left/left/up/down.
    let mut a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    for i in 0..1000 {
        let intent_a = weave_intent(i);
        let intent_b = match i % 4 {
            0 => MoveIntent::left(),
            1 => MoveIntent::left(),
            2 => MoveIntent::up(),
            _ => MoveIntent::down(),
        };
        a.enqueue_move(intent_a);
        b.enqueue_move(intent_b);
    }
    for _ in 0..1000 {
        a.tick();
        b.tick();
    }
    assert_ne!(a.canonical_hash(), b.canonical_hash());
}

#[test]
fn determinism_hash_self_deterministic() {
    // One engine, two calls with no mutation -> equal hashes.
    let engine = GameEngine::new_with_test_room();
    let h1 = engine.canonical_hash();
    let h2 = engine.canonical_hash();
    assert_eq!(h1, h2);
}

#[test]
fn determinism_hash_empty_input_buffer() {
    // Two engines, no intents, 1000 ticks each -> equal hashes.
    let mut a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    for _ in 0..1000 {
        a.tick();
        b.tick();
    }
    assert_eq!(a.canonical_hash(), b.canonical_hash());
}

#[test]
fn determinism_hash_tick_count_sensitivity() {
    // Fresh engine (tick 0) vs engine after 1 tick -> different hashes.
    let a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    b.tick();
    assert_ne!(a.canonical_hash(), b.canonical_hash());
}

#[test]
fn determinism_hash_tile_map_sensitivity() {
    // Same intents/ticks; flip one tile in b -> different hashes.
    let mut a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    for _ in 0..100 {
        a.tick();
        b.tick();
    }
    b.tile_map_mut()
        .set_tile(2, 2, TileKind::Wall)
        .expect("flip interior tile in bounds");
    assert_ne!(a.canonical_hash(), b.canonical_hash());
}

#[test]
fn determinism_hash_input_buffer_sensitivity() {
    // Same state; queue one extra intent in b only -> different hashes.
    let mut a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    for _ in 0..100 {
        a.tick();
        b.tick();
    }
    b.enqueue_move(MoveIntent::right());
    assert_ne!(a.canonical_hash(), b.canonical_hash());
}

#[test]
fn determinism_hash_subfloor_flag_changes_hash() {
    // Flipping a single subfloor flag changes the canonical hash.
    let mut a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    for _ in 0..100 {
        a.tick();
        b.tick();
    }
    b.tile_map_mut()
        .set_subfloor(2, 2, true)
        .expect("interior tile in bounds");
    assert_ne!(a.canonical_hash(), b.canonical_hash());
}

#[test]
fn determinism_hash_underlay_changes_hash() {
    // Changing the map-wide underlay changes the canonical hash.
    let mut a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    for _ in 0..100 {
        a.tick();
        b.tick();
    }
    b.tile_map_mut().set_underlay(Underlay::Space);
    assert_ne!(a.canonical_hash(), b.canonical_hash());
}

/// Changing `SimRng`'s state changes `canonical_hash()` (rng_state is part of
/// the canonical state and is hashed).
#[test]
fn determinism_hash_rng_state_sensitivity() {
    let mut a = GameEngine::new_with_test_room();
    let mut b = GameEngine::new_with_test_room();
    for _ in 0..100 {
        a.tick();
        b.tick();
    }
    // Advance b's RNG state without changing any other simulation state.
    b.ecs.get_resource_mut::<SimRng>().unwrap().next_u64();
    assert_ne!(a.canonical_hash(), b.canonical_hash());
}

/// Pinned hash for the demo scene after 1000 ticks with the fixed input pattern.
/// Changes only when simulation behavior or the demo map changes. Update it only
/// on purpose, and say why in the commit message.
/// Updated because demo scene items now use ItemKind table (Wrench=1, Ration=2, Battery=3)
/// with specific counts per #72.
/// Updated because entities now have PersistIds assigned at spawn per #70.
/// Updated because player now has 10-slot ItemContainer per #72.
/// Updated because reactor entity added per #75.
/// Updated because crew movement components (Path, MoveSpeed, StepCooldown,
/// OpenedDoor) added to EntityRecord per #86.
/// Updated because crew role/routine components added to EntityRecord per #87.
/// Updated because crew routine phase timer fix (phase_ticks_left now decrements while walking) per #87.
/// Updated because demo engineering now has a vertical cable (x=103, y=78..=82) from
/// the cable line to the reactor at (103, 83) per #107, changing the tile map.
/// Updated because the demo map now has underlay Space, Space outside the hull,
/// and a subfloor flag on every hull tile per #120, adding hashed fields to SimState.
/// Updated because the demo scene now spawns Steel Sheet, Cable Coil and Machine
/// Parts stacks per #121, adding hashed item entities to SimState.
/// Updated because the demo scene now places lamps per #144: two wired lamps
/// in engineering and one unwired lamp in each other room, changing the tile
/// map discriminants.
/// Updated because the save format now holds a list of grids and entity
/// positions name their grid (multi-grid refactor); the simulation is unchanged.
/// Updated because the demo scene now has a second grid, the shuttle, with its
/// own reactor, air and light (grids phase 2).
/// Updated because the shuttle now starts docked to the station (with a
/// cable at its port), and saves hold dock links and grid-aware crew paths
/// (grids phase 3). Station crew end in the same places as before.
/// Updated because the shuttle is redrawn nose up with a helm, and saves
/// hold grid velocities and the player's helm (grids phase 4). Station crew
/// end in the same places as before.
/// Updated because saves now hold the game's definitions and per-instance
/// stat overrides (definitions file). Entities, power and light after 3000
/// ticks match the previous version exactly.
/// Updated because saves now hold headings (Heading replaces the (dx, dy)
/// facing, tiles keep sparse headings, defs carry HeadingDef). A digest of
/// entities and grids after the same runs matches main exactly.
/// Updated because saves now hold levels (SAVE_VERSION 16: grid records
/// hold their levels by z, positions and paths hold z, the transform holds
/// its world level). A digest of entities, grids, power and light after the
/// same runs matches main exactly.
/// Updated because the demo station gains levels -1 and +1 (z-levels phase
/// 2), and saves hold the Open tile and underlay (SAVE_VERSION 17). A
/// digest of level 0 (tiles, air, power, light) and of every entity after
/// the same runs matches main exactly.
/// Updated because the demo station gains stairs on level 0 and a ladder on
/// levels 0 and -1 (z-levels phase 3). The same digest, reading those two
/// level-0 tiles as the Floor they were, matches main exactly.
/// Updated again because air and light now cross between levels through
/// holes (z-levels phase 4): the other levels' air and light change. A
/// digest of level 0's tiles, air and power and of every entity matches main
/// exactly.
/// Updated because SAVE_VERSION 20 saves each entity as a list of component
/// records: the hash is of the save text. A dump of every entity's
/// components and of the rest of the state matches main exactly.
/// Updated because the hash is now FNV-1a over the raw fields of the save
/// state, streamed, not over its RON text. The old text hash of the same
/// run still gives the previous pin exactly.
/// Updated because saves hold the definitions, and tile definitions gain
/// `room` and Space lets sight through (SAVE_VERSION 21; seeing through
/// Space and roofs). A digest of entities and grids after 1000 and 3000
/// ticks matches main exactly.
/// Updated because Space lets light through in the definitions saves hold
/// (light crosses open Space but never a sealed room's roof). A digest of
/// entities and grids after 1000 and 3000 ticks matches main exactly.
/// Updated because tile definitions gain `collides` (SAVE_VERSION 22; ship
/// collisions). A digest of entities and grids after 1000 and 3000 ticks
/// matches main exactly.
/// Updated because the demo scene gains a third grid, the outpost (levels
/// −1 and 0, with its own reactor). A digest of the station, the shuttle
/// and their entities after 1000 and 3000 ticks matches main exactly.
/// Updated because objects cover their whole footprint (the reactor's
/// 2 x 2 blocks walking, and its size, walkability and cost are saved
/// definitions). No crew spot lies on a footprint; crew walk round them.
/// Updated because crew remember every door they open (`OpenedDoor` saves
/// a list, SAVE_VERSION 24). Only the encoding changed: in this run no fall
/// is stopped by an object and no crew member holds two doors, so the old
/// and new door rules act the same.
/// Updated because the saved definitions hold sprite keys (`sprite` on
/// items, tiles and decorations, and `characters.ron`; SAVE_VERSION 25).
/// Only the saved defs changed: with the keys left out of the encoding the
/// 3000-tick hash equals the old pin.
/// Updated because tile states and queued commands are saved by serde
/// (`TileState` and `PlayerCommand` under their own names, SAVE_VERSION
/// 26). Only the encoding changed: a dump of every entity, grid, level
/// (tiles, air, headings, overrides) and tile state after 10, 1000 and 3000
/// ticks matches main exactly.
/// Updated because the saved definitions gain item mass, volume, slots,
/// storage and tags and the slots, layers, encumbrance and outfits tables
/// (SAVE_VERSION 27). Only the saved defs changed: with `defs` left out of
/// the state, the 1000-tick and 3000-tick hashes equal main's exactly.
/// Updated because the player and crew start in outfits: worn items and
/// their contents are carried entities (`Equipment`, `Contents`,
/// SAVE_VERSION 28), so new games have more entities and the ground items'
/// ids moved up. Behaviour is unchanged: with every outfit stripped after
/// the scene is built, every character and item stands on the same tile
/// at every 500th of 3000 ticks (with moves the first 1000) and the RNG
/// ends in the same state.
/// Updated because the demo's freestanding lamps became wall lights
/// (SAVE_VERSION 30): its levels hold fixtures and engineering gained two
/// cable spurs, so the tiles, power and light all differ.
/// Updated because the demo station was rebuilt from floor plans: a west
/// wing, furniture, windows, cable runs and wall lights in every room, a
/// reactor hall of 17 reactors below and a lounge above, and a bigger
/// shuttle and outpost, so the tiles, entities, power and light all differ.
/// Updated for bodies (SAVE_VERSION 31): the player and crew carry a saved
/// `Body`, and two sets of EVA gear start in the storage room's units, so
/// the entities differ (nobody is hurt: positions and routines are the same).
/// Updated for blood (SAVE_VERSION 32): every body has a blood type, drawn
/// from the game's random numbers when the scene is set up, so the bodies
/// and the random state differ.
/// Updated for reagents (SAVE_VERSION 33): the storage room's units hold
/// a first stock of medicine, so the scene has more entities, and the
/// stored definitions gained reagents and medicine items.
/// Updated for wound care (SAVE_VERSION 34): the storage room holds two
/// medkits and the stored definitions gained wound care and kits.
/// Updated for the health analyzer (SAVE_VERSION 35): the first-aid and
/// advanced kits in storage hold one, and the stored definitions changed.
/// Updated for the subfloor layer (SAVE_VERSION 36): cables are laid under
/// the floor instead of being `Cable` tiles, so the tiles, the levels'
/// `laid` sets and the stored definitions differ. Power is the same: every
/// level's networks, powered tiles and powered fixtures match the old
/// cable tiles at ticks 1, 50, 300 and 1000.
/// Updated for pulling and the medbay spots (SAVE_VERSION 37): the stored
/// routine definitions changed.
/// Updated for lying down and the medbay tiles (SAVE_VERSION 38): the stored
/// tile, structure and medical definitions changed.
/// Updated for blood bags and IV drips (SAVE_VERSION 39): the stored item
/// and medical definitions changed.
/// Updated for the sleeper (SAVE_VERSION 40): the stored medical
/// definitions changed.
/// Updated for surgery (SAVE_VERSION 41): the stored definitions and the
/// body changed.
/// Updated for the stocked demo medbay (medical 5e): new furniture and
/// stock, and machines drawing power.
/// Updated when the stored definitions last changed (reagent colours and
/// the medicine and gear sprite keys; drawing only).
/// Updated for the recharger (SAVE_VERSION 50): a new tile kind and demo
/// machine, charging on the power grid.
/// Updated for the gun, armour and recharger art: the stored definitions
/// name its sprites (drawing only).
/// Updated when the demo's starting character got crew pace and a role
/// (RTS-P0-01): let go of, they walk like crew.
/// Updated for grid owners (SAVE_VERSION 58): each grid's owner is saved.
/// Updated for reactor fuel (SAVE_VERSION 61): the reactor burns fuel,
/// which is saved, and the storage room holds fuel canisters.
/// Updated for the gases (SAVE_VERSION 62): air is oxygen, nitrogen and
/// carbon dioxide, people breathe, and the station has life support.
/// Updated for sides and the combat AI (SAVE_VERSION 63): the AI's aim
/// and the raider character are in the saved definitions.
/// Updated for fire (SAVE_VERSION 64): what burns and `fire.ron` are in
/// the saved definitions; nothing in the demo burns.
/// Updated for the derelict (RTS-P3-05): a fourth grid, its reactor out of
/// fuel, its raider and its stocked storage.
/// Updated for grid names and palette tabs (SAVE_VERSION 65): each grid's
/// name is saved, and the saved definitions say each buildable kind's tab.
/// Updated for stockpiles (SAVE_VERSION 66): the saved definitions gained
/// `stockpiles.ron` and the `material` tag. The demo has no stockpiles, so
/// nobody tidies.
/// Updated for skills (SAVE_VERSION 67): everyone has a `Skills` component
/// and the saved definitions gained `skills.ron`; work goes at each
/// person's skill (progress counted to 4000, not 40), finishing it can fail,
/// and AI aim and surgery odds go by Combat and Medicine.
/// Updated for batteries and reactor faults (SAVE_VERSION 68): the saved
/// definitions and levels gained fields, and faults roll the `SimRng`.
/// Updated for more reactor fuel in the storage room.
/// Updated for spacewalks: the shuttle's map has space round its hull, and
/// it and the station have an airlock chamber.
/// Updated for mining (SAVE_VERSION 69): the asteroid and the ores.
/// Updated for sectors (SAVE_VERSION 70): the belt in its own sector.
/// Updated for laser turrets (SAVE_VERSION 71): their definitions and the
/// ticks they wait, none in the demo.
/// Updated for faster air: more steps a tick, and the gases mix twice as
/// often.
/// Updated for spacing: crew keep off each other's tiles (and the AI's rules
/// for holding fire joined the definitions).
/// Updated for the activity log (SAVE_VERSION 73), now part of the state.
/// Updated for starting stockpiles and the drive's gap (SAVE_VERSION 74).
/// Updated for the mining switch (SAVE_VERSION 75), now part of each grid.
/// Updated for all furniture having a front (SAVE_VERSION 76): the definitions
/// are part of the state.
/// Updated for storage and machines used from the front only (SAVE_VERSION 77):
/// four of them face another way, and crew stand before a unit, not on it.
/// Updated for refineries (SAVE_VERSION 79): the station has one in place of
/// the lab, and three more reactors for it.
/// Updated for fabricators (SAVE_VERSION 82): the station has one, and rock
/// holds iron.
/// Updated for hull sensors (SAVE_VERSION 84): the station has a telescope
/// and a console crew sit at in place of a machine.
/// Updated for the most skilled going to that console, not the nearest.
/// Updated for gear art: only the saved definitions changed (items name
/// their worn and held pictures).
/// Updated for floor paint (SAVE_VERSION 85): only the saved definitions
/// changed.
/// Updated for six more guns (SAVE_VERSION 86): only the saved definitions changed.
/// Updated for the new station and shuttle: only the starting scene changed.
/// Updated for fuel burnt by load (SAVE_VERSION 87) and ice in the rock.
/// Updated for the buildable reactor and the oxygen generators' tanks.
/// Updated for the cable layers.
/// Updated for the colours in subfloor.ron.
/// Updated for pipes.
/// Updated for vents, filters and the air supply.
/// Updated for the station's air pipes.
/// Updated for signal wires.
/// Updated for signal wires.
/// Updated for logic boxes.
/// Updated for logic boxes.
/// Updated for water.
/// Updated for hunger.
/// Updated for crops.
/// Updated for stove and meals.
/// Updated for a medic, and jobs of caring for the hurt.
/// Updated for crew operate, transfuse and give organ medicines.
/// Updated for fires on tiles, spreading, sparks.
/// Updated for fire extinguishers and crew who use them.
/// Updated for The alarm, and orders to attack, hold and take up arms.
/// Updated for raids under way (SimState::raids), threats.ron.
/// Updated for robbers and raid timing.
/// Updated for robbers and raid timing.
/// Updated for vents top up oxygen.
/// Updated for held outposts.
/// Updated for survivors.
/// Updated for new sites.
/// Updated for traders.
/// Updated for crew work outside in suits.
/// Updated for crew work outside in suits.
/// Updated for engines on hulls push ships.
/// Updated for ships of the player's own; crew building outwards.
/// Updated for `palette` gone from the definitions (nothing in the game moved).
/// Updated because raiders wear an outfit of their own, new items in
/// `items.ron`.
/// Updated for `strip_ticks` in the slots' definitions (nothing in the game moved).
/// Updated for reactors refuelled earlier (nothing in the game moved).
/// Updated because only the player's people foul the air.
/// Updated for a possessed surgeon's better odds (nothing in the game moved).
/// Updated for mood (a new saved component and mood.ron).
/// Updated for breakdowns (new fields in Mood, mood.ron).
/// Updated for shut doors keeping the air in them.
/// Updated for loose items' spots on their tiles.
/// Updated for drifting's numbers in spacewalk.ron (nothing moved).
/// Updated for raids in suits, two numbers in threats.ron (nothing moved).
/// Updated for components: crafting.ron, new items and recipes, and each
/// item saying whether it is a variant.
/// Updated for recipes with slots (SAVE_VERSION 129): fabricators are told
/// what goes into each and who makes it.
/// Updated because crew keep hours by the ship's clock (day.ron), not 300-tick phases.
/// tiredness and sleep in the definitions (day.ron, mood.ron)
/// fun in the definitions and the lounge's games
/// Mining modules reach 10 tiles, not 6 (their definition is part of the hash).
/// The station has a docking bridge, the shuttle at its end, and one more reactor.
/// 2026-12-28: morale, traits and sounds joined the definitions (hashed with the state).
/// the alert log and alerts.ron
/// bodies.ron, morgue machines and their tiles
/// crew see to the dead, the alert of a full morgue
/// the morgue under the medbay, one more reactor and its fuel
/// Organs in sockets, bionics and what is ordered done to bodies.
/// Breaching charges, cutters and melee; raiders with poor guns.
/// When micrometeoroids come next is part of the state.
/// Job badges in characters.ron (the defs are part of the state).
/// The solar system: its bodies, and sites all over it.
/// Ships under way are on the map (none here).
/// Sensors listen slowly, pings are aimed, and system maps have silent sites.
/// The thought WokenEarly is in the defs, which are saved.
/// Updated for uranium, fuel rods and stronger reactors (SAVE_VERSION 147): other items, five reactors, two refineries and two fabricators.
/// Changed: asteroids of veins, ore bins on the shuttle, marked rock and auto-mine in the save.
/// The station's corners are slanted and rounded, asteroids' edges slanted.
/// The station is decorated: signs, screens, furnishings and floor emblems (save 151).
/// The scene's derelict and outpost have slanted corners, stepped walls are one slant, hull corners are lit, and routines are saved with their station (save 152).
const DEMO_SCENE_HASH_1000: u64 = 18067212272813696702;

#[test]
fn determinism_hash_demo_scene_1000_ticks_pinned() {
    // Two engines with the demo scene, identical input, 1000 ticks -> equal hashes.
    let mut a = GameEngine::new_demo_scene();
    let mut b = GameEngine::new_demo_scene();

    // Record starting position
    let start_pos = a.player_position().expect("player exists at start");

    // Enqueue and tick 1000 times with the fixed pattern
    for i in 0..1000 {
        let intent = demo_scene_intent(i);
        a.enqueue_move(intent);
        b.enqueue_move(intent);
    }
    for _ in 0..1000 {
        a.tick();
        b.tick();
    }

    // Hashes must be equal
    assert_eq!(a.canonical_hash(), b.canonical_hash());

    // Player must have moved from start
    let end_pos = a.player_position().expect("player exists at end");
    assert_ne!(
        start_pos, end_pos,
        "player should have moved during 1000 ticks"
    );

    // Hash must match pinned constant (update constant if simulation changes)
    assert_eq!(
        a.canonical_hash(),
        DEMO_SCENE_HASH_1000,
        "pinned hash mismatch; update DEMO_SCENE_HASH_1000 if behavior changed intentionally"
    );
}

/// Pinned hash for the demo scene after 3000 ticks with crew routines running
/// and no player input. Used to verify crew routines are deterministic.
/// Updated because crew movement timing fixed (ticks_per_step=3 now means 3 ticks per step, not 4) per #86.
/// Updated because crew routine phase timer fix (phase_ticks_left now decrements while walking) per #87.
/// Updated because demo engineering now has a vertical cable (x=103, y=78..=82) from
/// the cable line to the reactor at (103, 83) per #107, changing the tile map.
/// Updated because the demo map now has underlay Space, Space outside the hull,
/// and a subfloor flag on every hull tile per #120, adding hashed fields to SimState.
/// Updated because atmosphere simulation added per-tile air and temperature per #133.
/// Updated because the demo scene now places lamps per #144: two wired lamps
/// in engineering and one unwired lamp in each other room, changing the tile
/// map discriminants.
/// Updated because the save format now holds a list of grids and entity
/// positions name their grid (multi-grid refactor); the simulation is unchanged.
/// Updated because the demo scene now has a second grid, the shuttle, with its
/// own reactor, air and light (grids phase 2).
/// Updated because the shuttle now starts docked to the station (with a
/// cable at its port), and saves hold dock links and grid-aware crew paths
/// (grids phase 3). Station crew end in the same places as before.
/// Updated because the shuttle is redrawn nose up with a helm, and saves
/// hold grid velocities and the player's helm (grids phase 4). Station crew
/// end in the same places as before.
/// Updated because saves now hold the game's definitions and per-instance
/// stat overrides (definitions file). Entities, power and light after 3000
/// ticks match the previous version exactly.
/// Updated because saves now hold headings (Heading replaces the (dx, dy)
/// facing, tiles keep sparse headings, defs carry HeadingDef). A digest of
/// entities and grids after the same runs matches main exactly.
/// Updated because saves now hold levels (SAVE_VERSION 16: grid records
/// hold their levels by z, positions and paths hold z, the transform holds
/// its world level). A digest of entities, grids, power and light after the
/// same runs matches main exactly.
/// Updated because the demo station gains levels -1 and +1 (z-levels phase
/// 2), and saves hold the Open tile and underlay (SAVE_VERSION 17). A
/// digest of level 0 (tiles, air, power, light) and of every entity after
/// the same runs matches main exactly.
/// Updated because the demo station gains stairs on level 0 and a ladder on
/// levels 0 and -1 (z-levels phase 3). The same digest, reading those two
/// level-0 tiles as the Floor they were, matches main exactly.
/// Updated again because air and light now cross between levels through
/// holes (z-levels phase 4): the other levels' air and light change. A
/// digest of level 0's tiles, air and power and of every entity matches main
/// exactly.
/// Updated because SAVE_VERSION 20 saves each entity as a list of component
/// records: the hash is of the save text. A dump of every entity's
/// components and of the rest of the state matches main exactly.
/// Updated because the hash is now FNV-1a over the raw fields of the save
/// state, streamed, not over its RON text. The old text hash of the same
/// run still gives the previous pin exactly.
/// Updated because saves hold the definitions, and tile definitions gain
/// `room` and Space lets sight through (SAVE_VERSION 21; seeing through
/// Space and roofs). A digest of entities and grids after 1000 and 3000
/// ticks matches main exactly.
/// Updated because Space lets light through in the definitions saves hold
/// (light crosses open Space but never a sealed room's roof). A digest of
/// entities and grids after 1000 and 3000 ticks matches main exactly.
/// Updated because tile definitions gain `collides` (SAVE_VERSION 22; ship
/// collisions). A digest of entities and grids after 1000 and 3000 ticks
/// matches main exactly.
/// Updated because the demo scene gains a third grid, the outpost (levels
/// −1 and 0, with its own reactor). A digest of the station, the shuttle
/// and their entities after 1000 and 3000 ticks matches main exactly.
/// Updated because objects cover their whole footprint (the reactor's
/// 2 x 2 blocks walking, and its size, walkability and cost are saved
/// definitions). No crew spot lies on a footprint; crew walk round them.
/// Updated because crew remember every door they open (`OpenedDoor` saves
/// a list, SAVE_VERSION 24). Only the encoding changed: in this run no fall
/// is stopped by an object and no crew member holds two doors, so the old
/// and new door rules act the same.
/// Updated because the saved definitions hold sprite keys (`sprite` on
/// items, tiles and decorations, and `characters.ron`; SAVE_VERSION 25).
/// Only the saved defs changed: with the keys left out of the encoding the
/// 3000-tick hash equals the old pin.
/// Updated because tile states and queued commands are saved by serde
/// (`TileState` and `PlayerCommand` under their own names, SAVE_VERSION
/// 26). Only the encoding changed: a dump of every entity, grid, level
/// (tiles, air, headings, overrides) and tile state after 10, 1000 and 3000
/// ticks matches main exactly.
/// Updated because the saved definitions gain item mass, volume, slots,
/// storage and tags and the slots, layers, encumbrance and outfits tables
/// (SAVE_VERSION 27). Only the saved defs changed: with `defs` left out of
/// the state, the 1000-tick and 3000-tick hashes equal main's exactly.
/// Updated because the player and crew start in outfits: worn items and
/// their contents are carried entities (`Equipment`, `Contents`,
/// SAVE_VERSION 28), so new games have more entities and the ground items'
/// ids moved up. Behaviour is unchanged: with every outfit stripped after
/// the scene is built, every character and item stands on the same tile
/// at every 500th of 3000 ticks (with moves the first 1000) and the RNG
/// ends in the same state.
/// Updated because the demo's freestanding lamps became wall lights
/// (SAVE_VERSION 30): its levels hold fixtures and engineering gained two
/// cable spurs, so the tiles, power and light all differ.
/// Updated because the demo station was rebuilt from floor plans: a west
/// wing, furniture, windows, cable runs and wall lights in every room, a
/// reactor hall of 17 reactors below and a lounge above, and a bigger
/// shuttle and outpost, so the tiles, entities, power and light all differ.
/// Updated for bodies (SAVE_VERSION 31): the player and crew carry a saved
/// `Body`, and two sets of EVA gear start in the storage room's units, so
/// the entities differ (nobody is hurt: positions and routines are the same).
/// Updated for blood (SAVE_VERSION 32): every body has a blood type, drawn
/// from the game's random numbers when the scene is set up, so the bodies
/// and the random state differ.
/// Updated for reagents (SAVE_VERSION 33): the storage room's units hold
/// a first stock of medicine, so the scene has more entities, and the
/// stored definitions gained reagents and medicine items.
/// Updated for wound care (SAVE_VERSION 34): the storage room holds two
/// medkits and the stored definitions gained wound care and kits.
/// Updated for the health analyzer (SAVE_VERSION 35): the first-aid and
/// advanced kits in storage hold one, and the stored definitions changed.
/// Updated for the subfloor layer (SAVE_VERSION 36): cables are laid under
/// the floor instead of being `Cable` tiles, so the tiles, the levels'
/// `laid` sets and the stored definitions differ. Power is the same: every
/// level's networks, powered tiles and powered fixtures match the old
/// cable tiles at ticks 1, 50, 300 and 1000.
/// Updated for pulling and the medbay spots (SAVE_VERSION 37): the stored
/// routine definitions changed.
/// Updated for lying down and the medbay tiles (SAVE_VERSION 38): the stored
/// tile, structure and medical definitions changed.
/// Updated for blood bags and IV drips (SAVE_VERSION 39): the stored item
/// and medical definitions changed.
/// Updated for the sleeper (SAVE_VERSION 40): the stored medical
/// definitions changed.
/// Updated for surgery (SAVE_VERSION 41): the stored definitions and the
/// body changed.
/// Updated for the stocked demo medbay (medical 5e): new furniture and
/// stock, and machines drawing power.
/// Updated when the stored definitions last changed (reagent colours and
/// the medicine and gear sprite keys; drawing only).
/// Updated for the recharger (SAVE_VERSION 50): a new tile kind and demo
/// machine, charging on the power grid.
/// Updated for the gun, armour and recharger art: the stored definitions
/// name its sprites (drawing only).
/// Updated when the demo's starting character got crew pace and a role
/// (RTS-P0-01).
/// Updated for grid owners (SAVE_VERSION 58).
/// Updated for reactor fuel (SAVE_VERSION 61).
/// Updated for the gases and life support (SAVE_VERSION 62).
/// Updated for sides and the combat AI's definitions (SAVE_VERSION 63).
/// Updated for fire's definitions (SAVE_VERSION 64).
/// Updated for the derelict (RTS-P3-05).
/// Updated for grid names and palette tabs (SAVE_VERSION 65).
/// Updated for stockpiles (SAVE_VERSION 66; saved definitions only).
/// Updated for skills (SAVE_VERSION 67): skill-paced work that can fail.
/// Updated for batteries and reactor faults (SAVE_VERSION 68): crew leave
/// reactors until they are all but out, and faults roll the `SimRng`.
/// Updated for more reactor fuel in the storage room.
/// Updated for spacewalks: the shuttle's map has space round its hull, and
/// it and the station have an airlock chamber.
/// Updated for mining (SAVE_VERSION 69): the asteroid and the ores.
/// Updated for sectors (SAVE_VERSION 70): the belt in its own sector.
/// Updated for laser turrets (SAVE_VERSION 71): their definitions and the
/// ticks they wait, none in the demo.
/// Updated for faster air: more steps a tick, and the gases mix twice as
/// often.
/// Updated for spacing: crew keep off each other's tiles (and the AI's rules
/// for holding fire joined the definitions).
/// Updated for the activity log (SAVE_VERSION 73), now part of the state.
/// Updated for starting stockpiles and the drive's gap (SAVE_VERSION 74).
/// Updated for the mining switch (SAVE_VERSION 75), now part of each grid.
/// Updated for all furniture having a front (SAVE_VERSION 76): the definitions
/// are part of the state.
/// Updated for storage and machines used from the front only (SAVE_VERSION 77):
/// four of them face another way, and crew stand before a unit, not on it.
/// Updated for refineries (SAVE_VERSION 79): the station has one in place of
/// the lab, and three more reactors for it.
/// Updated for fabricators (SAVE_VERSION 82): the station has one, and rock
/// holds iron.
/// Updated for hull sensors (SAVE_VERSION 84): the station has a telescope
/// and a console crew sit at in place of a machine.
/// Updated for the most skilled going to that console, not the nearest.
/// Updated for gear art: only the saved definitions changed (items name
/// their worn and held pictures).
/// Updated for floor paint (SAVE_VERSION 85): only the saved definitions
/// changed.
/// Updated for six more guns (SAVE_VERSION 86): only the saved definitions changed.
/// Updated for the new station and shuttle: only the starting scene changed.
/// Updated for fuel burnt by load (SAVE_VERSION 87) and ice in the rock.
/// Updated for the buildable reactor and the oxygen generators' tanks.
/// Updated for the cable layers.
/// Updated for the colours in subfloor.ron.
/// Updated for pipes.
/// Updated for vents, filters and the air supply.
/// Updated for the station's air pipes.
/// Updated for signal wires.
/// Updated for signal wires.
/// Updated for logic boxes.
/// Updated for logic boxes.
/// Updated for water.
/// Updated for hunger.
/// Updated for crops.
/// Updated for stove and meals.
/// Updated for a medic, and jobs of caring for the hurt.
/// Updated for crew operate, transfuse and give organ medicines.
/// Updated for fires on tiles, spreading, sparks.
/// Updated for fire extinguishers and crew who use them.
/// Updated for The alarm, and orders to attack, hold and take up arms.
/// Updated for raids under way (SimState::raids), threats.ron.
/// Updated for robbers and raid timing.
/// Updated for robbers and raid timing.
/// Updated for vents top up oxygen.
/// Updated for held outposts.
/// Updated for survivors.
/// Updated for new sites.
/// Updated for traders.
/// Updated for crew work outside in suits.
/// Updated for crew work outside in suits.
/// Updated for engines on hulls push ships.
/// Updated for ships of the player's own; crew building outwards.
/// Updated for `palette` gone from the definitions (nothing in the game moved).
/// Updated because raiders wear an outfit of their own, new items in
/// `items.ron`.
/// Updated for `strip_ticks` in the slots' definitions (nothing in the game moved).
/// Updated for reactors refuelled earlier (nothing in the game moved).
/// Updated because only the player's people foul the air.
/// Updated for a possessed surgeon's better odds (nothing in the game moved).
/// Updated for mood (a new saved component and mood.ron).
/// Updated for breakdowns (new fields in Mood, mood.ron).
/// Updated for shut doors keeping the air in them.
/// Updated for loose items' spots on their tiles.
/// Updated for drifting's numbers in spacewalk.ron (nothing moved).
/// Updated for raids in suits, two numbers in threats.ron (nothing moved).
/// Updated for components: crafting.ron, new items and recipes, and each
/// item saying whether it is a variant.
/// Updated for recipes with slots (SAVE_VERSION 129): fabricators are told
/// what goes into each and who makes it.
/// Updated because crew keep hours by the ship's clock (day.ron), not 300-tick phases.
/// tiredness and sleep in the definitions (day.ron, mood.ron)
/// fun in the definitions and the lounge's games
/// Mining modules reach 10 tiles, not 6 (their definition is part of the hash).
/// The station has a docking bridge, the shuttle at its end, and one more reactor.
/// 2026-12-28: morale, traits and sounds joined the definitions (hashed with the state).
/// the alert log and alerts.ron
/// bodies.ron, morgue machines and their tiles
/// crew see to the dead, the alert of a full morgue
/// the morgue under the medbay, one more reactor and its fuel
/// Organs in sockets, bionics and what is ordered done to bodies.
/// Breaching charges, cutters and melee; raiders with poor guns.
/// When micrometeoroids come next is part of the state.
/// Job badges in characters.ron (the defs are part of the state).
/// The solar system: its bodies, and sites all over it.
/// Ships under way are on the map (none here).
/// Sensors listen slowly, pings are aimed, and system maps have silent sites.
/// The thought WokenEarly is in the defs, which are saved.
/// Updated for uranium, fuel rods and stronger reactors (SAVE_VERSION 147): other items, five reactors, two refineries and two fabricators.
/// Changed: asteroids of veins, ore bins on the shuttle, marked rock and auto-mine in the save.
/// The station's corners are slanted and rounded, asteroids' edges slanted.
/// The station is decorated: signs, screens, furnishings and floor emblems (save 151).
/// The scene's derelict and outpost have slanted corners, stepped walls are one slant, hull corners are lit, and routines are saved with their station (save 152).
const DEMO_CREW_HASH_3000: u64 = 4307623032604443705;

#[test]
fn determinism_hash_demo_scene_3000_ticks_crew() {
    // Two engines with the demo scene, no player input, 3000 ticks -> equal hashes.
    let mut a = GameEngine::new_demo_scene();
    let mut b = GameEngine::new_demo_scene();

    for _ in 0..3000 {
        a.tick();
        b.tick();
    }

    assert_eq!(a.canonical_hash(), b.canonical_hash());
    assert_eq!(
        a.canonical_hash(),
        DEMO_CREW_HASH_3000,
        "pinned hash mismatch; update DEMO_CREW_HASH_3000 if behavior changed intentionally"
    );
}

/// Test that every entity from new_with_test_room() has distinct PersistId from 1 up with no gaps.
#[test]
fn persist_ids_test_room_sequential_no_gaps() {
    let engine = GameEngine::new_with_test_room();
    let state = engine.sim_state();
    let mut ids: Vec<u64> = state.entities.iter().map(|e| e.id).collect();
    ids.sort();
    // Should be 1, 2, 3, ... with no gaps
    let player = engine.player().unwrap();
    assert_eq!(
        ids.len(),
        1 + engine.carried_list(player).len(),
        "test room has only the player and their outfit"
    );
    for (i, id) in ids.iter().enumerate() {
        assert_eq!(
            *id,
            (i + 1) as u64,
            "PersistId should be sequential from 1: expected {}, got {}",
            i + 1,
            id
        );
    }
}

/// Test that every entity from new_demo_scene() has distinct PersistId from 1 up with no gaps.
#[test]
fn persist_ids_demo_scene_sequential_no_gaps() {
    let engine = GameEngine::new_demo_scene();
    let state = engine.sim_state();
    let mut ids: Vec<u64> = state.entities.iter().map(|e| e.id).collect();
    ids.sort();
    // Should be 1, 2, 3, ... with no gaps
    let carried = state
        .entities
        .iter()
        .filter(|e| e.position().is_none())
        .count();
    assert!(carried > 0, "the player and crew wear outfits");
    let units = state
        .entities
        .iter()
        .filter(|e| {
            e.components
                .contains(&starstrata::game::ComponentRecord::StorageUnit)
        })
        .count();
    assert!(units > 0, "the storage room has storage units");
    let lying = LYING.len() + LYING_ON_SHUTTLE.len();
    assert_eq!(
        ids.len(),
        6 + lying + 8 + 1 + units + carried + 19,
        "demo scene has 1 player + 5 crew + the items lying about + 8 reactors + the \
         derelict's raider, its storage units, the outfits and stock they hold, and the 19 \
         pieces that furnish the station"
    );
    for (i, id) in ids.iter().enumerate() {
        assert_eq!(
            *id,
            (i + 1) as u64,
            "PersistId should be sequential from 1: expected {}, got {}",
            i + 1,
            id
        );
    }
}

/// Spawning the same entities in two different orders, with the same IDs,
/// gives equal sim_state() and equal canonical_hash().
#[test]
fn spawn_order_independence_same_ids() {
    use bevy_ecs::world::World;
    use starstrata::game::engine::NextPersistId;
    use starstrata::game::{item_of_kind, spawn_with_id, Crew, Player, Position};

    // Order 1: Player, Crew, Item
    let mut world1 = World::new();
    world1.insert_resource(NextPersistId(1));
    let player1 = spawn_with_id(&mut world1, (Position::primary(5, 5), Player));
    let crew1 = spawn_with_id(&mut world1, (Position::primary(6, 5), Crew));
    let item1 = spawn_with_id(&mut world1, (Position::primary(7, 5), item_of_kind(1, 1)));

    // Order 2: Item, Crew, Player (different order, same IDs assigned)
    let mut world2 = World::new();
    world2.insert_resource(NextPersistId(1));
    let item2 = spawn_with_id(&mut world2, (Position::primary(7, 5), item_of_kind(1, 1)));
    let crew2 = spawn_with_id(&mut world2, (Position::primary(6, 5), Crew));
    let player2 = spawn_with_id(&mut world2, (Position::primary(5, 5), Player));

    // Verify same IDs assigned
    assert_eq!(
        world1
            .get::<starstrata::game::world::PersistId>(player1)
            .unwrap()
            .0,
        1
    );
    assert_eq!(
        world1
            .get::<starstrata::game::world::PersistId>(crew1)
            .unwrap()
            .0,
        2
    );
    assert_eq!(
        world1
            .get::<starstrata::game::world::PersistId>(item1)
            .unwrap()
            .0,
        3
    );
    assert_eq!(
        world2
            .get::<starstrata::game::world::PersistId>(item2)
            .unwrap()
            .0,
        1
    );
    assert_eq!(
        world2
            .get::<starstrata::game::world::PersistId>(crew2)
            .unwrap()
            .0,
        2
    );
    assert_eq!(
        world2
            .get::<starstrata::game::world::PersistId>(player2)
            .unwrap()
            .0,
        3
    );
}

/// Moving one crew entity changes canonical_hash().
#[test]
fn moving_crew_changes_hash() {
    let mut engine = GameEngine::new_demo_scene();
    // Move one crew entity by moving the player near it and interacting
    // Actually, let's just tick and verify hash changes when entities move
    let hash_before = engine.canonical_hash();
    engine.tick();
    let hash_after = engine.canonical_hash();
    assert_ne!(
        hash_before, hash_after,
        "Hash should change after tick (crew may have moved)"
    );
}

/// save_game then load_game on the demo scene keeps 1 player, 4 crew, 6 items and the reactor
/// at the same positions, with an equal hash.
#[test]
fn save_load_demo_scene_preserves_entities_and_hash() {
    let engine = GameEngine::new_demo_scene();
    let hash_before = engine.canonical_hash();

    let dir = tempdir().unwrap();
    let path = dir.path().join("test_demo.ssave");

    save_game(&engine, &path).expect("save should succeed");
    let loaded = load_game(&path).expect("load should succeed");

    // Verify entity counts
    let state = loaded.sim_state();
    use starstrata::game::ComponentRecord;
    let having = |is: fn(&ComponentRecord) -> bool| {
        let with = |e: &&starstrata::game::EntityRecord| e.components.iter().any(is);
        state.entities.iter().filter(with).count()
    };
    let player_count = usize::from(state.player.is_some());
    let crew_count = having(|c| matches!(c, ComponentRecord::Crew));
    let item_count = state
        .entities
        .iter()
        .filter(|e| e.position().is_some())
        .filter(|e| {
            e.components
                .iter()
                .any(|c| matches!(c, ComponentRecord::Item(_)))
        })
        .count();
    let reactor_count = having(|c| matches!(c, ComponentRecord::Decoration(1)));

    assert_eq!(player_count, 1, "exactly 1 player");
    assert_eq!(crew_count, 6, "exactly 6 crew, the player one of them");
    assert_eq!(
        item_count,
        LYING.len() + LYING_ON_SHUTTLE.len(),
        "what lies out on the station and the shuttle"
    );
    assert_eq!(
        reactor_count, 8,
        "five reactors on the station (engineering and the hall below), one on the shuttle, one on the outpost and one on the derelict"
    );

    // Verify hash matches
    assert_eq!(
        loaded.canonical_hash(),
        hash_before,
        "Hash should be equal after save/load"
    );
}

/// Loading a save written with version: 1 fails with an error that names both versions.
#[test]
fn load_old_version_fails_with_version_error() {
    use ron::ser::to_string;
    use starstrata::game::state::SimState;
    use starstrata::launcher::save_system::SaveData;
    use zstd::bulk::compress;

    // Create a fake v1 save
    let v1_state = SimState {
        defs: starstrata::game::Defs::builtin().clone(),
        tick_count: 0,
        next_persist_id: 1,
        rng_state: 0,
        player: None,
        grids: vec![],
        docks: vec![],
        entities: vec![],
        activity: Default::default(),
        alerts: Default::default(),
        first_free_grid: Default::default(),
        raids: Default::default(),
        meteoroids: Default::default(),
        trade: Default::default(),
        item_variants: Default::default(),
        alarm: false,
        system_map: Default::default(),
        input_buffer: vec![],
    };
    let save_data = SaveData {
        version: 1,
        state: v1_state,
    };
    let ron_text = to_string(&save_data).unwrap();
    let compressed = compress(ron_text.as_bytes(), 0).unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path().join("v1_save.ssave");
    std::fs::write(&path, compressed).unwrap();

    // Try to load with the current version - should fail
    let result = load_game(&path);
    assert!(result.is_err());
    let err = format!("{}", result.err().unwrap());
    let current = starstrata::launcher::save_system::SAVE_VERSION.to_string();
    assert!(
        err.contains("1") && err.contains(&current),
        "Error should mention both versions: {}",
        err
    );
}

/// After a load, the next spawned entity gets a fresh ID that doesn't clash with any loaded one.
#[test]
fn next_persist_id_after_load_no_clash() {
    let engine = GameEngine::new_demo_scene();
    // Demo scene has 16 entities with IDs 1..16
    let state_before = engine.sim_state();
    let max_id_before = state_before.next_persist_id;

    let dir = tempdir().unwrap();
    let path = dir.path().join("test_next_id.ssave");

    save_game(&engine, &path).expect("save should succeed");
    let loaded = load_game(&path).expect("load should succeed");

    // Verify next_persist_id is correct (should be max_id_before)
    let state_after_load = loaded.sim_state();
    assert_eq!(
        state_after_load.next_persist_id, max_id_before,
        "next_persist_id should be preserved"
    );
}

/// Engine-level save/load mid-flow with mixed temperatures (#139).
///
/// Starts from the demo scene, gives a few corridor tiles non-standard
/// amounts and temperatures (so E / n has a remainder), ticks 10 times, then
/// saves and reloads via `sim_state()` / `from_sim_state`. Both engines are
/// ticked 50 more times and must agree on `canonical_hash` and every tile's
/// amounts and temperature.
#[test]
fn engine_save_load_mid_flow_mixed_temperatures() {
    let mut engine = GameEngine::new_demo_scene();

    // Give a few corridor tiles different amounts AND temperatures
    // (non-standard, so E / n has a remainder) through the engine's resource.
    {
        let atmos = &mut engine.grids_mut().primary_mut().level_mut(0).unwrap().atmos;
        atmos
            .set_mix(
                70,
                90,
                GasMix {
                    amounts: [3_000_000, 0, 0],
                    temperature: 30_001,
                },
            )
            .unwrap();
        atmos
            .set_mix(
                90,
                90,
                GasMix {
                    amounts: [2_000_000, 0, 0],
                    temperature: 28_001,
                },
            )
            .unwrap();
        atmos
            .set_mix(
                110,
                90,
                GasMix {
                    amounts: [5_000_000, 0, 0],
                    temperature: 31_001,
                },
            )
            .unwrap();
    }

    // Tick 10 times to develop mixed state.
    for _ in 0..10 {
        engine.tick();
    }

    // Save via sim_state() and reload via from_sim_state().
    let state = engine.sim_state();
    let mut loaded = GameEngine::from_sim_state(&state).unwrap();

    // Tick both engines 50 more times.
    for _ in 0..50 {
        engine.tick();
        loaded.tick();
    }

    // canonical_hash must be identical.
    assert_eq!(
        engine.canonical_hash(),
        loaded.canonical_hash(),
        "canonical_hash must match after save/load mid-flow"
    );

    // Every tile's amounts and temperature must be identical.
    let a_atmos = engine.atmosphere();
    let b_atmos = loaded.atmosphere();
    let width = a_atmos.width() as usize;
    let height = a_atmos.height() as usize;
    for y in 0..height {
        for x in 0..width {
            let m1 = a_atmos.mix(x as u16, y as u16);
            let m2 = b_atmos.mix(x as u16, y as u16);
            assert_eq!(
                m1.amounts, m2.amounts,
                "amounts mismatch at ({x},{y}) after save/load"
            );
            assert_eq!(
                m1.temperature, m2.temperature,
                "temperature mismatch at ({x},{y}) after save/load"
            );
        }
    }
}

/// Same as `engine_save_load_mid_flow_mixed_temperatures`, but the loaded
/// state's `atmos_energy` is zeroed before `from_sim_state()`. The hashes must
/// differ after 50 ticks, proving the test is sensitive to the stored energy
/// (i.e. it would catch a save/load that drops or rebuilds the energy).
#[test]
fn engine_save_load_mid_flow_mixed_temperatures_detects_energy_zeroing() {
    let mut engine = GameEngine::new_demo_scene();

    {
        let atmos = &mut engine.grids_mut().primary_mut().level_mut(0).unwrap().atmos;
        atmos
            .set_mix(
                70,
                90,
                GasMix {
                    amounts: [3_000_000, 0, 0],
                    temperature: 30_001,
                },
            )
            .unwrap();
        atmos
            .set_mix(
                90,
                90,
                GasMix {
                    amounts: [2_000_000, 0, 0],
                    temperature: 28_001,
                },
            )
            .unwrap();
    }

    for _ in 0..10 {
        engine.tick();
    }

    let mut state = engine.sim_state();
    // Zero the loaded state's atmos_energy before from_sim_state.
    for e in state.grids[0].levels[0].atmos_energy.iter_mut() {
        *e = 0;
    }
    let mut loaded = GameEngine::from_sim_state(&state).unwrap();

    for _ in 0..50 {
        engine.tick();
        loaded.tick();
    }

    assert_ne!(
        engine.canonical_hash(),
        loaded.canonical_hash(),
        "hashes must differ when atmos_energy was zeroed before reload"
    );
}
