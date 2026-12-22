"""Draws the Assistant: the plain crew picture in a grey jumpsuit. Run from
the repository's root:

    python art/crew/make_assistant.py
"""
from PIL import Image

FOLDER = "assets/sprites/entities/"


def grey(pixel):
    """The jumpsuit's blues as greys, a little lighter; the rest as it is."""
    r, g, b, a = pixel
    if a == 0 or b < r + 25 or b < 70:
        return pixel
    v = min(255, int((r + 2 * g + b) / 4 * 1.25) + 12)
    return (v, v + 2, min(255, v + 10), a)


for side in "sne":
    img = Image.open(f"{FOLDER}crew_{side}.png").convert("RGBA")
    img.putdata([grey(p) for p in img.getdata()])
    img.save(f"{FOLDER}crew_assistant_{side}.png")
