//! The innermost loops exist twice.
//!
//! On x86-64 the published binaries must run on anything, so the hot
//! functions are compiled with what every such processor has, and with AVX2
//! and FMA, and one is chosen when the engine is built. On Apple Silicon
//! there is one kind and it has everything.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Simd {
    Baseline,
    #[cfg(target_arch = "x86_64")]
    Avx2,
}

impl Simd {
    pub fn detect() -> Self {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma") {
            return Self::Avx2;
        }
        Self::Baseline
    }
}

/// Defines `$name` as a dispatcher over two compilations of `$body`, which
/// is told whether multiplications and additions can be fused.
#[macro_export]
macro_rules! dispatch {
    ($(#[$m:meta])* $v:vis fn $name:ident($($a:ident : $t:ty),* $(,)?) $(-> $r:ty)? = $body:ident) => {
        $(#[$m])*
        #[inline]
        $v fn $name(simd: $crate::dsp::simd::Simd, $($a: $t),*) $(-> $r)? {
            #[cfg(target_arch = "x86_64")]
            {
                #[target_feature(enable = "avx2,fma")]
                unsafe fn fast($($a: $t),*) $(-> $r)? { $body::<true>($($a),*) }
                if simd == $crate::dsp::simd::Simd::Avx2 {
                    // SAFETY: only constructed after detecting both features.
                    return unsafe { fast($($a),*) };
                }
            }
            let _ = simd;
            $body::<false>($($a),*)
        }
    };
}
