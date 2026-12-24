"""The last touches every kind of picture gets."""
from kit import *

from .ground import floor


def item(draw):
    """A loose item: its line, nothing under it."""
    c = Canvas()
    draw(c)
    return c.outline()


def on_deck(draw):
    """Something standing on a floor plate, with a shadow to its lower
    right."""
    c = Canvas()
    draw(c)
    c.outline()
    deck = floor()
    shade = set()
    for x, y in c.px:
        for d in ((1, 1), (2, 1), (1, 2)):
            shade.add((x + d[0], y + d[1]))
    for p in shade:
        if p in deck.px and p not in c.px:
            deck.px[p] = DECK[2]
    return deck.over(c)
