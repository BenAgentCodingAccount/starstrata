# The station a new game starts at

`src/game/home/`. Three decks, grown lopsided round a solid core, with a shuttle
at the pier. The tests keep another, smaller station that never changes with it
(`src/game/demo_scene/`), so this one can be redrawn at will.

## Redrawing it

Each deck, and the shuttle, is a drawing of one character a tile in
`src/game/home/decks/*.txt`; the legend is in `src/game/demo_scene/plan.rs`. A
drawing says walls, doors and what stands where. The rest is worked out from it:

- **Cables and pipes** run along every wall, and stop beside docks so that a
  ship's power stays its own (`wiring.rs`).
- **Lights** hang on the walls, evenly spaced, fewer in tunnels (`wiring.rs`).
- **Borders** in each department's colour, dark plates in tunnels, stripes at
  airlocks (`floors.rs`).
- **Corners** are slanted and rounded, and a wall that goes down in steps of one
  tile becomes one slanting line (`shaped-walls.md`).

What is named by its tile has to move with its room: the stores (`stores.rs`),
signs, screens and furnishings (`dressing.rs`), docks, suit rooms, sensors and
reactors (`mod.rs`), and the crew's cabins and places of work
(`assets/defs/routines.ron`, `station: Home`). The tests in `tests.rs` say what no
longer fits: a room nobody can get to, a sign on no wall, stock on the wrong
stockpile, a machine without power, a vent without a pipe, a dark corner, a
shuttle that no longer fits at a dock.

To look at it: `cargo run --example deck_pictures --features graphics -- <folder>`
draws each deck, the shuttle, the raiders' craft and a trader without the UI; add
`name:level:x:y:tiles` for a closer look at one place.

## Rules it keeps

- A **tunnel** is a room one tile wide. Tunnels are dim and bare, and join the
  backs of departments, so crew take them where they are shorter.
- Power drawn stays under four fifths of what the reactors make.
- The shuttle's hold takes a whole asteroid, and its scrubber keeps its air good.
- Three docks, a shuttle at each at once, and two suit rooms that stay free.

## Other ships

The raiders' craft and the traders' ships are small floor plans
(`raid/craft.rs`, `trade/mod.rs`) of one size, seven tiles by twelve with the
airlock in the nose, as the way in is checked for that. Derelicts, outposts and
beacons have only the corners of their hulls slanted (`slant_hull`).
