# Decorations and wall screens

What makes a station look lived in. Part 6 of `vibe-pass.md`, settled with the
maintainer on 2026-12-29. Only looks, but for the screens, which tell the truth.

## What there is

- **On the floor:** emblems two to four plates wide and words the player types
  (`floor-paint.md`).
- **On walls:** department signs, status strips, pipes, vents, conduits, notice
  boards and holo screens (`wall-fixtures.md`).
- **Standing about:** plants, benches, crates, barrels, mess and more, as rows of
  `decorations.ron` beside the reactor. A `walkable` one is flat: it is drawn under
  whoever stands on it. Each takes a piece or two of ordinary material, mess none.

A new sign or furnishing is a row in its `.ron` file, a drawing in `art/draw/`, and a
row in `build_menu.ron`.

## The station's name

A new game picks one from `station_names` in `displays.ron`. `Grid::name` is the one
place it is kept, so whatever is digital follows a change at once; painted words stay
as they were painted. The scenes tests are made of say "Station".

## Screens

- **What it shows** is a `Shows` (`src/game/world/fixtures.rs`), kept on the fixture
  and saved: the name, the clock, power, fuel, alerts, the crew, machines over time, a
  department or a picture. `Displays::all_shows` is the list to choose from.
- **What that says** is a `Face` (`src/game/view/screens.rs`): a title, one large
  thing, lines, a gauge, a graph, an emblem or a picture. It knows nothing of pixels.
  A new source is a `Shows`, its place in the list and how to make its face; signal
  wires and computer programs come in this way.
- **Side by side**, screens that show the same are one picture, up to eight tiles
  long, and change together (`screens_joined`).
- **No power, no picture.** The large window says "No power".
- **Fuel** names whatever is burned and never assumes one kind of it, or that a
  reactor is what makes the power.
- **The graph** is of `MachineLog` (`src/game/machine_log.rs`): once every 60 ticks,
  how many machines run and how many stand without power, for a week. Saved.

## How they are drawn

`src/render/ui/holo.rs` lays a face out as the UI is laid out, in a box of any size, and
leaves out what would be too small to read. On a wall that box is as many pixels of the
monitor as the wall takes there (`src/render/graphics/gpu/batch/screens.rs`), so letters
are cut at the size they are seen at and stay sharp however near the camera is. The
picture is on the wall's own tile, always upright.

## Seen large

A left click on a screen opens it (`src/render/ui/wall_screen.rs`), and so does `E`
before it. The list beside it changes what it shows: from anywhere with nobody
possessed, from beside it in person. A graph is zoomed with the wheel, the buttons or up
and down, and moved by dragging or left and right.
