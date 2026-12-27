# Inventory, equipment and paperdoll: agreed design

Settled with the maintainer on 2026-12-14. Each PR in the plan below keeps this file current.

## Source: /tg/station (copy names and rules, never code or art)

tg is AGPL (code) and CC BY-SA (art). We copy slot names and rules only and write our own Rust.

## Decisions

1. **Slots: the full tg set, 19 slots.** Left hand, right hand, back, belt, ID, jumpsuit (tg ICLOTHING), outer suit (OCLOTHING), suit storage, gloves, glasses (EYES), ears, mask, head, shoes (FEET), neck, left pocket, right pocket, handcuffs, legcuffs. The slot *kinds* are a Rust enum (`EquipSlot`). Every rule about a slot lives in `assets/defs/slots.ron`: its name, its max item volume, which slot it needs worn, and its sprite layer.
2. **Weight and volume are numbers, not tg size classes.** Each item kind has `mass_g` (grams, u32) and `volume_ml` (millilitres, u32), both integers for determinism. A stack's mass and volume are the per-unit value times the count. Every item kind must have both, and a defs test enforces it.
3. **Containers.** An item kind may have `storage: Some((capacity_ml: .., max_item_ml: ..))`. An item fits when its volume ≤ `max_item_ml` and the contents' total volume stays ≤ `capacity_ml`. An optional `allows` tag list restricts what goes in (belts, suit storage). Pockets work the same way through the slot's max volume (tg: pockets take small items, about 1 L here).
4. **Nesting is full, as in tg.** A box fits in a backpack. A backpack is too big for another backpack's `max_item_ml`. A container can never go inside itself or inside anything it contains. Carried items are entities, so a dropped container keeps its contents.
5. **Overweight: slow, then refuse.** Carried mass is everything in hands, worn and nested. `assets/defs/encumbrance.ron` holds a soft limit, tiers of extra ticks per step, and a hard limit. Above the soft limit each step takes extra ticks (it adds to `MoveSpeed::ticks_per_step` for crew, and the player's steps wait the same way without losing input). A pickup, equip or store that would push the total past the hard limit is refused.
6. **Inventory works as in tg.** The flat `ItemContainer::new(10)` goes away. You carry what is in your hands, in your worn slots and inside worn containers. New games start the player in an outfit (jumpsuit, backpack, belt, ID, shoes, ...), with the old starting items in the backpack. Building costs and refunds draw from everything carried, in a fixed order: active hand, other hand, then worn slots in enum order, depth-first through containers in their stored order.
7. **Hands: two, one active.** `SwapHands` (key X, as in tg) toggles the active hand. A pickup goes to the active hand, then the other hand, then the first worn storage that fits (tg's quick-store). Later tool use reads the active hand.
8. **Equipment works on any entity.** `Equipment` (the hands plus the slots) and `Contents` are components, and every rule is a pure function on `(world, who, ...)`. The player's commands resolve through the same functions, so crew AI intents can call them later.
9. **Crew get outfits now.** `assets/defs/outfits.ron`, keyed like `characters.ron` (`who`, `role`), gives each outfit's starting worn items and contents. The look window shows a crew member's gear. Crew AI does not use gear yet.
10. **tg's dependency rules, all of them, as data.** ID, belt and both pockets need a jumpsuit worn. Suit storage needs an outer suit and only takes items whose tags the suit's `suit_storage_allows` lists. Taking off the jumpsuit or the suit drops whatever depended on it at the wearer's feet. tg does the same.
11. **The UI is a paperdoll plus container panes, all clickable.** On the left, a body-shaped grid of slots. On the right, one pane per open container: the backpack, the belt, and a box opened inside the backpack. Left-click an item to take it into the active hand. Left-click a slot or pane while holding something to put it there. Right-click for a menu: equip, drop, open, split. Hovering shows the name, mass and volume, and a carried-mass bar shows the soft and hard limits. The keyboard keeps working, and the terminal renderer stays usable by keyboard.
12. **Sprite layers use tg's order, as data.** `assets/defs/layers.ron` lists the draw order from bottom to top: body, jumpsuit, ID, gloves, shoes, ears, suit, glasses, belt, suit storage, neck, back, hair, mask, head, handcuffs, legcuffs, hands. It also holds per-heading overrides: when facing north the back item draws over the body, and the hands swap sides. An item kind may name a `worn_sprite` (the sprite of it on the body, with the same `_s/_n/_e` heading suffixes as characters) and a `held_sprite`. The renderer builds an ordered layer list per character and draws each layer whose key resolves in the `SpriteRegistry`, skipping missing keys silently. With no art yet nothing visible changes, but gear shows the moment art lands.
13. **Old saves are refused.** Every save-format change bumps `SAVE_VERSION` and appends to `SAVE_FORMAT_HISTORY`. There is no migration.
14. **New item kinds: one per slot, plus a box and handcuffs.** That is about 20 basic items (jumpsuit, armour vest with suit storage, gloves, mesons, headset, gas mask, hard hat, work boots, tie, ID card, toolbelt, backpack, box, handcuffs, leg cuffs or bola, ...) with plausible real masses and volumes. They have no art and draw as the generic item.

## Item def fields (added to `ItemDef`, all with serde defaults except mass and volume)

- `mass_g: u32`, `volume_ml: u32`: required.
- `slots: Vec<EquipSlot>`: the worn slots it can go in. Hands are implied for anything a hand can lift. Pockets and suit storage are decided by volume and tags.
- `storage: Option<StorageDef { capacity_ml, max_item_ml, allows: Vec<String> }>`.
- `tags: Vec<String>`, for example `tool`, `tank`, `card`.
- `suit_storage_allows: Vec<String>`: for outer suits only.
- `worn_sprite: String`, `held_sprite: String`: empty means none.

## Data files (PR 1)

- `EquipSlot` lives in `src/game/equipment/slot.rs`; the tables load into `Defs` (`src/game/defs/`: `items.rs`, `slots.rs`, `layers.rs`, `encumbrance.rs`, `outfits.rs`), each file documents its fields in its header.
- `slots.ron`: per slot `name`, `max_volume_ml`, `fit` (`Listed`: the item's `slots` names it; `Any`: anything up to the size, for hands and pockets; `SuitStorage`: a tag the worn suit's `suit_storage_allows` lists), `allows` (tags; handcuffs take `restraint`, legcuffs `legcuff`), `requires` (the slot that must be worn) and `drawn` (pockets are not).
- `layers.ron`: `base` (bottom to top; `Body`, `Hair`, `Slot(..)` for every drawn slot once) and `headings` (`raise: [(layer, above)]`, `swap_hands`). `Defs::layer_order(heading)` applies them.
- `encumbrance.ron`: `soft_g`, `hard_g`, `tiers: [(from_g, extra ticks)]`; `Defs::extra_step_ticks(mass_g)`.
- `outfits.ron`: `who`, `role`, `worn: [(slot, item, contents: [(id, count)])]`, checked at load to fit as written.

## Commands

- `PickUp { item, count }`: as today, but into the hands or quick-store.
- `Drop { item: PersistId, count }`: any carried item, by id.
- `MoveItem { item: PersistId, count, to: ItemPlace }`, where `ItemPlace` is `Hand(Left|Right)`, `Slot(EquipSlot)` or `Container(PersistId)`. This one command covers equip, unequip and store.
- `SwapHands`.

All of these resolve in the item system through the shared rule functions.

## Equipment core (PR 2)

- `src/game/equipment/`: `Equipment` (one `Option<Entity>` per slot, hands included, and the active `Hand`; tg's default active hand is the left) and `Contents` (a container's items in stored order) in `components.rs`; reading in carried order and mass in `carried.rs`; the rules in `rules.rs` (`can_move`, `move_item`, `equip`, `unequip`, `store`, `take_out`, `pick_up`, `pickup_room`, `drop_item`, `swap_hands`), returning a `Refusal`; costs and refunds by kind in `stock.rs`; outfits in `outfit.rs`.
- One source of truth: a carried item has no `Position` and exactly one slot or `Contents` names it; there is no back-reference. Loading refuses a save that breaks this (`persistence/carried.rs`). A `Contents` is never empty.
- Sizes: a slot's `max_volume_ml` and a container's `max_item_ml` are compared with one item's volume; a container's `capacity_ml` with each stack's volume times its count. A container's own volume does not grow with what it holds.
- Stacks: moving part of one splits off a new item with a new `PersistId`; a whole stack keeps its entity and id. A stack going into a slot holding the same thing, or into a container, tops up stacks of that first (the same is kind and variant both, [crafting.md](crafting.md): `Item::is_same`) (a container's in stored order).
- Quick-store (a pick-up with both hands busy) uses worn containers only, in carried order (slot order, depth-first); pockets and containers held in a hand are not used.
- Emptying a worn slot drops, at the wearer's feet, whatever was in a slot that `requires` it, recursively; containers keep their contents.
- Building costs come from everything carried in carried order; refunds are picked up into the hands and worn storage, the rest stays on the ground.
- The inventory screen lists everything carried, indented by depth; its number keys and Enter drop a row's whole stack (rebuilt in PR 4).

## Encumbrance (PR 3)

- Carried mass is summed on demand (`equipment::carried_mass_g`), never cached, so it can't go stale. `src/game/equipment/load.rs`: `extra_step_ticks(world, who)`, `free_mass_g`, `mass_room(world, who, item)`.
- Exactly the soft limit is no slowdown; one gram more takes the first tier.
- Crew: each step (and each door opened or closed, which costs a step) takes `MoveSpeed::ticks_per_step` plus the extra ticks, read fresh at every step.
- Player: a move or climb that changes where the player stands while encumbered sets their `StepCooldown` (the crew's component, already saved) to the extra ticks; it falls by one each tick and is removed at 0. While it is above 0, `movement_system` resolves no move: a queued (or held) `Move` or `Climb` stays at the front of the queue and goes ahead on the first tick after the wait, so input is never dropped. A step with `n` extra ticks is followed by `n` ticks of waiting. Turns (`Face`) still apply at once (a `Face` + `Move` pair turns now and moves after the wait); blocked moves and walking into a door cost no wait. Commands queued after the waiting move wait behind it (FIFO). No save-format change: the player has a `StepCooldown` only while waiting, and an unencumbered game's state and hashes are unchanged.
- Hard limit: only a pick-up from the ground adds mass (moves between one's own slots and containers don't change the total). A pick-up takes the most of a stack that keeps the total at or under `hard_g`, as volume-limited pick-ups do; an item with something inside it goes whole or not at all. With room for none it is refused with `Refusal::TooHeavy` (or `NoRoom` when there is no space either). `pickup_room` includes the mass limit. Refunds (`stock::give`) go through the pick-up, so what would be too heavy stays on the ground.
- Outfits are dressed directly and are not checked against the limits; the built-in ones start everyone below the soft limit (tested).
- Read-only view: `GameEngine::load_of(who) -> LoadView { mass_g, soft_g, hard_g, extra_step_ticks, step_wait }` (`src/game/view/load.rs`) for PR 4's carried-mass bar. No HUD readout yet.

## Paperdoll UI (PR 4)

- `src/render/ui/inventory/`: the screen as plain data (no font needed), so layout, clicks and keys are tested in the default build. `InventoryView::of_player` reads the engine once per input or frame; `Layout` places everything in framebuffer pixels and says which `Spot` (a slot, a pane row or a pane header) a pixel is on. Layout lives in the render code, not in defs.
- Paperdoll: a 5 x 5 grid shaped like a person facing the viewer, so their right hand and pocket are on the screen's left (as in tg): glasses, head, ears on top; back, mask, neck, ID; right hand, suit, jumpsuit, suit storage, left hand; gloves, pockets, belt, handcuffs; shoes and legcuffs at the bottom. Each box shows the slot's name (`slots.ron`) and the item's name and count (text; no item icons yet). The active hand is highlighted; a slot whose `requires` is empty is dimmed.
- Panes: one per open container, down a column right of the paperdoll, wrapping into a new column at the window's bottom. Worn containers (not in a hand) are open unless closed; any other carried container opens from its menu. A pane lists what is directly inside, with counts, under a header with litres used of capacity; a container row is marked `+`.
- Mass bar under the paperdoll: full width is the hard limit, a mark at the soft limit, fill green up to it and amber past it, with the mass, the limits and the current slowdown (`GameEngine::load_of`).
- Left click (or Enter on the cursor): with the active hand empty, an item comes into it (`MoveItem` to `Hand(active)`); with something held, it goes to the clicked slot, into the clicked pane's container (header or any row), or into the container worn in a clicked slot (a click on the backpack stores in it, as in tg). The active hand itself does nothing. In the terminal a click off the screen's panel closes it; in the window it is the world's (see the panel below).
- Right click (or M on the cursor): the item menu: `Equip: <slot>` for each slot its kind lists, plus pockets and suit storage when the rules allow; `Put in hand`; `Open`/`Close` for containers; `Drop`; `Drop some...` (the quantity prompt) for stacks; `What it is` (the window about the item, [ui.md](ui.md#the-window-about-an-item)); `Swap hands`. Rows the rules would refuse are dimmed.
- Refusals: every move is checked first with the rules, read-only (`GameEngine::can_move_item`, the same `can_move` the item system runs). A refused one sends no command and shows the `Refusal` in words (`refusal_text.rs`, in render) until the next action. Hover (or the cursor) shows the item's name, mass (kg) and volume (L), and how full a container is.
- Keys: arrows (or WASD) move the cursor (nearest box that way on the paperdoll, right into the panes, up and down through every pane's header and rows, left back to the paperdoll); Enter is a left click, M the item menu, X swaps hands (also in the game, as in tg), number keys pick that row of the cursor's pane, I or Esc closes. All actions are queued commands; the screen never changes the world.
- Terminal: I opens the same screen as text over the map (`src/app/terminal_inventory.rs`; the terminal prints `TextBlock` elements), driven by the same keys.
- Window glue: `src/app/graphics/screens/inventory.rs` (the `Screen` impl; the popup is the last element and is hit-tested as a menu; `Screen::point` gives the screen the mouse's position for hover).
- Window panel (`src/app/graphics/inventory_panel/`, as in Project Zomboid): the inventory is not a screen on the stack but an always-there panel. It starts collapsed to a tab at the window's bottom-left (`ui/inventory/tab.rs`); clicking the tab, or I, opens it just above the tab, and the tab, I or the title bar's `-` button collapses it. While it is open the game goes on: walking, zoom and clicks off the panel act on the world, and the hovered tile is not shown under it. It takes mouse clicks only; keys stay with the game (X still swaps hands, a number key only opens it) except while its item menu or quantity prompt is open, which Esc closes. So the keyboard cursor is the terminal's only. Dragging the title bar moves it, keeping part of the bar on screen (`clamp_origin`); `InventoryScreen::origin` keeps the spot until the game quits (not saved). The panel's shape depends on the window only, so `Layout::at` at any spot is the default layout moved.

## Sprite layers (PR 5)

Groundwork only: no gear art exists yet, so the window draws exactly what it drew before; gear shows the moment art lands.

- **Data flow.** `Thing` (`src/game/view/`) carries `gear: Gear`, the item kind in each slot of anything with `Equipment` (the player and crew), plain `Copy` data with no sprites. Each snapshot (`src/render/snapshot/entities.rs`) turns it into `RenderEntity::layers`, a fixed array of sprite ids bottom to top (`SpriteLayers`, at most `MAX_LAYERS` = 19 slots + body + hair; no allocation). Since layers are rebuilt every snapshot, equipping shows on the next frame. Other things have no layers and draw their one `sprite`.
- **Layer order source.** `layers.ron` through `Defs::layer_order(heading)`, read once per snapshot for the four headings (`LayerOrders`, `src/render/snapshot/layers/`). `Body` is the character's own sprite; `Hair` has no data yet (`hair_sprite()` is the hook: return a hair sprite id there and it draws in its place); `Slot(s)` is the item in `s`. The order follows the character's heading in the simulation; on a grid docked a quarter turn round the images turn but the order does not (a follow-up if it shows once art exists).
- **Sprite ids.** `SpriteRegistry::gear(kind, slot)` (`src/render/sprite_registry/gear.rs`): after the decorations come every item's worn id, then every item's left, right and (for a gun) two-handed held ids, so ids are resolved by a short scan with no strings formatted per frame. A hand slot uses the item's `held_sprite` for that hand, any other slot its `worn_sprite`.
- **Files.** Keys are paths under `assets/sprites/` without the extension, as `sprite` keys are. Gear is drawn per heading, west mirrored, sized and anchored as a character (1 x 1.5 tiles, standing on its tile), so a picture lines up with the body sprite pixel for pixel.
  - Worn: `worn_sprite: "entities/worn/<name>"` loads `assets/sprites/entities/worn/<name>_s.png`, `<name>_n.png` and `<name>_e.png`.
  - Held: `held_sprite: "entities/held/<name>"` loads `<name>_l_s.png`, `<name>_l_n.png`, `<name>_l_e.png` for the left hand and `<name>_r_*.png` for the right (`HELD_SUFFIX`). Facing north the hands swap places in the order (`swap_hands`), but each hand keeps its own picture. A gun also loads `<name>_w_*.png`, drawn while both hands are on it (`WIELDED_SUFFIX`); facing north that one goes under the body, which hides the gun held out in front.
- **Missing art.** A key whose file fails to load gets one warning when sprites load and is never registered; the renderers skip a layer with no images (no magenta stand-in, which is only for a missing body). The terminal view is unchanged.
- **Renderers.** Both window paths (the CPU `SpriteRenderer::draw` and the GPU quads in `gpu/batch/entities.rs`) sort entities as before and draw each entity's layers in order at its foot, in the same pass. With only the body resolvable the draw is the body alone, pixel-identical to before (tested in `sprite_renderer/layer_tests.rs` and `gpu/batch/layer_tests.rs`).
- **How an artist adds a worn sprite.** Draw the three images at the character sprites' size, save them as `assets/sprites/entities/worn/hard_hat_{s,n,e}.png`, and set `worn_sprite: "entities/worn/hard_hat"` on the item in `items.ron` (a new game picks it up: defs are saved). For something held, add `held_sprite: "entities/held/<name>"` and the six `_l_`/`_r_` images. To give a new slot a layer, mark it `drawn` in `slots.ron` and add `Slot(<slot>)` at its place in `layers.ron`'s `base` (validation insists on both).

## PR plan (sequential, each merged with CI green before the next)

1. **item-stats-defs:** the design doc; the new `ItemDef` fields and every item's stats; about 20 new items; `slots.ron`, `layers.ron`, `encumbrance.ron`, `outfits.ron` with loading and validation tests. No behaviour change, but `SAVE_VERSION` is bumped because the defs are saved.
2. **equipment-core:** carried items become entities; the `Equipment` and `Contents` components; a rules module; the commands; persistence; outfits for the player and crew; construction drawing from what is carried; removing `ItemContainer`; the look window shows gear. Bump `SAVE_VERSION`.
3. **encumbrance:** carried mass; the slowdown for the player and crew; the hard-limit refusals.
4. **paperdoll-ui:** the clickable inventory window as in decision 11; the X key swaps hands.
5. **sprite-layers:** the per-character layer list from `layers.ron` and the worn and held sprite keys; the renderer draws the layers it can resolve.

## Containers outside the inventory

- **Opening them.** A container item on the floor (a box, a dropped backpack) and a storage unit open as a pane of the inventory panel: right-click the tile, **Open Box** or **Open storage**; left-clicking a Storage tile opens it too. The panel opens with the pane, named "(nearby)". Items move in and out with the same clicks as carried panes; Drop is not offered for what is in a nearby pane.
- **Reach** (`src/game/equipment/outside.rs`): on the opener's tile or one of the eight around it, on their grid and level, whichever way they face. The window closes the pane once the container is out of reach (`InventoryPanel::prune`), so walking away closes it. Taking items onto the character from outside keeps the hard mass limit, as a pick-up does.
- **Storage units** (`src/game/storage/`): every tile whose kind has `storage` in `tiles.ron` (Storage: 100 L, items up to 25 L) has one `StorageUnit` entity on it, not an item and carried by nobody, whose `Contents` are hidden from the floor. The demo builds them at the end (`storage::spawn_units`) and stocks the storage room's rations and batteries inside; finishing a build or deconstruct syncs the tile's unit, and a removed one drops what it held on the tile. SAVE_VERSION 29 saves the marker.
- **Saves**: what is inside a container on the ground or a storage unit loads (before, a dropped filled container was refused on load).
