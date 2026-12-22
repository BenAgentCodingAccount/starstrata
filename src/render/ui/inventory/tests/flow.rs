//! Whole flows: the screen driven over a real engine, its commands queued
//! and ticked.

use super::super::*;
use crate::game::equipment::EquipSlot;
use crate::game::GameEngine;
use crate::render::StarstrataInput as I;

/// Send `input` to `screen` over `engine`'s player, then queue and tick
/// what it decides.
fn drive(engine: &mut GameEngine, screen: &mut InventoryScreen, input: InvInput) -> InvEffect {
    let view = InventoryView::of_player(engine, &screen.open).expect("a player");
    let effect = screen.handle(
        input,
        &InvCx {
            view: &view,
            rules: &EngineRules(engine),
            win: (1280, 720),
            target: Default::default(),
        },
    );
    if let InvEffect::Enqueue(command) = effect {
        engine.enqueue(command);
        engine.tick();
    }
    effect
}

fn click(engine: &mut GameEngine, screen: &mut InventoryScreen, spot: Spot) -> InvEffect {
    let view = InventoryView::of_player(engine, &screen.open).unwrap();
    let r = Layout::new(&view, (1280, 720)).rect_of(spot).unwrap();
    let at = (r.x + 4, r.y + 4);
    drive(engine, screen, InvInput::Click { at, right: false })
}

fn worn(engine: &GameEngine, slot: EquipSlot) -> Option<String> {
    let player = engine.player().unwrap();
    engine
        .equipment_of(player)
        .into_iter()
        .find(|s| s.slot == slot)
        .map(|s| s.item.name)
}

#[test]
fn the_player_takes_off_the_jumpsuit_and_puts_it_back_on_by_clicks() {
    let mut engine = GameEngine::new_demo_scene();
    let mut screen = InventoryScreen::new();
    assert_eq!(
        worn(&engine, EquipSlot::Jumpsuit).as_deref(),
        Some("Grey Jumpsuit")
    );
    let view = InventoryView::of_player(&engine, &screen.open).unwrap();
    assert_eq!(view.slot(EquipSlot::Belt).needs, None);
    assert_eq!(view.panes.len(), 2, "backpack and belt open by default");

    // Empty hand: the jumpsuit comes into the active hand; what needed it
    // (ID, belt, pockets) falls at the player's feet.
    click(&mut engine, &mut screen, Spot::Slot(EquipSlot::Jumpsuit));
    assert_eq!(worn(&engine, EquipSlot::Jumpsuit), None);
    assert_eq!(
        worn(&engine, EquipSlot::LeftHand).as_deref(),
        Some("Grey Jumpsuit")
    );
    let view = InventoryView::of_player(&engine, &screen.open).unwrap();
    assert_eq!(view.slot(EquipSlot::Belt).needs, Some(EquipSlot::Jumpsuit));
    assert_eq!(view.panes.len(), 1, "the dropped belt's pane is gone");

    // Holding it: a click on the slot wears it again.
    click(&mut engine, &mut screen, Spot::Slot(EquipSlot::Jumpsuit));
    assert_eq!(
        worn(&engine, EquipSlot::Jumpsuit).as_deref(),
        Some("Grey Jumpsuit")
    );
    assert_eq!(worn(&engine, EquipSlot::LeftHand), None);
}

#[test]
fn the_item_menu_equips_a_spare_jumpsuit_from_the_backpack() {
    let mut engine = GameEngine::new_demo_scene();
    let player = engine.player().unwrap();
    let mut screen = InventoryScreen::new();
    // Take the worn jumpsuit off and drop it, then put a spare in the pack.
    click(&mut engine, &mut screen, Spot::Slot(EquipSlot::Jumpsuit));
    drive(&mut engine, &mut screen, InvInput::Key(I::SwapHands));
    let at = engine
        .ecs
        .get::<crate::game::world::Position>(player)
        .copied()
        .unwrap();
    crate::game::equipment::stock::give(&mut engine.ecs, player, at, 25, 1);
    let view = InventoryView::of_player(&engine, &screen.open).unwrap();
    let spare = view
        .slots
        .iter()
        .filter_map(|s| s.item.as_ref())
        .find(|i| i.name == "Engineering Jumpsuit")
        .map(|i| i.id)
        .expect("the spare goes to the free hand");

    // Right click it (M on the cursor), pick "Equip: Jumpsuit".
    screen.cursor = Spot::Slot(EquipSlot::RightHand);
    drive(&mut engine, &mut screen, InvInput::Key(I::ItemMenu));
    let Some(Popup::Menu(menu)) = &screen.popup else {
        panic!("menu");
    };
    assert_eq!(menu.item, spare);
    let row = menu
        .labels()
        .iter()
        .position(|l| *l == "Equip: Jumpsuit")
        .expect("offered its slot");
    assert_eq!(menu.rows[row].refused, None, "the slot is free");
    drive(
        &mut engine,
        &mut screen,
        InvInput::Popup(PopupHit::Row(row)),
    );
    assert_eq!(
        worn(&engine, EquipSlot::Jumpsuit).as_deref(),
        Some("Engineering Jumpsuit")
    );
}

#[test]
fn the_rules_refusal_shows_before_any_command_is_sent() {
    let mut engine = GameEngine::new_demo_scene();
    let mut screen = InventoryScreen::new();
    // The ID card into the active hand, then onto the head: no.
    click(&mut engine, &mut screen, Spot::Slot(EquipSlot::Id));
    assert_eq!(
        worn(&engine, EquipSlot::LeftHand).as_deref(),
        Some("Assistant ID")
    );
    let tick = engine.tick_count();
    let effect = click(&mut engine, &mut screen, Spot::Slot(EquipSlot::Head));
    assert_eq!(effect, InvEffect::None);
    assert_eq!(engine.tick_count(), tick, "nothing was queued");
    assert_eq!(screen.refusal.as_deref(), Some("It doesn't fit there"));
}
