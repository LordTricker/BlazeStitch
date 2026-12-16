# BlazeStitch icon generator (original artwork by Oskar Moszczynski, BlazeCode).
# Draws a flame whose outline is a running stitch, on a dark rounded square.
# Writes every icon the app and its installers use.  Needs Pillow:
#   pip install pillow
# Run from the repository root:  python packaging/make-blazestitch-icons.py
import math, os
from PIL import Image, ImageDraw, ImageFilter

S = 2048  # supersampled canvas


def bez(p0, p1, p2, p3, n=120):
    out = []
    for i in range(n + 1):
        t = i / n
        a = (1 - t) ** 3
        b = 3 * (1 - t) ** 2 * t
        c = 3 * (1 - t) * t ** 2
        d = t ** 3
        out.append((a * p0[0] + b * p1[0] + c * p2[0] + d * p3[0],
                    a * p0[1] + b * p1[1] + c * p2[1] + d * p3[1]))
    return out


def flame(scale=1.0, cx=0.5, cy=0.5):
    # Outline of a flame in unit coordinates (0..1), tip at the top.
    pts = []
    segs = [
        ((0.50, 0.12), (0.62, 0.30), (0.80, 0.40), (0.78, 0.62)),
        ((0.78, 0.62), (0.77, 0.80), (0.64, 0.90), (0.50, 0.90)),
        ((0.50, 0.90), (0.36, 0.90), (0.23, 0.80), (0.22, 0.62)),
        ((0.22, 0.62), (0.21, 0.50), (0.28, 0.42), (0.36, 0.34)),
        ((0.36, 0.34), (0.38, 0.44), (0.43, 0.49), (0.47, 0.50)),
        ((0.47, 0.50), (0.42, 0.36), (0.44, 0.22), (0.50, 0.12)),
    ]
    for s in segs:
        pts += bez(*s)
    return [((cx + (x - 0.5) * scale) * S, (cy + (y - 0.5) * scale) * S) for x, y in pts]


def inner_flame(scale=1.0):
    segs = [
        ((0.50, 0.50), (0.58, 0.58), (0.66, 0.64), (0.64, 0.74)),
        ((0.64, 0.74), (0.62, 0.82), (0.56, 0.86), (0.50, 0.86)),
        ((0.50, 0.86), (0.44, 0.86), (0.37, 0.82), (0.36, 0.74)),
        ((0.36, 0.74), (0.35, 0.65), (0.45, 0.60), (0.50, 0.50)),
    ]
    pts = []
    for s in segs:
        pts += bez(*s)
    return [((0.5 + (x - 0.5) * scale) * S, (0.5 + (y - 0.5) * scale) * S) for x, y in pts]


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def stitches(draw, pts, color_fn, length, gap, width):
    # Dashes of equal length along a polyline (a running stitch).
    d = [0.0]
    for i in range(1, len(pts)):
        d.append(d[-1] + math.dist(pts[i - 1], pts[i]))
    total = d[-1]
    pos = 0.0
    k = 0
    while pos < total:
        end = min(pos + length, total)
        seg = []
        for t in (pos, (pos + end) / 2, end):
            j = max(1, next((i for i in range(len(d)) if d[i] >= t), len(d) - 1))
            u = (t - d[j - 1]) / max(d[j] - d[j - 1], 1e-9)
            seg.append((pts[j - 1][0] + (pts[j][0] - pts[j - 1][0]) * u,
                        pts[j - 1][1] + (pts[j][1] - pts[j - 1][1]) * u))
        draw.line(seg, fill=color_fn(pos / total), width=width, joint="curve")
        r = width / 2
        for p in (seg[0], seg[-1]):
            draw.ellipse([p[0] - r, p[1] - r, p[0] + r, p[1] + r], fill=color_fn(pos / total))
        pos += length + gap
        k += 1


def draw_icon(dark):
    bg_top, bg_bot = ((38, 33, 31), (20, 17, 17)) if dark else ((52, 44, 42), (30, 25, 25))
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    # Background: rounded square with a vertical gradient.
    grad = Image.new("RGBA", (S, S))
    gd = ImageDraw.Draw(grad)
    for y in range(S):
        gd.line([(0, y), (S, y)], fill=lerp(bg_top, bg_bot, y / S) + (255,))
    mask = Image.new("L", (S, S), 0)
    margin = int(S * 0.06)
    ImageDraw.Draw(mask).rounded_rectangle([margin, margin, S - margin, S - margin], radius=int(S * 0.22), fill=255)
    img.paste(grad, (0, 0), mask)
    d = ImageDraw.Draw(img)

    ember = (255, 138, 42) if dark else (255, 122, 26)
    flare = (255, 205, 74)
    deep = (214, 56, 22)

    def outer_color(t):
        # Tip bright, base deep.
        return lerp(flare, deep, 0.15 + 0.85 * abs(math.sin(t * math.pi * 0.5)) * 0.9)

    # Soft glow behind the flame.
    glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(glow).polygon(flame(1.0), fill=ember + (110,))
    glow = glow.filter(ImageFilter.GaussianBlur(S * 0.035))
    img = Image.alpha_composite(img, glow)
    d = ImageDraw.Draw(img)

    # Filled body, then the stitched outline over it.
    d.polygon(flame(0.96), fill=lerp(deep, ember, 0.35) + (255,))
    d.polygon(inner_flame(0.96), fill=lerp(ember, flare, 0.55) + (255,))
    stitches(d, flame(1.0), outer_color, length=S * 0.044, gap=S * 0.020, width=int(S * 0.026))
    stitches(d, inner_flame(0.96), lambda t: (255, 244, 214), length=S * 0.030, gap=S * 0.016, width=int(S * 0.014))
    return img


def save(img, path, size):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    img.resize((size, size), Image.LANCZOS).save(path)


light = draw_icon(False)
dark = draw_icon(True)
save(light, "packaging/macos/AppIcon.png", 1254)
save(dark, "packaging/macos/AppIcon-dark.png", 1254)
save(light, "src/studio/AppIcon-256.png", 256)
save(light, "src/studio/AppIcon-128.png", 128)
save(dark, "src/studio/AppIcon-dark-128.png", 128)
save(light, "packaging/linux/AppIcon-512.png", 512)
light.resize((256, 256), Image.LANCZOS).save(
    "packaging/windows/AppIcon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
for name, im in (("AppIcon.icns", light), ("AppIcon-dark.icns", dark)):
    im.resize((1024, 1024), Image.LANCZOS).save("packaging/macos/" + name)
print("icons written")
