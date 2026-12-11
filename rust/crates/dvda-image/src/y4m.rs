//! Single-frame DVD menu Y4M serialization, preserving the bridge's integer rounding.
use std::io::{self, Write};

fn validate_header(
    width: usize,
    height: usize,
    rate: &str,
    aspect: &str,
    channels: usize,
    len: usize,
) -> io::Result<(usize, &'static str)> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "invalid Y4M frame parameters");
    if width == 0
        || height == 0
        || width > 16384
        || height > 16384
        || !width.is_multiple_of(2)
        || !height.is_multiple_of(2)
        || !matches!(rate, "25" | "30")
        || !matches!(aspect, "1:1" | "4:3" | "16:9" | "2.21:1")
    {
        return Err(invalid());
    }
    let n = width.checked_mul(height).ok_or_else(invalid)?;
    if n.checked_mul(channels).ok_or_else(invalid)? != len {
        return Err(invalid());
    }
    let fraction = if rate == "30" { "30000:1001" } else { "25:1" };
    Ok((n, fraction))
}

/// Write one progressive 4:2:0 frame. Validation completes before any output is written.
/// The caller owns flushing, syncing and removal of failed filesystem outputs.
///
/// # Errors
/// Rejects invalid dimensions, rates, aspect ratios, and buffer sizes, and propagates output failures.
pub fn write_rgb(
    output: &mut impl Write,
    rgb: &[u8],
    width: usize,
    height: usize,
    rate: &str,
    aspect: &str,
) -> io::Result<()> {
    let (n, fraction) = validate_header(width, height, rate, aspect, 3, rgb.len())?;
    let mut yy = vec![0; n];
    let mut uu = vec![0; n / 4];
    let mut vv = vec![0; n / 4];
    for (dst, &[r, g, b]) in yy.iter_mut().zip(rgb.as_chunks::<3>().0) {
        *dst = y(r, g, b);
    }
    let row_bytes = width * 3;
    let half_w = width / 2;
    for (row_idx, pair) in rgb.chunks_exact(row_bytes * 2).enumerate() {
        let (row0, row1) = pair.split_at(row_bytes);
        let dst_start = row_idx * half_w;
        let uu_row = &mut uu[dst_start..dst_start + half_w];
        let vv_row = &mut vv[dst_start..dst_start + half_w];
        for ((&[r0, g0, b0, r1, g1, b1], &[r2, g2, b2, r3, g3, b3]), (du, dv)) in row0
            .as_chunks::<6>()
            .0
            .iter()
            .zip(row1.as_chunks::<6>().0)
            .zip(uu_row.iter_mut().zip(vv_row))
        {
            let r = ((u32::from(r0) + u32::from(r1) + u32::from(r2) + u32::from(r3) + 2) / 4)
                .to_le_bytes()[0];
            let g = ((u32::from(g0) + u32::from(g1) + u32::from(g2) + u32::from(g3) + 2) / 4)
                .to_le_bytes()[0];
            let b = ((u32::from(b0) + u32::from(b1) + u32::from(b2) + u32::from(b3) + 2) / 4)
                .to_le_bytes()[0];
            *du = u(r, g, b);
            *dv = v(r, g, b);
        }
    }
    let header = format!("YUV4MPEG2 W{width} H{height} F{fraction} Ip A{aspect} C420jpeg\nFRAME\n");
    output.write_all(header.as_bytes())?;
    output.write_all(&yy)?;
    output.write_all(&uu)?;
    output.write_all(&vv)
}

/// Write one progressive 4:2:0 frame directly from RGBA pixels, ignoring alpha without copying to RGB.
///
/// # Errors
/// Rejects invalid dimensions, rates, aspect ratios, and buffer sizes, and propagates output failures.
pub fn write_rgba(
    output: &mut impl Write,
    rgba: &[u8],
    width: usize,
    height: usize,
    rate: &str,
    aspect: &str,
) -> io::Result<()> {
    let (n, fraction) = validate_header(width, height, rate, aspect, 4, rgba.len())?;
    let mut yy = vec![0; n];
    let mut uu = vec![0; n / 4];
    let mut vv = vec![0; n / 4];
    for (dst, &[r, g, b, _]) in yy.iter_mut().zip(rgba.as_chunks::<4>().0) {
        *dst = y(r, g, b);
    }
    let row_bytes = width * 4;
    let half_w = width / 2;
    for (row_idx, pair) in rgba.chunks_exact(row_bytes * 2).enumerate() {
        let (row0, row1) = pair.split_at(row_bytes);
        let dst_start = row_idx * half_w;
        let uu_row = &mut uu[dst_start..dst_start + half_w];
        let vv_row = &mut vv[dst_start..dst_start + half_w];
        for ((&[r0, g0, b0, _, r1, g1, b1, _], &[r2, g2, b2, _, r3, g3, b3, _]), (du, dv)) in row0
            .as_chunks::<8>()
            .0
            .iter()
            .zip(row1.as_chunks::<8>().0)
            .zip(uu_row.iter_mut().zip(vv_row))
        {
            let r = ((u32::from(r0) + u32::from(r1) + u32::from(r2) + u32::from(r3) + 2) / 4)
                .to_le_bytes()[0];
            let g = ((u32::from(g0) + u32::from(g1) + u32::from(g2) + u32::from(g3) + 2) / 4)
                .to_le_bytes()[0];
            let b = ((u32::from(b0) + u32::from(b1) + u32::from(b2) + u32::from(b3) + 2) / 4)
                .to_le_bytes()[0];
            *du = u(r, g, b);
            *dv = v(r, g, b);
        }
    }
    let header = format!("YUV4MPEG2 W{width} H{height} F{fraction} Ip A{aspect} C420jpeg\nFRAME\n");
    output.write_all(header.as_bytes())?;
    output.write_all(&yy)?;
    output.write_all(&uu)?;
    output.write_all(&vv)
}

fn byte(value: i32) -> u8 {
    u8::try_from(value.clamp(0, 255)).expect("clamped to byte range")
}
fn y(r: u8, g: u8, b: u8) -> u8 {
    byte(((66 * i32::from(r) + 129 * i32::from(g) + 25 * i32::from(b) + 128) >> 8) + 16)
}
fn u(r: u8, g: u8, b: u8) -> u8 {
    byte(((-38 * i32::from(r) - 74 * i32::from(g) + 112 * i32::from(b) + 128) >> 8) + 128)
}
fn v(r: u8, g: u8, b: u8) -> u8 {
    byte(((112 * i32::from(r) - 94 * i32::from(g) - 18 * i32::from(b) + 128) >> 8) + 128)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_frame_bytes() {
        for (rate, fraction) in [("25", "25:1"), ("30", "30000:1001")] {
            for aspect in ["1:1", "4:3", "16:9", "2.21:1"] {
                let mut output = Vec::new();
                write_rgb(&mut output, &[255, 0, 0].repeat(4), 2, 2, rate, aspect).unwrap();
                let mut expected =
                    format!("YUV4MPEG2 W2 H2 F{fraction} Ip A{aspect} C420jpeg\nFRAME\n")
                        .into_bytes();
                expected.extend_from_slice(&[82, 82, 82, 82, 90, 240]);
                assert_eq!(output, expected);
            }
        }
    }

    #[test]
    fn chroma_averages_rgb_before_conversion() {
        let rgb = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255];
        let mut output = Vec::new();
        write_rgb(&mut output, &rgb, 2, 2, "25", "4:3").unwrap();
        assert!(output.ends_with(&[82, 144, 41, 235, 128, 128]));
    }

    #[test]
    fn write_rgba_matches_write_rgb_and_rejects_invalid() {
        let rgb = [
            255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 10, 20, 30, 40, 50, 60, 70, 80, 90,
            100, 110, 120,
        ];
        let rgba: Vec<u8> = rgb
            .as_chunks::<3>()
            .0
            .iter()
            .enumerate()
            .flat_map(|(i, &[r, g, b])| [r, g, b, u8::try_from(i * 17 % 256).unwrap()])
            .collect();
        let mut out_rgb = Vec::new();
        let mut out_rgba = Vec::new();
        write_rgb(&mut out_rgb, &rgb, 4, 2, "30", "16:9").unwrap();
        write_rgba(&mut out_rgba, &rgba, 4, 2, "30", "16:9").unwrap();
        assert_eq!(out_rgba, out_rgb);
        let mut bad = Vec::new();
        assert_eq!(
            write_rgba(&mut bad, &[0; 15], 2, 2, "25", "4:3")
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(bad, Vec::<u8>::new());
    }

    #[test]
    fn rejects_invalid_input_before_writing() {
        for (width, height, rate, aspect, len) in [
            (0, 2, "25", "4:3", 0),
            (3, 2, "25", "4:3", 18),
            (2, 3, "25", "4:3", 18),
            (16386, 2, "25", "4:3", 0),
            (2, 2, "24", "4:3", 12),
            (2, 2, "25", "3:2", 12),
            (2, 2, "25", "4:3", 11),
            (2, 2, "25", "4:3", 13),
            (usize::MAX, 2, "25", "4:3", 0),
        ] {
            let mut output = Vec::new();
            let err =
                write_rgb(&mut output, &vec![0; len], width, height, rate, aspect).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
            assert_eq!(output, [] as [u8; 0]);
        }
    }

    #[test]
    fn propagates_output_failure() {
        let mut buffer = [0u8; 4];
        let err = write_rgb(&mut buffer.as_mut_slice(), &[0; 12], 2, 2, "25", "4:3").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::WriteZero);
    }
}
