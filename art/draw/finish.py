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
    k = c.fine
    reach = [(i, j) for i in range(1, 2 * k + 1) for j in range(1, 2 * k + 1) if i + j <= 3 * k]
    shade = set()
    for x, y in c.px:
        shade.update((x + i, y + j) for i, j in reach)
    for p in shade:
        if p in deck.px and p not in c.px:
            deck.px[p] = DECK[2]
    return deck.over(c)
