# The subfloor layer

Things laid under the floor plating, such as power cables, live on a layer
of their own beneath each tile. A tile's kind says what it is (floor, wall,
bare subfloor, ...), and its subfloor set says what is laid under it.
Cables are the first kind of laid thing; pipes, ducts and data lines can
follow without touching the tile kinds.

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
  Unknown bits are refused on load.

## Rules (`src/game/subfloor/`)

- A kind can be laid only where its tile is one it `lays_on`. Cables lay on
  bare subfloor only: lift the plating first.
- `TakeUp` removes a laid thing and refunds its cost. Laying and taking up
  are construction sites like any other (`SiteAction::Lay` and `TakeUp`).
- A tile that holds laid things on bare subfloor offers no `Deconstruct`
  (take the cable up first). Deconstructing a floor bares the subfloor and
  keeps what was laid under it. A tile that loses its subfloor altogether
  loses what was laid there, refunded.
- Power treats every tile with a cable laid as part of a network, whatever
  the tile above (`src/game/power/`).

## Drawing

- `LaidView` (`src/render/snapshot/laid.rs`) holds every tile's set and the
  sets that show: those on bare subfloor or under a construction site.
- Laid things are drawn above the subfloor and below the plate: a floor
  hides its cable. **F2** (`ViewToggles.subfloor`) shows everything laid,
  floors or not.
- A piece's mask joins neighbours with the same kind laid (shown or not)
  and neighbours whose tile is in `joins` (machines, lamps, cable risers).
- The text view draws `=` where a cable shows.
