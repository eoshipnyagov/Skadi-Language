"""Create the original 32-pixel field-colony sprites."""

import argparse

from PIL import Image, ImageDraw

from build_atlas import SOURCE, build


INK = "#13212a"
STEEL = "#527080"
LIGHT = "#b8c9c7"
WHITE = "#edf1de"
TEAL = "#62d9c4"
AMBER = "#e5ad67"
SHADOW = (12, 24, 26, 108)


def draw_sprite(name):
    image = Image.new("RGBA", (32, 32))
    art = ImageDraw.Draw(image)
    box = art.rectangle
    poly = art.polygon
    if name == "ground":
        box((0, 0, 31, 31), "#334943")
        for x, y in [(3, 7), (17, 5), (26, 15), (9, 24)]:
            box((x, y, x + 2, y), "#4c6052")
        return image
    if name == "road":
        box((0, 12, 31, 19), "#8c7759")
        box((0, 13, 31, 17), "#a38c66")
        return image
    art.ellipse((1, 21, 30, 30), fill=SHADOW)
    if name == "lander":
        for x in (4, 25):
            box((x - 1, 13, x + 3, 26), INK)
            box((x, 24, x + 4, 25), STEEL)
        poly([(8, 7), (23, 7), (28, 13), (28, 23), (23, 27), (8, 27), (4, 23), (4, 13)], fill=INK)
        poly([(9, 8), (22, 8), (26, 13), (26, 20), (22, 23), (9, 23), (6, 20), (6, 13)], fill=LIGHT)
        box((10, 11, 21, 14), STEEL)
        box((11, 11, 20, 12), TEAL)
        box((12, 18, 19, 25), INK)
        box((13, 18, 18, 21), AMBER)
        box((15, 3, 16, 8), STEEL)
        box((15, 3, 16, 4), TEAL)
        return image
    if name == "cart":
        box((6, 9, 25, 24), INK)
        box((7, 21, 11, 26), STEEL)
        box((20, 21, 24, 26), STEEL)
        poly([(6, 13), (10, 7), (21, 7), (25, 13), (25, 21), (6, 21)], fill=LIGHT, outline=INK)
        box((10, 9, 21, 12), "#346979")
        box((11, 9, 20, 10), TEAL)
        box((10, 15, 21, 20), "#637982")
        box((7, 16, 8, 17), AMBER)
        box((23, 16, 24, 17), AMBER)
        return image
    if name == "panel":
        box((12, 13, 19, 26), INK)
        box((7, 24, 24, 25), STEEL)
        poly([(6, 6), (27, 6), (29, 21), (3, 21)], fill=INK)
        poly([(7, 8), (26, 8), (27, 19), (5, 19)], fill="#377b96")
        art.line([(6, 13), (27, 13)], fill="#78bdd1")
        art.line([(13, 8), (12, 19)], fill="#78bdd1")
        art.line([(20, 8), (21, 19)], fill="#78bdd1")
        return image
    box((4, 10, 27, 26), INK)
    box((5, 12, 26, 24), STEEL)
    box((5, 23, 26, 24), "#324c59")
    if name == "quarry":
        poly([(4, 15), (9, 9), (22, 9), (28, 15), (24, 23), (7, 23)], fill="#263c42")
        poly([(6, 15), (11, 10), (21, 10), (26, 15), (23, 20), (8, 20)], fill="#765742")
        art.line([(9, 9), (14, 4), (22, 5), (24, 13)], fill=INK, width=4)
        art.line([(9, 9), (14, 4), (22, 5), (24, 13)], fill=AMBER, width=2)
        box((21, 13, 25, 17), LIGHT)
        box((22, 17, 24, 19), INK)
        return image
    if name == "processor":
        for x in (7, 19):
            art.ellipse((x - 1, 5, x + 6, 14), fill=INK)
            art.ellipse((x, 6, x + 5, 12), fill="#75a4aa")
            art.line([(x + 1, 7), (x + 4, 7)], fill=WHITE)
        box((7, 15, 24, 20), INK)
        box((9, 16, 22, 18), TEAL)
        box((13, 21, 18, 26), LIGHT)
        return image
    if name == "workshop":
        poly([(4, 13), (10, 7), (23, 7), (27, 13)], fill=LIGHT, outline=INK)
        box((20, 5, 23, 12), INK)
        box((20, 5, 22, 7), AMBER)
        box((9, 15, 22, 23), INK)
        box((11, 17, 20, 20), "#c57552")
        box((13, 17, 18, 18), AMBER)
        return image
    poly([(3, 13), (8, 7), (23, 7), (28, 13)], fill="#88a29e", outline=INK)
    for y in (15, 19):
        for x in (7, 15, 23):
            box((x, y, x + 3, y + 2), LIGHT)
            box((x, y + 2, x + 3, y + 2), "#668c89")
    return image


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--replace", action="store_true", help="Overwrite existing editable PNGs.")
    options = parser.parse_args()
    SOURCE.mkdir(exist_ok=True)
    for sprite in ("ground", "road", "quarry", "workshop", "warehouse", "cart", "lander", "processor", "panel"):
        target = SOURCE / f"{sprite}.png"
        if options.replace or not target.exists():
            draw_sprite(sprite).save(target)
    build()
