# Crafting

Things that come out as good as what they are made of and who made them. The
code is `src/game/crafting/`, the numbers `assets/defs/crafting.ron`.
What the player chooses, and the redesign under way, is in
[crafting-choices.md](crafting-choices.md); food, plants and medicine as
ingredients in [ingredients.md](ingredients.md).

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

## Parts in machines

A refinery, battery bank, laser turret and reactor have sockets for better
parts (`machines` in `crafting.ron`; `src/game/crafting/parts.rs`). A machine
is built as before, of plain sheets, and is plain: parts are an upgrade.

- **Fitting.** One is fitted into the machine, or into its building site before
  it is done: right-click it, "Fit a part...", and someone fetches it; or by
  hand, facing it, as someone possessed. What was in the socket comes out.
- **Planned with it.** The build window's details list the sockets under "Better
  parts": none, the best there is, or only of one material (`PartWish`). A plan
  keeps them (`Blueprint::parts`), and crew bring them and wait for them like any
  other material. None is asked for to begin with, as a plan would otherwise use
  up components wanted for something else. Someone possessed fits the best of
  what they carry as they place it.
- **What a part does** is an effect of one of its stats: `low` thousandths of
  the machine's own number at 0, `high` at 1000. A poor part can make a machine
  worse. A plain part (one with no stats) does nothing.
- **Worked out once.** `recompute_machine_stats` works all of it out into the
  machine's `StatOverrides` when a part goes in or out and when it is built;
  the systems only read that. A save keeps both the parts and what they do.
- **None is lost.** Taken down or fallen, a machine leaves the very parts that
  were in it. A wreck keeps them until it is mended or cleared.

To add a machine: a line in `machines`, and its system reading the `Stat`
through `StatOverrides::scaled`.

## Guns and gear

A pistol, shotgun, rifle and laser rifle are made of components, a weapon cell
round a capacitor, and an armour vest and helmet of plates (`gear` in
`crafting.ron`; `src/game/crafting/gear.rs`).

- **What counts** is how good each component is, and how good the thing is
  itself: its own stats go by what its components are mostly made of, and by
  its maker. Together they make damage, range, spread, weight, shots held and
  what armour stops.
- **Worked out once**, as it is made, into multipliers kept in its variant
  (`VariantRecord::sets`). Shooting, being hit and carrying look one number up
  (`gear::mult`). What traders, raiders and outfits have is plain: just what
  `items.ron` says. So is a gun of bought components, which say nothing of how
  good they are.
- **A gun is named for its chassis**: "Titanium Rifle". Its cell or magazine
  stays the one that went in (`GunLoad::clip`).
- **Which component goes in**: the best of the kind there is, or, clicked in
  the fabricator's window, the best of one material (`Fabricating::chosen`).
  Best is what the thing being made gets most from (`parts::worth`).

## Where it shows

All words and numbers come from `src/game/view/crafting.rs`, which reads the same
definitions as the formulas, so what is shown is what is worked out.

- **The mouse on a component or product** in the fabricator's window, or on a part
  in the build window, says how each stat comes about and what it does there
  (`craft_tip.rs`). A click on a name opens the item window on that kind.
- **The item window** gives the same with this one's numbers, and what a
  component does in each machine and gun.
- **A machine** looked at closely tells the numbers of its parts; its console
  only words like "sturdy". That is `Seen::{Closely, Glance}`, the place to hook
  in how much someone can tell by looking.

## What is not there yet

- **Parts in guns** can't be swapped: a gun keeps what its parts come to, not
  the parts. `InstalledParts` could go on its entity as it does on a reactor's.
- **Minerals that differ by site.** `VariantRecord::mineral` gives a material
  numbers of its own, which `crafting::props_of` reads before its kind's, and a
  fabricator takes and gives back. Before mining makes any, a refinery has to
  carry them from ore to metal (`Refining` keeps only a kind and a count).
- **A trader** keeps goods by kind: a component sold and bought back is plain,
  with no stats.
- **Worth** is a kind's, and so is a component's weight: a titanium chassis has
  a higher Lightness but weighs the same to carry.
