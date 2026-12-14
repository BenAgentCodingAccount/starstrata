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
- Stacks: moving part of one splits off a new item with a new `PersistId`; a whole stack keeps its entity and id. A stack going into a slot holding the same kind, or into a container, tops up stacks of that kind first (a container's in stored order).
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

## PR plan (sequential, each merged with CI green before the next)

1. **item-stats-defs:** the design doc; the new `ItemDef` fields and every item's stats; about 20 new items; `slots.ron`, `layers.ron`, `encumbrance.ron`, `outfits.ron` with loading and validation tests. No behaviour change, but `SAVE_VERSION` is bumped because the defs are saved.
2. **equipment-core:** carried items become entities; the `Equipment` and `Contents` components; a rules module; the commands; persistence; outfits for the player and crew; construction drawing from what is carried; removing `ItemContainer`; the look window shows gear. Bump `SAVE_VERSION`.
3. **encumbrance:** carried mass; the slowdown for the player and crew; the hard-limit refusals.
4. **paperdoll-ui:** the clickable inventory window as in decision 11; the X key swaps hands.
5. **sprite-layers:** the per-character layer list from `layers.ron` and the worn and held sprite keys; the renderer draws the layers it can resolve.
