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
- **In suits** (`EntryMode::EvaBoard`, `eva.rs`), `eva_board_percent` of raids:
  the craft waits `eva_standoff_tiles` straight out of the way in. They wear an
  EVA suit, helmet and a full tank on the suit, leave one by one through its
  airlock, and push off at the speed anyone does. The hull catches them.
  - They use no thrusters, but for one who missed: past the nearest they came
    and still adrift, they arm them and steer back.
  - At an airlock each goes in as they arrive, cycling it. At a wall they hold
    on outside until all are over, then cut.
  - To leave they gather inside the way in, and the craft comes and docks there
    (`Stage::Fetching`). If it can't, it stays and is the player's.
  - Where nobody can hold on by the way in, they dock instead.
- **Docked,** they come aboard to do what they came for (`Aim`, `crew.rs`).
  The combat AI does the shooting (`src/game/ai/`).
  - **Robbers** go for the stacks worth most (`value` in `items.ron`), less the
    farther off, `loot_stacks` each, into their backpacks. They leave the
    unarmed be, and shoot whoever is armed. They go when all have enough, or
    when half of them are down.
  - **Killers** shoot everyone, and go when nobody aboard is left standing, or
    three in four of them are down.
- **Leaving,** after `stay_ticks` at the latest, they walk back to the craft; it
  waits a minute at the most, undocks and is gone, with all in it. Whoever is
  left behind fights on.
- **Beaten,** when none of them is left standing, their craft is the player's:
  fly it off (it has a helm), or take it apart.
- Something in the craft's way stops it at contact, as any ship. After 30
  seconds of that they give up.

## When they come

`menace.rs`; numbers in `threats.ron` `menace`.

- Raids come from the **hostile outposts** on the system map. With none there,
  none come. An outpost is a place like any other (`sector/places/`): raiders
  hold it and their loot is in its stores (`outpost` in `threats.ron`). Once
  somebody of the player's is there and no raider stands, it is **cleared**
  for good. New outposts turn up in time (`turns_up` in `sectors.ron`).
- Once a minute the **menace** grows: a little by itself, more with all the
  player owns (`src/game/worth.rs`), and more with what the outposts heard of
  the player's radar pings. At `needed` a raid sets out, never before
  `calm_ticks` into a game, and after each raid there is a rest.
- **Who:** more of them the more there is to take. They rob, unless the outpost
  they are from is annoyed (it heard many pings, or had its raiders beaten):
  then they mostly kill.
- **Warning:** they fly `travel_ticks`. A sensor with power sees them
  `raid_warning` ticks (`sensors.ron`) before they arrive, more with somebody
  skilled at the console: the RAID COMING alert and a message.
- They go for the player's first station in the home sector with somebody
  aboard.
