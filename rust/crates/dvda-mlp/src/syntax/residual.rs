use crate::bitstream::Bits;
use crate::syntax::parameters::MlpCodingParams;

#[derive(Clone, Copy)]
pub(crate) struct PreparedCoding {
    zero_mode: bool,
    b: u32,
    base_width: u32,
    unit: u64,
    unit_mask: u64,
    central: u64,
    central_i64: i64,
    bias: i64,
}

impl PreparedCoding {
    pub(crate) const EMPTY: Self = Self {
        zero_mode: false,
        b: 0,
        base_width: 0,
        unit: 0,
        unit_mask: 0,
        central: 0,
        central_i64: 0,
        bias: 0,
    };

    #[allow(
        clippy::cast_sign_loss,
        reason = "Validated coding mode and non-negative bit width safely convert to unsigned integers"
    )]
    pub(crate) fn prepare(p: &MlpCodingParams, qss: u32) -> Result<Self, ()> {
        if !(0..=3).contains(&p.mode)
            || qss > 15
            || p.total_width < qss.cast_signed()
            || p.total_width > 31
            || !(-16384..=16383).contains(&p.offset)
        {
            return Err(());
        }
        let b = p.total_width as u32 - qss;
        if b > 24 {
            return Err(());
        }
        let mode = p.mode as u32;
        let unit = 1u64 << b;
        let central = if mode == 0 {
            unit
        } else {
            1u64 << (b + 3 - mode)
        };
        let base_width = if mode == 0 { b } else { b + 4 - mode };
        Ok(Self {
            zero_mode: mode == 0,
            b,
            base_width,
            unit,
            unit_mask: unit - 1,
            central,
            central_i64: central.cast_signed(),
            bias: (central / 2).cast_signed() - i64::from(p.offset),
        })
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Negative residuals retain their low-bit two's-complement patterns and signed quotient casts during entropy packing"
    )]
    #[inline]
    pub(crate) fn code(self, x: i32) -> Result<(u32, u32), ()> {
        if !(-8_388_608..=8_388_607).contains(&x) {
            return Err(());
        }
        let u = i64::from(x) + self.bias;
        let (code, width) = if self.zero_mode {
            if u < 0 || u as u64 >= self.unit {
                return Err(());
            }
            (u as u64, self.b)
        } else if u < 0 {
            let quotient = u >> self.b;
            if quotient < -7 {
                return Err(());
            }
            let width = self.b + (-quotient) as u32 + 2;
            (self.unit | (u as u64 & self.unit_mask), width)
        } else if u as u64 >= self.central {
            let quotient = (u - self.central_i64) >> self.b;
            if quotient > 6 {
                return Err(());
            }
            let width = self.b + quotient as u32 + 3;
            (
                self.unit | (1u64 << (width - 2)) | (u as u64 & self.unit_mask),
                width,
            )
        } else {
            (u as u64 + self.central, self.base_width)
        };
        if width > 31 || width > self.b + 9 || code >= 1u64 << width {
            return Err(());
        }
        Ok((code as u32, width))
    }

    #[inline]
    pub(crate) fn put(self, w: &mut Bits, x: i32) -> Result<(), ()> {
        let (value, width) = self.code(x)?;
        w.put(value, width);
        Ok(())
    }
}
