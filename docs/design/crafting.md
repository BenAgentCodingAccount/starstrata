# Crafting

Things that come out as good as what they are made of and who made them. The
code is `src/game/crafting/`, the numbers `assets/defs/crafting.ron`.

## How it works

1. **Materials** are item kinds with seven numbers from 0 to 100
   (`MaterialProps`): density, hardness, conductivity, specific heat, melting
   point, malleability and energy density. They compare materials with each
   other; they are not in physical units.
2. **Thermal mass** is worked out, not given: density × specific heat / 100.
   Specific heat is for a given mass, so plastic has a lot of it and still
   soaks up little.
3. **A product** has stats, each a formula: two to four inputs with weights
   that add up to 10000. An input can count for being low (a light chassis).
   Several materials are mixed by count first.
4. **Craft skill** is the level, in the recipe's skill, of the best of those
   working at the fabricator when the run is done. How far it shows goes by
   malleability: 40% of it in what can't be shaped, all of it at 100.
5. **The result** is a `VariantRecord` (kind, main material, stats from 0 to
   1000), kept once in `ItemVariants` and called by its `VariantId`.
   `Item::variant` is that number, `None` for the plain item of its kind.

All of it is whole numbers, worked out once, in `crafting::make`. Reading a
stat afterwards is a lookup.

## Rules

- Two stacks are the same thing when kind and variant are (`Item::is_same`).
  Whatever merges stacks goes by it, and whatever keeps items as something
  other than entities must keep the variant too (`Fabricating::loaded`).
- Variants are never taken out, so a number always means the same. Skill has
  eleven levels, so there are at most eleven for each recipe while materials
  are the same everywhere.
- A product has one recipe for each material it can be mostly made of, and is
  named for it ("Titanium Chassis"). Keeping some in stock counts those only.
- `materials.ron` and `MaterialId` are something else: the makes of a tile.

## What is not there yet

- **Nothing takes components**, and no stat does anything: they are what
  modular machines and guns are to be made of. Such a thing works out its own
  numbers when it is made or a part is swapped, and keeps them.
- **Minerals that differ by site.** `VariantRecord::mineral` gives a material
  numbers of its own, which `crafting::props_of` reads before its kind's, and a
  fabricator takes and gives back. Before mining makes any, a refinery has to
  carry them from ore to metal (`Refining` keeps only a kind and a count).
- **A trader** keeps goods by kind: a component sold and bought back is plain,
  with no stats.
- **Weight and worth** are a kind's: a titanium chassis has a higher Lightness
  but weighs the same to carry.
