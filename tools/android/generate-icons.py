"""Generate Google-style rounded-square Android branding, launcher, and notification icons.

Windows desktop icons continue to derive from assets/dvd-audio-maker.png.
Android derives its API 26+ adaptive & Material You dynamic icons from vector
XMLs in res/, and uses this script to render high-resolution supersampled PNGs
for:
  - apps/android/assets/branding/app_icon.png (512x512)
  - apps/android/android/app/src/main/res/mipmap-<density>/ic_launcher.png
  - apps/android/android/app/src/main/res/drawable-<density>/ic_stat_dvda.png
"""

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

DISC_CX, DISC_CY = 54.0, 54.0
DISC_R = 24.5
SPINDLE_R = 6.0
MOAT = (57.0, 57.0, 81.0, 81.0, 8.2)
BADGE = (59.0, 59.0, 79.0, 79.0, 6.2)
BAR_R = 1.1
BAR_RECTS = (
    (62.50, 65.80, 64.70, 72.20),
    (66.10, 63.00, 68.30, 75.00),
    (69.70, 64.50, 71.90, 73.50),
    (73.30, 66.20, 75.50, 71.80),
)

# Light Google-style fallback palette matching res/values/colors.xml
LIGHT_BG = (0xEA, 0xF5, 0xFC, 255)
LIGHT_DISC = (0x00, 0x66, 0x85, 255)
LIGHT_BADGE = (0x47, 0x5E, 0x8A, 255)
LIGHT_BARS = (0xFF, 0xFF, 0xFF, 255)


def render_master_launcher(canvas_size: int = SUPERSAMPLE) -> Image.Image:
    """Render the clean Google-style rounded-square launcher icon at supersampled size."""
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

    comp = Image.new("RGBA", (canvas_size, canvas_size), LIGHT_BG)

    # Pure circular optical disc minus single clean spindle hole & lower-right moat
    disc_alpha = Image.new("L", (canvas_size, canvas_size), 0)
    dd = ImageDraw.Draw(disc_alpha)
    dd.ellipse(box(DISC_CX - DISC_R, DISC_CY - DISC_R, DISC_CX + DISC_R, DISC_CY + DISC_R), fill=255)
    dd.ellipse(box(DISC_CX - SPINDLE_R, DISC_CY - SPINDLE_R, DISC_CX + SPINDLE_R, DISC_CY + SPINDLE_R), fill=0)
    dd.rounded_rectangle(box(MOAT[0], MOAT[1], MOAT[2], MOAT[3]), radius=MOAT[4] * scale, fill=0)
    disc_layer = Image.new("RGBA", (canvas_size, canvas_size), LIGHT_DISC[:3] + (0,))
    disc_layer.putalpha(disc_alpha)
    comp = Image.alpha_composite(comp, disc_layer)

    # Rounded-square equalizer badge + 4 crisp vertical pill bars
    fg = ImageDraw.Draw(comp)
    fg.rounded_rectangle(box(BADGE[0], BADGE[1], BADGE[2], BADGE[3]), radius=BADGE[4] * scale, fill=LIGHT_BADGE)
    for l, t, r, b in BAR_RECTS:
        fg.rounded_rectangle(box(l, t, r, b), radius=BAR_R * scale, fill=LIGHT_BARS)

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
