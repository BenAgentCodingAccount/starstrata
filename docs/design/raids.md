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
- **Breaking in** (`Stage::Breaching`, for `breach_ticks` at the most; rules
  below). Nobody opens or cycles a sealed airlock of the player's for an enemy
  (`airlock::bars`). The craft **clamps on** (`DockLink::clamped`) over the
  airlock or the wall, opens its own nose, and the first raider with a tool
  goes to work from there. The clamp keeps the air in until the craft leaves:
  then the hole is open to space. Only an airlock left open lets them walk in.
- **Two of them carry the tools**, on their backs: charges, as often as
  `charge_percent`, or a plasma cutter and spare cells. A sealed airlock on
  their way inside is broken through the same way; ordinary doors they open.
  With nobody left who can break in, they give up and go.
- **Their guns** are poor ones, `gear` out of 1000 in every way
  (`crafting::gear::rated`), so what they drop is worse than plain work of
  one's own. The stores of an outpost hold middling ones, and a good find now
  and then (`fine_gear`), never as good as the best that can be made.
- **In suits** (`EntryMode::EvaBoard`, `eva.rs`), `eva_board_percent` of raids:
  the craft waits `eva_standoff_tiles` straight out of the way in. They wear an
  EVA suit, helmet and a full tank on the suit, leave one by one through its
  airlock, and push off at the speed anyone does. The hull catches them.
  - They use no thrusters, but for one who missed: past the nearest they came
    and still adrift, they arm them and steer back.
  - They hold on outside until all are over, then break in. With no craft over
    it, the air goes out at once.
  - To leave they gather inside the way in, and the craft comes and clamps on
    there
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

## Breaking in

`src/game/breach/`. Raiders, crew told to ("Breach here", `PawnOrder::Breach`)
and the possessed do it with the same two things. Any shut wall, window, door
or airlock can be broken through that has integrity. What is left is a hole as
any other: the air, the fires, and the plans to rebuild it are the business of
the systems that see to those.

- **Breaching charge** (`charge` in `items.ron`): stuck on from beside, it
  beeps for `fuse_ticks` and goes off. `breach` hits that one tile; `blast`
  is an explosion as any (`fire/blast.rs`) on the far side; `gas` is hot
  carbon dioxide let out there, and what it does is up to the atmosphere.
  Nothing is pushed yet: `shove` in `charge.rs` is the place that waits for
  explosions with a force of their own.
- **Plasma cutter** (`cutter` in its `gun`): held to the next tile it takes a
  bite each `shot_ticks`, a shot of its cell each: about 20 seconds for a wall,
  14 for an airlock. Quieter: `ChargeBeep` and `Cutting` in `sounds.ron` say
  how far each is heard, and the log tells of what somebody heard.
- Crew never break anything open unless told to.

## Hitting people

`src/game/melee/`, `melee` in `items.ron`: with a wrench, a crowbar, a scalpel,
an empty rifle. It lands on some part of whoever is on the next tile, against
their armour as any attack; then a wait. A plasma cutter burns, twice as hard
as the next best. Possessed: click an enemy, or "Hit" on anyone. Crew and
raiders do it by themselves to an enemy beside them when they can't shoot.

## When they come

`menace.rs`; numbers in `threats.ron` `menace`.

- Raids come from the **hostile outposts** on the system map. The ones
  by the home planet and its moons send them; with all of those cleared, one
  farther off does, but the menace then grows at `far_percent` of its pace, so
  raids come a month or so apart. With none anywhere, none come. An outpost is a place like any other (`sector/places/`): raiders
  hold it and their loot is in its stores (`outpost` in `threats.ron`). Once
  somebody of the player's is there and no raider stands, it is **cleared**
  for good. New outposts turn up in time (`turns_up` in `sectors.ron`).
- Once a minute the **menace** grows: a little by itself, more with all the
  player owns (`src/game/worth.rs`), and more with what the outposts heard of
  the player's radar pings. At `needed` a raid sets out, never before
  `calm_ticks` into a game (day 3), and after each raid there is a rest of ten
  days, in which it does not grow. With what it then takes to grow they are 10
  to 15 days apart.
- **Who:** more of them the more there is to take. They rob, unless the outpost
  they are from is annoyed (it heard many pings, or had its raiders beaten):
  then they mostly kill.
- **Warning:** they fly `travel_ticks`. A sensor with power sees them
  `raid_warning` ticks (`sensors.ron`) before they arrive, a quarter more with
  somebody at the console, and more again the better they are: the RAID COMING alert and a message.
- They go for the player's first station in the home sector with somebody
  aboard.
