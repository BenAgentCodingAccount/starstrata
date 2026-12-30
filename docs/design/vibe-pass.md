# Quality of life and vibe pass

Settled with the maintainer on 2026-12-29. Seven parts, each finished, tested
and merged before the next, and the maintainer tries each before the next is
begun. Two approval stops inside parts, marked **STOP**: nothing after one is
merged until the maintainer has seen the pictures and said yes.

Every save-format change breaks older saves, as usual.

## 1. Crew cards and the production queue

- **Crew cards.** One click selects a person and centres the camera on them, on
  any deck or ship, and the camera follows them until the player moves it or
  clicks something else that does. Shift-click only adds to the selection. Two
  quick clicks still possess.
- **Queue** (fabricator and stove): stays at the bottom, as a tray of its own:
  near-black, larger rows, a large position number on each (1 is made first,
  marked NOW), and a line saying that the top one is made first.
- **Font.** A new third font, for machine readouts only: bold, technical, free to
  ship. It follows `ui.md`: slate, orange for on, blue only for what is live, no
  decoration that says nothing.

## 2. Materials, uranium and power

- **Names.** One rule for whatever a refinery puts out. Metals and plastic are
  **sheets** (Steel, Titanium, Copper, Aluminium, Tungsten, Uranium, Alloy,
  Plastic). Crystals are cut into **wafers** (Quartz, Flux). One of either is the
  same amount of material. Build menus and the stock list use the same words.
  Their item texts are written to one pattern, with a small slanted line under
  the description that says it outright: a sheet (or wafer) is the standard one
  unit of that material, refined and ready for use.
- **Uranium ore** is refined into uranium sheets: very heavy, hard and tough, a
  poor conductor. It is a material like any other, for whatever its numbers suit
  (rounds, casings, armour). No radiation yet.
- **Fuel rods** are made at a fabricator from uranium sheets. They do not burn or
  explode. Nothing is kept in stock by itself: "Keep in stock" stays the player's
  setting. A new game starts with a generous supply of rods.
- **Not the only fuel.** What a generator burns is data. No text or code assumes
  that uranium is the only fuel or that this reactor is the only power source.
- **Carbon rock**, a new common ore, is refined into plastic sheets. Breaching
  charges take plastic and a flux wafer. Fuel canisters go. Ice is for water.
- **Reactors** give about 110 power in place of 20. The station has 5 and needs 3
  to 4; the shuttle has 1. They are placeholders for a later power overhaul.
- **Fuel lasts.** The uranium of an ordinary asteroid runs the starting station
  for about 2 hours of real time at 1x, a uranium-rich one 4 or more, a poor one
  never under 1. The starting supply lasts about 2 hours.
- **Low fuel** is one alert for each network, much earlier, with the minutes left
  for all of it. Crew top reactors up from stock well before they run dry.
  Fetching ore stays the player's job.
- **Two of each:** the station starts with a second fabricator and a second
  refinery. (Goes into today's station first, and into the new one in part 7.)

## 3. Asteroids and mining

- **Character.** Each asteroid is mainly one sort and is coloured like it, with
  veins of others in it.
- **Veins.** One kind for each of the eleven ores, each with its own colour and
  texture, running on from tile to tile. Each vein is poor, normal or rich: how
  much a tile gives. Rich ones are shaded darker and glint. Colour, shade and
  glint are applied to shared pictures, not drawn for each case.
- **Grades** stay as they are, shown beside the richness.
- **Plain rock** gives a little of the basics, mostly iron.
- **Rarity.** Iron, carbon and ice; then copper, aluminium and quartz; then
  titanium and uranium; then tungsten, alloy and flux. Every asteroid has at
  least a small vein of each, enough to make one of anything a fabricator makes.
  Fields far from home are richer.
- **Amounts.** 1,000 to 1,500 pieces from one asteroid, and about 8 minutes to
  mine all of it with two drills and someone at the helm.
- **Shapes.** Lumpy and irregular, with notches and craters. Slanted rock edges
  come with part 5: a half tile gives half the ore, and what mining lays bare
  stays square. They are dropped if they cause trouble.
- **Hauling.** Ore stacks to 100. A buildable **ore bin** holds several hundred
  pieces; a drill fills one standing at its outlet, and crew empty it. The
  shuttle gets a cargo hold for a whole asteroid in part 7; until then today's
  shuttle has bins.
- **Mining mode** (`X`, renamed). None of this shows with it off:
  - *Auto-mine*, a switch on the ship's display. Off at first, then remembered
    for each ship. On: marked tiles in reach first, then anything in reach, veins
    before rock. Off: marked tiles only.
  - *Marking.* Click a rock tile to mark it, again to clear it. Marked tiles have
    a clear glowing outline in the style of the ship's display.
  - *Pointing at rock* shows what the tile is, how rich, and its grade. What the
    whole asteroid holds is left for a later mining scanner, with grades of
    scanner that tell more; the readout is built so that a scan can gate it.
  - *Mining box*, a pane of its own under the flight pane (the Systems panel had
    no room for it above the log's bar): what each drill works on, how far, how
    rich; then the last kinds mined with this trip's count, five lines at most,
    the rest in one line. Small notes rise from the drill as ore comes in.

## 4. Taking the controls from command view

- Clicking a helm offers **Take the controls**. The camera goes to the ship and
  stays there, with the full display: fly, dock, mining mode, map. Escape hands
  it back.
- Someone must be at the helm: with nobody, the nearest free crew member is sent
  first. They stay as if ordered, past their shift, and count as piloting in every
  way, so whatever they are good at helps the ship. They leave only if they go
  down, break down or the air goes bad; the display then closes and says why.

## 5. Shaped walls

Built: `shaped-walls.md` says how.

- **Shapes**, for walls and windows alike: 45°, a gentle slope over two tiles,
  rounded, and a few more where they earn their place (a notched corner, an inner
  curve).
- **Fully simulated.** Shots, sight, light, meteoroids, people adrift, ships
  touching and docking all follow the real surface, and air has the real volume
  of the open part. Nobody and nothing can stand on such a tile. Shapes are
  worked out when a tile changes, never each tick, and plain tiles take the same
  path as today. Speed is measured before and after.
- **Building.** Still one Wall and one Window card, with a row of shapes beside
  the picked one; a key goes through the shapes, `R` turns them. Dragging a line
  at a slant lays the right pieces by itself.
- **Build window.** Variants of one thing become one card with a picker (cable
  and pipe colours, windows). Decorations get a tab.
- **STOP 1:** pictures of today's station as it is, with only some corners
  shaped, and with all of them.

## 6. Decoration and screens

Built: `decorations.md`, `floor-paint.md` and `wall-fixtures.md` say how. Signs and
decorations have a card each, over two tabs, rather than one card with a picker.

- **Floor:** lettering over several tiles in any paint colour, with words the
  player types; emblems two to four tiles wide (a crest, department signs, arrows,
  warning circles). Free and at once, like floor paint.
- **Walls:** department signs, status strips, pipes and vents, holo screens.
- **Furnishings:** plants, benches, crates, barrels, rubbish and grime, and more
  one-off pieces wherever the new station wants one. A piece or two of ordinary
  material each. Only looks; a room's mood effect may come later.
- **Station name.** Random and serious, from a list. One value that can change
  during a game: everything digital follows it at once, paint does not. Setting
  or changing it in play comes later.
- **Screens** draw at the monitor's own sharpness however near the camera is.
  What one shows is chosen from a list built to grow: name, clock, power, fuel,
  alerts, department, crew, pictures, and one example graph over time: machines
  running against machines without power. No power, no picture. Clicking a screen,
  in command view or possessed, opens it large, with a graph that can be zoomed.
  Later: signal wires and computer programs as sources.

## 7. The new station and ships

Built: `home-station.md` says how.

- **Station:** three decks, all redrawn. Grown over the years: a solid core with
  mismatched wings, clearly lopsided, jagged and curved. Somewhat larger than now,
  with walks about as long. Every department stays; new are an observation deck,
  an arrivals hall with the station's name on its floor, a cargo bay and workshop,
  and a captain's office. Maintenance tunnels: narrow, dim, bare, pipes showing,
  lockers and odds and ends in them, joining the backs of some departments. Crew
  use them when they are shorter.
- **Ships:** the shuttle (with its cargo hold) and the raiders' craft get real
  shapes. Traders and beacons a lighter pass; derelicts and outposts the least
  that helps, as they will be generated later.
- **STOP 2:** full pictures of all of it, before it becomes the start of the game.

## Set aside for later

A mining scanner in grades; ore and signal sources for screens; renaming the
station in play; item windows that can be dragged; more fuels and power sources;
radiation; a mood effect of nice rooms.
