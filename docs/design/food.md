# Food and hunger

Code: `src/game/medical/hunger.rs` (hunger), `src/game/jobs/meals.rs` (going to
eat). Numbers: `hunger` in `assets/defs/medical.ron`, `food` in `items.ron`.

- **Hunger is slow, then deadly, with plenty of warning.** It is counted in
  seconds since full, at normal speed:

  | From | What happens |
  |---|---|
  | 10 min | hungry: they eat when free |
  | 25 min | weak: slower to walk and work; HUNGER alert, a line in the log |
  | 40 min | starving: it hurts, and kills in about ten minutes more |

- **A ration** takes 15 minutes off and five seconds to eat. A meal also takes
  away part of the harm of starving at once; the rest wears off when fed.
- **Crew eat by themselves** before taking other work, and leave a sensor
  console for it: first what they carry, else one of the nearest food. The very
  hungry eat again until they are not.
- **By hand:** "Eat" in the inventory, or hold food and right-click someone to
  feed them. That is how to save someone who has collapsed.
- **Fresh crops** come from the hydroponics trays ([farming.md](farming.md)).
- **LOW FOOD** comes up when there is less than 20 minutes of food for each
  person.
- **Only the player's people go hungry.**
