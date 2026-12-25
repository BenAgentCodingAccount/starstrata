# Fire

Code: `src/game/fire/`. Rules: `assets/defs/fire.ron`; what burns: `burns` in
`items.ron` and `tiles.ron`.

- **What burns:** loose items, and furniture: bunks, medical beds, tables, and
  the crops in hydroponics trays (the tray stays). Never walls, floors or
  machines.
- **What starts one:** a reactor going wrong throws sparks beside it; a powered
  machine that is broken may; a shot that burns (lasers) may light what it hits
  or flies over last. Air hot enough does it too.
- **Sparks** burn by themselves for a while, on any floor with air.
- **Spreading:** every two seconds, whatever burns within two tiles of a fire
  and in sight of it may catch, less likely the farther. So a room goes up in
  about two minutes, and gaps and walls hold a fire.
- **It needs oxygen,** which it turns into carbon dioxide and heat. Shut in, it
  chokes in the end; venting the room to space puts it out at once.
- **Putting it out:** a fire extinguisher (`extinguisher` in `fire.ron`; from
  storage or a fabricator) sprays up to three tiles off: what burns there and
  on the tiles beside it goes out, and the air cools. It never runs empty.
  Possessing someone, click a fire with one in the active hand.
- **Crew fight fires** unasked, before all other work (`jobs/firefight.rs`):
  one goes for every three burning tiles, whoever can be there with an
  extinguisher soonest. They spray from where the air doesn't hurt them, so a
  fire that has fouled a whole room is left to choke, or for someone in a suit
  with a mask and tank. With no extinguisher in reach, nobody goes.
- **What burnt through is gone,** and the player's crew plan it anew, as with
  anything broken. Damage to people comes from the hot, foul air alone.
- A FIRE alert shows while anything burns on the player's grids.
