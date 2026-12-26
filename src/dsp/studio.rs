//! What a horn section goes through before anybody hears it on a record: a
//! room, one microphone, a desk with valves in it and a tape.
//!
//! The room is a box. Its first reflections come from the mirror images of
//! the players in its walls (Allen and Berkley 1979), what follows from eight
//! delay lines that feed each other without gaining or losing anything
//! (Jot 1991), except what the walls take.

use super::four::F4;
use super::rng::Rng;
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Place {
    /// A wooden room with curtains, twelve paces long.
    Studio = 0,
    /// A dance hall.
    Hall = 1,
    /// Out of doors, between a wall and a zinc fence.
    Yard = 2,
}

/// A box, how long it rings, and what its walls do.
#[derive(Clone, Copy)]
struct Shape {
    size: [f32; 3],
    /// Time to fall by 60 dB, s, in the middle and how much of that is left
    /// at the top.
    decay: f32,
    /// What a wall sends back, and up to where, Hz.
    wall: f32,
    dull: f32,
    /// Players from the microphone, m.
    far: f32,
    /// How loud the first reflections and the rest are.
    early: f32,
    late: f32,
}

const SHAPES: [Shape; 3] = [
    Shape { size: [7.8, 5.6, 3.1], decay: 0.72, wall: 0.72, dull: 3600.0, far: 1.5, early: 1.25, late: 0.58 },
    Shape { size: [23.0, 14.5, 5.8], decay: 1.35, wall: 0.80, dull: 2900.0, far: 4.0, early: 1.6, late: 1.25 },
    Shape { size: [19.0, 11.0, 60.0], decay: 0.24, wall: 0.82, dull: 5200.0, far: 3.0, early: 1.5, late: 0.35 },
];

/// First reflections kept, for each side of the band and each ear.
const TAPS: usize = 11;
const LINES: usize = 8;
const C: f32 = 345.0;

#[derive(Clone, Copy, Default)]
struct Tap {
    delay: usize,
    gain: f32,
}

/// The images of one player in the walls, nearest first, as heard at `mic`.
fn images(s: &Shape, from: [f32; 3], mic: [f32; 3], fs: f32) -> [Tap; TAPS] {
    let mut found = [(f32::MAX, 0.0f32); 64];
    let mut n = 0;
    for i in 0..5usize.pow(3) {
        let o = [i % 5, i / 5 % 5, i / 25].map(|x| x as i32 - 2);
        let walls: i32 = o.iter().map(|x| x.abs()).sum();
        if walls == 0 || walls > 3 || n == found.len() {
            continue;
        }
        let at: [f32; 3] = std::array::from_fn(|k| if o[k] % 2 == 0 { from[k] + o[k] as f32 * s.size[k] } else { (o[k] + 1) as f32 * s.size[k] - from[k] });
        let d = (0..3).map(|k| (at[k] - mic[k]).powi(2)).sum::<f32>().sqrt();
        found[n] = (d, s.wall.powi(walls) / d);
        n += 1;
    }
    found[..n].sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let near = (0..3).map(|k| (from[k] - mic[k]).powi(2)).sum::<f32>().sqrt();
    std::array::from_fn(|i| {
        let (d, g) = found[i];
        // Every other wall is a curtain, or a window: it does not matter
        // which, as long as they are not all alike.
        let sign = if i % 3 == 2 { -1.0 } else { 1.0 };
        Tap { delay: ((d - near).max(0.3) / C * fs) as usize, gain: sign * g * near * s.early * 0.55 }
    })
}

const LONG: usize = 1 << 14;

struct Room {
    fs: f32,
    /// What the players send, left and right.
    past: Vec<[f32; 2]>,
    at: usize,
    /// `[side][ear]`
    taps: [[[Tap; TAPS]; 2]; 2],
    soft: [f32; 2],
    dull: f32,
    lines: [Vec<f32>; LINES],
    len: [usize; LINES],
    pos: [usize; LINES],
    keep: [f32; LINES],
    low: [f32; LINES],
    rumble: [f32; LINES],
    late: f32,
}

impl Room {
    fn new(place: Place, fs: f32) -> Self {
        let mut r = Self {
            fs,
            past: vec![[0.0; 2]; LONG],
            at: 0,
            taps: [[[Tap::default(); TAPS]; 2]; 2],
            soft: [0.0; 2],
            dull: 0.0,
            lines: std::array::from_fn(|_| vec![0.0; LONG]),
            len: [1; LINES],
            pos: [0; LINES],
            keep: [0.0; LINES],
            low: [0.0; LINES],
            rumble: [0.0; LINES],
            late: 0.0,
        };
        r.build(place);
        r
    }

    /// Another room. Nothing is allocated: there was room for the largest.
    fn build(&mut self, place: Place) {
        let s = &SHAPES[place as usize];
        let [x, y, z] = s.size;
        let ear = z.min(3.2) * 0.47;
        let mics = [[x * 0.42, y * 0.47 - 0.12, ear], [x * 0.42, y * 0.47 + 0.12, ear]];
        let who = [[x * 0.42 + s.far, y * 0.47 - 0.45 * s.far, ear - 0.15], [x * 0.42 + 0.93 * s.far, y * 0.47 + 0.55 * s.far, ear - 0.1]];
        self.taps = std::array::from_fn(|side| std::array::from_fn(|k| images(s, who[side], mics[k], self.fs)));
        self.dull = 1.0 - (-TAU * s.dull / self.fs).exp();
        self.late = s.late;
        // Lines as long as the ways between the walls, and none a multiple of
        // another.
        let mean = 4.0 * x * y * z.min(6.0) / (2.0 * (x * y + y * z.min(6.0) + x * z.min(6.0)));
        for (i, r) in [0.79, 0.93, 1.07, 1.22, 1.39, 1.58, 1.81, 2.05].iter().enumerate() {
            let n = (1.35 * r * mean / C * self.fs) as usize;
            let n = (n.clamp(32, LONG - 1)..).find(|n| (3..).step_by(2).take_while(|d| d * d <= *n).all(|d| n % d != 0) && n % 2 == 1).unwrap_or(n);
            self.len[i] = n.min(LONG - 1);
            self.keep[i] = 10f32.powf(-3.0 * self.len[i] as f32 / (self.fs * s.decay));
        }
        self.clear();
    }

    fn clear(&mut self) {
        self.past.fill([0.0; 2]);
        self.soft = [0.0; 2];
        for l in &mut self.lines {
            l.fill(0.0);
        }
        self.low = [0.0; LINES];
        self.rumble = [0.0; LINES];
    }

    #[inline]
    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        self.at = (self.at + 1) & (LONG - 1);
        self.past[self.at] = x;
        let mut first = [0.0f32; 2];
        for (side, ears) in self.taps.iter().enumerate() {
            for (ear, taps) in ears.iter().enumerate() {
                for t in taps {
                    first[ear] += t.gain * self.past[(self.at + LONG - t.delay) & (LONG - 1)][side];
                }
            }
        }
        for (s, f) in self.soft.iter_mut().zip(first) {
            *s += self.dull * (f - *s);
        }
        let mut y = [0.0f32; LINES];
        let mut sum = 0.0;
        for i in 0..LINES {
            let v = self.lines[i][self.pos[i]];
            self.low[i] += self.dull * (v - self.low[i]);
            self.rumble[i] += 0.012 * (self.low[i] - self.rumble[i]);
            y[i] = (self.low[i] - self.rumble[i]) * self.keep[i];
            sum += y[i];
        }
        let mean = sum * (2.0 / LINES as f32);
        let input = [self.soft[0], self.soft[1], -self.soft[1], self.soft[0], self.soft[1], -self.soft[0], self.soft[0], -self.soft[1]];
        for i in 0..LINES {
            self.lines[i][self.pos[i]] = y[i] - mean + 0.36 * input[i];
            self.pos[i] += 1;
            if self.pos[i] >= self.len[i] {
                self.pos[i] = 0;
            }
        }
        let l = y[0] - y[2] + y[4] - y[6];
        let r = y[1] - y[3] + y[5] - y[7];
        [self.soft[0] + self.late * l, self.soft[1] + self.late * r]
    }
}

/// Two poles, two zeros, two channels.
#[derive(Clone, Copy, Default)]
struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    s: [[f32; 2]; 2],
}

impl Biquad {
    fn set(&mut self, b: [f32; 3], a: [f32; 3]) {
        self.b = b.map(|x| x / a[0]);
        self.a = [a[1] / a[0], a[2] / a[0]];
    }

    fn peak(&mut self, hz: f32, q: f32, db: f32, fs: f32) {
        let (g, w) = (10f32.powf(db / 40.0), TAU * hz.min(0.45 * fs) / fs);
        let al = w.sin() / (2.0 * q);
        let c = -2.0 * w.cos();
        self.set([1.0 + al * g, c, 1.0 - al * g], [1.0 + al / g, c, 1.0 - al / g]);
    }

    fn high_pass(&mut self, hz: f32, q: f32, fs: f32) {
        let w = TAU * hz / fs;
        let (al, c) = (w.sin() / (2.0 * q), w.cos());
        self.set([0.5 * (1.0 + c), -1.0 - c, 0.5 * (1.0 + c)], [1.0 + al, -2.0 * c, 1.0 - al]);
    }

    fn low_pass(&mut self, hz: f32, q: f32, fs: f32) {
        let w = TAU * hz.min(0.46 * fs) / fs;
        let (al, c) = (w.sin() / (2.0 * q), w.cos());
        self.set([0.5 * (1.0 - c), 1.0 - c, 0.5 * (1.0 - c)], [1.0 + al, -2.0 * c, 1.0 - al]);
    }

    #[inline(always)]
    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|k| {
            let y = self.b[0] * x[k] + self.s[k][0];
            self.s[k][0] = self.b[1] * x[k] - self.a[0] * y + self.s[k][1];
            self.s[k][1] = self.b[2] * x[k] - self.a[1] * y;
            y
        })
    }
}

/// The microphone and the desk, as one curve: found by comparing the section
/// with recordings of the time (docs/ACOUSTICS.md, §8).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tone {
    pub cut: f32,
    /// Hz, Q, dB.
    pub bands: [[f32; 3]; 4],
    /// Where a tape of the time stops, Hz, new and worn.
    pub top: [f32; 2],
    /// How hard the valves and the tape are driven.
    pub drive: f32,
    pub tape: f32,
    pub squeeze: f32,
    /// Where the leveller begins.
    pub level: f32,
}

impl Tone {
    pub const RECORD: Self = Self { cut: 78.0, bands: [[190.0, 0.8, 0.8], [350.0, 0.9, -1.0], [1150.0, 0.9, 0.0], [3400.0, 0.9, 7.5]], top: [15_000.0, 5100.0], drive: 0.7, tape: 0.7, squeeze: 0.8, level: 0.09 };
}

impl Default for Tone {
    fn default() -> Self {
        Self::RECORD
    }
}

/// Mean delay of the tape's crooked path, s.
const PATH: f32 = 0.001;

/// Valves, a leveller, a tape that does not run quite straight.
struct Tape {
    path: Vec<[f32; 2]>,
    at: usize,
    turn: [f32; 3],
    scrape: f32,
    rng: Rng,
    /// Treble is recorded louder than it comes, and played back softer.
    before: [f32; 2],
    after: [f32; 2],
    env: f32,
    gain: f32,
}

/// Bends the way iron does: straight for long, then not at all.
#[inline(always)]
fn bend(x: f32) -> f32 {
    x / (1.0 + x * x).sqrt()
}

impl Tape {
    fn new() -> Self {
        Self { path: vec![[0.0; 2]; 1024], at: 0, turn: [0.0, 0.3, 0.7], scrape: 0.0, rng: Rng::new(1964), before: [0.0; 2], after: [0.0; 2], env: 0.0, gain: 1.0 }
    }

    fn clear(&mut self) {
        self.path.fill([0.0; 2]);
        self.before = [0.0; 2];
        self.after = [0.0; 2];
        self.env = 0.0;
        self.gain = 1.0;
    }
}

/// Everything after the horns.
pub struct Studio {
    fs: f32,
    room: Room,
    place: Place,
    /// 1 as long as the door is shut; nobody hears one room turn into
    /// another.
    door: f32,
    eq: [Biquad; 5],
    top: [Biquad; 2],
    tape: Tape,
    tone: Tone,
    age: f32,
    aged: f32,
}

impl Studio {
    pub fn new(fs: f64) -> Self {
        let fs = fs as f32;
        let mut s = Self { fs, room: Room::new(Place::Studio, fs), place: Place::Studio, door: 1.0, eq: [Biquad::default(); 5], top: [Biquad::default(); 2], tape: Tape::new(), tone: Tone::RECORD, age: 0.5, aged: -1.0 };
        s.tune(&Tone::RECORD);
        s
    }

    /// Delay of the tape, samples.
    pub fn latency(&self) -> u32 {
        (PATH * self.fs).round() as u32
    }

    pub fn tune(&mut self, t: &Tone) {
        self.tone = *t;
        self.eq[0].high_pass(t.cut, 0.7, self.fs);
        for (b, [hz, q, db]) in self.eq[1..].iter_mut().zip(t.bands) {
            b.peak(hz, q, db, self.fs);
        }
        self.aged = -1.0;
    }

    pub fn clear(&mut self) {
        self.room.clear();
        self.tape.clear();
        for b in self.eq.iter_mut().chain(&mut self.top) {
            b.s = [[0.0; 2]; 2];
        }
    }

    /// `x`: the horns, left and right; `room`: 0 … 1; `age`: from a machine
    /// of today to a record that has been to every dance.
    pub fn run(&mut self, x: &[F4], out: [&mut [f32]; 2], place: Place, room: f32, age: f32) {
        let [l, r] = out;
        let fs = self.fs;
        self.age += 0.1 * (age - self.age);
        if (self.age - self.aged).abs() > 0.002 {
            self.aged = self.age;
            let [new, old] = self.tone.top;
            let top = new * (old / new).powf(self.age);
            self.top[0].low_pass(top, 0.54, fs);
            self.top[1].low_pass(1.12 * top, 1.31, fs);
        }
        let t = &self.tone;
        let age = self.age;
        // Hot enough to hear, and nowhere near what a guitar does.
        let hot = t.drive * (0.25 + 1.1 * age);
        let bias = 0.16;
        let zero = bend(bias);
        let slope = (1.0 + bias * bias).powf(1.5);
        let print = t.tape * (0.2 + 1.2 * age);
        let lift = 1.0 - (-TAU * 3200.0 / fs).exp();
        let back = 1.0 - (-TAU * 3200.0 / 2.2 / fs).exp();
        let wow = [0.55, 1.8, 7.3].map(|hz| hz / fs);
        let deep = [0.00011, 0.000045, 0.000009].map(|s| s * fs * age * age * 1.6);
        let squeeze = 0.85 * t.squeeze;
        let threshold = t.level;
        // What it takes away from a full section it gives back to everybody.
        let back_up = (0.16 / threshold).max(1.0).powf(squeeze);
        let (attack, release) = (1.0 - (-1.0 / (0.005 * fs)).exp(), 1.0 - (-1.0 / (0.16 * fs)).exp());
        let detect = 1.0 - (-1.0 / (0.006 * fs)).exp();
        let shut = 1.0 / (0.030 * fs);
        for (i, x) in x.iter().enumerate() {
            let [dl, dr, sl, sr] = x.array();
            // The room.
            if self.place != place {
                self.door -= shut;
                if self.door <= 0.0 {
                    self.door = 0.0;
                    self.place = place;
                    self.room.build(place);
                }
            } else {
                self.door = (self.door + shut).min(1.0);
            }
            let wet = self.room.run([sl, sr]);
            let g = room * self.door;
            // Further from the microphone there is less of the horn itself.
            let near = 1.0 - 0.45 * room * room;
            let mut y = [near * dl + g * wet[0], near * dr + g * wet[1]];
            for b in &mut self.eq {
                y = b.run(y);
            }
            // The valves lean to one side.
            y = y.map(|v| (bend(v * hot + bias) - zero) * slope / hot);
            // One hand for both channels.
            let power = 0.5 * (y[0] * y[0] + y[1] * y[1]);
            self.tape.env += detect * (power - self.tape.env);
            let level = (2.0 * self.tape.env).sqrt();
            let want = if level > threshold { (threshold / level).powf(squeeze) } else { 1.0 };
            self.tape.gain += if want < self.tape.gain { attack } else { release } * (want - self.tape.gain);
            y = y.map(|v| v * self.tape.gain * back_up);
            // The tape: treble first into the iron.
            for k in 0..2 {
                self.tape.before[k] += lift * (y[k] - self.tape.before[k]);
                let high = y[k] - self.tape.before[k];
                let printed = bend((y[k] + 1.2 * high) * print) / print;
                // And back: 1 / (1 + 1.2 · s/(s+w)).
                self.tape.after[k] += back * (printed - self.tape.after[k]);
                y[k] = printed / 2.2 + (1.2 / 2.2) * self.tape.after[k];
            }
            for b in &mut self.top {
                y = b.run(y);
            }
            // The path.
            self.tape.at = (self.tape.at + 1) & 1023;
            self.tape.path[self.tape.at] = y;
            let mut off = PATH * fs;
            for ((p, w), d) in self.tape.turn.iter_mut().zip(wow).zip(deep) {
                *p += w;
                *p -= p.floor();
                off += d * (TAU * *p).sin();
            }
            self.tape.scrape += 0.02 * (self.tape.rng.bipolar() - self.tape.scrape);
            off += 0.35 * age * self.tape.scrape;
            let whole = off as usize;
            let f = off - whole as f32;
            let read = |n: usize| self.tape.path[(self.tape.at + 1024 - n) & 1023];
            let (a, b, c, d) = (read(whole - 1), read(whole), read(whole + 1), read(whole + 2));
            let mixed: [f32; 2] = std::array::from_fn(|k| {
                // Four points, a cubic.
                let c1 = 0.5 * (c[k] - a[k]);
                let c2 = a[k] - 2.5 * b[k] + 2.0 * c[k] - 0.5 * d[k];
                let c3 = 0.5 * (d[k] - a[k]) + 1.5 * (b[k] - c[k]);
                ((c3 * f + c2) * f + c1) * f + b[k]
            });
            (l[i], r[i]) = (mixed[0], mixed[1]);
        }
    }
}
