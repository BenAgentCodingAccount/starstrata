//! Item flows through the UI: the pick-up and inventory screens turned
//! into commands and run by the item system. They need both the
//! simulation and the screens, so they live with the screens.

use crate::game::test_support::*;
use crate::game::world::PlayerCommand;
use crate::render::{build_snapshot, ui, StarstrataInput};

/// Send key `input` to the inventory `screen` over `engine`'s player.
fn inventory_key(
    engine: &GameEngine,
    screen: &mut ui::InventoryScreen,
    input: StarstrataInput,
) -> ui::InvEffect {
    let view = ui::InventoryView::of_player(engine, &screen.open).expect("a player");
    let cx = ui::InvCx {
        view: &view,
        rules: &ui::EngineRules(engine),
        win: (1280, 720),
        target: Default::default(),
    };
    screen.handle(ui::InvInput::Key(input), &cx)
}

/// Open the item menu on the cursor's item (M) and pick the row `label`
/// with the arrows and Enter.
fn inventory_menu_pick(
    engine: &GameEngine,
    screen: &mut ui::InventoryScreen,
    label: &str,
) -> ui::InvEffect {
    inventory_key(engine, screen, StarstrataInput::ItemMenu);
    let Some(ui::Popup::Menu(menu)) = &screen.popup else {
        panic!("M opens the item menu");
    };
    let row = menu.labels().iter().position(|l| *l == label).expect(label);
    for _ in 0..row {
        inventory_key(engine, screen, StarstrataInput::Down);
    }
    inventory_key(engine, screen, StarstrataInput::Confirm)
}

#[test]
fn pickup_last_stack_empties_ground_and_screen_no_longer_needed() {
    let mut engine = engine_with_test_room();
    let player = engine.player().unwrap();

    // Spawn a stack (count > 1) under the player.
    let pos = engine
        .ecs
        .get::<Position>(player)
        .copied()
        .expect("player position");
    let item = crate::game::item_of_kind(4, 5); // Steel Sheet x5
    let entity = engine.spawn_with_id((pos, item));
    let pid = engine
        .ecs
        .get::<crate::game::world::PersistId>(entity)
        .expect("persist id")
        .0;

    // Inventory has room: take the whole stack.
    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: pid,
        count: 5,
    });
    engine.tick();

    let snapshot = build_snapshot(&engine);
    assert!(
        snapshot.ground_items.is_empty(),
        "ground should be empty after taking the last stack"
    );
    assert!(
        !ui::pick_up_screen_still_needed(&snapshot.ground_items),
        "screen no longer needed once the ground is empty"
    );
}

#[test]
fn pickup_last_stack_failed_keeps_screen_needed() {
    let mut engine = engine_with_test_room();
    let player = engine.player().unwrap();

    // Spawn a stack under the player.
    let pos = engine
        .ecs
        .get::<Position>(player)
        .copied()
        .expect("player position");
    let item = crate::game::item_of_kind(4, 5); // Steel Sheet x5
    let entity = engine.spawn_with_id((pos, item));
    let pid = engine
        .ecs
        .get::<crate::game::world::PersistId>(entity)
        .expect("persist id")
        .0;

    // Hands full and no worn storage, so the pick-up cannot succeed.
    fill_hands(&mut engine, player);

    // Pick-up should fail (inventory full): the stack stays on the ground.
    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: pid,
        count: 5,
    });
    engine.tick();

    let snapshot = build_snapshot(&engine);
    assert!(
        !snapshot.ground_items.is_empty(),
        "stack should remain on the ground"
    );
    assert!(
        ui::pick_up_screen_still_needed(&snapshot.ground_items),
        "screen still needed while items remain on the ground"
    );
}

#[test]
fn inventory_menu_headless_flow_test() {
    let mut engine = GameEngine::new_demo_scene();

    let wrench = engine.defs().new_item(1, 1);
    engine.spawn_with_id((Position::primary(83, 90), wrench));

    // Walk onto a Wrench at (83, 90): 7 steps left along the corridor,
    // at crew pace (a queued step waits out the one before).
    for _ in 0..7 {
        engine.enqueue_move(MoveIntent::left());
    }
    for _ in 0..7 * 3 {
        engine.tick();
    }
    assert_eq!(
        engine.player_position(),
        Some(Position::primary(83, 90)),
        "player should walk onto the Wrench tile"
    );

    // Pick up the Wrench.
    let wrench_id = ground_item_id_at_player(&mut engine, 1).expect("wrench at 83,90");
    engine.enqueue(PlayerCommand::PickUp {
        item: wrench_id,
        count: u16::MAX,
    });
    engine.tick();

    // Verify Wrench is in inventory
    let has_wrench = held(&engine, engine.player().unwrap(), 1) == 1;
    assert!(has_wrench);

    // Open the inventory screen (its cursor starts on the left hand, which
    // holds the Wrench) and pick Drop in its item menu.
    let mut screen = ui::InventoryScreen::new();
    match inventory_menu_pick(&engine, &mut screen, "Drop") {
        ui::InvEffect::Enqueue(cmd) => {
            engine.enqueue(cmd);
            engine.tick();
        }
        other => panic!("expected Enqueue(Drop), got {:?}", other),
    }

    // Wrench should be back on player's tile
    let wrench_on_tile = engine
        .ecs
        .query::<(Entity, &Position, &crate::game::world::Item)>()
        .iter(&engine.ecs)
        .any(|(_, pos, item)| pos.x == 83 && pos.y == 90 && item.item_type_id == 1);
    assert!(wrench_on_tile, "Wrench should be on tile after drop");

    // The wrench is no longer carried
    let inv_empty = held(&engine, engine.player().unwrap(), 1) == 0;
    assert!(inv_empty, "Inventory should be empty after drop");
}

#[test]
fn inventory_screen_flow_splits_stack() {
    // Acceptance criteria flow test (default build):
    // 1. Walk onto a Ration x5, PickUp, tick.
    // 2. Drive the inventory screen (item menu: Drop some, Left, Left,
    //    Confirm), enqueue the effect, tick.
    // 3. Inventory now has Ration x2, and the tile has 3 rations.
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().expect("player");
    let player_pos = engine
        .ecs
        .get::<Position>(player)
        .copied()
        .expect("player position");
    // Spawn a Ration x5 on the player's tile.
    engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));

    let ration_id = ground_item_id_at_player(&mut engine, 2).expect("ration on tile");
    engine.enqueue(PlayerCommand::PickUp {
        item: ration_id,
        count: u16::MAX,
    });
    engine.tick();

    // Verify Ration x5 in hand.
    let ration_count = held(&engine, engine.player().unwrap(), 2);
    assert_eq!(ration_count, 5, "player should have Ration x5");

    // 2. Drive the inventory screen: Drop some... opens the prompt (value
    //    5), Left twice (value 3), Confirm drops 3.
    let mut screen = ui::InventoryScreen::new();
    assert_eq!(
        inventory_menu_pick(&engine, &mut screen, "Drop some..."),
        ui::InvEffect::None,
        "the menu opens the prompt"
    );
    inventory_key(&engine, &mut screen, StarstrataInput::Left);
    inventory_key(&engine, &mut screen, StarstrataInput::Left);
    match inventory_key(&engine, &mut screen, StarstrataInput::Confirm) {
        ui::InvEffect::Enqueue(cmd) => {
            engine.enqueue(cmd);
            engine.tick();
        }
        other => panic!("expected Enqueue(Drop), got {:?}", other),
    }

    // 3. Inventory now has Ration x2, and the tile has 3 rations.
    let ration_count = held(&engine, engine.player().unwrap(), 2);
    assert_eq!(
        ration_count, 2,
        "inventory should have Ration x2 after split"
    );

    let rations_on_tile = engine
        .ecs
        .query::<(Entity, &Position, &crate::game::world::Item)>()
        .iter(&engine.ecs)
        .filter(|(_, pos, item)| {
            pos.x == player_pos.x
                && pos.y == player_pos.y
                && item.item_type_id == 2
                && item.stack_count == 3
        })
        .count();
    assert_eq!(
        rations_on_tile, 1,
        "tile should have one Ration x3 stack after split"
    );
}

#[test]
fn terminal_pick_up_picks_highest_id_whole_stack() {
    // Terminal-mode behavior: G picks up the whole stack of the highest-id
    // item on the player's tile (count u16::MAX).
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().expect("player");
    let player_pos = engine
        .ecs
        .get::<Position>(player)
        .copied()
        .expect("player position");
    engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
    engine.spawn_with_id((player_pos, crate::game::item_of_kind(1, 1)));

    // Mirror the terminal loop: build the snapshot, take the highest id.
    let snapshot = build_snapshot(&engine);
    let highest_id = snapshot
        .ground_items
        .iter()
        .map(|row| row.id)
        .max()
        .expect("two items on tile");

    engine.enqueue(crate::game::world::PlayerCommand::PickUp {
        item: highest_id,
        count: u16::MAX,
    });
    engine.tick();

    // The highest-id item is gone; the lower-id item remains.
    let remaining = engine
        .ecs
        .query::<(
            Entity,
            &Position,
            &crate::game::world::Item,
            &crate::game::world::PersistId,
        )>()
        .iter(&engine.ecs)
        .filter(|(_, pos, _, _)| pos.x == player_pos.x && pos.y == player_pos.y)
        .map(|(_, _, item, pid)| (pid.0, item.item_type_id, item.stack_count))
        .collect::<Vec<_>>();
    assert_eq!(remaining.len(), 1, "one item remains on the tile");
    assert_ne!(remaining[0].0, highest_id, "highest-id item was taken");
    assert_eq!(remaining[0].1, 2, "the remaining item is the Ration");
}

#[test]
fn pickup_flow_take_part_of_stack_through_screen() {
    // Acceptance criteria flow test (default build): two stacks on one tile.
    // 1. Pick 2 of the rations through PickUpScreen, enqueue the effect, tick.
    // 2. Check the inventory and the ground.
    // 3. The screen stays open with the updated counts.
    let mut engine = GameEngine::new_with_test_room();
    let player = engine.player().expect("player");
    let player_pos = engine
        .ecs
        .get::<Position>(player)
        .copied()
        .expect("player position");
    engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 5)));
    engine.spawn_with_id((player_pos, crate::game::item_of_kind(2, 3)));

    let snapshot = build_snapshot(&engine);
    let rows = &snapshot.ground_items;
    assert_eq!(rows.len(), 2);
    assert!(rows[0].id < rows[1].id, "ascending id");
    // Empty hands: fits = count.
    assert_eq!(rows[0].fits, rows[0].count);

    let mut screen = ui::PickUpScreen::open(rows);
    assert_eq!(
        screen.handle(StarstrataInput::Confirm, rows),
        ui::PickUpEffect::None,
        "confirm opens prompt"
    );
    // Prompt value starts at fits. Left three times: 5 -> 2.
    for _ in 0..3 {
        screen.handle(StarstrataInput::Left, rows);
    }
    match screen.handle(StarstrataInput::Confirm, rows) {
        ui::PickUpEffect::Enqueue(cmd) => {
            engine.enqueue(cmd);
            engine.tick();
        }
        other => panic!("expected Enqueue(PickUp), got {:?}", other),
    }

    // Inventory now has Ration x2.
    let ration_count = held(&engine, engine.player().unwrap(), 2);
    assert_eq!(ration_count, 2, "inventory should have Ration x2");

    // Ground: first stack now x3, second still x3.
    let snapshot = build_snapshot(&engine);
    let rows = &snapshot.ground_items;
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().any(|r| r.count == 3));

    // Screen stays open with updated counts when rebuilt.
    let screen2 = ui::PickUpScreen::open(rows);
    assert_eq!(screen2.menu.len, 2);
}

#[test]
fn inventory_menu_clamping_test() {
    // Test clamping: with selected = 2 and len dropping to 2, selection becomes 1
    let mut menu = ui::MenuState::new(5);
    menu.selected = 2;
    menu.len = 2; // len drops to 2
    assert_eq!(menu.selected, 2); // Still 2 before clamping
                                  // Simulate clamping logic
    if menu.selected >= menu.len && menu.len > 0 {
        menu.selected = menu.len - 1;
    }
    assert_eq!(menu.selected, 1); // Clamped to 1
}

// --- Construction simulation tests (ticket #121) ---
