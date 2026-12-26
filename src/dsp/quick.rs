//! Powers and logarithms as a player needs them three thousand times a
//! second: good to a few parts in a million, and nobody blows to a tenth of
//! that.

use std::f32::consts::{FRAC_1_SQRT_2, LN_2, LOG2_E};

/// Horner's rule, highest power first.
macro_rules! poly {
    ($x:expr; $first:expr $(, $c:expr)*) => {{
        let x = $x;
        let y: f32 = $first;
        $(let y = y * x + $c;)*
        y
    }};
}

/// `x` positive and ordinary.
#[inline]
pub fn log2(x: f32) -> f32 {
    // x = 2^e · m with m around 1; the logarithm of m as an odd series.
    let bits = x.to_bits();
    let e = (bits.wrapping_sub(FRAC_1_SQRT_2.to_bits()) as i32) >> 23;
    let m = f32::from_bits(bits.wrapping_sub((e << 23) as u32));
    let s = (m - 1.0) / (m + 1.0);
    let log = s * poly!(s * s; 0.222_222_22, 0.285_714_3, 0.4, 0.666_666_7, 2.0);
    e as f32 + log * (1.0 / LN_2)
}

#[inline]
pub fn ln(x: f32) -> f32 {
    LN_2 * log2(x)
}

#[inline]
pub fn exp2(y: f32) -> f32 {
    let y = y.clamp(-120.0, 120.0);
    // Down to the whole number below.
    let whole = (y + 128.0) as i32 - 128;
    let f = y - whole as f32;
    let up = poly!(f; 0.000_216_906_2, 0.001_244_309_2, 0.009_678_47, 0.055_483_527, 0.240_229_8, LN_2, 1.0);
    up * f32::from_bits(((whole + 127) << 23) as u32)
}

#[inline]
pub fn exp(x: f32) -> f32 {
    exp2(x * LOG2_E)
}

/// `x^p` for any `x` from 0 up.
#[inline]
pub fn pow(x: f32, p: f32) -> f32 {
    if x > 1e-30 { exp2(p * log2(x)) } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logarithms_and_powers_of_everyday_numbers() {
        for i in 0..40_000 {
            let x = 0.001 * 1.000_4f32.powi(i % 36_000);
            let y = -20.0 + 0.001 * i as f32;
            assert!((log2(x) - x.log2()).abs() < 3e-6 * x.log2().abs().max(1.0), "log2 {x}");
            assert!((exp2(y) / y.exp2() - 1.0).abs() < 1.5e-6, "exp2 {y}: {} {}", exp2(y), y.exp2());
            assert!((pow(x, 1.15) / x.powf(1.15) - 1.0).abs() < 8e-6, "pow {x}");
        }
        assert_eq!(pow(0.0, 0.8), 0.0);
        assert_eq!(exp(0.0), 1.0);
    }
}
