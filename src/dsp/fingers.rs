//! No two notes of a saxophone are made alike: other holes are open, some of
//! them forked, and the first harmonics of one note have little to do with
//! those of its neighbour. The cone in `sax.rs` has the same hole at every
//! length; what the real ones do on top of that is a table, read from
//! recorded notes, and narrow bands that ride on the harmonics.

use super::horn::FINE;
use super::mouth::hz;
use super::quick::exp2;
use std::f32::consts::TAU;

pub const HARMONICS: usize = 16;
pub const NOTES: usize = 31;

include!("fingers_table.rs");

/// The table, and the key of its first row.
#[derive(Clone, Copy, Debug)]
pub struct Fingers {
    pub first: f32,
    pub rows: &'static [[f32; HARMONICS]; NOTES],
}

impl Fingers {
    /// dB for each harmonic of a note anywhere between two keys.
    fn at(&self, key: f32) -> [f32; HARMONICS] {
        let x = (key - self.first).clamp(0.0, (NOTES - 1) as f32 - 0.001);
        let (i, u) = (x as usize, x.fract());
        std::array::from_fn(|h| self.rows[i][h] + u * (self.rows[i + 1][h] - self.rows[i][h]))
    }
}

/// Width of a band against the distance of two harmonics.
const WIDE: f32 = 0.55;

/// The bands. Each lets its own harmonic through, and what is added to the
/// sound is as much of that as the table says.
#[derive(Clone, Copy, Default)]
pub struct Bands {
    b: [f32; HARMONICS],
    a1: [f32; HARMONICS],
    a2: [f32; HARMONICS],
    s1: [f32; HARMONICS],
    s2: [f32; HARMONICS],
    gain: [f32; HARMONICS],
}

impl Bands {
    pub fn clear(&mut self) {
        self.s1 = [0.0; HARMONICS];
        self.s2 = [0.0; HARMONICS];
    }

    /// For the next turn of the clock. `fresh`: a new note begins, and there
    /// is nothing left of the last one.
    pub fn follow(&mut self, table: &Fingers, key: f32, fs: f32, fresh: bool) {
        let w = TAU * hz(key) / fs;
        let (s1, c1) = w.sin_cos();
        let (mut s, mut c) = (s1, c1);
        let db = table.at(key);
        for h in 0..HARMONICS {
            // Half the width of a band, as an angle.
            let al = if s > 0.02 { (0.5 * WIDE * w).min(0.9) } else { 1.0 };
            let n = 1.0 / (1.0 + al);
            self.b[h] = al * n;
            self.a1[h] = -2.0 * c * n;
            self.a2[h] = (1.0 - al) * n;
            let to = if (h + 1) as f32 * w < 0.9 * std::f32::consts::PI { exp2(db[h] / 6.0206) - 1.0 } else { 0.0 };
            self.gain[h] = if fresh { to } else { self.gain[h] + 0.08 * (to - self.gain[h]) };
            (s, c) = (s * c1 + c * s1, c * c1 - s * s1);
        }
        if fresh {
            self.clear();
        }
    }

    pub fn run(&mut self, x: &mut [f32; FINE]) {
        let me = *self;
        let (mut s1, mut s2) = (me.s1, me.s2);
        for x in x.iter_mut() {
            let mut add = 0.0;
            for h in 0..HARMONICS {
                let y = me.b[h] * *x + s1[h];
                s1[h] = s2[h] - me.a1[h] * y;
                s2[h] = -me.b[h] * *x - me.a2[h] * y;
                add += me.gain[h] * y;
            }
            *x += add;
        }
        (self.s1, self.s2) = (s1, s2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each harmonic comes out as the table has it, give or take what its
    /// neighbours' bands add: with twenty decibels between two of them that
    /// is some.
    #[test]
    fn harmonics_come_out_as_the_table_says() {
        let fs = 96_000.0;
        for (table, first) in [(&ALTO, 50.0f32), (&TENOR, 45.0)] {
            let f = Fingers { first, rows: table };
            let mut off = 0.0f32;
            let mut n = 0.0f32;
            for i in (0..NOTES).step_by(3) {
                let key = first + i as f32;
                for h in 0..HARMONICS {
                    let mut b = Bands::default();
                    b.follow(&f, key, fs, true);
                    let w = TAU * hz(key) * (h + 1) as f32 / fs;
                    let mut top = 0.0f32;
                    for t in 0..300 {
                        let mut x: [f32; FINE] = std::array::from_fn(|k| (w * (t * FINE + k) as f32).sin());
                        b.run(&mut x);
                        if t > 200 {
                            top = x.iter().fold(top, |m, x| m.max(x.abs()));
                        }
                    }
                    off += (20.0 * top.log10() - table[i.min(NOTES - 1)][h]).abs();
                    n += 1.0;
                }
            }
            assert!(off / n < 3.0, "{:.2} dB off", off / n);
        }
    }
}
