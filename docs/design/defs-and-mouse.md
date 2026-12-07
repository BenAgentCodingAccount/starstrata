# Definitions file and mouse controls

Two pieces of work, planned together because the mouse's actions come from
the definitions:

1. **Definitions file (done).** The stats of every kind of thing live in
   human-editable files, and single instances can differ from them.
2. **Mouse controls (next).** Hover to look, left click to use, right click
   for a menu.

## Decisions

| Topic | Decision |
|---|---|
| Where stats live | RON files in `assets/defs/`: `items.ron`, `structures.ron`, `tiles.ron`, `decorations.ron`. |
| When they are read | Once, when a new game starts. The save stores the table, so editing the files changes **new games only**. |
| Per-instance stats | Each instance stores only what differs from its definition (`StatOverrides`): an admin edit now, later an item that changes another item (a sharpening stone doubling a blade's damage). Nothing is copied per instance otherwise. |
| Tiles | Tiles are compact arrays, not entities, so each grid keeps a sparse map of tile → overrides. An entry applies only while the tile is still the kind it was made for. |
| Performance | The tables are a few dozen entries held in memory; a lookup is a short scan with no allocation. Power caches its networks and rebuilds only when tiles, producers, draws or overrides change. |
| Left click | Uses the thing's **default use**, set per kind in the files: `Toggle` (doors, airlocks, machines), `Pilot` (helm), `Browse` (storage), `PickUp` (items, overridable per item kind), `Nothing` (walls, a statue). |
| Left click range | Only the player's own tile and the three tiles in front (straight ahead and the two front diagonals: a wide cone). A near tile you don't face turns you first; a far tile turns you and says "Too far". **E** stays straight ahead only. |
| Right click | A dropdown at the cursor: use, Build (sub-menu), Deconstruct, Pick up, Inspect (crew: passive, never disturbs them; Talk comes later), and **Detailed look** on every tile and object. |
| Hover | Outlines the tile and shows a tooltip in the bottom right: name and state ("Door (open)"), powered or not, items on the tile, crew name and role. With F3 on it adds air, temperature, light, power network, coordinates and grid. Dark tiles show "Too dark to see". Looking works at any range for now; later, detail falls off with distance. |
| Detailed look | A larger window for any tile or object. For now about the tooltip's information; game systems add what can be observed passively. |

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
- `tests/save_format.rs` uses a fixed hand-built table, so editing the files
  never changes the save-format fingerprint.
- Tests that check today's numbers (a ration stacks to 10, the demo's pinned
  hashes) read the built-in copy, so changing a number those tests rely on
  means updating them, like any other intended behaviour change.
- An admin mode that edits stats in a running game is later work: it would
  write `StatOverrides` (one instance) or the save's `Defs` (every instance
  of a kind).
