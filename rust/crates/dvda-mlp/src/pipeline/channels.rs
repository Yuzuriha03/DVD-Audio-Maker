use crate::analysis::prediction::{MlpPredictFilter, MlpPredictState, mlp_predict_block};
use crate::analysis::search::MlpSearchPlan;
use crate::pipeline::encode::{IntervalOutput, PlannedAu};
use crate::syntax::parameters::{MlpCodingParams, MlpParameters};

#[allow(
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "Channel selection packs signed residuals and quantization shifts into their defined low-bit wire patterns"
)]
pub(crate) fn select(
    samples: &[i32],
    qss: u32,
    old: MlpCodingParams,
    first: bool,
    limit: u32,
) -> MlpCodingParams {
    let c = crate::entropy::select_with_context(
        samples,
        qss,
        crate::entropy::Coding {
            mode: old.mode as u32,
            width: old.total_width as u32,
            offset: old.offset,
        },
        first,
        limit,
    );
    MlpCodingParams {
        mode: c.mode as i32,
        total_width: c.width as i32,
        offset: c.offset,
    }
}

/// Reusable per-channel work buffers; avoids one allocation per channel and
/// access unit while keeping the gather/scatter order unchanged.
#[derive(Default)]
pub(crate) struct ChannelScratch {
    pub(crate) input: Vec<i32>,
    pub(crate) output: Vec<i32>,
}

pub(crate) struct ChannelContext<'a> {
    pub(crate) base: &'a MlpParameters,
    pub(crate) history: &'a mut [MlpPredictState; 6],
    pub(crate) prediction_reset: &'a mut [u32; 6],
    pub(crate) search: &'a [Option<&'a MlpSearchPlan>; 6],
    pub(crate) restart: bool,
    pub(crate) predict: bool,
    pub(crate) channels: usize,
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::too_many_lines,
    reason = "Channel analysis deliberately stages PCM through f32, writes signed low-bit residuals, and keeps candidate selection order contiguous"
)]
pub(crate) fn encode_channels(
    p: &mut PlannedAu,
    pcm: &[i32],
    context: &mut ChannelContext<'_>,
    pending: &mut IntervalOutput,
    scratch: &mut ChannelScratch,
) -> Result<(), ()> {
    let channels = context.channels;
    if !(1..=6).contains(&channels)
        || !(8..=160).contains(&p.count)
        || pcm.len() < p.count * channels
        || p.bypass_bits > 8
    {
        return Err(());
    }
    let first = if context.restart && p.count >= 16 {
        8
    } else {
        0
    };
    p.residual.resize(p.count * channels, 0);
    p.unpredicted.resize(p.count * channels, 0);
    let ChannelScratch { input, output } = scratch;
    for ch in 0..channels {
        let qss = p.main.qss[ch];
        if qss > 15 {
            return Err(());
        }
        let limit = 32
            - if ch == 0 || ch == channels - 1 {
                p.bypass_bits
            } else {
                0
            };
        input.clear();
        input.reserve(p.count);
        for i in 0..p.count {
            let value = pcm[i * channels + ch];
            input.push(value);
            p.unpredicted[i * channels + ch] =
                crate::analysis::arithmetic::div_pow2_trunc(value, qss);
        }
        output.clear();
        output.resize(p.count, 0);
        p.initial.qss[ch] = qss;
        for i in 0..first {
            output[i] = crate::analysis::arithmetic::div_pow2_trunc(input[i], qss);
            context.history[ch].input[i] = input[7 - i] as f32;
        }
        if first != 0 {
            p.initial.coding[ch] =
                select(&output[..first], qss, context.base.coding[ch], true, limit);
        }
        let mut a = MlpPredictFilter::default();
        let mut b = MlpPredictFilter::default();
        let mut outcome = crate::analysis::prediction::PredictionOutcome::Predicted;
        let searched = context.search[ch].is_some()
            && (!context.restart || first != 0)
            && (p.count - first) & 1 == 0;
        if context.predict && (!context.restart || first != 0) && (p.count - first) & 1 == 0 {
            a.order = 1;
            a.coefficient[0] = 1.0;
        }
        if searched {
            let plan = context.search[ch].as_ref().ok_or(())?;
            p.main.a[ch] = plan.a.clone();
            p.main.b[ch] = plan.b.clone();
            a.order = plan.a.order;
            b.order = plan.b.order;
            a.coefficient = plan.a.coefficient;
            b.coefficient = plan.b.coefficient;
            if context.restart && b.order != 0 {
                p.main.state[ch] = plan.state.clone();
                for i in 0..b.order as usize {
                    context.history[ch].residual[i] = plan.state.value[i] as f32;
                }
            }
        }
        if (p.count - first) & 1 != 0 {
            for i in first..p.count {
                output[i] = crate::analysis::arithmetic::div_pow2_trunc(input[i], qss);
                context.history[ch].input.copy_within(..7, 1);
                context.history[ch].input[0] = input[i] as f32;
            }
        } else if p.count > first {
            let feedback = b.order != 0;
            outcome = mlp_predict_block(
                &mut a,
                if feedback { Some(&mut b) } else { None },
                &mut context.history[ch],
                qss,
                &input[first..],
                &mut output[first..],
                context.prediction_reset[ch],
            )?;
        }
        let fallback = outcome == crate::analysis::prediction::PredictionOutcome::Fallback;
        if a.order == 0 && !context.restart && p.previous.a[ch].order != 0 {
            a.order = 1;
            a.coefficient = [0.0; 8];
        }
        p.main.a[ch].order = a.order;
        if !searched {
            p.main.a[ch].precision = 8;
        }
        p.main.a[ch].coefficient = a.coefficient;
        p.main.a[ch].changed = u32::from(
            (context.restart && a.order != 0)
                || a.order != p.previous.a[ch].order
                || a.coefficient[..a.order as usize]
                    .iter()
                    .zip(&p.previous.a[ch].coefficient)
                    .any(|(a, b)| a.to_bits() != b.to_bits()),
        );
        p.main.b[ch].order = b.order;
        p.main.b[ch].coefficient = b.coefficient;
        p.main.b[ch].changed = u32::from(
            b.order != p.previous.b[ch].order
                || b.coefficient
                    .iter()
                    .zip(&p.previous.b[ch].coefficient)
                    .any(|(a, b)| a.to_bits() != b.to_bits()),
        );
        if fallback && context.prediction_reset[ch] != 0 {
            p.main.a[ch] = p.previous.a[ch].clone();
            p.main.b[ch] = p.previous.b[ch].clone();
            p.main.a[ch].changed = 0;
            p.main.b[ch].changed = 0;
        }
        context.prediction_reset[ch] = u32::from(fallback);
        if b.order == 0 {
            p.main.state[ch].changed = 0;
        }
        p.main.coding[ch] = select(
            &output[first..],
            qss,
            if first != 0 {
                p.initial.coding[ch]
            } else {
                p.previous.coding[ch]
            },
            false,
            limit,
        );
        pending.maximum_lsbs = pending
            .maximum_lsbs
            .max(p.main.coding[ch].total_width as u32);
        if first != 0 {
            pending.maximum_lsbs = pending
                .maximum_lsbs
                .max(p.initial.coding[ch].total_width as u32);
        }
        for (i, &value) in output.iter().enumerate() {
            p.residual[i * channels + ch] = value;
        }
    }
    Ok(())
}
