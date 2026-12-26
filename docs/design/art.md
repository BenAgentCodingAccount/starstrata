# Art style guide

How every picture in the game looks, so that new ones fit. All art is drawn
by code in `art/`; `docs/sprites.md` lists the files and how they load.

## The look

- **View.** From above and a little in front: a thing shows its **top** and,
  below it, its **front**. A wall is a flat top with a panelled face along its
  south edge; a cabinet is a lid over a door. Facing north shows the back, east
  the side. Items lie as an icon would, long ones from lower left to upper right.
- **Light.** One light, from the **upper left**. Upper and left edges are
  lighter than the face, lower and right ones darker. Never bake light on the
  floor: the renderer lights tiles.
- **Outline.** Everything that stands on something else has a one-dot outline
  in `INK`, a very dark blue, never pure black. Parts inside a thing are parted
  by a line in their own darkest colour. The hull, floors and roofs have none:
  they run on into the next tile.
- **Shading.** Two to four flat steps of one ramp, with a small highlight. No
  dithering, no gradients, no half-transparent pixels: alpha is 0 or 255.
- **Shadow.** What stands on the deck throws a short, hard shadow to its lower
  right. Items, characters and gear throw none.

## Palette

`art/kit/palette.py` holds the only colours there are: `INK`, and a ramp of
seven steps for each material. Shadows lean to blue or purple, lights to
yellow. Pick by what a thing **is**:

| Ramp | For |
|---|---|
| `HULL` | Walls, roofs, turret mounts |
| `DECK` | Floors, dust |
| `STEEL` | Bare metal: tools, frames, furniture |
| `GUN` | Dark metal, screens' housings, rubber, guns |
| `WHITE` | Medical things, paper, enamel, light |
| `RED`, `ORANGE`, `YELLOW` | Danger and emergency; engineering; power and warnings |
| `GREEN`, `TEAL`, `BLUE`, `PURPLE` | Plants and good readings; medicine and reactors; machines, water, air; rare things |
| `BROWN`, `OLIVE`, `SAND`, `ROCK` | Leather and wood; cargo and rations; soil and card; rock |
| `SKIN`, `FLESH`, `GLASS` | People, organs, glass |

By use: sealed airlocks are red and doors orange, with a lamp over them (green
open); cargo is olive, engineering orange, medical white and teal, command blue.

## Sizes

A tile is shown 64 pixels wide. **New and redrawn pictures have 64 dots to a
tile**; the older ones have 32, and the game doubles each dot once as it loads
them. Both kinds can stand side by side, so pictures go over one at a time.

The drawing code measures in **units, 32 to a tile**, at either size. The table
is in units; a picture drawn at 64 has twice as many dots each way.

| Class | Units | Room |
|---|---|---|
| Tiles that fill (floor, wall, rock, roof) | 32×32 | To every edge |
| Machines and furniture | 32×32 | 2 px of deck all round; tables, shelves and beds in a row may touch |
| Items, map icons | 32×32 | About 24 px long, 3 px clear |
| Characters and gear | 32×48 | Feet on the bottom row; the body as in `hitbox.ron`. Gear shares the canvas, so it lines up |
| Reactor | 64×64 | Stands on the bottom row |
| Things in a hand | 32×48 | The item's own drawing at half size, in the hand |

## Going over to 64

`FINE` in `art/build.py` lists what is drawn at 64: a path, or the start of
several. The same drawing then comes out at twice the detail: shapes, their
shading and one-dot lines are worked out for every dot. To take a picture over:

1. Add it to `FINE`, with its `held` pictures if it is an item, and build.
2. Look at it beside its neighbours. Shapes (`add`, `flat`) are finer at once.
   What is placed by the unit (`dot`, `rows`, `rect`, `bar`) stays as coarse as
   it was: redraw it as shapes, or give it the detail it now has room for.
3. A drawing that reads or writes `Canvas.px` itself counts in dots, and has to
   be made to work at both sizes first (`draw/ways.py`, `openings.py`,
   `paint.py`, `worn.py`).

What must match goes over together: the floor with everything drawn on it
(`on_deck`; blueprints look for the floor's exact pixels), the pieces of a
joined tile, cable or pipe, and people with what they wear. Items, what is held and the
map's icons, people and what they wear, and every tile and machine are done.

## Detail

A picture at 64 shows what a thing is made of, not only its shape: screws,
seams, slots, labels, stitching, gauges, a real trace on a screen. Things are
clean and in use, not worn or scratched, and floors stay calm, so that people
and items stand out. `art/kit/detail.py` has the small parts most things share
(`screws`, `ribs`, `text`, `threads`, `stitches`, `specks`, `lamp`). `rect` and
`pin` go down to half a unit, which is one dot. In a hand an item is drawn at
half size, so what must be seen there has to be a unit wide or more.

## Rules by class

- **Joined tiles** (wall, window, door, airlock, rock, roof): sixteen pictures,
  by the sides they run on to. A side that joins has no edge; one that ends
  shows its trim, or for rock its broken rim.
- **Windows** are a frame only. Their glass is laid over in its material's colour, so
  `window_glass` is light and nearly grey. The same goes for the labels of
  bottles, pills and medipens: white, coloured as they load.
- **On the deck.** A machine's picture has the floor's exact pixels round it
  (`draw/finish.py`): blueprints cut those away.
- **Floor paint** is light and nearly grey too, and takes its colour in the game
  (`draw/paint.py`, `floor-paint.md`).
- **Glow.** Draw what gives off light with `on(colour)`. It goes in the glow
  mask too, and stays bright in the dark. An `_off` picture has none.
- **From above.** A roof is hull plate with a raised rim where it ends. Windows, doors
  and airlocks show in that rim; nothing further in does.
- **People** are drawn bare, in underclothes, told apart by hair and face. What
  they wear is one see-through picture for each thing, laid over them by the
  game as they put it on (`draw/worn.py`, `layers.ron`): never draw a job's
  clothes on a person. Raiders are the exception, as they have no outfit in
  `outfits.ron` yet.

## Where it is

| Path | What |
|---|---|
| `art/kit/` | Palette, shapes, small parts, and `Canvas`, which shades, outlines and finds the glow |
| `art/draw/` | The drawings, a file per class |
| `art/build.py` | Writes all of `assets/sprites/`: `python art/build.py [--only TEXT]` |
| `art/sheet.py` | Contact sheets to compare pictures side by side |
| `examples/render_scene.rs` | A piece of the real game as the window draws it |

To add an item: a function of its name in the right file of `art/draw/`, its
`sprite` and `held_sprite` keys in `items.ron`, then `python art/build.py`.
Look at it at its real size on a light and a dark floor, among its neighbours,
before keeping it.

## What has no picture

- **Open** tiles, on purpose: they show the level below, with ledges round them.
- **Ramps, pipes and the medic** have pictures but no use in the game yet.
- A **colour style** in `tilemap_renderer/mod.rs` still backs every tile, for a
  file that is missing. None is.
- `entities/item.png`, a plain parcel, stands for an item kind without a
  picture. None is.
