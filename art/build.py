"""Draws every picture the game has into `assets/sprites/`.

    python art/build.py [--to FOLDER] [--only TEXT]

Needs Pillow. The same code always draws the same files, so after a change
`git status` shows just what it changed. What the pictures should look like:
`docs/design/art.md`. `art/sheet.py` makes contact sheets to look at.
"""
import argparse
import os
import re
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

from draw import clothing, crops, decor, effects, emblems, food, furniture, games, ground, held, hull, machines, materials, morgue  # noqa: E402
from draw import medical, openings, organs, paint, people, shaped, tools, veins, walls, ways, weapons, worn  # noqa: E402
from draw.finish import item, on_deck  # noqa: E402
from kit import Canvas  # noqa: E402

HEADINGS = "sne"
ASSETS = Path(__file__).parent.parent / "assets"
OUT = ASSETS / "sprites"
ITEMS = ASSETS / "defs" / "items.ron"

# Items whose file is not named after their function.
RENAMED = {"box_": "box"}


def items():
    """Each item's name and drawing, in every module of items."""
    for module in (tools, materials, clothing, medical, organs, weapons, food, crops):
        for name, f in vars(module).items():
            own = getattr(f, "__module__", "") == module.__name__ and not name.startswith("_")
            own = own and (module, name) not in ((crops, "sprout"), (crops, "dead"))
            if own and callable(f) and f.__code__.co_varnames[:1] == ("c",) and f.__code__.co_argcount == 1:
                yield RENAMED.get(name, name), f


def mask_name(mask):
    return "".join(k for bit, k in ((1, "n"), (2, "e"), (4, "s"), (8, "w")) if mask & bit) or "none"


def pictures():
    """Every picture: its path without `.png`, and a function that draws it."""
    # What an item kind names as its picture in a hand.
    carried = set(re.findall(r'held_sprite: "entities/held/(\w+)"', ITEMS.read_text(encoding="utf-8")))
    for name, draw in items():
        if name == "item":
            yield "entities/item", lambda d=draw: item(d)
            continue
        label = name.endswith("_label")
        yield f"entities/items/{name}", lambda d=draw, label=label: _bare(d) if label else item(d)
    for name, draw in items():
        if name not in carried:
            continue
        for hand, letter in enumerate("lr"):
            for h in HEADINGS:
                yield f"entities/held/{name}_{letter}_{h}", lambda d=draw, n=name, a=hand, h=h: held.in_hand(d, n, a, h)
        if name in held.GUNS:
            for h in HEADINGS:
                yield f"entities/held/{name}_w_{h}", lambda d=draw, n=name, h=h: held.wielded(d, n, h)

    for h in HEADINGS:
        for f in people.ALL:
            yield f"entities/{f.__name__}_{h}", lambda f=f, h=h: f(h)
        for f in people.PEOPLE:
            yield f"entities/{f.__name__}_trunk_{h}", lambda f=f, h=h: f(h, limbs=False)
        for kind in people.LIMBS:
            for right, letter in enumerate("lr"):
                yield f"entities/limbs/{kind}_{letter}_{h}", lambda k=kind, r=right, h=h: people.limb(k, r, h)
        for f in worn.ALL:
            yield f"entities/worn/{f.__name__}_{h}", lambda f=f, h=h: f(h)
        yield f"entities/fixtures/wall_light_{h}", lambda h=h: effects.wall_light(h, True)
        yield f"entities/fixtures/wall_light_off_{h}", lambda h=h: effects.wall_light(h, False)
        for name in walls.SIGNS:
            yield f"entities/fixtures/sign_{name}_{h}", lambda n=name, h=h: walls.sign(n, h)
        for f in walls.PLAIN:
            yield f"entities/fixtures/{f.__name__}_{h}", lambda f=f, h=h: f(h)
        for lit, off in ((True, ""), (False, "_off")):
            yield f"entities/fixtures/screen{off}_{h}", lambda h=h, lit=lit: walls.screen(h, lit)
        for how in ("", "_off", "_alert", "_alarm"):
            yield f"entities/fixtures/status{how}_{h}", lambda h=h, how=how: walls.status(h, how)
    yield "entities/reactor", effects.reactor
    for name, f in decor.ALL.items():
        yield f"entities/decor/{name}", f
    for name, f in decor.PICTURES.items():
        yield f"entities/pictures/{name}", f

    for f in (effects.bullet_hole, effects.scorch, effects.blood_spatter, effects.sparks, effects.dust_puff):
        yield f"entities/effects/{f.__name__}", lambda f=f: _bare(f)
    for i in range(6):
        yield f"entities/effects/flame_{i}", lambda i=i: effects.flame(i)
    yield "entities/effects/laser_turret_head", lambda: item(hull.turret_head)
    for f in effects.MAP:
        yield f"map/{f.__name__}", lambda f=f: item(f)

    yield from tiles()


def _bare(draw):
    c = Canvas()
    draw(c)
    return c


def tiles():
    for name in ("floor", "subfloor", "ground", "space"):
        yield f"tiles/{name}", getattr(ground, name)
    for f in paint.WHOLE:
        yield f"tiles/paint/{f.__name__}", f
    for name in emblems.MARKS:
        yield f"tiles/emblems/{name}", lambda n=name: emblems.department(n)
    for name, f in emblems.FLOOR.items():
        yield f"tiles/emblems/{name}", f
    yield "tiles/paint/letters", emblems.letters
    # Turned to each side in turn; west is no mirrored east.
    for f in paint.TURNED:
        for i, h in enumerate("nesw"):
            yield f"tiles/paint/{f.__name__}_{h}", lambda f=f, i=i: f(i)
    # What joins its neighbours: one for each set of sides, and by itself.
    joined = [(ground, n) for n in ("wall", "rock", "roof")]
    joined += [(openings, n) for n in ("door_closed", "door_open", "airlock_sealed", "airlock_open", "window",
                                       "window_broken", "roof_window", "roof_door", "roof_airlock")]
    for module, name in joined:
        f = getattr(module, name)
        yield f"tiles/{name}", lambda f=f: f(0)
        for mask in range(16):
            yield f"tiles/{name}/{name}_{mask_name(mask)}", lambda f=f, m=mask: f(m)
    # What fills only part of its tile, half a tile taller than it.
    for shape, solid in shaped.shapes():
        for kind, f in shaped.FACED.items():
            for mask in shaped.ends(solid):
                yield f"tiles/shaped/{kind}/{shape}_{mask_name(mask)}", lambda f=f, s=solid, m=mask: f(s, m)
        if shape.startswith("slant"):
            for mask in shaped.ends(solid):
                yield f"tiles/shaped/rock/{shape}_{mask_name(mask)}", lambda s=solid, m=mask: shaped.shaped_rock(s, m)
        for kind, f in shaped.ROOFS.items():
            yield f"tiles/shaped/{kind}/{shape}", lambda f=f, s=solid: f(s)
    # Ore, laid over rock.
    for grain in veins.GRAINS:
        for mask in range(16):
            yield f"tiles/veins/{grain}_{mask_name(mask)}", lambda g=grain, m=mask: veins.vein(g, m)
    yield "tiles/veins/glint", veins.glint
    # Laid over a window: `_s` in a wall going east and west, `_e` north and south.
    for h, up in (("s", False), ("e", True)):
        yield f"tiles/window_glass_{h}", lambda up=up: openings.window_glass(up)
        yield f"tiles/window_broken_glass_{h}", lambda up=up: openings.window_broken_glass(up)
        for i, stage in enumerate(("light", "medium", "heavy")):
            yield f"tiles/damage/glass_{stage}_{h}", lambda i=i, up=up: ways.damage_glass(i, up)
    for i, stage in enumerate(("light", "medium", "heavy")):
        yield f"tiles/damage/structure_{stage}", lambda i=i: ways.damage_structure(i)
        yield f"tiles/damage/machine_{stage}", lambda i=i: ways.damage_machine(i)

    for f in (crops.sprout, crops.dead):
        yield f"tiles/crops/{f.__name__}", lambda f=f: _bare(f)
    for name, f in crops.KINDS.items():
        for ripe, stage in enumerate(("young", "ripe")):
            yield f"tiles/crops/{name}_{stage}", lambda f=f, ripe=ripe: _bare(lambda c: f(c, bool(ripe)))

    switched = [(machines, n) for n in ("machine", "sensor_console", "refinery", "fabricator")]
    plain = [(machines, n) for n in ("helm", "gas_pump", "logic_box", "gas_filter", "air_supply", "air_vent", "air_intake", "pipe_valve", "gas_tank", "water_melter", "water_tank", "stove", "battery", "recharger", "oxygen_generator")]
    plain += [(games, "arcade")]
    plain += [(furniture, n) for n in ("lamp", "locker", "table", "bunk", "medical_bed", "operating_table",
                                       "iv_stand", "sleeper", "body_scanner", "hydroponics", "vent")]
    plain += [(morgue, n) for n in ("morgue_drawers", "morgue_slab", "incinerator")]
    for h in HEADINGS:
        for name in ("morgue_drawers", "incinerator"):
            f = getattr(morgue, name)
            yield f"tiles/{name}_on_{h}", lambda f=f, h=h: on_deck(lambda c: f(c, h, True))
        for lit, on in (("", False), ("_on", True)):
            yield f"tiles/ejection_chute{lit}_{h}", lambda h=h, on=on: _bare(lambda c: morgue.ejection_chute(c, h, on))
        for module, name in switched + plain:
            f = getattr(module, name)
            yield f"tiles/{name}_{h}", lambda f=f, h=h: on_deck(lambda c: f(c, h))
        for module, name in switched:
            f = getattr(module, name)
            yield f"tiles/{name}_off_{h}", lambda f=f, h=h: on_deck(lambda c: f(c, h, False))
        for f in (hull.telescope, hull.passive_radar, hull.active_radar, hull.mining_module, hull.engine):
            yield f"tiles/{f.__name__}_{h}", lambda f=f, h=h: item(lambda c: f(c, h))
        for f in (hull.laser_turret, machines.storage, ways.stairs, ways.ramp):
            yield f"tiles/{f.__name__}_{h}", lambda f=f, h=h: _bare(lambda c: f(c, h))
    yield "tiles/ship_frame", lambda: item(hull.ship_frame)
    yield "tiles/laser_turret_base_s", lambda: _bare(hull.turret_base)
    yield "tiles/machine_broken", lambda: on_deck(machines.machine_broken)
    for name in ("signal_button", "signal_switch", "signal_switch_on", "signal_sensor"):
        yield f"tiles/{name}", lambda f=getattr(machines, name): on_deck(f)
    yield "tiles/ore_bin", lambda: on_deck(machines.ore_bin)
    yield "tiles/card_table", lambda: on_deck(games.card_table)
    yield "tiles/cable_riser", lambda: on_deck(ways.cable_riser)
    for which in ("up", "down", "both"):
        yield f"tiles/ladder_{which}", lambda w=which: ways.ladder(w)
    yield "tiles/site", ways.site
    yield "tiles/pipe", lambda: ways.pipe(10)
    for mask in range(16):
        for name in ways.PIPES:
            yield f"subfloor/{name}/{name}_{mask_name(mask)}", lambda n=name, m=mask: ways.layer_pipe(n, m)
        for name in ways.CABLES:
            yield f"subfloor/{name}/{name}_{mask_name(mask)}", lambda n=name, m=mask: ways.cable(n, m)
        for name in ways.WIRES:
            yield f"subfloor/{name}/{name}_{mask_name(mask)}", lambda n=name, m=mask: ways.signal_wire(n, m)
        yield f"tiles/pipe/pipe_{mask_name(mask)}", lambda m=mask: ways.pipe(m)
        if mask:
            yield f"tiles/open_edge/open_edge_{mask_name(mask)}", lambda m=mask: ways.open_edge(m)


def draw_share(share, shares, to, only):
    """Draw every `shares`th picture from number `share`; how many it was."""
    n = 0
    for i, (path, draw) in enumerate(pictures()):
        if i % shares != share or only not in path:
            continue
        c = draw()
        file = to / f"{path}.png"
        file.parent.mkdir(parents=True, exist_ok=True)
        c.image().save(file, optimize=True)
        n += 1
        glow = c.glow()
        if glow:
            glow.image().save(file.with_name(f"{file.stem}_glow.png"), optimize=True)
    return n


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--to", type=Path, default=OUT)
    args.add_argument("--only", default="", help="draw just the pictures with this in their path")
    args = args.parse_args()
    shares = max(1, (os.cpu_count() or 2) - 2)
    with ProcessPoolExecutor(shares) as pool:
        jobs = [pool.submit(draw_share, i, shares, args.to, args.only) for i in range(shares)]
        print(f"{sum(job.result() for job in jobs)} pictures")


if __name__ == "__main__":
    main()
