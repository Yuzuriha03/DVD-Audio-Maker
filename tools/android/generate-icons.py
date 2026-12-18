"""Generate Google 4-color gradient white-background Android branding, launcher, and notification icons.

Windows desktop icons continue to derive from assets/dvd-audio-maker.png.
Android derives its API 26+ adaptive & Android 13+ themed icons from vector
XMLs in res/, and uses this script to render high-resolution supersampled PNGs
for:
  - apps/android/assets/branding/app_icon.png (512x512)
  - apps/android/android/app/src/main/res/mipmap-<density>/ic_launcher.png
  - apps/android/android/app/src/main/res/drawable-<density>/ic_stat_dvda.png
"""

from pathlib import Path
import math

from PIL import Image, ImageChops, ImageDraw

REPO = Path(__file__).resolve().parents[2]
BRANDING_ICON = REPO / "apps" / "android" / "assets" / "branding" / "app_icon.png"
RES = REPO / "apps" / "android" / "android" / "app" / "src" / "main" / "res"

LAUNCHER_SIZES = {"mdpi": 48, "hdpi": 72, "xhdpi": 96, "xxhdpi": 144, "xxxhdpi": 192}
NOTIFICATION_SIZES = {"mdpi": 24, "hdpi": 36, "xhdpi": 48, "xxhdpi": 72, "xxxhdpi": 96}

# Coordinate system matches Android 108dp adaptive icon viewport (safe center = 54,54)
VIEWBOX = 108.0
SUPERSAMPLE = 2048

DISC_CX, DISC_CY = 54.0, 54.0
DISC_R = 24.5
SPINDLE_R = 6.0
HUB_R = 9.75
TRACK_OUT_R = 17.43
TRACK_IN_R = 17.05
MOAT = (57.0, 57.0, 81.0, 81.0, 8.2)
BADGE = (59.0, 59.0, 79.0, 79.0, 6.2)
BAR_R = 1.1
BAR_RECTS = (
    (62.50, 65.80, 64.70, 72.20),
    (66.10, 63.00, 68.30, 75.00),
    (69.70, 64.50, 71.90, 73.50),
    (73.30, 66.20, 75.50, 71.80),
)

# Google 4-color gradient white-background family palette matching res/values/colors.xml
TILE_BG = (0xFF, 0xFF, 0xFF, 255)
BARS_COLOR = (0xFF, 0xFF, 0xFF, 255)

# Flowing clockwise Google 4-color disc sweep (0.0 = 3 o'clock):
# Red (top/right) -> Orange -> Yellow (left) -> Lime -> Green (bottom) -> Teal-Blue
# kissing the Google Blue equalizer badge; seam hidden inside the 4:30 white moat.
DISC_SWEEP_STOPS = (
    (0.000, (0xEA, 0x43, 0x35, 255)),
    (0.125, (0x42, 0x85, 0xF4, 255)),
    (0.215, (0x2D, 0x96, 0xD8, 255)),
    (0.315, (0x34, 0xA8, 0x53, 255)),
    (0.435, (0xA0, 0xC9, 0x26, 255)),
    (0.545, (0xFB, 0xBC, 0x05, 255)),
    (0.675, (0xF9, 0x7A, 0x1F, 255)),
    (0.815, (0xEA, 0x43, 0x35, 255)),
    (1.000, (0xEA, 0x43, 0x35, 255)),
)

BADGE_GRADIENT_STOPS = (
    (0.00, (0x53, 0x94, 0xFF, 255)),
    (0.45, (0x42, 0x85, 0xF4, 255)),
    (1.00, (0x1B, 0x6E, 0xF3, 255)),
)

# Subtle neutral white optical disc reflections, track ring, and clamping hub.
# Mirrors res/drawable/ic_launcher_foreground.xml & res/values/colors.xml.
AMBIENT_STOPS = (
    (0.0, (0xFF, 0xFF, 0xFF, 0x1A)),
    (0.5, (0xFF, 0xFF, 0xFF, 0x00)),
    (1.0, (0x00, 0x00, 0x00, 0x10)),
)
SWEEP_STOPS = (
    (0.000, (0xFF, 0xFF, 0xFF, 0x0A)),
    (0.125, (0xFF, 0xFF, 0xFF, 0x1C)),
    (0.250, (0xFF, 0xFF, 0xFF, 0x06)),
    (0.375, (0xFF, 0xFF, 0xFF, 0x1C)),
    (0.500, (0xFF, 0xFF, 0xFF, 0x06)),
    (0.625, (0xFF, 0xFF, 0xFF, 0x3A)),
    (0.750, (0xFF, 0xFF, 0xFF, 0x06)),
    (0.875, (0xFF, 0xFF, 0xFF, 0x1C)),
    (1.000, (0xFF, 0xFF, 0xFF, 0x0A)),
)
TRACK_RING_COLOR = (0xFF, 0xFF, 0xFF, 0x36)
HUB_STOPS = (
    (0.0, (0xFF, 0xFF, 0xFF, 0x62)),
    (1.0, (0xFF, 0xFF, 0xFF, 0x2A)),
)


def _linear_gradient_rgba(
    canvas_size: int,
    start_xy: tuple[float, float],
    end_xy: tuple[float, float],
    stops: tuple[tuple[float, tuple[int, int, int, int]], ...],
    grid_size: int = 256,
) -> Image.Image:
    """Render a multi-stop RGBA linear gradient on a low-res grid and upscale smoothly."""
    ratio = grid_size / canvas_size
    sx, sy = start_xy[0] * ratio, start_xy[1] * ratio
    ex, ey = end_xy[0] * ratio, end_xy[1] * ratio
    dx, dy = ex - sx, ey - sy
    inv_len2 = 1.0 / (dx * dx + dy * dy)

    # Precompute a 256-entry LUT along t in [0, 1] for fast per-pixel lookup
    lut: list[tuple[int, int, int, int]] = []
    for i in range(256):
        t = i / 255.0
        for s_idx in range(len(stops) - 1):
            t0, c0 = stops[s_idx]
            t1, c1 = stops[s_idx + 1]
            if t <= t1 or s_idx == len(stops) - 2:
                f = 0.0 if t1 <= t0 else max(0.0, min(1.0, (t - t0) / (t1 - t0)))
                lut.append(
                    (
                        int(round(c0[0] + (c1[0] - c0[0]) * f)),
                        int(round(c0[1] + (c1[1] - c0[1]) * f)),
                        int(round(c0[2] + (c1[2] - c0[2]) * f)),
                        int(round(c0[3] + (c1[3] - c0[3]) * f)),
                    )
                )
                break

    buf = bytearray(grid_size * grid_size * 4)
    offset = 0
    for y in range(grid_size):
        base_dot = (y + 0.5 - sy) * dy
        for x in range(grid_size):
            t = ((x + 0.5 - sx) * dx + base_dot) * inv_len2
            idx = 0 if t <= 0.0 else (255 if t >= 1.0 else int(t * 255.0 + 0.5))
            r, g, b, a = lut[idx]
            buf[offset] = r
            buf[offset + 1] = g
            buf[offset + 2] = b
            buf[offset + 3] = a
            offset += 4
    small = Image.frombytes("RGBA", (grid_size, grid_size), bytes(buf))
    return small.resize((canvas_size, canvas_size), Image.Resampling.BILINEAR)


def _sweep_gradient_rgba(
    canvas_size: int,
    center_xy: tuple[float, float],
    stops: tuple[tuple[float, tuple[int, int, int, int]], ...],
    grid_size: int = 256,
    smoothstep: bool = True,
) -> Image.Image:
    """Render a continuous clockwise sweep gradient matching Android/Flutter SweepGradient."""
    ratio = grid_size / canvas_size
    cx, cy = center_xy[0] * ratio, center_xy[1] * ratio

    lut: list[tuple[int, int, int, int]] = []
    steps = 720
    for i in range(steps):
        t = i / float(steps)
        for s_idx in range(len(stops) - 1):
            t0, c0 = stops[s_idx]
            t1, c1 = stops[s_idx + 1]
            if t <= t1 or s_idx == len(stops) - 2:
                f = 0.0 if t1 <= t0 else max(0.0, min(1.0, (t - t0) / (t1 - t0)))
                if smoothstep:
                    f = f * f * (3.0 - 2.0 * f)
                lut.append(
                    (
                        int(round(c0[0] + (c1[0] - c0[0]) * f)),
                        int(round(c0[1] + (c1[1] - c0[1]) * f)),
                        int(round(c0[2] + (c1[2] - c0[2]) * f)),
                        int(round(c0[3] + (c1[3] - c0[3]) * f)),
                    )
                )
                break

    buf = bytearray(grid_size * grid_size * 4)
    offset = 0
    two_pi = 2.0 * math.pi
    for y in range(grid_size):
        dy = y + 0.5 - cy
        for x in range(grid_size):
            dx = x + 0.5 - cx
            angle = math.atan2(dy, dx)
            if angle < 0.0:
                angle += two_pi
            idx = int(angle / two_pi * steps) % steps
            r, g, b, a = lut[idx]
            buf[offset] = r
            buf[offset + 1] = g
            buf[offset + 2] = b
            buf[offset + 3] = a
            offset += 4
    small = Image.frombytes("RGBA", (grid_size, grid_size), bytes(buf))
    return small.resize((canvas_size, canvas_size), Image.Resampling.BILINEAR)


def _composite_masked_gradient(
    base: Image.Image,
    mask: Image.Image,
    gradient: Image.Image,
) -> Image.Image:
    """Alpha-composite a gradient clipped by a grayscale supersampled mask."""
    r, g, b, ga = gradient.split()
    clipped = Image.merge("RGBA", (r, g, b, ImageChops.multiply(ga, mask)))
    return Image.alpha_composite(base, clipped)


def render_master_launcher(canvas_size: int = SUPERSAMPLE) -> Image.Image:
    """Render the Google 4-color gradient white-background rounded-square launcher icon."""
    # Map the central 72dp window ([18..90]) onto the 92% rounded-square container
    crop_min = 18.0
    crop_span = 72.0
    scale = (canvas_size * 0.92) / crop_span
    offset = canvas_size * 0.04

    def px(x: float, y: float) -> tuple[float, float]:
        return ((x - crop_min) * scale + offset, (y - crop_min) * scale + offset)

    def box(x0: float, y0: float, x1: float, y1: float) -> list[tuple[float, float]]:
        return [px(x0, y0), px(x1, y1)]

    # Rounded-square container mask (radius = 24% of canvas)
    mask = Image.new("L", (canvas_size, canvas_size), 0)
    md = ImageDraw.Draw(mask)
    m_pad = int(round(canvas_size * 0.04))
    md.rounded_rectangle(
        (m_pad, m_pad, canvas_size - m_pad, canvas_size - m_pad),
        radius=int(round(canvas_size * 0.24)),
        fill=255,
    )

    comp = Image.new("RGBA", (canvas_size, canvas_size), TILE_BG)

    # Pure circular optical disc minus single clean spindle hole & lower-right moat
    disc_alpha = Image.new("L", (canvas_size, canvas_size), 0)
    dd = ImageDraw.Draw(disc_alpha)
    dd.ellipse(box(DISC_CX - DISC_R, DISC_CY - DISC_R, DISC_CX + DISC_R, DISC_CY + DISC_R), fill=255)
    dd.ellipse(box(DISC_CX - SPINDLE_R, DISC_CY - SPINDLE_R, DISC_CX + SPINDLE_R, DISC_CY + SPINDLE_R), fill=0)
    dd.rounded_rectangle(box(MOAT[0], MOAT[1], MOAT[2], MOAT[3]), radius=MOAT[4] * scale, fill=0)

    disc_grad = _sweep_gradient_rgba(
        canvas_size, px(DISC_CX, DISC_CY), DISC_SWEEP_STOPS, smoothstep=False
    )
    comp = _composite_masked_gradient(comp, disc_alpha, disc_grad)

    # 120-degree ambient lighting sheen clipped to the disc silhouette
    ambient_grad = _linear_gradient_rgba(
        canvas_size, px(39.94, 31.77), px(68.06, 76.23), AMBIENT_STOPS
    )
    comp = _composite_masked_gradient(comp, disc_alpha, ambient_grad)

    # Continuous anisotropic optical disc sweep reflection clipped to the disc
    sweep_grad = _sweep_gradient_rgba(canvas_size, px(DISC_CX, DISC_CY), SWEEP_STOPS)
    comp = _composite_masked_gradient(comp, disc_alpha, sweep_grad)

    # Subtle data track ring clipped to the disc
    track_mask = Image.new("L", (canvas_size, canvas_size), 0)
    td = ImageDraw.Draw(track_mask)
    td.ellipse(
        box(DISC_CX - TRACK_OUT_R, DISC_CY - TRACK_OUT_R, DISC_CX + TRACK_OUT_R, DISC_CY + TRACK_OUT_R),
        fill=255,
    )
    td.ellipse(
        box(DISC_CX - TRACK_IN_R, DISC_CY - TRACK_IN_R, DISC_CX + TRACK_IN_R, DISC_CY + TRACK_IN_R),
        fill=0,
    )
    track_alpha = ImageChops.multiply(
        ImageChops.multiply(track_mask, disc_alpha),
        Image.new("L", (canvas_size, canvas_size), TRACK_RING_COLOR[3]),
    )
    track_layer = Image.new("RGBA", (canvas_size, canvas_size), TRACK_RING_COLOR[:3] + (0,))
    track_layer.putalpha(track_alpha)
    comp = Image.alpha_composite(comp, track_layer)

    # Translucent clamping hub ring clipped to the disc
    hub_mask = Image.new("L", (canvas_size, canvas_size), 0)
    hd = ImageDraw.Draw(hub_mask)
    hd.ellipse(box(DISC_CX - HUB_R, DISC_CY - HUB_R, DISC_CX + HUB_R, DISC_CY + HUB_R), fill=255)
    hub_clipped = ImageChops.multiply(hub_mask, disc_alpha)
    hub_grad = _linear_gradient_rgba(canvas_size, px(47.19, 45.61), px(60.81, 62.39), HUB_STOPS)
    comp = _composite_masked_gradient(comp, hub_clipped, hub_grad)

    # Rounded-square Google Blue gradient equalizer badge + 4 crisp white vertical pill bars
    badge_alpha = Image.new("L", (canvas_size, canvas_size), 0)
    bd = ImageDraw.Draw(badge_alpha)
    bd.rounded_rectangle(box(BADGE[0], BADGE[1], BADGE[2], BADGE[3]), radius=BADGE[4] * scale, fill=255)
    badge_grad = _linear_gradient_rgba(
        canvas_size, px(BADGE[0], BADGE[1]), px(BADGE[2], BADGE[3]), BADGE_GRADIENT_STOPS
    )
    comp = _composite_masked_gradient(comp, badge_alpha, badge_grad)

    fg = ImageDraw.Draw(comp)
    for l, t, r, b in BAR_RECTS:
        fg.rounded_rectangle(box(l, t, r, b), radius=BAR_R * scale, fill=BARS_COLOR)

    final = Image.new("RGBA", (canvas_size, canvas_size), (0, 0, 0, 0))
    final.paste(comp, (0, 0), mask)
    return final.resize((512, 512), Image.Resampling.LANCZOS)


def render_notification_glyph(canvas_size: int = 1024) -> Image.Image:
    """Render a crisp 24dp monochrome white-on-transparent notification glyph."""
    center_x, center_y = 54.0, 54.0
    span = 50.0 / 0.86
    scale = canvas_size / span
    half = canvas_size / 2.0

    def px(x: float, y: float) -> tuple[float, float]:
        return ((x - center_x) * scale + half, (y - center_y) * scale + half)

    def box(x0: float, y0: float, x1: float, y1: float) -> list[tuple[float, float]]:
        return [px(x0, y0), px(x1, y1)]

    alpha = Image.new("L", (canvas_size, canvas_size), 0)
    ad = ImageDraw.Draw(alpha)
    ad.ellipse(box(DISC_CX - DISC_R, DISC_CY - DISC_R, DISC_CX + DISC_R, DISC_CY + DISC_R), fill=255)
    ad.ellipse(box(DISC_CX - SPINDLE_R, DISC_CY - SPINDLE_R, DISC_CX + SPINDLE_R, DISC_CY + SPINDLE_R), fill=0)
    ad.rounded_rectangle(box(MOAT[0], MOAT[1], MOAT[2], MOAT[3]), radius=MOAT[4] * scale, fill=0)
    ad.rounded_rectangle(box(BADGE[0], BADGE[1], BADGE[2], BADGE[3]), radius=BADGE[4] * scale, fill=255)
    for l, t, r, b in BAR_RECTS:
        ad.rounded_rectangle(box(l, t, r, b), radius=BAR_R * scale, fill=0)

    white = Image.new("RGBA", (canvas_size, canvas_size), (255, 255, 255, 0))
    white.putalpha(alpha)
    if ImageChops.invert(alpha).getbbox() is None:
        raise SystemExit("Notification glyph mask is unexpectedly blank")
    return white


def main() -> None:
    master = render_master_launcher()
    BRANDING_ICON.parent.mkdir(parents=True, exist_ok=True)
    master.save(BRANDING_ICON)
    print(f"{BRANDING_ICON} 512x512")

    for density, size in LAUNCHER_SIZES.items():
        target = RES / f"mipmap-{density}" / "ic_launcher.png"
        target.parent.mkdir(parents=True, exist_ok=True)
        master.resize((size, size), Image.Resampling.LANCZOS).save(target)
        print(f"{target} {size}x{size}")

    glyph = render_notification_glyph()
    for density, size in NOTIFICATION_SIZES.items():
        target = RES / f"drawable-{density}" / "ic_stat_dvda.png"
        target.parent.mkdir(parents=True, exist_ok=True)
        glyph.resize((size, size), Image.Resampling.LANCZOS).save(target)
        print(f"{target} {size}x{size}")


if __name__ == "__main__":
    main()
