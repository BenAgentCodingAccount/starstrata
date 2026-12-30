# The look of the UI

Every window, menu, button and tooltip is made of the same few parts, so they
look and act alike. Change the look in one place, not per screen.

**The look:** a flat engineering schematic in the slate of the station's own
walls. No gradients, no glow round a window. Three clear steps of depth: a dark
well (`WELL`), the window (`WINDOW`), and what can be clicked (`SURFACE`).
Orange is what is on, chosen or open: a tinted back and a bright bar at its left
edge. Blue is only for what is live: dials, meters, the map. Yellow asks for
care, red is danger.

- **Corners:** a window's are cut (`WINDOW_CUT`) and a button's a little
  (`CUT`), so a cut corner means it can be clicked. Wells, slots, fields and
  bars are square.
- **Four fonts** (`face.rs`): words in Chakra Petch; figures, keys and tags in
  JetBrains Mono, whose signs are all as wide; and what a machine shows on its own
  panel (a fabricator's queue) in Starstrata Plate, heavy capitals with a window's
  cut corners, drawn by `art/font.py` (`widgets::machine`). Keep the third for a
  few words at a time, never for sentences. The fourth is the first one slanted, for
  a small aside under a description (`widgets::note`). `widgets::label` picks by what it
  is given ("45 min" is a figure, "Level 0" is words); `widgets::mono` says so.
- **Sizes** are whole pixels: `DISPLAY` for the one figure a window is about
  (`widgets::figure`), `TITLE`, `BODY`, `HEADING` (in capitals), `SMALL`.
- **A tab on a window's top edge** has the floor paint of the part of the station
  it belongs to (`Dept`): blue for command, orange for engineering, olive for
  cargo and making, teal for medical, green for food, purple for signals, white
  for the crew.
- **Trouble is told three ways:** by colour, by a sign's shape and by a word
  (`widgets::sign`: a diamond is deadly, a triangle asks for care). Dark red,
  orange and amber are nearly one colour to a colour-blind eye, so never by
  colour alone.
- **Lists are lines, not boxes** (`widgets::table_row`): a hairline under each,
  every other one a little darker, the whole line lit under the mouse, and a bar
  at the left of one with something chosen or wrong. A thing's picture sits in a
  square well (`widgets::slot`). What there is too little of is drawn dim.
- Windows are solid. Only a readout that is always there (`widgets::readout`)
  lets the map show through a little.

- **Nothing moves under the mouse.** A window with pages is one size and in one
  place on all of them, with its page buttons first, so they never shift
  (`skills::panel_rect`).
- **What a button is about decides where it is.** The command view's bar has
  named groups: Build, Crew, Station, Space. Possessed, the bar has only what
  concerns that person; what concerns the station has its key. A button that
  can't be used now is dim, never gone, so the others stay where they are.
- **Health is green to red, mood is violet** (`MOOD`), so the two bars on a crew
  card (`rts_bar/card.rs`) are never taken for each other. The picture on it is
  their role's `badge` in `characters.ron`.
- **The system map is one picture at every size.** The wheel goes from the
  whole system to one moon with no step between; what would crowd is folded
  into its planet or moon as a number (`system_map/scene.rs`), never hidden
  without a sign. Suns, planets and moons are drawn by the shader
  (`Kind::Orb`), so they are sharp at any size.
- **Data, not drawing.** A screen gives a list of `UiElement`
  (`src/render/ui/mod.rs`) each frame. `src/render/graphics/ui_draw/` draws
  them, the same on the CPU and the GPU.
- **`theme.rs`:** every colour, text size, spacing and how far a corner is cut. No screen names a colour
  of its own, unless the colour means something (health, a warning).
- **`widgets.rs`:** windows with a title and a close button, buttons
  (plain, on, hovered, disabled), headings, rows, bars and tooltips. Screens
  use these, never their own boxes.
- **Colour in text:** a line is plain light text; only the words that matter
  have a colour, by what they are. `Ink` (`widgets/rich.rs`) lists what a word
  can be, `theme.rs` has its colour, and `Rich` is a line with some words
  marked. See "What the colours mean".
- **`UiElement::Menu`:** lists to pick from (the Escape menu, a right-click
  menu). `MenuLook` says how it looks; `ui_draw/menu.rs` lays it out,
  and the clicks read the same layout, so what is drawn is what is clicked.
- **Layout and clicks share one function.** Each panel has a `layout` that both
  its drawing and its hit test use.
- **Order:** the readout, bar and panels first, then an open screen over them
  all, then messages.
- **Size on the screen:** the UI, the mouse and the camera are all in *UI
  pixels*, which only the renderer turns into the screen's (`Camera::scale`),
  drawing text at its real size. They are as large as Windows shows things,
  times the "Menu size" setting, and smaller when a window has under 1280x720
  of them (`app/graphics/ui_scale.rs`). So never scale a layout by the window.
  The CPU renderer always draws them at 1.
- **Room:** everything fits in 1280x720. `src/app/graphics/pictures.rs` draws
  every window at 1280x720, at 2560x1369 and with everything a quarter larger
  at 1920x1010, and fails if one is off the window or
  a label is cut. To look at them:

  ```
  STARSTRATA_UI_PICTURES=some/folder cargo test --features graphics --bin starstrata pictures
  ```

  Add a scene there for each new window.
- **Keys:** `W`/`S` move in a menu and `A`/`D` turn its pages or change a value,
  but the build window takes only the arrow keys and the mouse while planning,
  and what is typed in a search box is text.

## What the colours mean

| Words | `Ink` | Colour |
| --- | --- | --- |
| One of your people, or a bystander | `Person` | soft blue |
| An enemy | `Foe` | pink |
| How much something hurt | `Damage` | orange |
| A body part or organ | `BodyPart` | tan |
| Weapons, ammunition; Combat | `Weapon` | lavender |
| Medicine; Medicine the skill | `Medicine` | teal |
| Ore, until it is refined | `Ore` | brown |
| Building materials, refined or not needing it | `Material` | pale blue-grey |
| Fuel and batteries | `Fuel` | yellow |
| Any other item | `Item` | pale violet |
| Engineering, Construction, Farming | `Skill` | gold, olive, green |
| A place on the system map (an asteroid field is `Ore`, a hostile outpost `Foe`) | `Site` | pale green |
| Air and what carries it; heat; cold | `Air`, `Hot`, `Cold` | cyan, bright orange, blue-violet |
| Went well; take care; real danger | `Good`, `Warn`, `Bad` | green, amber, red |

- Red is only for real danger. A warning is amber, an alert's card too.
- A screen that knows what a word is marks it (`Rich::ink`): the health
  display, the analyzer, the skills panel, the resource readout.
- Lines the simulation wrote (the log, messages, tooltips, menus) are plain
  text, since it knows nothing of colours. `Lexicon` (`lexicon.rs`) finds the
  names of things in them from the defs, people's names, damage, and words for
  how things went. A new item is known at once; a new way to say something went
  wrong goes in its `STATES`.
- What is off is grey all over, and what is chosen, on its bright back, is
  plain.
- In a list of one group only what differs from the group is coloured.

## Consoles

A ship's or a station's computer opens as a console (`src/render/ui/console/`):
a window as any other with its tag in a box (PWR-1), round live instruments.
Only the instruments glow and move. `Deck` has the parts: panes, readings,
meters, buttons. Its words are as large as other windows'.

- **`Shape`** (`shape.rs`) is what glows: plates, dials, lines, meters. Each is
  one quad, worked out pixel by pixel in `graphics/gpu/shape.wgsl`, and its
  motion comes from the GPU's clock, so a moving console costs the CPU nothing.
  `graphics/shape_pixels.rs` draws the same on the CPU, standing still.
- **Motion is gentle:** a flicker of a fifth of a second as it opens, and a soft
  throb of the line round the button that matters now, never of its words.
- **The helm** is no window: it is up round the edges for as long as someone is
  at a helm, and the ship is flown with it on. Its ring shows the nose (white),
  the way the ship goes (orange) and the grids round it. Its buttons are
  clicked, or pressed with the keys on them.

- **A machine's console** (`console/machine/`) has a dial with the one figure
  that matters, the rest beside it, and what can be done as numbered buttons:
  reactor, battery bank, refinery, scrubber, oxygen generator, sleeper, body
  scanner. What each says is in `readout.rs`, from `MachineView`
  (`src/game/view/console.rs`); another kind of machine needs a `MachineIs` and
  a readout, nothing more. The fabricator and the system map have their own
  layout in the same frame (`console::frame`).
- **What opens one:** a left click on the machine, possessed or not, or E with
  nothing to put in or to work at. From the free camera an order's menu has it
  too. A click with nobody possessed switches a machine from afar.
  A sleeper injects only for someone beside it.

## Large windows

Text and buttons are one size in every window, so a larger window has room for
more, not for larger things. Long lists go in two columns where they fit
(`widgets::Rows`: the fabricator, the stove, trade), and open containers stand
side by side in the inventory, which keeps it low enough to see the person.

## Finding things

An alert, a line of the activity log or an item in the resource readout,
clicked, shows where it is (`src/app/graphics/pointer/`):

- **Nobody possessed:** the view goes there, and white corners mark the tile
  until the view is moved, goes to another level, or someone is possessed. The
  item's window stands at the right, so that the tile is seen.
- **Possessed:** an arrow on a ring round the person leads there the way they
  would walk. Where the way leaves their level it points to the ladder or the
  airlock and says so; with no way on foot it names the place. It ends when they
  are there, it is over, the same is clicked again, or they are let go of.

## Fewer clicks

- **What is meant most happens at once:** a right click on open floor sends the
  selected; only a machine, a thing or a person has a menu, and Alt has it
  anywhere. A left click on something near turns the person and uses it.
- **Every row of a menu at the mouse has its number** (`with_key` in `menu.rs`).
- **The free camera's keys** are one `FreeKey` each (`src/render/input.rs`), done
  in `src/app/graphics/shortcuts.rs`. The bar shows the keys of its buttons.
- **Panels keep clear of each other:** one that opens closes those it would
  cover (`src/app/graphics/panels.rs`), and the tooltip sits above the log's bar
  or beside the open log.

## The resource readout

`ResourceGroup` (`src/game/view/resources/group.rs`) puts each item in one broad
group: Materials, Fuel and batteries, Food, Medical items, Weapons,
Tools, Clothing and gear, Other items. Materials and fuel have a line for each
kind by default; the others are one line, with the full list in a tooltip. The
player can change that for each group, or pin or hide a kind. The choices are in
`starstrata.toml` (`[resources]`), never in a save. The totals stand under one
another at the right, and what is free of one is small before it. The button
with three sliders opens the menu, as R does.

## Building

There is one build window (B, `src/render/ui/build_palette/`, and
`src/app/graphics/build_palette/` for what is in it and what a pick does):
categories at the left, cards in groups in the middle, all about the one pointed
at on the right.

- **What is where, and what it says it is for, is
  `assets/defs/build_menu.ron`.** Everything that can be built must be in it
  exactly once, or the game doesn't start. A new thing that can be built needs a
  line there and nothing else. Its cost, where it goes, its power, size,
  strength and what it holds are read from its own definition, so they can't be
  out of date. Saves don't hold this file.
- **Things that do one job stand together** under a heading that says the job,
  and things that are easily mixed up say how they differ ("It adds no oxygen:
  pair it with an oxygen generator").
- **Everything in a category fits without scrolling**, at the smallest window
  too: cards get lower before they would not fit. A category that outgrows that
  should be split.
- **Makes of one thing share a card**: the windows, and the colours of cable, pipe
  and wire. A button on the card for each takes that one in hand, and the card
  keeps to it (`also` in the file).
- **Walls and windows come in shapes** (`shaped-walls.md`): a row of them under
  what the right side says, and under the badge of the tool in hand
  (`src/render/ui/shape_row.rs`). F goes to the next, R turns it.
- **Search** finds the starts of words, in names first, then in what things are
  for.

**What to build it of is asked once the place is known**, for all that is made of
metal or takes components: a table of what there is, how far off, and what it
would make of the thing (`src/render/ui/materials.rs`). It keeps to the corner
away from the place, and Enter takes what was chosen the last time.

What is planned is drawn as the real thing, bluish grey and partly see-through,
the way it will face: under the mouse, in the build window, as a blueprint, and
as a site, which gets more solid as the work goes on. Under the mouse it is red
where it can't go. An arrow head marks the side it faces. R turns it a quarter
clockwise; once round, it sits by itself again: a mining module or an outside
turret against the wall by the mouse, anything else facing south.

Someone possessed has the same window (B), at the left, with only what can go on
the tile before them, amber where they carry too little for it, and under "This
tile" what can be done to what is there. What is pointed at shows on the tile in
front of them, its front toward them until R turns it. The camera moves aside
while it is open, so the window doesn't cover them.

**Sides.** Machines, helms, rechargers and body scanners are used only from the
side they face, lockers from every side but the back, storage and beds from all
round, by the possessed and by crew. A plan with none of its sides open, for walls
or furniture, is amber, and says "Front is blocked"; it can be planned all the
same. Anything is built, mended and taken apart from any side
(`src/game/front.rs`).

## The activity log

- Closed it is one slim bar with the newest line, so it never takes the screen; open it is 680 wide and at most 560 high, or 65% of the room there is in a tall window.
- It sits bottom right: above the free camera's bar where that reaches under it, and with someone possessed above their health display and clear of the middle of the window, where they are.
- The strip before an entry says its topic, as the strip under its tab does; the colour of its time says how good or bad it is. The text is plain but for the words that matter.
- It follows the newest entry until scrolled back; then it stays put and offers a button back.
- An entry is written whole, wrapped rather than cut. Only the closed bar cuts its line short.

## The window about an item

`src/render/ui/item_window`: a large picture, what the item is and is for, and
its numbers in blocks under that. It is a quiet window like the inventory: no
glow, numbers rather than bars.

- **Blocks** (`facts.rs`): a block for each thing the kind can be (a gun,
  ammunition, armour, protection, food, medicine, wound care, blood, surgery, a
  tank, a container, fire) and what it is used for and made from. A block is
  there only when the kind has it. Everything is read from the definitions, so a
  new gun or food needs no work here; a new sort of thing needs a new block.
- **Words, not names of fields.** Every line reads as plain English, and times
  are in seconds and minutes.
- **What it is and is for** is a line in `assets/defs/item_text.ron`. Every item
  kind must have exactly one, or the game doesn't start. No numbers go there.
- **Compared** (`compare.rs`) with what someone wears in its place, or the gun
  they carry: a number given to `Block::number` says which way is better, and
  the difference stands beside it, green or red.
- A test checks that every item kind fits a 1280x720 window.

It opens over the window it was clicked in, and closing it goes back there.

Its buttons are the orders for the item (`src/app/graphics/picks.rs`): pick it
up, eat it, put it on or use it, carry it somewhere (the next click says where;
right-click or Esc stops that) and leave it alone. The selected do it, or with
nobody selected whoever is free and closest. Possessed, the same buttons are
what the person does with their own hands, in reach.

**Leave alone** keeps crew who find their own work off an item
(`src/game/left_alone.rs`): they never haul, use or eat it. An order to someone
always wins, and the mark goes when the stack is picked up.

### What lies on a tile

`src/render/ui/tile_window.rs`: a card for each stack on a tile, then those in
each container there, with how full it is; a click on a card opens the window
about the item. More than fit go on another page. In the free camera a left
click opens the item's own window when the click is on its picture, the
machine's console on a machine that has one, else this one. Possessed, or by
right click, it is the row "What is here".

Shift-click picks several things, here or in the world, for one order to all of
them: the buttons are along the window's foot, or on a small bar over the bottom
one once it is closed (`src/render/ui/pick_bar.rs`). They are shared out among
the selected.

Someone has to know what is there (`src/game/view/tile_things.rs`): on the
player's own grids everything is known; elsewhere one of their people has to see
the tile, and stand beside a container to look into it. The menu of orders
follows the same rule.
