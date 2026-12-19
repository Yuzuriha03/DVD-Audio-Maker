//! Bit-exact orthogonal SIMD kernels for MLP analysis.
//!
//! Vectorization is strictly orthogonal across independent lags, frames or
//! output positions. Every lane keeps the exact scalar multiply/add order, and
//! no fused multiply-add or within-lane reassociation is used. Results are
//! bit-exact IEEE-754 equal to the scalar reference for finite values; all
//! production MLP callers validate or reject non-finite results via
//! `is_finite()`, while NaN payload and sign bits are architecture-defined in
//! Rust.

/// Computes per-block correlation sums for lags `0..=order`.
#[cfg(any(test, not(target_arch = "aarch64")))]
#[allow(
    clippy::suboptimal_flops,
    reason = "Separate multiply and add preserves the exact scalar IEEE-754 rounding order"
)]
fn accumulate_correlation_scalar(y: &[f64; 209], length: usize, order: usize, r: &mut [f64; 50]) {
    for (k, correlation) in r[..=order].iter_mut().enumerate() {
        *correlation += correlation_lag_scalar(y, length, k);
    }
}

#[allow(
    clippy::suboptimal_flops,
    reason = "Separate multiply and add preserves the exact scalar IEEE-754 rounding order"
)]
fn correlation_lag_scalar(y: &[f64; 209], length: usize, k: usize) -> f64 {
    let mut sum = 0.0;
    for n in 0..length {
        sum += y[49 + n] * y[49 - k + n];
    }
    sum
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn accumulate_correlation_avx2(
    y: &[f64; 209],
    length: usize,
    order: usize,
    r: &mut [f64; 50],
) {
    use std::arch::x86_64::{
        __m256d, _mm256_add_pd, _mm256_loadu_pd, _mm256_mul_pd, _mm256_set1_pd, _mm256_setzero_pd,
        _mm256_storeu_pd,
    };

    let mut k = 0;
    while k + 3 <= order {
        let mut sum = _mm256_setzero_pd();
        let delayed_base = 46 - k;
        for n in 0..length {
            // SAFETY: `k + 3 <= order <= 49` keeps the four-load inside `y`.
            let delayed = unsafe { _mm256_loadu_pd(y.as_ptr().add(delayed_base + n)) };
            let current = _mm256_set1_pd(y[49 + n]);
            let product: __m256d = _mm256_mul_pd(current, delayed);
            sum = _mm256_add_pd(sum, product);
        }
        let mut lanes = [0.0; 4];
        // SAFETY: `lanes` contains exactly four `f64` elements.
        unsafe { _mm256_storeu_pd(lanes.as_mut_ptr(), sum) };
        r[k] += lanes[3];
        r[k + 1] += lanes[2];
        r[k + 2] += lanes[1];
        r[k + 3] += lanes[0];
        k += 4;
    }
    for (lag, correlation) in r[..=order].iter_mut().enumerate().skip(k) {
        *correlation += correlation_lag_scalar(y, length, lag);
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn accumulate_correlation_neon(
    y: &[f64; 209],
    length: usize,
    order: usize,
    r: &mut [f64; 50],
) {
    use std::arch::aarch64::{vaddq_f64, vdupq_n_f64, vgetq_lane_f64, vld1q_f64, vmulq_f64};

    let mut k = 0;
    while k < order {
        let mut sum = vdupq_n_f64(0.0);
        let delayed_base = 48 - k;
        for n in 0..length {
            // SAFETY: `k + 1 <= order <= 49` keeps the two-load inside `y`.
            let delayed = unsafe { vld1q_f64(y.as_ptr().add(delayed_base + n)) };
            let current = vdupq_n_f64(y[49 + n]);
            sum = vaddq_f64(sum, vmulq_f64(current, delayed));
        }
        r[k] += vgetq_lane_f64::<1>(sum);
        r[k + 1] += vgetq_lane_f64::<0>(sum);
        k += 2;
    }
    for (lag, correlation) in r[..=order].iter_mut().enumerate().skip(k) {
        *correlation += correlation_lag_scalar(y, length, lag);
    }
}

pub(crate) fn accumulate_correlation(
    y: &[f64; 209],
    length: usize,
    order: usize,
    r: &mut [f64; 50],
) {
    assert!(length <= 160);
    assert!(order <= 49);
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: runtime detection confirmed AVX2 support.
            unsafe { accumulate_correlation_avx2(y, length, order, r) };
        } else {
            accumulate_correlation_scalar(y, length, order, r);
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        // SAFETY: NEON is mandatory on AArch64 targets.
        unsafe { accumulate_correlation_neon(y, length, order, r) };
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        accumulate_correlation_scalar(y, length, order, r);
    }
}

#[allow(
    clippy::suboptimal_flops,
    reason = "Impulse autocorrelation keeps the exact scalar multiply/add order"
)]
fn iir_impulse_scalar_value(impulse: &[f64; 50], tail: usize, initial: f64, j: usize) -> f64 {
    let mut sum = initial;
    for m in 0..=(tail - j) {
        sum += impulse[j + m] * impulse[m];
    }
    sum
}

#[cfg(any(test, not(target_arch = "aarch64")))]
fn iir_impulse_autocorrelation_scalar(impulse: &[f64; 50], tail: usize, h: &mut [f64; 50]) {
    for (j, value) in h[..=tail].iter_mut().enumerate() {
        *value = iir_impulse_scalar_value(impulse, tail, *value, j);
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn iir_impulse_autocorrelation_avx2(impulse: &[f64; 50], tail: usize, h: &mut [f64; 50]) {
    use std::arch::x86_64::{
        _mm256_add_pd, _mm256_loadu_pd, _mm256_mul_pd, _mm256_set1_pd, _mm256_storeu_pd,
    };

    let mut j = 0;
    while j + 3 <= tail {
        let last_common = tail - j - 3;
        // SAFETY: `j + 4 <= tail + 1 <= 50`, so four `h` lanes are in bounds.
        let mut sum = unsafe { _mm256_loadu_pd(h.as_ptr().add(j)) };
        for m in 0..=last_common {
            // SAFETY: `j + m + 3 <= tail <= 49` keeps four impulse samples in bounds.
            let shifted = unsafe { _mm256_loadu_pd(impulse.as_ptr().add(j + m)) };
            let original = _mm256_set1_pd(impulse[m]);
            sum = _mm256_add_pd(sum, _mm256_mul_pd(shifted, original));
        }
        let mut lanes = [0.0; 4];
        // SAFETY: `lanes` contains exactly four `f64` elements.
        unsafe { _mm256_storeu_pd(lanes.as_mut_ptr(), sum) };
        let mut s0 = lanes[0];
        let mut s1 = lanes[1];
        let mut s2 = lanes[2];
        let remaining_start = last_common + 1;
        for m in remaining_start..=tail - j {
            s0 += impulse[j + m] * impulse[m];
        }
        for m in remaining_start..(tail - j) {
            s1 += impulse[j + 1 + m] * impulse[m];
        }
        s2 += impulse[j + 2 + remaining_start] * impulse[remaining_start];
        h[j] = s0;
        h[j + 1] = s1;
        h[j + 2] = s2;
        h[j + 3] = lanes[3];
        j += 4;
    }
    let start = j;
    for (j, value) in h[..=tail].iter_mut().enumerate().skip(start) {
        *value = iir_impulse_scalar_value(impulse, tail, *value, j);
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn iir_impulse_autocorrelation_neon(impulse: &[f64; 50], tail: usize, h: &mut [f64; 50]) {
    use std::arch::aarch64::{vaddq_f64, vdupq_n_f64, vgetq_lane_f64, vld1q_f64, vmulq_f64};

    let mut j = 0;
    while j < tail {
        let last_common = tail - j - 1;
        // SAFETY: `j + 2 <= tail + 1 <= 50`, so both `h` lanes are in bounds.
        let mut sum = unsafe { vld1q_f64(h.as_ptr().add(j)) };
        for m in 0..=last_common {
            // SAFETY: `j + m + 1 <= tail <= 49` keeps both impulse samples in bounds.
            let shifted = unsafe { vld1q_f64(impulse.as_ptr().add(j + m)) };
            let original = vdupq_n_f64(impulse[m]);
            sum = vaddq_f64(sum, vmulq_f64(shifted, original));
        }
        let mut s0 = vgetq_lane_f64::<0>(sum);
        let s1 = vgetq_lane_f64::<1>(sum);
        let remaining = tail - j;
        s0 += impulse[j + remaining] * impulse[remaining];
        h[j] = s0;
        h[j + 1] = s1;
        j += 2;
    }
    let start = j;
    for (j, value) in h[..=tail].iter_mut().enumerate().skip(start) {
        *value = iir_impulse_scalar_value(impulse, tail, *value, j);
    }
}

pub(crate) fn iir_impulse_autocorrelation(impulse: &[f64; 50], tail: usize, h: &mut [f64; 50]) {
    assert!(tail < impulse.len());
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: runtime detection confirmed AVX2 support.
            unsafe { iir_impulse_autocorrelation_avx2(impulse, tail, h) };
        } else {
            iir_impulse_autocorrelation_scalar(impulse, tail, h);
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        // SAFETY: NEON is mandatory on AArch64 targets.
        unsafe { iir_impulse_autocorrelation_neon(impulse, tail, h) };
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        iir_impulse_autocorrelation_scalar(impulse, tail, h);
    }
}

#[cfg(any(test, not(target_arch = "aarch64")))]
#[allow(
    clippy::suboptimal_flops,
    reason = "Weighted correlation keeps the exact scalar multiply/add order"
)]
fn iir_weighted_correlation_scalar(
    correlation: &[f64],
    h: &[f64; 50],
    aorder: usize,
    tail: usize,
    r: &mut [f64; 9],
) {
    for n in 0..=aorder {
        r[n] = h[0] * correlation[n];
        for j in 1..=tail {
            let index = n.abs_diff(j);
            r[n] += (correlation[index] + correlation[n + j]) * h[j];
        }
    }
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
fn mirror_correlation(correlation: &[f64], lag: usize) -> [f64; 100] {
    let mut corr_sym = [0.0; 100];
    for k in 0..=lag {
        corr_sym[50 + k] = correlation[k];
        if k != 0 {
            corr_sym[50 - k] = correlation[k];
        }
    }
    corr_sym
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn iir_weighted_correlation_avx2(
    correlation: &[f64],
    h: &[f64; 50],
    aorder: usize,
    tail: usize,
    r: &mut [f64; 9],
) {
    use std::arch::x86_64::{
        _mm256_add_pd, _mm256_loadu_pd, _mm256_mul_pd, _mm256_set1_pd, _mm256_storeu_pd,
    };

    let corr_sym = mirror_correlation(correlation, aorder + tail);
    let mut n = 0;
    while n + 3 <= aorder {
        // SAFETY: `n + 3 <= aorder <= 8` keeps four mirrored lags in bounds.
        let direct = unsafe { _mm256_loadu_pd(corr_sym.as_ptr().add(50 + n)) };
        let mut acc = _mm256_mul_pd(_mm256_set1_pd(h[0]), direct);
        for (j, &coefficient) in h.iter().enumerate().take(tail + 1).skip(1) {
            // SAFETY: mirrored indices stay in `1..=99` for `aorder + tail <= 49`.
            let lower = unsafe { _mm256_loadu_pd(corr_sym.as_ptr().add(50 + n - j)) };
            // SAFETY: mirrored indices stay in `1..=99` for `aorder + tail <= 49`.
            let upper = unsafe { _mm256_loadu_pd(corr_sym.as_ptr().add(50 + n + j)) };
            let pair = _mm256_add_pd(lower, upper);
            let term = _mm256_mul_pd(pair, _mm256_set1_pd(coefficient));
            acc = _mm256_add_pd(acc, term);
        }
        // SAFETY: `n + 4 <= aorder + 1 <= 9` keeps the output inside `r`.
        unsafe { _mm256_storeu_pd(r.as_mut_ptr().add(n), acc) };
        n += 4;
    }
    for n in n..=aorder {
        r[n] = h[0] * corr_sym[50 + n];
        for j in 1..=tail {
            r[n] += (corr_sym[50 + n - j] + corr_sym[50 + n + j]) * h[j];
        }
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn iir_weighted_correlation_neon(
    correlation: &[f64],
    h: &[f64; 50],
    aorder: usize,
    tail: usize,
    r: &mut [f64; 9],
) {
    use std::arch::aarch64::{vaddq_f64, vdupq_n_f64, vgetq_lane_f64, vld1q_f64, vmulq_f64};

    let corr_sym = mirror_correlation(correlation, aorder + tail);
    let mut n = 0;
    while n < aorder {
        // SAFETY: `n + 1 <= aorder <= 8` keeps both mirrored lags in bounds.
        let direct = unsafe { vld1q_f64(corr_sym.as_ptr().add(50 + n)) };
        let mut acc = vmulq_f64(vdupq_n_f64(h[0]), direct);
        for (j, &coefficient) in h.iter().enumerate().take(tail + 1).skip(1) {
            // SAFETY: mirrored indices stay in `1..=99` for `aorder + tail <= 49`.
            let lower = unsafe { vld1q_f64(corr_sym.as_ptr().add(50 + n - j)) };
            // SAFETY: mirrored indices stay in `1..=99` for `aorder + tail <= 49`.
            let upper = unsafe { vld1q_f64(corr_sym.as_ptr().add(50 + n + j)) };
            let pair = vaddq_f64(lower, upper);
            let term = vmulq_f64(pair, vdupq_n_f64(coefficient));
            acc = vaddq_f64(acc, term);
        }
        r[n] = vgetq_lane_f64::<0>(acc);
        r[n + 1] = vgetq_lane_f64::<1>(acc);
        n += 2;
    }
    for n in n..=aorder {
        r[n] = h[0] * corr_sym[50 + n];
        for j in 1..=tail {
            r[n] += (corr_sym[50 + n - j] + corr_sym[50 + n + j]) * h[j];
        }
    }
}

pub(crate) fn iir_weighted_correlation(
    correlation: &[f64],
    h: &[f64; 50],
    aorder: usize,
    tail: usize,
    r: &mut [f64; 9],
) {
    assert!(aorder <= 8);
    assert!(tail <= 49 - aorder);
    assert!(correlation.len() > aorder + tail);
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: runtime detection confirmed AVX2 support.
            unsafe { iir_weighted_correlation_avx2(correlation, h, aorder, tail, r) };
        } else {
            iir_weighted_correlation_scalar(correlation, h, aorder, tail, r);
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        // SAFETY: NEON is mandatory on AArch64 targets.
        unsafe { iir_weighted_correlation_neon(correlation, h, aorder, tail, r) };
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        iir_weighted_correlation_scalar(correlation, h, aorder, tail, r);
    }
}

#[cfg(any(test, not(target_arch = "aarch64")))]
#[allow(
    clippy::suboptimal_flops,
    reason = "Covariance accumulation preserves the exact scalar multiply/add order"
)]
fn accumulate_covariance_scalar(
    difference: &[f64; 960],
    count: usize,
    channels: usize,
    covariance: &mut [f64; 36],
) -> Result<(), ()> {
    let rows = difference[..count * 6].as_chunks::<6>().0;
    for ch in 0..channels {
        for j in ch..channels {
            let mut dot = 0.0;
            for row in rows {
                dot += row[ch] * row[j];
            }
            let value = dot + covariance[ch * 6 + j];
            if !value.is_finite() {
                return Err(());
            }
            covariance[ch * 6 + j] = value;
            covariance[j * 6 + ch] = value;
        }
    }
    Ok(())
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn accumulate_covariance_avx2(
    difference: &[f64; 960],
    count: usize,
    channels: usize,
    covariance: &mut [f64; 36],
) -> Result<(), ()> {
    use std::arch::x86_64::{
        _mm256_add_pd, _mm256_loadu_pd, _mm256_mul_pd, _mm256_set1_pd, _mm256_setzero_pd,
        _mm256_storeu_pd,
    };

    let rows = difference[..count * 6].as_chunks::<6>().0;
    for ch in 0..channels {
        let mut j = ch;
        while j + 3 < channels {
            let mut acc = _mm256_setzero_pd();
            for row in rows {
                // SAFETY: `j + 3 < channels <= 6` keeps four columns inside the six-value row.
                let column = unsafe { _mm256_loadu_pd(row.as_ptr().add(j)) };
                let scalar = _mm256_set1_pd(row[ch]);
                acc = _mm256_add_pd(acc, _mm256_mul_pd(scalar, column));
            }
            let base = ch * 6 + j;
            // SAFETY: `base + 3 <= 35`, so four covariance values are in bounds.
            let existing = unsafe { _mm256_loadu_pd(covariance.as_ptr().add(base)) };
            let total = _mm256_add_pd(acc, existing);
            let mut values = [0.0; 4];
            // SAFETY: `values` contains exactly four `f64` elements.
            unsafe { _mm256_storeu_pd(values.as_mut_ptr(), total) };
            for (offset, value) in values.into_iter().enumerate() {
                if !value.is_finite() {
                    return Err(());
                }
                let column = j + offset;
                covariance[ch * 6 + column] = value;
                covariance[column * 6 + ch] = value;
            }
            j += 4;
        }
        for j in j..channels {
            let mut dot = 0.0;
            for row in rows {
                dot += row[ch] * row[j];
            }
            let value = dot + covariance[ch * 6 + j];
            if !value.is_finite() {
                return Err(());
            }
            covariance[ch * 6 + j] = value;
            covariance[j * 6 + ch] = value;
        }
    }
    Ok(())
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn accumulate_covariance_neon(
    difference: &[f64; 960],
    count: usize,
    channels: usize,
    covariance: &mut [f64; 36],
) -> Result<(), ()> {
    use std::arch::aarch64::{vaddq_f64, vdupq_n_f64, vgetq_lane_f64, vld1q_f64, vmulq_f64};

    let rows = difference[..count * 6].as_chunks::<6>().0;
    for ch in 0..channels {
        let mut j = ch;
        while j + 1 < channels {
            let mut acc = vdupq_n_f64(0.0);
            for row in rows {
                // SAFETY: `j + 1 < channels <= 6` keeps two columns inside the six-value row.
                let column = unsafe { vld1q_f64(row.as_ptr().add(j)) };
                let scalar = vdupq_n_f64(row[ch]);
                acc = vaddq_f64(acc, vmulq_f64(scalar, column));
            }
            let base = ch * 6 + j;
            // SAFETY: `base + 1 <= 35`, so both covariance values are in bounds.
            let existing = unsafe { vld1q_f64(covariance.as_ptr().add(base)) };
            let total = vaddq_f64(acc, existing);
            let values = [vgetq_lane_f64::<0>(total), vgetq_lane_f64::<1>(total)];
            for (offset, value) in values.into_iter().enumerate() {
                if !value.is_finite() {
                    return Err(());
                }
                let column = j + offset;
                covariance[ch * 6 + column] = value;
                covariance[column * 6 + ch] = value;
            }
            j += 2;
        }
        for j in j..channels {
            let mut dot = 0.0;
            for row in rows {
                dot += row[ch] * row[j];
            }
            let value = dot + covariance[ch * 6 + j];
            if !value.is_finite() {
                return Err(());
            }
            covariance[ch * 6 + j] = value;
            covariance[j * 6 + ch] = value;
        }
    }
    Ok(())
}

pub(crate) fn accumulate_covariance(
    difference: &[f64; 960],
    count: usize,
    channels: usize,
    covariance: &mut [f64; 36],
) -> Result<(), ()> {
    assert!(count <= 160);
    assert!((1..=6).contains(&channels));
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: runtime detection confirmed AVX2 support.
            return unsafe { accumulate_covariance_avx2(difference, count, channels, covariance) };
        }
        accumulate_covariance_scalar(difference, count, channels, covariance)
    }
    #[cfg(target_arch = "aarch64")]
    {
        // SAFETY: NEON is mandatory on AArch64 targets.
        unsafe { accumulate_covariance_neon(difference, count, channels, covariance) }
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        accumulate_covariance_scalar(difference, count, channels, covariance)
    }
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[allow(
    clippy::cast_precision_loss,
    reason = "FIR history deliberately stages PCM samples through the reference f32 state"
)]
fn stage_fir_chunk(
    initial_input: &[f32; 8],
    input: &[i32],
    base: usize,
    hist: &mut [f32; 168],
) -> usize {
    let chunk_len = (input.len() - base).min(160);
    for t in 0..8 {
        hist[7 - t] = if t < base {
            input[base - 1 - t] as f32
        } else {
            initial_input[t - base]
        };
    }
    for (offset, &sample) in input[base..base + chunk_len].iter().enumerate() {
        hist[8 + offset] = sample as f32;
    }
    chunk_len
}

#[cfg(any(test, not(target_arch = "aarch64")))]
#[allow(
    clippy::cast_precision_loss,
    clippy::suboptimal_flops,
    reason = "FIR prediction stages samples through the reference f32 state and preserves multiply/add order"
)]
fn fir_only_predictions_scalar(
    coefficients: &[f64; 8],
    direct: usize,
    initial_input: &[f32; 8],
    input: &[i32],
    out_predictions: &mut [f64],
) {
    let mut history = *initial_input;
    for (n, &sample) in input.iter().enumerate() {
        let mut prediction = 0.0;
        for (&coefficient, &hist) in coefficients.iter().zip(&history).take(direct) {
            prediction += coefficient * f64::from(hist);
        }
        out_predictions[n] = prediction;
        history.copy_within(..7, 1);
        history[0] = sample as f32;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn fir_only_predictions_avx2(
    coefficients: &[f64; 8],
    direct: usize,
    initial_input: &[f32; 8],
    input: &[i32],
    out_predictions: &mut [f64],
) {
    use std::arch::x86_64::{
        _mm_loadu_ps, _mm256_add_pd, _mm256_cvtps_pd, _mm256_mul_pd, _mm256_set1_pd,
        _mm256_setzero_pd, _mm256_storeu_pd,
    };

    let mut base = 0;
    while base < input.len() {
        let mut hist = [0.0f32; 168];
        let chunk_len = stage_fir_chunk(initial_input, input, base, &mut hist);
        let mut n = 0;
        while n + 3 < chunk_len {
            let mut acc = _mm256_setzero_pd();
            for (t, &coefficient) in coefficients.iter().enumerate().take(direct) {
                // SAFETY: staged history keeps `7 + n - t .. 7 + n - t + 4` in bounds.
                let raw = unsafe { _mm_loadu_ps(hist.as_ptr().add(7 + n - t)) };
                let widened = _mm256_cvtps_pd(raw);
                acc = _mm256_add_pd(acc, _mm256_mul_pd(_mm256_set1_pd(coefficient), widened));
            }
            let mut values = [0.0; 4];
            // SAFETY: `values` contains exactly four `f64` elements.
            unsafe { _mm256_storeu_pd(values.as_mut_ptr(), acc) };
            out_predictions[base + n..base + n + 4].copy_from_slice(&values);
            n += 4;
        }
        for n in n..chunk_len {
            let mut prediction = 0.0;
            for t in 0..direct {
                prediction += coefficients[t] * f64::from(hist[7 + n - t]);
            }
            out_predictions[base + n] = prediction;
        }
        base += chunk_len;
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn fir_only_predictions_neon(
    coefficients: &[f64; 8],
    direct: usize,
    initial_input: &[f32; 8],
    input: &[i32],
    out_predictions: &mut [f64],
) {
    use std::arch::aarch64::{
        vaddq_f64, vcvt_f64_f32, vdupq_n_f64, vgetq_lane_f64, vld1_f32, vmulq_f64,
    };

    let mut base = 0;
    while base < input.len() {
        let mut hist = [0.0f32; 168];
        let chunk_len = stage_fir_chunk(initial_input, input, base, &mut hist);
        let mut n = 0;
        while n + 1 < chunk_len {
            let mut acc = vdupq_n_f64(0.0);
            for (t, &coefficient) in coefficients.iter().enumerate().take(direct) {
                // SAFETY: staged history keeps `7 + n - t .. 7 + n - t + 2` in bounds.
                let raw = unsafe { vld1_f32(hist.as_ptr().add(7 + n - t)) };
                let widened = vcvt_f64_f32(raw);
                acc = vaddq_f64(acc, vmulq_f64(vdupq_n_f64(coefficient), widened));
            }
            out_predictions[base + n] = vgetq_lane_f64::<0>(acc);
            out_predictions[base + n + 1] = vgetq_lane_f64::<1>(acc);
            n += 2;
        }
        for n in n..chunk_len {
            let mut prediction = 0.0;
            for t in 0..direct {
                prediction += coefficients[t] * f64::from(hist[7 + n - t]);
            }
            out_predictions[base + n] = prediction;
        }
        base += chunk_len;
    }
}

pub(crate) fn fir_only_predictions(
    coefficients: &[f64; 8],
    direct: usize,
    initial_input: &[f32; 8],
    input: &[i32],
    out_predictions: &mut [f64],
) {
    assert!(direct <= coefficients.len());
    assert!(out_predictions.len() >= input.len());
    if direct == 0 {
        out_predictions[..input.len()].fill(0.0);
        return;
    }
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: runtime detection confirmed AVX2 support.
            unsafe {
                fir_only_predictions_avx2(
                    coefficients,
                    direct,
                    initial_input,
                    input,
                    out_predictions,
                );
            }
        } else {
            fir_only_predictions_scalar(
                coefficients,
                direct,
                initial_input,
                input,
                out_predictions,
            );
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        // SAFETY: NEON is mandatory on AArch64 targets.
        unsafe {
            fir_only_predictions_neon(coefficients, direct, initial_input, input, out_predictions);
        }
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        fir_only_predictions_scalar(coefficients, direct, initial_input, input, out_predictions);
    }
}

#[cfg(any(test, not(target_arch = "aarch64")))]
#[allow(
    clippy::suboptimal_flops,
    reason = "Matrix sums preserve the exact scalar multiply/add order"
)]
fn matrix_primitive_sums_scalar(
    work: &[i32],
    channels: usize,
    count: usize,
    coefficients: &[f64; 8],
    extra0: Option<&[i32]>,
    extra1: Option<&[i32]>,
    out_sums: &mut [f64; 160],
) {
    for n in 0..count {
        let mut sum = 0.0;
        for ch in 0..channels {
            sum += f64::from(work[n * channels + ch]) * coefficients[ch];
        }
        if let Some(extra) = extra0 {
            sum += f64::from(extra[n]) * coefficients[channels];
        }
        if let Some(extra) = extra1 {
            sum += f64::from(extra[n]) * coefficients[channels + 1];
        }
        out_sums[n] = sum;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[allow(
    clippy::cast_ptr_alignment,
    clippy::too_many_arguments,
    reason = "Unaligned loads intentionally cast contiguous i32 slices for the intrinsic and the kernel has one field per matrix input"
)]
unsafe fn matrix_primitive_sums_avx2(
    work: &[i32],
    channels: usize,
    count: usize,
    coefficients: &[f64; 8],
    extra0: Option<&[i32]>,
    extra1: Option<&[i32]>,
    out_sums: &mut [f64; 160],
) {
    use std::arch::x86_64::{
        __m128i, _mm_loadu_si128, _mm256_add_pd, _mm256_cvtepi32_pd, _mm256_loadu_pd,
        _mm256_mul_pd, _mm256_set1_pd, _mm256_setzero_pd, _mm256_storeu_pd,
    };

    let mut n = 0;
    while n + 3 < count {
        let mut acc = _mm256_setzero_pd();
        for ch in 0..channels {
            let mut values = [0.0; 4];
            for (lane, slot) in values.iter_mut().enumerate() {
                *slot = f64::from(work[(n + lane) * channels + ch]);
            }
            // SAFETY: `values` contains exactly four `f64` elements.
            let samples = unsafe { _mm256_loadu_pd(values.as_ptr()) };
            let coefficient = _mm256_set1_pd(coefficients[ch]);
            acc = _mm256_add_pd(acc, _mm256_mul_pd(samples, coefficient));
        }
        if let Some(extra) = extra0 {
            // SAFETY: validation guarantees at least `count` extra values and `n + 4 <= count`.
            let raw = unsafe { _mm_loadu_si128(extra.as_ptr().add(n).cast::<__m128i>()) };
            let samples = _mm256_cvtepi32_pd(raw);
            let coefficient = _mm256_set1_pd(coefficients[channels]);
            acc = _mm256_add_pd(acc, _mm256_mul_pd(samples, coefficient));
        }
        if let Some(extra) = extra1 {
            // SAFETY: validation guarantees at least `count` extra values and `n + 4 <= count`.
            let raw = unsafe { _mm_loadu_si128(extra.as_ptr().add(n).cast::<__m128i>()) };
            let samples = _mm256_cvtepi32_pd(raw);
            let coefficient = _mm256_set1_pd(coefficients[channels + 1]);
            acc = _mm256_add_pd(acc, _mm256_mul_pd(samples, coefficient));
        }
        let mut sums = [0.0; 4];
        // SAFETY: `sums` contains exactly four `f64` elements.
        unsafe { _mm256_storeu_pd(sums.as_mut_ptr(), acc) };
        out_sums[n..n + 4].copy_from_slice(&sums);
        n += 4;
    }
    for n in n..count {
        let mut sum = 0.0;
        for ch in 0..channels {
            sum += f64::from(work[n * channels + ch]) * coefficients[ch];
        }
        if let Some(extra) = extra0 {
            sum += f64::from(extra[n]) * coefficients[channels];
        }
        if let Some(extra) = extra1 {
            sum += f64::from(extra[n]) * coefficients[channels + 1];
        }
        out_sums[n] = sum;
    }
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
#[allow(
    clippy::too_many_arguments,
    reason = "The kernel has one field per matrix input and is called from the validated block path"
)]
unsafe fn matrix_primitive_sums_neon(
    work: &[i32],
    channels: usize,
    count: usize,
    coefficients: &[f64; 8],
    extra0: Option<&[i32]>,
    extra1: Option<&[i32]>,
    out_sums: &mut [f64; 160],
) {
    use std::arch::aarch64::{
        vaddq_f64, vcvtq_f64_s64, vdupq_n_f64, vgetq_lane_f64, vld1_s32, vld1q_f64, vmovl_s32,
        vmulq_f64,
    };

    let mut n = 0;
    while n + 1 < count {
        let mut acc = vdupq_n_f64(0.0);
        for ch in 0..channels {
            let mut values = [0.0; 2];
            for (lane, slot) in values.iter_mut().enumerate() {
                *slot = f64::from(work[(n + lane) * channels + ch]);
            }
            // SAFETY: `values` contains exactly two `f64` elements.
            let samples = unsafe { vld1q_f64(values.as_ptr()) };
            let coefficient = vdupq_n_f64(coefficients[ch]);
            acc = vaddq_f64(acc, vmulq_f64(samples, coefficient));
        }
        if let Some(extra) = extra0 {
            // SAFETY: validation guarantees at least `count` extra values and `n + 2 <= count`.
            let raw = unsafe { vld1_s32(extra.as_ptr().add(n)) };
            let samples = vcvtq_f64_s64(vmovl_s32(raw));
            let coefficient = vdupq_n_f64(coefficients[channels]);
            acc = vaddq_f64(acc, vmulq_f64(samples, coefficient));
        }
        if let Some(extra) = extra1 {
            // SAFETY: validation guarantees at least `count` extra values and `n + 2 <= count`.
            let raw = unsafe { vld1_s32(extra.as_ptr().add(n)) };
            let samples = vcvtq_f64_s64(vmovl_s32(raw));
            let coefficient = vdupq_n_f64(coefficients[channels + 1]);
            acc = vaddq_f64(acc, vmulq_f64(samples, coefficient));
        }
        out_sums[n] = vgetq_lane_f64::<0>(acc);
        out_sums[n + 1] = vgetq_lane_f64::<1>(acc);
        n += 2;
    }
    for n in n..count {
        let mut sum = 0.0;
        for ch in 0..channels {
            sum += f64::from(work[n * channels + ch]) * coefficients[ch];
        }
        if let Some(extra) = extra0 {
            sum += f64::from(extra[n]) * coefficients[channels];
        }
        if let Some(extra) = extra1 {
            sum += f64::from(extra[n]) * coefficients[channels + 1];
        }
        out_sums[n] = sum;
    }
}

pub(crate) fn matrix_primitive_sums(
    work: &[i32],
    channels: usize,
    count: usize,
    coefficients: &[f64; 8],
    extra0: Option<&[i32]>,
    extra1: Option<&[i32]>,
    out_sums: &mut [f64; 160],
) {
    assert!((1..=6).contains(&channels));
    assert!(count <= 160);
    assert!(work.len() >= count * channels);
    assert!(extra0.is_none_or(|v| v.len() >= count));
    assert!(extra1.is_none_or(|v| v.len() >= count));
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: runtime detection confirmed AVX2 support.
            unsafe {
                matrix_primitive_sums_avx2(
                    work,
                    channels,
                    count,
                    coefficients,
                    extra0,
                    extra1,
                    out_sums,
                );
            }
        } else {
            matrix_primitive_sums_scalar(
                work,
                channels,
                count,
                coefficients,
                extra0,
                extra1,
                out_sums,
            );
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        // SAFETY: NEON is mandatory on AArch64 targets.
        unsafe {
            matrix_primitive_sums_neon(
                work,
                channels,
                count,
                coefficients,
                extra0,
                extra1,
                out_sums,
            );
        }
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        matrix_primitive_sums_scalar(
            work,
            channels,
            count,
            coefficients,
            extra0,
            extra1,
            out_sums,
        );
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        clippy::many_single_char_names,
        clippy::suboptimal_flops,
        clippy::too_many_lines,
        clippy::unreadable_literal,
        reason = "Bit-exact kernel tests cover dense size/channel/order grids and construct deterministic numeric fixtures"
    )]

    use super::*;

    const EDGE_LENGTHS: [usize; 13] = [1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 40, 80, 160];

    fn next_state(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *state
    }

    fn varied_f64(state: &mut u64) -> f64 {
        let raw = (next_state(state) >> 32) as i32;
        f64::from(raw) / 1024.0
    }

    fn varied_pcm(state: &mut u64) -> i32 {
        match next_state(state) % 16 {
            0 => -8_388_608,
            1 | 3 => 8_388_607,
            2 => -8_388_607,
            _ => {
                let value = (next_state(state) >> 34) % 16_777_216;
                i32::try_from(value).expect("24-bit value fits in i32") - 8_388_608
            }
        }
    }

    fn assert_slice_bits(left: &[f64], right: &[f64], context: &str) {
        assert_eq!(left.len(), right.len(), "{context}");
        for (index, (a, b)) in left.iter().zip(right).enumerate() {
            assert_eq!(a.to_bits(), b.to_bits(), "{context} at {index}");
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn ci_x86_64_has_avx2() {
        if std::env::var_os("CI").is_some() {
            assert!(
                std::arch::is_x86_feature_detected!("avx2"),
                "GitHub Actions x86_64 CI must exercise the AVX2 SIMD paths"
            );
        }
    }

    #[test]
    fn accumulate_correlation_matches_scalar_bits() {
        let mut state = 0x1234_5678_9abc_def0u64;
        let y: [f64; 209] = std::array::from_fn(|index| {
            if index % 23 == 0 {
                -8_388_608.0
            } else if index % 29 == 0 {
                8_388_607.0
            } else if index % 31 == 0 {
                -0.0
            } else {
                varied_f64(&mut state)
            }
        });
        for length in EDGE_LENGTHS {
            for order in 0..=49 {
                let initial: [f64; 50] = std::array::from_fn(|index| {
                    f64::from(u32::try_from(index).expect("index fits u32")) * 0.25 - 3.75
                });
                let mut scalar = initial;
                let mut vector = initial;
                accumulate_correlation_scalar(&y, length, order, &mut scalar);
                accumulate_correlation(&y, length, order, &mut vector);
                assert_eq!(
                    scalar.map(f64::to_bits),
                    vector.map(f64::to_bits),
                    "length={length} order={order}"
                );
            }
        }
    }

    #[test]
    fn iir_impulse_autocorrelation_matches_scalar_bits() {
        let mut state = 0xfeed_face_cafe_beefu64;
        let mut impulse = [0.0; 50];
        impulse[0] = 1.0;
        for value in &mut impulse[1..] {
            *value = varied_f64(&mut state) * 0.001;
        }
        let initial_h: [f64; 50] = std::array::from_fn(|index| {
            if index % 7 == 0 {
                varied_f64(&mut state) * 0.01
            } else {
                0.0
            }
        });
        for tail in 0..=49 {
            for initial in [[0.0; 50], initial_h] {
                let mut scalar = initial;
                let mut vector = initial;
                iir_impulse_autocorrelation_scalar(&impulse, tail, &mut scalar);
                iir_impulse_autocorrelation(&impulse, tail, &mut vector);
                assert_eq!(
                    scalar.map(f64::to_bits),
                    vector.map(f64::to_bits),
                    "tail={tail}"
                );
            }
        }
    }

    #[test]
    fn iir_weighted_correlation_matches_scalar_bits() {
        let mut state = 0x0f1e_2d3c_4b5a_6978u64;
        let correlation: Vec<f64> = (0..50)
            .map(|index| {
                if index % 11 == 0 {
                    varied_f64(&mut state) * 1e6
                } else {
                    varied_f64(&mut state)
                }
            })
            .collect();
        let h: [f64; 50] = std::array::from_fn(|_| varied_f64(&mut state) * 0.1);
        for aorder in 0..=8 {
            for tail in 0..=(49 - aorder) {
                let initial: [f64; 9] = std::array::from_fn(|index| {
                    f64::from(u32::try_from(index).expect("index fits u32")) * 0.5 - 2.0
                });
                let mut scalar = initial;
                let mut vector = initial;
                iir_weighted_correlation_scalar(&correlation, &h, aorder, tail, &mut scalar);
                iir_weighted_correlation(&correlation, &h, aorder, tail, &mut vector);
                assert_eq!(
                    scalar.map(f64::to_bits),
                    vector.map(f64::to_bits),
                    "aorder={aorder} tail={tail}"
                );
            }
        }
    }

    #[test]
    fn accumulate_covariance_matches_scalar_bits() {
        let mut state = 0x55aa_55aa_1234_4321u64;
        for count in EDGE_LENGTHS {
            for channels in 1..=6 {
                let mut difference = [0.0; 960];
                for (index, slot) in difference.iter_mut().take(count * 6).enumerate() {
                    if index % 19 == 0 {
                        *slot = -8_388_608.0;
                    } else if index % 23 == 0 {
                        *slot = 8_388_607.0;
                    } else if index % 29 == 0 {
                        *slot = -0.0;
                    } else {
                        *slot = varied_f64(&mut state) * 1024.0;
                    }
                }
                let initial: [f64; 36] = std::array::from_fn(|index| {
                    f64::from(u32::try_from(index).expect("index fits u32")) * 1.5 - 7.0
                });
                let mut scalar = initial;
                let mut vector = initial;
                let scalar_result =
                    accumulate_covariance_scalar(&difference, count, channels, &mut scalar);
                let vector_result =
                    accumulate_covariance(&difference, count, channels, &mut vector);
                assert_eq!(scalar_result, vector_result, "count={count} ch={channels}");
                assert_eq!(
                    scalar.map(f64::to_bits),
                    vector.map(f64::to_bits),
                    "count={count} ch={channels}"
                );
            }
        }
        let mut difference = [0.0; 960];
        for (index, slot) in difference.iter_mut().take(24).enumerate() {
            *slot = f64::from(i32::try_from(index).expect("index fits i32")) * 0.5;
        }
        let mut scalar = [0.0; 36];
        scalar[2 * 6 + 3] = f64::INFINITY;
        let mut vector = scalar;
        assert_eq!(
            accumulate_covariance_scalar(&difference, 4, 4, &mut scalar),
            accumulate_covariance(&difference, 4, 4, &mut vector)
        );
        assert_eq!(scalar.map(f64::to_bits), vector.map(f64::to_bits));
    }

    #[test]
    fn fir_only_predictions_matches_scalar_bits() {
        let mut state = 0x2468_ace0_1357_9bdfu64;
        let coefficients_sets = [
            [0.5, -0.25, 0.125, 0.75, -1.5, 2.0, -0.0625, 0.03125],
            [1e200, -1e200, 1e-200, -0.0, 0.0, 3.5, -7.25, 0.125],
        ];
        let initial_input: [f32; 8] = std::array::from_fn(|index| {
            let raw = if index % 3 == 0 {
                8_388_607
            } else {
                -8_388_608
            };
            raw as f32 * 0.001
        });
        let mut lengths = EDGE_LENGTHS.to_vec();
        lengths.extend([161, 320]);
        for coefficients in coefficients_sets {
            for direct in 0..=8 {
                for &length in &lengths {
                    let input: Vec<i32> = (0..length).map(|_| varied_pcm(&mut state)).collect();
                    let mut scalar = vec![0.0; length];
                    let mut vector = vec![0.0; length];
                    fir_only_predictions_scalar(
                        &coefficients,
                        direct,
                        &initial_input,
                        &input,
                        &mut scalar,
                    );
                    fir_only_predictions(
                        &coefficients,
                        direct,
                        &initial_input,
                        &input,
                        &mut vector,
                    );
                    assert_slice_bits(
                        &scalar,
                        &vector,
                        &format!("direct={direct} length={length}"),
                    );
                }
            }
        }
    }

    #[test]
    fn matrix_primitive_sums_matches_scalar_bits() {
        let mut state = 0x1122_3344_5566_7788u64;
        let coefficients = [0.5, -0.25, 0.125, 0.75, -1.5, 2.0, -3.25, 1.0625];
        for count in EDGE_LENGTHS {
            for channels in 1..=6 {
                let work: Vec<i32> = (0..count * channels)
                    .map(|_| varied_pcm(&mut state))
                    .collect();
                let extra0: Vec<i32> = (0..count).map(|_| varied_pcm(&mut state)).collect();
                let extra1: Vec<i32> = (0..count).map(|_| varied_pcm(&mut state)).collect();
                let combinations = [
                    (None, None),
                    (Some(extra0.as_slice()), None),
                    (None, Some(extra1.as_slice())),
                    (Some(extra0.as_slice()), Some(extra1.as_slice())),
                ];
                for (extra0_option, extra1_option) in combinations {
                    let initial: [f64; 160] = std::array::from_fn(|index| {
                        f64::from(u32::try_from(index).expect("index fits u32")) * 0.5
                    });
                    let mut scalar = initial;
                    let mut vector = initial;
                    matrix_primitive_sums_scalar(
                        &work,
                        channels,
                        count,
                        &coefficients,
                        extra0_option,
                        extra1_option,
                        &mut scalar,
                    );
                    matrix_primitive_sums(
                        &work,
                        channels,
                        count,
                        &coefficients,
                        extra0_option,
                        extra1_option,
                        &mut vector,
                    );
                    assert_eq!(
                        scalar.map(f64::to_bits),
                        vector.map(f64::to_bits),
                        "count={count} ch={channels} extras={}/{}",
                        extra0_option.is_some(),
                        extra1_option.is_some()
                    );
                }
            }
        }
    }
}
