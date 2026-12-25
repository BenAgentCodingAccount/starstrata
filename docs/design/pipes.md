# Pipes

Code: `src/game/pipes/`. Numbers: `assets/defs/pipes.ron`.

- **Five layers** (`SubfloorKind::Pipe1` to `Pipe5`), laid under the floor as
  cables are and apart from one another. No layer is for anything in
  particular: each carries whatever is let into it.
- **A net** is the pipe of one layer that touches side by side, with the tanks
  beside it. A net has one mix of gas (`Gases`): how much of each, and its heat.
  Its pressure follows from that and from how much its pipes and tanks hold.
- **Risers** (the cable riser) carry every pipe layer up and down, not only
  power, so a net can span levels. Nets do not cross docks.
- **When tiles change** the nets are found again. Each tile of pipe and each
  tank takes its share of the old net's gas along, so a cut pipe leaves both
  halves at the same pressure. What was in a pipe or tank that is gone comes out
  on its tile, or is lost in space. No gas is ever made or lost otherwise.
- **Pumps and valves** stand on the floor and join the pipe *behind* and *ahead*
  of them, as they face; pipes under them only pass by. On each side they join a
  tank there, else the pipe layer they are set to, else the lowest there is.
  - A **valve** needs no power. Open, it evens its two sides out, not at once.
  - A **pump** pushes from behind to ahead until what is ahead has the pressure
    it is set to. A side with no pipe works on the room: it draws air from it or
    blows into it, or throws gas out into space.
- **Filters** are pumps that move one gas only, set in their window.
- **Vents and intakes** stand in a room and join the pipe under them, else
  beside them. A vent fills the room to the pressure it is set to, and gives a
  room short of oxygen (`oxygen_pa`) some of its pipe's; an intake
  takes stale air (carbon dioxide only, or everything) into its pipe.
- **An air supply** takes stale air from the pipe behind it, turns its carbon
  dioxide into oxygen and pushes it ahead. When that is not enough to keep what
  is ahead at its pressure (a leak), it makes fresh air, slowly.
- **The loop** is those together: supply, blue pipe, vents, rooms, intakes,
  orange pipe, supply. People turn oxygen into as much carbon dioxide, so a
  sealed station's loop neither gains nor loses. Scrubbers and oxygen generators
  still work by themselves, with no pipes.
- What moves gas, how fast and to what pressure is `movers` in `pipes.ron`; all
  of them need power and can be switched off.
- **By habit** good air goes in the blue pipe and stale air in the orange: vents,
  intakes and air supplies join those by themselves where both lie (`behind` and
  `ahead` in `pipes.ron`). The demo station and shuttle are piped that way, both
  pipes along every cable run (`lay_air_pipes`), and start with full pipes.
- **Layer settings** are in each one's window (`Fitting`, kept on the level;
  one set as it was built has no entry).
- `pipes_system` runs after life support and before the air moves, on the ticks
  the gases of the air mix, doing that many ticks' work.
