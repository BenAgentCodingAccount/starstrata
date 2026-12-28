# The dead

Agreed with the maintainer 2026-12-28.

- **The player's own dead** are taken to a morgue drawer without being told once no enemy is about: after fires, the hurt and meals, before all other work, one person each. The free drawer is the one thing needed. On the way they are prepared (some 20 seconds, a medic if one is free; weapons, tools, bags, armour and suit come off, basic clothes stay) at the best place within 10 steps of the drawer: a morgue slab, an operating table, a table not in a mess or lounge, else the floor beside it. It is logged and eases the others' grief a little.
- **No drawer free:** an alert, and the body is laid on the floor beside the full drawers, leaving a way through. No drawer at all: an alert, and it stays.
- **Others' dead** stay where they are until ordered.
- **Orders** (right click, for several people at once): take to the morgue, strip here, move here (loose items too), strip and throw into space, throw into space as is, strip and burn, burn as is. What destroys things says so in red. Burning is never done unasked; the incinerator's window also has "burn all raiders" and "strip and burn all raiders".
- **Morgue drawers:** a tray has three, a body each, one open at a time; items by hand only. What is in one does not decay (a stub until there is rot and organ decay). Its window shows who, since when and what is on them.
- **What is on a body counts as stock** for jobs, as the last resort and never with an enemy about: others' dead before the player's own, never the basic clothes of the player's own, never out of a drawer.
- **Ejection chute:** stands in a hull wall, open space behind. What is put in shoots straight out a second later with a puff of the room's air; it takes a little power. A living person (a downed enemy, or the possessed themselves) drifts as any spacewalker does.
- **Thrown into space:** by the nearest chute; with none, by someone in a suit from an airlock, along a clear straight line. A body or item then is on no grid, collides with nothing, is drawn beneath every grid, shrinks from full to half size on its way, tumbles and dims, and is gone at the sector's edge after about a minute.
- **The morgue** (`src/game/demo_scene/morgue.rs`) is under the medbay on the station's lower level, reached by a ladder from there, dim, with drawers, a slab and a chute; the incinerator has a room of its own beside it with a vent.
- **Going up and down stairs** no longer breaks a pull.
