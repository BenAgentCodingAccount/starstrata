# Farming

Code: `src/game/farming/`; the window: `src/render/ui/console/machine/readout/farming.rs`;
pictures: `art/draw/crops.py`. Numbers: `assets/defs/crops.ron` (crops, what a
tray needs, what harms a plant), `items.ron` (what each feeds), `skills.ron`
(`Farm`).

- **You say what a tray grows; crew do the rest.** Click a tray and choose one of
  eight crops, for it alone or for every tray joined to it. Crew plant it, tend
  it every ten minutes, pick it when ripe and plant the next. By hand: face the
  tray and press E, or order someone through the right-click menu.
- **A tray needs** power for its light, a green water pipe under or beside it (it
  holds five minutes' worth), air, and a room between 5 and 45 degrees.
- **Health** falls while anything is wrong and comes back slowly when nothing is.
  A poor plant grows slower and gives less; at none it is dead, and somebody
  has to clear the tray. The window says what is wrong:

  | Trouble | From | Grows on |
  |---|---|---|
  | No water, dark, cold, hot, too little air | at once | no |
  | Nobody tended it | 20 minutes | yes |
  | Ripe and not picked | 15 minutes | it is ripe |

- **Raw or for cooking.** Tomatoes, carrots, cabbages and strawberries can be
  eaten as they are, but feed little. Potatoes, wheat, soybeans and chillies are
  only for cooking.
- **Plants clean the air**: a tray turns some carbon dioxide into oxygen, about a
  tenth of what one person breathes out.
- **Farming** is a skill, for growing and later for cooking. The Quartermaster is
  best at it.
- **Later troubles**, such as a blight that spreads, are one more `Strain`: a
  cost in `crops.ron`, when it is there (`growth::strains`), and what to say
  of it in the window. There is none yet: only neglect harms plants.
