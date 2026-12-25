# Signal wires

Three layers of thin wire under the floor (pink, teal, lime) carry numbers, as
wires do in Factorio. The code is `src/game/signals`; numbers are in
`signals.ron`.

- **A run of wire carries one whole number**, the sum of what is sent onto it.
  Layers never touch; cable risers carry all of them between levels, as they do
  power and pipes (`laid_nets.rs` works out what joins, for pipes too).
- **Senders** stand on the floor and use the wire under them, else beside them:
  - a **button** sends its number for a second after a press,
  - a **switch** sends its number while it is on,
  - a **sensor** sends what it reads: air pressure, oxygen, carbon dioxide,
    temperature, people close by, pipe pressure or battery charge.
- **What goes by a wire** is any door, airlock, wall light or machine with one
  under it (a turret: under the wall it hangs on). Each has a rule, *on when
  above 0* unless it is changed: above, below or exactly a number. On means open
  for a door, unsealed for an airlock.
- **Rules act on changes only.** When a rule starts or stops holding, the thing is
  switched; in between, hands and crew use it as ever, so a wire can't lock
  anyone in. A wire laid under something changes nothing until its number does; a
  rule just set acts at once. A door with somebody in it waits for them to leave.
- **Timing:** what is sent in one tick is on the wire in the next
  (`signals_system`, before power), so the order things are worked in never
  matters.
- **Saved:** each thing's settings and what it sends (`Level::wired`, `Wired`).
  What wires carry is worked out from that.
