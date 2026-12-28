# Projectile weapons

Space Station 13-style guns: held in a hand, raised into a two-handed stance, aimed with the mouse at an exact pixel, firing projectiles that fly and hit what a person would expect them to hit. The decisions below were settled with the maintainer on 2026-12-16. Built one PR per step (see "Build order").

## Decisions

1. **First weapons:** a ballistic pistol (brute damage, magazine), a taser (stamina damage, power cell) and a foam dart gun (harmless; the dart lands where it stops, as an item).
2. **Size class** (`sizes.ron`) is the one value for how big an item is, for storage and handling. It is worked out from mass and volume by bands, so it never disagrees with them; an item may name its class to override it.
3. **Handling.** Every gun has these, each with a one-handed and a two-handed (wielded) value. Defaults come from its size class; any gun overrides any of them, including that it must be wielded to fire well. Guns in one class may differ wildly: a hip-fire SMG barely cares, a scoped rifle is near useless one-handed.
   - *Spread*: the random cone around the exact aim.
   - *Recoil*: extra spread each shot adds, fading back at a recovery rate.
   - *Wield time* (a folding stock takes longer to deploy) and *ready time* after wielding or switching hands.
   - *Movement*: walking speed while wielded; extra spread while moving and briefly after a step.
4. **Rate of fire and range belong to the gun** and never change with handling. Poor handling only means a wider spread that takes longer to settle, so a shooter waiting for a good shot fires slower in effect.
5. **Wielding:** "use" on the held gun (a key, or clicking it) wields it if the other hand is empty, taking its wield time. Use again, or anything going into the other hand, drops it back to one hand. The other hand shows the grip.
6. **Clicking (SS13's way):** with a gun in the active hand, a left click anywhere in the world fires at that exact pixel; a click on a person on an adjacent tile is a point-blank shot with no spread; a click on your own tile does nothing. Right click keeps its menu.
7. **Real flight:** a projectile is a simulated thing with a fixed-point position and velocity, moving its speed each tick along the exact angle (deterministic, `trig.rs`) and checked against everything it passes. It flies on past the clicked point until its range ends.
8. **What stops a shot:** standing people in its path; people lying down only if their tile was the one clicked; walls, closed doors, windows and machines (a `stops_shots` flag in `tiles.ron` and the other defs, not code). Tables, beds and items on the floor let it pass.
9. **Body part:** the point where the shot crosses a body-shaped hitbox (in defs, not read from the art) picks the part: head high, legs low, arms at the sides, turned with the target's facing. A miss off the figure flies on. No zone selector for now.
10. **Reach:** shots fly in world space on the shooter's level, across docked grids and on into space. Never between levels yet (shooting down at a level below comes later).
11. **Damage thresholds (structures).** Every breakable kind (tiles, machines, furniture) has *integrity*, a *threshold* (a hit at or below it does nothing, ever) and *resistances* per damage type. Every attack carries damage, a type and a *demolition* multiplier that counts only against structures. A handgun never breaks a wall or reinforced window; a breaching round or circular saw can. A kind with no integrity can't break. One shared rule: guns first, melee and thrown items later.
12. **Armour:** worn items have armour per damage type for the parts they cover, with the same threshold idea. A security vest and helmet come first; armour piercing later.
13. **Taser:** a slow, visible bolt with short range that deals heavy stamina damage and a brief stagger; two hits drop most people.
14. **Ammunition as real items:** the pistol takes a magazine of rounds plus one in the chamber, and spent casings drop on the floor; the taser has a power cell, recharged in a recharger machine on the power grid; darts are items you load.
15. **Visuals:** a bolt with a short tracer, a muzzle flash of real light, impact sparks and dust, bullet holes that fade, blood on brute hits. The cursor becomes a crosshair with a ring sized to the current spread. A screen kick on firing only for guns flagged as hard to control, later.
16. **Crew** only take the damage at first; fleeing, cover and shooting back are a later AI change.

17. **More guns** (settled 2026-12-24):
   - *Rifle*: far and hard, 20-round magazine; poor in one hand.
   - *Laser rifle*: near-instant burning bolts from a weapon cell, no recoil.
   - *Shotgun*: shells loaded by hand; one shell is six pellets (`pellets`, `pellet_spread`), deadly close and weak far off. The activity log tells of each pellet that hits and none that misses; each teaches as little as a trigger pull.
   - *Submachine gun*: fast and weak, 30 pistol rounds, good in one hand.
   - *Antique laser*, the captain's: a charge of its own that comes back by itself (`GunFeed::Own`), so it takes no ammunition.
   - *Plasma cutter*: no gun any more: it cuts the tile beside it for as long as it is held there (see `raids.md`, *Breaking in*); a cell is one wall.

## Build order

0. Batch-4 art prompt (`docs/art/gemini-prompt-batch4.md`); the art is in (`art/batch4/`).
1. Size classes (`sizes.ron`, `Defs::size_class`).
2. The shared damage-threshold rule for structures, with damage kept in saves and what breaking does.
3. Armour on worn gear; the vest and helmet.
4. The gun core: gun and ammo defs, the wield and fire commands, projectiles and their hits, spread from the sim's seeded random numbers, recoil and settling, casings and darts. In four PRs:
   1. Guns and ammunition as items: magazines, cells, loading, unloading, reloading (F).
   2. Wielding and handling: stance, spread, recoil, settling.
   3. Firing: projectiles and what they hit, casings, darts.
   4. The mouse: click to fire.
5. The visuals.
6. The recharger.

## Later

Shooting down through openings to a level below; penetrating rounds; the screen kick; crew reactions; perhaps an aim-zone selector.
