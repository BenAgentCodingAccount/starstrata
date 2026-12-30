# Starstrata Demo Guide

This guide walks you through running the playable 2D demo, explains the controls, describes what you're looking at, and lists the project's quality checks.

---

## 1. Run it

### Terminal mode
```bash
cargo run
# or explicitly:
cargo run -- --renderer terminal
```

### Graphics mode (requires `graphics` feature)
```bash
cargo run --features graphics -- --renderer graphics
```

The window is drawn by the GPU (wgpu: Direct3D 12, Vulkan or Metal). The
first line of output names the GPU in use. When no GPU renderer can start,
the game says so and draws on the CPU instead; `--software-render` asks for
the CPU renderer directly. Both draw the same picture.

### CLI flags

| Flag | Description |
|------|-------------|
| `--renderer terminal` | Run in terminal mode (ASCII/colored output) |
| `--renderer graphics` | Run in graphics mode (requires `--features graphics`) |
| `--renderer auto` | Try graphics, fall back to terminal (default) |
| `--software-render` | Draw the graphics window on the CPU instead of the GPU (also `software_render = true` in the options file) |
| `--debug` | Enable verbose debug output (prints tick/position to stderr) |
| `--save <slot>` | Save the game to autosave slot `SLOT` (u32) and exit |
| `--load <path>` | Load a game from `PATH` and resume |
| `--options <path>` | Override the default options file (`starstrata.toml`) |
| `--benchmark` | Placeholder for performance-test mode (no-op) |
| `--help` | Show built-in help (also `cargo run -- --help`) |

**Notes:**
- `--save` takes priority over `--load`, which takes priority over `--new-game` (default).
- The options file is stored at `~/.config/starstrata/starstrata.toml` (Linux/macOS) or `%APPDATA%\starstrata\starstrata.toml` (Windows).
- `cargo run -- --help` prints the full flag list with descriptions.

---

## 2. Controls

The table below lists every mapped action and its key bindings in each mode.  
*Source: `map_key` in `src/render/input.rs` (terminal) and `map_winit_key` in `src/main.rs` (graphics).*

| Action | Terminal | Graphics |
|--------|----------|----------|
| Move up (and face up) | `W` | `W` |
| Move down (and face down) | `S` | `S` |
| Move left (and face left) | `A` | `A` |
| Move right (and face right) | `D` | `D` |
| Turn to face up / down / left / right, without moving | Arrow keys | Arrow keys |
| Pan camera up | — | `Shift + W` / `Shift + Up Arrow` |
| Pan camera down | — | `Shift + S` / `Shift + Down Arrow` |
| Pan camera left | — | `Shift + A` / `Shift + Left Arrow` |
| Pan camera right | — | `Shift + D` / `Shift + Right Arrow` |
| Zoom in | `=` / `+` | `=`, mouse wheel |
| Zoom out | `-` | `-`, mouse wheel |
| Full screen, or a window | — | `F11` |
| Wait / skip turn | `Space` / `.` | — |
| Pause / go on | — | `Space` |
| Speed 1x / 2x / 3x (also unpauses) | — | `1` / `2` / `3` with no menu open, or the buttons in the top-right corner |
| Close the open screen, else the escape menu (pauses: Resume, Save, Load, Help, Settings, Exit) | — | `Esc` |
| Quit | `Esc` / `Ctrl+C` | Escape menu → Exit, `Alt+F4`, or the window's close button |
| Debug menu: every debug view and action below in one list to click, with what each does and whether it is on | — | `F1` |
| Subfloor view: show the cables under every floor (F2) | — | `F2` |
| Toggle debug overlay (F3) | — | `F3` |
| Toggle path debug view (F4) | — | `F4` |
| Cycle atmosphere overlay (F5) | — | `F5` |
| Suit helmet's visor: shut or open | `P` | `P`, or its switch on the suit's panel |
| Activity log | — | `L` |
| Debug: lighting (F6), board the next grid (F7), hurt (F8) or heal (F9) yourself, bring in raiders (F10), start a fire (Insert), send a raider ship (F12) | — | `F6` to `F10`, `Ins`, `F12`; raiders and fires work in the free camera too |
| Interact | `E` | `E` |
| Climb up / down a ladder | `Page Up` / `Page Down` | `Page Up` / `Page Down` |
| Free camera: look at the grid before / after (those of the sector in view, then your own in other sectors) | `[` / `]` | `[` / `]`, or the places at the top of the window |
| Free camera: the bar along the bottom | — | Build (B) opens the build window (categories down the left: Structure, Power & Light, Air & Water, Production, Living, Medical, Ship & Defence, Signals, Signs & Screens, Decorations, Floor Paint, Orders & Zones; each thing is a card with its picture and cost, with a button for each colour of cable, pipe and wire and each kind of window, amber where you have too little; point at one, or go to it with the arrows, and the right side says what it does, what it needs and how much of that you have, where it goes and its power; click it or press Enter to take it in hand; the search box finds things by name and by what they are for, such as "oxygen"; what is in hand shows bluish and see-through under the mouse, red where it can't go, amber where its front would be blocked, and **R** turns anything with a front a quarter round, the arrow head marking the side it faces; a wall or window has a row of shapes, slanted, sloped, rounded, hollow or notched, which **F** goes through and **R** turns, and a plain wall dragged at a slant lays the right pieces by itself; Signs & Screens has holo screens, status strips, department signs and pipes for walls, and Decorations has plants, benches, crates, barrels and mess; Floor Paint has a row of colours to click and what to paint in it: the whole tile, a pattern such as a border, runner line or hazard stripes, or Remove paint, dragged out, and emblems two to four tiles wide and words you type, placed with a click; **R** turns it, and it is free and done at once; Orders & Zones has a stockpile of each kind (All, Materials, Fuel, Medical, Weapons, Food) to drag out on floor and storage tiles, and Remove stockpile: idle crew carry loose things there, into storage first); Deconstruct and Cancel take the drag tools in hand (click again to put away; Cancel takes out blueprints and sites, giving back what sites cost); a card per crew member selects them and takes the camera to them, on any deck or ship, where it follows them until you move it (Shift only adds to the selection), two quick clicks possess: the picture of their job, a thick health bar (green, then yellow, then red), a thin violet mood bar (click it for what is on their mind), and a word only in trouble (Bleeding, Down, Breakdown); the buttons are in groups (Build, Crew, Station, Space); at the top of the window, the places |
| Alerts, possessed or not | — | cards at the right, one a kind with how many, the worst on top (red: kills now, amber: will). Point at one for each of them, since when and what to do; click it to look there, again for the next (possessed: opens the window). Its × or a right click puts it away until another joins it or some time passes (45 seconds for fire, hostiles and vacuum, up to 5 minutes for the rest). The Alerts button lists all there is, and the history. Hostiles, fire, vacuum and a reactor fault drop the game to 1x; a button in that window turns that off |
| At a helm: thrust / strafe / turn | — | `W`/`S`, `A`/`D`, Left/Right Arrow (held) |
| System map of a helm: fly to a site | — | Double click it, or choose it and press `Enter` |
| At a helm: dock or undock / mining mode / auto-mine, in mining mode / system map, to set a destination / stand up | — | `F` / `X` / `Z` / `M` / `E`, or click the display's buttons |
| System map and sensors | — | `M`, or **Map** on the free camera's bar |
| Free camera: mass deconstruct / cancel plans, by dragging a box (again puts it away) | — | `V` / `C` |
| Free camera: build another of what is under the mouse, facing the same way | — | `Q` |
| Free camera: raise the alarm, or call it off | — | `U`, or **Alarm** on the bar |
| Free camera: trade with the trader docked | — | `J`, or **Trade** on the bar (there while one is docked) |
| Free camera: attack an enemy | — | Right click them, with someone armed selected |
| Free camera: select all of the crew / look at who is selected / look at the next alert | — | `O` / `H` / `N` |
| Pick up | `G` | `G` |
| Drop all that is in the active hand | — | `Q` (in the free camera: build another) |
| Put what is in hand on a table, at the spot clicked | — | Left click the table |
| Drop slot 0–9 (terminal: whole stack) | `1`–`0` | `4`–`0` (open the inventory) |
| A machine's console (reactor, battery bank, refinery, scrubber, oxygen generator, hydroponics tray, air vent, air supply, sleeper, body scanner, fabricator, stove, morgue tray, incinerator, ejection chute): how it stands, and buttons to switch it or inject whoever lies in it | — | Left click on it, possessed or not, or `E` facing it with nothing to put in or work at; its buttons are clicked or pressed with their numbers |
| A wall screen, large: change what it shows, zoom a graph with the wheel and drag it | — | Left click it, possessed or not, or `E` facing it; possessed, go up to it to change it |
| Look at a tile (outline and tooltip, bottom right) | — | Hover the mouse |
| Use, pick up or look at a tile | — | Left click |
| Sleep, or have a bunk for your own | — | Right click the bunk, standing on it to sleep or beside it to have it |
| Play at the card table or arcade cabinet you stand beside, or sit down at a table | — | `E` facing a game, or right click it |
| Free camera: what is this? | — | Left click an item for the window about it; a table, locker, box or storage unit for all that lies there and is inside |
| Free camera: pick several things for one order | — | `Shift` + left click each; `Esc` lets go of them |
| Fetch, use, carry somewhere or leave alone | — | The buttons in the window about an item |
| The same, possessed | — | Right click the tile, **What is here** |
| Tile menu (use, pick up, build, deconstruct, inspect, detailed look) | — | Right click |

**Notes:**
- Terminal mode accepts both `=` and `+` for zoom in; graphics mode only `=`.
- WASD moves the player and turns them to face the way they walk. A tap is one tile; a key held for a fifth of a second walks on until you let go, and no step comes after that. The arrow keys only turn the player in place (one turn per press; holding an arrow doesn't repeat). Facing decides which tile `E` interacts with and `B` builds on.
- A turn doesn't use up the player's step: a turn and a move or action in the same tick both happen.
- While a menu, list or prompt is open, the arrow keys (and WASD) move the selection instead.
- Shift + WASD or Shift + arrow keys pan the camera independently of the player (graphics only).
- Unknown keys in terminal mode map to `Skip` (wait a tick).
- Key releases and repeats are ignored in terminal mode; graphics mode tracks held keys for continuous movement.
- The debug overlay (F3) shows one `Power: <supply>/<demand> (<powered> of <machines> machines powered)` line per power network that has machines, or `Power: no machines` when there are none, plus an `Air: here <pressure> kPa <temperature> °C | ahead <pressure> kPa <temperature> °C` line giving the pressure and temperature of the player's tile and the faced tile (`vacuum` for Space or an empty air-holding tile, `sealed` for a wall, closed door or sealed airlock).
- Sprite art is specified in [`docs/sprites.md`](sprites.md): every sprite file, its size, anchor, and how it is used.
- **Mouse (graphics only):** hovering outlines the tile under the cursor and describes it in the bottom-right corner: its name and state ("Door (open)"), whether it has power, a construction site, objects, crew (by role) and items. A tile with no light shows "Too dark to see". With F3 on, the tooltip adds the air, temperature, light level, power network, draw, coordinates and grid. Only the grid the player is on can be hovered or clicked.
- **Left click with a gun in the active hand** fires at the exact point clicked, however far; someone on the next tile is shot point blank. Your own tile does nothing. Right click keeps its menu. The cursor becomes a crosshair; its ring shows how far off the shot may go there, grey while the gun is not ready and red when it is empty.
- **Left click** otherwise does the thing's default use from `assets/defs/`: opens or closes a door, seals an airlock, switches a machine (one with a console opens it), takes a helm, picks up an item's whole stack. Crew open an inspect window (they are not disturbed); anything with no use (a wall, the floor, storage for now) opens the detailed look window. Using and picking up reach only the player's own tile and the three in front (straight ahead and both front diagonals). A near tile the player doesn't face turns them and is acted on in the same click; a far tile turns them towards it and says "Too far". `E` still acts straight ahead only.
- **Putting things down:** with something in the active hand, a left click on a table in reach puts it where you clicked. A click on something lying there picks that up instead, and a gun in hand still shoots. "Put down ... here" in the right-click menu does it on the floor too, and with a gun. Things put down any other way take a free spot on their tile, so they lie side by side.
- **Right click** opens a menu at the cursor for that tile: the use ("Open", "Seal", "Switch off", "Take the helm"), "Pick up" for each stack, "Inspect" for each crew member, "Deconstruct" or "Cancel ..." for a site, "Build..." (the build menu for that tile) and "Detailed look". Choosing a row turns the player if needed and acts at once; building and deconstructing need the tile straight ahead, as with `B`. Click a row, press its number, or use the arrows and `Enter`; `Esc` or a click outside closes it.
- **Orders (free camera, people selected):** a right click on open floor sends everyone selected there at once, after what they do with `Shift`. A right click on a machine, a thing or a person, or anywhere with `Alt`, opens the orders for that tile, on docked ships too: "Move here" (everyone selected, each to the nearest tile in that room that nobody else stands on or is going to), "Build...", "Repair", "Deconstruct", "Pick up", "Take from ..." a storage unit or box, "Put down..." what the closest of them has, "Finish:" or "Cancel:" a site (whoever cancels it walks over and gets its materials back), and "Cancel orders" while any of them has orders (they stop where they are). All but moving and cancelling orders go to the closest of them who can do it; a grey row is one nobody can do now, and says what it takes. Choosing a row replaces that person's orders; with `Shift` held it is added after them, grey rows too when someone has orders (to fetch the materials first, say). With nobody selected a right click opens the detailed look window. The free camera sees what lies on dark tiles; someone possessed doesn't. Everyone walks at crew pace, on orders or possessed, the starting character too. Possessing someone keeps their orders for later: they carry on with them once let go.
- **The top of the window (graphics only):** the speed buttons on the right show how fast the game runs and take clicks ("Pause" reads "PAUSED" while it is). The middle says how you are playing: "Command view" with nobody possessed, else "Controlling Engineer · Tab to exit".
- **Progress bars (graphics only):** every building site work has begun on has one bar with its percentage, however many people work on it: green to build or repair, orange to take down. Someone treating a wound or giving medicine has a blue one above them.
- **Activity log (graphics only):** the bar at the bottom right shows the last thing that happened; `L` or a click opens it. Tabs show everything, Construction, Combat (each shot: who, whom, the body part, the damage, what armour stopped, what a miss hit; then bleeding, collapse and death with its cause) Other (hauling, fuel, care, docking, fires, reactor faults) or Skill Ups (each level one of your people gains). The search box keeps the entries with every word typed (Esc ends typing), the mouse wheel scrolls, and a click on an entry points the free camera at where it happened. What others do shows only if one of your people or turrets saw it. The newest 2,000 entries are kept, in saves too.
- **Resources (graphics only):** the free camera has a list down the left edge of what is in your stockpiles. Materials and fuel have a line for each kind (Steel Sheet, Fuel Rod); everything else is one line a category (Food, Medical items, Weapons, Tools, Clothing and gear, Other items), and pointing at a line lists all that is in it. Each line says how many there are, and how many are free where some are claimed for a blueprint or a reactor, or being fetched for one (`20 (14 free)`). Click a line to look at the nearest stack, or a category to switch it between one line and a line each; the header's arrow folds the list away. The header's Options, the bar's Resources button or `R` (free camera) opens its menu: count only stockpiles or everything owned (all on your grids, and what your people carry), show the list while possessing someone, show or hide each category, make it one line or a line each, and click its name to list its items, each auto (as its category is), pinned (always its own line) or hidden. The choices are kept in `starstrata.toml`, not in saves. While the `F3` text is on, the list makes way for it.
- **Machines (`,`, graphics only):** lists every fabricator, stove, refinery, ice melter and hydroponics tray on the station and your ships: what each is making and how far it is, or what it waits for (yellow: someone has to bring or do something; red: it can't go on). Click one to open its window from wherever you are; in the free camera the view goes there too. Also a button on the free camera's bar.
- **Skills (`K`, graphics only):** opens a panel at the right showing someone's five skills (Engineering, Construction, Medicine, Combat, Farming): the level out of 10, a bar of ten segments, and what it does for them now (speed and failure chance, surgery odds, aim). Doing a kind of work teaches its skill: the next segment fills as experience comes in, with how much of the level is done under it, and a green ▲ shows by a skill they are learning at now. The first levels take a couple of minutes of work each, level 10 most of a long session. Every shot teaches a little Combat and a hit on an enemy more; nobody forgets a skill. It shows the possessed person, or in the free camera whoever is selected; with several selected, their names under the page buttons pick whose. Its five pages (Skills, Mood, Health, Surgery, Schedule) share one box of one size, so nothing moves when you switch. Health shows each part of the body in words ("badly bruised, bleeding") and how you feel; a health analyzer you carry adds the numbers and what is inside, which the command view always shows. Possessed, a click on a part there aims treatment at it. Surgery has organs, limbs and operations. Possessed, Health, Skills, Mood, Build and Map have buttons beside the inventory's; in the free camera the bar has Crew and Schedule. Skills come from `assets/defs/skills.ron`: each person starts at their role's levels; work needing a skill goes at its pace (the possessed two to three times as fast), jobs below a work's least level go to someone else, and finishing a build or repair can fail, losing half the work.
- **Orders at a glance (free camera):** faint lines run from each selected person through the tiles they are ordered to, in turn, with a dot on each. The lines are straight; people walk round walls.
- Every open menu takes clicks: a click on a row chooses it (as `Enter`), as does its number in the tile menu and the menu of orders, a click outside closes the menu (as `Esc`). The detailed look window closes on `Esc`, `Enter` or any click.
- **Pick up (`G`):** When there is more than one item on the player's tile, or a single stack larger than 1, `G` opens a pick-up list showing each stack (`"{name} x{count}"`) sorted by id. Choose a stack with Up/Down or a number key, then `Enter`: a single item is taken at once, and a larger stack opens a prompt asking how many to take (up to what fits; the default is the most that fits). `G` or `Esc` closes the list. With a single stack of 1 and room in the inventory, `G` picks it up immediately. If nothing fits, it shows "Inventory full".

---

## 3. What you're looking at

### The station layout
The demo spawns a **space station** in the middle of a 180×180 map (x 62..142, y 78..102): one corridor, with five rooms north of it and four south, that goes on east as a docking bridge. Each room's floor has a border in its department's colour, and the corridor has the same colour in front of its door (`src/game/demo_scene/paint.rs`; how paint works: `docs/design/floor-paint.md`). The floor plan itself is text, in `src/game/demo_scene/station.rs`.

| Room | Location | What is in it |
|------|----------|-------------|
| **Corridor** | x 69..115, y 89..91 | Joins every room; you start in the middle, at (90, 90) |
| **Hydroponics** (green) | x 63..71, y 79..87 | Three rows of trays, eight crops at different stages (`docs/design/farming.md`); click a tray to choose what it grows; open doorway at (70, 88) |
| **Galley** (yellow) | x 73..81, y 79..87 | Tables, the stove at (80, 80), food in the units along the north wall; open doorway at (77, 88) |
| **Crew quarters** (purple) | x 83..95, y 79..87 | Five bunks with lockers, the stairs up at (84, 85); open doorway at (89, 88) |
| **Medbay** (teal) | x 97..107, y 79..87 | Beds, sleeper, body scanner, medicine; door at (102, 88) |
| **Armoury** (red) | x 109..115, y 79..87 | One of each gun on the tables, ammunition and spares behind them, a recharger at (110, 85); door at (112, 88) |
| **Command** (blue) | x 63..71, y 93..101 | Two sensor consoles, a machine, the captain's antique laser; door at (70, 92) |
| **Engineering** (orange) | x 73..87, y 93..101 | The reactor at (80, 98), three machines, the fabricator, four battery banks, tools on the floor, the ladder down at (74, 100); door at (80, 92) |
| **Refinery** (orange) | x 89..99, y 93..101 | The refinery at (94, 97) with six air intakes round it; door at (94, 92) |
| **Storage** (olive) | x 101..115, y 93..101 | Fuel, food, building materials, EVA gear and medicine in the units, materials on the floor, a recharger at (114, 100); open doorway at (105, 92) |
| **Docking bridge** | x 117..141, y 89..91 | Through the door at (116, 90): three docks, each with room for a ship as big as the shuttle, at its end (142, 90), where the shuttle starts, on its north side (130, 88) and on its south side (135, 92) (`src/game/demo_scene/pier.rs`) |
| **Bridge suit room** | x 120..122, y 93..97 | A second automatic airlock, through the door at (121, 92): two sets of EVA gear in its lockers, and an **Airlock** at (119, 94) out to space. No ship fits outside it, so it is free whatever is docked |
| **Spacewalk airlock** | x 63..67, y 89..91 | A chamber at the corridor's west end: a door at (68, 90) and an **Airlock** at (62, 90) out to space |

### The dead, and throwing things out

A **morgue tray** (build window, Medical) has three drawers, a body in each. Pull a body to its front, open its window with `E` or a click and slide a drawer out; what lies in front goes in when you slide it in again, and what is in a drawer is laid out there when you slide it out. The window says who is in each, for how long, and what they still have on.

An **incinerator** burns what is put into it and all they have on, in half a minute, and its fumes come out in front of it. An **ejection chute** goes into the outer wall of a hull with its front to the room: what is put into it is shot into space a second later with a puff of the room's air, sinks away below everything as it flies, and is gone for good about a minute on. You can climb in yourself (wear a suit: you drift like anyone outside, and can come back), or shoot out an enemy who is down and whom you pull. Both need power. Beside open space you can throw things out by hand too: right-click a body or an item in reach, *Throw ... into space*.

**What crew do with the dead.** Once no enemy is about they take your own dead to a free drawer by themselves, after fires, the hurt and meals and before all other work. On the way the body is prepared for some 20 seconds, on a morgue slab if there is one near the drawer, else an operating table, another table or the floor: weapons, tools, bags and armour come off, clothes stay on. With every drawer taken they lay it beside them, and **NO ROOM IN MORGUE** shows. Everyone else's dead lie where they are until you say so. With people selected, right-click a body, **The body of ...**: take it to the morgue, move it, strip it, throw it into space or burn it, stripped first or as it is (then their things are lost, it says so in red). What nobody can do now is done once somebody can. The incinerator's window has **BURN ALL RAIDERS** and **STRIP & BURN RAIDERS** for all dead enemies at once. With no ejection chute, somebody puts on a suit and throws the body out by hand.

Crew go through the pockets of the dead for what they need and can find nowhere else, others' first; the clothes your own are left in stay on them.

The stairs climb north to the **upper deck** (level +1), the lounge: its card table at (77, 84) and arcade cabinets at (81, 80) and (84, 80) are where the crew spend their free hours; walk back south onto the stairwell to drop down onto them. The ladder goes down to the **reactor hall** (level −1), with `Page Down` / `Page Up` or the right-click menu on your own tile. A second ladder, in the medbay at (98, 84), goes down to the **morgue**: dim, with five trays, two slabs, an ejection chute through the west hull, and the incinerator behind a door.

### Stockpiles at the start

The station and the shuttle start with stockpiles for what they hold (`src/game/demo_scene/stockpiles.rs`): the steel, cable and machine parts on the storage room's floor are on a Materials one, engineering's tools, the galley's food, the medbay's first aid and the armoury's guns each on one that takes them, and every storage unit has the kind that suits its contents (reactor fuel, food, materials, medicine, weapons, and All for the EVA gear). Change them in build mode's Orders & Zones.

Crew put what they are holding to use. Steel from a wall they took down goes to a blueprint that needs it, else to other work first and then to a stockpile that takes it; with none, they put it down. Tools, weapons and what is in their bags stay with them.

### Going outside

Someone you possess can walk along the outside of a hull, build there, and push off into open space.

1. In Storage, or at the lockers of the docking bridge's suit room, put on an EVA suit and helmet, a gas mask and an oxygen tank, and turn internals on.
2. Go through the door at the corridor's west end and close it behind you: opening the airlock empties the chamber.
3. Walk into the sealed airlock at (62, 90) and on out of it. It stays sealed. Then walk along the hull.
4. Come back the same way.

The bridge's suit room works the same: its door is at (121, 92) and its airlock at (119, 94). A ship can dock at the west airlock and be in the way there; none fits outside this one.

Nothing stops you going out without a suit, but space hurts at once. Crew nobody controls only go out in one.

**Pushing off.** Hold a direction towards open space for half a second. You let go of the hull and drift that way, 1.5 tiles a second and as fast as the hull moved under you, until another hull is within reach, or the same one after you were clear of it. You take hold of it by yourself.

**The suit's panel.** With a suit helmet on, the top left of the screen shows whether you are sealed in and how full your tank is. Outside it adds how fast you go, where you head (white) and where you drift (orange), the way to the nearest wall, how long your air lasts as you use it now, and the suit's switches. The jetpack and the combat armor display are places for later. A sealed suit opens its tank by itself when you push off.

**The visor.** `P`, or the switch on the suit's panel, opens and shuts it. Open, you breathe the air of the room, your tank stays shut and full, and the suit keeps nothing out: no thrusters, and the panel warns you when there is no pressure. It shuts by itself as you step outside, but opened out there it stays open. Crew nobody controls keep theirs shut.

**Suit thrusters.** In a sealed suit with gas in the tank, `Y` switches them on while you drift. The suit's panel has a switch for them too. Then the view turns with you, head up: W and S push you up and down the screen, A and D sideways, and the left and right arrows turn you. Switched off, the view stays as it is. Going backwards, you turn round to face your way. A second of it takes a minute of the air you breathe, so use them for emergencies: a full tank is 20 seconds. Without them you can't steer at all. They are off again after every push.

Laser turrets shoot enemies who drift past, and hold their fire when one of your own drifts in the way. Bullets hit people adrift too.

Raiders can come this way too. About one raid in three stops twelve tiles off, and the raiders drift over in suits. They go in through a free airlock, or hold on outside and cut the wall. Their craft docks only to fetch them. `F12` sends either kind.

Nobody can come for you yet: someone who drifts off with no gas is lost, and stops at the edge of the sector, 500 tiles out.

The shuttle has a chamber behind its port too: undock it first, since docked, its port leads into the station. Outside, you move with the ship.

### Work outside

Crew do it unasked. Plan something on the outside of a hull, or in a room without air, and someone free fetches an EVA suit, a helmet and an oxygen tank, goes out and builds it, bringing the materials with them.

- They go through a sealed airlock by standing in it for 2 seconds. It stays sealed, so no air gets out and you need to set nothing up.
- At most two are out at a time. They come in when there is nothing left to do or 15% of their oxygen is left, take the suit off and put it away. A used tank goes into an oxygen generator with room, to be filled again.
- Nobody goes without a suit, a helmet and a tank at least half full to be had. The station starts with four sets, two in Storage and two in the docking bridge's suit room; the fabricator makes more.
- They build walls from the side open to space, so they don't wall themselves in. A wall that would close someone's only way back is built from inside, once everyone is in.
- They build outwards from what is there: what has nothing beside it yet waits.
- Before coming in they pick up what lies loose along the hull.

An order works too: someone in a suit with oxygen goes where you send them, out through an airlock and back. The numbers are in `assets/defs/spacewalk.ron`.

### Mining in the asteroid belt

The rock with ore in it is at another **site** of the system map, the asteroid belt: five asteroids round the place ships arrive (`src/game/sector/belt.rs`). Each is mainly of one ore and coloured like it, with **veins** of all the others in it, each in its own colour and grain: iron, carbon and ice most of all, then copper, aluminium and quartz, then titanium and uranium, then tungsten, rare alloy and flux. A vein is poor, normal or rich, which is how much a tile of it gives (4, 7 or 12); a rich one is darker and glints. Plain rock gives 2, mostly iron. An asteroid holds 1,000 to 1,500 pieces, at least a little of everything, and enough uranium to run the station for about two hours. The shuttle starts with two **mining modules** on its nose, with power, so you can fly straight there. To add more (8 steel sheets, 4 cable coils and 1 machine parts each), do steps 1 and 3 below; to use the two it has, start at step 2 and skip step 3.

1. Someone picks up the materials, puts on EVA gear and boards the shuttle.
2. Undock, and take the shuttle clear of the station.
3. Go out through the port and along the hull. A module goes on a Space tile against a hull wall with open floor behind it: face the tile and build it there. A blueprint planned for it in build mode sits against the wall by the mouse, on the shuttle too while it is docked; **R** turns it, and it shows red where its back is not against a wall. The same person builds it by choosing the module while facing it. Crew aboard do it by themselves if the suits, tanks and materials are within their reach.
4. Fly off, whichever way you like. With nothing within 20 tiles of the ship (the station, the outpost, the derelict), open the system map (`M`, or **Nav map** on the helm's display), pick the Asteroid Belt and **Engage drive** (Enter); until it can, the map says why not, and on the helm's ring whatever is too near wears a red turning lock (distances are from hull to nearest tile). The fuel comes from the ship's reactor (1200 is two minutes' burn), more the farther the site (four times as far is twice as much), and the farther it is the longer it takes: about half a minute to a site nearby, one or two to another moon, five to the next planet and a quarter of an hour across the system. The ship goes on as ever meanwhile, with nothing round it: work, eat, sleep and fight fires. Nobody can get off, and nothing attacks it. Everyone has to be inside when it sets off.
5. Go into **mining mode** at the helm (`X`, or its button): it stays on until switched off, whoever is at the helm. Point at rock to see what it is, how rich, what it holds and its grade, and click it to mark it to be mined (again to clear it); marked rock has a glowing outline. Or turn **auto-mine** on (`Z`): marked rock first, then any vein in reach, then plain rock. The ship remembers it. Fly up to an asteroid with a module facing it, within 10 tiles: a beam shows the tile it is on, the display's **Mining** pane says what each drill works on, how far along it is and what came in this trip, and a small note rises from the drill as ore comes in. With power, it takes a rock tile every 8 seconds, 4 while someone is at the helm: about 8 minutes for a whole asteroid with two drills. The ore goes into the **ore bin** behind the hull (480 to 600 pieces; the shuttle has one behind each drill, and more can be built for 4 steel sheets), and on the floor there when it is full or there is none. Keep closing in as the rock goes.
6. Get 20 tiles clear of every asteroid (south-west is open), engage the drive for **Home**, and dock. You arrive north-east of the station. Idle crew empty the bins and carry the ore into the storage room, which keeps materials from the start (a message says so as they lift it: "... is unloading 6 Titanium Ore from Shuttle"), and the resource readout counts it.

Ore comes in **grades** from 1 (poor) to 10 (superb); 5 is normal, and only other grades have their number in the name ("Copper Ore 7"). Each asteroid has a grade for each of its ores: point at the rock to see them. Rich veins are a little better, and so are fields far from home (`veins` in `assets/defs/sectors.ron`). A better grade makes better components, guns and armour, and sells for more. Only the same grade goes on one stack; point at a material in the resource readout to see how much of each grade you have.

Look at the module to see how far it is, or what it is waiting for. Its numbers are in `assets/defs/tiles.ron` (`mining`, and the rocks' `ores`); the asteroids and their veins, the map and the fuel are in `assets/defs/sectors.ron`. With the shuttle away, its tab at the top of the window reads "Shuttle (Asteroid Belt)".

### Other sites

Every new game has a solar system of its own: a sun, six to eight planets, their moons and two asteroid belts (`src/game/sector/bodies.rs`), and 60 to 100 sites round them (`generate.rs`). The station always goes round the same moon, with the Asteroid Belt by it, known from the start; everything else is somewhere else each time. The sites are thickest round the station: two or three more asteroid fields (in some games one of them is known from the start), a few derelicts, a distress beacon and a hostile outpost or two. The rest are by the other moons and planets and along the belts, for longer trips; ore is better there. Planets and moons stay where they are, and nobody lands on them, but a ship can go into orbit round one. A ship can fly to every site known at least by its kind.

New sites turn up near home as you explore the old ones (`src/game/sector/turn_up.rs`): a distress call is heard at once, the rest is for your sensors to find. That goes for hostile outposts too, so the quiet after clearing them all lasts an hour or so, not for ever. How often, and how many may be unexplored at once, is in `assets/defs/sectors.ron` (`turns_up`, `open`).

A site is made when a ship first arrives (`src/game/sector/places/`), from its own seed, and stays as you leave it. A derelict is one of three wrecks with salvage in its storage: fuel, parts, materials, weapons, medicine. About half have an armed raider aboard. Its port is on its east side, so the shuttle docks unturned.

At a **distress beacon** one or two people wait in a lifeboat, hungry and hurt. Come within sight of them and they join your crew, with a trade and skills of their own (`src/game/survivors/`); send them aboard your ship, bring them home and feed them. It is never a trap.

A **hostile outpost** is held by three to six raiders, and what they took from others is in its stores: guns, ammunition, armour, refined materials, fuel. They wear fatigues, combat boots, a spiked harness and a red bandana, which protect from nothing. Go armed, and with several people. With nobody left standing there it is cleared, and sends no more raids. Clear all of them near home, and only the far ones are left to send any, a month or so apart (`docs/design/raids.md`).

### The system map

**M**, or **Map** on the free camera's bar, opens it; so do a sensor console (use it, click it, or right-click it with someone selected) and **Nav map** at a helm, the only one that sets where the ship goes. The game goes on behind it.

- It opens at the moon the ship is by. The **wheel** zooms where the mouse is, from a few sites out to the whole system, and a **drag** moves it. The buttons over it at the left are the way back out: the system, the planet, the moon. At the right are zoom buttons and **Ship**, back to where it is. A double click on a planet or moon goes to it.
- Farther out, the sites round a moon or planet are a number by it, and so are a planet's moons once they are too close to tell apart. A small ship stands by the place each of your ships is at, and the station's sign by home.
- Click a planet or moon to see what is known round it. At a helm, a ship can go into orbit there.
- A site nobody knows of is not on it. An unknown contact is a "?", with a bar under it for how far its kind is worked out, bright while someone does; one known by its kind has that kind's picture small in a disc, and "asteroid field?" by it; an identified one has its full picture and its name.
- Click a site, or go round what is shown with the arrow keys, to see what is known of it: how large it is, how rich its ore is and who may be there (once you have been there), how far it is from your ship and what fuel and time the trip takes.
- A ship under way is on the line between the two places. Open the map at its helm to **Turn round** (Enter), as often as you like: it has as far to go back as it has come, and the fuel is not given back.
- **Engage drive** sends the ship at whose helm the map was opened. Opened anywhere else, the map flies nothing: each ship gets its destination at its own helm.
- Under it are how many telescopes, radars and consoles there are and have power, and **Aim a ping**. It can be clicked while an active radar has the power and has cooled down; beside it is what it costs, and why not when it can't.
- **Aiming:** the ping's cone turns with the mouse. The **wheel** makes it narrower, which goes farther and tells more, or wider; the line below says how far it reaches, what it would tell, and whether an enemy you know of would hear it. A **click** on the map sends it, **Esc** or the button stops. With keys: left and right turn it, up and down narrow and widen it, Enter sends it.

### Hull sensors

The other sites are found by sensors on the outside of a hull. The station and the shuttle each start with one of every kind: the station's on command's south wall at (64, 103), (67, 103) and (70, 103), the shuttle's across its stern. Command has two **sensor consoles** and the shuttle has one beside its helm. More can be built (build window, Ship & Defence), as a mining module is: on a Space tile against a hull wall with floor behind it and a cable in or beside that wall. They work on a ship too, from wherever it is.

| Sensor | What it does | Costs |
|---|---|---|
| **Telescope** | sees heat: asteroid fields, reactors | 4 steel sheets, 2 cable coils, 1 machine parts |
| **Passive radar** | hears radio: beacons, outposts | 4 steel sheets, 6 cable coils, 1 machine parts |
| **Active radar** | pings, when told to: anything, also what is cold and silent | 6 steel sheets, 6 cable coils, 2 machine parts |

- **Telescopes and passive radars listen** all round, all the time, and slowly notice that something is there: an unknown contact. They never tell more by themselves, and of what is far off only the loudest is heard: for the other planets, go there with a ship.
- **Someone at the sensor console** works out what kind of thing a contact is, enough to fly there. With somebody there the loud things near home are known by kind in one or two days. Never a name, a size or what is in it. They also see raiders and meteoroids coming a quarter earlier, make pings tell more, and are better at all of it with Engineering, which they learn there.
- **Idle crew** sit there by themselves, half a minute at a time, while there is a contact to work out. To have someone keep watch all the time, right-click the console with them selected and "Man the sensors". Possessed, face it and press **E**.
- **About a third of the sites are silent:** dead wrecks, which nobody has emptied yet, and raiders who hide. Only a ping finds them, and nothing hints at where they are.
- **A ping** tells everything in its cone at once: narrow and near, the name, kind and size; wide or far, only the kind, or that something is there. It takes a burst of 80 power on top of the radar's draw (battery banks help, 20 each), then the radar cools down for 30 seconds. A hostile outpost in the cone and in its reach hears it, and raids come the sooner for it.
- **What is in a place,** and who, shows only once you have been there.

The numbers are in `assets/defs/sensors.ron`.

### Refining ore

Nothing is built with raw ore. A **refinery** turns it into steel sheets (from iron ore), copper, aluminium, tungsten, titanium, alloy and uranium sheets, plastic sheets (from carbon rock), and quartz and flux wafers, one for one. What comes out is of the same **grade** as the ore. A sheet or a wafer is always one unit of its material. The station has two in its refinery, at (92, 97) and (94, 97), with six air intakes round them. To build another: 8 steel sheets, 4 cable coils and 3 machine parts (build palette, Doors & Power).

- **Crew do it unasked.** Any ore within reach on your station or a docked ship is fetched, up to 10 at a time, ice first, then rare alloy, then flux, then titanium, then iron. Whoever brought it works at the refinery's front until the load is done (a bar over it shows how far), and what it makes lies in front until someone tidies it away. It takes Engineering 1; more skill is faster.
- **By hand:** possess someone, take ore in the active hand, face its front and press **E**. **E** again goes on with a load left inside.
- **On and off:** **E** with nothing to refine, or right-click and "Switch off". From the free camera, select someone and right-click it. Off, it draws no power and nobody works at it.
- **Power:** it draws 40 while it is on. A reactor puts out 120, so the shuttle's could just run one.
- **Fumes:** at work it lets out as much carbon dioxide as 14 people. In a room without scrubbers or air intakes the air is soon bad and crew leave it; three or four powered ones within 3 tiles keep up.

Its numbers are in `assets/defs/refining.ron`.

### Making parts

A **fabricator** makes parts, components, ammunition, weapons, dressings, medicines, suits and tools, so the station can go on after the starting stock is gone. The station has two in engineering, at (76, 97) and (84, 97). To build another: 6 steel sheets, 4 cable coils and 2 machine parts (build palette, Doors & Power).

| Group | Makes | From |
|---|---|---|
| **Parts** | cable coils, machine parts, fuel rods, batteries | copper or another good conductor for coils, steel for parts; a uranium sheet for two fuel rods |
| **Circuits** | circuit boards, capacitors, scanning modules, laser emitters | a conductor and something that isolates, or a crystal |
| **Fittings** | micro-manipulators, matter bins, chassis | any metal hard enough |
| **Ammo** | pistol and rifle rounds, shotgun shells, loaded magazines | any metal hard enough and the rounds |
| **Weapons** | pistols, shotguns, rifles, laser rifles, weapon cells, armour vests | a chassis and other components; metal and plastic for a vest |
| **Dressings** | gauze, sutures, bruise packs, ointment, burn mesh | plastic, some with ice, steel or titanium |
| **Medicines** | pills, epinephrine medipens, saline-glucose, peridaxon | ice and plastic; a flux wafer for peridaxon |
| **Suits** | EVA suits and helmets, oxygen tanks, gas masks, gloves, security helmets | plastic and titanium, or metal for a helmet |
| **Tools** | wrenches, screwdrivers, crowbars, welding tools, flashlights, toolbelts | steel, some with parts, plastic or a battery |

- **Open it:** click it, from the free camera or with someone possessed (or face it and press **E**). Pick what to make at the left; the search box finds it by name.
- **Choose what it is made of.** The cards at the top are its slots. Click one and the table shows everything that fits: how many you have free, how far away the nearest is, its grade and the numbers that count for that slot. The best number is green, the worst red. Click a heading to sort. What doesn't fit is grey at the bottom and says why.
- **See what comes out** at the right, before it is made: the green bar is what the maker gets out of it, the rest of the bar what these materials could give a master. Material and grade set the most there is, skill how much of it is reached. There is no luck.
- **Who makes it:** the best you have, and only they do it. The arrows change that to anyone skilled enough, or to one person.
- **Add to queue:** − and +, or click the number and type. The queue is the dark tray along the bottom, numbered in the order it is made: 1 is first, and the line being made is lit and marked NOW. It shows four lines (six in a tall window) and scrolls: change the number, move a line up or down, or take it out with the red cross. A line that can't be made now turns amber and says why; the fabricator goes on with the next and comes back to it.
- **Keep in stock** has it made whenever you own fewer than that. **Made of…** lists which materials may be used for it, in order: the first there is enough of is taken, and never one that isn't ticked.
- **Keys:** up and down go through the items, left and right through the slots, **Enter** adds to the queue, **Esc** closes. What you chose last is chosen again.
- **Crew do the rest.** They bring just what was chosen, one slot at a time, and the maker works at its front until it is made and lies there, to be tidied away. Anyone brings things.
- **Components** (Circuits and Fittings) come out as good as what they are made of and the skill of whoever makes them: a titanium chassis is light, a tungsten one stands heat. Only those exactly alike go on one stack.
- **Guns and armour** come out as good as their parts and whoever makes them: harder, straighter, lighter, or worse with poor ones. Rest the mouse on a component to see how its numbers come about; click the name at the right for all about what you are making.
- **What things are built of:** place anything made of metal and a window asks what to make it of, with how much there is, how far off, and how strong, fireproof and heavy it would be next to plain steel. Point at a line to see what it would do, click it (or use the up and down arrows; left and right go to the next thing to choose), then Enter or **Build**. Esc plans nothing. A dragged row is asked about once. Your last choice is chosen already, so B, place, Enter is enough. What you choose is set aside for it, and crew use nothing else. If it is gone after all, the plan waits and **NO MATERIALS** shows: right-click the plan to choose again. Possessing someone, it asks the same; if they carry it all they build at once, otherwise it is planned.
- **Better machines:** a refinery, battery bank, laser turret or reactor takes components as parts, and needs one of each to be built. To change them, right-click it and pick **Change its parts...**, or press **CHANGE PARTS** in its window; possessed, you can also face it with a part in hand. When you build one, once you have placed it, you are asked which components to use. A component you lack can be ordered right there: pick a row that says **make**, and the plan waits for it. The old part comes out, and taking the machine down gives its parts back. Its console says what they do.
- **Taken out of the queue** with things in it already, it puts them back out in front.
- **Skill:** parts, ammunition and suits go by Engineering, dressings and medicines by Medicine, tools by Construction; the finer things take a higher level.
- **Power:** it draws 2 with nothing to make, and 12 to 30 by what it makes. Without power it waits, and keeps what is in it.

Its recipes are in `assets/defs/fabricator.ron`; materials and what counts towards a component in `assets/defs/crafting.ron` (see `docs/design/crafting.md`).

### Cooking

The galley's **stove**, at (80, 80), turns crops into meals. To build another: 4 steel sheets, 2 cable coils and 1 machine part (build window, Production). It has the same window as a fabricator: click it to choose what to cook or keep ready, and crew bring the crops and cook. It starts out keeping some of each dish ready.

| Dish | From | Takes hunger off | For a while |
|---|---|---|---|
| **Bread** (2) | 2 wheat | 8 min | |
| **Baked potato** (2) | 2 potatoes | 8 min | |
| **Ration** (2) | 2 soybeans, wheat, plastic sheet | 15 min | |
| **Vegetable soup** (3) | carrot, cabbage, potato | 12 min | wounds heal, 5 min |
| **Tofu stir-fry** (3) | 2 soybeans, cabbage, chilli | 15 min | works faster, 10 min |
| **Chilli stew** (2) | soybeans, tomato, chilli | 15 min | aims better, 10 min |
| **Pizza** (2) | 2 wheat, tomato | 17 min | works faster, 15 min |
| **Strawberry cake** (4) | 2 wheat, 3 strawberries | 12 min | wounds heal, 10 min |

Crew eat the best food there is. Cooking goes by the Farming skill: anyone can bake bread, pizza and cake take level 3.

### Laser turrets

A **laser turret** (build window, Ship & Defence: 6 steel sheets, 4 cable coils, 1 machine parts, 4 titanium sheets, 4 alloy sheets and 2 flux wafers) shoots raiders by itself. The demo starts without the last three: mine their ores in the asteroid belt and refine them first.

1. Build it on a floor tile next to a cable. It fills its tile: nobody walks through it. Or plan it on a Space tile against a hull wall, where it takes its power from a cable in or beside that wall: crew in suits build it. Both work on the station and the shuttle.
2. While it has power (6), from a reactor or a battery bank, it shoots the nearest enemy in sight up to 14 tiles off, all round, on any grid beside it too. Its head turns to whoever it aims at. Enemies who are down are left alone until nobody who is up is in range or in sight. It holds its fire while a crew mate, a window or a machine is in the way.
3. Broken, it is planned again by itself, and that takes the whole recipe, rare metals included.

Its numbers are in `assets/defs/tiles.ron` (`turret`). The debug key `F10` brings in raiders, who make good targets.

### Traders

After ten minutes or so, and every 20 to 35 after that, a trader docks at a free airlock of the station and stays ten. **Trade** on the bar (`J`) shows what both sides have. Each kind of goods, and each grade of a material, has one amount: up to buy, down to sell. Goods and credits go in one deal, so you can swap ore for ammunition and pay only the difference. You sell what is in your stockpiles and nobody has claimed; what you buy is put down inside the airlock for the crew to put away. You start with 500 credits. Traders don't come while raiders are about, or with no airlock free. The numbers are in `assets/defs/trade.ron`, what things are worth in `items.ron` (`value`); the code is `src/game/trade/`.

### When an enemy turns up

Without the alarm, only whoever sees the enemy does something about it, and whoever hears them shout (10 tiles). Each makes up their mind once. Those with Combat 2 or more always fight; of the others about one in five does, most back off and work where the enemy can't see them, and a few panic and hide for half a minute. Their mood, their traits and how many there are on each side move the odds. Who fights fetches a gun, magazines and armour, goes where the enemy was last seen, waits ten seconds, then looks for it for two minutes, room by room, and works on with the gun until five minutes have passed. Someone badly hurt mostly falls back to be treated. Nobody else walks into the view of where an enemy was last seen for a minute.

**Traits:** some people are Brave or Cowardly, Cheerful or Gloomy, Cold-blooded or Squeamish. Their skills and mood pages say so.

### The alarm and fighting

The free camera's **Alarm** (`U`) calls everyone off their work. Those with Combat 2 or more fetch a gun, armour and magazines (from the armoury, some 20 seconds) and go for any enemy aboard; the others shelter in the dormitory. Fires and the hurt are still seen to. The button is red while it is on; **All clear** ends it, and they put the arms back.

**Taking things off the fallen.** Right-click an enemy who is down, or anyone dead (your own too), and choose **Take from ...**: *Everything*, or one thing at a time. With people selected in the free camera the closest one goes; walking about yourself, stand beside them, and the list stays open to pick more. What is in their hands, bags and pockets comes away at once, each piece of clothing takes two seconds (`strip_ticks` in `slots.ron`), and walking off stops it. What does not fit lies on the floor beside them. Unasked, crew only take what they need and is nowhere else, and your own hurt people are left alone.

With people selected, right click an enemy to send the armed ones after them. The right-click menu's **Fight...** page has *Hold this spot* (stay there and shoot at what comes in sight), *Take up arms* (get armed without an alarm, and stay so) and *Put the arms away*. Try it with `F10`, which brings in raiders, or `F12`, which sends four in a craft of their own (robbers or killers, by the tick): it is seen about 24 seconds out, docks at a free airlock or cuts through an outer wall, and they board. Beat them and the craft is yours. Raids also come by themselves from about half an hour in, as long as a hostile outpost stands: robbers who grab the best goods and leave, or killers once the outposts have heard enough of your radar pings. Working sensors show them coming (RAID COMING) up to two minutes ahead (`docs/design/raids.md`). How it works: `docs/design/alarm.md`.

**Fire:** Insert sets a box alight. It spreads to bunks, beds, tables, crops and loose items within two tiles; a room is lost in about two minutes, and a red FIRE alert shows. Reactors going wrong, machines breaking and laser shots start fires too (`docs/design/fire.md`). Crew fetch fire extinguishers and put it out in some 15 seconds; possessing someone, click the fire with an extinguisher in the active hand. What burns has moving flames and smoke over it and lights the room a flickering orange, with walls keeping the light in. What has burnt some and gone out is charred black. The tooltip says "(on fire)" or "(charred)".

**Holding fire:** nobody you don't control shoots with a friend in the line of fire or close beside it; they step aside for a clear shot, and a turret waits for one. With an enemy within 2 tiles they sometimes risk it. Someone on neither side only counts when right in the line. Strays still hurt whoever they hit. The numbers are in `assets/defs/handling.ron` (`ai`).

**Room to stand:** people walk past each other but don't stay on one tile: one steps off at once, before orders and jobs, unless an enemy is in sight or the air is bad. Three or more always spread out. An order to a taken tile ends beside it.

### The derelict

South-east of the station, at tile (154, 118), drifts a dead ship nobody owns (16×11, one level; `src/game/demo_scene/derelict.rs`). Its reactor has no fuel, so it is dark. From west to east:

- **The breached store**, behind a closed door: a hole in its hull has let all its air out. Its storage holds the best salvage: two fuel rods, machine parts, a taser and its cell. Go in with a suit on.
- **The engine room**, with the empty reactor and an **armed raider**. It waits there until a dock joins its ship to people of another side, then comes for them.
- **The hold**, with storage holding two EVA suits, helmets and oxygen tanks, and the **port** (airlock) on the east hull at (15, 5).

Fly the shuttle over, dock it at the port, and send crew across with orders: they cycle a docked port's airlocks themselves. (Inside the station too: they open a sealed airlock and seal it again behind them while the air on both sides is safe; one onto space, or a room without air, they leave shut.) Pick-up and deconstruct orders work on it, but nothing on it is mended or rebuilt by itself (only the player's grids are). With nobody possessed, `[` and `]` point the camera at each grid in turn.

The station has three levels (`docs/design/z-levels.md`): the reactor hall under engineering and the refinery (level −1), with four of the station's five reactors, and apart from it the morgue under the medbay, the station (level 0) and the upper deck over the crew quarters (level +1), with a 3×2 hole in its floor. Anything standing on a hole falls to the level below, one level per tick. Through a hole (or down a ladder) you see the level below, darker, up to three levels down, and hovering the hole names what is down there. The HUD shows your level in the top-right corner, under the speed buttons.

### Tile colors (graphics) / glyphs (terminal)

| TileKind | State | Graphics color (hex) | Terminal glyph | Blocks movement? |
|----------|-------|---------------------|----------------|------------------|
| Wall | — | `#28283C` | `#` | Yes |
| Floor | — | `#DCD7C8` | `.` | No |
| Door | Closed | `#B5651D` | `+` | Yes |
| Door | Open | `#E8C9A0` | `/` | No |
| Airlock | Sealed | `#C0392B` | `A` | Yes |
| Airlock | Unsealed | `#F1948A` | `a` | No |
| Machine | — | `#2E86C1` | `M` (powered) / `m` (unpowered) | No |
| Storage | — | `#7D6608` | `S` | No |
| Open (a hole) | — | `#1A1C24` | `_` | No (you fall) |
| Stairs | — | `#8A8F98` | `<` | No |
| Ladder | — | `#6E7480` | `h` | No |
| Cable riser | — | `#C9A227` | `R` | No |

Cables are not tiles: they are laid on the subfloor, under the floor plate
(`assets/defs/subfloor.ron`). A cable shows (`subfloor/cable/` art, `=` in
the terminal) only where the subfloor is bare (a Subfloor tile) or a
construction site is open on its tile, and everywhere while the subfloor
view (**F2**), which takes the floor plates away, is on.

- **From the free camera:** pick a cable under **Power & Light** in the build
  window and drag a line. The floors are seen through while you hold it, and
  the crew lay it under floors, walls and doors without taking them down, at
  half their speed. **R** switches to taking that cable up instead.
- **Possessed:** deconstruct the floor down to its subfloor, then build
  **Yellow Cable** there; build the **Floor** back over it and it stays, hidden.
- **What is under a tile:** right-click it and choose **Look under the floor**.
  The window lists each thing laid there with what it carries, and from the
  free camera each has a **Take up** button. A tile with its floor on has the
  row only in the subfloor view; someone possessed has to stand by it.
- **Pipes** lie there too, in five colours that never mix. A **Gas pump** pushes
  from the pipe behind it to the one ahead, the way its arrow points, up to the
  pressure set in its window; with no pipe on a side it draws from the room, or
  blows into it. A **Pipe valve** joins two runs while open, a **Gas tank**
  stores what is in the pipe beside it, and the cable riser carries pipes
  between levels. Where several pipes pass a pump, its window picks which it
  joins (see [design/pipes.md](design/pipes.md)).
- **Air by pipe:** an **Air supply** takes stale air in at its back and gives
  good air at its front, making more when there is a leak. **Air vents** let
  that into rooms, **Air intakes** take the stale air out of them, and a **Gas
  filter** pumps one gas only. Scrubbers and oxygen generators still work with
  no pipes at all.
- **Everyone gets hungry** and eats by themselves; the storage room starts with 40
  rations (see [design/food.md](design/food.md)).
- **Water** runs in the green pipe along every cable run of the station, from the
  **ice melter** and **water tank** in the refinery room. Crew keep the melter
  stocked with ice while there is some (see [design/water.md](design/water.md)).
- **Signal wires** (the **Signals** tab) carry numbers. A **Signal button** or
  **Signal switch** sends one, a **Signal sensor** sends what it reads (air,
  people close by, pipe pressure, battery charge). Lay a wire under a door,
  airlock, light, pump or machine and right-click it, **Signal wire...**, to say
  when it opens or comes on. A **Logic box** makes one number of two: sums,
  comparisons, holding, waiting. The suit room at the station's west end is an
  automatic airlock made of these: use a switch, in it or outside its door (see [design/signals.md](design/signals.md)).
- **The station and the shuttle breathe through pipes:** blue pipe carries good
  air to a vent in every room, orange pipe takes stale air back. The station
  has two air supplies, in engineering (76, 94) and the reactor hall below, and
  a tank of good air (84, 94); the shuttle has its own in the engine room. Cut
  a pipe, or switch the supplies off, and the rooms go stale.

 On bare subfloor, **Remove yellow cable** takes it up and refunds its coil;
or deconstruct the subfloor and get the cable back with its steel.

**Three layers of cable**, yellow, red and white, cross and run side by side
without joining: each colour is a network of its own. A machine, light or
reactor uses the cable beside it; with several colours there it uses yellow
before red before white. The starting scenes are wired in yellow.

**Floors need something to hold them.** Tiles hold each other up when they are side by side on a level (not diagonally), or when a wall, door, window, ladder or cable riser stands between one and the tile above. Cut a piece off from the rest, be it one floor tile or half a ship, and all of it falls; the largest piece, and the largest on each level, stays. Every tile that falls breaks into everything it was built from, cables included, and that and the items on it land on the level below. Try it on the upper deck: take up the four tiles round one floor (each down through its subfloor). On the lowest level, with nothing below, the loose items are lost and the parts end up on the nearest tile of the hull.

> **Door at (112, 88):** Starts **closed** (blocks movement). Move into it once to **open** it (uses the move, player stays in place), then move again to enter. Press **E** while facing it to toggle open/closed (cannot close if an entity stands on it).
>
> **Airlock at (142, 90), the end of the docking bridge:** Starts **sealed** (blocks movement). Press **E** while facing it to **unseal** it, then move through. Press **E** again to **seal** it (cannot seal if an entity stands on it).
>
> **Machines at (76, 95), (80, 95), (84, 95):** Stand at its front (the side it faces, south for these) and press **E** while facing it to switch it on or off; machines, helms, rechargers and body scanners are used from the front only, lockers from any side but the back, storage from all round. A machine only receives power if it is on and connected by cable to the reactor; in the demo the station's reactors supply 600 and everything on it draws about 400, so all of it runs. When the supply falls short and the batteries are empty, what comes last in `(y, x)` order is shed first. Unpowered machines are drawn darkened (or with `machine_off.png` when that art exists) and show as `m` in terminal mode; powered machines show as `M`.

---

## Building

Construction lets you place walls, doors, machines and other structures, or deconstruct existing ones.

**Materials:** Steel Sheets (item type 4) lie in the **Storage room** (south-east) on the floor at (103, 99), with more in the units. Machine Parts (item type 6) are there too, at (107, 99). Pick them up with **G** before building.

**Battery banks:** Build one from the Doors & Power tab (2 Steel Sheet, 2 Battery, 1 Machine Parts) on a floor tile beside a cable. It fills from what the reactors put out over what is drawn (10 a tick), holds 20 power for a minute, and gives up to 20 a tick when they fall short, so machines, lights and life support stay on until it is empty. Hover it to see its charge. With F3 on, the power lines and the tooltip add what the network has stored.

**Reactors:** Build one from the Doors & Power tab (20 Steel Sheet, 10 Machine Parts, 10 Titanium Sheet) on 2×2 tiles of clear floor beside a cable. The tile you pick is its bottom left. Crew work on it from any side, but not while someone stands where it goes, and what lies there is moved off. It starts with no fuel: crew bring it some.

**Oxygen tanks:** Every oxygen generator holds two tanks and fills them while it has power, an empty one in a minute. Click it and put them in.

**Reactor fuel:** A reactor burns fuel by how much of its network's power is drawn, and no less than a fifth of its rate with nothing drawn. This one burns **fuel rods**: each lasts 20 minutes at full load, and it holds three. Crew bring one as soon as there is room for it. What the station starts with lasts over two hours. For more, mine **uranium ore** in the asteroid belt: crew refine it into uranium sheets before any other ore, and a fabricator makes two rods of each sheet (Parts). Nothing is kept in stock unless you say so: set Keep in stock on fuel rods and it goes by itself for as long as there is ore. The LOW FUEL alert is one for a whole network: it comes when all its reactors together have half an hour left, and says how many minutes and how many rods are in stock.

**Reactor faults:** Now and then a reactor under load goes wrong: a burst of heat on the tiles beside it, then a steady leak of heat until someone repairs it with a Machine Parts, which crew do unasked if there are any. It keeps putting out power meanwhile. The more it is loaded the likelier, and the less likely the better the engineer within 8 tiles of it.

**Recharging:** The rechargers in the armoury, at (110, 85), and in the Storage room's corner, at (114, 100), fill weapon cells and tasers. Click it, put one in, and it gains a shot every two seconds while the recharger has power.

**Opening the build menu:** Face the tile you want to build on and press **B**. A menu appears listing every valid action for that tile (build options first, then Deconstruct if allowed). Rows show the structure name and its cost, e.g. `Wall — 1 Steel Sheet`.

**Placing a site:** Move the selection with **Up/Down** arrows or press a digit key (`1`–`9`) to jump to a row. Press **Enter** to confirm. If you can afford the cost, the site is placed **and work starts immediately** — you don't need to press **E**. A progress bar with its percentage appears on the tile.

**Working:** While you stand still facing the site, the work goes on, and takes 20 ticks to finish. People nobody possesses work at half that speed (40 ticks); several on one site add up. Let go of someone mid-work and they finish that site (or the treatment they are giving) before going back to their routine. Moving (WASD), or turning away from the site with the arrow keys, stops the work and keeps the progress. Turning back doesn't resume it on its own: press **E** on the site to resume.

**Cancelling:** Open the build menu on a tile that already has a site; the menu shows a `Cancel <Structure>` row. Confirming it removes the site and refunds the full build cost (overflow drops on your tile if your inventory is full).

**Deconstructing:** Works the same way but goes one layer at a time: Wall → Floor → Subfloor → Ground/Space. Each layer refunds its full cost (Floor/Subfloor refund 1 Steel Sheet).

**Progress bar (graphics mode):** While you work on a site, a wide bar at the bottom centre of the screen shows the action and how far along it is, e.g. `Building Wall: 65%` or `Deconstructing Floor: 30%`. It's green for builds and orange for deconstructs, and it disappears when the work finishes or stops. The small bar along the bottom of the site's tile stays, so you can see a paused site's progress after walking away. The bar is general: any future timed player action shows in it too.

**On-screen hint (graphics mode):** When you place a build or deconstruct site, a transient message appears for 2 seconds: `Building… stand still (moving pauses, E resumes)` or `Deconstructing… stand still (moving pauses, E resumes)`.

### Entities

| Entity | Sprite ID | Terminal glyph | Location |
|--------|-----------|----------------|----------|
| Player | 2 | `@` | Starts at (90, 90) — center of corridor; one of the crew, an Assistant |
| Crew | 3 | `c` | Five more crew with shift routines (see **Crew behavior** below) |
| Items | 4 | `!` | On the armoury's, galley's and medbay's tables, engineering's and storage's floors; two guns aboard the shuttle (`src/game/demo_scene/lying.rs`) |
| Reactor | 5 | `R` | Engineering at (80, 98), 22 in the reactor hall, four in the shuttle |

The player is controlled by you. Items and the reactor are stationary. Crew follow shift routines (see below).

---

## Crew behavior

The demo includes **6 crew members**, the one you start in among them, with assigned roles and shift routines. Each crew member has:

- **Role**: Engineer (maintains machinery in Engineering), Quartermaster (manages supplies in Storage), Assistant (a bit of everything, nothing well) or Medic (looks after the hurt).
- **Home (bunk)**: Where they rest during Home phase.
- **Work spot**: Where they perform duties during Work phase.
- **Shift timer**: 300 ticks per phase (Home or Work), then they switch.

### Crew roster

| # | Role | Home (bunk) | Work spot | Starting phase | Phase ticks left |
|---|------|-------------|-----------|----------------|------------------|
| 0 | Engineer | (85, 81) | (78, 98) | Work | 300 |
| 1 | Engineer | (87, 81) | (83, 98) | Home | 225 |
| 2 | Quartermaster | (89, 81) | (104, 101) | Work | 150 |
| 3 | Quartermaster | (91, 81) | (110, 101) | Home | 75 |
| 5 | Medic | (93, 83) | (101, 83) | Work | 190 |
| 4 | Assistant (you start in them) | (93, 81) | (90, 90) | Work | 260 |

Let go of the Assistant and they work like anyone else: they take jobs (hauling, building, repairs, refuelling, refining, tidying), flee bad air, fight back when armed, and otherwise keep their shifts. Orders you give them come first.

### Routine mechanics

1. **Phase timer**: Each tick, `phase_ticks_left` decrements. When it reaches 0, the phase flips (Home ↔ Work) and resets to 300.

2. **Pathfinding**: When idle (no Path), crew plan a path to their current phase's spot using A* pathfinding. They move one step every 3 ticks (`MoveSpeed { ticks_per_step: 3 }`).

3. **Door interaction**: Crew open closed doors in their path, step through, and close the door behind them once clear. They do **not** close doors the player opened.

4. **Wandering**: When at or near their spot (within 2 tiles inside their room), they idle for 40–80 ticks, then pick a random nearby tile in the same room and walk there.

5. **Obstacle handling**: If a tile on their path becomes impassable (e.g., door sealed, wall built), their Path clears and they replan after a short delay.

6. **Determinism**: All crew behavior is fully deterministic. Same seed → same positions at every tick.

### The hurt

Whoever is hurt lies down in a medical bed (else a bunk) and the medic brings what they need; the collapsed are kept alive on the spot and dragged to a bed. With the medic down the next best at medicine does it (`docs/design/care.md`). To see it: possess someone, hurt them from the debug menu (F1), and let go.

---

## 3.5. Atmosphere display

### F3 air read-out
Press **F3** to toggle the debug overlay. It includes an `Air:` line showing the pressure and temperature of the player's tile (`here`) and the tile the player faces (`ahead`), e.g.:

```
Air: here 101.3 kPa 20.0 °C | ahead 98.2 kPa 19.9 °C
```

- A tile holding air shows its pressure (kPa) and temperature (°C).
- **vacuum**: a Space tile, or an air-holding tile that currently has no air.
- **sealed**: a tile that cannot hold air (a wall, a closed door or a sealed airlock).

### F5 pressure / temperature overlay
Press **F5** to cycle the atmosphere overlay: **off → pressure → temperature → off**. While on, tiles that hold air (and Space tiles for the pressure overlay) are tinted with an alpha-blended colour:

- **Pressure overlay:**
  - ≥ 90 kPa: blue `#2E86C1`
  - 90 kPa down to 20 kPa: a straight blend from blue to red `#C0392B`
  - below 20 kPa: red
  - exactly 0, or Space: dark `#0C0C14`
- **Temperature overlay:**
  - ≤ 0 °C: blue `#2E86C1`
  - 0 → 20 °C: blue to green `#5CBF4E`
  - 20 → 60 °C: green to red `#C0392B`
  - ≥ 60 °C: red

Each scale is drawn in **16 colour steps** rather than a smooth blend: band 0 is the blue end, band 15 the red end, and a vacuum (0 kPa) or Space tile has its own dark band. Tinted tiles are drawn **unlit**, so the reading is clear even in a dark room. Walls, closed doors and sealed airlocks stay lit as usual. The tinted tile copies are built once when sprites load, so the overlay costs no more per frame than drawing without it.

A small legend (`Overlay: pressure (F5)` or `Overlay: temperature (F5)`) appears in the top-left corner while the overlay is on.

### Lighting
Lights spread through the station. In the demo every room, the corridor, both decks and the shuttle have wall lights on the power network (light level 15, fading by 1 per tile).
- Light is blocked by Wall, closed Door and sealed Airlock (those tiles are lit but block light beyond them), but **Space does not block light** — it shines through vacuum.
- In the window (GPU renderer) light is drawn smooth: it fades pixel by pixel across a room instead of stepping at each tile, and never blends across a wall, a closed door or a sealed airlock. The light itself is the game's, per tile; the CPU fallback draws it per tile.
- Light is drawn in its source's colour (`light_color` in the defs), on the GPU: lamps warm, wall lights a cool white, machines pale blue, the reactor a cyan glow. Where lights meet their colours blend, and a colour follows its light round walls and through doors. Colour is drawing only; the game spreads light by level alone.
- Round a working reactor, space ripples (GPU only): slow rings drift outward through the space around it, stronger the more of its network's supply is drawn, while the machine itself stays sharp.
- Moving air shows (GPU only): faint pale streaks drift the way the air flows, toward a breach or from a high-pressure room to a low one, and thin air washes the colours out to a cold grey haze. Breach a wall to space to see both.
- Lights on a strained power network flicker (GPU only): once a network draws 85% of its supply, the light from its lamps, machines and wall lights hums faintly and now and then stutters, glows included, harder the nearer it is to full load. Switch on machines until the supply runs short to see it.
- Working machine and helm screens are alive (GPU only): each breathes slowly at its own pace, and now and then a dim scanline runs down it. A switched-off or unpowered machine's screen is dark and still.
- Walls sit in their rooms (GPU only): a thin dark line and a faint wide shade darken the floor along the foot of every wall and into its corners.
- Space has depth (GPU only): two faint layers of far stars drift more slowly than the station as the camera pans, the further one slower still.
- Hot and cold air show too (GPU only): past 35 °C the floor warms and faint wavy bands of light rise through the air, fully at 100 °C; below 10 °C it turns icy and frost speckles creep in, thickest at -40 °C.
- What gives off light glows (GPU only): the lit parts of lamps, machine and helm screens, wall-light tubes and the reactor's core stay bright in the dark and bloom softly past their edges, while they are on. A wall or a person in front of one hides its glow.
- Your body shows in what you see (GPU only): the screen's edges darken and redden as you are hurt, with a heartbeat throbbing there when critical; colour drains when you are low on blood; the edges close in while you cannot breathe; sight blurs as your eyes hurt and goes almost dark when they fail. The HUD stays clear.
- **What you can see (window only):** while you possess someone, only what is in their line of sight shows; the rest is black, and the mouse finds nothing there. Walls, closed doors and sealed airlocks block sight. A window lets it through, but not as far, and a reinforced one less far still. An unlit tile is made out only about 3 tiles away, a brighter one further. At a helm, in the free camera and with the lighting off (**F6**) everything shows.
- Press **F6** to toggle lighting off and on for debugging.

### Engines
A ship flies on the engines on the outside of its hull: the shuttle has four across its stern, between its sensors. They burn blue while it moves.

- The more a ship weighs for its thrust, the slower it flies and turns. The helm's left pane shows the engines that work and the **top speed** they give; take off two of the shuttle's and it flies at about half speed. With none it goes nowhere, not to another site either.
- Build more under **Hull & Sensors** (steel, cable and two machine parts): on a Space tile against a hull wall with floor behind it, and a cable in or behind the wall. Crew in suits build it.
- What is docked to a ship counts to its weight.

The rules are in `docs/design/engines.md`, the numbers in `assets/defs/flight.ron`.

### Building a ship of your own
1. Plan a **Ship frame** (Hull & Sensors: 16 steel, 4 cable, 2 machine parts) on the Space tile outside a free airlock. The station has one at the corridor's west end, where the frame goes at (61, 90), and two on the docking bridge, where it goes at (130, 87) or (135, 93). Crew in suits build it, and it becomes a small ship docked there, with a name of its own.
2. Look at it (its tab on the free camera's bar, or `[` and `]`) and plan the rest: **Subfloor** as far as it is to reach, then **Floor**, then **Walls** round it. Crew work outwards from the edge, two at a time.
3. Give it a **second airlock** in its hull. While it is docked at the station's last free airlock, that is the only way out to hang engines on it.
4. **Ship** on the bar opens its window: what it has and still needs. Once the hull is closed, **Open the airlocks** lets the station's air in; wait for "Good air" before you seal them, and everyone can work aboard without a suit.
5. It needs a **helm**, a **reactor** with fuel and at least one **engine**, with cable from the reactor to them. The window shows the speed it will reach.
6. **Launch** it. Now it undocks and flies from its helm like the shuttle.

While it is there, traders use the airlocks left free. With none, they don't come: build the station another one. The rules are in `docs/design/ships.md`.

### The shuttle
A small shuttle is docked at the end of the station's docking bridge, at (142, 90). It points north and has its own air. From nose to stern: a cockpit with the helm, a sensor console and stores (fuel, ammunition), a cabin with a rifle and a shotgun on its table, and an engine room with a reactor and three battery banks. Two mining modules hang on its nose and one of each sensor on its stern.
- Walk to the airlock and press **E** to open it, step onto it, then press **E** again (still facing east) to open the shuttle's airlock across the dock. Step east to go aboard. Crew can walk across too.
- With both airlocks open, air flows between the station and the shuttle. A docked airlock does not leak to space.
- The shuttle's cable reaches its airlock. The station's stops short of its own: lay Cable under the floor at (140, 89), (141, 89) and (141, 90) (take the floor up, lay the cable, put the floor back), and the two power networks join: the shuttle's reactor helps power the station.
- **Flying it:** walk to the helm at the shuttle's nose, face it and press **E** to take it. At the helm, **W/S** thrust forward and back, **A/D** strafe left and right, and the **left and right arrow keys** turn. The shuttle stops when you let go (no inertia yet), and it can only move once undocked. Ships pass through each other for now.
- **Flying it from the free camera:** click the helm and press **Take the controls** (or right-click it with people selected). Whoever is at the helm flies for you; with nobody there, the nearest of the selected goes, or else the nearest free crew member, and the display opens once they get there. The view then stays on the ship and everything works as in person: flying, docking, mining mode and the map. They stay past their shift. **Esc** (or **Hand back**) lets them go, and also calls off someone still on the way. **Tab** possesses them where they stand. You lose the controls, and are told why, only when they go down, break down, or their air goes bad. The shuttle has nothing to clean its air: one person uses it up in about 19 minutes at normal speed.
- At the helm its display comes up by itself, round the edges, and the ship is flown with it on. **F** undocks when docked (nobody may stand in either airlock), otherwise docks when the shuttle's airlock is within two tiles of a free airlock and lined up (the button is dim, with the reason, when it isn't); **E** stands up. Walking away also leaves the helm.
- Press **F7** (debug) to move the player onto the next grid without walking.
- The view turns with the grid you are on.

### Watching a breach
To see the atmosphere in action, make a breach in the hull and watch the room drain:
- Deconstruct the hull wall at the west end of the corridor (tile (62, 89)), or open the airlock on the north side of the docking bridge (tile (130, 88)), then stand still.
- Air flows out through the breach and the pressure near it drops, which you can see as the pressure overlay shifting from blue toward red, and eventually dark near the leak. One open tile takes a 7 by 7 room down to half its air in about 20 seconds and to a tenth in two minutes; a room behind an open door follows, and a long corridor takes much longer.
- With the F3 read-out, watch the corridor tile's pressure fall as the room equalises with space.

---

## 4. Checks

The project enforces a quality gate before every push. Run these from the repo root:

```bash
# Formatting
cargo fmt --check

# Linting (default features)
cargo clippy --all-targets -- -D warnings

# Linting (graphics features)
cargo clippy --all-targets --features graphics -- -D warnings

# Tests (default features)
cargo test

# Tests (graphics features)
cargo test --features graphics
```

**Expected results:**
- All commands exit with status 0.
- No warnings from the `starstrata` crate (warnings from `patched-fontdue` are expected and allowed).
- All tests pass.

### Pre-push hook
Enable the checked-in hook so the gate runs automatically on every push:

```bash
git config core.hooksPath .githooks
```

### CI demo screenshot
Every CI run on the `graphics` matrix leg uploads a `demo-screenshot` artifact:
1. Go to the CI run on GitHub (Actions → CI → latest run on `main`).
2. In the run summary, expand **Artifacts** and download `demo-screenshot`.
3. The PNG (`demo.png`) shows the full station at 8 px/tile with all tile colors, player, crew, and items.

---

## Quick verification checklist

- [ ] `cargo run` launches terminal demo; player moves with WASD and turns in place with the arrow keys.
- [ ] `cargo run --features graphics -- --renderer graphics` launches graphics demo; camera follows player.
- [ ] Shift + WASD or Shift + arrows pans the camera (graphics only).
- [ ] `=` / `-` zooms in/out.
- [ ] `Space` / `.` waits a tick.
- [ ] `Esc` quits the terminal game; in the window it closes the open screen, else opens the escape menu, which pauses the game. Exit there asks first; `Alt+F4` and the close button quit at once. `Q` drops what is in the active hand.
- [ ] Escape menu → Save: type a name (letters, digits, space, `-`, `_`), Enter saves to `saves/<name>.ssave`; a taken name asks before overwriting. Load lists every save, newest first, and asks before replacing the game. Exit → Save and quit saves, then quits.
- [ ] `F1` opens and closes the debug menu; clicking a row does what it says, and the world under it is not clicked (graphics only).
- [ ] `F3` toggles debug overlay (graphics only).
- [ ] Pressing a number key (`1`–`0`) outside the menu opens the inventory on that item (graphics); in terminal mode it drops the whole stack instantly.
- [ ] Dropping a stack larger than 1 opens a quantity prompt (Left/Right adjust, digits type, Enter confirms, Esc backs out).
- [ ] `F4` toggles crew path debug dots (graphics only): engineers blue `(80,200,255,160)`, quartermasters orange `(255,180,60,160)`, clipped to the screen and drawn behind open menus.
- [ ] Door at (112, 88) and Airlock at (142, 90) block movement.
- [ ] All five gate commands pass locally.
- [ ] CI run shows green with `demo-screenshot` artifact.