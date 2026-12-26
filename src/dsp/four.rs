//! Four horns that go through the processor together.
//!
//! The loops of the horns keep too many values alive for the compiler to
//! find the vectors by itself, so this type spells them out: SSE2 on every
//! 64-bit PC, NEON on every ARM, plain arrays anywhere else. Same
//! operations in the same order on all of them; [`F4::mad`] is fused where
//! the processor can, so that two machines agree to the last bit but one.

use std::ops::{Add, AddAssign, Div, Mul, Sub};

#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::*;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

#[cfg(target_arch = "x86_64")]
type Raw = __m128;
#[cfg(target_arch = "aarch64")]
type Raw = float32x4_t;
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
type Raw = [f32; 4];

#[derive(Clone, Copy)]
pub struct F4(Raw);

/// One implementation per kind of processor, chosen when compiling.
/// SAFETY of all of them: the instructions are part of the base set of the
/// architecture, and every pointer comes from a reference to four floats.
macro_rules! per_cpu {
    (x86: $x:expr, arm: $a:expr, plain: $p:expr) => {{
        #[cfg(target_arch = "x86_64")]
        #[allow(unused_unsafe)]
        let r = unsafe { $x };
        #[cfg(target_arch = "aarch64")]
        #[allow(unused_unsafe)]
        let r = unsafe { $a };
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        let r = $p;
        r
    }};
}

impl Default for F4 {
    fn default() -> Self {
        Self::splat(0.0)
    }
}

impl F4 {
    #[inline(always)]
    pub fn splat(v: f32) -> Self {
        Self(per_cpu!(x86: _mm_set1_ps(v), arm: vdupq_n_f32(v), plain: [v; 4]))
    }

    #[inline(always)]
    pub fn new(v: [f32; 4]) -> Self {
        Self(per_cpu!(x86: _mm_loadu_ps(v.as_ptr()), arm: vld1q_f32(v.as_ptr()), plain: v))
    }

    #[inline(always)]
    pub fn array(self) -> [f32; 4] {
        let mut v = [0.0f32; 4];
        per_cpu!(x86: _mm_storeu_ps(v.as_mut_ptr(), self.0), arm: vst1q_f32(v.as_mut_ptr(), self.0), plain: v = self.0);
        v
    }

    #[inline(always)]
    pub fn max(self, b: Self) -> Self {
        Self(per_cpu!(
            x86: _mm_max_ps(self.0, b.0),
            arm: vmaxq_f32(self.0, b.0),
            plain: std::array::from_fn(|i| if self.0[i] > b.0[i] { self.0[i] } else { b.0[i] })
        ))
    }

    #[inline(always)]
    pub fn min(self, b: Self) -> Self {
        Self(per_cpu!(
            x86: _mm_min_ps(self.0, b.0),
            arm: vminq_f32(self.0, b.0),
            plain: std::array::from_fn(|i| if self.0[i] < b.0[i] { self.0[i] } else { b.0[i] })
        ))
    }

    #[inline(always)]
    pub fn abs(self) -> Self {
        Self(per_cpu!(
            x86: _mm_andnot_ps(_mm_set1_ps(-0.0), self.0),
            arm: vabsq_f32(self.0),
            plain: self.0.map(f32::abs)
        ))
    }

    #[inline(always)]
    pub fn sqrt(self) -> Self {
        Self(per_cpu!(x86: _mm_sqrt_ps(self.0), arm: vsqrtq_f32(self.0), plain: self.0.map(f32::sqrt)))
    }

    /// This, with the sign of `s`.
    #[inline(always)]
    pub fn signed(self, s: Self) -> Self {
        Self(per_cpu!(
            x86: _mm_or_ps(_mm_andnot_ps(_mm_set1_ps(-0.0), self.0), _mm_and_ps(_mm_set1_ps(-0.0), s.0)),
            arm: vbslq_f32(vdupq_n_u32(0x8000_0000), s.0, self.0),
            plain: std::array::from_fn(|i| self.0[i].copysign(s.0[i]))
        ))
    }

    /// `self · a + b`. `FMA`: only inside a function compiled for it, and
    /// not in a closure there.
    #[inline(always)]
    pub fn mad<const FMA: bool>(self, a: Self, b: Self) -> Self {
        #[cfg(target_arch = "aarch64")]
        // SAFETY: part of the base set.
        return Self(unsafe { vfmaq_f32(b.0, self.0, a.0) });
        #[cfg(target_arch = "x86_64")]
        if FMA {
            // SAFETY: the caller has checked for it.
            return Self(unsafe { _mm_fmadd_ps(self.0, a.0, b.0) });
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            self * a + b
        }
    }

    /// `b − self · a`
    #[inline(always)]
    pub fn nmad<const FMA: bool>(self, a: Self, b: Self) -> Self {
        #[cfg(target_arch = "aarch64")]
        // SAFETY: part of the base set.
        return Self(unsafe { vfmsq_f32(b.0, self.0, a.0) });
        #[cfg(target_arch = "x86_64")]
        if FMA {
            // SAFETY: the caller has checked for it.
            return Self(unsafe { _mm_fnmadd_ps(self.0, a.0, b.0) });
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            b - self * a
        }
    }

    /// A bit for every lane that has just come up through zero from `was`.
    #[inline(always)]
    pub fn rises(self, was: Self) -> u32 {
        per_cpu!(
            x86: _mm_movemask_ps(_mm_and_ps(_mm_cmplt_ps(was.0, _mm_setzero_ps()), _mm_cmpge_ps(self.0, _mm_setzero_ps()))) as u32,
            arm: vaddvq_u32(vandq_u32(vandq_u32(vcltzq_f32(was.0), vcgezq_f32(self.0)), vld1q_u32([1u32, 2, 4, 8].as_ptr()))),
            plain: (0..4).map(|i| u32::from(was.0[i] < 0.0 && self.0[i] >= 0.0) << i).sum::<u32>()
        )
    }

    /// Rows of four lanes into columns, or back.
    #[inline(always)]
    pub fn turned(r: [Self; 4]) -> [Self; 4] {
        #[cfg(target_arch = "x86_64")]
        // SAFETY: part of the base set.
        return unsafe {
            let (a, b) = (_mm_unpacklo_ps(r[0].0, r[1].0), _mm_unpackhi_ps(r[0].0, r[1].0));
            let (c, d) = (_mm_unpacklo_ps(r[2].0, r[3].0), _mm_unpackhi_ps(r[2].0, r[3].0));
            [Self(_mm_movelh_ps(a, c)), Self(_mm_movehl_ps(c, a)), Self(_mm_movelh_ps(b, d)), Self(_mm_movehl_ps(d, b))]
        };
        #[cfg(target_arch = "aarch64")]
        // SAFETY: part of the base set.
        return unsafe {
            let (a, b) = (vzip1q_f32(r[0].0, r[1].0), vzip2q_f32(r[0].0, r[1].0));
            let (c, d) = (vzip1q_f32(r[2].0, r[3].0), vzip2q_f32(r[2].0, r[3].0));
            let half = |x: float32x4_t, y: float32x4_t| {
                let (x, y) = (vreinterpretq_f64_f32(x), vreinterpretq_f64_f32(y));
                (Self(vreinterpretq_f32_f64(vzip1q_f64(x, y))), Self(vreinterpretq_f32_f64(vzip2q_f64(x, y))))
            };
            let ((w, x), (y, z)) = (half(a, c), half(b, d));
            [w, x, y, z]
        };
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            let r = r.map(Self::array);
            std::array::from_fn(|i| Self::new(std::array::from_fn(|j| r[j][i])))
        }
    }

    /// Four signals side by side, from one after the other.
    #[inline(always)]
    pub fn weave<const N: usize>(rows: &[[f32; N]; 4]) -> [Self; N] {
        let mut out = [Self::default(); N];
        let [a, b, c, d] = rows.each_ref().map(|r| r.as_chunks::<4>().0);
        for (i, o) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *o = Self::turned([Self::new(a[i]), Self::new(b[i]), Self::new(c[i]), Self::new(d[i])]);
        }
        out
    }

    /// And one after the other again.
    #[inline(always)]
    pub fn unravel<const N: usize>(woven: &[Self; N], rows: &mut [[f32; N]; 4]) {
        let [a, b, c, d] = rows.each_mut().map(|r| r.as_chunks_mut::<4>().0);
        for (i, w) in woven.as_chunks::<4>().0.iter().enumerate() {
            let [w, x, y, z] = Self::turned(*w);
            a[i] = w.array();
            b[i] = x.array();
            c[i] = y.array();
            d[i] = z.array();
        }
    }

    /// `self` in the lanes where `x` is below zero, 0 in the others.
    #[inline(always)]
    pub fn where_negative(self, x: Self) -> Self {
        Self(per_cpu!(
            x86: _mm_and_ps(self.0, _mm_cmplt_ps(x.0, _mm_setzero_ps())),
            arm: vreinterpretq_f32_u32(vandq_u32(vreinterpretq_u32_f32(self.0), vcltzq_f32(x.0))),
            plain: std::array::from_fn(|i| if x.0[i] < 0.0 { self.0[i] } else { 0.0 })
        ))
    }
}

macro_rules! op {
    ($t:ident, $f:ident, $x:ident, $a:ident, $o:tt) => {
        impl $t for F4 {
            type Output = Self;
            #[inline(always)]
            fn $f(self, b: Self) -> Self {
                Self(per_cpu!(x86: $x(self.0, b.0), arm: $a(self.0, b.0), plain: std::array::from_fn(|i| self.0[i] $o b.0[i])))
            }
        }
    };
}
op!(Add, add, _mm_add_ps, vaddq_f32, +);
op!(Sub, sub, _mm_sub_ps, vsubq_f32, -);
op!(Mul, mul, _mm_mul_ps, vmulq_f32, *);
op!(Div, div, _mm_div_ps, vdivq_f32, /);

impl AddAssign for F4 {
    #[inline(always)]
    fn add_assign(&mut self, b: Self) {
        *self = *self + b;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_operation_does_what_the_arrays_say() {
        let (a, b) = ([1.5f32, -2.25, 0.0, 7.0e-3], [-4.0f32, 0.3, 1.0e8, 0.5]);
        let (x, y) = (F4::new(a), F4::new(b));
        let each = |f: fn(f32, f32) -> f32| -> [f32; 4] { std::array::from_fn(|i| f(a[i], b[i])) };
        assert_eq!((x + y).array(), each(|p, q| p + q));
        assert_eq!((x - y).array(), each(|p, q| p - q));
        assert_eq!((x * y).array(), each(|p, q| p * q));
        assert_eq!((x / y).array(), each(|p, q| p / q));
        assert_eq!(x.max(y).array(), each(f32::max));
        assert_eq!(x.min(y).array(), each(f32::min));
        assert_eq!(x.abs().array(), a.map(f32::abs));
        assert_eq!(x.abs().sqrt().array(), a.map(|v| v.abs().sqrt()));
        assert_eq!(x.signed(y).array(), each(f32::copysign));
        assert_eq!(x.where_negative(y).array(), each(|p, q| if q < 0.0 { p } else { 0.0 }));
        assert_eq!(F4::new([1.0, 0.0, -1.0, 2.0]).rises(F4::new([-1.0, -1.0, -1.0, 0.0])), 0b0011);
        assert_eq!(x.mad::<false>(y, x).array().map(|v| (v * 1e3).round()), std::array::from_fn(|i| ((a[i] * b[i] + a[i]) * 1e3).round()));
        let rows: [[f32; 8]; 4] = std::array::from_fn(|l| std::array::from_fn(|i| (10 * l + i) as f32));
        let woven = F4::weave(&rows);
        assert!((0..8).all(|i| woven[i].array() == std::array::from_fn(|l| rows[l][i])));
        let mut back = [[0.0; 8]; 4];
        F4::unravel(&woven, &mut back);
        assert_eq!(back, rows);
    }
}
