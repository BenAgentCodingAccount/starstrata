# Starstrata: rules for agents and developers

Starstrata is a space simulation RPG in Rust, inspired by the deep simulation of *Dwarf Fortress*. `src/game/` is a pure, deterministic simulation on `bevy_ecs`; `src/render/` holds the viewports (terminal, 2D window), and the window renderer is behind the `graphics` feature.

## Grill first

When the maintainer asks for a change, run the `mattpocock-skills:grilling` skill before starting if anything about it is even slightly ambiguous. Skip it only when you are 100% certain what they want.

## Rule 0: maintainable, agent-editable, fast

This outranks convenience in every change, feature or fix.

1. **Easy for agents to edit:** small files with one concern each, small functions that each do one thing. Split a large file whenever a split is possible.
2. **Fast:** performance is a design goal, not a later pass.
3. **Refactor now if it will be needed later.** Before and during every change, check whether the structure (files, modules, types, data flow, systems) should change for maintainability or speed. If a refactor will be needed eventually, do it now, even when it is expensive; weigh heavily in its favour.
4. **Ask first** when unsure a refactor is worth it, or when it spans several systems or changes the design. Otherwise build feature by feature, system by system, as directed: no monolithic multi-system rewrites without approval.

Oversized now, split it when you work in or next to it (counts as of 2026-12-10; drop a file from the list once it is split):

- None at the moment.

## Simulation rules

Code comments cite these as "AGENTS.md Rule #N".

1. **The simulation knows nothing of rendering.** `src/game/` never imports graphics, windowing, UI or TUI crates and never names `crate::render`, tests included (`tests/integration/layering.rs` checks). It builds and runs headless; nothing in it needs the `graphics` feature, and the default build must compile without any graphics crate. Viewports read it through `src/game/view/` between or during ticks, read-only, and pick sprites themselves (`src/render/snapshot/entities.rs`). Don't assume one global state shared by viewports. Graphics code lives in `src/render/` behind `#[cfg(feature = "graphics")]`.
2. **Discrete ticks only.** Every state change happens in a tick (`tick_count`); never pass a frame `dt` into the simulation. The same start state and inputs must give identical results.
3. **Commands are queued.** Player input becomes `PlayerCommand`s (`Move`, `Interact`, `PlaceSite`, ...), and AI actions are queued intents too; both are resolved inside ticks. Every actor has their own queue and gets one command per tick: a turn (`Face`) and the command after it count as one. A system carries a command out for the actor it names (`take_commands` in `orders.rs`), never for `PossessedActor`, which only says where the player's input goes. One exception: the possessed person works on sites two to three times as fast (`work_system`, by `skills.ron`).
4. **Fixed system order.** `core_systems()` in `src/game/schedule.rs` lists every system in an order that is part of determinism: add new systems there, never reorder existing ones.
5. **No iteration-order leaks.** `HashMap`/`HashSet` are for lookups only (iterating one in `src/game/` is a clippy error, `iter_over_hash_type`). `Query::iter` order changes across save and load: sort by `PersistId` (or position) before order can change a result, as the crew systems do.
6. **ECS.** Entities are pure IDs with minimal, composable data components. Each tick system is a `bevy_ecs` system (`pub fn name_system(world: &mut World)`, reaching the `Grids` resource through `with_grids`; state kept between ticks goes in a `Local`) and does one well-defined transformation.

## Possession

Whatever crew do on their own or on orders, a possessed person can do too, faster than crew would, and the window shows how. Design each new system with its possessed version. A system may be for the possessed only, never for crew only.

## Where things go

- **Stats and rules of kinds of things** go in `assets/defs/*.ron`, never in code: names, costs, stack sizes, power numbers, default uses, light, what blocks light or crew, what builds on what, crew routines. They come from the `Defs` resource (`engine.defs()`, or `world.resource::<Defs>()` in a system). Code keeps only the kinds themselves and rules about a tile's state (a door blocks while closed). One instance that differs from its kind gets a `StatOverrides`. See `docs/design/defs-and-mouse.md`.
- **Components** go in `src/game/world/components.rs` or in the module that owns the feature (for example `src/game/construction.rs`).
- **Tick systems** go in `src/game/systems/`, one module per area, listed in `core_systems()`. Import them from `crate::game::systems`, and the schedule's resources and helpers from `crate::game::schedule`.
- **Document** in doc comments how components interact, and every assumption about grid dimensions, component dependencies and tick order.

## Tests

- **Unit tests for all core simulation logic,** covering determinism and edge cases (moving into blocking tiles, out-of-bounds queries). They go in a `#[cfg(test)] mod tests` beside the code: inline while short, and in a sibling `tests.rs` (the module becomes `name/mod.rs` + `name/tests.rs`, as `atmosphere/` is) once the tests would outweigh the code or push the file past a few hundred lines. Shared helpers: `src/game/test_support.rs`.
- **Integration tests** are modules of `tests/integration/` (one binary; `main.rs` lists them), never new files directly under `tests/`.
- **Save format:** if you change `SimState` or any save encoding, bump `SAVE_VERSION` in `src/launcher/save_system.rs` and append an entry to `SAVE_FORMAT_HISTORY` in `tests/integration/save_format.rs`.
- **A test that is stale** because behaviour changed on purpose gets updated, and the commit message says so. Never delete, `#[ignore]` or `#[allow]` your way past a real failure.

## Workflow

1. **Before starting,** check the latest CI run on `main` (`gh run list --branch main --limit 1`). If it is red, report it on the issue tracker and stop.
2. **Issues are for deferred work** (ideas, bugs, features for later). Work the maintainer asks for and that is done right away gets no issue.
3. **One change, one branch, one PR.** Branch from the latest `main` as `agent/<short-slug>`, or `agent/<N>-<short-slug>` when there is an issue (`agent/79-text-baseline`). The PR into `main` says what changed; with an issue it says `Refs #<N>`, never `Closes`, `Fixes` or `Resolves`, and the maintainer closes the issue. Review fixes go on the same branch and PR.
4. **Never push to `main`;** the pre-push hook refuses. `STARSTRATA_ALLOW_MAIN_PUSH=1` lets a maintainer push once; agents never set it.
5. **Merge your own PR** (squash, delete the branch) once CI is green.
6. **A blocked ticket waits** until every blocker is closed, which means its PR is merged; `needs-review` is not done.
7. **Pushing runs the full gate.** The pre-push hook (enable it once per clone: `git config core.hooksPath .githooks`) runs the gate below, and CI runs it again on the PR. Don't run it by hand before pushing, which builds everything twice; while working, build and test only what the change touches (`cargo test --lib <module>`, one feature config). Never push past a failing gate.
   ```bash
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo clippy --all-targets --features graphics -- -D warnings
   cargo test
   cargo test --features graphics
   ```
8. **Keep builds few:** no extra `target` directories (worktrees, `--target-dir`).

## Layout

```
starstrata/
├── AGENTS.md            # These rules (CLAUDE.md imports this file)
├── README.md            # Project overview
├── THIRD_PARTY_NOTICES.md  # Licenses of dependencies and bundled fonts
├── Cargo.toml           # Crate manifest; the `graphics` feature gates the renderer
├── src/
│   ├── main.rs          # Binary entry: launch, build engine and renderer, hand off to a loop
│   ├── app/             # Binary-only code: renderer choice, terminal loop (its inventory: `terminal_inventory.rs`), the window game
│   │                    #   (`graphics/`: a winit app run by `run_app`, one file per step (the free camera's build mode: `build_mode.rs`, its window: `build_palette/`; the free camera's bar of tools, crew chips, grid tabs and alert pills, and its clicks: `rts_bar/`; the skills panel, whose it shows and its clicks: `skills_panel/`; the debug menu (F1), what each row does: `debug_menu/`; the resource readout, its clicks and settings: `resource_panel/`; the system map, what its clicks do: `system_map/`; the activity log's panel, which entries show, its search and scrolling: `activity_panel/`; taps and held WASD turned into steps: `walk.rs`; the free camera's shortcut keys: `shortcuts.rs`; panels closing those they cover: `panels.rs`; which panel is on top under the mouse, for clicks and hovering: `layers/`; things read from the engine and kept a few ticks: `tick_cache.rs`; every window drawn off screen at two sizes and checked to fit, `pictures.rs`: set `STARSTRATA_UI_PICTURES` to a folder to get the PNGs); open screens in `screens/`, the inventory panel and its tab in `inventory_panel/`), window input (`winit_input/`)
│   ├── lib.rs
│   ├── game/            # Pure simulation (no rendering deps, no dt)
│   │   ├── mod.rs       # Re-exports and `spawn_with_id`
│   │   ├── engine/      # `GameEngine`: constructors, `tick()`, read-only accessors (`mod.rs`); possessing and letting go of people, the view with nobody possessed, its level and grid (`possess.rs`); debug keys acting between ticks: raiders, a raider ship, a fire (`debug.rs`); giving and taking back orders (`pawn_orders.rs`); the alarm, telling people to arm (`defence.rs`); planning blueprints from the free camera (`designate.rs`); painting floors (`paint.rs`); `tests.rs`
│   │   ├── people.rs    # Who counts as a person (crew, the possessed, anyone with a body), never only the possessed
│   │   ├── allegiance.rs # `Allegiance`: whose side a person is on (a `GridOwner`; the player's by default); who fights whom (`are_hostile`)
│   │   ├── ai/          # The combat AI for everyone nobody possesses: `combat_system`, before crew_plan (`combat.rs`, marks the `Engaged`); who sees which enemy (`foes.rs`); aiming off by `handling.ron` `ai` through `Fire` (`shoot.rs`); never through a friend, stepping aside for a clear shot (`angle.rs`), whom a shot puts at risk, for turrets too (`line_of_fire.rs`); the unarmed out of sight (`hide.rs`); a faction closing in (`advance.rs`); raiders for scenes, tests and the debug key (`raiders.rs`)
│   │   ├── defence/     # The alarm (see docs/design/alarm.md): who fights and who shelters (`stand_to`), who took up arms (`UnderArms`)
│   │   ├── raid/        # Raiders' ships (see docs/design/raids.md): a raid from start to end, `raid_system` (after flight) (`mod.rs`), when the next comes and from where (`menace.rs`), the way in (`entry.rs`), their craft (`craft.rs`) and its moves (`flight.rs`), drifting over from it in suits (`eva.rs`), robbing and going back (`crew.rs`); numbers in `threats.ron`
│   │   ├── trade/       # Traders: one coming, docked and leaving, `trade_system` (after the raids) (`mod.rs`), what each side has and a deal, `deal` (`deal.rs`); numbers in `trade.ron`
│   │   ├── visitors.rs  # Others' ships flying in, docking and flying off, for raids and traders
│   │   ├── schedule.rs  # `core_systems()` (every system, in the fixed order), chained into `default_schedule()`; `TickCount`, `with_grids`
│   │   ├── orders.rs    # Commands per actor: `ActorCommand`, everyone's queues, `TickCommands`, `take_commands`
│   │   ├── pawn_orders/ # Whole jobs for people nobody possesses: `PawnOrder`, `OrderQueue`, `GraceWait`; walking and acting on them, for jobs too (`carry_out.rs`, run by `crew_plan_system`); who of several should go (`select.rs`); going after an enemy (`attack.rs`)
│   │   ├── systems/     # Tick systems, one module per area; big ones are `name/mod.rs` + `name/tests.rs`
│   │   │   ├── movement/        # face_system, movement_system; the encumbered player's step wait (`step_wait.rs`)
│   │   │   ├── crew/            # crew_plan_system, crew_move_system; keeping out of air that hurts, internals on and off (`flee.rs`)
│   │   │   ├── interact.rs      # interact_system
│   │   │   ├── items/           # item_system
│   │   │   ├── construction/    # place_site_system, cancel_site_system, work_system
│   │   │   ├── power.rs         # power_system
│   │   │   ├── atmosphere.rs    # atmosphere_system (the pressure step, then the mixing pass on its ticks)
│   │   │   ├── dock.rs          # board_system, dock_system
│   │   │   ├── flight.rs        # flight_system (helm controls, grid motion)
│   │   │   ├── damage.rs        # tile_damage_system (collision impacts; a no-op hook for now)
│   │   │   └── fall.rs          # fall_system (things on a hole drop a level; runs last)
│   │   ├── persistence/    # `sim_state()`, `from_sim_state()`, `canonical_hash()`; grid and level records (`grids.rs`); one codec per saved component (`components.rs`)
│   │   ├── airlock.rs   # Which sealed airlocks crew open and seal again: docked ports, and those inside with safe air on both sides
│   │   ├── test_support.rs # Shared helpers for the unit tests
│   │   ├── world/       # Re-exports all of: `tile_map.rs` (tiles, `TileMap`), `fixtures.rs` (wall fixtures a `TileMap` keeps), `subfloor.rs` (`SubfloorKind`, `SubfloorSet`: what is laid under a tile), `tile_damage.rs`, `tile_material.rs`, `tile_paint.rs` and `tile_wreck.rs` (what a tile has lost, what it is made of when not plain, the paint on its floor plate (see docs/design/floor-paint.md), and what a wreck was), `components.rs` (ECS components: `Position` with its level `z`, `Path`, ...), `commands.rs` (`PlayerCommand`, `MoveIntent`)
│   │   ├── state.rs     # `SimState` save records
│   │   ├── grid.rs      # `Grids` (a World resource): stations and ships, transforms, whose each is (`GridOwner`)
│   │   ├── level.rs     # `Levels`, `Level`: a grid's stack of tile layers by `z` (see docs/design/z-levels.md)
│   │   ├── worth.rs     # What things are worth (`value` in `items.ron`)
│   │   ├── vertical.rs  # Between levels: `passes`, `vertical_moves` (stairs, ladders), `fall_target`, `openings`, `SEE_BELOW_LEVELS`
│   │   ├── sight/       # Seeing down through floors: `SightDown` (where the view stops, roofs), `inside_rooms` (rooms vs the outside), `roofed_tiles` (what a sealed roof covers); line of sight on a level, and what blocks it, shared with the renderer, and across the grids of a sector (`line.rs`)
│   │   ├── heading.rs   # `Heading` (N/E/S/W, south default), local-direction rotation, `HeadingDef`
│   │   ├── collapse/    # Pieces cut off from their grid break up and fall to the level below, `collapse_system` (only by tiles changed this tick, `ChangedTiles`); which pieces hold (`pieces.rs`)
│   │   ├── collision/   # Grids colliding: what collides and overlap depth (`mod.rs`), the square test (`geometry.rs`), moving with sub-steps (`motion.rs`)
│   │   ├── dock/        # Dock links between grids (`mod.rs`); finding, docking, undocking (`find.rs`); the overlap check (`overlap.rs`); crew cycling a docked port's airlocks (`airlocks.rs`)
│   │   ├── defs/       # `Defs`: stats and rules of every kind of thing, from assets/defs/*.ron; `StatOverrides`
│   │   ├── equipment/   # `EquipSlot`, `Equipment`, `Contents`; carried order, the rules (`rules.rs`), encumbrance (`load.rs`), costs (`stock.rs`), containers in reach (`outside.rs`), outfits, containers made full (`kit.rs`, medkits) (see docs/design/inventory-equipment.md)
│   │   ├── lighting/    # `LightMap`; `compute.rs` (light across all levels, and its sources), `hue.rs` (the colour each tile's light is drawn in, from the sources' `light_color`), `system.rs` (`light_system`, cached)
│   │   ├── medical/     # Bodies (see docs/design/medical.md): kinds (`kinds.rs`), `Body` and its damage rules (`body.rs`), worn protection and gas tanks (`gear.rs`), attacks and worn armour (`armor.rs`; the hit itself is `game/attack.rs`), what the tile does (`exposure.rs`), whether a tile would hurt someone as they are dressed (`hazard.rs`), breathing out onto the tile (`exhale.rs`), a tick of life: breathing, bleeding, the wrong-blood reaction (`life.rs`), lying down (`lying.rs`), IV drips and blood bags (`iv.rs`), the sleeper (`sleeper.rs`), surgery (`surgery/`), reagents (`reagents.rs`) at work in a body (`chemistry.rs`), pills, bottles, syringes and medipens (`medicine.rs`), wound care on a part (`wound_care.rs`), going hungry and eating (`hunger.rs`, see docs/design/food.md), cuts from sharp items (`cuts.rs`), treating as a timed action (`treatment.rs`), `medical_system` and `downed_input_system` (`system.rs`); tests in `tests/`
│   │   ├── mood/        # Mood (see docs/design/mood.md): how the player's people feel, the thoughts behind it and what it does to their pace, `mood_system` (after the bodies' tick); breaking down and what the broken do, called by `crew_plan_system` (`breakdown.rs`); the possessed talking them down (`talk.rs`); numbers in `mood.ron`
│   │   ├── atmosphere/  # Air (oxygen, nitrogen, carbon dioxide) and heat per tile: types (`mod.rs`), one pressure step's maths (`step.rs`), over the tiles that hold air, found when tiles change (`air_tiles.rs`), a few steps a tick, each gas mixing on its own, a slower pass (`mixing/`), heat made by fires and lost to the hull (`heat.rs`), scrubbers and oxygen generators, `life_support_system` (`life_support/`)
│   │   ├── power/       # Networks and sharing (`mod.rs`); each tile's network (`tiles.rs`); battery banks filling and emptying (`battery/`; what each holds is kept on its `Level`); reactor fuel: burning, loading, `refuel_system` (`fuel/`); reactors going wrong and leaking heat until repaired, `fault_system` (`fault/`)
│   │   ├── pipes/       # Gas in pipes (see docs/design/pipes.md): the nets a grid's pipes and tanks form, kept on its `Grid` (`nets.rs`), amounts of gas (`gases.rs`), pumps, valves, filters, vents, intakes and air supplies (`fittings.rs`), setting them (`orders.rs`), water beside the gas, ice melters (`water.rs`, see docs/design/water.md), `pipes_system` (after life support)
│   │   ├── farming/     # Crops in hydroponics trays (see docs/design/farming.md): what there is to do at one (`mod.rs`), growing and what harms a plant, `farming_system` (after the pipes) (`growth.rs`), planting, tending and picking (`work.rs`), choosing what a tray grows (`sow.rs`)
│   │   ├── stocking/    # Machines kept stocked by hand or by crew (ice melters): what one takes and is short of, `stock_system`
│   │   ├── signals/     # Signal wires carrying numbers (see docs/design/signals.md): the nets and what they carry, `signals_system` (before power) (`mod.rs`), how a thing on one is set (`wired.rs`), what sensors read (`sense.rs`), what goes by a wire (`obey.rs`), logic boxes (`logic.rs`), setting them (`orders.rs`)
│   │   ├── laid_nets.rs # Which pipes or signal wires join up, across levels too
│   │   ├── switching.rs # `turn`: opening, sealing and switching a tile, whoever does it
│   │   ├── construction.rs, repair.rs, items.rs   # building sites; mending damage and wrecks (`repair.ron`); item kinds and splitting a stack in place (`split_item_stack`)
│   │   ├── facing.rs    # Which way a building faces: what turns, how a plan sits by itself, whether it can stand turned that way
│   │   ├── front.rs     # The sides things are used from (`Access`: front only, all but the back, all round), whether one is open, turning blocked ones
│   │   ├── fire/        # Fire (see docs/design/fire.md): loose items catching fire, burning on oxygen into carbon dioxide and heat, burning away (`burn.rs`, `fire_system`, after the atmosphere); fires on tiles: furniture, crops, sparks (`tiles.rs`); spreading, and what starts one (`spread.rs`); sprays from extinguishers, `spray_system` (before the fires burn) (`extinguish.rs`); blowing up (`blast.rs`, `explode_at`); `ItemCondition`, `Burning`; what burns in `items.ron` and `tiles.ron`, the rules in `fire.ron`
│   │   ├── reservations.rs  # `ReservedFor`: an item stack claimed for a job and its hauler; handling it takes the claim off
│   │   ├── left_alone.rs  # `LeftAlone`: an item crew who find their own work don't touch; gone once it is picked up
│   │   ├── blueprint/   # `Blueprint`: a job planned on a tile before it is a site; staged, in transit and missing materials worked out from claimed stacks, promoting to a site, cancelling; planning many at once: lines, a mass deconstruct's layers, cancelling blueprints and sites in a rectangle (`designate/`)
│   │   ├── spacewalk/   # People on Space tiles: where they can hold on to the hull and step (`can_step`); movement lets anyone out, pathfinding only leads those already outside or in a suit (`is_suited`), who cycle sealed airlocks (`through_lock`), as the possessed do suited or not; drifting free: `Drifting` in place of a `Position` (`drift.rs`), what they run into (`catching.rs`), letting go (`push_off.rs`), what steers them (`drive.rs`)
│   │   ├── activity/    # The activity log (saved, newest 2000 entries): `tell`, `did`, `happened` from wherever something happens, `activity_system` last in the tick writes down what the player's side knows of (`witness.rs`); the words for shots in `combat.rs`, building in `build.rs`, levels gained in `skills.rs`, the rest in `other.rs`; news told `aloud` is shown as a message too (`Bulletin`); bleeding, down and dead found by comparing with the tick before (`condition.rs`). No rule reads it
│   │   ├── names.rs     # People's names, from their `PersistId` alone
│   │   ├── spacing/     # Keeping people off one another's tiles: `spacing_system`, between the combat AI and `crew_plan_system`; who steps off a shared tile, crowds (3 or more) before all else; not stopping on a taken tile, going round people, not walking as one (`way.rs`); who is on each tile, looked up once for crew planning (`places.rs`)
│   │   ├── shipyard/    # The player's own ships (see docs/design/ships.md): a frame built outside a free airlock becomes a docked grid, `shipyard_system` (after `work_system`) (`mod.rs`); what it needs, letting air in, launching it (`launch.rs`); size and names in `flight.ron`
│   │   ├── thrust.rs    # Engines on a hull: which work, and how fast they push what the ship weighs (`push`; see docs/design/engines.md); numbers in `flight.ron`
│   │   ├── sector/      # `SectorId`: separate spaces grids are in; only grids of one sector meet, so compare places through `Grids::in_sector` (`mod.rs`); a ship engaging its drive, `transit_system` (after flight; `transit.rs`), once clear of every other grid (`gap.rs`); the system map made from the game's map seed, `SectorMap` (`sites.rs`); new sites turning up, `turn_up_system` (`turn_up.rs`); what is at a site, made when a ship first arrives (`places/`): asteroids (`belt.rs`), hulls from floor plans (`hulks.rs`); numbers in `sectors.ron`
│   │   ├── mining/      # Mining modules on a hull's outside: where one hangs (`mount`), the rock it reaches (`target`), what one is doing (`status.rs`), `mining_system` (after power; switched per ship at the helm); its numbers and the ores in `tiles.ron`
│   │   ├── refining/    # Refineries: loading one with ore and working at it, `tend_system` and `refining_system` (after power; its fumes go into the air), what one is doing (`status.rs`); recipes in `refining.ron`
│   │   ├── crafting/    # Components that come out as good as their materials and their maker (see docs/design/crafting.md): `make`, once, by the weighted formulas (`formula.rs`), kept as numbered variants items name (`variants.rs`); the parts fitted into machines, which work out what they do once (`parts.rs`); guns and gear by their parts and maker (`gear.rs`); how it is told is `view/crafting.rs`; numbers in `crafting.ron`
│   │   ├── fabricator/  # Fabricators, and stoves, which cook the same way: the queue and what is kept in stock, told between ticks (`orders.rs`), loading one and working at it, `tend_system` and `fabricator_system` (after refining), what one is doing (`status.rs`); recipes in `fabricator.ron`
│   │   ├── sensors/     # Hull sensors scanning the system map's sites, `sensor_system` (after the fabricators), the console crew man (`console.rs`); telling an active radar to ping (`ping.rs`), what one is doing (`status.rs`); numbers in `sensors.ron`
│   │   ├── workplace.rs # Machines worked at from their front (refineries, fabricators, stoves, sensor consoles, trays): which one someone faces, who works there, where what it makes goes
│   │   ├── turrets/     # Laser turrets: where one hangs outside (`mount`), whom it shoots, `turret_system` (after the shots in flight, before guns; shoots through `guns/`); its numbers in `tiles.ron` (`turret`)
│   │   ├── skills/      # `Skills`: a person's levels (0-10) in Engineering, Construction, Medicine, Combat and Farming, from their role's profile; what a kind of work needs and how fast and surely each does it (`skills.ron`), the failure roll; experience from work done and the levels it gives, `practise` (`practice.rs`)
│   │   ├── jobs/        # Jobs nobody ordered (hauling to blueprints, site work, refuelling reactors, stocking machines, seeing to crops, refining ore, making parts, tidying onto stockpiles, manning sensors): `JobKind`, `JobAssignment`, `can_take_job` (`mod.rs`, with the skill gate); the board, worked out each tick (`board.rs`); handing jobs to the closest free crew, the more skilled of equals first (`dispatch.rs`); carrying a job out through the pawn-order runner (`steps.rs`); what crew already hold taken to a blueprint, else put away (`carried.rs`); fighting fires, before all else (`firefight.rs`); taking up arms and putting them away (`arms.rs`); looking after the hurt, next (`care/`, see docs/design/care.md); the hungry going to eat, after that (`meals.rs`); suiting up for work out on the hull or where there is no air (`outside/`; numbers in `spacewalk.ron`); tidying loose stacks onto stockpiles, last of all (`tidy.rs`); run by `crew_plan_system`
│   │   ├── jobs/        # Jobs nobody ordered (hauling to blueprints, site work, refuelling reactors, stocking machines, seeing to crops, refining ore, making parts, tidying onto stockpiles, manning sensors): `JobKind`, `JobAssignment`, `can_take_job` (`mod.rs`, with the skill gate); the board, worked out each tick (`board.rs`); handing jobs to the closest free crew, the more skilled of equals first (`stacks.rs  # `FreeStacks`: the unclaimed items by kind, and the nearest of them
│   │   ├── storage/     # Storage units: one hidden container per tile that stores things (Storage, Recharger) (`StorageUnit`), made and removed with the tile; stockpiles: tiles marked to keep things of a kind (kept on each `Level`, `stockpiles.ron`), and where a loose stack is carried, by tier (`stockpile/`)
│   │   ├── survivors/   # People waiting at a distress beacon, and joining the crew when found, `join_system`; numbers in `sectors.ron`
│   │   ├── structure_damage/  # `hit_tile`: the one rule for damaging tiles (thresholds, breaking; `toughness` in `tiles.ron`, damage kept in `world/tile_damage.rs`); repair and rebuild blueprints a hit plans on the player's grid (`auto/`)
│   │   ├── subfloor/    # The subfloor layer's rules: what can be laid or taken up where, and what a floor's removal bares (the sets live in each `TileMap`; kinds in `subfloor.ron`)
│   │   ├── fixtures/    # Wall fixtures (wall lights): where they hang, building and taking them down, switching (the data is in `world/fixtures.rs`, kept by each `TileMap`)
│   │   ├── guns/        # Guns (see docs/design/projectiles.md): what is loaded in guns, magazines and power cells, loading and reloading (`ammo.rs`), how a gun is held and its spread (`stance.rs`; numbers in `handling.ron`), firing (`fire.rs`), shots in flight and what they hit (`flight.rs`, `path.rs`; people's shape: `figure.rs`, `hitbox.ron`), what fired a shot, a gun or a turret (`weapon.rs`), what shots did last tick for viewports (`trace.rs`), power cells charging in a recharger and guns that charge themselves (`recharge.rs`), `projectile_system`, `gun_system` and `recharge_system`
│   │   ├── pull/        # Pulling a person or loose item behind you (`Pulling`; `movement_system` takes the command and brings it along)
│   │   ├── looting/     # Taking things off the fallen (`Looting`): who may be taken from (`is_open_to`), `loot_system` (after the items); times in `slots.ron` (`strip_ticks`)
│   │   ├── spots/       # Where on its tile a loose item lies (`Spot`): chosen (`PlayerCommand::Place`) or the first free one, `spot_system`
│   │   ├── look/        # `look_at`: what the player sees of a tile (mouse hover, clicks)
│   │   ├── objects/     # Placed objects (decorations) and their footprints: `footprint`, `object_at`, `objects_system` (tiles they block); building one, its plan and site standing for the whole footprint (`build.rs`)
│   │   ├── view/        # Read-only views for viewports: `things_on`, `ground_items`, `crew_debug`; carried items and `can_move_item` (`equipment.rs`), one item wherever it is (`item.rs`), what lies on a tile and who can know of it (`tile_things.rs`), what is in hand and what a point is on (`held.rs`), load (`load.rs`), item kinds per slot for drawing gear (`gear.rs`), blueprints on a level (`blueprints.rs`), a body for the health doll (`health.rs`), who stands where, who takes orders and the roster of the player's people (`people.rs`), who drifts in space (`adrift.rs`), what a suit helmet shows (`suit.rs`), a person's skills and what they do now (`skills.rs`), what the player has of each kind of item, stockpiled and owned, and how much is spoken for, in broad groups (`resources/`), what is going wrong on the player's side: a fire, a reactor fault, low fuel, vacuum, too little oxygen, foul air, low food, hunger, hostiles, crew down (`alerts/`), how the ship at whose helm the player is stands (`helm.rs`), a machine as its own console shows it (`console.rs`), what builds another of a tile (`copy.rs`), the system map as far as it is known (`system_map/`), what there is to order at a tile (`order_tile.rs`), the analyzer's readout and what anyone sees (`scan.rs`), power producers, and powered lights, with their networks' load (`power.rs`), where turrets aim (`turrets.rs`), what lies under a tile's floor (`under_floor.rs`), pumps, valves and tanks (`pipes.rs`), what is on signal wires (`signals.rs`) (no sprites)
│   │   ├── persist_index.rs # The entity with a `PersistId`, found at once (`by_id`)
│   │   ├── fast_hash.rs # `FastMap`, `FastSet`: hash maps for hot lookups (never iterated)
│   │   ├── read.rs      # `read::with::<C>(&world)`: read entities through `&World` (read-only accessors take `&self`)
│   │   ├── pathfinding/ # A* and nearest-place searches (`mod.rs`); the levels a search walks over, quick where no dock or stairs are near (`ground.rs`); what it keeps per tile (`tiles.rs`)
│   │   ├── routine.rs, rng.rs, trig.rs, action.rs
│   │   └── demo_scene/, demo_levels.rs, test_room.rs   # Starting scenes, drawn as text floor plans (`demo_scene/plan.rs`: the legend): the station's level 0 (`station.rs`), its reactor hall and lounge (`demo_levels.rs`), the shuttle (`shuttle.rs`), the outpost (`outpost/`), the derelict to salvage (`derelict.rs`), the stockpiles they start with (`stockpiles.rs`), what lies out in the open (`lying.rs`) and in the storage units (`storage.rs`), the paint on the floors (`paint.rs`), the crops in the trays and the stove's menu (`crops.rs`), the station's automatic airlock (`airlock.rs`)
│   ├── render/          # Viewports: terminal, snapshots, UI (`ui/`, one file per screen, all in one look (see docs/design/ui.md): colours and sizes in `theme.rs`, the suit helmet's panel in `suit/`, windows, buttons, tabs and tooltips in `widgets.rs`; lines with some words marked as what they are (`Rich`, `Ink`) in `widgets/rich.rs`, and finding those words in what the simulation wrote in `lexicon.rs`; the build window: `build_palette/`; the death screen is `death.rs`; the skills and mood panel and its tab: `skills/`; the debug menu, its rows and their words: `debug_menu/`; a fabricator's window: `fabricator.rs`; the trade window: `trade.rs`; a ship being built and its launch: `ship.rs`; what lies under a tile: `under_floor.rs`; consoles, the glowing displays of computers: `console/` (`mod.rs`: the parts they are made of; `helm.rs`; `machine/`: any other machine's, what each kind shows in `readout.rs` and `readout/`); the shapes that glow, worked out by the shader: `shape.rs` (`graphics/gpu/shape.wgsl`, and alike for the CPU in `graphics/shape_pixels.rs`); the system map, its plot, the site chosen and the sensors: `system_map/`; the resource readout, its menu and settings: `resource_counter/`; the activity log's panel: `activity/`), HUD readouts (`hud.rs`; the speed buttons: `speed_buttons.rs`; the free camera's bar laid out and drawn: `rts_bar/`; the bars over work under way: `job_bars.rs`; the marks by unhappy heads: `mood_marks.rs`; the health doll and terminal health line: `health_hud.rs`; what the body does to sight: `vision.rs`; bodies in words, the analyzer's readout: `medical_text.rs`), what the possessed person can see, the rest hidden by the window (`sight/`: shadowcasting in `cast.rs`, kept between frames by `kept.rs`), mouse (`mouse/`: reach and clicks, shooting (`aim.rs`, `crosshair.rs`), the right-click menu, the menu of orders (`order_menu.rs`), tooltip and look window); `graphics/` behind the feature
│   │                    #   `sprite_registry/`: sprite ids from the defs' keys (`gear.rs`: worn and held pictures; `fixtures.rs`: wall lights lit and dark; `effects.rs`: what shots do to things, and flames; `map_icons.rs`: the system map's icons; `coats.rs`: glass and damage, from the front and the side; `crops.rs`: what grows in trays; `ghosts.rs`: blueprints; `paint.rs`: floor paint); `snapshot/cache.rs`: the snapshot kept between ticks (who changes the world between ticks must `forget` it; the window does after any press); `snapshot/ground.rs`: what comes from the tiles alone, kept until one changes, and the light on them (anything new there that no tile change marks must be compared, as damage is); `snapshot/cells.rs`: lists shared until changed, so the renderer sees at once what is as it was (`graphics/gpu/batch/kept.rs`: light and tile quads used again; `graphics/gpu/batch/steady.rs`: a frame's quads written over the last's, so those at the front that stay are not sent again; `graphics/gpu/core.rs`: a whole frame); `snapshot/coats.rs`: what is laid over each tile's picture (a material's colour, glass, damage, crops); `snapshot/paint.rs`: the floor paint that shows (drawn by `graphics/gpu/batch/paint.rs`, under what stands on it: its picture cut off the plate by `graphics/tilemap_renderer/cut.rs`); `snapshot/layers/`: a character's sprite layers (body and gear, `layers.ron` order); `shots/`: shots on screen (bolts, muzzle flashes and their light, sparks, bullet holes, blood); `flames.rs`: things on fire (flames, smoke, orange light) and what is charred; `sprays.rs`: the cloud from a fire extinguisher; `drilling.rs`: mining modules at work (beam, chips, the rock outlined); `exhaust.rs`: engines burning behind a ship that moves; `turret_heads.rs`: laser turrets' heads, turned to where they aim (its pictures: `art/draw/hull.py`); `snapshot/laid.rs`: what is laid under each tile and where it shows; `snapshot/ghosts.rs`: blueprints and sites as see-through pictures of the real thing, turned as planned (drawn by `graphics/gpu/batch/ghosts.rs`, tinted as they load by `graphics/blueprint_tint.rs`); `snapshot/stockpiles.rs`: stockpile tiles' faint tints; `build_preview.rs`: what the build mode would plan before the button is let go, red where it can't go, and floor paint as it will look; `selection.rs`: the selected people's brackets and the box dragged to select; `order_lines.rs`: lines along their orders; `snapshot/air.rs`: how the air looks (flow and thinness, from pressures); `snapshot/power.rs`: the power readout (unpowered machines, dark lights)
│   │                    #   `ui/inventory/`: the paperdoll screen: view, layout (`layout.rs`, `paperdoll.rs`, `panes.rs`), clicks (`actions.rs`), item menu, cursor, drawing (`elements.rs`, `mass_bar.rs`), terminal text, refusal words, the window's tab (`tab.rs`), medicine rows and labels (`medicine.rs`), ammunition rows and labels (`ammo.rs`)
│   ├── launcher/        # CLI, options, save system (`SAVE_VERSION`), named saves (`named_saves.rs`)
│   └── assets/          # Embedded and on-disk assets
├── assets/defs/         # Human-editable definitions (items, structures, tiles, materials, paint, repair, decorations, the build window's categories (`build_menu.ron`), what every item is (`item_text.ron`), fixtures, routines, characters, slots, layers, encumbrance, outfits, medical, reagents, subfloor, surgery, sizes, handling, hitbox, fire, threats, trade, flight, spacewalk, stockpiles, skills, mood, refining, fabricator, crafting, sectors, sensors, pipes, signals, crops; `sprite` keys name the art)
├── art/                 # Draws every picture in `assets/sprites/`: `python art/build.py`; change `draw/`, never the PNGs (style: docs/design/art.md)
├── tests/integration/   # All integration tests, one binary (`main.rs` lists the modules)
├── examples/            # Benchmarks and render tools
└── docs/                # Design docs; `docs/archive/` holds old reports
```

## Agent skills

- **Issue tracker:** GitHub, `BenAgentCodingAccount/starstrata`. See `docs/agents/issue-tracker.md`.
- **Triage labels:** five triage roles mapped to GitHub labels. See `docs/agents/triage-labels.md`.
- **Domain docs:** single-context layout, a root `GLOSSARY.md` plus `docs/adr/`. See `docs/agents/domain.md`. Neither exists yet; `/domain-modeling` creates them when terms or decisions get resolved.
