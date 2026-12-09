"""Generate Android Material 3 Expressive branding, launcher, and notification icons.

Windows desktop icons continue to derive from assets/dvd-audio-maker.png.
Android derives its API 26+ adaptive & Material You dynamic icons from vector
XMLs in res/, and uses this script to render high-resolution supersampled PNGs
for:
  - apps/android/assets/branding/app_icon.png (512x512)
  - apps/android/android/app/src/main/res/mipmap-<density>/ic_launcher.png
  - apps/android/android/app/src/main/res/drawable-<density>/ic_stat_dvda.png
"""

import math
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

REPO = Path(__file__).resolve().parents[2]
BRANDING_ICON = REPO / "apps" / "android" / "assets" / "branding" / "app_icon.png"
RES = REPO / "apps" / "android" / "android" / "app" / "src" / "main" / "res"

LAUNCHER_SIZES = {"mdpi": 48, "hdpi": 72, "xhdpi": 96, "xxhdpi": 144, "xxxhdpi": 192}
NOTIFICATION_SIZES = {"mdpi": 24, "hdpi": 36, "xhdpi": 48, "xxhdpi": 72, "xxxhdpi": 96}

# Coordinate system matches Android 108dp adaptive icon viewport (safe center = 54,54)
VIEWBOX = 108.0
SUPERSAMPLE = 2048

DISC_CX, DISC_CY = 54.0, 48.0
DISC_R0, DISC_AMP, DISC_LOBES = 23.4, 0.95, 12
MOAT = (26.2, 57.6, 81.8, 79.4, 10.9)
PILL = (28.5, 60.0, 79.5, 77.0, 8.5)
WAVE_PTS = [
    (35.0, 68.5),
    (39.8, 68.5),
    (43.2, 65.0),
    (47.2, 72.0),
    (51.4, 62.9),
    (55.8, 74.1),
    (60.0, 63.4),
    (64.0, 71.4),
    (67.6, 68.5),
    (73.0, 68.5),
]

# Light MD3E #1B8DB4 Vibrant fallback palette
LIGHT_BG = (0xBF, 0xE9, 0xFF, 255)
LIGHT_HALO = (0xCD, 0xE5, 0xFF, 140)
LIGHT_DISC = (0x00, 0x66, 0x85, 255)
LIGHT_HIGHLIGHT = (0xEA, 0xF5, 0xFC, 235)
LIGHT_HIGHLIGHT_SOFT = (0xEA, 0xF5, 0xFC, 107)
LIGHT_RING = (0x00, 0x4D, 0x65, 255)
LIGHT_PILL = (0x00, 0x35, 0x47, 255)
LIGHT_WAVE = (0xD7, 0xE2, 0xFF, 255)


def cookie12_poly(cx: float, cy: float, r0: float, amp: float, steps: int = 360) -> list[tuple[float, float]]:
    return [
        (
            cx + (r0 + amp * math.cos(DISC_LOBES * th)) * math.cos(th),
            cy + (r0 + amp * math.cos(DISC_LOBES * th)) * math.sin(th),
        )
        for th in (2.0 * math.pi * i / steps for i in range(steps))
    ]


def draw_round_stroke(
    draw: ImageDraw.ImageDraw,
    pts: list[tuple[float, float]],
    fill: tuple[int, int, int, int] | int,
    width: float,
) -> None:
    radius = width / 2.0
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        dx, dy = x1 - x0, y1 - y0
        length = math.hypot(dx, dy)
        if length < 1e-6:
            continue
        nx, ny = (dy / length) * radius, (-dx / length) * radius
        draw.polygon(
            [(x0 + nx, y0 + ny), (x1 + nx, y1 + ny), (x1 - nx, y1 - ny), (x0 - nx, y0 - ny)],
            fill=fill,
        )
    for x, y in pts:
        draw.ellipse((x - radius, y - radius, x + radius, y + radius), fill=fill)


def stroke_arc_pts(cx: float, cy: float, r: float, deg0: float, deg1: float, steps: int = 48) -> list[tuple[float, float]]:
    return [
        (
            cx + r * math.cos(math.radians(deg0 + (deg1 - deg0) * i / steps)),
            cy + r * math.sin(math.radians(deg0 + (deg1 - deg0) * i / steps)),
        )
        for i in range(steps + 1)
    ]


def render_master_launcher(canvas_size: int = SUPERSAMPLE) -> Image.Image:
    """Render the full-color MD3E rounded launcher icon at supersampled size."""
    # Map center 76dp of the 108dp adaptive viewport onto [pad, canvas_size - pad]
    crop_min = 16.0
    crop_span = 76.0
    scale = (canvas_size * 0.92) / crop_span
    offset = canvas_size * 0.04

    def px(x: float, y: float) -> tuple[float, float]:
        return ((x - crop_min) * scale + offset, (y - crop_min) * scale + offset)

    def box(x0: float, y0: float, x1: float, y1: float) -> list[tuple[float, float]]:
        return [px(x0, y0), px(x1, y1)]

    # Build squircle container mask
    mask = Image.new("L", (canvas_size, canvas_size), 0)
    md = ImageDraw.Draw(mask)
    m_pad = int(canvas_size * 0.04)
    md.rounded_rectangle(
        (m_pad, m_pad, canvas_size - m_pad, canvas_size - m_pad),
        radius=int(canvas_size * 0.24),
        fill=255,
    )

    bg = Image.new("RGBA", (canvas_size, canvas_size), LIGHT_BG)
    halo = Image.new("RGBA", (canvas_size, canvas_size), (0, 0, 0, 0))
    ImageDraw.Draw(halo).polygon(
        [px(x, y) for x, y in cookie12_poly(54.0, 54.0, 40.0, 2.2)],
        fill=LIGHT_HALO,
    )
    comp = Image.alpha_composite(bg, halo)

    # Disc alpha mask (cookie12 minus spindle hole minus moat) -> true transparent cutouts
    disc_alpha = Image.new("L", (canvas_size, canvas_size), 0)
    dd = ImageDraw.Draw(disc_alpha)
    dd.polygon([px(x, y) for x, y in cookie12_poly(DISC_CX, DISC_CY, DISC_R0, DISC_AMP)], fill=255)
    dd.ellipse(box(DISC_CX - 8.0, DISC_CY - 8.0, DISC_CX + 8.0, DISC_CY + 8.0), fill=0)
    dd.rounded_rectangle(box(MOAT[0], MOAT[1], MOAT[2], MOAT[3]), radius=MOAT[4] * scale, fill=0)
    disc_layer = Image.new("RGBA", (canvas_size, canvas_size), LIGHT_DISC[:3] + (0,))
    disc_layer.putalpha(disc_alpha)
    comp = Image.alpha_composite(comp, disc_layer)

    # Ring annulus (8.0 minus 4.0, clipped by moat)
    ring_alpha = Image.new("L", (canvas_size, canvas_size), 0)
    rd = ImageDraw.Draw(ring_alpha)
    rd.ellipse(box(DISC_CX - 8.0, DISC_CY - 8.0, DISC_CX + 8.0, DISC_CY + 8.0), fill=255)
    rd.ellipse(box(DISC_CX - 4.0, DISC_CY - 4.0, DISC_CX + 4.0, DISC_CY + 4.0), fill=0)
    rd.rounded_rectangle(box(MOAT[0], MOAT[1], MOAT[2], MOAT[3]), radius=MOAT[4] * scale, fill=0)
    ring_layer = Image.new("RGBA", (canvas_size, canvas_size), LIGHT_RING[:3] + (0,))
    ring_layer.putalpha(ring_alpha)
    comp = Image.alpha_composite(comp, ring_layer)

    # Optical specular highlights
    hi_layer = Image.new("RGBA", (canvas_size, canvas_size), (0, 0, 0, 0))
    hd = ImageDraw.Draw(hi_layer)
    draw_round_stroke(
        hd,
        [px(x, y) for x, y in stroke_arc_pts(DISC_CX, DISC_CY, 16.5, -152.0, -104.0)],
        LIGHT_HIGHLIGHT,
        2.3 * scale,
    )
    draw_round_stroke(
        hd,
        [px(x, y) for x, y in stroke_arc_pts(DISC_CX, DISC_CY, 16.5, -28.0, 12.0)],
        LIGHT_HIGHLIGHT_SOFT,
        1.5 * scale,
    )
    comp = Image.alpha_composite(comp, hi_layer)

    # Bottom stadium capsule + waveform
    fg = ImageDraw.Draw(comp)
    fg.rounded_rectangle(box(PILL[0], PILL[1], PILL[2], PILL[3]), radius=PILL[4] * scale, fill=LIGHT_PILL)
    draw_round_stroke(fg, [px(x, y) for x, y in WAVE_PTS], LIGHT_WAVE, 2.9 * scale)

    final = Image.new("RGBA", (canvas_size, canvas_size), (0, 0, 0, 0))
    final.paste(comp, (0, 0), mask)
    return final.resize((512, 512), Image.Resampling.LANCZOS)


def render_notification_glyph(canvas_size: int = 1024) -> Image.Image:
    """Render a crisp 24dp monochrome white-on-transparent MD3E glyph."""
    # Bounds of foreground glyph: x in [29, 79], y in [23.6, 77.0] -> max span ~53.4
    center_x, center_y = 54.0, 50.3
    span = 53.5 / 0.84  # ~16% padding (~8% each side)
    scale = canvas_size / span
    half = canvas_size / 2.0

    def px(x: float, y: float) -> tuple[float, float]:
        return ((x - center_x) * scale + half, (y - center_y) * scale + half)

    def box(x0: float, y0: float, x1: float, y1: float) -> list[tuple[float, float]]:
        return [px(x0, y0), px(x1, y1)]

    alpha = Image.new("L", (canvas_size, canvas_size), 0)
    ad = ImageDraw.Draw(alpha)
    # 12-lobed disc with concentric spindle ring & moat cutout
    ad.polygon([px(x, y) for x, y in cookie12_poly(DISC_CX, DISC_CY, DISC_R0, DISC_AMP)], fill=255)
    ad.ellipse(box(DISC_CX - 8.2, DISC_CY - 8.2, DISC_CX + 8.2, DISC_CY + 8.2), fill=0)
    ad.ellipse(box(DISC_CX - 5.6, DISC_CY - 5.6, DISC_CX + 5.6, DISC_CY + 5.6), fill=255)
    ad.ellipse(box(DISC_CX - 3.1, DISC_CY - 3.1, DISC_CX + 3.1, DISC_CY + 3.1), fill=0)
    ad.rounded_rectangle(box(MOAT[0], MOAT[1], MOAT[2], MOAT[3]), radius=MOAT[4] * scale, fill=0)
    # Stadium pill with carved negative-space waveform
    ad.rounded_rectangle(box(PILL[0], PILL[1], PILL[2], PILL[3]), radius=PILL[4] * scale, fill=255)
    draw_round_stroke(ad, [px(x, y) for x, y in WAVE_PTS], 0, 3.1 * scale)

    white = Image.new("RGBA", (canvas_size, canvas_size), (255, 255, 255, 0))
    white.putalpha(alpha)
    # Trim edge rounding & verify non-empty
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
