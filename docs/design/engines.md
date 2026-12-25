# Engines

What moves a ship. The code is `src/game/thrust.rs`, the flying itself `src/game/systems/flight.rs`, the numbers `assets/defs/flight.ron`.

## Rules

- An **engine** is a tile on the outside of a hull, fixed to a wall with open floor behind it, like a mining module. It takes its power from a cable in or behind that wall. When a network is short of power, its engines get theirs first.
- Each engine with power gives a fixed thrust (`engine_thrust`). A ship **weighs** what its tiles weigh, on every level, plus all that is docked to it.
- A ship flies at `thrust ÷ weight` of full speed, never more than full speed. Turning and strafing go by the same share. Extra thrust is spare for more weight.
- A ship with no working engine doesn't move and can't engage its drive.
- There is no inertia: letting go of the controls stops the ship.

The player's own ships are in [ships.md](ships.md).

## Decisions

1. **Engines push every way.** Which way one faces doesn't matter: they are taken to turn their thrust. Main drives and manoeuvring thrusters are a later idea ([#380](https://github.com/BenAgentCodingAccount/starstrata/issues/380)).
2. **Only tiles weigh.** Items and people don't, so loading a hold never strands a ship.
3. **Raiders' and traders' ships** have engines too, and a captured craft flies on them. How they come in is not up to their engines, though: they fly at the speed in `threats.ron` and `trade.ron`.
