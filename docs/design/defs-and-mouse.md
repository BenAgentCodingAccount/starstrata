# Definitions file and mouse controls

Two pieces of work, planned together because the mouse's actions come from
the definitions:

1. **Definitions file (done).** The stats of every kind of thing live in
   human-editable files, and single instances can differ from them.
2. **Mouse controls (done).** Hover to look, left click to use, right click
   for a menu.

## Decisions

| Topic | Decision |
|---|---|
| Where stats live | RON files in `assets/defs/`: `items.ron`, `structures.ron`, `tiles.ron`, `decorations.ron`, `routines.ron`. |
| When they are read | Once, when a new game starts. The save stores the table, so editing the files changes **new games only**. |
| Per-instance stats | Each instance stores only what differs from its definition (`StatOverrides`): an admin edit now, later an item that changes another item (a sharpening stone doubling a blade's damage). Nothing is copied per instance otherwise. |
| Tiles | Tiles are compact arrays, not entities, so each grid keeps a sparse map of tile → overrides. An entry applies only while the tile is still the kind it was made for. |
| Performance | The tables are a few dozen entries held in memory; a lookup is a short scan with no allocation. Power caches its networks and rebuilds only when tiles, producers, draws or overrides change. |
| Left click | Uses the thing's **default use**, set per kind in the files: `Toggle` (doors, airlocks, machines), `Pilot` (helm), `Browse` (storage), `PickUp` (items, overridable per item kind), `Nothing` (walls, a statue). |
| Left click range | Only the player's own tile and the three tiles in front (straight ahead and the two front diagonals: a wide cone). A near tile you don't face turns you first; a far tile turns you and says "Too far". **E** stays straight ahead only. |
| Right click | A dropdown at the cursor: use, Build (sub-menu), Deconstruct, Pick up, Inspect (crew: passive, never disturbs them; Talk comes later), Climb, and **Detailed look** on every tile and object. On a dark tile only what can be felt for is offered: use (a door or a switch), Climb, and Detailed look; no Pick up, Inspect, Build or other site rows. |
| Hover | Outlines the tile and shows a tooltip in the bottom right: name and state ("Door (open)"), powered or not, items on the tile, crew name and role. With F3 on it adds air, temperature, light, power network, coordinates and grid. Dark tiles show "Too dark to see". Looking works at any range for now; later, detail falls off with distance. |
| Detailed look | A larger window for any tile or object. For now about the tooltip's information; game systems add what can be observed passively. |
| Menus | Every open menu follows the mouse: hovering a row selects it, a click picks it, the scroll wheel moves the selection, and a click outside closes it. Screens (inventory, pick-up, build, helm, detailed look) have a close **x** at the right of their title. The quantity prompt's rows are buttons: `- 1`, the value, `+ 1`, `All`, `OK` (Enter presses the selected one, which starts on OK). |

## As built: definitions (PR 1)

- `src/game/defs.rs`: `Defs` (a resource in the ECS world), `ItemDef`,
  `StructureDef`, `TileDef`, `DecorationDef`, `Use`, `Stat` and
  `StatOverrides`. `Defs::builtin()` is the files as compiled in (tests,
  headless runs); `Defs::load_dir` reads them from disk. Both validate:
  unique ids, one entry per `Structure` and `TileKind`, costs that name
  defined items, stacks of at least one. A mistake names the file and the
  problem.
- A new game in `main` reads `assets/defs/`. A missing folder falls back to
  the built-in copy; a file with a mistake stops the launch with the reason.
- What reads definitions now: item names and stack sizes, structure names
  and costs (build, cancel, deconstruct refunds, the build menu), tile
  names, machine and lamp power draw, reactor output. Interactions are
  defined (`default_use`) but not used until the mouse work.
- Overrides in use: `Stat::PowerOutput` on a decoration entity and
  `Stat::PowerDraw` on a tile (`Grid::tile_overrides`). New stats are new
  `Stat` variants.
- Items still carry `max_stack` on each `Item` (as before); moving it to a
  definition-plus-override stat waits until items have a second stat.
- Saves (version 13) hold the definitions, entity overrides and tile
  overrides. The game plays exactly as before: entities, power and light
  after 3000 demo ticks match the previous version.

### Editing the files

- Edit a file, then start a new game: existing saves keep their own copy.
- `tests/integration/save_format.rs` uses a fixed hand-built table, so editing the files
  never changes the save-format fingerprint.
- Tests that check today's numbers (a ration stacks to 10, the demo's pinned
  hashes) read the built-in copy, so changing a number those tests rely on
  means updating them, like any other intended behaviour change.
- An admin mode that edits stats in a running game is later work: it would
  write `StatOverrides` (one instance) or the save's `Defs` (every instance
  of a kind).

## As built: mouse controls (PR 2)

- **Simulation.** `PlayerCommand::UseTile { dx, dy }` is a left click on a
  tile in reach: `Heading::reaches` is the player's own tile, the faced tile
  and the two front diagonals. `interact_system` takes it with `Interact`
  (`E`, straight ahead only) and follows the tile's `default_use`: `Toggle`
  toggles, `Pilot` takes the helm, anything else does nothing. Straight
  ahead a click is exactly `E` (a construction site is worked on, a docked
  port reaches across). `PickUp` now takes an item anywhere in reach, not
  only on the player's tile. Saves are version 14 (command code 12).
- **Looking.** `GameEngine::look_at(x, y)` (`src/game/look.rs`) is a
  read-only `TileLook` of one view-grid tile: kind, name, use and state,
  power draw and whether it is powered, the decoration, items, crew (role
  and what they are doing), the player, a site, light, air, and the power
  network it is on (found afresh for that one tile). The game loop keeps
  the hovered tile's look until the cursor moves or the game ticks.
- **Presentation.** `src/render/mouse.rs` decides everything from a
  `TileLook` and is tested headless: `reach` (cone, or straight ahead for
  building), `left_click`, `ContextMenu` and `apply_choice`, the tooltip
  lines and `LookScreen` (detailed look and crew inspect). A left click
  turns a near, unfaced player first and acts on the next click; a menu
  choice turns and acts in one go, since it was explicit.
- **Drawing.** `UiElement::TileOutline` outlines the hovered tile,
  `Anchor::BottomRight` places the tooltip, and `ui_draw::menu_layout` lays
  out a menu for both drawing and `menu_hit`, so a click lands on the row
  drawn. Every keyboard menu takes clicks too.
- **Window.** The winit handler tracks the cursor and the window size and
  turns button presses into `StarstrataInput::MouseLeft` and `MouseRight`
  (window pixels); the loop scales them to framebuffer pixels and the
  camera turns them into a tile.
- **Not yet.** Decorations' own `default_use` is shown but not acted on
  (no decoration has one); `Browse` (storage) opens the detailed look until
  containers have contents; detail does not yet fall off with distance; a
  helm's pilot can look but not use.


## As built: object footprints

- **Rule.** An object (a decoration: the reactor) covers every tile of its
  footprint, and each one behaves as if the object stood there. A
  decoration's `size: (w, h)` in `decorations.ron` reaches `w` tiles right
  of the tile it stands on and `h` tiles up, the way its sprite is drawn.
  The reactor is `(2, 2)`. Later, a kind may mark single tiles of its
  footprint as special (a console used from one tile only), and footprints
  will turn with a heading.
- **Code.** `src/game/objects/` holds the one primitive the rules below
  share: `footprint`, `covers` and `object_at` (which object covers a tile;
  the lowest anchor wins should two overlap). `objects_system` runs first
  each tick and rebuilds each level's tiles blocked by objects
  (`Level::blocked_by_object`, derived and never saved).
- **On every footprint tile:**
  - *Look.* `look_at` shows the object (the tooltip, look window and menus
    read it).
  - *Walking.* A kind with `walkable: false` blocks the player
    (`Level::is_blocked`) and crew (`crew_can_stand`, used by every path
    search and step).
  - *Building.* The site menu and `place_site_system` offer only
    Deconstruct (`site_options_at`).
  - *Deconstruct.* A Deconstruct site on any tile takes the normal work
    time, then removes the object and refunds its `cost` (the reactor: 5
    steel sheets and 3 machine parts). The tile under it stays. Its power
    and light stop at once.
  - *Power.* A cable beside any footprint tile takes its output
    (`power::Producer` carries the size).
  - *Light.* Every footprint tile gives off its light.
- **Saves.** Version 23: `DecorationDef` gains `size`, `walkable` and
  `cost`. The demo's pinned hashes moved; no crew spot lies on a reactor's
  footprint, and crew walk round them.
