# Water

Code: `src/game/pipes/water.rs` (water in pipes), `src/game/stocking/` (keeping
machines stocked). Numbers: `water` in `assets/defs/pipes.ron`.

- **Water runs in the same pipes as gas**, any of the five layers, kept in the
  green one by habit. A net holds so many millilitres beside its gas: a little in
  each tile of pipe, a lot in a **water tank**. All of it can be had anywhere on
  the net at once; there is no flow to work out. Risers carry it between levels.
  An open valve evens two nets out.
- **An ice melter** melts ice (from asteroids) into the pipe under or beside it
  while it has power. It holds ten pieces.
- **Crew keep it stocked:** when it has no ice left and its net is less than half
  full, someone fetches a load (`JobKind::Stock`). They do so before
  refineries are loaded, so water is not all burnt as fuel. By hand: face it with
  ice and press E.
- **What needs water** draws it from the pipe under or beside itself
  (`water::draw`).
- **Stocking is general:** `stocking::takes`, `wants` and `put` say what a kind of
  machine takes; the job, the order and the hand work for them all.
- **Taking a pipe or tank down** loses the water in it, and only that.
- **A signal sensor** can read how full the water beside it is.
