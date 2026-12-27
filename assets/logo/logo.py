"""Draws the logo: a t half behind a pane of glass.

    pip install numpy pillow
    python logo.py Geist.ttf logo.png [size]

Geist is the variable font from https://github.com/google/fonts/tree/main/ofl/geist
"""

import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

BACKGROUND = "#0E0F12"
LETTER = ("#FF9C88", "#F283B4", "#AC7BFF")  # from top to bottom
LETTER_WEIGHT = 700
# Fractions of the picture's height
LETTER_HEIGHT = 0.68
PANE_HEIGHT = 0.88
# How much of the letter's width is left of the pane
UNCOVERED = 0.42

f32 = np.float32


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def draw_pane(size):
    """Ray traces the pane, with the colours of the glass and how opaque it is."""
    half_width, thickness, bevel, corner = 0.74, 0.048, 0.018, 0.235
    refraction, milkiness = 1.5, 2.4
    angle = np.radians(32)
    c, s = np.cos(angle), np.sin(angle)
    to_world = np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]], f32)

    def normalize(v):
        return v / np.linalg.norm(v, axis=-1, keepdims=True)

    def dot(a, b):
        return (a * b).sum(-1, keepdims=True)

    def distance(p):
        x, y, z = p[..., 0], p[..., 1], p[..., 2]
        qx, qy = np.abs(x) - half_width + corner, np.abs(y) - 1 + corner
        outline = np.minimum(np.maximum(qx, qy), 0) - corner
        outline += np.hypot(np.maximum(qx, 0), np.maximum(qy, 0))
        a, b = outline + bevel, np.abs(z) - thickness + bevel
        return np.minimum(np.maximum(a, b), 0) + np.hypot(np.maximum(a, 0), np.maximum(b, 0)) - bevel

    def normal(p):
        corners = np.array([[1, -1, -1], [-1, -1, 1], [-1, 1, -1], [1, 1, 1]], f32)
        return normalize(sum(v * distance(p + v * 1.5e-3)[..., None] for v in corners))

    def lights(d):
        x, y, z = d[..., 0], d[..., 1], d[..., 2]
        k, edge = x + 0.42 * y, np.sin(2 * angle) - 0.03
        v = 0.10 + 0.38 * smoothstep(-0.5, 0.9, y) + 2.2 * smoothstep(0.7, 0.95, y)
        # The large light whose edge crosses the pane, and a thin strip next to it
        v += 10 * smoothstep(edge + 0.02, edge + 0.05, k) * (0.45 + 0.55 * smoothstep(edge + 0.30, edge + 0.05, k))
        v += 7 * smoothstep(edge - 0.075, edge - 0.065, k) * smoothstep(edge - 0.025, edge - 0.035, k)
        v += 1.6 * smoothstep(0.70, 0.9, -x) * smoothstep(-0.6, 0.3, y)
        v += 0.75 * smoothstep(0.55, 0.9, -y) * smoothstep(-0.6, 0.6, z)
        return v

    def march(origin, direction, sign, steps, far):
        t = np.full(len(origin), 2e-3 if sign < 0 else 0.0, f32)
        hit = np.zeros(len(origin), bool)
        live = np.arange(len(origin))
        for _ in range(steps):
            if not len(live):
                break
            step = sign * distance(origin[live] + direction[live] * t[live, None])
            t[live] += step
            done = step < 4e-4
            hit[live[done]] = True
            live = live[~done & (t[live] < far)]
        return t, hit

    def refract(d, n, ratio):
        cos = -dot(d, n)
        k = 1 - ratio * ratio * (1 - cos * cos)
        return ratio * d + (ratio * cos - np.sqrt(np.maximum(k, 0))) * n, k[..., 0] < 0

    def reflectance(cos):
        r = ((1 - refraction) / (1 + refraction)) ** 2
        return r + (1 - r) * (1 - np.clip(cos, 0, 1)) ** 5

    samples = 2
    n = size * samples
    y, x = ((np.mgrid[0:n, 0:n].astype(f32) + 0.5) / n * 2 - 1) * 1.32
    camera = 6.5
    rays = normalize(np.stack([x, -y, np.full_like(x, -camera)], -1)).reshape(-1, 3) @ to_world
    origin = np.array([0, 0, camera], f32) @ to_world + rays * (camera - 1.6)
    t, hit = march(origin, rays, 1, 90, 3.4)

    # Drawn over black and over white at once: the difference tells how opaque it is
    behind = np.array([0, 1], f32)
    result = np.tile(behind, (len(rays), 1))
    d = rays[hit]
    p = origin[hit] + d * t[hit, None]
    m = normal(p)
    reflected = reflectance(-dot(d, m)[..., 0])
    color = (reflected * lights((d - 2 * dot(d, m) * m) @ to_world.T))[:, None].repeat(2, 1)
    weight = 1 - reflected
    d, _ = refract(d, m, 1 / refraction)
    p = p - m * 2e-3
    index = np.arange(len(d))
    for _ in range(6):
        t, _ = march(p, d, -1, 70, 4)
        p = p + d * t[:, None]
        m = normal(p)
        scattered = 1 - np.exp(-milkiness * t)
        color[index] += (weight * scattered * (0.74 + 0.30 * np.clip(p[:, 1], -1, 1)))[:, None]
        weight = weight * (1 - scattered)
        out, trapped = refract(d, -m, refraction)
        inside = np.where(trapped, 1, reflectance(dot(out, m)[..., 0]))
        out = out @ to_world.T
        through = smoothstep(0.80, 0.93, -out[..., 2])[:, None]
        seen = lights(out)[:, None] * (1 - through) + behind * through
        color[index] += np.where(trapped, 0, weight * (1 - inside))[:, None] * seen
        weight = weight * inside
        d = d - 2 * dot(d, m) * m
        p = p - m * 2e-3
        keep = weight > 0.01
        index, weight, d, p = index[keep], weight[keep], d[keep], p[keep]
        if not len(index):
            break
    result[hit] = color

    result = result.reshape(size, samples, size, samples, 2).mean((1, 3))
    alpha = 1 - np.clip(result[..., 1] - result[..., 0], 0, 1)
    gray = np.where(alpha > 1e-3, result[..., 0] / np.maximum(alpha, 1e-3), 0)
    gray = np.where(gray > 0.75, 0.75 + 0.25 * (1 - np.exp(-(gray - 0.75) / 0.25)), gray)
    gray = np.clip(gray, 0, 1) ** (1 / 1.9)
    return to_image(np.dstack([gray * 0.985, gray * 0.993, gray, alpha]))


def to_image(pixels):
    return Image.fromarray((np.clip(pixels, 0, 1) * 255).round().astype(np.uint8))


def parse(color):
    return np.array([int(color[i : i + 2], 16) for i in (1, 3, 5)]) / 255


def gradient(colors, t):
    """Mixes the colours in OKLab, which keeps the middle from looking dull."""
    to_lms = np.array(
        [
            [0.4122214708, 0.5363325363, 0.0514459929],
            [0.2119034982, 0.6806995451, 0.1073969566],
            [0.0883024619, 0.2817188376, 0.6299787005],
        ]
    )
    to_lab = np.array(
        [
            [0.2104542553, 0.7936177850, -0.0040720468],
            [1.9779984951, -2.4285922050, 0.4505937099],
            [0.0259040371, 0.7827717662, -0.8086757660],
        ]
    )
    rgb = np.array([parse(c) for c in colors])
    linear = np.where(rgb <= 0.04045, rgb / 12.92, ((rgb + 0.055) / 1.055) ** 2.4)
    lab = np.cbrt(linear @ to_lms.T) @ to_lab.T
    stops = np.linspace(0, 1, len(colors))
    mixed = np.stack([np.interp(t, stops, lab[:, i]) for i in range(3)], -1)
    linear = np.clip((mixed @ np.linalg.inv(to_lab).T) ** 3 @ np.linalg.inv(to_lms).T, 0, 1)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)


def draw_logo(font_path, size):
    pane = draw_pane(size * 8 // 5)
    pane = pane.crop(pane.getchannel("A").point(lambda v: 255 * (v > 40)).getbbox())
    height = round(PANE_HEIGHT * size)
    pane = pane.resize((round(pane.width * PANE_HEIGHT * size / pane.height), height), Image.LANCZOS)

    def font(font_size):
        f = ImageFont.truetype(font_path, font_size)
        f.set_variation_by_axes([LETTER_WEIGHT])
        return f, f.getbbox("t")

    # Twice as large, then scaled down for smooth edges
    _, box = font(1000)
    letter_font, box = font(round(2000 * LETTER_HEIGHT * size / (box[3] - box[1])))
    letter_width = (box[2] - box[0]) / 2
    left = (size - UNCOVERED * letter_width - pane.width) / 2
    pane_left = left + UNCOVERED * letter_width
    letter = Image.new("L", (size * 2, size * 2))
    position = (left * 2 - box[0], size - (box[1] + box[3]) / 2)
    ImageDraw.Draw(letter).text(position, "t", font=letter_font, fill=255)
    letter = np.asarray(letter.resize((size, size), Image.LANCZOS))[..., None] / 255

    layer = Image.new("RGBA", (size, size))
    layer.paste(pane, (round(pane_left), round((size - height) / 2)))
    layer = np.asarray(layer) / 255
    glass, alpha = layer[..., :3], layer[..., 3:]
    covered = np.clip((alpha - 0.1) / 0.12, 0, 1)

    y, x = (np.mgrid[0:size, 0:size] + 0.5) / size
    background = parse(BACKGROUND)
    color = gradient(LETTER, np.clip((y - 0.5) / LETTER_HEIGHT + 0.5, 0, 1))

    # In front of nothing: the letter, with the shadow of the pane
    shadow = to_image(covered[..., 0]).filter(ImageFilter.GaussianBlur(0.016 * size))
    shadow = np.asarray(shadow)[..., None] / 255
    outside = (background * (1 - letter) + color * letter) * (1 - 0.5 * shadow)

    # The bright edges of the glass take the colour of the letter, mostly near it
    brightness = glass.mean(-1, keepdims=True)
    near = np.exp(-np.clip(x - pane_left / size, 0, None) / 0.35)[..., None]
    tint = 0.8 * (0.2 + 0.8 * smoothstep(0.5, 0.8, alpha)) * smoothstep(0.45, 0.8, brightness) * (0.45 + 0.55 * near)
    edge = smoothstep(0.62, 0.9, alpha) * smoothstep(0.55, 0.8, brightness)
    glass = np.clip(glass + 0.07, 0, 1)
    glass = glass * (1 - tint) + glass * (0.35 + 0.65 * color / color.max(-1, keepdims=True)) * tint

    # Through the glass: the letter is a bit dimmer, and the edge is drawn over it
    pane = background * (1 - alpha) + glass * alpha
    behind = pane * (1 - 0.84 * letter) + color * 0.84 * letter
    edge = edge * (1 - 0.5 * letter)
    inside = behind * (1 - edge) + pane * edge
    return to_image(outside * (1 - covered) + inside * covered)


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    draw_logo(sys.argv[1], int(sys.argv[3]) if len(sys.argv) > 3 else 1000).save(sys.argv[2], optimize=True)
