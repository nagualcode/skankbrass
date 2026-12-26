//! At 88.2 kHz and above the band still plays at 44.1 or 48: next to nothing
//! it does lies above 18 kHz, the sound stays the same at every rate, and
//! nobody pays twice for it. This puts the samples in between back.

/// Taps per phase.
const TAPS: usize = 32;
const MOST: usize = 4;

pub struct Upsampler {
    over: usize,
    phase: usize,
    /// `fir[phase][tap]`, newest sample first.
    fir: [[f32; TAPS]; MOST],
    past: [[f32; 2 * TAPS]; 2],
    at: usize,
}

impl Upsampler {
    /// Samples of the band it remembers.
    pub const REACH: usize = TAPS;

    /// How many times faster than the band the host runs.
    pub fn factor(fs: f64) -> usize {
        if fs > 150_000.0 {
            4
        } else if fs > 64_000.0 {
            2
        } else {
            1
        }
    }

    pub fn new(over: usize) -> Self {
        let mut fir = [[0.0f32; TAPS]; MOST];
        let n = TAPS * over;
        let mid = (n - 1) as f64 * 0.5;
        // Windowed sinc, down 6 dB at 0.47 of the band's rate.
        for (i, tap) in (0..n).map(|i| (i, i as f64 - mid)) {
            let x = std::f64::consts::PI * 0.94 * tap / over as f64;
            let sinc = if x.abs() < 1e-9 { 1.0 } else { x.sin() / x };
            let w = std::f64::consts::TAU * (i as f64 + 0.5) / n as f64;
            let window = 0.358_75 - 0.488_29 * w.cos() + 0.141_28 * (2.0 * w).cos() - 0.011_68 * (3.0 * w).cos();
            fir[i % over][i / over] = (0.94 * sinc * window) as f32;
        }
        Self { over, phase: 0, fir, past: [[0.0; 2 * TAPS]; 2], at: 0 }
    }

    /// Samples of the band needed for the next `n` of the host.
    pub fn needed(&self, n: usize) -> usize {
        (n + self.phase).div_ceil(self.over) - self.phase.div_ceil(self.over)
    }

    /// Host samples until the band's next one.
    pub fn until(&self) -> usize {
        (self.over - self.phase) % self.over
    }

    /// Delay, in host samples.
    pub fn latency(&self) -> u32 {
        if self.over == 1 { 0 } else { (TAPS * self.over / 2) as u32 }
    }

    /// `n` host samples of silence.
    pub fn skip(&mut self, n: usize) {
        self.phase = (self.phase + n) % self.over;
    }

    pub fn clear(&mut self) {
        self.past = [[0.0; 2 * TAPS]; 2];
    }

    pub fn run(&mut self, from: [&[f32]; 2], to: [&mut [f32]; 2]) {
        let [l, r] = to;
        let mut next = 0;
        for (l, r) in l.iter_mut().zip(r.iter_mut()) {
            if self.phase == 0 {
                self.at = (self.at + TAPS - 1) % TAPS;
                for (p, x) in self.past.iter_mut().zip(from) {
                    p[self.at] = x[next];
                    p[self.at + TAPS] = x[next];
                }
                next += 1;
            }
            let h = &self.fir[self.phase];
            let sum = |p: &[f32; 2 * TAPS]| h.iter().zip(&p[self.at..self.at + TAPS]).map(|(a, b)| a * b).sum::<f32>();
            *l = sum(&self.past[0]);
            *r = sum(&self.past[1]);
            self.phase = (self.phase + 1) % self.over;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_comes_through_and_its_image_does_not() {
        for over in [2usize, 4] {
            let fs = 48_000.0 * over as f64;
            for f in [100.0, 5_000.0, 18_000.0] {
                let mut u = Upsampler::new(over);
                let x: Vec<f32> = (0..4800).map(|k| (std::f64::consts::TAU * f * k as f64 / 48_000.0).sin() as f32).collect();
                let (mut l, mut r) = (vec![0.0f32; 4800 * over], vec![0.0f32; 4800 * over]);
                // In pieces of odd lengths, as a host might ask.
                let (mut done, mut used) = (0, 0);
                for len in [1usize, 7, 333, 64, 1001].iter().cycle() {
                    let len = (*len).min(l.len() - done);
                    if len == 0 {
                        break;
                    }
                    let need = u.needed(len);
                    u.run([&x[used..used + need], &x[used..used + need]], [&mut l[done..done + len], &mut r[done..done + len]]);
                    done += len;
                    used += need;
                }
                let tone = |f: f64| {
                    let (mut re, mut im) = (0.0, 0.0);
                    let s = &l[2000..l.len() - 200];
                    for (k, v) in s.iter().enumerate() {
                        let w = 0.5 - 0.5 * (std::f64::consts::TAU * k as f64 / s.len() as f64).cos();
                        let a = std::f64::consts::TAU * f * k as f64 / fs;
                        re += w * f64::from(*v) * a.cos();
                        im += w * f64::from(*v) * a.sin();
                    }
                    20.0 * (4.0 * re.hypot(im) / s.len() as f64).log10()
                };
                assert!(tone(f).abs() < 0.2, "{f} Hz ×{over}: {:.2} dB", tone(f));
                assert!(tone(48_000.0 - f) < -70.0, "image of {f} Hz ×{over}: {:.1} dB", tone(48_000.0 - f));
            }
        }
    }
}
