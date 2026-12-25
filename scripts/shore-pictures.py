"""The README's pictures of Shore: what the app's own code drew, put together
on one of its city photos.

    python scripts/shore-pictures.py <folder of the build's shots.zip>   (needs Pillow)

The tests called `turkish_picture_...` draw the pieces, with made-up content.
"""
import glob
import os
import re
import sys

from PIL import Image, ImageEnhance, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "docs", "shore")
PHOTO = os.path.join(ROOT, "src", "wallpaper", "own", "new-york-dusk.jpg")
S = 2  # pixels to a DIP
EDGE = 12  # from the screen's edges


def piece(folder, name):
    path = glob.glob(os.path.join(folder, f"{name}-[0-9]*x[0-9]*.raw"))[0]
    size = tuple(int(n) for n in re.search(r"-(\d+)x(\d+)\.raw$", path).groups())
    with open(path, "rb") as f:
        return Image.frombuffer("RGBA", size, f.read(), "raw", "BGRa", 0, 1)


def desk(w, h):
    img = Image.open(PHOTO).convert("RGB")
    k = max(w * S / img.width, h * S / img.height)
    img = img.resize((round(img.width * k), round(img.height * k)), Image.LANCZOS)
    x, y = (img.width - w * S) // 2, (img.height - h * S) // 2
    return ImageEnhance.Brightness(img.crop((x, y, x + w * S, y + h * S))).enhance(0.92).convert("RGBA")


def put(img, what, y):
    """In the middle, `y` DIP from the top (or, below 0, from the bottom)."""
    at = ((img.width - what.width) // 2, y * S if y >= 0 else img.height - what.height + y * S)
    shade = Image.new("RGBA", img.size)
    shade.paste((4, 20, 28, 110), (at[0], at[1] + 6 * S), what.getchannel("A"))
    img.alpha_composite(shade.filter(ImageFilter.GaussianBlur(10 * S)))
    img.alpha_composite(what, at)


CITIES = ["istanbul", "london", "paris", "tokyo", "hong-kong", "seoul", "singapore", "moscow", "barcelona", "new-york", "new-year"]


def cities(folder):
    """The dock of every city theme, one under the other on an evening sky."""
    docks = [piece(folder, f"shore-city-{c}") for c in CITIES]
    gap = 16 * S
    w = max(d.width for d in docks) + 2 * gap
    img = Image.new("RGBA", (w, sum(d.height + gap for d in docks) + gap))
    for y in range(img.height):
        t = y / img.height
        img.paste((round(150 + 60 * t), round(172 + 10 * t), round(196 - 20 * t), 255), (0, y, w, y + 1))
    y = gap
    for d in docks:
        img.alpha_composite(d, ((w - d.width) // 2, y))
        y += d.height + gap
    img = img.convert("RGB")
    img = img.resize((1230, round(img.height * 1230 / w)), Image.LANCZOS)
    img.save(os.path.join(OUT, "themes.jpg"), quality=90, optimize=True)


def main(folder):
    scenes = {
        "island": (980, 560, [("tr-calendar", EDGE), ("shore-dock", -EDGE)]),
        "start": (980, 680, [("shore-start", -EDGE - 100 - EDGE), ("shore-dock", -EDGE)]),
        "cities": (860, 394, [("tr-wallpapers", EDGE)]),
        "widgets": (860, 394, [("tr-widgets", EDGE)]),
        "ready-texts": (860, 394, [("tr-ready", EDGE)]),
    }
    for name, (w, h, what) in scenes.items():
        img = desk(w, h)
        for one, y in what:
            put(img, piece(folder, one), y)
        img = img.convert("RGB").resize((w * 3 // 2, h * 3 // 2), Image.LANCZOS)
        img.save(os.path.join(OUT, f"{name}.jpg"), quality=90, optimize=True)

    cities(folder)


# The README is in English.
main(os.path.join(sys.argv[1], "english"))
