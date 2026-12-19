#[derive(Clone, Debug, Default, PartialEq)]
#[repr(C)]
pub(crate) struct MlpWireFilter {
    pub changed: u32,
    pub precision: u32,
    pub order: u32,
    pub coefficient: [f64; 8],
}

pub(crate) fn mlp_search_iir_random(
    state: &mut u32,
    requested: u32,
    maximum: u32,
    attempts: u32,
    result: &mut MlpWireFilter,
) -> i32 {
    if requested > 4 || maximum == 0 || maximum > 4 || attempts == 0 {
        return -1;
    }
    let mut rng = *state;
    for _ in 0..attempts {
        let mut f = MlpWireFilter::default();
        let mut a = [0.0; 8];
        let mut k = [0.0; 8];
        let mut order = requested;
        if order == 0 {
            let choice = f64::from(mlp_search_rand(&mut rng)) * (1.0 / 327.68);
            order = if choice < 5.0 {
                1
            } else if choice < 20.0 {
                2
            } else if choice < 50.0 {
                3
            } else {
                4
            };
            order = order.min(maximum);
        }
        f.changed = 1;
        f.order = order;
        f.precision = order + 4;
        let scale = f64::from(1u32 << f.precision);
        for (i, value) in k.iter_mut().enumerate().take(order as usize) {
            let u = f64::from(mlp_search_rand(&mut rng)) * f64::from_bits(0x3f00_0020_0040_0080);
            *value = if i < order as usize - 1 {
                (u - 0.5) * 1.9
            } else {
                (u + 0.05) * 0.9
            };
            if i == order as usize - 1 && *value < 0.5 {
                *value -= 1.0;
            }
        }
        for m in 0..8 {
            let old = a;
            for i in 0..m {
                a[i] = old[i] + k[m] * old[m - 1 - i];
            }
            a[m] = k[m];
        }
        for (coefficient, value) in f.coefficient[..order as usize].iter_mut().zip(a) {
            *coefficient = (value * scale + 0.5).floor() / scale;
        }
        let coefficients = f.coefficient[..4].try_into().unwrap();
        if mlp_search_iir_stable(&coefficients, order as usize) == 1 {
            *state = rng;
            *result = f;
            return 0;
        }
    }
    -1
}

#[derive(Clone, Debug, Default, PartialEq)]
#[repr(C)]
pub(crate) struct MlpSearchEntry {
    pub filter: MlpWireFilter,
    pub timestamp: u32,
    pub fixed: u32,
    pub no_perturb: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct MlpSearchPool {
    pub entry: [MlpSearchEntry; 18],
    pub count: u32,
    pub clock: u32,
    pub rng: u32,
    cache: Box<[ImpulseCache; 18]>,
}

impl Default for MlpSearchPool {
    fn default() -> Self {
        Self {
            entry: std::array::from_fn(|_| MlpSearchEntry::default()),
            count: 0,
            clock: 0,
            rng: 0,
            cache: Box::new(std::array::from_fn(|_| ImpulseCache::default())),
        }
    }
}

impl PartialEq for MlpSearchPool {
    fn eq(&self, other: &Self) -> bool {
        self.entry == other.entry
            && self.count == other.count
            && self.clock == other.clock
            && self.rng == other.rng
    }
}

#[derive(Clone, Debug)]
struct ImpulseCache {
    valid: bool,
    order: u8,
    tail: u8,
    coeff_bits: [u64; 4],
    h: [f64; 50],
}

impl Default for ImpulseCache {
    fn default() -> Self {
        Self {
            valid: false,
            order: 0,
            tail: 0,
            coeff_bits: [0; 4],
            h: [0.0; 50],
        }
    }
}

pub(crate) fn mlp_search_pool_init(pool: &mut MlpSearchPool, seed: u32) -> i32 {
    let precision = [3, 4, 5, 8, 8, 5];
    let coefficient = [
        [-0.875, 0.0],
        [-0.9375, 0.0],
        [-0.96875, 0.0],
        [-1.921_875, 0.925_781_25],
        [-1.78125, 0.8125],
        [-1.34375, 0.5625],
    ];
    let mut work = MlpSearchPool {
        count: 18,
        rng: seed,
        ..Default::default()
    };
    for (i, e) in work.entry[..work.count as usize].iter_mut().enumerate() {
        if i < 6 {
            e.filter.changed = 1;
            e.filter.order = if i < 3 { 1 } else { 2 };
            e.filter.precision = precision[i];
            e.filter.coefficient[..2].copy_from_slice(&coefficient[i]);
            e.fixed = 1;
            e.no_perturb = 1;
        } else {
            let relative = i - 6;
            let order = if relative > 6 {
                4
            } else if relative > 2 {
                3
            } else {
                u32::from(relative > 0) + 1
            };
            if mlp_search_iir_random(&mut work.rng, order, 4, 10000, &mut e.filter) != 0 {
                return -1;
            }
        }
    }
    *pool = work;
    0
}

pub(crate) fn mlp_search_pool_replacement(pool: &MlpSearchPool, order: u32) -> usize {
    let mut retained = 0;
    let mut replacement = 0;
    let mut saved_age = 0;
    if pool.count == 0 || pool.count > 18 {
        return 0;
    }
    for i in 0..pool.count as usize {
        let age = pool.clock.wrapping_sub(pool.entry[retained].timestamp);
        if pool.entry[i].fixed == 0 && pool.entry[i].filter.order == order && age >= saved_age {
            retained = i;
            replacement = i;
            saved_age = age;
        }
    }
    replacement
}

#[derive(Clone, Copy)]
pub(crate) struct SearchOptions {
    pub lag: usize,
    pub maximum_b: u32,
    pub maximum_a: usize,
    pub perturbations: u32,
}

fn cache_matches(cache: &ImpulseCache, order: usize, tail: usize, coefficient: &[f64]) -> bool {
    cache.valid
        && usize::from(cache.order) == order
        && usize::from(cache.tail) == tail
        && cache
            .coeff_bits
            .iter()
            .zip(&coefficient[..order])
            .all(|(&bits, &value)| bits == value.to_bits())
}

fn store_cache(
    cache: &mut ImpulseCache,
    order: usize,
    tail: usize,
    coefficient: &[f64],
    h: &[f64; 50],
) {
    cache.valid = true;
    cache.order = u8::try_from(order).expect("IIR order fits in u8");
    cache.tail = u8::try_from(tail).expect("correlation tail fits in u8");
    cache.coeff_bits = [0; 4];
    for (slot, value) in cache.coeff_bits.iter_mut().zip(&coefficient[..order]) {
        *slot = value.to_bits();
    }
    cache.h = *h;
}

#[allow(
    clippy::cast_possible_wrap,
    clippy::too_many_lines,
    reason = "Pool indices use the validated C state widths; keeping candidate evaluation together preserves strict-less-than tie ordering"
)]
pub(crate) fn mlp_search_pool_select(
    pool: &mut MlpSearchPool,
    correlation: &[f64],
    options: SearchOptions,
    b: &mut MlpWireFilter,
    reflection: &mut [f64; 8],
    relative_error: &mut f64,
) -> i32 {
    let SearchOptions {
        lag,
        maximum_b,
        maximum_a,
        perturbations,
    } = options;
    let mut best_k = [0.0; 8];
    let mut trial_k = [0.0; 8];
    let mut best = 0.0;
    let mut weight = 1.0;
    let mut value = 0.0;
    let mut selected = 0;
    let mut found = false;
    if pool.count == 0
        || pool.count > 18
        || maximum_b == 0
        || maximum_b > 4
        || maximum_a > 8
        || lag > 49
        || correlation.len() <= lag
        || correlation[0] <= 0.0
        || perturbations > 100_000
        || lag < maximum_a.min(8)
        || correlation[..=lag].iter().any(|v| !v.is_finite())
    {
        return -1;
    }
    for entry in &pool.entry[..pool.count as usize] {
        if entry.filter.order > 4 || entry.filter.precision > 15 {
            return -1;
        }
    }
    let mut rng = pool.rng;
    for i in 0..pool.count as usize {
        let order = pool.entry[i].filter.order as usize;
        if pool.entry[i].filter.order > maximum_b {
            continue;
        }
        let aorder = maximum_a.min(8 - order);
        let tail = lag - aorder;
        if !cache_matches(
            &pool.cache[i],
            order,
            tail,
            &pool.entry[i].filter.coefficient,
        ) {
            let mut h = [0.0; 50];
            if !compute_impulse_autocorrelation(
                &pool.entry[i].filter.coefficient,
                order,
                tail,
                &mut h,
            ) {
                return -1;
            }
            store_cache(
                &mut pool.cache[i],
                order,
                tail,
                &pool.entry[i].filter.coefficient,
                &h,
            );
        }
        if evaluate_with_h(
            correlation,
            lag,
            aorder,
            tail,
            &pool.cache[i].h,
            &mut trial_k,
            &mut value,
        ) != 0
        {
            return -1;
        }
        let w = if order != 0 {
            1.02 + 0.005 * f64::from(pool.entry[i].filter.order)
        } else {
            1.0
        };
        if !found || w * value < weight * best {
            found = true;
            selected = i;
            best = value;
            weight = w;
            best_k = trial_k;
        }
    }
    if !found {
        return -1;
    }
    let mut selected_filter = pool.entry[selected].filter.clone();
    let mut selected_h: Option<([f64; 50], usize, usize)> = None;
    let mut replaced = false;
    let mut perturbed = false;
    let mut fresh = MlpWireFilter::default();
    if mlp_search_iir_random(&mut rng, 0, maximum_b, 10000, &mut fresh) != 0 {
        return -1;
    }
    let fresh_order = fresh.order as usize;
    let fresh_fir_order = maximum_a.min(8 - fresh_order);
    let fresh_tail = lag - fresh_fir_order;
    let mut fresh_h = [0.0; 50];
    if !compute_impulse_autocorrelation(&fresh.coefficient, fresh_order, fresh_tail, &mut fresh_h)
        || evaluate_with_h(
            correlation,
            lag,
            fresh_fir_order,
            fresh_tail,
            &fresh_h,
            &mut trial_k,
            &mut value,
        ) != 0
    {
        return -1;
    }
    let fresh_weight = 1.02 + 0.005 * f64::from(fresh.order);
    if fresh_weight * value < weight * best {
        selected = mlp_search_pool_replacement(pool, fresh.order);
        weight = fresh_weight;
        selected_filter = fresh;
        selected_h = Some((fresh_h, fresh_order, fresh_tail));
        replaced = true;
        best = value;
        best_k = trial_k;
    }
    if pool.entry[selected].no_perturb == 0 {
        let delta_scale = 2.0f64.powi(-(selected_filter.precision as i32));
        let order = selected_filter.order as usize;
        let aorder = maximum_a.min(8 - order);
        let tail = lag - aorder;
        for _ in 0..perturbations {
            let mut coefficients = [0.0; 4];
            let mut changed = false;
            for (j, c) in coefficients.iter_mut().enumerate().take(order) {
                let delta = (mlp_search_rand(&mut rng) / 10922) as i32 - 1;
                *c = selected_filter.coefficient[j] + f64::from(delta) * delta_scale;
                changed |= delta != 0;
            }
            if !changed || mlp_search_iir_stable(&coefficients, order) != 1 {
                continue;
            }
            let mut trial_h = [0.0; 50];
            if !compute_impulse_autocorrelation(&coefficients, order, tail, &mut trial_h) {
                return -1;
            }
            if evaluate_with_h(
                correlation,
                lag,
                aorder,
                tail,
                &trial_h,
                &mut trial_k,
                &mut value,
            ) != 0
            {
                return -1;
            }
            if value < best {
                selected_filter.coefficient[..order].copy_from_slice(&coefficients[..order]);
                best = value;
                best_k = trial_k;
                selected_h = Some((trial_h, order, tail));
                perturbed = true;
            }
        }
    }
    let baseline_aorder = maximum_a.min(8);
    let baseline_tail = lag - baseline_aorder;
    let mut baseline_h = [0.0; 50];
    baseline_h[0] = 1.0;
    if evaluate_with_h(
        correlation,
        lag,
        baseline_aorder,
        baseline_tail,
        &baseline_h,
        &mut trial_k,
        &mut value,
    ) != 0
    {
        return -1;
    }
    let mut chosen = selected_filter.clone();
    if value < weight * best {
        chosen = MlpWireFilter::default();
        best = value;
        best_k = trial_k;
    }
    value = best / correlation[0];
    if !value.is_finite() {
        return -1;
    }
    let old_clock = pool.clock;
    pool.rng = rng;
    pool.clock = old_clock.wrapping_add(1);
    if let Some((h, order, tail)) = selected_h {
        store_cache(
            &mut pool.cache[selected],
            order,
            tail,
            &selected_filter.coefficient,
            &h,
        );
    }
    if replaced || perturbed {
        pool.entry[selected].filter = selected_filter;
        if replaced {
            pool.entry[selected].timestamp = old_clock;
        }
    }
    *b = chosen;
    *reflection = best_k;
    *relative_error = value;
    0
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    reason = "Levinson names mirror the reference recursion, nonnegative quantized gains use the original truncating conversion, and ordered candidates remain contiguous"
)]
pub(crate) fn mlp_search_joint(
    pool: &mut MlpSearchPool,
    correlation: &[f64],
    options: SearchOptions,
    probability: f64,
    a_result: &mut MlpWireFilter,
    b_result: &mut MlpWireFilter,
) -> i32 {
    let lag = options.lag;
    if lag > 49
        || correlation.len() <= lag
        || !probability.is_finite()
        || !(0.0..=1.0).contains(&probability)
    {
        return -1;
    }
    let mut work = pool.clone();
    let mut a = MlpWireFilter::default();
    let mut b = MlpWireFilter::default();
    let mut r = [0.0; 50];
    let mut k = [0.0; 8];
    let mut direct = [0.0; 8];
    let mut relative = 0.0;
    let mut factor = 0.25;
    let mut feedback = 0.0;
    let mut magnitude = 65536u32;
    let mut order = 1usize;
    let mut q = 3u32;
    let mut threshold = 15i32;
    r[..=lag].copy_from_slice(&correlation[..=lag]);
    r[0] += 10.0;
    if mlp_search_pool_select(&mut work, &r, options, &mut b, &mut k, &mut relative) != 0 {
        return -1;
    }
    let limit = 8 - b.order as usize;
    let mut ratio = 1.0 - k[0] * k[0];
    while order < limit && ratio > 2.0f64.powi(-2 * threshold) {
        order += 1;
        threshold -= 1;
        ratio *= 1.0 - k[order - 1] * k[order - 1];
    }
    while order != 0 && k[order - 1] * k[order - 1] < 0.03 {
        order -= 1;
    }
    k[order..].fill(0.0);
    let rho = k[0];
    for m in 0..8 {
        let old = direct;
        for i in 0..m {
            direct[i] = old[i] + k[m] * old[m - 1 - i];
        }
        direct[m] = k[m];
    }
    for coefficient in direct[..order]
        .iter()
        .chain(&b.coefficient[..b.order as usize])
    {
        let v = (65536.0 * coefficient.abs()).trunc();
        if !v.is_finite() || v > f64::from(i32::MAX) {
            return -1;
        }
        if v > f64::from(magnitude) {
            magnitude = v as u32;
        }
    }
    if magnitude & 0xffff_e000 < 0x07ff_c000 {
        while factor > ratio {
            q += 1;
            factor *= 0.25;
            if q > 15 {
                return -1;
            }
            if magnitude >> (16 - q) >= 0x3ffe {
                break;
            }
        }
    }
    let scale = f64::from(1u32 << q);
    for (coefficient, direct) in a.coefficient.iter_mut().zip(direct).rev() {
        let v = feedback * rho + scale * direct;
        let z = (v + 0.5).floor();
        feedback = z - v;
        *coefficient = -z / scale;
    }
    while order != 0 && a.coefficient[order - 1] == 0.0 {
        order -= 1;
    }
    a.order = order as u32;
    a.precision = q;
    a.changed = u32::from(order > 0);
    if order + (b.order as usize) < 7
        && b.order > 0
        && b.order < 4
        && probability > 0.0
        && f64::from(mlp_search_rand(&mut work.rng)) < probability * 32767.0
        && magnitude >> (16 - q) < 5000
    {
        for i in (1..=a.order as usize).rev() {
            a.coefficient[i] += 2.0 * a.coefficient[i - 1];
        }
        a.coefficient[0] -= 2.0;
        a.order += 1;
        for i in (1..=b.order as usize).rev() {
            b.coefficient[i] += 0.5 * b.coefficient[i - 1];
        }
        b.coefficient[0] += 0.5;
        b.order += 1;
        b.precision += 1;
    }
    *pool = work;
    *a_result = a;
    *b_result = b;
    0
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    reason = "FIR recursion names mirror the reference filter and nonnegative quantized gains retain the original truncating conversion"
)]
pub(crate) fn mlp_search_fir(
    correlation: &[f64; 9],
    mut order: usize,
    result: &mut MlpWireFilter,
) -> i32 {
    if !valid_correlation(correlation, order) {
        return -1;
    }
    let mut r = *correlation;
    let original = r[0];
    r[0] += 10.0;
    let mut k = [0.0; 8];
    let mut a = [0.0; 8];
    let mut factor = 0.25;
    let mut feedback = 0.0;
    let mut maximum = 65536u32;
    let mut q = 3u32;
    let mut f = MlpWireFilter::default();
    if reflect(&mut r, order, &mut k) != 0 {
        return -1;
    }
    let rho = k[0];
    while order != 0 && k[order - 1] * k[order - 1] < 0.03 {
        order -= 1;
    }
    k[order..].fill(0.0);
    for m in 0..8 {
        let old = a;
        for i in 0..m {
            a[i] = old[i] + k[m] * old[m - 1 - i];
        }
        a[m] = k[m];
    }
    for coefficient in &a[..order] {
        let magnitude = (65536.0 * coefficient.abs()).trunc();
        if !magnitude.is_finite() || magnitude > f64::from(i32::MAX) {
            return -1;
        }
        if magnitude > f64::from(maximum) {
            maximum = magnitude as u32;
        }
    }
    if maximum & 0xffff_e000 < 0x07ff_c000 {
        while factor * original > r[0] {
            q += 1;
            factor *= 0.25;
            if q > 15 {
                return -1;
            }
            if maximum >> (16 - q) >= 0x3ffe {
                break;
            }
        }
    }
    let scale = f64::from(1u32 << q);
    for (coefficient, direct) in f.coefficient.iter_mut().zip(a).rev() {
        let v = feedback * rho + scale * direct;
        let z = (v + 0.5).floor();
        feedback = z - v;
        *coefficient = -z / scale;
    }
    while order != 0 && f.coefficient[order - 1] == 0.0 {
        order -= 1;
    }
    f.order = order as u32;
    f.precision = q;
    f.changed = u32::from(order > 0);
    *result = f;
    0
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    reason = "Feedback-state names, f32 PCM staging, power-of-two quantization, and signed wire casts preserve the reference recurrence and candidate order"
)]
pub(crate) fn mlp_search_feedback_state(
    pcm: &[i32; 40],
    a: &MlpWireFilter,
    b: &MlpWireFilter,
    attempts: u32,
    state: &mut [i32; 4],
    quantization: &mut u32,
) -> i32 {
    let mut e = [0.0f32; 40];
    let mut h = [0.0f32; 40];
    let mut scratch = [0.0; 5];
    let mut lambda = 1.0;
    let mut s = [0i32; 4];
    let mut output = [0i32; 4];
    if a.order > 8
        || b.order == 0
        || b.order > 4
        || attempts == 0
        || pcm.iter().any(|v| !(-8_388_608..=8_388_607).contains(v))
        || a.coefficient[..a.order as usize]
            .iter()
            .any(|v| !v.is_finite())
        || b.coefficient[..b.order as usize]
            .iter()
            .any(|v| !v.is_finite())
    {
        return -1;
    }
    let p = b.order as usize;
    h[7] = 1.0;
    for n in 8..40 {
        let mut v = f64::from(pcm[n] as f32);
        let mut impulse = 0.0;
        for j in 0..a.order as usize {
            v -= a.coefficient[j] * f64::from(pcm[n - 1 - j] as f32);
        }
        for j in 0..p {
            v -= b.coefficient[j] * f64::from(e[n - 1 - j]);
            impulse -= b.coefficient[j] * f64::from(h[n - 1 - j]);
        }
        e[n] = v as f32;
        h[n] = impulse as f32;
        if !e[n].is_finite() || !h[n].is_finite() {
            return -1;
        }
    }
    let mut base_matrix = [[0.0; 37]; 5];
    for (k, row) in base_matrix.iter_mut().enumerate().take(p) {
        row[0] = b.coefficient[p - 1 - k];
    }
    base_matrix[p][0] = f64::from(e[8]);
    for t in 1..32 {
        base_matrix[0][t] = f64::from(h[7 + t]) * b.coefficient[p - 1];
        for k in 1..p {
            base_matrix[k][t] =
                f64::from(h[7 + t]) * b.coefficient[p - 1 - k] + base_matrix[k - 1][t - 1];
        }
        base_matrix[p][t] = f64::from(e[8 + t]);
    }
    for _ in 0..attempts {
        let mut matrix = base_matrix;
        let mut maximum = 0.0;
        let mut invalid = false;
        for k in 0..=p {
            matrix[k][32 + k] = lambda;
        }
        for k in 0..=p {
            for j in k..=p {
                scratch[j] = 0.0;
                for (left, right) in matrix[j].iter().zip(matrix[k].iter()).take(32 + p) {
                    scratch[j] += left * right;
                }
            }
            if (!scratch[k].is_finite() || scratch[k] <= 0.0) && (k != p || scratch[k] != 0.0) {
                return -1;
            }
            for j in k + 1..=p {
                let ratio = scratch[j] / scratch[k];
                scratch[j] = ratio;
                let (source_rows, target_rows) = matrix.split_at_mut(j);
                for (left, right) in target_rows[0]
                    .iter_mut()
                    .zip(source_rows[k].iter())
                    .take(32 + p)
                {
                    *left -= ratio * right;
                }
            }
            matrix[k][k..=p].copy_from_slice(&scratch[k..=p]);
        }
        for (k, row) in matrix.iter().enumerate().take(p) {
            if row[k] > maximum {
                maximum = row[k];
            }
        }
        let bits = (matrix[p][p] / (512.0 * maximum)).ln_1p() / 4.0f64.ln();
        if !bits.is_finite() || bits < 0.0 {
            return -1;
        }
        let q = if bits >= 15.0 { 15 } else { bits as u32 };
        let scale = f64::from(1u32 << q);
        let inv_scale = 1.0 / scale;
        for k in (1..=p).rev() {
            let mut v = matrix[k - 1][p];
            for (j, &value) in s.iter().enumerate().take(p).skip(k) {
                v -= f64::from(value) * matrix[k - 1][j];
            }
            let z = (v * inv_scale + 0.5).floor() * scale;
            if !z.is_finite() {
                return -1;
            }
            if !(-8_388_607.0..=8_388_607.0).contains(&z) {
                invalid = true;
                break;
            }
            s[k - 1] = z as i32;
        }
        if !invalid {
            for k in 0..p {
                output[k] = s[p - 1 - k];
            }
            *state = output;
            *quantization = q;
            return 0;
        }
        lambda *= 2.0;
        if !lambda.is_finite() {
            return -1;
        }
    }
    -1
}

#[derive(Clone, Debug, Default, PartialEq)]
#[repr(C)]
pub(crate) struct MlpWireState {
    pub changed: u32,
    pub count: u32,
    pub value: [i32; 8],
}

#[derive(Clone, Debug, Default, PartialEq)]
#[repr(C)]
pub(crate) struct MlpSearchPlan {
    pub a: MlpWireFilter,
    pub b: MlpWireFilter,
    pub state: MlpWireState,
}

pub(crate) fn mlp_search_interval(
    mut pool: Option<&mut MlpSearchPool>,
    pcm: &[i32],
    lengths: &[usize],
    options: SearchOptions,
    mode_flags: u32,
    plan: &mut MlpSearchPlan,
) -> i32 {
    let SearchOptions {
        maximum_a,
        maximum_b,
        lag,
        ..
    } = options;
    let mut work = MlpSearchPlan::default();
    let mut correlation = [0.0; 50];
    let mut total = 0usize;
    let joint = maximum_b != 0 && mode_flags & 2 == 0;
    if lengths.is_empty()
        || lengths.len() > 128
        || maximum_a > 8
        || maximum_b > 4
        || lag > 49
        || (joint && (pool.is_none() || lag < 8))
    {
        return -1;
    }
    for &length in lengths {
        if !(8..=160).contains(&length) || length & 1 != 0 {
            return -1;
        }
        total += length;
    }
    let mut candidates = pool.as_deref().cloned().unwrap_or_default();
    if joint {
        if total < 40 || pcm.len() < 40 {
            return -1;
        }
        if mlp_search_correlation_extended(pcm, lengths, lag, &mut correlation) != 0
            || mlp_search_joint(
                &mut candidates,
                &correlation,
                options,
                0.001,
                &mut work.a,
                &mut work.b,
            ) != 0
        {
            return -1;
        }
        if work.b.order != 0 {
            let mut state = [0; 4];
            let mut quantization = 0;
            if mlp_search_feedback_state(
                pcm[..40].try_into().unwrap(),
                &work.a,
                &work.b,
                64,
                &mut state,
                &mut quantization,
            ) != 0
            {
                return -1;
            }
            work.state.value[..4].copy_from_slice(&state);
            work.state.count = work.b.order;
            work.state.changed = 1;
        }
    } else {
        let order = (if mode_flags & 2 != 0 { 4 } else { 8 }).min(maximum_a);
        if mlp_search_correlation_extended(pcm, lengths, order, &mut correlation) != 0
            || mlp_search_fir(correlation[..9].try_into().unwrap(), order, &mut work.a) != 0
        {
            return -1;
        }
    }
    work.a.changed = 1;
    work.b.changed = 1;
    if joint {
        **pool.as_mut().unwrap() = candidates;
    }
    *plan = work;
    0
}

pub(crate) fn mlp_search_rand(state: &mut u32) -> u32 {
    *state = state.wrapping_mul(214_013).wrapping_add(2_531_011);
    (*state >> 16) & 32767
}

pub(crate) fn mlp_search_iir_stable(coefficient: &[f64; 4], order: usize) -> i32 {
    let mut a = [0.0; 4];
    if order == 0 || order > 4 {
        return -1;
    }
    for i in 0..order {
        if !coefficient[i].is_finite() {
            return -1;
        }
        a[i] = coefficient[i];
    }
    if a[order - 1].abs() < 0.5 {
        return 0;
    }
    for m in (1..=order).rev() {
        let remaining = m - 1;
        let k = a[remaining];
        if !k.is_finite() || k.abs() > 0.98 {
            return 0;
        }
        let inverse = 1.0 / (1.0 - k * k);
        for i in 0..remaining / 2 {
            let left = a[i];
            let right = a[remaining - 1 - i];
            a[i] = (left - right * k) * inverse;
            a[remaining - 1 - i] = (right - left * k) * inverse;
        }
        if remaining & 1 != 0 {
            a[remaining / 2] /= 1.0 + k;
        }
    }
    1
}

fn correlation_window() -> &'static [f64; 160] {
    static WINDOW: std::sync::OnceLock<[f64; 160]> = std::sync::OnceLock::new();
    WINDOW.get_or_init(|| {
        let mut window = [0.0; 160];
        for (n, w) in window.iter_mut().enumerate() {
            let index = u32::try_from(n).expect("window index fits in u32") + 1;
            let t = f64::from(index) * f64::from_bits(0x3f79_70e4_f80c_b872);
            *w = (3.0 - (t + t)) * t * t;
        }
        window
    })
}

#[allow(
    clippy::cast_precision_loss,
    reason = "Correlation deliberately stages signed PCM and integer energy through f32 before reference-compatible normalization"
)]
pub(crate) fn mlp_search_correlation_extended(
    pcm: &[i32],
    lengths: &[usize],
    order: usize,
    result: &mut [f64; 50],
) -> i32 {
    let mut r = [0.0; 50];
    let mut history = [0.0; 49];
    let mut y = [0.0; 209];
    let mut offset = 0usize;
    if lengths.is_empty() || order > 49 {
        return -1;
    }
    for &length in lengths {
        if !(8..=160).contains(&length) || length & 1 != 0 {
            return -1;
        }
        let Some(end) = offset.checked_add(length) else {
            return -1;
        };
        if end > pcm.len()
            || pcm[offset..end]
                .iter()
                .any(|v| !(-8_388_608..=8_388_607).contains(v))
        {
            return -1;
        }
        offset = end;
    }
    let window = correlation_window();
    let last_block = lengths.len() - 1;
    offset = 0;
    for (b, &length) in lengths.iter().enumerate() {
        let step = 160 / length;
        y[..49].copy_from_slice(&history);
        let destination = &mut y[49..49 + length];
        let source = &pcm[offset..offset + length];
        if b == 0 {
            for (n, (sample, &pcm)) in destination.iter_mut().zip(source).enumerate() {
                *sample = f64::from(pcm as f32) * window[n * step];
            }
        } else if b == last_block {
            for (n, (sample, &pcm)) in destination.iter_mut().zip(source).enumerate() {
                *sample = f64::from(pcm as f32) * window[159 - n * step];
            }
        } else {
            for (sample, &pcm) in destination.iter_mut().zip(source) {
                *sample = f64::from(pcm as f32);
            }
        }
        crate::analysis::simd::accumulate_correlation(&y, length, order, &mut r);
        history.copy_from_slice(&y[length..length + 49]);
        offset += length;
    }
    *result = r;
    0
}

#[allow(
    clippy::many_single_char_names,
    reason = "Lattice-filter names mirror the symmetric reflection recurrence and make its index symmetry auditable"
)]
fn reflect(r: &mut [f64; 9], order: usize, out: &mut [f64; 8]) -> i32 {
    let mut s = [0.0; 17];
    for j in 0..9 {
        s[8 + j] = r[j];
        s[8 - j] = r[j];
    }
    for m in 1..=order {
        if r[0] <= 0.0 || !r[0].is_finite() {
            return -1;
        }
        let mut k = -s[8 + m] / r[0];
        if !k.is_finite() {
            return -1;
        }
        k = k.clamp(-1.0, 1.0);
        out[m - 1] = k;
        let kk = k * k;
        for j in (1..=order - m).rev() {
            let a = s[8 + m + j];
            let b = s[8 + m - j];
            let c = r[j];
            let twice = c * k + c * k;
            s[8 + m + j] = b * kk + a + twice;
            s[8 + m - j] = a * kk + b + twice;
            r[j] = (1.0 + kk) * c + (a + b) * k;
        }
        let v = s[8 + m];
        let e = r[0];
        s[8 + m] = kk * v + k * e + k * e + v;
        r[0] = k * v + k * v + (1.0 + kk) * e;
        if !r[0].is_finite() || r[0] < 0.0 {
            return -1;
        }
    }
    0
}

fn valid_correlation(r: &[f64; 9], order: usize) -> bool {
    order <= 8 && r[0] >= 0.0 && r.iter().all(|v| v.is_finite())
}

fn compute_impulse_autocorrelation(
    coefficient: &[f64],
    order: usize,
    tail: usize,
    h: &mut [f64; 50],
) -> bool {
    if coefficient[..order].iter().any(|v| !v.is_finite()) {
        return false;
    }
    if order == 0 {
        h[0] = 1.0;
        h[1..].fill(0.0);
        return true;
    }
    let mut impulse = [0.0; 50];
    impulse[0] = 1.0;
    for n in 1..=tail {
        for j in 1..=n.min(order) {
            impulse[n] -= impulse[n - j] * coefficient[j - 1];
        }
        if !impulse[n].is_finite() {
            return false;
        }
    }
    h.fill(0.0);
    crate::analysis::simd::iir_impulse_autocorrelation(&impulse, tail, h);
    true
}

fn evaluate_with_h(
    correlation: &[f64],
    _lag: usize,
    aorder: usize,
    tail: usize,
    h: &[f64; 50],
    reflection: &mut [f64; 8],
    score: &mut f64,
) -> i32 {
    let mut r = [0.0; 9];
    let mut k = [0.0; 8];
    crate::analysis::simd::iir_weighted_correlation(correlation, h, aorder, tail, &mut r);
    if r[..=aorder].iter().any(|v| !v.is_finite()) {
        return -1;
    }
    if reflect(&mut r, aorder, &mut k) != 0 {
        return -1;
    }
    let value = h[0] + h[0] + r[0];
    if !value.is_finite() {
        return -1;
    }
    *reflection = k;
    *score = value;
    0
}

#[cfg(test)]
fn mlp_search_iir_evaluate(
    correlation: &[f64],
    lag: usize,
    coefficient: &[f64],
    order: usize,
    max_fir_order: usize,
    reflection: &mut [f64; 8],
    score: &mut f64,
) -> i32 {
    if order > 4
        || max_fir_order > 8
        || lag > 49
        || correlation.len() <= lag
        || coefficient.len() < order
    {
        return -1;
    }
    let aorder = max_fir_order.min(8 - order);
    if lag < aorder || correlation[0] < 0.0 || correlation[..=lag].iter().any(|v| !v.is_finite()) {
        return -1;
    }
    let tail = lag - aorder;
    let mut h = [0.0; 50];
    if !compute_impulse_autocorrelation(coefficient, order, tail, &mut h) {
        return -1;
    }
    evaluate_with_h(correlation, lag, aorder, tail, &h, reflection, score)
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        clippy::many_single_char_names,
        clippy::too_many_lines,
        reason = "Bit-exact pool tests exercise deterministic correlated fixtures and mirror the unhoisted retry loop"
    )]

    use super::*;

    fn assert_filter_bits(left: &MlpWireFilter, right: &MlpWireFilter, context: &str) {
        assert_eq!(left.changed, right.changed, "{context}");
        assert_eq!(left.precision, right.precision, "{context}");
        assert_eq!(left.order, right.order, "{context}");
        for (index, (a, b)) in left.coefficient.iter().zip(&right.coefficient).enumerate() {
            assert_eq!(a.to_bits(), b.to_bits(), "{context} coefficient[{index}]");
        }
    }

    fn synthetic_correlation(interval: usize) -> [f64; 50] {
        let mut pcm = [0i32; 320];
        for (n, sample) in pcm.iter_mut().enumerate() {
            let t = interval * 320 + n;
            let low = i32::try_from((t * 13) % 4096).expect("low phase fits in i32") - 2048;
            let mid = i32::try_from((t * 97 + interval * 31) % 1024)
                .expect("mid phase fits in i32")
                - 512;
            let noise = i32::try_from(t.wrapping_mul(1_103_515_245).wrapping_add(12_345) % 256)
                .expect("noise fits in i32")
                - 128;
            *sample = low * 900 + mid * 300 + noise;
        }
        let mut correlation = [0.0; 50];
        assert_eq!(
            mlp_search_correlation_extended(&pcm, &[40; 8], 32, &mut correlation),
            0
        );
        correlation
    }

    fn count_cache_hits(pool: &MlpSearchPool, options: SearchOptions) -> usize {
        let mut hits = 0;
        for (entry, cache) in pool.entry[..pool.count as usize]
            .iter()
            .zip(pool.cache.iter())
        {
            let filter = &entry.filter;
            if filter.order > options.maximum_b {
                continue;
            }
            let order = filter.order as usize;
            let aorder = options.maximum_a.min(8 - order);
            let tail = options.lag - aorder;
            if cache_matches(cache, order, tail, &filter.coefficient) {
                hits += 1;
            }
        }
        hits
    }

    #[test]
    fn zero_order_matches_general_unit_impulse() {
        for scale in [0.0, 1.0, 1e20, f64::MAX] {
            let correlation: Vec<_> = (0..50).map(|lag| scale * 0.75f64.powi(lag)).collect();
            for lag in 0..=49 {
                for maximum_a in 0..=7 {
                    let mut direct_k = [123.0; 8];
                    let mut general_k = direct_k;
                    let mut direct_score = 123.0;
                    let mut general_score = direct_score;
                    let direct = mlp_search_iir_evaluate(
                        &correlation,
                        lag,
                        &[],
                        0,
                        maximum_a,
                        &mut direct_k,
                        &mut direct_score,
                    );
                    let general = mlp_search_iir_evaluate(
                        &correlation,
                        lag,
                        &[0.0],
                        1,
                        maximum_a,
                        &mut general_k,
                        &mut general_score,
                    );
                    assert_eq!(direct, general);
                    assert_eq!(direct_k.map(f64::to_bits), general_k.map(f64::to_bits));
                    assert_eq!(direct_score.to_bits(), general_score.to_bits());
                }
            }
        }
    }

    fn assert_pool_bits(left: &MlpSearchPool, right: &MlpSearchPool, context: &str) {
        assert_eq!(left.count, right.count, "{context} count");
        assert_eq!(left.clock, right.clock, "{context} clock");
        assert_eq!(left.rng, right.rng, "{context} rng");
        for (index, (a, b)) in left.entry.iter().zip(&right.entry).enumerate() {
            assert_filter_bits(&a.filter, &b.filter, &format!("{context} entry[{index}]"));
            assert_eq!(
                a.timestamp, b.timestamp,
                "{context} entry[{index}] timestamp"
            );
            assert_eq!(a.fixed, b.fixed, "{context} entry[{index}] fixed");
            assert_eq!(
                a.no_perturb, b.no_perturb,
                "{context} entry[{index}] no_perturb"
            );
        }
    }

    fn reference_pool_select(
        pool: &mut MlpSearchPool,
        correlation: &[f64],
        options: SearchOptions,
        b: &mut MlpWireFilter,
        reflection: &mut [f64; 8],
        relative_error: &mut f64,
    ) -> i32 {
        let SearchOptions {
            lag,
            maximum_b,
            maximum_a,
            perturbations,
        } = options;
        let mut best_k = [0.0; 8];
        let mut trial_k = [0.0; 8];
        let mut best = 0.0;
        let mut weight = 1.0;
        let mut value = 0.0;
        let mut selected = 0;
        let mut found = false;
        if pool.count == 0
            || pool.count > 18
            || maximum_b == 0
            || maximum_b > 4
            || maximum_a > 8
            || lag > 49
            || correlation.len() <= lag
            || correlation[0] <= 0.0
            || perturbations > 100_000
        {
            return -1;
        }
        let mut work = pool.clone();
        for (i, entry) in work.entry[..work.count as usize].iter().enumerate() {
            let f = &entry.filter;
            if f.order > 4 || f.precision > 15 {
                return -1;
            }
            if f.order > maximum_b {
                continue;
            }
            if mlp_search_iir_evaluate(
                correlation,
                lag,
                &f.coefficient,
                f.order as usize,
                maximum_a,
                &mut trial_k,
                &mut value,
            ) != 0
            {
                return -1;
            }
            let w = if f.order != 0 {
                1.02 + 0.005 * f64::from(f.order)
            } else {
                1.0
            };
            if !found || w * value < weight * best {
                found = true;
                selected = i;
                best = value;
                weight = w;
                best_k = trial_k;
            }
        }
        let mut fresh = MlpWireFilter::default();
        if !found
            || mlp_search_iir_random(&mut work.rng, 0, maximum_b, 10000, &mut fresh) != 0
            || mlp_search_iir_evaluate(
                correlation,
                lag,
                &fresh.coefficient,
                fresh.order as usize,
                maximum_a,
                &mut trial_k,
                &mut value,
            ) != 0
        {
            return -1;
        }
        if (1.02 + 0.005 * f64::from(fresh.order)) * value < weight * best {
            selected = mlp_search_pool_replacement(&work, fresh.order);
            weight = 1.02 + 0.005 * f64::from(fresh.order);
            work.entry[selected].filter = fresh;
            work.entry[selected].timestamp = work.clock;
            best = value;
            best_k = trial_k;
        }
        if work.entry[selected].no_perturb == 0 {
            let delta_scale = 2.0f64.powi(-(work.entry[selected].filter.precision as i32));
            for _ in 0..perturbations {
                let mut coefficients = [0.0; 4];
                let mut changed = false;
                let f = &mut work.entry[selected].filter;
                for (j, c) in coefficients.iter_mut().enumerate().take(f.order as usize) {
                    let delta = (mlp_search_rand(&mut work.rng) / 10922) as i32 - 1;
                    *c = f.coefficient[j] + f64::from(delta) * delta_scale;
                    changed |= delta != 0;
                }
                if !changed || mlp_search_iir_stable(&coefficients, f.order as usize) != 1 {
                    continue;
                }
                if mlp_search_iir_evaluate(
                    correlation,
                    lag,
                    &coefficients,
                    f.order as usize,
                    maximum_a,
                    &mut trial_k,
                    &mut value,
                ) != 0
                {
                    return -1;
                }
                if value < best {
                    f.coefficient[..f.order as usize]
                        .copy_from_slice(&coefficients[..f.order as usize]);
                    best = value;
                    best_k = trial_k;
                }
            }
        }
        if mlp_search_iir_evaluate(
            correlation,
            lag,
            &[],
            0,
            maximum_a,
            &mut trial_k,
            &mut value,
        ) != 0
        {
            return -1;
        }
        let mut chosen = work.entry[selected].filter.clone();
        if value < weight * best {
            chosen = MlpWireFilter::default();
            best = value;
            best_k = trial_k;
        }
        value = best / correlation[0];
        if !value.is_finite() {
            return -1;
        }
        work.clock = work.clock.wrapping_add(1);
        *pool = work;
        *b = chosen;
        *reflection = best_k;
        *relative_error = value;
        0
    }

    #[test]
    fn cached_pool_select_matches_uncached_reference_bits() {
        let options = SearchOptions {
            lag: 32,
            maximum_b: 4,
            maximum_a: 4,
            perturbations: 16,
        };
        let mut cached_pool = MlpSearchPool::default();
        let mut reference_pool = MlpSearchPool::default();
        assert_eq!(mlp_search_pool_init(&mut cached_pool, 7), 0);
        assert_eq!(mlp_search_pool_init(&mut reference_pool, 7), 0);
        let mut total_hits = 0usize;
        for interval in 0..50 {
            let correlation = synthetic_correlation(interval);
            total_hits += count_cache_hits(&cached_pool, options);
            let mut cached_b = MlpWireFilter::default();
            let mut reference_b = MlpWireFilter::default();
            let mut cached_k = [123.0; 8];
            let mut reference_k = [123.0; 8];
            let mut cached_error = 123.0;
            let mut reference_error = 123.0;
            let cached_status = mlp_search_pool_select(
                &mut cached_pool,
                &correlation,
                options,
                &mut cached_b,
                &mut cached_k,
                &mut cached_error,
            );
            let reference_status = reference_pool_select(
                &mut reference_pool,
                &correlation,
                options,
                &mut reference_b,
                &mut reference_k,
                &mut reference_error,
            );
            assert_eq!(cached_status, reference_status, "interval {interval}");
            assert_eq!(cached_status, 0, "interval {interval}");
            assert_filter_bits(&cached_b, &reference_b, &format!("interval {interval} b"));
            for (index, (a, b)) in cached_k.iter().zip(&reference_k).enumerate() {
                assert_eq!(a.to_bits(), b.to_bits(), "interval {interval} k[{index}]");
            }
            assert_eq!(
                cached_error.to_bits(),
                reference_error.to_bits(),
                "interval {interval} relative_error"
            );
            assert_pool_bits(
                &cached_pool,
                &reference_pool,
                &format!("interval {interval} pool"),
            );
        }
        assert!(
            total_hits > 0,
            "expected the impulse cache to hit across intervals"
        );
    }

    #[test]
    fn pool_select_failure_leaves_pool_semantically_unchanged() {
        let options = SearchOptions {
            lag: 32,
            maximum_b: 4,
            maximum_a: 4,
            perturbations: 8,
        };
        let correlation = synthetic_correlation(0);
        let mut pool = MlpSearchPool::default();
        assert_eq!(mlp_search_pool_init(&mut pool, 11), 0);
        let snapshot = pool.clone();
        let mut b = MlpWireFilter::default();
        let mut reflection = [123.0; 8];
        let mut error = 123.0;
        let mut bad_correlation = correlation;
        bad_correlation[5] = f64::NAN;
        assert_eq!(
            mlp_search_pool_select(
                &mut pool,
                &bad_correlation,
                options,
                &mut b,
                &mut reflection,
                &mut error,
            ),
            -1
        );
        assert_eq!(pool, snapshot);
        assert_eq!(pool.clock, snapshot.clock);
        assert_eq!(pool.rng, snapshot.rng);

        let mut invalid_pool = MlpSearchPool::default();
        assert_eq!(mlp_search_pool_init(&mut invalid_pool, 11), 0);
        invalid_pool.entry[0].filter.order = 5;
        let invalid_snapshot = invalid_pool.clone();
        assert_eq!(
            mlp_search_pool_select(
                &mut invalid_pool,
                &correlation,
                options,
                &mut b,
                &mut reflection,
                &mut error,
            ),
            -1
        );
        assert_eq!(invalid_pool, invalid_snapshot);

        let mut coefficient_pool = MlpSearchPool::default();
        assert_eq!(mlp_search_pool_init(&mut coefficient_pool, 11), 0);
        coefficient_pool.entry[6].filter.coefficient[0] = f64::INFINITY;
        let coefficient_snapshot = coefficient_pool.clone();
        assert_eq!(
            mlp_search_pool_select(
                &mut coefficient_pool,
                &correlation,
                options,
                &mut b,
                &mut reflection,
                &mut error,
            ),
            -1
        );
        assert_eq!(coefficient_pool, coefficient_snapshot);
        assert_eq!(coefficient_pool.clock, coefficient_snapshot.clock);
        assert_eq!(coefficient_pool.rng, coefficient_snapshot.rng);
    }

    fn reference_feedback_state(
        pcm: &[i32; 40],
        a: &MlpWireFilter,
        b: &MlpWireFilter,
        attempts: u32,
        state: &mut [i32; 4],
        quantization: &mut u32,
    ) -> i32 {
        let mut e = [0.0f32; 40];
        let mut h = [0.0f32; 40];
        let mut scratch = [0.0; 5];
        let mut lambda = 1.0;
        let mut s = [0i32; 4];
        let mut output = [0i32; 4];
        if a.order > 8
            || b.order == 0
            || b.order > 4
            || attempts == 0
            || pcm.iter().any(|v| !(-8_388_608..=8_388_607).contains(v))
            || a.coefficient[..a.order as usize]
                .iter()
                .any(|v| !v.is_finite())
            || b.coefficient[..b.order as usize]
                .iter()
                .any(|v| !v.is_finite())
        {
            return -1;
        }
        let p = b.order as usize;
        h[7] = 1.0;
        for n in 8..40 {
            let mut v = f64::from(pcm[n] as f32);
            let mut impulse = 0.0;
            for j in 0..a.order as usize {
                v -= a.coefficient[j] * f64::from(pcm[n - 1 - j] as f32);
            }
            for j in 0..p {
                v -= b.coefficient[j] * f64::from(e[n - 1 - j]);
                impulse -= b.coefficient[j] * f64::from(h[n - 1 - j]);
            }
            e[n] = v as f32;
            h[n] = impulse as f32;
            if !e[n].is_finite() || !h[n].is_finite() {
                return -1;
            }
        }
        for _ in 0..attempts {
            let mut matrix = [[0.0; 37]; 5];
            let mut maximum = 0.0;
            let mut invalid = false;
            for (k, row) in matrix.iter_mut().enumerate().take(p) {
                row[0] = b.coefficient[p - 1 - k];
            }
            matrix[p][0] = f64::from(e[8]);
            for t in 1..32 {
                matrix[0][t] = f64::from(h[7 + t]) * b.coefficient[p - 1];
                for k in 1..p {
                    matrix[k][t] =
                        f64::from(h[7 + t]) * b.coefficient[p - 1 - k] + matrix[k - 1][t - 1];
                }
                matrix[p][t] = f64::from(e[8 + t]);
            }
            for k in 0..=p {
                matrix[k][32 + k] = lambda;
            }
            for k in 0..=p {
                for j in k..=p {
                    scratch[j] = 0.0;
                    for (left, right) in matrix[j].iter().zip(matrix[k].iter()).take(32 + p) {
                        scratch[j] += left * right;
                    }
                }
                if (!scratch[k].is_finite() || scratch[k] <= 0.0) && (k != p || scratch[k] != 0.0) {
                    return -1;
                }
                for j in k + 1..=p {
                    let ratio = scratch[j] / scratch[k];
                    scratch[j] = ratio;
                    let (source_rows, target_rows) = matrix.split_at_mut(j);
                    for (left, right) in target_rows[0]
                        .iter_mut()
                        .zip(source_rows[k].iter())
                        .take(32 + p)
                    {
                        *left -= ratio * right;
                    }
                }
                matrix[k][k..=p].copy_from_slice(&scratch[k..=p]);
            }
            for (k, row) in matrix.iter().enumerate().take(p) {
                if row[k] > maximum {
                    maximum = row[k];
                }
            }
            let bits = (matrix[p][p] / (512.0 * maximum)).ln_1p() / 4.0f64.ln();
            if !bits.is_finite() || bits < 0.0 {
                return -1;
            }
            let q = if bits >= 15.0 { 15 } else { bits as u32 };
            let scale = f64::from(1u32 << q);
            let inv_scale = 1.0 / scale;
            for k in (1..=p).rev() {
                let mut v = matrix[k - 1][p];
                for (j, &value) in s.iter().enumerate().take(p).skip(k) {
                    v -= f64::from(value) * matrix[k - 1][j];
                }
                let z = (v * inv_scale + 0.5).floor() * scale;
                if !z.is_finite() {
                    return -1;
                }
                if !(-8_388_607.0..=8_388_607.0).contains(&z) {
                    invalid = true;
                    break;
                }
                s[k - 1] = z as i32;
            }
            if !invalid {
                for k in 0..p {
                    output[k] = s[p - 1 - k];
                }
                *state = output;
                *quantization = q;
                return 0;
            }
            lambda *= 2.0;
            if !lambda.is_finite() {
                return -1;
            }
        }
        -1
    }

    #[test]
    fn feedback_state_retry_matches_unhoisted_reference_bits() {
        let a = MlpWireFilter::default();
        let b = MlpWireFilter {
            order: 1,
            coefficient: [0.85, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            ..MlpWireFilter::default()
        };
        let mut pcm = [0i32; 40];
        for (index, sample) in pcm[8..].iter_mut().enumerate() {
            *sample = if index % 2 == 0 {
                1_500_000
            } else {
                -1_500_000
            };
        }
        let mut single_state = [0i32; 4];
        let mut single_quantization = 0u32;
        let single_status =
            mlp_search_feedback_state(&pcm, &a, &b, 1, &mut single_state, &mut single_quantization);
        assert_eq!(single_status, -1);
        let mut state = [0i32; 4];
        let mut quantization = 0u32;
        let mut reference_state = [0i32; 4];
        let mut reference_quantization = 0u32;
        assert_eq!(
            mlp_search_feedback_state(&pcm, &a, &b, 2, &mut state, &mut quantization),
            0
        );
        assert_eq!(
            reference_feedback_state(
                &pcm,
                &a,
                &b,
                2,
                &mut reference_state,
                &mut reference_quantization,
            ),
            0
        );
        assert_ne!(state[0], 0);
        assert_eq!(state, reference_state);
        assert_eq!(quantization, reference_quantization);
    }
}
