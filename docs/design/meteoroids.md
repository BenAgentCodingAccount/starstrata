# Micrometeoroids

Code: `src/game/meteoroids/`. Numbers: `meteoroids` in `assets/defs/threats.ron`.

- **When:** none before `calm_ticks` (day 5), then one shower each `every_ticks`
  (8 to 14 days), of 1 to 3 stones. It does not depend on what the player has.
- **Where:** only the station the player's people live in, the one raiders come
  for too. With nobody there, that shower passes by.
- **From one side,** picked with the game's dice among all lines over any level
  that meet something. The others fly within three tiles of the first. Each
  hits the first tile in its line that can break: a wall, window, airlock,
  turret, sensor, engine or mining module. Through a hole it goes on to what is
  behind. A craft in the way, docked or not, shields what is behind it and is
  not hurt.
- **The hit** is an attack as any (`structure_damage::hit_tile`), `damage` of it.
  A sound wall has 600, so most dent it and now and then one goes through; plain
  windows break, reinforced ones often hold. The air, fires and the plan to mend
  it follow by themselves.
- **Warning:** they are on their way for `warn_ticks` (40 seconds). Any powered
  sensor of the player's in the home sector sees them half way, and earlier with
  someone at a sensor console, the better they are the sooner: the METEOROIDS alert and a message, both saying
  where. Without one, the first you hear of it is the hit.
- Not built: solar flares, radiation, anomalies.

The debug menu sends a shower.
