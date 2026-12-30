# Floor paint

Coloured lines, borders and plates on the floor, as on Space Station 13. Only
a look: nothing in the game acts on it. Settled with the maintainer on
2026-12-24.

## Rules

- A floor plate has three layers of paint, each optional: a **floor colour**, the
  whole plate; one **marking** over it: a pattern, which way it is turned
  and its colour; and over both a piece of an **emblem** or of some **words**
  (`Paint`, `src/game/world/tile_paint.rs`).
- Paint belongs to the plate. What is built on it (a machine, a table, a wall)
  leaves it as it was, to be seen again when that goes. Taking the plate up
  takes the paint too, and a new plate is plain.
- Only a tile with a floor plate takes paint (`TileMap::takes_paint`): not
  space, bare subfloor, rock, or what hangs on the outside of a hull.
- The colours and patterns are in `assets/defs/paint.ron`. A new colour is one
  line. A new pattern is a line and a drawing in `art/draw/paint.py`.
- A `TileMap` keeps what is painted in a sparse map, saved as
  `LevelRecord::tile_paint` (SAVE_VERSION 85).

## Directions

A pattern that turns has a picture for each heading. North is a border along
the plate's north side, a corner in its north-west, a turn that joins east and
south, a line going north and south, an arrow pointing north; each other
heading is that turned clockwise.

## Painting in play

The build menu's Floor Paint tab: click a colour, pick the whole tile, a
pattern or Remove paint, and drag a rectangle; R turns a pattern. It is free
and done at once, with no crew and no blueprint, on the player's grids only.
Painting the plate keeps its marking and the other way round (`Brush`,
`src/game/engine/paint.rs`). Before the button is let go the paint shows as it
will look (`push_paint_preview`).

## Emblems and words

- An emblem is two to four plates across (`emblems` in `paint.ron`, drawn by
  `art/draw/emblems.py`). Words are up to 24 letters, digits and a few signs, in
  capitals: small ones two to a plate, large ones a plate wide and two high.
- Each plate keeps its own piece (`FloorArt`, `src/game/world/floor_art.rs`), so
  taking one plate up takes that piece alone.
- In play they are cards of the same tab. A click puts the middle on that plate; the
  whole of it shows under the mouse first, and R turns it. Small or Large words asks
  what to paint, starting from what was typed last. What would fall on a wall, or
  where there is no plate, is left out (`plan_art`).
- Remove paint takes them off with the rest.

## Drawing

- Pictures are light grey (the `WHITE` ramp on the shades of the plate, so its
  grooves and rivets show) and are multiplied by the paint's colour. Dark
  stripes in a hazard marking stay dark.
- `snapshot/paint.rs` lists the paint that shows, kept until a tile changes;
  under walls, doors and windows it doesn't. `gpu/batch/paint.rs` draws it
  for both renderers, right after the layer's tiles. Bare floor costs a quad
  for each layer of paint. For furniture it draws plate, marking, and then the
  thing again with the plate cut out of its picture
  (`tilemap_renderer/cut.rs`, made as pictures load), its shadow see-through.
- Where the plate shows what is laid under it (the subfloor view, a site), no
  paint is drawn.
