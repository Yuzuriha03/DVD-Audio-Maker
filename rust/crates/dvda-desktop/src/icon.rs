//! Pure-Rust dynamic Windows 11 Fluent app icon renderer.
//!
//! Renders the layered optical disc + 4-bar audio waveform badge matching
//! `assets/dvd-audio-maker.svg` geometry, tinted live with the active Windows
//! system accent palette (or High Contrast system colors).

use std::f32::consts::FRAC_PI_4;

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

use crate::native::{AccentPalette, HighContrastPalette, contrast_graphic_rgb};

const ICON_SIZE: u16 = 144;
const CANVAS_SIZE: f32 = 512.0;
const CENTER: f32 = 256.0;
const SHEEN_PHASE: f32 = 3.0 * FRAC_PI_4;
const DISC_OUTER_RADIUS: f32 = 216.0;
const DISC_INNER_RADIUS: f32 = 48.0;
const HUB_OUTER_RADIUS: f32 = 86.0;
const TRACK_RING_RADIUS: f32 = 152.0;
const BADGE_LEFT: f32 = 282.0;
const BADGE_TOP: f32 = 282.0;
const BADGE_SIZE: f32 = 198.0;
const BADGE_RADIUS: f32 = 44.0;
const BARS: [(f32, f32, f32, f32, f32); 4] = [
    (309.5, 351.0, 26.0, 60.0, 13.0),
    (348.5, 321.0, 26.0, 120.0, 13.0),
    (387.5, 337.0, 26.0, 88.0, 13.0),
    (426.5, 355.0, 26.0, 52.0, 13.0),
];
const SUBPIXEL_OFFSETS: [(f32, f32); 4] = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];

struct IconColors {
    disc_top: [f32; 3],
    disc_mid: [f32; 3],
    disc_bottom: [f32; 3],
    disc_rim_dark: [f32; 3],
    badge_top: [f32; 3],
    badge_mid: [f32; 3],
    badge_bottom: [f32; 3],
    badge_border_top: [f32; 3],
    badge_border_mid: [f32; 3],
    badge_border_bottom: [f32; 3],
    bar_top: [f32; 3],
    bar_bottom: [f32; 3],
    shadow: [f32; 3],
    high_contrast: bool,
}

impl IconColors {
    fn from_env(
        accent: AccentPalette,
        high_contrast: Option<HighContrastPalette>,
        dark: bool,
    ) -> Self {
        if let Some(hc) = high_contrast {
            let face = rgb_unit(hc.button_face);
            let ink = rgb_unit(hc.text);
            let highlight = rgb_unit(hc.highlight);
            let on_highlight = rgb_unit(hc.highlight_text);
            return Self {
                disc_top: face,
                disc_mid: face,
                disc_bottom: face,
                disc_rim_dark: ink,
                badge_top: highlight,
                badge_mid: highlight,
                badge_bottom: highlight,
                badge_border_top: on_highlight,
                badge_border_mid: on_highlight,
                badge_border_bottom: on_highlight,
                bar_top: on_highlight,
                bar_bottom: on_highlight,
                shadow: [0.0, 0.0, 0.0],
                high_contrast: true,
            };
        }

        let light3 = rgb_unit(accent.light3);
        let light2 = rgb_unit(accent.light2);
        let base = rgb_unit(accent.base);
        let dark1 = rgb_unit(accent.dark1);
        let dark2 = rgb_unit(accent.dark2);
        let dark3 = rgb_unit(accent.dark3);
        let disc_bottom = if dark {
            mix_rgb(dark2, dark1, 0.30)
        } else {
            dark2
        };
        let badge_mid = mix_rgb(base, dark1, 0.25);
        let bar_ink = contrast_graphic_rgb(accent.base);
        let bar_top = rgb_unit(bar_ink);
        let bar_bottom = if bar_ink == [0xFF, 0xFF, 0xFF] {
            mix_rgb([1.0, 1.0, 1.0], light3, 0.16)
        } else {
            [0.12, 0.12, 0.12]
        };

        Self {
            disc_top: mix_rgb(light2, [1.0, 1.0, 1.0], 0.25),
            disc_mid: base,
            disc_bottom,
            disc_rim_dark: dark3,
            badge_top: light2,
            badge_mid,
            badge_bottom: dark2,
            badge_border_top: light3,
            badge_border_mid: light2,
            badge_border_bottom: dark3,
            bar_top,
            bar_bottom,
            shadow: mix_rgb(dark3, [0.0, 0.0, 0.0], 0.65),
            high_contrast: false,
        }
    }
}

/// Render the runtime Windows app icon as a `slint::Image` tinted by the live
/// Windows accent color (or High Contrast palette).
pub(crate) fn render_app_icon(
    accent: AccentPalette,
    high_contrast: Option<HighContrastPalette>,
    dark: bool,
) -> Image {
    Image::from_rgba8(render_app_icon_buffer(accent, high_contrast, dark))
}

fn render_app_icon_buffer(
    accent: AccentPalette,
    high_contrast: Option<HighContrastPalette>,
    dark: bool,
) -> SharedPixelBuffer<Rgba8Pixel> {
    render_app_icon_buffer_at_size(accent, high_contrast, dark, ICON_SIZE)
}

/// Render straight-alpha RGBA pixels at an exact physical pixel size for
/// Win32 icon handles. GDI and the taskbar request different sizes at
/// different display scales, so scaling one fixed bitmap blurs fine rings.
pub(crate) fn render_app_icon_rgba(
    accent: AccentPalette,
    high_contrast: Option<HighContrastPalette>,
    dark: bool,
    size: u16,
) -> Vec<u8> {
    render_app_icon_buffer_at_size(accent, high_contrast, dark, size)
        .as_bytes()
        .to_vec()
}

fn render_app_icon_buffer_at_size(
    accent: AccentPalette,
    high_contrast: Option<HighContrastPalette>,
    dark: bool,
    size: u16,
) -> SharedPixelBuffer<Rgba8Pixel> {
    let colors = IconColors::from_env(accent, high_contrast, dark);
    let dim = u32::from(size);
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(dim, dim);
    let bytes = buffer.make_mut_bytes();
    let scale = CANVAS_SIZE / f32::from(size);
    let feather = 0.65 * scale;

    for row in 0..size {
        let row_offset = usize::from(row) * usize::from(size);
        for col in 0..size {
            let mut accum = [0.0_f32; 4];
            for (ox, oy) in SUBPIXEL_OFFSETS {
                let sample_x = (f32::from(col) + ox) * scale;
                let sample_y = (f32::from(row) + oy) * scale;
                let sample = sample_icon(sample_x, sample_y, feather, &colors);
                accum[0] += sample[0];
                accum[1] += sample[1];
                accum[2] += sample[2];
                accum[3] += sample[3];
            }
            let pixel = premultiplied_to_rgba8([
                0.25 * accum[0],
                0.25 * accum[1],
                0.25 * accum[2],
                0.25 * accum[3],
            ]);
            let base_idx = (row_offset + usize::from(col)) * 4;
            bytes[base_idx..base_idx + 4].copy_from_slice(&pixel);
        }
    }
    buffer
}

fn sample_icon(px: f32, py: f32, feather: f32, colors: &IconColors) -> [f32; 4] {
    let mut dst = sample_disc_layer(px, py, feather, colors);

    // Layer 2: Soft separate-metaphor drop shadow clipped strictly inside the disc.
    if !colors.high_contrast {
        let disc_mask = disc_ring_coverage(px, py, feather);
        if disc_mask > 0.0 {
            let shadow_dist = rounded_rect_sdf(
                px,
                py - 10.0,
                BADGE_LEFT,
                BADGE_TOP,
                BADGE_SIZE,
                BADGE_SIZE,
                BADGE_RADIUS,
            );
            let near_shadow = (1.0 - smoothstep(-6.0, 26.0, shadow_dist)) * 0.34;
            let far_shadow = (1.0 - smoothstep(-10.0, 56.0, shadow_dist - 8.0)) * 0.24;
            let shadow_alpha = (near_shadow + far_shadow).min(0.54) * disc_mask;
            if shadow_alpha > 1e-4 {
                dst = over(dst, colors.shadow, shadow_alpha);
            }
        }
    }

    // Layer 3: Overlapping Fluent audio authoring badge and 4 waveform bars.
    sample_badge_layer(dst, px, py, feather, colors)
}

fn sample_disc_layer(px: f32, py: f32, feather: f32, colors: &IconColors) -> [f32; 4] {
    let disc_mask = disc_ring_coverage(px, py, feather);
    if disc_mask <= 1e-4 {
        return [0.0; 4];
    }

    let dx = px - CENTER;
    let dy = py - CENTER;
    let radius = dx.hypot(dy);
    let grad_t = linear_grad_t(px, py, 132.0, 60.0, 380.0, 452.0);
    let base_rgb = three_stop_rgb(
        colors.disc_top,
        colors.disc_mid,
        colors.disc_bottom,
        0.40,
        grad_t,
    );
    let mut dst = over([0.0; 4], base_rgb, disc_mask);

    if colors.high_contrast {
        let outer_ring = stroke_coverage(radius - (DISC_OUTER_RADIUS - 3.0), 3.0, feather);
        let hub_ring = stroke_coverage(radius - HUB_OUTER_RADIUS, 2.0, feather);
        let inner_ring = stroke_coverage(radius - (DISC_INNER_RADIUS + 2.0), 2.5, feather);
        let rim = outer_ring.max(hub_ring).max(inner_ring);
        if rim > 1e-4 {
            dst = over(dst, colors.disc_rim_dark, rim * disc_mask);
        }
        return dst;
    }

    // Smooth continuous pure-white anisotropic optical sheen (zero hard pie-slice seams).
    let angle = dy.atan2(dx);
    let radial =
        ((radius - DISC_INNER_RADIUS) / (DISC_OUTER_RADIUS - DISC_INNER_RADIUS)).clamp(0.0, 1.0);
    let primary_axis = 0.5_f32.mul_add((2.0 * (angle + SHEEN_PHASE)).cos(), 0.5);
    let major_lobe = primary_axis * primary_axis;
    let tl_bias = 0.5_f32
        .mul_add((angle + SHEEN_PHASE).cos(), 0.5)
        .clamp(0.0, 1.0);
    let sheen_gain = 0.24_f32.mul_add(
        major_lobe,
        0.14_f32.mul_add(
            major_lobe * tl_bias,
            0.08_f32.mul_add(1.0 - major_lobe, 0.04),
        ),
    );
    let sheen_alpha = radial * sheen_gain * disc_mask;
    if sheen_alpha > 1e-4 {
        dst = over(dst, [1.0, 1.0, 1.0], sheen_alpha);
    }

    // Subtle concentric data track ring.
    let track_cov = stroke_coverage(radius - TRACK_RING_RADIUS, 1.5, feather);
    if track_cov > 1e-4 {
        dst = over(dst, [1.0, 1.0, 1.0], 0.20 * track_cov * disc_mask);
    }

    // Translucent clamping hub around the spindle hole.
    let hub_mask = sdf_coverage(radius - HUB_OUTER_RADIUS, feather)
        * sdf_coverage(DISC_INNER_RADIUS - radius, feather);
    if hub_mask > 1e-4 {
        let hub_t = linear_grad_t(px, py, 196.0, 182.0, 316.0, 330.0);
        let hub_alpha = (-0.24_f32).mul_add(hub_t, 0.40) * hub_mask;
        dst = over(dst, [1.0, 1.0, 1.0], hub_alpha);
    }

    let hub_edge = stroke_coverage(radius - HUB_OUTER_RADIUS, 1.2, feather);
    if hub_edge > 1e-4 {
        dst = over(dst, colors.disc_rim_dark, 0.26 * hub_edge * disc_mask);
    }
    let inner_bevel = stroke_coverage(radius - (DISC_INNER_RADIUS + 1.0), 1.4, feather);
    if inner_bevel > 1e-4 {
        dst = over(dst, colors.disc_rim_dark, 0.38 * inner_bevel * disc_mask);
    }

    // Outer rim bevel for crisp contrast on both Light and Dark surfaces.
    let rim_cov = stroke_coverage(radius - (DISC_OUTER_RADIUS - 1.2), 1.6, feather);
    if rim_cov > 1e-4 {
        let rim_t = linear_grad_t(px, py, 104.0, 74.0, 408.0, 438.0);
        let rim_rgb = if rim_t < 0.5 {
            [1.0, 1.0, 1.0]
        } else {
            mix_rgb([1.0, 1.0, 1.0], colors.disc_rim_dark, (rim_t - 0.5) * 2.0)
        };
        let rim_alpha = if rim_t < 0.5 {
            (-0.84_f32).mul_add(rim_t, 0.58)
        } else {
            0.36_f32.mul_add(rim_t - 0.5, 0.16)
        };
        dst = over(dst, rim_rgb, rim_alpha * rim_cov * disc_mask);
    }

    dst
}

fn sample_badge_layer(
    mut dst: [f32; 4],
    px: f32,
    py: f32,
    feather: f32,
    colors: &IconColors,
) -> [f32; 4] {
    let badge_dist = rounded_rect_sdf(
        px,
        py,
        BADGE_LEFT,
        BADGE_TOP,
        BADGE_SIZE,
        BADGE_SIZE,
        BADGE_RADIUS,
    );
    let badge_mask = sdf_coverage(badge_dist, feather);
    if badge_mask <= 1e-4 {
        return dst;
    }

    let fill_t = linear_grad_t(px, py, 324.0, 282.0, 438.0, 480.0);
    let fill_rgb = three_stop_rgb(
        colors.badge_top,
        colors.badge_mid,
        colors.badge_bottom,
        0.46,
        fill_t,
    );
    dst = over(dst, fill_rgb, badge_mask);

    // Crisp inner rim border around the badge.
    let border_cov = stroke_coverage(badge_dist + 2.0, 1.8, feather) * badge_mask;
    if border_cov > 1e-4 {
        if colors.high_contrast {
            dst = over(dst, colors.badge_border_top, border_cov);
        } else {
            let border_t = linear_grad_t(px, py, 304.0, 282.0, 458.0, 480.0);
            let border_rgb = three_stop_rgb(
                colors.badge_border_top,
                colors.badge_border_mid,
                colors.badge_border_bottom,
                0.48,
                border_t,
            );
            let border_alpha = if border_t < 0.48 {
                (-0.48_f32).mul_add(border_t / 0.48, 0.72)
            } else {
                0.16_f32.mul_add((border_t - 0.48) / 0.52, 0.24)
            };
            dst = over(dst, border_rgb, border_alpha * border_cov);
        }
    }

    // Four bold rounded waveform bars with subtle interior drop shadow.
    let bar_t = ((py - 321.0) / 120.0).clamp(0.0, 1.0);
    let bar_rgb = mix_rgb(colors.bar_top, colors.bar_bottom, bar_t);
    for (left, top, width, height, radius) in BARS {
        if !colors.high_contrast {
            let bar_shadow_dist = rounded_rect_sdf(px, py - 4.0, left, top, width, height, radius);
            let bar_shadow = (1.0 - smoothstep(-2.0, 12.0, bar_shadow_dist)) * 0.28 * badge_mask;
            if bar_shadow > 1e-4 {
                dst = over(dst, colors.shadow, bar_shadow);
            }
        }
        let bar_dist = rounded_rect_sdf(px, py, left, top, width, height, radius);
        let bar_cov = sdf_coverage(bar_dist, feather) * badge_mask;
        if bar_cov > 1e-4 {
            dst = over(dst, bar_rgb, bar_cov);
        }
    }

    dst
}

fn disc_ring_coverage(px: f32, py: f32, feather: f32) -> f32 {
    let radius = (px - CENTER).hypot(py - CENTER);
    let outer = sdf_coverage(radius - DISC_OUTER_RADIUS, feather);
    let inner = sdf_coverage(DISC_INNER_RADIUS - radius, feather);
    outer * inner
}

fn rounded_rect_sdf(
    px: f32,
    py: f32,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    radius: f32,
) -> f32 {
    let half_w = 0.5 * width;
    let half_h = 0.5 * height;
    let qx = (px - (left + half_w)).abs() - (half_w - radius);
    let qy = (py - (top + half_h)).abs() - (half_h - radius);
    let outside = qx.max(0.0).hypot(qy.max(0.0));
    let inside = qx.max(qy).min(0.0);
    outside + inside - radius
}

fn smoothstep(edge_start: f32, edge_end: f32, value: f32) -> f32 {
    let ratio = ((value - edge_start) / (edge_end - edge_start)).clamp(0.0, 1.0);
    ratio * ratio * (-2.0_f32).mul_add(ratio, 3.0)
}

fn sdf_coverage(distance: f32, feather: f32) -> f32 {
    1.0 - smoothstep(-feather, feather, distance)
}

fn stroke_coverage(distance: f32, half_width: f32, feather: f32) -> f32 {
    1.0 - smoothstep(half_width - feather, half_width + feather, distance.abs())
}

fn linear_grad_t(px: f32, py: f32, start_x: f32, start_y: f32, end_x: f32, end_y: f32) -> f32 {
    let vx = end_x - start_x;
    let vy = end_y - start_y;
    let len_sq = vx.mul_add(vx, vy * vy);
    if len_sq <= 1e-6 {
        return 0.0;
    }
    ((px - start_x).mul_add(vx, (py - start_y) * vy) / len_sq).clamp(0.0, 1.0)
}

fn rgb_unit([red, green, blue]: [u8; 3]) -> [f32; 3] {
    [
        f32::from(red) / 255.0,
        f32::from(green) / 255.0,
        f32::from(blue) / 255.0,
    ]
}

fn mix_rgb(first: [f32; 3], second: [f32; 3], ratio: f32) -> [f32; 3] {
    let factor = ratio.clamp(0.0, 1.0);
    [
        (second[0] - first[0]).mul_add(factor, first[0]),
        (second[1] - first[1]).mul_add(factor, first[1]),
        (second[2] - first[2]).mul_add(factor, first[2]),
    ]
}

fn three_stop_rgb(
    start: [f32; 3],
    mid: [f32; 3],
    end: [f32; 3],
    mid_pos: f32,
    position: f32,
) -> [f32; 3] {
    let pos = position.clamp(0.0, 1.0);
    if pos <= mid_pos {
        mix_rgb(start, mid, pos / mid_pos)
    } else {
        mix_rgb(mid, end, (pos - mid_pos) / (1.0 - mid_pos))
    }
}

fn over(dst: [f32; 4], src_rgb: [f32; 3], src_alpha: f32) -> [f32; 4] {
    let alpha = src_alpha.clamp(0.0, 1.0);
    let inv = 1.0 - alpha;
    [
        src_rgb[0].mul_add(alpha, dst[0] * inv),
        src_rgb[1].mul_add(alpha, dst[1] * inv),
        src_rgb[2].mul_add(alpha, dst[2] * inv),
        dst[3].mul_add(inv, alpha),
    ]
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "channel value is clamped to 0.0..=1.0 before scaling to u8"
)]
fn unit_channel_to_u8(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn premultiplied_to_rgba8(sample: [f32; 4]) -> [u8; 4] {
    let alpha = sample[3].clamp(0.0, 1.0);
    if alpha <= 1e-5 {
        return [0, 0, 0, 0];
    }
    [
        unit_channel_to_u8(sample[0] / alpha),
        unit_channel_to_u8(sample[1] / alpha),
        unit_channel_to_u8(sample[2] / alpha),
        unit_channel_to_u8(alpha),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel_at(buffer: &SharedPixelBuffer<Rgba8Pixel>, col: usize, row: usize) -> [u8; 4] {
        let stride = usize::try_from(buffer.width()).unwrap_or(usize::from(ICON_SIZE));
        let idx = (row * stride + col) * 4;
        let bytes = buffer.as_bytes();
        [bytes[idx], bytes[idx + 1], bytes[idx + 2], bytes[idx + 3]]
    }

    #[test]
    fn rendered_icon_has_transparent_corner_and_spindle_hole() {
        let buffer = render_app_icon_buffer(AccentPalette::default_blue(), None, false);
        assert_eq!(buffer.width(), u32::from(ICON_SIZE));
        assert_eq!(buffer.height(), u32::from(ICON_SIZE));

        // Top-left corner outside the disc and exact center spindle hole are transparent.
        assert_eq!(pixel_at(&buffer, 2, 2)[3], 0);
        let center = usize::from(ICON_SIZE) / 2;
        assert_eq!(pixel_at(&buffer, center, center)[3], 0);

        // Disc body (top-center) and overlapping audio badge (bottom-right) are opaque.
        assert_eq!(pixel_at(&buffer, center, 24)[3], 255);
        assert_eq!(pixel_at(&buffer, 108, 108)[3], 255);
    }

    #[test]
    fn rendered_icon_changes_hue_with_windows_accent_palette() {
        let blue = render_app_icon_buffer(AccentPalette::default_blue(), None, false);
        let rose = render_app_icon_buffer(
            AccentPalette::from_base_rgb([0xE3, 0x00, 0x8C]),
            None,
            false,
        );

        let blue_disc = pixel_at(&blue, 40, 40);
        let rose_disc = pixel_at(&rose, 40, 40);
        assert!(blue_disc[2] > blue_disc[0]);
        assert!(rose_disc[0] > rose_disc[1]);
        assert_ne!(blue_disc, rose_disc);
    }

    #[test]
    fn rendered_icon_respects_high_contrast_palette() {
        let hc = HighContrastPalette {
            window: [0x00, 0x00, 0x00],
            text: [0xFF, 0xFF, 0xFF],
            disabled_text: [0x3F, 0xF2, 0x3F],
            highlight: [0x1A, 0xEB, 0xFF],
            highlight_text: [0x00, 0x00, 0x00],
            button_face: [0x00, 0x00, 0x00],
            button_text: [0xFF, 0xFF, 0xFF],
            hotlight: [0xFF, 0xFF, 0x00],
        };
        let buffer = render_app_icon_buffer(AccentPalette::default_blue(), Some(hc), true);
        // Inside the badge (between bars), color matches the High Contrast highlight.
        let badge_sample = pixel_at(&buffer, 86, 86);
        assert_eq!(badge_sample, [0x1A, 0xEB, 0xFF, 255]);
    }

    #[test]
    fn physical_icon_sizes_render_the_same_geometry_without_stretching() {
        let palette = AccentPalette::default_blue();
        for size in [16_u16, 24, 32, 48, 256] {
            let buffer = render_app_icon_buffer_at_size(palette, None, false, size);
            assert_eq!(buffer.width(), u32::from(size));
            assert_eq!(buffer.height(), u32::from(size));
            let bytes = render_app_icon_rgba(palette, None, false, size);
            assert_eq!(bytes.len(), usize::from(size) * usize::from(size) * 4);

            let center = usize::from(size) / 2;
            assert!(
                pixel_at(&buffer, center, center)[3] < 32,
                "spindle hole at {size}px: {:?}",
                pixel_at(&buffer, center, center)
            );
            let badge = (usize::from(size) * 381 + 256) / 512;
            assert_eq!(
                pixel_at(&buffer, badge, badge)[3],
                255,
                "waveform badge at {size}px"
            );
        }
    }

    #[test]
    fn zero_sized_renderer_does_not_panic() {
        let buffer = render_app_icon_buffer_at_size(AccentPalette::default_blue(), None, false, 0);
        assert_eq!((buffer.width(), buffer.height()), (0, 0));
    }
}
