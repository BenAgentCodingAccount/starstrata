"""What people play with in their free time."""
from kit import *

from .machines import T, feet, screen, vents


def _card(c, x, y, pip, down=False):
    """A card lying on a table, its face or its back up."""
    c.rect(x, y, 3, 4, INK if down else WHITE[2]).rect(x, y, 2.5, 3.5, BLUE[4] if down else WHITE[6])
    if down:
        c.rect(x + .5, y + .5, 1.5, 2.5, BLUE[2])
    else:
        c.pin(pip, (x + .5, y + .5), (x + 1, y + 1.5), (x + 1.5, y + 2.5))


def card_table(c):
    """A round table topped with felt, a game laid out on it."""
    for x in (5, 24):
        c.add(box(x, 20, x + 3, 30, .6), GUN, 3, round=1)
    c.add(ellipse(16, 16, 14.4, 12.6), BROWN, 2, round=1.4)
    c.add(ellipse(16, 14.6, 14.4, 12), BROWN, 4, round=1.4)
    c.flat(ellipse(16, 14.6, 11.8, 9.6), GREEN[1])
    c.flat(ellipse(16, 15, 11.4, 9.1), GREEN[2])
    c.flat(cut(ellipse(16, 14.8, 8.8, 6.8), ellipse(16, 14.8, 8.3, 6.3)), GREEN[3])
    # The cards played, two hands face down, and the stakes.
    for x, pip in ((10.5, RED[4]), (14.5, INK), (18.5, RED[4])):
        _card(c, x, 13, pip)
    for x in (13, 16.5):
        _card(c, x, 6.5, INK, down=True)
        _card(c, x, 19, INK, down=True)
    for x, y, ramp in ((7.6, 11, RED), (24, 12.4, BLUE), (23, 17.6, YELLOW), (8.6, 18.4, WHITE)):
        c.add(ellipse(x, y + .6, 1.7, 1.4), ramp, 2, round=.5)
        c.flat(ellipse(x, y, 1.5, 1.1), ramp[5]).pin(ramp[2], (x - .5, y - .5))


def arcade(c, h):
    """A game in a tall cabinet: its name lit over the screen, the stick and
    the buttons below."""
    if h == "s":
        c.add(box(4, 2, 28, 30, 1.6), PURPLE, 3, round=1.4)
        c.rect(6, 4, 20, 4, INK).rect(6.5, 4.5, 19, 3, on(ORANGE[3]))
        for x, w in ((8, 2), (11, 3), (15, 2), (18, 3), (22, 2)):
            c.rect(x, 5, w, 2, on(YELLOW[6]))
        screen(c, 8, 10, 16, 9, ["..r.r.r.r.r.r...", "...r.r.r.r.r....", "................", ".....w..........",
                                  "..........w.....", ".gg...gg....gg..", "................", ".......tt.......",
                                  "......tttt......"], T, on(BLUE[0]))
        c.add(poly((5, 20.4), (27, 20.4), (28.6, 25), (3.4, 25)), GUN, 4, round=1)
        c.rect(9.5, 20.5, 1, 2.5, STEEL[5]).flat(circle(10, 20.4, 1.3), RED[4]).pin(RED[6], (9.5, 19.5))
        for x, ramp in ((17, YELLOW), (20, GREEN), (23, BLUE)):
            c.flat(ellipse(x, 22.6, 1.1, .8), on(ramp[5]))
        # The coin door.
        c.rect(12, 26, 8, 3.5, PURPLE[1]).rect(12.5, 26.5, 7, 2.5, GUN[2])
        c.rect(14, 27, .5, 1.5, on(ORANGE[5])).rect(17.5, 27, .5, 1.5, on(ORANGE[5]))
        c.rect(5, 3, 22, .5, PURPLE[5])
    elif h == "n":
        c.add(box(4, 2, 28, 30, 1.6), PURPLE, 2, round=1.4)
        c.rect(6, 4, 20, 1, PURPLE[4])
        c.add(box(8, 9, 24, 25, .8), PURPLE, 1, round=1)
        vents(c, 10, 11, 12, 5, GUN)
        screws(c, PURPLE, (8.5, 9.5), (22.5, 9.5), (8.5, 23), (22.5, 23), base=2)
        c.rect(22, 25, 1, 4, INK)
    else:
        c.add(poly((5, 2), (23, 2), (24, 9), (19, 11), (20, 19), (28, 21), (28, 30), (5, 30)), PURPLE, 3, round=1.4)
        # A bolt of paint down its side.
        c.flat(poly((8, 6), (14, 6), (11.6, 13), (16, 13), (9, 25), (11, 16), (7, 16)), YELLOW[4])
        c.rect(21, 3.5, 1.5, 4.5, on(YELLOW[5])).rect(19.5, 11.5, 1, 7, on(TEAL[4]))
        c.rect(23, 17, 1, 3, STEEL[5]).flat(circle(23.4, 16.6, 1.3), RED[4])
        c.rect(26, 24, 1, 4, GUN[2])
    feet(c, 6, 26, 30)
