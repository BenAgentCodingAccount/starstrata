# Z-levels: grids several levels tall

Status: done (phases 1 to 7). Each
phase below is one pull request. Under Rule 0, every PR also splits the oversized files it
touches.

## Goal

A station or ship can be several levels tall, as in tgstation's multi-z
maps. People walk up stairs, climb ladders and fall through holes. Air and
light pass through holes, power passes through cable risers, and through a
hole you see the level below.

Tiles on every level behave exactly like today's tiles: floors, walls,
subfloor, doors, machines, cables, building and deconstructing all work the
same on level +1 or level −1 as on level 0. Nothing in a system may assume
level 0, or that levels are only above it.

## Decisions

| Topic | Decision |
|---|---|
| Model | A grid holds a stack of **levels**, all sharing the grid's transform. `Position` gains a `z`. Moving between levels never changes grid. |
| Negative levels | Supported from the start. A grid's levels are any contiguous range of `z`, for example −2 to +1. Level 0 is the grid's base level, not its lowest. |
| Footprint | Every level of a grid has the same width and height, so the tile above `(x, y, z)` is always `(x, y, z + 1)`. Growing a grid later grows all of its levels together. |
| World levels | Levels exist in space. A grid sits at a **world level**, so its level `z` is at world level `grid level + z`. Ports dock only to ports at the same world level. Grids collide only where their world level ranges overlap. Flight stays flat. |
| Changing world level | Later, not in this project. A ship with the right engine will shift its whole stack up or down by **whole levels**, in discrete jumps, not smoothly like flight. The world level lives in the grid's transform, so a jump is one field change. |
| Open space | A new tile kind, **Open**: no floor, so the level below shows through. It is a bare tile on any level above the lowest, the way Space is a bare tile in space. |
| What passes a hole | One rule decides what passes between `(x, y, z)` and `(x, y, z ± 1)`. It asks what is passing (falling, air, light, sight; projectiles later) and looks at the floor between the two tiles. The floor between them belongs to the upper tile. |
| Subfloor over Open | Subfloor is a solid floor. You can stand on it, and it blocks air, light and sight. Building a floor over Open starts with subfloor, as building over Space does now. |
| Ways between levels, now | **Stairs** (walk in their uphill direction), **ladders** (a climb action) and **falling** through Open (people, crew and items). |
| Ways between levels, later | **Ramps**: like stairs, but wheeled things can use them too; other differences may come later. **Elevators**, and a **float up** move where there is no gravity and the space above is clear. The code takes a new way as one new case in one place (see *Ways between levels*). |
| Falling | It happens where there is gravity. There is no gravity system yet, so everywhere has gravity for now, behind one function (`has_gravity`). There is no damage yet, because there is no health system. |
| Air | Flows through Open tiles between levels. |
| Light | Passes through Open tiles between levels, and through Space except over a sealed room's roof. |
| Power | Each level has its own cable networks and `PowerStatus`, joined at **cable risers**: a riser tile joins the network on its level to a riser directly above it. This works like tgstation's multi-z cable hub. |
| Viewing | You see your own level. Through Open tiles, ladders and Space you see the level below, darkened, down a few levels. Seen through Space, a room shows its roof. Levels above are hidden: the camera is under the ceiling. |
| Out of scope | Adding or removing levels on a built grid, ramps, elevators, float up, gravity, projectiles, and changing a ship's world level. Every one of them must be possible later without a refactor (see *Built to grow*). |

## Model

### Positions and levels

- `Position { grid, x, y, z: i16 }`. `Position::primary(x, y)` keeps meaning
  level 0 of the primary grid.
- `Grid` keeps its transform, velocity and flags. Its tile data moves into a
  `Levels` stack:
  - `Levels { lowest: i16, levels: Vec<Level> }` (`src/game/level.rs`),
    addressed only by `z` (`get(z)`, `get_mut(z)`, `zs()`, `contains(z)`,
    `base_z()`; `Grid::level(z)` and `level_mut(z)` call them). No code
    outside `Levels` turns a `z` into a vector index.
  - `Level { tile_map, atmos, light, power, tile_overrides }`: the per-grid
    tile state from before, one per level.
  - Power is one `PowerStatus` per level. The power system finds each
    level's networks on their own, then joins them with `share_across`: at
    dock ports now, and at riser pairs in phase 4, the same way.
- `GridTransform` gains `level: i16`, the world level of the grid's level 0.
  Dock-tree recomputation sets it for child grids from the link, like `x`,
  `y` and the angle, exactly and never accumulated. Drawing never blends it:
  a level change is a jump.

### Tiles

- `TileKind::Open`: no floor and not blocking. Walking onto it is allowed.
  What happens to you then is up to the vertical rules.
- `Underlay` gains `Open`. Each level keeps its own underlay:
  - the lowest level is over Ground or Space, as today;
  - levels above it are over Open;
  - a level below 0 can be over Ground (a basement) or over Space.

  Taking up a tile's floor and subfloor leaves the bare tile
  (`construction::bare_tile`). On any level with a level beneath it is
  Open, whatever the underlay or the tile below says: air, light and sight
  pass down, and it does not block walking. The rules are the same
  everywhere. Things on it fall where the tile below holds them; over
  Space they stay put, as long as there is gravity (floating without
  gravity comes later). Only with no level beneath does the level's own
  underlay decide.

  What it *shows* is display only (`sight::shown_as`): an Open tile right
  over Space is drawn and named as Space, a hole onto nothing, and its air
  drains into the void below. Elsewhere it shows as open space.
- Tile definitions in `assets/defs/tiles.ron` gain a `vertical: (...)` field
  saying what the tile's floor lets through:
  - Open lets everything through;
  - Ladder holds you up but lets air, light and sight through;
  - every other kind lets nothing through.

  Defaults keep today's kinds solid.
- New kinds: `Open`, `Stairs` (oriented, drawn per heading: the heading is
  the uphill direction), `Ladder`, `CableRiser`. Each one is buildable from
  the build menu like any other structure.

### What passes between levels

One function answers every vertical question:

```rust
enum Through { Fall, Air, Light, Sight /* later: Projectile, ... */ }
fn passes(grid: &Grid, defs: &Defs, x: u16, y: u16, lower_z: i16, what: Through) -> bool
```

It reads the floor of the upper tile `(x, y, lower_z + 1)`: its kind's
`vertical` rules in the definitions. (A subfloor needs no rule of its own:
building one on Open makes the tile a Subfloor, which lets nothing through.)
Air, light, sight and falling all call it, and so will projectiles. The rule
for a new kind of thing passing is one new case here. It lives in
`src/game/vertical.rs` with the rest of this section.

### Ways between levels

Movement and crew pathfinding share one function. It lists the vertical
moves from a tile:

```rust
enum VerticalWay { Stairs, Ladder /* later: Ramp, Elevator, Float */ }
fn vertical_moves(grids: &Grids, defs: &Defs, from: Position) -> Vec<(Position, VerticalWay)>
```

- **Stairs** at `(x, y, z)` with uphill heading `d`: a move in direction `d`
  goes to `(x + dx, y + dy, z + 1)`. It needs the tile above the stairs
  `(x, y, z + 1)` to be open (headroom) and the landing to be enterable.
  - Going down, a move downhill from the landing (direction `-d`) goes
    straight onto the stairs (`vertical::stairs_down`, one of the
    `vertical_moves`), where there is gravity. Without gravity, nobody walks
    down: the move goes on over the open tile above the stairs, and the
    player floats there (once gravity is data; see *Built to grow*).
- **Ladder** at `(x, y, z)`: Climb up reaches `(x, y, z + 1)` when that tile
  is also a ladder, and Climb down works the same way. A ladder's upper end
  is an opening that holds you, so you don't fall down it.
  - The player climbs with the right-click menu on their own tile, or with
    keys (`PageUp`/`PageDown`) while standing on a ladder.
- **Falling** is not a move anyone chooses. A new tick system,
  `fall_system`, is added at the **end** of the schedule (existing systems
  are never reordered).
  - It moves every person, crew member and loose item that stands on Open,
    unsupported, with gravity, to the tile below.
  - It moves one level per tick, so a deep shaft takes several ticks.
  - It lands on the first tile it can enter. If the tile below is blocked
    (a wall), the thing stays where it is, held up by what is below.
- **Collapse:** built tiles cut off from the rest of their grid fall too
  (`src/game/collapse/`, right before `fall_system`). Joined means side by
  side on a level, or with a wall, door, window, ladder or riser between a
  tile and the one above. When a tile changes, the pieces touching it are
  looked at: the grid's largest holds, the largest on each level (unless a
  lone tile), and any on ground or with rock in it. Any other falls whole.
  Each tile comes apart into its whole cost, which lands with its loose
  items on the first tile below that did not fall. With only space below,
  the items are lost and the parts go to the nearest tile of their level.
- Crew pathfinding searches over `(grid, x, y, z)`. It takes its vertical
  edges from `vertical_moves`, so crew use stairs and ladders, and any later
  way, as soon as it is listed there. Crew never choose to fall.

### Air, light and power

- **Air:** each level keeps its own `Atmosphere`. After each level steps, a
  vertical exchange runs between `(x, y, z)` and `(x, y, z + 1)` wherever
  `passes(.., Air)` is true. It uses the same exchange as across a dock
  port (`exchange_across`), from the lowest level up, in fixed order.
- **Light:** the light flood fill treats `passes(.., Light)` as a neighbour
  up or down, with the usual falloff. Light is derived, so nothing is
  saved.
- **Power:** cable networks are found per level, then joined at riser pairs
  with the same join machinery as power through a dock port
  (`share_across`).

### Docking and grids

- A port docks only to a port at the same world level. `DockLink` records the
  level difference between the grids as well as the tile offset.
- Walking, crew and air across a port happen on the port's level.
- Collisions (grids phase 5) compare levels only on one world level
  (`src/game/collision/`).

### Drawing

- The snapshot describes the player's level of the view grid, as now. It also
  carries the levels below it, down to a limit (3), each as a layer.
- Drawing order runs from the lowest layer up. Each layer above the lowest
  skips its Open tiles, so the lower layer shows through. Lower layers are
  darkened by their depth.
- Entities on lower levels are drawn in their layer, darkened.
- Other grids are drawn from the viewer's world level, with their own
  lower levels in the same way. A grid wholly below the viewer (a ship
  flying under the upper deck) is seen through the empty space above it,
  down to `SEE_BELOW_LEVELS`; grids wholly above are hidden. All grids'
  layers are drawn together by depth, deepest first (phase 8).
- The HUD shows the player's level. The mouse look window describes an Open
  tile as open and names what is below.
- The terminal renderer draws the player's level only, with a glyph for Open.

### Saves and determinism

- The save version is bumped in phase 1:
  - grid records hold their levels by `z`;
  - entity records hold `z`;
  - the transform holds its world level.
- Phase 1 changes no behaviour. The pinned determinism hashes are re-pinned
  only after the same behaviour digest check used in step 4 of the headings
  plan: entities and grids match `main` after the same runs.

### Built to grow

Things deliberately left out, and how the model leaves room for them:

- **Adding or removing levels:** `Levels` is addressed by `z`, so it can
  push a level on top or underneath. No system caches the level count or a
  vector index.
- **Growing a grid:** all levels grow together (`TileMap::grow` per level).
- **Ramps and elevators:** new `VerticalWay` cases, plus a tile kind (a ramp)
  or an entity (an elevator platform).
- **Float up:** a `VerticalWay` gated on `has_gravity` being false and the
  tile above passing.
- **Gravity:** replace `has_gravity` with real data (per grid or per level).
- **Projectiles:** a new `Through` case.
- **Ships changing world level:** set `GridTransform::level`, after an
  overlap check against other grids.

## Phases

Each phase is one PR with the full gate green.

1. **Levels in the model.** Done.
   - `Levels`, `Level`, `z` on `Position` and `level` on `GridTransform`.
   - Every system reads and writes through the level of the position it acts
     on. Atmosphere, light and power run on every level, each on its own.
   - Docking already matches world levels, and the snapshot draws other
     grids at the viewer's world level.
   - Save version 16.
   - Every grid still has one level, level 0, so behaviour is unchanged. The
     digest check proved it.
2. **Several levels.** Done.
   - `TileKind::Open`, `Underlay::Open` and the `vertical` defs field
     (`fall`, `air`, `light`, `sight`; read from phase 3 on). Open holds
     air, does not block, takes a subfloor build, and crew never path onto
     it. Its art is a dark fallback colour until the ledge sprites arrive.
   - Every system works on levels other than 0. Item pickup now checks the
     level too; `tests/integration/levels.rs` covers building, items, air,
     power and light, crew paths and drawing on levels −1 and +1.
   - The demo station spans levels −1 to +1 (`src/game/demo_levels.rs`): a
     lower deck under engineering, an upper deck over the crew quarters with
     a 3×2 hole, and the stairwell and ladder spots for phase 3.
   - Drawing shows the player's level, and the HUD shows it in the top-right
     corner (`src/render/hud.rs`).
   - Save version 17. Loading sizes its buffer from the zstd frame header,
     since mostly-Space levels compress past the old fixed ratio.
3. **Moving between levels.** Done.
   - `passes`, `vertical_moves`, `has_gravity` and `fall_target` in
     `src/game/vertical.rs`.
   - `TileKind::Stairs` and `Ladder` (discriminants 13 and 14), buildable on
     Floor (site codes 11 and 12). Stairs face away from their builder like
     every oriented tile, so they climb toward them.
   - Walking uphill off stairs goes up them (or nowhere, without headroom
     or a landing). `PlayerCommand::Climb { up }` (save code 13) climbs a
     ladder, from `Page Up`/`Page Down` or the right-click menu's "Climb
     up"/"Climb down" on the player's own tile.
   - `fall_system` runs last each tick: the player, crew and loose items on
     a tile whose floor lets a fall through drop one level, onto anything
     that doesn't block.
   - `find_path_across` takes the definitions and adds `vertical_moves` as
     edges (ladders cost 2); crew walk them, and never step onto Open.
   - The demo has stairs at the stairwell and a ladder between engineering
     and the lower deck. The snapshot's `ladders` map picks each ladder's
     look (`ladder_up`, `ladder_down`, `ladder_both`); stairs draw from
     `stairs_s/_n/_e`. Both are optional art with colour fallbacks.
   - No save format change (new tile and command codes only), so the save
     version stays 17. The pinned hashes are re-pinned after the digest
     check: level 0 and every entity match main, reading the two new tiles
     as the floor they were.
4. **Air, light and power between levels.** Done.
   - `vertical::openings` lists the tiles of a level whose floor lets air
     (or light) through to the level below, row-major.
   - `atmosphere_system` steps each level, then exchanges air and heat at
     every air opening, lowest pair of levels first, then across docks. The
     openings are cached per level pair and found again only when the upper
     level's tiles change.
   - Light is found for all the levels of a grid at once
     (`compute_levels_light`, `src/game/lighting/`): it spreads up and down
     through light openings, losing one level per step as it does sideways.
   - `TileKind::CableRiser` (discriminant 15), buildable on Floor (site code
     13). A riser joins the cable network on its level to a riser directly
     above it; the joined networks share power like docked ones. Drawn from
     `cable_riser.png` (fallback `#C9A227`, terminal `R`); cables connect to
     it.
   - The demo places no riser: joining a lower-deck lamp would change how
     engineering sheds power. Tests cover it instead.
   - No save format change, so the save version stays 17. The pinned hashes
     are re-pinned after the digest check: level 0 (tiles, air, power,
     light) and every entity match main.
5. **Seeing below.** Done.
   - The snapshot carries the levels seen through holes
     (`RenderSnapshot::below`, nearest first, at most `SEE_BELOW_LEVELS` =
     3) and how far down each tile sees (`see_depth`, from
     `passes(.., Sight)`), with each layer's `depth`.
   - A level below keeps only the entities seen through the holes and no
     sites; its tiles hidden under a floor skip their air, light and state.
   - Frames draw each grid's stack, deepest first. A layer draws a tile only
     where nothing above hides it, an open tile over a drawn level draws
     only its ledges (`open_edge_<mask>`, by the sides that meet a deck),
     and each level down is drawn `DEPTH_DIM` (4) light levels darker.
     Tiles and entities share `drawn_level`. CPU and GPU match (a parity
     scenario from the upper deck); the CPU now blends sprite pixels that
     are not opaque, as the GPU does.
   - Other grids are drawn with their own levels below, the same way.
   - Cable variants and ledges share one mask-image set (`MaskSprites`).
   - The look window and tooltip name what is below an open tile (or a
     ladder): "Below: Floor, Engineer", then "2 levels down: ...".

6. **Seeing through Space, and roofs.** Done. Rendering only: air,
   light and falling are unchanged.
   - Space lets sight through (`vertical: (sight: true)` in
     `assets/defs/tiles.ron`), so from an upper level you see the station
     below instead of a field of space.
   - Tile definitions gain `room`: `Inside` (default), `Bound` (Wall, Door,
     Airlock, open or shut) or `Outside` (Space, Ground). A **room** is the
     tiles that the outside (Outside tiles and the map's edge) cannot reach
     without crossing a Bound (`sight::inside_rooms`).
   - One rule, `sight::SightDown`, says where the view down from a tile
     stops; the snapshot (`see_depths`) and the look window both use it.
     Through Space, a tile inside a room shows its **roof**: the roof hides
     its things and stops the view. Through a hole (Open, a ladder) there is
     no ceiling, so the room's contents show. Space seen through Space is
     just space: the view stops at the top of the column.
   - The snapshot carries `roofs` beside `see_depth`; a roof draws from the
     optional `roof.png` (fallback `#4A505C`), its walls draw as usual, and
     the tooltip says "Below: Roof".
   - Saves keep their definitions, so the save version is 21. The pinned
     hashes are re-pinned after the digest check: entities and grids after
     1000 and 3000 ticks match main.

7. **Sealed roofs.** Done.
   - A roof covers a room's walls, doors and airlocks too
     (`sight::roofed_tiles`: inside a room, or a bound beside one,
     diagonals included). A sealed station seen from above is one
     ceiling, with the windows, doors and airlocks at its edge seen from
     above too; what is further in stays hidden. A wall with no room beside it still draws as a wall. Only
     gaps unseal a room: doors count as walls, open or shut.
   - **Light (simulation):** Space lets light through (`vertical: (light:
     true, sight: true)`), except where it lies over a roofed tile
     (`vertical::openings`). Light from an unsealed room or from a lamp out
     in space rises through Space to the levels above, and light from above
     falls into open areas. A sealed room's light never leaves it. The
     light system caches the openings until a level's tiles change.
   - **Roof light (drawing):** a roof is drawn at the light of the tile
     above it, so only light on the viewer's side lights it (lamps on the
     upper level, through windows but not walls, and light rising from
     open areas below), and never darker than starlight (`STARLIGHT` in
     `snapshot/build.rs`). Windows in it glow while the room behind is lit.
   - No save format change. The pinned hashes are re-pinned after the
     digest check: entities and grids after 1000 and 3000 ticks match main.

8. **Other grids seen below.** Done. Rendering only.
   - `SightDown` may start above a grid's highest level: the levels it
     lacks are empty space, so its top level is seen as through Space, and
     a sealed ship below shows one ceiling (the same roof rule, colour and
     `roof.png` as a station), lit by the stars.
   - The snapshot takes every other grid with a level at the viewer's world
     level or up to 3 below it. A grid wholly below gets an empty Space top
     layer, with its own levels in `below` at their depth from the viewer.
   - Drawing order: every grid's layers in one list, deepest first, and at
     each depth the other grids in id order, then the viewer's grid
     (`layers_back_to_front`, shared by the GPU and CPU frames). Before,
     each grid drew its whole stack in turn, so a station's lower-deck roof
     could cover a ship flying above it.
   - Mouse look over another grid is still not done (it reads only the
     viewer's grid).

New art: open-space ledges, a roof, stairs `_s/_n/_e`, ramps (for later), ladders and the
cable riser, commissioned with `docs/art/z-levels-art-prompt.md` so it arrives
before phases 3 to 5. Until then, stand-ins can be drawn in code.
