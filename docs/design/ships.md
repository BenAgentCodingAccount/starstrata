# Building ships

The player's own ships, built at a dock and launched. The code is `src/game/shipyard/`; the size and the names are in `assets/defs/flight.ron`.

## From frame to launch

1. A **ship frame** is planned on the Space tile outside a free airlock of the player's, with 3 by 3 tiles of space there and no other ship. Crew build it like anything else.
2. Once built, that tick, it becomes a grid of its own, docked at that airlock: an airlock between two walls, and three floor plates behind it, on a map of space with room for 33 by 33 tiles. Its name is the first free one of the list. Whoever stands outside near the airlock, or anywhere on the hull if it was the last free one, is taken aboard.
3. The rest is built on it as on any grid: subfloor out from the edge, floor, walls, and whatever goes in.
4. Until it is launched it is `unfinished`: it doesn't undock, fly or engage its drive, and its lack of air raises no alert. Taken down to the last tile, it is gone.
5. To be launched it needs an airlock, a helm, a reactor and an engine that works. A second airlock and good air are advised. From then on it is a ship like the shuttle.

## Air

A docked port that leads from air to none isn't opened by crew as a door is, for that would empty the station: they cycle it, in a suit (`dock::lets_air_out`). When the hull is closed, the ship window opens both airlocks, and the station's air fills the ship.

## Building over space

- **From the edge outwards.** What is built with nothing beside it is a loose piece and breaks up (`collapse`), so nobody starts on a tile before there is something to join it to.
- **Nobody is shut out.** A wall that would close the only way in of someone who is out isn't finished until they are in, and its builder stands where they still get in (`jobs/outside/way_in.rs`). A ship at the station's last free airlock is the usual case: the way in leads through the ship.

## Decisions

1. **A grid from the start,** not a blueprint of a whole ship: all the rules of building, power, air and damage hold for it as they are, and it can grow after its launch.
2. **It takes up an airlock.** While a ship is built there nobody else docks at it, traders neither. Another airlock is the answer.
3. **No size to choose.** The map is large enough for a ship several times the shuttle's size, and weight keeps ships small ([engines.md](engines.md)).
