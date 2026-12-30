# Alerts

Agreed with the maintainer 2026-12-28. Found by `src/game/view/alerts/`, kept with their history by `src/game/alert_log.rs` (saved), shown by `src/render/ui/alerts/`; clicks and dismissing in `src/app/graphics/alerts_panel/`. Names, order, advice and times: `alerts.ron`.

- A short stack of cards at the right, the most serious and newest first, possessed or not; one a kind with a count. A click looks there, again at the next of them; possessed, an arrow leads to the nearest instead (`ui.md`, Finding things). The mouse over one shows each, since when and what to do.
- **Dismissing** one hides it until something new joins it, the problem ends and comes back, or its time is up: about 45 seconds for fire, hostiles and vacuum, 2 minutes for fuel, hunger and the hurt, 5 for the rest.
- **Low fuel:** one for a whole power network, not one a reactor, for each item its reactors burn: how many minutes all of them together have left at what they burn now, and how much of it is in stock (`alerts/fuel.rs`). It comes with half an hour left (`warn_ticks` of the reactor's `fuel`).
- **No room in morgue:** one of the player's own lies dead with no free drawer to go to (`docs/design/bodies.md`).
- **Meteoroids:** a powered sensor has seen some; it says where they will hit (`docs/design/meteoroids.md`).
- A button under them opens a window: **Active** (each listed, dismissed ones marked) and **History**.
- A serious one that turns up drops the speed to 1x (never pauses; an option turns it off) and its card flashes.
