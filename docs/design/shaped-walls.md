# Shaped walls

Walls and windows, whole and broken, can fill only part of their tile. So can
the plain rock at an asteroid's edge, slanted only.

## Shapes

| Form | What is solid |
|---|---|
| Slant | Half the tile, corner to corner |
| Low, High | The two halves of a slope over two tiles; each comes mirrored too |
| Round | A quarter of a disc: a wall's corner, rounded off |
| Hollow | What is left round a quarter disc: the curve in a room's corner |
| Notch | All but a quarter of the tile |

Each comes in four turns: 32 in all (`TileShape`,
`src/game/world/tile_shape.rs`). What follows from one, its outline, the parts
of its sides it closes and the room it leaves, is worked out once for each and
looked up. The art draws the same shapes (`art/draw/shaped.py`): change the two
together.

A map keeps the shapes of its few shaped tiles, with a bit for each tile that
says whether it is one or has one beside it (`shaped_tiles.rs`). **A tile with no
shape on it or beside it goes the same way as ever**, at the same speed; a new rule that
asks about shapes must ask that first (`TileMap::is_by_shape`).

## Rules

- **Nobody and nothing stands on a shaped tile**, and nothing is built on it.
- **Air** (`atmosphere/shaped.rs`): the open part holds as much as its room, and
  passes air on through the sides it leaves open. Anything that asks how good or
  how thick the air on a tile is must use `Atmosphere::air_at`, not `mix`, or a small
  room seems thin: a machine that tops it up would never stop.
- **Shots, sight, meteoroids, people adrift** meet its real surface
  (`guns/surface.rs`), and **ships** its solid part (`collision/shaped.rs`).
- **Light** goes round it, and lights what is solid of it and the wall behind. A
  corner of the hull has the light of the walls beside it.
- **What hangs on a wall** (lights, turrets, mining modules) needs a side that is
  solid all along (`TileMap::is_flush`).
- **A raiders' charge** goes on a whole wall only.
- Shot away, it is planned again in its shape; mended, it keeps it.

## Building

A shape is part of the job (`SiteAction::Shaped`), so plans, sites, orders, copies
and saves carry it. It costs what the whole wall does. A plain Wall dragged at a
slant is laid in slants, or in the two halves of the gentler slope, with no gap
for air (`blueprint/designate/slope.rs`).

The row of shapes is in the build window beside the picked wall or window, and
under the tool in hand; F goes through them and R turns the one chosen.

## Where they are

- **The stations and the shuttle** (`demo_scene/shapes.rs`): the corners of the
  hull are slanted and every room's corner is rounded, worked out from the finished
  floor plan. A wall in steps of one tile becomes one slanting line, inside and
  out, of glass where it is between windows. A
  corner stays square where a door leads into it, something hangs over it or lies
  on it, or it is the only place to use something from.
- **Raiders' and traders' ships, derelicts, outposts and beacons**: only the corners
  of the hull (`slant_hull`).
- **Asteroids** (`sector/belt.rs`): the outer corners of plain rock are slanted
  and give half the ore. Rock with a vein in it is whole, and so is what mining lays bare.
