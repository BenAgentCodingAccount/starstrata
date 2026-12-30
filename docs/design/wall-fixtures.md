# Wall fixtures (lights, screens, signs)

A wall light hangs on one side of a wall, as in Space Station 13. It lights the floor in front of the wall and doesn't take up a tile: people walk under it and items lie there. Freestanding lamps (the `Lamp` tile) stay buildable.

## Data

- **Where it is.** Each level's `TileMap` keeps its fixtures sparsely, keyed by `(x, y, wall)` (`src/game/world/fixtures.rs`). `(x, y)` is the walkable tile in front of the wall, where the fixture is drawn and looked at. `wall` is the side of that tile the wall is on. A light shines the other way.
- **What it is.** Its kind is `FixtureKind`, a row of `assets/defs/fixtures.ron`, plus whether it is switched on and, for a screen, what it shows (`decorations.md`). Stats are in `assets/defs/fixtures.ron`: the walls it hangs on (`mounts_on`), `power_draw`, `light`, `cost` and `sprite`.
- **Side effects of a change.** Hanging, removing or switching a fixture bumps the map's `generation`, so power and light recompute as they would for a changed tile. Fixtures move with their grid, and saves keep them on the level record (SAVE_VERSION 30).

## The other kinds

- **Holo screens** show what is chosen (`decorations.md`) and give a little light. They draw 1.
- **Status strips** are green while all is well, orange while an alert stands and red while one is urgent, on every grid of the player's (`GameEngine::standing`). They draw 1.
- **Signs, pipes, vents, conduits and notice boards** draw nothing, take no power and can't be switched.

What is said below of a wall light goes for all of them, but for switching and light.

## Rules (`src/game/fixtures/`)

- **Building.** Stand on the floor in front of a wall, face it, and choose **Wall light** in the build menu (it sits under **Build...** in the right-click menu). The site goes on the wall as `SiteAction::Mount { kind, side }`, where `side` is the side the builder stands on. Its cost (1 steel sheet and 1 cable coil) is taken when the site is placed and refunded if it is cancelled. With a light already on that side, the menu offers **Remove wall light** (`Unmount`) instead, which refunds the light.
- **Staying up.** A fixture needs a wall of a kind it `mounts_on` and a walkable tile in front. Whenever a site finishes, `prune_around` takes down every fixture that lost either, for example when the wall is deconstructed or a wall is built in front. Their cost goes to the player, as a deconstruct's refund does.
- **Power.** A switched-on light draws 2 from a network with a cable beside its wall, beside the tile in front, or on that tile. Like a machine, it can bridge two networks. Lights share power with machines in (y, x) order, so a brown-out sheds them the same way.
- **Light.** A powered, switched-on light gives off 15 from the tile in front. The wall it hangs on is lit but stops the light.
- **Switching.** **E** at the wall from the tile below the light switches it. So does a left click on the tile it hangs over (when that tile has no use of its own), or the right-click row **Switch off wall light**. The look lists it as "Wall light (on)", "(off)" or "(no power)".

## Drawing

A light is an entity on layer 0, drawn before items, at the heading it shines toward. Its sprite is `entities/fixtures/wall_light`, or `wall_light_off` while dark (unpowered or switched off). Each comes in `_s`, `_n` and `_e`, and west is `_e` mirrored (`src/render/sprite_registry/fixtures.rs`). Each picture hugs its wall's edge of the tile. The terminal shows `l`. The current pictures are placeholders. `docs/art/next-art-prompt.md` (A3) asks for the real ones, plus the broken and empty states and a small bulb kind for later.

## Demo

Every grid of the demo is fully lit: each room has a cable run round its walls with wall lights over it, so every walkable tile has light 7 or more (2 in the morgue, dim on purpose), and every light and machine has power with at least a fifth to spare (`src/game/demo_scene/tests/power.rs`). The floor plans mark a light as `^`, `v`, `[` or `]` (cable, with a light on the wall north, south, west or east; `src/game/demo_scene/plan.rs`). The station's power comes from engineering's reactor and the reactor hall's 22 below.
