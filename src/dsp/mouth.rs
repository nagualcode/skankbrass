//! What a player's mouth does for a note: how hard to blow, how tight to
//! hold the lips, which resonance of the horn to buzz on, how much tube to
//! add. The numbers were found by letting the model play the notes of
//! recorded players and comparing the harmonics (docs/ACOUSTICS.md, §2); the
//! tuning by letting it play every note and listening
//! (`secondbrass-render tune`).

use super::horn::{Attack, Breath, C, HornSpec};
use super::horns;
use super::quick::{exp, exp2, ln, log2, pow};
use super::tuning;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Horn {
    Trumpet = 0,
    Trombone = 1,
}

/// A trained mouth, for one kind of horn.
#[derive(Debug)]
pub struct Mouth {
    pub horn: Horn,
    pub spec: &'static HornSpec,
    /// Pitch the numbers below are for, Hz.
    pub at: f64,
    /// Opening at rest (mm), and how it closes towards the treble.
    pub rest: f64,
    pub rest_fall: f64,
    /// How far 1 kPa pushes the lips (mm), and how that falls with pitch.
    pub give: f64,
    pub give_fall: f64,
    pub q: f64,
    /// Width of the gap, mm.
    pub width: f64,
    /// Lips' own pitch against the note. From the key `alone` on the horn
    /// helps less and less, and over so many keys the lips come to know the
    /// note themselves, this well.
    pub lips: f64,
    pub alone: [f64; 3],
    /// Nobody plays the highest notes softly, or the lowest at full blast:
    /// keys from where on, and strength for each one further.
    pub soft: [f32; 2],
    pub loud: [f32; 2],
    /// Pressure for pp, mf and ff, kPa, and how it grows with pitch.
    pub blow: [f64; 3],
    pub blow_rise: f64,
    /// And how much more both ends of the range take.
    pub blow_bow: f64,
    pub contact: f64,
    /// A steady tone, for one to begin with: how far the lips swing against
    /// how far the breath holds them open; the wave in the tube against the
    /// breath, and by how much (rad) the lips are ahead of it. All with the
    /// logarithm of the pitch.
    pub swing: f64,
    pub wave: [f64; 2],
    pub lag: [f64; 3],
    /// How much wider the lips rest for each step in strength.
    pub wider: f64,
    pub edge: f64,
    /// Highest note (key number) played on each resonance.
    pub chart: &'static [(f32, u8)],
    /// Lowest and highest key it will play; the most tube it has, m.
    pub low: f32,
    pub high: f32,
    pub reach: f32,
}

pub fn hz(key: f32) -> f32 {
    440.0 * exp2((key - 69.0) / 12.0)
}

pub fn key_of(hz: f32) -> f32 {
    69.0 + 12.0 * log2(hz / 440.0)
}

/// Resonances of a B♭ trumpet and a tenor trombone, and
/// the keys (at concert pitch) they are used for.
const TRUMPET_CHART: &[(f32, u8)] = &[(58.5, 2), (65.5, 3), (70.5, 4), (74.5, 5), (77.5, 6), (80.5, 7), (82.5, 8), (84.5, 9), (86.5, 10), (99.0, 12)];
const TROMBONE_CHART: &[(f32, u8)] = &[(34.5, 1), (46.5, 2), (53.5, 3), (58.5, 4), (62.5, 5), (65.5, 6), (70.5, 8), (72.5, 9), (74.5, 10), (90.0, 12)];

pub static MOUTHS: [Mouth; 2] = [
    Mouth {
        horn: Horn::Trumpet,
        spec: &horns::TRUMPET,
        at: 466.0,
        rest: 0.093,
        rest_fall: 1.604,
        give: 0.05255,
        give_fall: 1.591,
        q: 10.1,
        width: 6.153,
        lips: 0.8412,
        alone: [82.5, 5.5, 0.97],
        soft: [83.5, 0.9],
        loud: [50.0, 0.28],
        blow: [4.308, 6.167, 9.636],
        blow_rise: 0.6994,
        blow_bow: -0.4045,
        contact: 1.438,
        swing: 2.4,
        wave: [0.44, -0.33],
        lag: [1.05, 0.52, 0.61],
        wider: 2.911,
        edge: 1.49,
        chart: TRUMPET_CHART,
        low: 50.0,
        high: 91.0,
        reach: 0.95,
    },
    Mouth {
        horn: Horn::Trombone,
        spec: &horns::TROMBONE,
        at: 233.0,
        rest: 0.2541,
        rest_fall: 0.6439,
        give: 0.2455,
        give_fall: 0.6508,
        q: 7.073,
        width: 9.85,
        lips: 0.8389,
        alone: [68.0, 8.5, 0.9],
        soft: [67.5, 0.27],
        loud: [28.0, 0.35],
        blow: [0.8236, 2.897, 4.94],
        blow_rise: 0.1181,
        blow_bow: -0.2096,
        contact: 0.3283,
        swing: 2.4,
        wave: [0.70, -0.27],
        lag: [0.70, 0.47, 0.61],
        wider: 2.101,
        edge: 0.7379,
        chart: TROMBONE_CHART,
        low: 33.0,
        high: 78.0,
        reach: 2.4,
    },
];

impl Mouth {
    pub fn of(h: Horn) -> &'static Self {
        &MOUTHS[h as usize]
    }

    fn aim(&self) -> tuning::Aim {
        match self.horn {
            Horn::Trumpet => tuning::TRUMPET,
            Horn::Trombone => tuning::TROMBONE,
        }
    }

    /// The resonance a key is normally played on.
    pub fn resonance(&self, key: f32) -> u8 {
        self.chart.iter().find(|(top, _)| key <= *top).or(self.chart.last()).map_or(4, |c| c.1)
    }

    /// Everything but the tube for a note of `f` Hz blown with strength `d`
    /// (0 pp, 1 mf, 2 ff, and on to 3).
    pub fn breath(&self, f: f32, d: f32) -> Breath {
        let r = ln(f / self.at as f32);
        let key = key_of(f);
        let least = (key - self.soft[0]).max(0.0) * self.soft[1];
        let most = (1.0 + (key - self.loud[0]).max(0.0) * self.loud[1]).min(3.5);
        let d = d.max(if least > 0.0 { least } else { -1.0 }).min(most);
        let [p0, p1, p2] = self.blow.map(|p| ln(p as f32));
        let hard = if d < 1.0 {
            p0 + (p1 - p0) * d
        } else if d < 2.0 {
            p1 + (p2 - p1) * (d - 1.0)
        } else {
            // Nobody has twice as much to give.
            p2 + (p2 - p1).max(0.25) * 0.75 * (d - 2.0)
        };
        // At full strength the horn is of some help a little longer.
        let late = (d - 2.0).clamp(0.0, 1.0);
        let [from, over, know] = self.alone.map(|x| x as f32);
        let high = pow(((key - from) / over).clamp(0.0, 1.0), 1.0 + late);
        let lips = self.lips as f32;
        Breath {
            pressure: exp(hard + self.blow_rise as f32 * r + self.blow_bow as f32 * r * r),
            lips: f * (lips + (know - lips) * high),
            rest: self.rest as f32 * exp(ln(self.wider as f32) * (d.clamp(-0.5, 2.6) - 1.0) - self.rest_fall as f32 * r),
            give: self.give as f32 * exp(-self.give_fall as f32 * r),
            q: self.q as f32,
            width: self.width as f32,
            contact: self.contact as f32,
            edge: self.edge as f32,
            ..Breath::default()
        }
    }

    /// How a note of `f` Hz with this breath begins when it is `share` there
    /// from the first moment.
    pub fn attack(&self, f: f32, b: &Breath, share: f32) -> Attack {
        let x = (f64::from(f) / self.at).ln();
        let open = b.rest + b.give * b.pressure;
        let [w0, w1] = self.wave;
        let [l0, l1, l2] = self.lag;
        Attack { hz: f, mean: 1.2 * open, swing: share * self.swing as f32 * open, lag: (l0 + l1 * x + l2 * x.max(0.0).powi(2)) as f32, wave: share * b.pressure * (w0 + w1 * x).max(0.05) as f32 }
    }

    /// Tube to add for resonance `n` to carry a note of `f` Hz.
    pub fn tube(&self, n: u8, f: f32, d: f32) -> f32 {
        self.tube_at(n, f * self.aim().at(key_of(f), d))
    }

    /// Tube that puts resonance `n` at `aim` Hz.
    pub fn tube_at(&self, n: u8, aim: f32) -> f32 {
        let open = self.spec.open[usize::from(n) - 1];
        (f64::from(n) * C * 0.5 * (1.0 / f64::from(aim) - 1.0 / open)) as f32
    }

    /// The other way round: what resonance `n` plays with so much tube.
    pub fn sounds(&self, n: u8, tube: f32, d: f32) -> f32 {
        let open = self.spec.open[usize::from(n) - 1];
        let aim = (1.0 / (f64::from(tube) * 2.0 / (f64::from(n) * C) + 1.0 / open)) as f32;
        (0..2).fold(aim, |f, _| aim / self.aim().at(key_of(f), d))
    }

    /// Whether a note bent to this key has left resonance `n` below: there is
    /// not that little tube.
    pub fn leaves(&self, n: u8, key: f32) -> bool {
        self.resonance(key) > n
    }

    /// Whether lips can be thrown from this resonance to the next. At the
    /// bottom that is a fifth or an octave away.
    pub fn shakes(&self, n: u8) -> bool {
        (3..self.spec.open.len()).contains(&usize::from(n))
    }

    /// The resonance to go on with while the pitch moves to `f`: the same as
    /// long as there is tube for it.
    pub fn follow(&self, n: u8, f: f32, d: f32) -> u8 {
        let mut n = n;
        for _ in 0..12 {
            let x = self.tube(n, f, d);
            if x < -0.12 && usize::from(n) < self.spec.open.len() {
                // Too high for this one even with nothing added.
                n += 1;
            } else if x > self.reach && n > 1 {
                n -= 1;
            } else {
                break;
            }
        }
        n
    }
}
