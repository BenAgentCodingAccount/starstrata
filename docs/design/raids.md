# Raids

Code: `src/game/raid/`. Numbers: `assets/defs/threats.ron`, which holds
everything that decides how hard the game is.

- **A raid** (`Raid`, saved in `Raids`) is a craft of raiders sent against one
  of the player's stations (`launch`). It is seen `from_tiles` out, and comes
  straight in at `speed`; the HOSTILES alert and the log say so.
- **The way in** (`entry.rs`): any free airlock, else any stretch of plain
  outer wall. Either needs open space straight out as wide as the craft, floor
  and good air behind, and somebody of the player's to reach from there. With
  none, no raid.
- **At a wall** they cut for `cut_ticks`, which makes an airlock of it, and
  dock there. The hole stays an airlock.
- **Docked,** they come aboard; the combat AI does the rest (`src/game/ai/`).
- **Beaten,** when none of them is left standing, their craft is the player's:
  fly it off (it has a helm), or take it apart.
- Something in the craft's way stops it at contact, as any ship. After 30
  seconds of that they give up.
