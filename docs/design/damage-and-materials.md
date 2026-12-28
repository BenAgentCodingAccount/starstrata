# Damaged structures and materials

Windows that crack and break under gunfire, machines that break down, and one window or wall in many materials. Settled with the maintainer on 2026-12-20, except the lines marked *(default)*, which are this document's own choices and can be changed. It builds on the damage rule in `projectiles.md` (decision 11). All five steps are built.

## Decisions

1. **Strength.** A plain window breaks on the 5th pistol shot (it was the 3rd). Plain walls stay proof against pistols.
2. **Damage shows** in three stages, light, medium and heavy, as see-through overlays on the tile. Three sets: glass (windows), structure (walls, doors, airlocks) and machine. Furniture uses the machine set *(default)*. Any damage at all shows the light stage; medium starts at 40 percent lost and heavy at 70 *(default)*, so five pistol shots on a window show light, medium, medium, heavy, broken.
3. **A broken window** stays on its tile as an empty frame with jagged glass. Air and shots go through it, so it is a breach. The player can walk through it. Nothing else can be built there until it is repaired or removed. Crossing takes longer than open floor, and crew path around it unless it is the only way *(default)*.
4. **A broken machine** stays too: it does nothing, draws no power, holds nothing and blocks building until repaired or removed. It remembers which machine it was. What was stored in it falls out on the floor, and it still blocks whatever the whole machine blocked *(default)*.
5. **Walls, doors and furniture** still break down to floor and scrap.
6. **Glass shards** are a new item: they fall when a window breaks, stack, and go in backpacks. *(default)* A window leaves 2.
   - Picking one up, or taking one into a hand, without gloves cuts that hand.
   - Stepping on one without shoes, where there is gravity, cuts a foot. Once per step onto the tile, not while standing there. Crew are cut by the same rule.
   - A cut is a little brute damage with a bleed, through the same hit rule as everything else.
   - The item's definition carries throwing and melee numbers (including the chance to cut the user's own bare hand), ready for those systems. Melee reads its own (`src/game/melee/`); nothing reads throwing yet.
7. **Materials.** There is one Window and one Wall, each made of a material from a new `assets/defs/materials.ron`. A material sets the name, toughness, build cost and look. A new variant is one line of data and needs no art.
8. **Colour.** A material tints the glass and the frame separately and sets how see-through the glass is. The overlays are shared by every material.
9. **First material:** the reinforced window, darker blue-grey glass that pistol rounds never hurt. Heavier weapons can break it later. Its build menu entry is its own line, beside Window *(default)*.
10. **Repair.** Right click, Repair: a timed job with the building system, for the player only at first. It costs part of what the thing was built from, more for worse damage, and nearly a full rebuild for a broken window or machine. No tool needed.

## Build order

One PR each:

1. Materials (built): `materials.ron`, a material per tile kept in saves (`TileMap::material`; a plain tile has none and keeps its kind's own numbers), reinforced windows in the build menu, the look window's names.
2. Drawing (built, with the batch-5 art): the glass pane, each material's colours, the damage overlays (`TileCoat`, over a tile's own picture) and how damaged a thing is in its name.
3. Breaking (built): `BrokenWindow` and `BrokenMachine`, the kinds a window and a machine (Machine, Helm, Sleeper, Body scanner, Recharger) leave (`wreck` in `tiles.ron`), and what each was (`TileMap::wreck`). Taking one away gives back its `salvage`, less than it cost *(default)*. A floor lamp breaks down like furniture, and the Storage unit still never breaks *(default)*.
4. Glass shards and their cuts (built): `sharp` in `items.ron`, the rule in `medical/cuts.rs`. A cut is 5 brute and a small bleed that clots by itself *(default)*.
5. Repair (built): a `Repair` site (`game/repair.rs`). A broken thing costs what it was built from less its salvage, a damaged one 25, 50 or 75 percent of that by stage (`repair.ron`), at least one item *(default)*. A broken plain window has no salvage, a reinforced one 1 steel *(default)*.

## Later

A material that blocks light (tinted glass); melting shards into glass sheets, and windows costing glass; an improvised spear; throwing; reinforced walls, plasma and tinted glass; crew repairing things; weapons that break reinforced glass.
