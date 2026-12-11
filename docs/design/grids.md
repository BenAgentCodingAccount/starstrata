# Grids: stations, ships and docking

Status: agreed design, being built in phases. Phases 0 to 3 (the GPU
renderer, the multi-grid refactor, transforms and docking) are done.

## Goal

A ship is a station that moves. It is designed, built and simulated exactly
like the station: the same tiles, atmosphere, power, lighting, construction
and crew. It can be docked to a station or to another ship, undock, and fly
around in space next to them, with every system still working. It moves
smoothly, below tile precision, and turns freely.

"Shuttle" is shorthand for this behaviour in general: any **grid** that can
move.

## Decisions

| Topic | Decision |
|---|---|
| Flying | A pilot stands at a **Helm** and flies directly. No inertia yet, but motion is stored as a velocity so inertia can be added later. |
| Helm controls | W/S thrust forward and back. A/D strafe left and right. Left and right arrows turn. A helm menu has **Undock**, and **Dock** when a port is in range. Richer menus and sub-menus come later. |
| Rotation | Free rotation. |
| EVA | Not yet. The only way between grids is a docked connection. |
| Collisions | A moving ship that would overlap another grid stops. Each hit is reported to a tile-damage framework. No damage effects yet: walls are indestructible. |
| Camera | Turns with the grid you are on. |
| Sprites | Rotate with their grid. When grids are docked, the **parent grid** sets "up" for everything on all of them. |
| Docking | Done with a **Dock** command from the helm menu when the ship's docking port is close to a free port on another grid. The ship snaps into exact tile alignment. |
| Parent grid | The grid that was **not** being flown when the dock happened. Docked chains form a tree, and its root sets the orientation. |
| While docked | Walking, crew pathfinding and air behave as if the grids were one. Power, and later data cables and other subfloor systems, cross only through the docking port. |
| Ship design | The first shuttle is laid out in code in the demo, like the station. Players will build ships themselves later, so grid creation goes through one function that a player "launch" can call. |
| Saves | Existing saves have no value. The save format can change freely: tests that depend on it are rewritten, and there is no migration. |
| Renderer | The GPU renderer (wgpu) draws the game. The CPU renderer stays for tests, the CI screenshot and machines without a GPU. |

## Model

A **grid** has:
- its own `TileMap`;
- its own atmosphere, light map and power state;
- a **transform**: position and angle in space;
- a flag saying whether it can move. The station is a grid that can't.

Entity positions are local to their grid: `Position { grid, x, y }`. A crew
member on a flying ship never changes position; the ship's transform does.

**Deterministic motion.** Transforms use integer fixed-point math, so replays
and saves stay deterministic:
- position in 1/65536-tile steps;
- the angle as a 16-bit binary angle (65536 is one full turn);
- sine and cosine from a lookup table.

Smooth movement on screen comes from the renderer blending between the last
two tick transforms. The simulation never sees frame time.

### Invariants

These rules keep motion exact and docking safe. They came out of a design
review; each names the phase that first needs it.

**Transforms (phase 2).**
- A transform is only ever position plus a scalar `u16` angle. No rotation
  matrix is stored between ticks: a matrix rebuilt from rounded values
  drifts and shears.
- Sine and cosine come from one quarter-wave table in 2.30 fixed point,
  built at compile time with integer maths, so every machine gets the same
  bits. Products use `i128`.
- Angle differences wrap: `to.wrapping_sub(from) as i16` is the short way
  round, also for interpolation.

**Dock tree (phase 3).**
- Dock links form a strict rooted tree. A link that would close a cycle is
  refused.
- Each tick, child transforms are recomputed from the root down, from the
  link's exact tile offset and quarter turn, never accumulated.
- A second port that lines up between grids already in one tree becomes a
  **seal**: it joins air, power and walking but carries no transform.
  *Not built yet:* today a second link inside one tree is refused.
- Partial undock removes a link. If a seal still joins the two parts, the
  tree is re-rooted through it (a breadth-first walk) in the same tick, so a
  part is never left without a transform. *Until seals exist, undocking
  simply splits the tree; the undocked part keeps its last transform.*
- Undocking needs both port tiles empty, seals both port doors, and happens
  in one step. It drops every crew path that crosses a dock (in place of a
  navigation epoch: the effect is the same).

**Motion and collisions (phases 4 and 5).**
- The renderer keeps the previous and current transform of every grid and
  blends them with a factor from an integer nanosecond accumulator. Right
  after a load the previous transform equals the current one, so the first
  frame does not jump.
- Collision tests use a fixed number of sub-steps per tick,
  `min(8, ceil(largest corner move / 0.25 tile))`, not conservative
  advancement, which stalls when a turning corner sits close to a wall.
- When inertia arrives, an undocked part takes the velocity of the docked
  whole at its own centre of mass (linear plus angular times offset), plus a
  small push apart along the port's normal.

**Drawing at an angle (phase 2).**
- Rotated pixel art samples with a smooth-nearest filter (linear filtering
  with texture coordinates snapped by `fwidth`), so edges do not shimmer.
  The derivative and the texture sample sit outside any branch, as WGSL
  requires.
- Every atlas image has a 2-pixel border repeating its edge, so filtered
  samples never reach a neighbouring image.
- Quads draw back to front in submission order with no depth buffer.
- Sprites rotate with their grid (the decision above). Only screen-space UI
  and text stay upright.
- The CPU renderer draws rotated grids with an inverse-mapped,
  nearest-sample blitter in 16.16 fixed point. The terminal renderer draws
  only the grid you are on, never rotated.

### Docking

Docked grids stay separate grids. A `DockLink` joins one port tile on each
grid. While docked, the child's transform is locked to the parent at an exact
tile offset and a quarter-turn rotation. Each system decides how it crosses
the link:

| System | Across a dock |
|---|---|
| Walking and crew pathfinding | The two port tiles are neighbours |
| Air | Gas flows between the port tiles, as if they were adjacent, while the port doors are open |
| Power | Only through the port's connector, which joins the two networks |
| Future subfloor systems | Through the port, each system opting in |
| Lighting | Stays per grid for now |

Undocking removes the link: both port doors close first, and undocking is
refused while anything stands in a port tile. Crew aboard stay aboard.

**Dock command.** The helm menu offers **Dock** when the flown ship's port is
within about 2 tiles of a free port on another grid and within about 20° of
square. Choosing it snaps the ship into alignment and creates the link. If the
snapped ship would overlap any tiles, Dock stays greyed out with the reason.

**As built (phase 3).** `src/game/dock.rs`.
- A **port** is an Airlock tile with exactly one side open to the outside (a
  Space tile or the map edge); that side is its normal. No new structure was
  needed: any airlock built into a hull is a port.
- A `DockLink` stores both ports, the quarter turn and the whole-tile offset
  from child to parent, so tile mapping is exact. Saves keep the links.
- Walking: stepping out of a docked port along its normal lands on the other
  port, if it is open. Interact (E) out of a docked port works the port
  across. Crew paths are lists of `(grid, x, y)` found by one A* over the
  whole dock tree, measured in the root's tile frame.
- Air: a docked port's outside side does not leak to space, and air and heat
  cross between the two port tiles with the same flow rules as neighbours.
- Power: a cable beside each port (its connector) joins the two networks,
  which pool their supply. Consumers get power in grid, then (y, x), order.
- **Dock** and **Undock** come from the helm menu and act on the grid the
  player is piloting; given away from a helm they are refused ("Take the
  helm first"). The reason a Dock or Undock fails is shown to the player.
- A dock may be at any quarter turn: the child's port may face any way in
  its own frame. Grids are drawn turned as the view grid (the player's)
  sees them; entity sprites on a turned grid stand upright in the frame,
  their foot point moving with the grid and their heading turned by the
  grid's quarter turns (`render/graphics/gpu/batch/entities.rs`). Tile
  images turn with their grid.

### Collisions and damage

1. Each tick the motion system works out the ship's next transform.
2. It tests the ship's solid tiles against nearby grids: a bounding-box check
   first, then an exact rotated-square overlap test in integer math. Grids in
   the same dock tree are skipped.
3. On any overlap the ship stays where it was.
4. Each hit becomes a `TileImpact { grid, tile, strength }` event.
5. A `TileDamageSystem` reads the events and calls a durability hook, which
   does nothing for now.

### Rendering

- Tiles and sprites are textured quads. World quads are placed by a camera
  matrix in the shader, so a grid's transform and the camera's rotation are
  one more matrix each.
- Space becomes a world background layer, fixed to the world so it turns
  when the camera does. Unlit Space tiles of every grid are not drawn; lit
  ones (light crossing from a lamp) are drawn over the background, before
  any grid's solid tiles.
- Every grid is drawn in the frame of the grid you are on: that grid needs
  no transform, and each other grid gets its transform relative to it.
- Camera: when docked, the root grid's angle; aboard an undocked ship, that
  ship's angle (your ship looks still and the station turns round it).

### Player-built ships later

- Every grid is created by `spawn_grid(tile_map, transform, flags) -> GridId`.
- Ports and the helm are ordinary buildable structures.
- A grid can grow past its starting bounds (`TileMap::grow`).
- Later: splitting a grid when the tile connecting two parts is
  deconstructed, and building a new grid from nothing.

## Phases

Each phase is one or more pull requests with the full gate green.

0. **GPU renderer (done).** wgpu backend drawing the same picture as the CPU
   renderer, checked by `tests/integration/gpu_parity.rs` and `examples/gpu_compare.rs`.
1. **Multi-grid refactor (done).** The grid list (`src/game/grid.rs`),
   per-grid atmosphere, light and power, `Position { grid, x, y }`, systems
   that loop over grids or use the acting entity's grid, and save version 9
   with one record per grid. Still one grid, so no behaviour change: a
   scripted 1500-tick demo run gives the same state, power and light as
   before.
2. **Transforms and a second grid.** The shuttle exists, floating free; it is
   drawn at any angle, and the camera turns with your grid.
3. **Docking (done).** Ports, `DockLink`, walking, crew and air across the
   link, power through the port, dock-tree orientation, Dock and Undock. The
   demo shuttle starts docked. Left for later: seals and re-rooting, and
   quarter-turned docks.
4. **Helm and flight (done).** The Helm structure, piloting mode, the
   controls above, the helm menu, fixed-point motion and interpolated
   drawing. See *Flight as built* below.
5. **Collisions** and the tile-damage framework.

Later: inertia, EVA, player-built ships, grid splitting, light through ports,
data cables through ports.

### Flight as built (phase 4)

- **Helm.** `TileKind::Helm` / `Structure::Helm`: a console built on floor
  (1 steel sheet, 1 machine parts), walkable and holding air like a machine. The
  demo shuttle is redrawn 8 x 12, nose up (its forward is local -y), with
  the helm at the nose (3, 1) and its port on the west side at (0, 6).
- **Piloting.** E on a faced helm on your own grid adds the `Piloting`
  component to the player (grid, helm tile, and the three controls). Leave
  helm, any move, boarding another grid, or the helm tile ceasing to be a
  helm removes it. It is saved with the player.
- **Commands.** `PlayerCommand::Helm { forward, strafe, turn }` (each -1, 0
  or 1) sets the controls, which hold until the next one;
  `PlayerCommand::LeaveHelm` steps away. Dock and Undock need a pilot.
- **Motion.** `flight_system` (registered after `dock`) sets each grid's
  `GridVelocity` every tick: the local thrust `(strafe, -forward)` times
  `FLIGHT_SPEED` (0.2 tiles per tick) turned by the grid's angle, and
  `turn` times `TURN_RATE` (546 binary-angle steps, about 3 degrees). Only
  a grid with no parent and nothing anchored in its dock tree moves. The
  velocity is added to the transform, then docked transforms are rebuilt.
  No inertia: the velocity is the controls, each tick, but it is saved so
  inertia needs no format change. Grids pass through each other until
  phase 5.
- **Controls.** At a helm the graphics loop reads the held keys (W/S, A/D,
  left/right arrows; Shift pans instead) and sends a `Helm` command when
  they change; an open menu sends all zeros. WASD and the arrows don't walk
  or turn the player while piloting. E opens the helm menu: Undock when
  docked, otherwise Dock (dimmed with the reason when it can't), and Leave
  helm. F8 is gone.
- **Drawing between ticks.** Each grid keeps `previous_transform` (set at
  the start of every tick; presentation only, never saved or hashed).
  `build_snapshot_blended(engine, t)` poses every grid at
  `previous.lerp(current, t)`, with `t` the integer fraction of the tick
  gone (`tick_blend`), and the graphics loop wakes at least every 16 ms
  while a grid moves.
- Save version 12: grid velocity and the player's helm.
