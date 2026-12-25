# The subfloor layer

Things laid under the floor plating, such as power cables, live on a layer
of their own beneath each tile. A tile's kind says what it is (floor, wall,
bare subfloor, ...), and its subfloor set says what is laid under it.
Three layers of power cable are the first kinds of laid thing; pipes and
signal wires can follow without touching the tile kinds.

## Lanes

A tile is 32 pixels across, and every layer has a lane of its own in it, the
same one along and across, so that all of them can run side by side:

- **Pipes** (five layers, to come): 3 pixels wide, from pixel 2, 8, 14, 20
  and 26.
- **Power cable**: 2 pixels wide, in the gaps, from 18 (layer 1, yellow), 6
  (layer 2, red) and 29 (layer 3, white).
- **Signal wires** (three layers, to come): 1 pixel wide, at 1, 12 and 24.

Nothing touches the tile's edge but where it runs on to the next tile.

A node marks where a run ends or forks; lines that only cross have none
(`_lane` in `art/draw/ways.py`).

## Data

- `SubfloorKind` (`src/game/world/subfloor.rs`) names each kind of laid thing.
  `SubfloorSet` is a bit set of kinds, one per tile, kept by each `TileMap`
  (`laid`, `set_laid`, `lay`). Changing it bumps the map's `generation`, so
  caches that key on it (power networks) rebuild.
- Rules of each kind are in `assets/defs/subfloor.ron` (`SubfloorDef`): its
  name, what it costs to lay, the tile kinds it can be laid on (`lays_on`),
  the tile kinds its pieces join up with (`joins`), and its art (`sprite`,
  a folder of 16 mask pieces).
- Saves keep each level's `laid` bits (`LevelRecord.laid`, SAVE_VERSION 36).
  Unknown bits are refused on load. Two bytes a tile since SAVE_VERSION 89.

## Rules (`src/game/subfloor/`)

- A kind can be laid only where its tile is one it `lays_on`. Cables lay on
  bare subfloor only: lift the plating first.
- A plan can also lay or take up beneath whatever stands on a subfloor
  (`under_cover`): a floor, a wall, a machine. No menu offers it; the free
  camera's tools plan it, and it goes at half the speed.
- `TakeUp` removes a laid thing and refunds its cost. Laying and taking up
  are construction sites like any other (`SiteAction::Lay` and `TakeUp`).
- Deconstructing a floor bares the subfloor and keeps what was laid under
  it. Deconstructing the bare subfloor takes up what lies on it too, and
  gives back the cost of both. Taking down a dragged area takes
  the cables up first, one layer at a time.
- Power treats every tile with a cable laid as part of a network, whatever
  the tile above (`src/game/power/`).
- Each cable layer has its own networks: cables join only their own layer.
  A machine, lamp, reactor, battery, riser or dock port joins the lowest
  layer beside it and lets the others pass by.

## Drawing

- `LaidView` (`src/render/snapshot/laid.rs`) holds every tile's set and the
  sets that show: those on bare subfloor or under a construction site.
- Laid things are drawn above the subfloor and below the plate: a floor
  hides its cable. **F2** (`ViewToggles.subfloor`), or a tool in hand that
  works there, shows everything laid and draws floors as bare subfloor
  (`UiState::sees_under_floors`).
- A planned run is drawn as one line, joined to what is laid
  (`planned_slot`), in the colour of its kind (`color` in `subfloor.ron`).
- `GameEngine::under_floor` (`src/game/view/under_floor.rs`) lists what lies
  under a tile, each cable with its own network, for the window
  (`src/render/ui/under_floor.rs`).
- A piece's mask joins neighbours with the same kind laid (shown or not)
  and neighbours whose tile is in `joins` (machines, lamps, cable risers).
- The text view draws `=` where a cable shows.
