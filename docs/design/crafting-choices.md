# Choosing what things are made of

The redesign of making and building things, settled with the maintainer on
2026-12-27. [crafting.md](crafting.md) says how the formulas and the code work;
this says what the player chooses and where. Lines marked *(default)* are this
document's own choices and can be changed. What is built is listed at the end.

The model is Star Wars Galaxies before its Combat Upgrade: a recipe there has
slots, each asking for a class of resource; stats are weighted sums of what
went in; the material sets the best a thing can be, and the crafter's skill how
much of it is reached.

## Decisions

1. **One recipe per item.** There is one Chassis, not a steel, a titanium and an
   alloy one. Its material is chosen.
2. **A recipe has named slots.** Each asks for an amount of something: a material
   by its numbers ("Frame: 4 of hardness 45 or more"), a component, or one
   exact thing (ice, plastic for gauze, everything in food and medicine).
3. **By numbers.** Any material that meets a slot's numbers fits it. What does not
   fit is listed below, grey, with the reason.
4. **Weights by slot.** A stat says how much each property of each slot counts,
   adding up to 100%. The board's conductivity comes from its traces alone, not
   thinned out by the plastic under them.
5. **One kind in a slot.** A slot is filled from one kind of one grade. For a row
   of walls this holds for each wall.
6. **Materials.** Copper, aluminium, tungsten and quartz join steel, titanium,
   alloy, flux, plastic and glass, each with an ore.
7. **Grades 1 to 10**, for metals and crops alike, shown with a word (1-2 poor,
   3-4 plain, 5-6 normal, 7-8 good, 9-10 superb *(default)*). The vein sets the
   grade and refining keeps it. A grade does not change a material's numbers, so
   what fits where never changes; it moves the ceiling of what is made.
8. **The ceiling and the reach.** Materials and grade set the best a thing can
   be. The maker's skill decides how much of it they get. No luck. The preview
   shows both.
9. **The maker** is the most skilled available person by default, and only they
   make it. "Anyone" can be chosen, and shows a range.
10. **Everything built asks** for its materials, walls and tables too. The picker
    opens after placing, as distances are measured from the place. A dragged row
    asks once. The last choice is selected already, so Enter accepts it.
11. **What is chosen is reserved.** If it is lost anyway, the job waits, warns, and
    offers to choose again. Crew never put in something not chosen.
12. **The table** has a row for each different version: how many, how far to the
    nearest, and the stats that matter here, best in green and worst in red.
    Column headers sort. The result below follows the pointer.
13. **A missing part can be ordered from the picker**: rows for what could be made,
    with the stats it would have. Choosing one queues it at the nearest
    fabricator and the site waits for it.
14. **Components are required** by the refinery, battery bank, laser turret and
    reactor. Everything else keeps Machine Parts.
15. **Plain things differ too.** Hardness is a wall's strength, melting point how
    it stands fire, density what it adds to a ship, and its metal tints it.
16. **Change parts** on a standing machine opens the same picker, what is fitted
    as the first row. The old part goes back into stock.
17. **Lists** (resources, stockpiles) keep one line for each material, which opens
    into its grades. A stockpile can be told which grades it takes. Trade lists
    grades apart, as prices differ.
18. **Possessed or not**, all of it works the same.

## The fabricator's window

Items on the left with a search box; the chosen item's slots and the table for
the slot in the middle; the result, the maker, the amount and Add on the right;
the queue along the bottom, full width.

- **The queue** always shows five lines, then scrolls. A line has its place, name,
  what it is made of, minus, a number to type in, plus, arrows up and down, and
  a red cross.
- **A line that can't be made now** turns amber and says why. The fabricator goes
  on with the next it can make, and comes back.
- **Kept in stock:** an order nobody is there to choose for has a ranked list of
  the materials it may use. It never touches one not on the list.

## Modular

Food, plants and medicine come later and use the same machinery
([ingredients.md](ingredients.md)). So properties belong to a *family* of
ingredients in the defs, not to metals; slots, weights by slot, grades, ceiling
and reach, variants, the table and the preview know nothing of which family.

## Built so far

- **Materials and grades.** Copper, aluminium, tungsten and quartz with their
  ores; grades in `src/game/crafting/grade.rs` (numbers in `crafting.ron`
  `grades`), set by the rock (`src/game/mining/vein.rs`), kept by refining,
  told apart on stacks, in trade and in the resource readout. Stockpiles do not
  choose by grade yet.

- **Slots.** One recipe for each item, with slots that ask by numbers, for a
  component or for an exact thing (`src/game/defs/recipe_slots.rs`). Formulas
  say which slot each number is of. Material and grade set the ceiling, the
  maker's level how much of it is reached (`least_reach`).
- **The fabricator's window** (`src/render/ui/fabricator/`), with orders, makers,
  the queue and ranked lists (`src/game/fabricator/order.rs`). The table
  (`src/render/ui/choice_table.rs`, `src/game/view/choices.rs`) knows nothing of
  fabricators, for the build prompt to use. Rows for what could be made come
  with that.

- **What is built remembers what it is made of** (`src/game/building.rs`,
  `src/game/world/tile_made.rs`): hardness makes it stronger, melting point
  stands more fire, density weighs on a ship, and it has the metal's colour. The
  very same metal comes back when it is taken down. Only what is not plain steel
  is kept in a save.
- **The build prompt** (`src/app/graphics/screens/materials.rs`,
  `src/render/ui/materials.rs`, `src/game/view/build_choices.rs`), after placing,
  for the free camera and the possessed. What is chosen is set aside
  (`src/game/blueprint/needs.rs`); if it is lost, the plan waits, NO MATERIALS
  shows, and right-clicking the plan asks again. Refineries, battery banks, laser
  turrets and reactors take their components.

- **A missing part made to order.** Under a component, the prompt lists one row
  for each material it could be made of now (`add_makeable` in
  `src/game/view/build_choices.rs`), with the numbers it would come out with
  from the best maker at the nearest fabricator. Choosing one queues it there
  (`GameEngine::plan_made`); the plan waits for it and takes the very one that
  was made. The order names its plan (`Order::plan`) and goes when the plan does.
- **Changing parts of a machine that stands** is a job like any other
  (`SiteAction::Refit`), with the same prompt: right-click the machine, or press
  CHANGE PARTS in its window, possessed or not. The part in it is the first
  row. Only what is changed is fetched and fitted; the old part is put down
  beside the machine. The machine stands still while someone works on it.

Still to come, when wanted: stockpiles that choose by grade.
