# Art prompt: Starstrata sprite set v3 additions (roof, wall fixtures, gear, medical)

Give everything below the line to the art agent as-is. It adds to sprite set
v2 (`docs/art/gemini-art-prompt.md`); it doesn't redraw anything already
there. Section A is what the game needs now, B is for features in progress,
and C is for the medical system coming next.

---

You are adding sprites to **Starstrata**, a top-down space-station simulation game in the vein of Dwarf Fortress and Space Station 13, drawn as pixel art. An existing set of about 160 sprites defines the look. Match it exactly, so the new files sit beside the old ones as if one artist drew them all. Deliver exactly the files listed, with exactly these names, paths and pixel sizes: the game loads them by path and size.

## Style (identical to the existing set)

- **Look.** Top-down pixel art with a slight 3/4 tilt: the front (south) faces of objects show, and walls show their south face. Shapes are chunky and readable. Entities, objects and items have a 1 px near-black outline (`#0C0C14`). Light comes from the top-left, with flat shading of 2–4 tones per material.
- **Tone.** Realistic, serious and professional: believable industrial materials (brushed and painted metal, rubber, glass, worn decking, fabric), proportions close to real people and equipment, subtle wear and grime. No cartoon exaggeration, cute proportions or saturated toy colours.
- **Colour.** Keep the existing hue families: slate walls, cream deck floors, orange doors, red airlocks, blue machines, olive storage, hazard-yellow cables, a cyan player accent, engineer blue, quartermaster orange, and a white-and-green medic. Existing palette: `#0C0C14 #1E1E2E #28283C #3A3A54 #55557A #9C9686 #C4BEAD #DCD7C8 #EFEBDF #7A4212 #B5651D #FFB43C #E8C9A0 #7A2219 #C0392B #F1948A #F1C40F #A68A12 #1B4F72 #2E86C1 #50C8FF #4E4006 #7D6608 #B0952A #3EECD6 #C8FFF6 #E6B08A #B97A55 #4A2E1C #5C6378 #828AA0 #2F7A3A #5CBF4E`.
  - Medical colours may add shades in these families: medical white, cross green `#2F7A3A`/`#5CBF4E`, blood red `#7A2219`/`#C0392B`, burn orange, toxin green, oxygen blue, a violet and a black.
  - At most 96 colours in total, old and new. List every **new** colour in `PALETTE_ADDITIONS.txt`, one `#RRGGBB  description` per line.
- **Consistency.** One light source, one outline rule and one level of detail across every file, matching the existing set.

## Format (every file)

- **File:** PNG, 8-bit RGBA, sRGB. No embedded colour profile, no metadata, no animation.
- **Pixels:** hard pixels only. No anti-aliasing, no blur, no soft glows: a light's glow is drawn by the game's lighting, not the sprite.
- **Alpha:** 0 or 255 only, never partial. Tiles (`tiles/...`) are fully opaque. Everything else has a transparent background.
- **Sizes are exact:**
  - 1 tile = **32×32 px**.
  - Characters and anything drawn over a character are **32×48 px**, with feet on the bottom pixel row, centred.
  - Floor items are drawn on a **32×32** canvas. The object is about 16–24 px across, centred horizontally, and rests on the bottom quarter.
- **Item sprites double as inventory icons.** Each must read clearly at 1× on its own, so similar items need different silhouettes or colours.

## Headings (facings), the same rule as the existing set

`_s` faces south, toward the viewer (front view), and is the default. `_n` faces north (back view). `_e` faces east (side view, looking right). The game draws west by mirroring `_e`, so **do not draw `_w`** unless a file below asks for one. Every heading of one thing matches exactly in size, outline, palette and base footprint.

---

## A. Needed now

### A1. Roof (1 file, 32×32, opaque, seamless)

| File | Content |
|---|---|
| `tiles/roof.png` | The roof of an enclosed room on the level **below** the viewer, seen from above through an open hole or space. Dark slate hull plating, darker and cooler than the deck floor, so it reads as "far below, closed in". Sparse detail: panel seams, a rivet line, one small maintenance hatch or vent in a corner. It must tile seamlessly with copies of itself on all four sides, and the hatch must not make a visible grid when repeated (keep it small and off-centre). |

### A2. Roof edges (15 files, 32×32, transparent overlays): `tiles/roof_edge/roof_edge_<mask>.png`

Drawn on top of a roof tile wherever it borders something that isn't roof, so a room seen from above shows its outline. Use the same 15 masks and names as the existing open-space ledges:

- one edge: `n`, `e`, `s`, `w`;
- two edges: `ne`, `es`, `sw`, `nw`, `ns`, `ew`;
- three edges: `nes`, `esw`, `nsw`, `new`;
- all four: `nesw`.

Each letter is an edge of the tile that borders non-roof.

- Draw a 3–4 px raised parapet lip along each named edge (lighter top face, darker inner shadow). Everything else stays transparent.
- Lips meet cleanly at corners.

### A3. Wall lights (wall-mounted light fixtures): `entities/fixtures/`, 32×32, transparent

A light fixture hangs on one side of a wall and lights the floor in front of it. It **doesn't fill a tile**: it's drawn on the floor tile in front of the wall, hugging the edge of the canvas where the wall is. Two kinds, as in Space Station 13:

- **`wall_light`**: a long fluorescent **tube** fixture, a white/pale-cyan tube in a slim slate housing, about 22–26 px long.
- **`wall_light_small`**: a small round **bulb** fixture, a warm-yellow bulb under a caged dome, about 8–10 px across.

Each comes in four states and three headings. The heading is the direction the light **shines**, so the wall is on the opposite side:

| Heading | Wall is | Where on the 32×32 canvas | What shows |
|---|---|---|---|
| `_s` | north of the tile | hugging the **top** edge (rows 0–9) | the fixture's front face, fully visible (the most common view) |
| `_n` | south of the tile | hugging the **bottom** edge (rows 26–31) | seen from behind and above: a thin housing strip with the light only peeking out, since it faces away from the viewer |
| `_e` | west of the tile | hugging the **left** edge (columns 0–7) | the side view, light toward the right; the game mirrors it for west |

States (the suffix comes before the heading, as with `machine_off_s`):

- *(no state)*: **on**: the tube or bulb drawn bright (`#EFEBDF`/`#C8FFF6` for the tube, `#FFB43C`/`#F1C40F` for the bulb), with no glow outside the fixture;
- `_off`: unpowered or switched off: the same fixture, tube or bulb dull grey;
- `_broken`: cracked or shattered tube or bulb, glass shards, dark;
- `_empty`: housing only, no tube or bulb fitted.

The game already uses `wall_light` and `wall_light_off` (simple placeholders are in the repository now: replace them, keeping their names). The other states and `wall_light_small` are for later.

Files (2 kinds × 4 states × 3 headings = **24**):
`entities/fixtures/wall_light_{s,n,e}.png`, `wall_light_off_{s,n,e}.png`, `wall_light_broken_{s,n,e}.png`, `wall_light_empty_{s,n,e}.png`, and the same 12 for `wall_light_small`.

Items for fitting lights (5 files, `entities/items/`, 32×32): `light_tube.png` (a single fluorescent tube lying flat), `light_bulb.png` (a single bulb), `light_tube_box.png` (a cardboard box of tubes, the ends visible), `light_bulb_box.png`, `light_fixture_frame.png` (an empty folded wall-mount frame, the construction item).

### A4. Containers you can open (`entities/items/` 32×32, plus one tile)

| File | Content |
|---|---|
| `entities/items/box.png` | A closed brown cardboard supply box with tape and a stencilled label |
| `entities/items/box_open.png` | The same box with its flaps open, something visible inside |
| `entities/items/backpack.png` | A grey-blue backpack lying on the floor |
| `entities/items/toolbelt.png` | A brown/olive toolbelt with pouches, coiled on the floor |
| `tiles/storage_open.png` | The existing olive storage shelving (`tiles/storage.png`) with its front doors or shutter open and boxes visible. Opaque, seamless like `storage.png`, same palette |

### A5. Clothing and gear items on the floor (`entities/items/`, 32×32)

These items exist in the game with no picture yet: `grey_jumpsuit`, `engineering_jumpsuit` (blue with hazard-yellow trim), `cargo_jumpsuit` (orange-brown), `armour_vest` (dark slate plate carrier), `meson_goggles` (green-lensed goggles), `headset` (radio headset), `hard_hat` (yellow), `work_boots` (pair), `tie` (red), `id_card` (a station ID, different from the existing keycard: a photo and a blue stripe), `leg_cuffs`.

Folded clothing should read as folded fabric, not as a person shape.

### A6. Worn gear on the body (`entities/worn/<name>_{s,n,e}.png`, 32×48, transparent)

The game builds a character by stacking layers on a body in this order: body, jumpsuit, ID, gloves, shoes, ears, suit, glasses, belt, suit storage, neck, back, hair, mask, head, handcuffs, legcuffs, hands.

- Each worn sprite is **only that item**, drawn exactly where it sits on a standard human body in the same pose and footprint as the existing `entities/crew_{s,n,e}.png`. Everything else is transparent.
- Each must line up pixel-exactly with the body below (see A7).
- Facing north, a backpack shows its full back and covers the body; facing south, only its straps show over the shoulders.

Files (3 headings each, **57** files), `entities/worn/`:
`grey_jumpsuit`, `engineering_jumpsuit`, `cargo_jumpsuit`, `armour_vest`, `insulated_gloves`, `meson_goggles`, `headset`, `gas_mask`, `hard_hat`, `work_boots`, `tie`, `id_card` (clipped at the chest), `toolbelt`, `backpack`, `oxygen_tank` (worn on the back), `handcuffs` (wrists together in front), `leg_cuffs` (ankles), `eva_suit` (a bulky white-and-orange pressure suit covering the whole body below the neck, with a chest control box and hose ports), `eva_helmet` (a rounded helmet with a dark tinted visor, sealing at the neck ring).

Also the EVA suit as a loose item: `entities/items/eva_suit.png` (32×32, folded or hung on a frame). `entities/items/eva_helmet.png` exists already; match its colours.

### A7. Bodies and hair for layered characters (`entities/body/`, 32×48, transparent)

| Files | Content |
|---|---|
| `entities/body/human_{light,tan,brown,dark}_{s,n,e}.png` (12) | A bare human body in plain dark grey underwear, the same pose and footprint as the existing crew sprites, four skin tones (from `#E6B08A` to `#4A2E1C`), no hair |
| `entities/body/hair_{short,buzz,long,ponytail,bald_beard}_{s,n,e}.png` (15) | The hair layer only, drawn in neutral mid-grey `#828AA0` tones (the game may tint it), sitting exactly on the body's head |

### A8. Held items (`entities/held/<name>_{l,r}_{s,n,e}.png`, 32×48, transparent)

An item in a hand, drawn where that hand is on the standard body, 6 files per item. `_l_` is the character's **left** hand, which is on the screen's right when facing south, and `_r_` is their right hand. Facing north the hands are swapped on screen and partly hidden by the body; facing east the far hand is mostly hidden.

Draw these items (**60** files): `wrench`, `screwdriver`, `crowbar`, `flashlight` (beam not drawn), `toolbox`, `welding_tool`, `multitool`, `extinguisher`, `medkit`, `health_analyzer`.

---

## B. Wall-mounted station equipment (soon; same wall-mount rules as A3)

All in `entities/fixtures/`, 32×32, transparent. Each comes in `_s`, `_n` and `_e`, hugs the canvas edge on the wall's side exactly as in A3, and is drawn small enough to leave the floor tile walkable (at most 10 px deep from the edge):

- **`apc`**: area power controller, a grey box with a status screen. States: *(none)* = green screen, `_off` = dark screen, `_alarm` = red screen (**9** files).
- **`air_alarm`**: a small panel with a status light. States: *(none)* = green, `_warn` = amber, `_alarm` = red (**9** files).
- **`fire_alarm`**: a red pull box. States: *(none)*, `_active` (flashing frame drawn lit) (**6** files).
- **`intercom`**: a station intercom grille (**3** files).
- **`nanomed`**: a wall-mounted medical vending cabinet, white with a green cross. States: *(none)*, `_off` (**6** files).
- **`extinguisher_cabinet`**: a red cabinet with a glass front. States: *(none)* (full), `_empty` (**6** files).

---

## C. Medical system (next; copy /tg/station Space Station 13's medical set in spirit, original drawings)

### C1. Medkits and medical supplies (`entities/items/`, 32×32)

Each medkit is the same box shape in a different colour, plus a matching open variant (`_open`: the lid up, supplies inside).

- **Medkits** (16 files):
  - `medkit_first_aid` (white, red cross)
  - `medkit_brute` (red-brown, a bandage symbol)
  - `medkit_burn` (orange, a flame symbol)
  - `medkit_toxin` (green, a skull symbol)
  - `medkit_oxygen` (blue, a lung symbol)
  - `medkit_advanced` (black with a gold cross)
  - `medkit_surgical` (slate grey, a scalpel symbol)
  - `medkit_emergency` (a small yellow pouch)
  - each with its `_open` variant.
- **Wound care:** `gauze` (rolled), `gauze_stack` (several rolls), `bruise_pack`, `ointment` (tube), `burn_mesh` (regenerative mesh sheet), `suture` (curved needle and thread pack), `splint`, `medical_tape`.
- **Pills and drugs:**
  - `pill_red`, `pill_blue`, `pill_white`, `pill_yellow`, `pill_green` (a single pill each);
  - `pill_bottle_{red,blue,white,yellow,green}` (the label colour differs; the existing `pill_bottle.png` stays as the generic one);
  - `patch_brute` (red), `patch_burn` (orange) (skin patches).
- **Injectors and fluids:**
  - `syringe_empty`, `syringe_red`, `syringe_green`, `syringe_blue` (filled; the existing `syringe.png` stays as the generic one);
  - `medipen` (a yellow epinephrine autoinjector), `hypospray` (a sleek blue-white injector);
  - `dropper`, `vial_{red,green,blue}`;
  - `blood_pack` (a red IV bag), `saline_pack` (a clear IV bag), `blood_pack_empty`.
- **Diagnostics:** `health_analyzer` (a handheld scanner with a green screen), `stethoscope`, `penlight`, `thermometer`.
- **Surgical tools:** `scalpel`, `hemostat`, `retractor`, `cautery`, `surgical_drill`, `circular_saw`, `bonesetter`, `bone_gel`, `surgical_drapes`, `surgical_tray` (a tray with tools on it).
- **Other:** `defibrillator` (a yellow unit with paddles stowed), `defibrillator_paddles`, `body_bag` (folded), `roller_bed_folded`, `straitjacket`, `medical_belt` (a white belt with pouches), `medical_backpack` (white with a green cross), `medical_duffel`.
- **Clothing on the floor:** `scrubs_{green,blue,purple}`, `lab_coat`, `paramedic_jacket` (dark blue with reflective stripes), `surgical_mask`, `surgical_cap`, `nitrile_gloves` (light blue), `medical_hud` (glasses with a blue lens).

### C2. Worn medical gear (`entities/worn/`, 32×48, `_s`, `_n` and `_e` each, as in A6)

`scrubs_green`, `scrubs_blue`, `scrubs_purple`, `lab_coat` (outer suit, open front), `paramedic_jacket`, `surgical_mask` (mask slot), `surgical_cap` (head), `nitrile_gloves`, `medical_hud` (glasses), `stethoscope` (around the neck), `medical_belt`, `medical_backpack`, `defibrillator` (worn on the back, paddle cable visible), `straitjacket` (outer suit, arms bound).

### C3. Medical furniture and machines

| Files | Size | Content |
|---|---|---|
| `tiles/operating_table_{s,n,e}.png` | 32×32 opaque, floor background | A surgical table; the head end points away from the heading |
| `tiles/medical_bed_{s,n,e}.png` | 32×32 opaque | A hospital bed with white sheets and side rails |
| `tiles/stasis_bed_{s,n,e}.png` and `_off` | 32×32 opaque | A bed under a cyan stasis field frame; `_off` without the field (6 files) |
| `tiles/sleeper_{s,n,e}.png` and `_occupied` | 32×32 opaque | A glass-lidded medical pod, its control side toward the heading; `_occupied` shows a dim figure inside (6 files) |
| `tiles/chem_dispenser_{s,n,e}.png` | 32×32 opaque | A chemical dispenser machine with a nozzle and a beaker slot |
| `tiles/chem_master_{s,n,e}.png` | 32×32 opaque | A pill and bottle press machine |
| `tiles/body_scanner_{s,n,e}.png` | 32×32 opaque | A medical scanner bed with an overhead arc |
| `tiles/morgue_{s,n,e}.png` and `_open` | 32×32 opaque | A morgue drawer unit; `_open` with the tray pulled out (6 files) |
| `entities/objects/iv_stand.png` | 32×48 transparent | A wheeled IV pole with an empty hook |
| `entities/objects/iv_stand_blood.png`, `iv_stand_saline.png` | 32×48 transparent | The same pole with a bag hung |
| `entities/objects/roller_bed_{s,n,e}.png` | 32×32 transparent | A deployed wheeled stretcher |
| `entities/objects/wheelchair_{s,n,e}.png` | 32×32 transparent | An empty wheelchair, its seat facing the heading |
| `entities/objects/body_bag_closed.png`, `body_bag_open.png` | 32×32 transparent | A deployed body bag lying on the floor |

### C4. Injuries and states on characters (32×48, transparent overlays, `_s`, `_n` and `_e`)

- **Wounds:** `entities/damage/brute_{1,2,3}_{s,n,e}.png` (bruising and cuts, worsening by stage), `entities/damage/burn_{1,2,3}_{s,n,e}.png` (scorching, worsening), and `entities/damage/bandaged_{s,n,e}.png` (gauze wraps on the limbs and torso). Each is only marks on the body's silhouette, transparent elsewhere, lined up with A7's body (**21** files).
- **Lying down:** `entities/body/human_{light,tan,brown,dark}_down.png` (4 files) and `entities/crew_down.png` (generic dressed crew, 1 file).
  - **48×32**: a character lying on their back on the floor, head to the left; the game mirrors it.
  - Same scale as the standing sprites, with the body's lowest pixel on the bottom row.

### C5. Floor decals (`entities/decals/`, 32×32, transparent)

- **Blood** (11 files):
  - `blood_splat_{1,2,3,4}` (varied splatters, not touching the canvas edges);
  - `blood_drips_{1,2}` (a few small drops);
  - `blood_trail_{ns,ew}` (a smear crossing the tile, touching both opposite edges at the same rows or columns so trails join);
  - `blood_footprints_{s,n,e}` (two bloody bootprints, toes pointing to the heading).
- **Other** (2 files): `vomit`, `chem_spill` (a green puddle).

---

## Also deliver

- `PALETTE_ADDITIONS.txt`: every new colour, one `#RRGGBB  description` per line.
- `preview.png`: every new sprite at 4× nearest-neighbour, labelled with its path. Include:
  - **(1)** a mock room with wall lights on all four walls (`_s` top, `_n` bottom, `_e` left, mirrored `_e` right) in each state, plus an APC and a NanoMed;
  - **(2)** a roof area with its edge overlays forming an L-shaped room outline;
  - **(3)** one body dressed by stacking A6 layers in the order given, in all 3 headings, beside the existing `crew_engineer` sprites to prove they line up;
  - **(4)** each `_e` beside its mirror.

## Checklist before delivering

- [ ] Names, paths and sizes exactly as listed; nothing extra; no `_w` files.
- [ ] Alpha only 0 or 255. Tiles fully opaque; everything else has a transparent background.
- [ ] `roof.png` and `storage_open.png` tile seamlessly; roof edge lips meet at corners.
- [ ] Wall fixtures hug the correct canvas edge for their heading and stay within 10 px of it.
- [ ] Worn, held, damage and hair layers line up pixel-exactly with the body in every heading.
- [ ] Every heading of one thing shares size, footprint and palette.
- [ ] Items are recognisable at 1× as inventory icons, and medkit colours are clearly distinct.
