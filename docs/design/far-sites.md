# Places nobody is at

**Not built.** This is the maintainer's idea for later; plan the details with
them before starting.

Today a place made when a ship first arrives (`src/game/sector/places/`) stays
loaded and is simulated tile by tile for the rest of the game, so each site
visited makes every tick and every save a little larger.

## The idea

A place with none of the player's people or ships is no longer simulated in
full. Coded formulas, deterministic as all else, work out what it does:

- **What it has** is boiled down to a few numbers: the air on the grid, how many
  people, how many of each machine, how much of each resource.
- **What it does** follows from those: food eaten, crops grown, fuel and other
  supplies burnt, for the ticks that have passed.
- **Coming back** (or trading with it) turns the numbers into a real place
  again: that many more crops in store, one more person, an empty tank.

So a farm goes on farming, and a place can prosper, run out or fail while nobody
looks, without its air, trays and people being simulated.

## To decide

- One general function over what a place has, or a formula for each class of
  place (farm, outpost, wreck).
- Which places matter enough for it; an empty wreck may only need to be put away.
- When a place is put away and when it is made again, and how what lies where is
  kept.
- The save format of a place put away.
