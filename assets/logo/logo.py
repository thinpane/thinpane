"""Draws the logo, a p of two sheets of glass, and the name.

    pip install numpy pillow fonttools
    python logo.py Figtree.ttf

It replaces the pictures in this folder, and the website's icon.
Figtree is the variable font from https://github.com/google/fonts/tree/main/ofl/figtree
"""

import sys
from pathlib import Path

import numpy as np
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from PIL import Image

# The sheets are 2 tall at most, and seen from CAMERA away
TURN, TILT, CAMERA = np.radians(30), np.radians(11), 7
THICKNESS, CORNER, BEVEL = 0.15, 0.035, 0.01
GRID, EXTENT = 1000, 1.25
CHUNK = 50_000  # rays at once, which fit in the processor's cache


def parse(color):
    """A colour as light, which is what can be mixed."""
    return np.array([int(color[i : i + 2], 16) / 255 for i in (1, 3, 5)]) ** 2.2


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def inset(outline, by):
    """Moves each side of an outline, which goes clockwise, towards the inside."""
    side = np.roll(outline, -1, 0) - outline
    normal = np.stack([side[:, 1], -side[:, 0]], 1) / np.linalg.norm(side, axis=1, keepdims=True)
    before = np.roll(normal, 1, 0)
    return outline + by * (normal + before) / (1 + (normal * before).sum(1, keepdims=True))


def distances(outline):
    """How far each point of a grid is from an outline with rounded corners. Negative is inside."""
    outline = inset(outline, CORNER)
    y, x = np.mgrid[0:GRID, 0:GRID] / (GRID - 1) * 2 * EXTENT - EXTENT
    nearest, inside = np.full(x.shape, np.inf), np.zeros(x.shape, bool)
    for a, b in zip(outline, np.roll(outline, -1, 0)):
        dx, dy = b - a
        t = np.clip(((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy), 0, 1)
        nearest = np.minimum(nearest, np.hypot(x - a[0] - t * dx, y - a[1] - t * dy))
        if dy:
            inside ^= ((a[1] > y) != (b[1] > y)) & (x < dx * (y - a[1]) / dy + a[0])
    return np.where(inside, -nearest, nearest) - CORNER


def draw(outlines, colors, edge, background, size, fill):
    """Draws sheets of glass: clear faces, and ground edges that are matte.

    `colors` go from top to bottom, `edge` is how much of which colour is mixed into them at the
    edges, and `fill` is how much of the picture the sheets take.
    """
    colors, background = [parse(c) for c in colors], parse(background)
    c, s, ct, st = np.cos(TURN), -np.sin(TURN), np.cos(-TILT), np.sin(-TILT)
    to_world = np.array([[1, 0, 0], [0, ct, -st], [0, st, ct]]) @ np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])
    grids = [distances(o) for o in outlines]
    half = THICKNESS / 2

    # Frame what is seen exactly
    corners = np.concatenate([np.c_[o, np.full(len(o), z)] for o in outlines for z in (-half, half)]) @ to_world.T
    seen = corners[:, :2] * CAMERA / (CAMERA - corners[:, 2:])
    low, high = seen.min(0), seen.max(0)
    samples = 3
    n = size * samples
    v, u = ((np.mgrid[0:n, 0:n] + 0.5) / n - 0.5) * (high - low).max() / fill
    middle = (low + high) / 2
    ray = np.stack([u + middle[0], middle[1] - v, np.full_like(u, -CAMERA)], -1).reshape(-1, 3)
    ray = ray / np.linalg.norm(ray, axis=1, keepdims=True) @ to_world
    eye = np.array([0, 0, CAMERA]) @ to_world

    def distance(p):
        gx, gy = (np.clip((p[:, :2] + EXTENT) / (2 * EXTENT), 0, 0.9999) * (GRID - 1)).T
        x, y = gx.astype(int), gy.astype(int)
        gx, gy = gx - x, gy - y
        result = np.inf
        for grid in grids:
            top = grid[y, x] * (1 - gx) + grid[y, x + 1] * gx
            bottom = grid[y + 1, x] * (1 - gx) + grid[y + 1, x + 1] * gx
            a, b = top * (1 - gy) + bottom * gy + BEVEL, np.abs(p[:, 2]) - half + BEVEL
            outside = np.hypot(np.maximum(a, 0), np.maximum(b, 0))
            result = np.minimum(result, np.minimum(np.maximum(a, b), 0) + outside - BEVEL)
        return result

    height = np.concatenate(outlines)[:, 1]
    amount, tint, brightness = edge
    light = np.array([0.62, 0.55, 0.56])

    def trace(ray):
        """Follows each ray until it meets a sheet, and says which ones do and their colours."""
        t, hit, live = np.full(len(ray), CAMERA - 1.6), np.zeros(len(ray), bool), np.arange(len(ray))
        while len(live):
            step = distance(eye + ray[live] * t[live, None])
            t[live] += step
            hit[live[step < 4e-4]] = True
            live = live[(step >= 4e-4) & (t[live] < CAMERA + 1.6)]

        ray = ray[hit]
        p = eye + ray * t[hit, None]
        corners = np.array([[1, -1, -1], [-1, -1, 1], [-1, 1, -1], [1, 1, 1]])
        normal = sum(k * distance(p + k * 2e-3)[:, None] for k in corners)
        normal /= np.linalg.norm(normal, axis=1, keepdims=True)

        down = (height.max() - p[:, 1]) / (height.max() - height.min())
        color = np.stack([np.interp(down, [0, 0.5, 1], [k[i] for k in colors]) for i in range(3)], 1)

        lit = brightness * (0.62 + 0.48 * np.clip(normal @ to_world.T @ light, -0.4, 1))
        ground = (color * (1 - amount) + np.array(tint) * amount) * lit[:, None]
        # The polished corner between them shines
        shine = 0.12 * np.exp(-(((np.abs(normal[:, 2]) - 0.8) / 0.1) ** 2))
        color = np.where(np.abs(normal[:, 2:]) < 0.6, ground, color * 1.25) + shine[:, None]

        # Bright colours get closer to white instead of being cut off
        color = np.where(color > 0.75, 0.75 + 0.25 * (1 - np.exp(-(color - 0.75) / 0.25)), color)
        return hit, color

    picture = np.tile(background, (n * n, 1))
    for start in range(0, n * n, CHUNK):
        hit, color = trace(ray[start : start + CHUNK])
        picture[start : start + CHUNK][hit] = color
    picture = picture.reshape(size, samples, size, samples, 3).mean((1, 3)) ** (1 / 2.2)
    return Image.fromarray((picture * 255).round().astype(np.uint8))


def write_name(font_path, path, words, ink, colors, vertical=False):
    """Writes the name: the first word is thin, the second is bold and has the colours."""
    font = TTFont(font_path)
    x, parts, boxes = 0, [], []
    for word, weight in zip(words, (300, 700)):
        instance = instantiateVariableFont(TTFont(font_path), {"wght": weight})
        glyphs, names = instance.getGlyphSet(), instance.getBestCmap()
        pen, bounds = SVGPathPen(glyphs, lambda v: f"{v:.0f}"), BoundsPen(glyphs)
        for letter in word:
            glyph = glyphs[names[ord(letter)]]
            for target in (pen, bounds):
                glyph.draw(TransformPen(target, (1, 0, 0, -1, x, 0)))
            x += glyph.width - font["head"].unitsPerEm / 100
        parts.append(pen.getCommands())
        boxes.append(bounds.bounds)
    (left, top, _, low), (start, top2, right, low2) = boxes
    top, low = min(top, top2), max(low, low2)
    line = f'x1="0" y1="{top2:.0f}" x2="0" y2="0"' if vertical else f'x1="{start:.0f}" y1="0" x2="{right:.0f}" y2="0"'
    stops = "".join(f'\n    <stop offset="{i / 2:g}" stop-color="{c}"/>' for i, c in enumerate(colors))
    path.write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{left:.0f} {top:.0f} {right - left:.0f} {low - top:.0f}"'
        f' role="img" aria-label="{"".join(words).capitalize()}">\n'
        f'  <linearGradient id="colors" gradientUnits="userSpaceOnUse" {line}>{stops}\n  </linearGradient>\n'
        f'  <path fill="{ink}" d="{parts[0]}"/>\n  <path fill="url(#colors)" d="{parts[1]}"/>\n</svg>\n'
    )


def p(gap):
    """The stem and the bowl."""
    stem = [(-0.6, 0.8), (-0.21, 0.8), (-0.21, -0.83), (-0.6, -0.83)]
    angles = np.radians(np.linspace(90, -90, 60))[:, None]
    arc = np.c_[np.cos(angles), np.sin(angles)]
    left, middle = -0.21 + gap, np.array([gap, 0.235])
    outer, inner = middle + 0.55 * arc, middle + 0.18 * arc[::-1]
    bowl = np.concatenate([[(left, 0.785)], outer, [(left, -0.315), (left, 0.055)], inner, [(left, 0.415)]])
    return [np.array(stem), bowl]


COLORS = ("#FF8A70", "#F0609F", "#8F55FF")
EDGE = (0.22, (1, 0.82, 0.9), 1.2)
BACKGROUND = "#0E0F12"

if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    folder = Path(__file__).resolve().parent
    website = folder.parents[1] / "website/public"
    draw(p(0.16), COLORS, EDGE, BACKGROUND, 1000, 0.7).save(folder / "logo.png", optimize=True)
    # Small ones need a wider gap
    draw(p(0.22), COLORS, EDGE, BACKGROUND, 128, 0.8).save(website / "favicon.png", optimize=True)
    for theme, ink, colors in (
        ("dark", "#F4F5F6", ("#FF9C88", "#F283B4", "#AC7BFF")),
        ("light", "#16181B", ("#FA7760", "#E45C9E", "#8B55F2")),
    ):
        write_name(sys.argv[1], folder / f"name-{theme}.svg", ("thin", "pane"), ink, colors)
