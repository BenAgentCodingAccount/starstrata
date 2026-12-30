# Grids: stations, ships and docking

Status: agreed design, being built in phases. Phases 0 to 5 (the GPU
renderer, the multi-grid refactor, transforms, docking, flight and
collisions) are done.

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
| Helm controls | W/S thrust forward and back. A/D strafe left and right. Left and right arrows turn. The helm's display has **Undock**, and **Dock** when a port is in range. |
| Rotation | Free rotation. |
| EVA | On foot, holding on to the hull (*Spacewalks as built* below). The only way between grids is still a docked connection. |
| Collisions | A moving ship that would overlap another grid stops. Each hit is reported to a tile-damage framework. No damage effects yet: walls are indestructible. |
| Camera | Turns with the grid you are on; on a docked grid, keeps the root's up at the top of the screen. |
| Sprites | Rotate with their grid. When grids are docked, the **root grid** sets "up" for everything on all of them: sprites, tile images and the screen. |
| Docking | Done with a **Dock** command at the helm (F) when the ship's docking port is close to a free port on another grid. The ship snaps into exact tile alignment. |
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

**Dock command.** The helm's display offers **Dock** when the flown ship's port is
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
- **Dock** and **Undock** come from the helm's display and act on the grid the
  player is piloting; given away from a helm they are refused ("Take the
  helm first"). The reason a Dock or Undock fails is shown to the player.
- A dock may be at any quarter turn: the child's port may face any way in
  its own frame.
- **One up per dock tree.** Every grid docked together shares one "up":
  the root's (the grid docked to; at a station, the station). A free grid
  is its own root and keeps its own up. Physically nothing changes when a
  dock is made or broken: no position, facing, tile, machine heading or
  item moves. Only the drawing and the keys follow the new up.
  - **The screen's up is the player's tree's up.** Snapshots stay in the
    player's grid's tile coordinates; aboard a grid docked a quarter turn
    round, the camera turns by `GridLayers::view_turn` (`Camera::set_turn`;
    the GPU's view matrix, the CPU's inverse mapping and mouse picking all
    go through it). Crossing a port never turns the screen. A free ship's
    view still turns with the ship.
  - **Keys are screen directions.** The window turns each step and face
    into the player's grid with `GameEngine::enqueue_tree_move` /
    `enqueue_tree_face` (`Docks::turns_to_root`), so "up" goes the same way
    on every grid of the tree, across ports too. Mouse clicks hit what is
    under the cursor. The terminal view draws only the player's grid, in
    its own frame, and keeps its keys in that frame. Flight keys stay
    relative to the ship.
  - **Every image stands upright along its tree's up**
    (`GridLayer::sprite_up`). Tiles of a grid docked a quarter turn round
    are drawn turned about their centres to the root's up, with the image
    for their heading and their cable and ledge connections turned the
    same quarter turns (`push_tiles`, `tile_look_turned`, `turn_mask`).
    For example, a helm facing the ship's nose, docked upside down, shows
    its facing-down image upright. The tiles stay squares in place, so the
    grid still lines up. Sites turn the same way, with their bar along the
    bottom as the player sees it.
  - **Sprites stand on their own tiles.** Each sprite is turned by the
    root's angle about its foot point (`foot_point` in
    `render/graphics/gpu/batch/entities.rs`): the bottom of the tiles it
    covers as seen along the up, half a tile in from their left. A crew
    member stands on its tile on a ship docked upside down, and the
    reactor's sprite covers its 2 x 2 whichever way its grid is turned. The
    heading image is turned by the quarter turns between the grid and its
    root: facing is physical, so a player who faced the ship's nose shows
    the facing-down image once the nose points down the screen.
  - A free-flying ship's tiles and sprites turn with it as one rigid piece
    at any angle, seen from anywhere.
  - **Reorienting** (`render::reorient`, presentation only). A dock or an
    undock changes a grid's up by quarter turns in one tick. The window
    swings it there over `REORIENT_TIME` instead of jumping: 0.4 s,
    smoothstep-eased, and a half turn goes clockwise.
    - Sprites pivot about the middle of the tiles they cover (`foot_point`
      is a fixed offset from it, turned by the eased up). Each shows the
      image for the nearest quarter turn, so a half turn passes through the
      side view.
    - Tiles and sites keep to whole quarter turns (`GridLayer::tile_up`).
      The new picture is drawn, with the old one over it fading out
      (`TileFade`, `push_layer_tiles`).
    - Aboard, the screen follows the player's grid's eased up, so the view
      swings round the player, who stays upright.
    - What starts a swing:
      - Only a change to a grid's up against its own frame. Flying, turning
        and crossing a port start none.
      - A grid seen for the first time, or again after leaving the view,
        starts settled.
      - Loading a game forgets every swing.
      - An undock during a dock's swing turns back from wherever the swing
        had got to.
  - The CPU renderer draws the player's grid with its fast tile and sprite
    renderers only when nothing turns it; otherwise through the quad path.
  - Not yet: a multi-tile object that isn't square would need sideways art
    at a quarter turn (none exists; the reactor is 2 x 2).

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
  when the camera does. No grid draws its own Space tiles, lit or not: a
  ship is see-through round its hull, and carries no stars along.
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
   controls above, the helm's display, fixed-point motion and interpolated
   drawing. See *Flight as built* below.
5. **Collisions (done)** and the tile-damage framework. See *Collisions as
   built* below.

Later: inertia, jetpacks, rescue of those adrift, player-built ships, grid splitting, light through ports,
data cables through ports.

### Spacewalks as built

`src/game/spacewalk/`:

- **Holding on.** A person can step onto a Space tile of their grid that
  touches its structure, corners included, and along the hull from there.
  They stay on the grid, so a flying ship takes them along.
- **Not** a step away from the hull, into another grid's structure, or from one
  grid to another. Someone whose hold is taken down drifts a tile at a time until
  they have one again.
- **Drifting** (`drift.rs`). A push off the hull (`PushOff`, `push_off.rs`)
  takes someone off every grid: `Drifting` replaces their `Position`, with
  their place and speed in the sector in the grids' fixed point, so nothing
  that works by tiles still finds them where they were. Exactly one of the two
  is on a person. They leave with the motion their tile had, turning and docked
  ships included.
- **Being caught** (`catching.rs`). `drift_system`, after flight and transit,
  follows each one's way as every grid saw it this tick, in half tiles, so no
  speed takes them through a hull. The grid they left waits until they were
  clear of it or `regrab_cooldown_ticks` are over; any other waits half of that,
  or two hulls side by side would pass them back and forth.
- **Steering** (`drive.rs`). `active_drive` says what drives them: the suit's
  thrusters, or later a jetpack (`DriveKind::Jetpack`, which no item gives yet).
- **The view** keeps the up of what they left while they only drift. Once
  something drives them it turns with them (`Drifting::follows_head`), feet
  down, so the keys push the way the screen shows; switched off, it stays where
  it is. `render/landing.rs` swings it over as after a dock.
- **Facing.** Going mostly backwards past the hull they are near, they turn
  about (`face_travel` in `drift.rs`), above `face_travel_speed` only.
- **The sector's edge** stops them (`on_sector_edge`, a stub: later a rescue
  grid of their own on the `SectorMap`).
- **Shooting them.** Shots test each one's figure on a one-tile frame of their
  own (`guns/figure.rs`, `Floating`), swept over the tick as grids are. Turrets
  aim at points of the sector, so at people on tiles and adrift alike, and
  every shooter's line of fire counts friends adrift
  (`ai/line_of_fire.rs`). Crew and raiders do not aim at them yet, but raiders do board
  that way (`raids.md`).
- **Breathing.** They are in no air at all, as on a Space tile
  (`medical/exposure.rs`). A sealed suit opens its tank on a push.
- **The visor.** `VisorOpen` on someone makes their helmet seal nothing and
  shuts their tank (`medical::gear::worn`), so all that asks for a sealed suit
  goes by it. Without it the visor is shut. A helmet goes on shut, stepping out
  of the hull shuts it, and nobody but the possessed keeps one open
  (`crew_plan_system`).
- **The suit's panel.** `SuitView` (`view/suit.rs`) lists the suit's modules and
  how each stands; `render/ui/suit/` draws whatever it lists. A jetpack or
  combat armour needs its flag set there and its command in
  `app/graphics/suit_panel/`.
- **Landing.** Drawing only: the simulation puts them on their tile at once.
  Whoever is caught, possessed or not, is drawn turning and sliding onto it
  (`render/landing/bodies.rs`), and the possessed's view swings to the hull's
  up with them (`render/landing.rs`).
- **Seeing them.** The view stays on the grid they left while it is there, with
  the camera on them and their old up at the top. Each is drawn as a layer of
  one tile (`GridLayers::adrift`); there is no grid for them in the simulation.
- **Room outside.** A grid's map must have Space tiles round its hull. The
  station's has; the shuttle's has two all round (`SHUTTLE_MARGIN`). The
  outpost's and the derelict's maps end at their hulls, so nobody can walk
  round them yet.
- **Airlocks.** An airlock opened to Space lets its room's air out. The demo's
  two stand in a chamber behind a door.
- **Crew** never plan a way outside. Those already out there find their way in
  along the hull, through an open airlock; they don't open sealed ones.
- **Air.** Space tiles hold none: without a suit, helmet and tank it hurts.

### Mining as built

`src/game/mining/`:

- **An asteroid is a grid**, anchored and nobody's, of `AsteroidRock` and
  `OreVein` tiles on Space, in the belt's sector: lumpy, with craters and
  notches (`sector/belt.rs`). Which ore a vein tile holds and how rich it is
  is kept beside the tiles (`world/tile_vein.rs`, saved), as is what the
  asteroid is mainly of; amounts, colours and grains are the `asteroids` of
  `sectors.ron`. The vein's picture is laid over the rock's in the ore's
  colour (`render/snapshot/veins.rs`). Rock collides, and it
  takes a lot to break it but by mining (breaking gives no ore). It glows a little (`glow`),
  or it could not be seen.
- **The outer corners of its plain rock are slanted**: half a tile, with half the
  ore (`shaped-walls.md`).
- **A module hangs outside**: a Space tile with a hull wall behind it, open
  floor behind that, and Space in front. It faces away from the hull whoever
  builds it, and leaves Space when it is taken down.
- **Mining mode** at the ship's helm switches all its modules at once
  (`PlayerCommand::SetMining`, `Grid::mining_on`, saved): off to begin with,
  and left as it is when nobody is there. Off, they draw no power, and
  nothing of mining shows at the helm but its button.
- **What it mines.** Rock the player marked (`MarkRock`, kept with the veins),
  and with auto-mine on (`SetAutoMine`, `Grid::auto_mine`, saved) any vein,
  then any rock (`mining/reach.rs`). What rock holds is told only where
  `GameEngine::reads_rock` says so, the place for a scanner later on.
- **Power** comes through the hull: it joins the cables in or beside its wall.
- **Reach.** Of that, the nearest in the quarter in front of it, up to
  `range_tiles`, wherever the ship is turned. Other hulls in between don't stop
  it yet.
- **A cycle** takes one rock tile and puts all it holds behind the hull: into
  the storage unit there as far as it takes it (an ore bin), the rest on the
  floor. Plain rock gives one of its ores (by share, from `SimRng`). Work done
  is kept while it waits (`Level::mining`, saved). What came in since the ship
  undocked is counted (`Grid::mined`, `mining/haul.rs`).
- **On screen** (`render/drilling.rs`): a beam from the drill to its rock,
  chips and sparks off it, and an outline on the rock tile that fills as it
  goes. At that ship's helm a pane tells of each module and of
  the trip (`view/mining.rs`, `render/ui/console/mining.rs`), marked rock is
  outlined (`render/rock_marks.rs`) and what comes in rises from the drill as
  a note (`render/lot_notes.rs`).
- **Unloading.** Crew carry ore off a docked ship to a stockpile that takes it,
  out of its bins too (`passes_on` in `tiles.ron`: things only wait there).
  Anything carried from one grid to another is said on screen as it is lifted
  (`activity::other::unloading`), or a cargo would seem to vanish.

### Sectors as built

`src/game/sector/`, `sectors.ron`:

- **A sector is a separate space.** Every grid has a `SectorId`
  (`Grid::sector`, saved), which is the index of its site in the system map: 0 is home, 1 the asteroid field every game has. Transforms are only
  comparable inside one sector. Collision, docking, shots, mining, spacewalks,
  drawing and picking tiles all go through `Grids::in_sector`; anything new that
  compares places in space must too. A dock tree is always in one sector (a
  save that says otherwise is refused).
- **Every sector ticks in full**, looked at or not, on the same schedule. The
  simulation doesn't know which one is in view, so looking can't change a
  result. The demo with its belt takes about 0.07 ms a tick of the 100 ms there
  are (`examples/bench_tick.rs`); if that ever has to be cut, cut it by a rule
  of the simulation (who is there), never by the view.
- **The view** is of the viewed grid's sector. The grid tabs, and `[` and `]`,
  list that sector's grids, then the player's own elsewhere.
- **Transit** (`PlayerCommand::Transit`, `transit_system`, right after flight):
  a flown, undocked ship of the player's with no tile of another grid within
  `drive_gap` tiles of its own (`gap.rs`; anywhere in the sector; only tiles that are left count, and a rock mined to the last one is taken away, `spent.rs`) pays fuel by the distance on the map (`fuel` in `sectors.ron`) from its reactors and is under way, with
  all docked to it. Only the grids change; people, items and objects are at
  tiles of their grid, so they keep their ids and places.
- **Under way** (`trip.rs`, `SectorMap::trips`, saved): the ship lies still in
  a sector of its own, numbered from 60,000, so nothing else meets it and no
  system needs to know. How far it has come is a count of ticks, which gives
  its place on the map (`SectorMap::coords`, faster in the middle), so its
  sensors scan from there. Its airlocks onto space are kept shut and nobody
  steps out or lets go; it can't dock, undock or steer. The same command turns
  it round, for nothing. Whatever came off it on the way arrives with it.
- **Arriving**: square, at world level 0, with its middle at the sector's
  `arrival`, or the nearest place round it with `clearance` tiles free. With none
  within `arrival_reach` of it, at its corner all the same.
- **The system map** (`SectorMap`, `sites.rs`, saved) is made from a map seed
  the launcher picks for each new game; nothing in the simulation picks it. A
  site has a place on the map, a kind, what sensors see of it (heat, radio,
  radar echo) and how much of it is known: unknown, a blip, its kind, or all.
  The drive takes a ship to any site known at least by its kind; arriving tells
  the rest.
- **What is at a site** is made when a ship first arrives (`places/`), from the
  site's seed alone, so when someone goes there changes nothing about what they
  find: asteroids (`belt.rs`), or a hull from a floor plan (`hulks.rs`). It
  stays, and ticks, from then on.
- **The map's window** draws `GameEngine::system_map_view`
  (`src/game/view/system_map/`), which leaves out what the player's side does
  not know: an unknown site altogether, a blip's kind. Only a map opened at a
  helm has the drive's answer for each site, so that with more than one ship
  each is sent from its own helm.

### Hull sensors as built

`src/game/sensors/`:

- **Where.** On Space against a hull, as a mining module hangs
  (`mining::mount`); power comes through that wall. Each looks out from the
  sector its grid is in. Only the player's count.
- **Listening** (`SensorsDef::heard`), once a second: the site's heat and
  radio by the sensor's gains, full within `near` and falling as one over the
  distance; nothing below `quietest`; the root of what is left, so that
  faint ones are not so much slower. It adds up in thousandths of a point as
  the site's `scan_progress` and `scan_part`, which alone decide its
  `IntelLevel` (`SectorSite::scan`), up to a blip, or its kind with someone at a
  console of that grid. So sensors add up and their order never matters.
- **Silent sites** (`SectorSite::is_silent`) have no heat and no radio at all;
  `silent_percent` in `sectors.ron` says how many of a kind.
- **A ping** is told between ticks (`GameEngine::ping`), with where it goes
  (`PingAim`: a binary angle and whole degrees, so every machine agrees on what
  is in it), and marked in `Level::radars` (saved, with the wait after it).
  `power_system` reads the burst from `sensors::draws` as it does a
  fabricator's; `sensor_system`, after it, pings if the radar got it. Reach and
  what it tells both fall by the root of the cone's width. Hostile outposts in it
  keep count in `hostile_exposure`, which raids read (`docs/design/raids.md`).
- **The console** is worked at as a refinery is. `JobKind::ManSensors` is
  handed out after everything else, tidying too, while a contact is heard whose
  kind nobody knows, and ends with the shift (`shift_ticks`), so other work gets
  its turn. Nobody bleeding takes it. Those ordered there stay with nothing to
  work out: attacks are seen earlier and pings tell more (`manned_percent`).
- **What the map tells** of an identified site is its name, kind and weight
  (`SectorSite::tons`, from its seed); its ore and who may be there show once a
  ship has been there.

### Refineries as built

`src/game/refining/`:

- **The load** is one kind of ore, kept on the level by tile
  (`Level::refining`, saved): the ore, how many, how far. All of it is done
  before anything comes out, on the tile in front.
- **At work** means someone has `WorkingOn` its tile and faces it. Only then
  does it go on and foul the air. `refining_system` runs between power and
  the atmosphere, so its gas is spread and scrubbed the same tick.
- **The air** goes to the tiles beside it that hold air: its own holds none.
- **The job** (`JobKind::RefineOre`) is the refuelling job's like: fetch, then
  one order (`PawnOrder::Refine`) that loads and works. A load left inside is
  a job with nothing to fetch. Nobody takes it while its front is a hazard.
- **The switch** is a machine's (`TileKind::is_switched`).

### Fabricators as built

`src/game/fabricator/`:

- **What it is told** is a queue of `(recipe, runs)` and a number to keep in
  stock by recipe (`Level::fabricators`, saved), changed between ticks from its
  window (`orders.rs`), as switches are.
- **What it makes next** (`making`) is settled every few ticks while nothing is
  in it: the first queued recipe there are the materials for, else the first
  kept one that has run short. What counts is what the player owns, as the
  resource readout does.
- **The job** (`JobKind::Fabricate`) brings one input at a time, just what the
  run lacks, claimed for `FABRICATOR_OWNER`; whoever brings the last goes on to
  work, if skilled enough. Told to make something else, it takes what is on its
  way no more: the hauler lets go of it and the claim goes.
- **Power:** from `making` being settled on until it is made it draws the
  recipe's `power_draw` in place of its tile's. `power_system` reads that from
  `fabricator::draws`, part of what its cache is keyed by.
- Who stands where at a machine is shared with refineries
  (`src/game/workplace.rs`).

### Turrets as built

`src/game/turrets/`:

- **Where.** On a floor, or on Space against a hull wall, as a mining module
  is but with no bay behind it. Outside, power comes through that wall.
- **Whom.** The enemies of its grid's owner, so a faction's turret shoots the
  player's people. Nearest first, within `range_tiles` and `arc`, on any grid
  of the sector at its world level (`sight::in_sight_across`). Those who are
  down (knocked down or critical) come last, and are left alone while an enemy
  who is up is in range or in sight at any distance.
- **When.** Once in `fire_cooldown_ticks` while it has power; without, it does
  not even cool down (`Level::turrets`, saved).
- **The shot** is a gun's (`Projectile`, with `Weapon::LaserTurret`). Before it
  shoots, the turret follows that shot without spread, and holds its fire
  unless an enemy is the first thing it meets: glass is seen through but stops
  shots.
- **The head** turns to exactly where it aims (`render/turret_heads.rs`), over a
  tile drawn as the bare base. Only drawn: the rules know no turning time.

### Flight as built (phase 4)

- **Helm.** `TileKind::Helm` / `Structure::Helm`: a console built on floor
  (1 steel sheet, 1 machine parts), walkable and holding air like a machine. The
  demo shuttle is redrawn 8 x 12, nose up (its forward is local -y), with
  the helm at the nose (3, 1) and its port on the west side at (0, 6).
- **Piloting.** E on a faced helm on your own grid adds the `Piloting`
  component to the player (grid, helm tile, and the three controls). Leave
  helm, any move, boarding another grid, or the helm tile ceasing to be a
  helm removes it. It is saved with the player.
- **From the free camera.** `GameEngine::take_controls` gives a crew member the
  order `PawnOrder::Fly`, which is never done: they go to the helm and stay.
  `Controls` (`game/controls.rs`) names them, and `GameEngine::pilot` is whom
  the player flies through, possessed or not, so the display, the camera and
  the helm's commands work the same. `hand_back_controls` ends it; so do a
  pilot who is down, broken down or in bad air, and a helm that is gone. It is
  not saved: a load finds them by their order.
- **Commands.** `PlayerCommand::Helm { forward, strafe, turn }` (each -1, 0
  or 1) sets the controls, which hold until the next one;
  `PlayerCommand::LeaveHelm` steps away. Dock and Undock need a pilot.
- **Motion.** `flight_system` (registered after `dock`) sets each grid's
  `GridVelocity` every tick: the local thrust `(strafe, -forward)` times
  `FLIGHT_SPEED` (0.4 tiles per tick) turned by the grid's angle, and
  `turn` times `TURN_RATE` (546 binary-angle steps, about 3 degrees). Only
  a grid with no parent and nothing anchored in its dock tree moves. The
  velocity is added to the transform, then docked transforms are rebuilt.
  No inertia: the velocity is the controls, each tick, but it is saved so
  inertia needs no format change. Since phase 5 a move stops at contact
  (see *Collisions as built*).
- **Controls.** At a helm the graphics loop reads the held keys (W/S, A/D,
  left/right arrows; Shift pans instead) and sends a `Helm` command when
  they change; an open menu sends all zeros. WASD and the arrows don't walk
  or turn the player while piloting. The helm's display is up all the while
  (`render/ui/console/helm.rs`): F undocks, or docks (dim with the reason
  when it can't), X switches mining
  mode and Z auto-mine, M opens the system map to pick where
  the ship goes, and E stands up.
- **Drawing between ticks.** Each grid keeps `previous_transform` (set at
  the start of every tick; presentation only, never saved or hashed).
  `build_snapshot_blended(engine, t)` poses every grid at
  `previous.lerp(current, t)`, with `t` the integer fraction of the tick
  gone (`tick_blend`), and the graphics loop wakes at least every 16 ms
  while a grid moves.
- Save version 12: grid velocity and the player's helm.

### Collisions as built (phase 5)

`src/game/collision/` (`geometry.rs`: the square overlap test; `motion.rs`:
moving with sub-steps) and `src/game/systems/damage.rs`.

- **What collides.** A tile kind's `collides` def (`assets/defs/tiles.ron`),
  true by default, false for Space and Open. Tiles are whole squares turned
  with their grid. Two tiles that only touch along an edge or at a corner do
  not collide: a ship just undocked sits touching the station and is not
  stuck. `CONTACT_SLACK` (8/65536 of a tile) absorbs the rounding of turned
  transforms.
- **Where.** Only levels on one world level meet, and grids of one dock tree
  never collide with each other (they move as one). Ships collide with
  stations and with ships.
- **The test.** For each colliding tile of the moving tree, its centre is
  mapped into the other grid's frame and checked against the few tiles near
  it with the separating axis test, in 2.30 fixed point and `i128`. A
  bounding-box test skips grids that are far apart. A pose's **overlap
  depth** is the sum, over every pair of colliding tiles, of the pair's
  least overlap along the four edge directions.
- **Moving.** `flight_system` sets each root's velocity from its pilot, then
  `collision::fly` moves the dock trees one at a time by root id, each
  against where the others already are this tick. A move takes
  `min(8, ceil(largest corner move / 0.25 tile))` sub-steps of the root's
  transform (thrust and turn together, by `GridTransform::lerp`). A step is
  blocked when it would overlap deeper than the step before; the gap before
  it is then halved 8 times, so the ship stops within a few thousandths of
  a tile of contact. The velocity becomes the move really made.
- **Already overlapping.** Since a step is blocked only when the overlap
  grows, a ship that somehow overlaps (an old save) can back out but not
  push further in. Nothing is pushed automatically.
- **Impacts.** Each contact gives a `TileImpact { at: (grid, z, tile),
  strength }` for both tiles, with `strength` the closing speed of the two
  trees in 1/65536 tiles per tick (turning not counted yet). They go into
  the `TileImpacts` resource, which `tile_damage_system` (right after
  flight) drains through `apply_impact`, a hook that does nothing yet:
  walls are indestructible. Impacts never outlive their tick, so they are
  never saved. A pilot whose tree is stopped gets the notice "Collision".
- **Later:** a durability def per tile kind and damage scaled by strength,
  turning speed in the strength, inertia (a stopped ship keeps only the
  velocity it really moved with), and the dock overlap check
  (`dock/overlap.rs`, still any non-Space tile) reading `collides` too.
- Save version 22: tile definitions gain `collides`.

### A second station (demo outpost)

`src/game/demo_scene/outpost/`. A ship can dock with any grid's free port,
not just the station's: `find_dock` already considers every grid outside
the ship's tree, closest port pair first, so a second station needed no
dock change.

- **The outpost** is an anchored grid of its own (`GridId(2)` in the demo),
  14 x 11, at tile (156, 85), about 40 tiles east of the station's hull.
  Levels −1 and 0, each one sealed room. Level 0 has two ports, west and
  east, a lamp, a reactor and cable. A ladder joins the levels, and a cable
  riser carries the reactor's power to the lamp below.
- **Docking there:** at the east port the shuttle docks unturned, as at the
  station. At the west port it docks turned half round. Flying straight
  east from the station, the shuttle stops against the outpost's west hull.
- **Crew** path anywhere connected, as before; nobody lives on the outpost
  yet. Power and air cross a dock as at the station.
- **F7** (board the next grid) cycles station, shuttle, outpost.
- No save format change: grids were already a list. The pinned demo hashes
  are re-pinned after the digest check: the station, the shuttle and their
  entities match main.
