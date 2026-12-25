# Draws Shore's icon: an islet floating over the sea, and the beach.
# Writes res/shore.ico, every size drawn on its own (the smallest with less in
# it), and res/shore.svg, the same in lines for the Settings window.
#
#   python scripts/shore-icon.py
import math
import os

from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SIZES = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]
N = 1024
SKY, SEA, FOAM, SAND, DEEP = "#8ED3DA", "#1C8F9B", "#FFFFFF", "#F4D596", "#0C3D4D"


def wave(y, high, start):
    """The top edge of a band, from left to right."""
    return [(x, y + high * math.sin(start + x / N * 2 * math.pi)) for x in range(0, N + 1, 32)]


SEA_TOP = 470
FOAM_LINE = wave(700, 46, 0.4)
SAND_LINE = [(x, y + 52) for x, y in FOAM_LINE]


def draw(size):
    small = size <= 24
    img = Image.new("RGB", (N, N), SKY)
    d = ImageDraw.Draw(img)
    d.rectangle((0, SEA_TOP, N, N), fill=SEA)
    if not small:
        d.polygon(FOAM_LINE + [(N, N), (0, N)], fill=FOAM)
    d.polygon((FOAM_LINE if small else SAND_LINE) + [(N, N), (0, N)], fill=SAND)
    if small:
        d.rounded_rectangle((170, 230, 854, 470), 120, fill=DEEP)
    else:
        d.rounded_rectangle((222, 250, 802, 440), 95, fill=DEEP)
        d.ellipse((282, 300, 372, 390), fill=SAND)
    edge = 0 if small else 40
    mask = Image.new("L", (N, N), 0)
    ImageDraw.Draw(mask).rounded_rectangle((edge, edge, N - 1 - edge, N - 1 - edge), 226, fill=255)
    out = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    out.paste(img, (0, 0), mask)
    return out.resize((size, size), Image.LANCZOS)


def svg():
    # Direct2D's SVG has no clip paths: each band is cut to the rounded square.
    def cut(line):
        inside = [(x, y) for x, y in line if 40 < x < 984]
        points = " L".join(f"{x} {y:.0f}" for x, y in [(40, line[1][1])] + inside + [(984, line[-2][1])])
        return f"M{points} A226 226 0 0 1 758 984 H266 A226 226 0 0 1 40 758 Z"

    sea = f"M40 {SEA_TOP} H984 V758 A226 226 0 0 1 758 984 H266 A226 226 0 0 1 40 758 Z"
    return f"""<svg viewBox="40 40 944 944" xmlns="http://www.w3.org/2000/svg">
  <rect x="40" y="40" width="944" height="944" rx="226" ry="226" fill="{SKY}"/>
  <path d="{sea}" fill="{SEA}"/>
  <path d="{cut(FOAM_LINE)}" fill="{FOAM}"/>
  <path d="{cut(SAND_LINE)}" fill="{SAND}"/>
  <rect x="222" y="250" width="580" height="190" rx="95" ry="95" fill="{DEEP}"/>
  <circle cx="327" cy="345" r="45" fill="{SAND}"/>
</svg>
"""


def main():
    frames = [draw(s) for s in SIZES]
    frames[-1].save(os.path.join(ROOT, "res", "shore.ico"), sizes=[(s, s) for s in SIZES], append_images=frames[:-1])
    with open(os.path.join(ROOT, "res", "shore.svg"), "w", encoding="utf-8", newline="\n") as f:
        f.write(svg())
    os.makedirs(os.path.join(ROOT, "docs", "shore"), exist_ok=True)
    frames[-1].save(os.path.join(ROOT, "docs", "shore", "simge.png"))


if __name__ == "__main__":
    main()
