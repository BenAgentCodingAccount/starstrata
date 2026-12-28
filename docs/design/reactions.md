# How crew react to an enemy

Agreed with the maintainer 2026-12-28. Numbers in `morale.ron`.

- **Seeing or hearing.** Without the alarm, whoever of the player's people sees an enemy reacts, and so does whoever hears them shout (10 tiles, `sound.rs`). The alarm stays the way to call everyone.
- **One roll an encounter**, kept until no enemy has been seen for a while:
  - **Fight:** trained in Combat always, others about 20%. They fetch a gun nobody claimed, magazines and armour, and go to where the enemy was last seen. With no gun to be had they back off.
  - **Back off:** about 65%. Five seconds of getting away, then only work out of the enemy's view.
  - **Panic:** about 15%. Out of sight for 30 seconds, or until the enemy is gone.
- **Armed and out of sight of the enemy:** hold 10 seconds, facing where they went; patrol 2 minutes, the rooms nearest the last sighting first, fighters sharing them out; then back to work with the gun on them; put it away 5 minutes after the last sighting.
- **Remembered enemies:** jobs and ways that lead into the view of where one was last seen are not taken for a while. This is what ends the running to and fro in doorways.
- **Badly hurt** (below about half): a roll. Most (90% at even odds) break off and go to be treated, a few fight to the death. Someone ordered to attack goes on.
- **Morale** (`morale.rs`) is one roll for all of it: a kind of nerve (`Nerve::Fight`; others later), mood, traits, and how many there are on each side.
- **Traits** (`traits.ron`): none to two a person, never opposites: brave or cowardly, cheerful or gloomy, cold-blooded or squeamish.
- **Hearing** (`sound.rs`) is asked, never run each tick: how loud × the listener's ears × how the air carries it × what is between. The last three are 1 for now, each a function of its own, for megaphones, suppressors, thin air, walls and better ears.
