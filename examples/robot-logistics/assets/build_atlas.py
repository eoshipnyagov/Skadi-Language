"""Pack the project's editable PNG files for Skadi Canvas."""

import argparse
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile

from PIL import Image


ROOT = Path(__file__).resolve().parent
SOURCE = ROOT / "source"
SIZE = 32
TILES = {
    "ground": (4, 2, 1, 1),
    "road": (3, 5, 1, 1),
    "quarry": (10, 9, 1, 1),
    "workshop": (2, 3, 2, 2),
    "warehouse": (8, 3, 2, 2),
    "cart": (2, 9, 2, 2),
}
ATLAS_ORDER = (*TILES, "lander", "processor", "panel")


def import_tiles(archive_path):
    SOURCE.mkdir(exist_ok=True)
    with ZipFile(archive_path) as archive:
        for name, (x, y, width, height) in TILES.items():
            path = SOURCE / f"{name}.png"
            if path.exists():
                continue
            sprite = Image.new("RGBA", (width * 16, height * 16))
            for row in range(height):
                for col in range(width):
                    index = (y + row) * 12 + x + col
                    with Image.open(BytesIO(archive.read(f"Tiles/tile_{index:04}.png"))) as tile:
                        sprite.paste(tile.convert("RGBA"), (col * 16, row * 16))
            sprite.resize((SIZE, SIZE), Image.Resampling.NEAREST).save(path)
        license_path = ROOT / "KENNEY-LICENSE.txt"
        if not license_path.exists():
            license_path.write_bytes(archive.read("License.txt"))


def build():
    atlas = Image.new("RGBA", (SIZE * len(ATLAS_ORDER), SIZE))
    for index, name in enumerate(ATLAS_ORDER):
        with Image.open(SOURCE / f"{name}.png") as sprite:
            if sprite.size != (SIZE, SIZE):
                raise ValueError(f"{name}.png must be {SIZE}x{SIZE} pixels")
            atlas.paste(sprite.convert("RGBA"), (index * SIZE, 0))
    (ROOT / "yard.rgba").write_bytes(atlas.tobytes())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--import-kenney", type=Path, metavar="TINY_CITY_ZIP")
    args = parser.parse_args()
    if args.import_kenney:
        import_tiles(args.import_kenney)
    build()
