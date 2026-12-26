//! A small deterministic generator: the same band every time the project
//! is opened, nobody the same as his neighbour.

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut r = Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03);
        r.draw();
        r.draw();
        r
    }

    #[inline]
    pub fn draw(&mut self) -> u64 {
        // SplitMix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// 0 ≤ x < 1.
    #[inline]
    pub fn uniform(&mut self) -> f64 {
        (self.draw() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// −1 … 1.
    #[inline]
    pub fn bipolar(&mut self) -> f32 {
        (2.0 * self.uniform() - 1.0) as f32
    }

    /// Unit variance, near enough to a bell, never beyond ±3.
    #[inline]
    pub fn gauss(&mut self) -> f32 {
        let s: f64 = (0..6).map(|_| self.uniform()).sum::<f64>() - 3.0;
        (s * std::f64::consts::SQRT_2) as f32
    }
}
