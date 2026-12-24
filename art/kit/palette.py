"""The one palette: a ramp per material, dark to light, seven steps each.

Shadows lean cool and lights lean warm. Step 3 is a material's own colour,
0 its outline, 6 a glint. Nothing is drawn in a colour that is not here.
"""


def _ramp(text):
    return [tuple(int(c[i:i + 2], 16) for i in (0, 2, 4)) for c in text.split()]


INK = (11, 13, 23)

STEEL = _ramp("1d2233 333c50 4e5a70 6f7d94 95a3b7 bfcad8 eaf0f4")
GUN = _ramp("10121d 1a1e2b 282d3e 3a4157 525b74 747f98 a2adc0")
HULL = _ramp("12152a 1c213c 2a3152 3b4469 525d86 717da5 9ca8c8")
DECK = _ramp("4c505e 666b78 7d828e 9195a0 a3a7af b6b9be cdcfd0")
WHITE = _ramp("3f4862 74809a a0adc0 c9d3dd e2e9ec f4f7f5 ffffff")
RED = _ramp("350f20 64162b 962336 c8393d e6624c f89a74 ffd3ab")
ORANGE = _ramp("45191a 78301c b0501f de7a27 f6a53d ffcc68 ffebae")
YELLOW = _ramp("4d2c17 86541a c0861d e8b32a fad64e fff091 fffbd0")
GREEN = _ramp("0f2a2c 174739 206d44 3a994b 6cc457 aae46f e0f9a4")
TEAL = _ramp("0c2538 10465a 13717b 22a598 50d8b9 9ef6d6 e4fff4")
BLUE = _ramp("121940 1b2f6c 25509e 3479ce 52a8ee 8fd4fc d2f3ff")
PURPLE = _ramp("21113d 3c1e67 613094 8c4bbf b877e0 dcaaf3 f7deff")
BROWN = _ramp("27141f 45242e 6a3934 935a3f ba7f4f daa86d f3d39a")
SKIN = _ramp("4d2430 80413f b06853 d69370 eeba90 fcdab4 fff0d8")
OLIVE = _ramp("1f211d 363826 535431 75743f 9b9656 c1b97a e4dda9")
ROCK = _ramp("1b1824 2b2632 413944 5b5158 796d70 998d8a bdb1a7")
FLESH = _ramp("42122c 741f40 a93a55 d5636c ee918b fcc1b1 ffe6da")
GLASS = _ramp("16303f 25505f 3f7d8a 69aeb4 9dd6d3 cdf2ea f3fffb")
SAND = _ramp("3b2a2f 655046 917a5f b8a27c d4c29c eadfbf fbf6e2")

RAMPS = {k: v for k, v in list(globals().items())
         if k.isupper() and isinstance(v, list)}
COLOURS = {INK} | {c for r in RAMPS.values() for c in r}
