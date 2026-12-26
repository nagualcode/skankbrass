//! Brass: lips against a cup, a tube, a bell.
//!
//! What happens in one horn, sample by sample (docs/ACOUSTICS.md, §2 to §5):
//!
//! ```text
//!  breath ─► lips ─► cup ─► throat ─┬──────────────► tube ───────► bell ─┐
//!              ▲       ▲            │   what comes back, a moment later  │
//!              └───────┴────────────◄────────────────────────────────────┘
//!                                   └─► the same wave, growing steeper all
//!                                       the way out ─► what leaves the bell
//! ```
//!
//! The lips are a spring that the breath pushes open. Nothing tells them to
//! buzz: they do, near the resonance of the tube that they are nearest to,
//! because of what comes back. The loud, torn sound of a trombone is not
//! theirs either; it is the front of the wave catching up with itself on the
//! way to the bell.
//!
//! [`Pack`] computes four horns side by side, at twice the band's rate.
//! Pressures are in kPa, openings in mm, flow as the pressure it would make
//! in an endless tube.

use super::four::F4;
use super::quick::exp;
use super::simd::Simd;
use crate::dispatch;
use std::f64::consts::TAU;

/// Samples at the horns' own rate in one turn of the clock.
pub const FINE: usize = 32;
pub const LANES: usize = 4;

/// Speed of sound at 28 °C, m/s.
pub const C: f64 = 348.0;

/// Most sections of two poles in a bell's answer, and in what it lets out.
const ECHO: usize = 8;
const OUTWARD: usize = 8;
/// Steps the outgoing wave takes on its way to the bell.
const STEPS: usize = 16;
/// The longest tube there and back, samples (a trombone in E, 96 kHz, and
/// room for a deep bend).
pub(super) const LONGEST: usize = 4096;

/// A resonance in the Laplace domain: pole and residue, real and imaginary
/// part of each (one of every conjugate pair), 1/s.
pub type Pole = [f64; 4];

/// A horn as built. Computed from its bore by tools/bore.py.
#[derive(Debug)]
pub struct HornSpec {
    pub name: &'static str,
    /// Characteristic impedance of the main tube, Pa·s/m³.
    pub zc: f64,
    /// Cup (compliance) and throat (inertance) against it, s; and what the
    /// throat costs.
    pub cup: f64,
    pub throat: f64,
    pub friction: f64,
    /// Main tube, m, with the slide in or the valves up, and its radius.
    pub tube: f64,
    pub radius: f64,
    /// Straight delay taken out of the bell's answer, s.
    pub ahead: f64,
    /// How much sooner a crest of 1 kPa arrives at the bell, s.
    pub steepen: f64,
    /// Above this short waves pass the throat as waves, Hz.
    pub short: f64,
    /// The bell's answer to a wave that comes in.
    pub echo: &'static [Pole],
    /// What it lets out: Pa at one metre for a wave of 1 kPa.
    pub outward: &'static [Pole],
    pub direct: f64,
    /// Resonances with nothing added to the tube, Hz.
    pub open: &'static [f64],
}

/// What one player does during one turn of the clock.
#[derive(Clone, Copy, Debug)]
pub struct Breath {
    /// Pressure in the mouth, kPa.
    pub pressure: f32,
    /// Resonance of the lips, Hz.
    pub lips: f32,
    /// Opening at rest, mm; how far 1 kPa pushes them, mm; how long they ring.
    pub rest: f32,
    pub give: f32,
    pub q: f32,
    /// Width of the opening, mm; 0 with the tongue in it.
    pub width: f32,
    /// Extra stiffness when shut.
    pub contact: f32,
    /// Tube added to the horn, m, and what a half-open valve loses.
    pub extra: f32,
    pub leak: f32,
    /// A voice in the throat: depth and pitch (Hz).
    pub growl: f32,
    pub voice: f32,
    /// Turbulence.
    pub air: f32,
    /// Steepening against the horn as built.
    pub edge: f32,
    /// How much of what is in the horn is let out. A tongue, or lips on
    /// their way to the next step of the ladder, cover up what happens
    /// behind them.
    pub open: f32,
}

impl Default for Breath {
    fn default() -> Self {
        Self { pressure: 0.0, lips: 200.0, rest: 0.3, give: 0.05, q: 7.0, width: 0.0, contact: 1.0, extra: 0.0, leak: 0.0, growl: 0.0, voice: 90.0, air: 0.0, edge: 1.0, open: 1.0 }
    }
}

/// The first moment of a note.
#[derive(Clone, Copy, Debug)]
pub struct Attack {
    pub hz: f32,
    /// Where the lips swing about, mm, how far, and how much earlier than
    /// the wave (rad).
    pub mean: f32,
    pub swing: f32,
    pub lag: f32,
    /// The wave that is already in the tube, kPa.
    pub wave: f32,
}

/// A bank of two-pole resonators, one per section and horn, as rotations:
/// exact at any rate for the poles it was given.
#[derive(Clone)]
pub(super) struct Bank<const N: usize> {
    turn: [[F4; 2]; N],
    tap: [[F4; 2]; N],
    state: [[F4; 2]; N],
    direct: F4,
}

impl<const N: usize> Bank<N> {
    pub fn new(of: [(&[Pole], f64); LANES], gain: f64, t: f64) -> Self {
        let mut turn = [[[0.0f32; LANES]; 2]; N];
        let mut tap = [[[0.0f32; LANES]; 2]; N];
        let mut direct = [0.0f32; LANES];
        const { assert!(N.is_multiple_of(4) && LONGEST.is_multiple_of(FINE), "four at a time") };
        for (l, (poles, d)) in of.iter().enumerate() {
            assert!(poles.len() <= N, "{} sections", poles.len());
            let mut d = d * gain;
            for (i, [pr, pi, cr, ci]) in poles.iter().enumerate() {
                let two = if *pi == 0.0 { 1.0 } else { 2.0 } * gain;
                // What it gives at 0 Hz: −c/p.
                let still = -two * (cr * pr + ci * pi) / (pr * pr + pi * pi);
                if pr * t < -4.0 {
                    // Far above hearing, it is that for everything below.
                    d += still;
                    continue;
                }
                let m = (pr * t).exp();
                let (zr, zi) = (m * (pi * t).cos(), m * (pi * t).sin());
                turn[i][0][l] = zr as f32;
                turn[i][1][l] = zi as f32;
                tap[i][0][l] = (two * t * cr) as f32;
                tap[i][1][l] = (-two * t * ci) as f32;
                // A sampled response is not the response: what it has too
                // much of at 0 Hz, c·t/(1 − eᵖᵗ) for −c/p, comes off again.
                // Without this a bell passes bass that it should not.
                let (ar, ai) = (1.0 - zr, -zi);
                d -= two * t * (cr * ar + ci * ai) / (ar * ar + ai * ai) - still;
            }
            direct[l] = d as f32;
        }
        let f = |x: [[[f32; LANES]; 2]; N]| x.map(|p| p.map(F4::new));
        Self { turn: f(turn), tap: f(tap), state: [[F4::default(); 2]; N], direct: F4::new(direct) }
    }

    #[inline(always)]
    pub fn block<const FMA: bool>(&mut self, x: &[F4; FINE]) -> [F4; FINE] {
        let mut y = *x;
        for y in &mut y {
            *y = self.direct * *y;
        }
        // Every sample of a resonance waits for the one before it: four of
        // them at a time, and the processor has something to do meanwhile.
        const M: usize = 4;
        let (turns, taps, states) = (self.turn.as_chunks::<M>().0, self.tap.as_chunks::<M>().0, self.state.as_chunks_mut::<M>().0);
        for ((turn, tap), state) in turns.iter().zip(taps).zip(states) {
            let mut s = *state;
            for i in 0..FINE {
                let mut sum = y[i];
                for k in 0..M {
                    let [re, im] = s[k];
                    let r = turn[k][1].nmad::<FMA>(im, turn[k][0].mad::<FMA>(re, x[i]));
                    let q = turn[k][1].mad::<FMA>(re, turn[k][0] * im);
                    s[k] = [r, q];
                    sum = tap[k][1].mad::<FMA>(q, tap[k][0].mad::<FMA>(r, sum));
                }
                y[i] = sum;
            }
            *state = s;
        }
        y
    }

    pub fn clear(&mut self) {
        self.state = [[F4::default(); 2]; N];
    }
}

/// Eight sections for one horn that has nobody next to it: they stand side by
/// side themselves.
pub(super) struct Solo {
    turn: [[F4; 2]; 2],
    tap: [[F4; 2]; 2],
    state: [[F4; 2]; 2],
    direct: F4,
}

impl Solo {
    pub fn new(poles: &[Pole], direct: f64, t: f64) -> Self {
        let b = Bank::<8>::new([(poles, direct), (&[], 0.0), (&[], 0.0), (&[], 0.0)], 1.0, t);
        let row = |of: &[[F4; 2]; 8], from: usize, part: usize| F4::new(std::array::from_fn(|i| of[from + i][part].array()[0]));
        let rows = |of: &[[F4; 2]; 8]| [0, 4].map(|from| [0, 1].map(|part| row(of, from, part)));
        Self { turn: rows(&b.turn), tap: rows(&b.tap), state: [[F4::default(); 2]; 2], direct: F4::splat(b.direct.array()[0]) }
    }

    /// `x` in place.
    pub fn run(&mut self, x: &mut [f32; FINE]) {
        let (turn, tap, mut s) = (self.turn, self.tap, self.state);
        for x in x.as_chunks_mut::<4>().0 {
            let mut sums = [F4::default(); 4];
            for (x, sum) in x.iter().zip(&mut sums) {
                let x = F4::splat(*x);
                for k in 0..2 {
                    let [re, im] = s[k];
                    let r = turn[k][1].nmad::<false>(im, turn[k][0].mad::<false>(re, x));
                    let q = turn[k][1].mad::<false>(re, turn[k][0] * im);
                    s[k] = [r, q];
                    *sum = tap[k][1].mad::<false>(q, tap[k][0].mad::<false>(r, *sum));
                }
            }
            let [a, b, c, d] = F4::turned(sums);
            *x = self.direct.mad::<false>(F4::new(*x), (a + b) + (c + d)).array();
        }
        self.state = s;
    }

    pub fn clear(&mut self) {
        self.state = [[F4::default(); 2]; 2];
    }
}

/// The past of one wave.
#[derive(Clone)]
pub(super) struct Past {
    buf: Box<[f32; LONGEST]>,
    at: usize,
}

impl Past {
    pub fn new() -> Self {
        Self { buf: vec![0.0; LONGEST].into_boxed_slice().try_into().expect("length"), at: 0 }
    }

    pub fn clear(&mut self) {
        self.buf.fill(0.0);
    }

    pub fn write(&mut self, x: &[f32; FINE]) {
        // Always in one piece: turns are a power of two long, and so is this.
        self.buf[self.at..self.at + FINE].copy_from_slice(x);
        self.at = (self.at + FINE) & (LONGEST - 1);
    }

    /// The next [`FINE`] samples as they were `d` ago, `d` moving by `step`
    /// a sample. Straight lines between samples: nothing above 3 kHz comes
    /// back from a bell.
    #[inline]
    pub fn read(&self, d: f32, step: f32) -> [f32; FINE] {
        let k = d as usize;
        if k == (d + step * (FINE - 1) as f32) as usize {
            // A tube nobody moves, or not by a whole sample: most of them,
            // most of the time.
            let j = (self.at + LONGEST - 1 - k) & (LONGEST - 1);
            if j + FINE < LONGEST {
                let x: &[f32; FINE + 1] = self.buf[j..j + FINE + 1].try_into().expect("in one piece");
                return std::array::from_fn(|i| {
                    let f = d + step * i as f32 - k as f32;
                    x[i + 1] + f * (x[i] - x[i + 1])
                });
            }
        }
        std::array::from_fn(|i| {
            let d = d + step * i as f32;
            let k = d as usize;
            let f = d - k as f32;
            let j = self.at + LONGEST + i - k;
            let (a, b) = (self.buf[j & (LONGEST - 1)], self.buf[(j - 1) & (LONGEST - 1)]);
            a + f * (b - a)
        })
    }
}

/// What the picture and the ear want to know about one horn.
#[derive(Clone, Copy, Default, Debug)]
pub struct Buzz {
    /// Samples since the lips last went up through their mean, that mean,
    /// and where they were.
    since: f32,
    mean: f32,
    was: f32,
    /// Length of the last few swings together, samples, and how many.
    span: f32,
    swings: u32,
}

impl Buzz {
    /// Pitch over the last swings, Hz; forgets them.
    pub fn take(&mut self, least: u32, fs: f32) -> Option<f32> {
        if self.swings < least {
            return None;
        }
        let f = self.swings as f32 * fs / self.span;
        self.span = 0.0;
        self.swings = 0;
        Some(f)
    }

    pub fn forget(&mut self) {
        self.span = 0.0;
        self.swings = 0;
        self.since = 0.0;
    }

    pub fn listen(&mut self, h: &[f32; FINE], k: f32) {
        for h in h {
            self.mean += k * (h - self.mean);
            let x = h - self.mean;
            self.since += 1.0;
            if self.was < 0.0 && x >= 0.0 {
                let part = x / (x - self.was + 1e-12);
                self.span += self.since - part;
                self.swings += 1;
                self.since = part;
            }
            self.was = x;
        }
    }

    /// The same for four at a time, who seldom have something to say.
    #[inline(always)]
    fn listen_all<const FMA: bool>(all: &mut [Self; LANES], h: &[F4; FINE], k: F4) {
        let (mut mean, mut was) = ([0.0f32; LANES], [0.0f32; LANES]);
        for (l, b) in all.iter().enumerate() {
            mean[l] = b.mean;
            was[l] = b.was;
        }
        let (mut mean, mut was) = (F4::new(mean), F4::new(was));
        for (i, h) in h.iter().enumerate() {
            mean = k.mad::<FMA>(*h - mean, mean);
            let x = *h - mean;
            let up = x.rises(was);
            if up != 0 {
                let (before, after) = (was.array(), x.array());
                for (l, b) in all.iter_mut().enumerate().filter(|(l, _)| up >> l & 1 == 1) {
                    let part = after[l] / (after[l] - before[l] + 1e-12);
                    let gone = (i + 1) as f32;
                    b.span += b.since + gone - part;
                    b.swings += 1;
                    b.since = part - gone;
                }
            }
            was = x;
        }
        let (mean, was) = (mean.array(), was.array());
        for (l, b) in all.iter_mut().enumerate() {
            b.since += FINE as f32;
            b.mean = mean[l];
            b.was = was[l];
        }
    }
}

/// A die thrown `n` times ahead: what to multiply by, and what to add.
const AHEAD: [[u32; 2]; FINE * LANES] = {
    let mut t = [[1u32, 0u32]; FINE * LANES];
    let (mut a, mut c, mut i) = (1u32, 0u32, 0);
    while i < FINE * LANES {
        a = a.wrapping_mul(1_664_525);
        c = c.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        t[i] = [a, c];
        i += 1;
    }
    t
};

/// Noise for everybody, −1 … 1.
#[inline(always)]
fn throws(dice: &mut u32) -> [[f32; LANES]; FINE] {
    let mut out = [[0.0f32; LANES]; FINE];
    let d = *dice;
    for (o, [a, c]) in out.as_flattened_mut().iter_mut().zip(&AHEAD) {
        *o = (d.wrapping_mul(*a).wrapping_add(*c) >> 8) as i32 as f32 * (1.0 / 8_388_608.0) - 1.0;
    }
    let [a, c] = AHEAD[FINE * LANES - 1];
    *dice = d.wrapping_mul(a).wrapping_add(c);
    out
}

/// The controls of four horns, as numbers for the loop.
#[derive(Clone, Copy, Default)]
struct Drive {
    p: F4,
    w2: F4,
    ring: F4,
    rest: F4,
    give: F4,
    width: F4,
    contact: F4,
    air: F4,
    growl: F4,
    edge: F4,
    keep: F4,
    shelf: F4,
    open: F4,
}

const FIELDS: usize = 13;

impl Drive {
    fn from(x: [[f32; LANES]; FIELDS]) -> Self {
        let f = |i: usize| F4::new(x[i]);
        Self { p: f(0), w2: f(1), ring: f(2), rest: f(3), give: f(4), width: f(5), contact: f(6), air: f(7), growl: f(8), edge: f(9), keep: f(10), shelf: f(11), open: f(12) }
    }
}

pub struct Pack {
    simd: Simd,
    /// Where the losses of the tube bend; how quickly the ear finds the
    /// middle of the lips' swing.
    under: F4,
    settle: f32,
    pub spec: [&'static HornSpec; LANES],
    fs: f64,
    now: [Breath; LANES],
    /// The slide on its way, samples there and back.
    delay: [f32; LANES],
    fresh: [bool; LANES],
    /// Notes that begin with the next turn.
    begins: [bool; LANES],
    /// How open each horn is, on its way to what was asked for: a corner in
    /// that is a tick.
    gate: [F4; 2],
    gentle: F4,
    past: [Past; LANES],
    low: F4,
    echo: Bank<ECHO>,
    outward: Bank<OUTWARD>,
    // Lips, cup, throat.
    h: F4,
    v: F4,
    cup: F4,
    flow: F4,
    lead: [F4; 2],
    steps: [[F4; 2]; STEPS],
    phase: [f32; LANES],
    dice: u32,
    hiss: F4,
    // What never changes.
    kl: F4,
    kc: F4,
    kd: F4,
    kv: F4,
    friction: F4,
    first: F4,
    second: F4,
    area: [f32; LANES],
    loss: [f32; LANES],
    steepen: [f32; LANES],
    pub buzz: [Buzz; LANES],
    /// Loudest thing that left each bell in the last turn, Pa.
    pub loud: [f32; LANES],
}

/// Corner of the shelf that a longer tube puts in the way of the treble.
const SHELF_HZ: f64 = 300.0;

/// The same loops twice, see [`super::simd`].
#[inline(always)]
fn turn_by<const FMA: bool>(p: &mut Pack, to: &[Breath; LANES], out: &mut [[f32; FINE]; LANES]) {
    p.run_by::<FMA>(to, out);
}

dispatch! {
    fn turn(p: &mut Pack, to: &[Breath; LANES], out: &mut [[f32; FINE]; LANES]) = turn_by
}

impl Pack {
    pub fn new(spec: [&'static HornSpec; LANES], fs: f64, seed: u32) -> Self {
        let t = 1.0 / fs;
        let each = |f: &dyn Fn(&HornSpec) -> f64| -> [f32; LANES] { std::array::from_fn(|l| f(spec[l]) as f32) };
        let kl = each(&|s| t / s.throat);
        let wa = |s: &HornSpec| TAU * s.short;
        let mut p = Self {
            simd: Simd::detect(),
            spec,
            fs,
            under: F4::splat((1.0 - (-TAU * SHELF_HZ * t).exp()) as f32),
            settle: 1.0 - (-1.0 / (0.02 * fs as f32)).exp(),
            now: [Breath::default(); LANES],
            delay: [1000.0; LANES],
            fresh: [true; LANES],
            begins: [false; LANES],
            gate: [F4::default(); 2],
            gentle: F4::splat((1.0 - (-t / 0.0002).exp()) as f32),
            past: std::array::from_fn(|_| Past::new()),
            low: F4::default(),
            echo: Bank::new(spec.map(|s| (s.echo, 0.0)), 1.0, t),
            outward: Bank::new(spec.map(|s| (s.outward, s.direct)), 1.0, t),
            h: F4::default(),
            v: F4::default(),
            cup: F4::default(),
            flow: F4::default(),
            lead: [F4::default(); 2],
            steps: [[F4::default(); 2]; STEPS],
            phase: [0.0; LANES],
            dice: seed | 1,
            hiss: F4::default(),
            kl: F4::new(kl),
            kc: F4::new(each(&|s| t / s.cup)),
            kd: F4::new(std::array::from_fn(|l| (1.0 / (1.0 + f64::from(kl[l]) * (1.0 + spec[l].friction))) as f32)),
            kv: F4::splat((1.0 - (-TAU * 9000.0 * t).exp()) as f32),
            friction: F4::new(each(&|s| s.friction)),
            first: F4::new(each(&|s| 2.0 / (wa(s) * s.throat))),
            second: F4::new(each(&|s| 1.0 / (wa(s) * wa(s) * s.throat * s.cup))),
            // From an opening in mm² and √kPa to a flow in kPa.
            area: each(&|s| s.zc * 1e-6 * (2.0f64 / 1.17).sqrt() * 1000f64.sqrt() / 1000.0),
            loss: each(&|s| 2.0 * 1.466 * (TAU / C * 4.4e-8).sqrt() / (2f64.sqrt() * s.radius)),
            steepen: each(&|s| s.steepen * fs / STEPS as f64),
            buzz: [Buzz::default(); LANES],
            loud: [0.0; LANES],
        };
        p.clear();
        p
    }

    pub fn rate(&self) -> f64 {
        self.fs
    }

    pub fn clear(&mut self) {
        let z = F4::default();
        for p in &mut self.past {
            p.clear();
        }
        self.echo.clear();
        self.outward.clear();
        [self.low, self.h, self.v, self.cup, self.flow, self.hiss] = [z; 6];
        self.lead = [z; 2];
        self.steps = [[z; 2]; STEPS];
        self.fresh = [true; LANES];
        self.now = [Breath::default(); LANES];
        self.buzz = [Buzz::default(); LANES];
        self.loud = [0.0; LANES];
    }

    /// A tongue lets go of lips that know the note: they are already
    /// swinging, and the air in the horn with them. `slur`: they take the
    /// next step of the ladder in the middle of a breath, and what is
    /// already on its way out of the bell goes on.
    pub fn start(&mut self, lane: usize, a: &Attack, slur: bool) {
        let w = TAU as f32 * a.hz / self.fs as f32;
        let mut v = self.v.array();
        let mut h = self.h.array();
        // Closed, and on their way open.
        h[lane] = a.mean;
        v[lane] = a.swing * w;
        self.v = F4::new(v);
        self.h = F4::new(h);
        // Nothing of the last note is left on this side of the bell.
        let none = |x: &mut F4| {
            let mut a = x.array();
            a[lane] = 0.0;
            *x = F4::new(a);
        };
        [&mut self.cup, &mut self.flow, &mut self.low].into_iter().for_each(none);
        self.lead.iter_mut().for_each(none);
        self.echo.state.iter_mut().flatten().for_each(none);
        self.begins[lane] = true;
        self.buzz[lane].mean = a.mean;
        self.buzz[lane].was = 0.0;
        self.buzz[lane].forget();
        // The wave that the lips are `lag` ahead of. Where it is about to
        // leave the bell it begins softly, and so does what comes back: a
        // wall of air would be heard as a tick.
        let from = -std::f32::consts::FRAC_PI_2 - a.lag;
        let soft = (0.2 / a.hz).max(0.0015) * self.fs as f32;
        let edge = |n: usize| {
            let u = (n as f32 / soft).min(1.0);
            u * u * (3.0 - 2.0 * u)
        };
        let ago = |n: usize| a.wave * (from - w * n as f32).cos();
        let there = self.delay[lane] as usize;
        let p = &mut self.past[lane];
        for n in 1..=LONGEST {
            let x = &mut p.buf[(p.at + LONGEST - n) & (LONGEST - 1)];
            let u = edge(there.saturating_sub(n));
            *x = ago(n) * u + if slur { *x * (1.0 - u) } else { 0.0 };
        }
    }

    /// Where the tube stands now, for one that is about to be blown.
    pub fn place(&mut self, lane: usize, extra: f32) {
        self.delay[lane] = self.samples(lane, extra);
    }

    fn samples(&self, lane: usize, extra: f32) -> f32 {
        let s = self.spec[lane];
        ((2.0 * (s.tube + f64::from(extra)) / C + s.ahead) * self.fs) as f32
    }

    /// The numbers of the loop for what the players do.
    fn drive(&self, b: &[Breath; LANES]) -> Drive {
        let t = 1.0 / self.fs as f32;
        let mut x = [[0.0f32; LANES]; FIELDS];
        for l in 0..LANES {
            let b = &b[l];
            // Per sample; the lips move in mm per sample.
            let w = std::f32::consts::TAU * b.lips.clamp(8.0, 4000.0) * t;
            let extra = b.extra.max(0.0);
            // What a longer tube loses, there and back, at 60 Hz and above.
            let (lo, hi) = (exp(-self.loss[l] * 60f32.sqrt() * extra), exp(-self.loss[l] * 1200f32.sqrt() * extra));
            let keep = lo * (1.0 - b.leak);
            let row = [b.pressure, w * w, 1.0 / (1.0 + w / b.q.max(0.5)), b.rest, b.give, b.width * self.area[l], b.contact, b.air, b.growl, b.edge * self.steepen[l], keep, (lo - hi) * (1.0 - b.leak), b.open];
            for (x, v) in x.iter_mut().zip(row) {
                x[l] = v;
            }
        }
        Drive::from(x)
    }

    /// One turn of the clock: [`FINE`] samples of each horn, Pa at a metre.
    pub fn run(&mut self, to: &[Breath; LANES], out: &mut [[f32; FINE]; LANES]) {
        turn(self.simd, self, to, out);
    }

    #[inline(always)]
    fn run_by<const FMA: bool>(&mut self, to: &[Breath; LANES], out: &mut [[f32; FINE]; LANES]) {
        for l in 0..LANES {
            if std::mem::take(&mut self.fresh[l]) {
                self.now[l] = to[l];
                self.delay[l] = self.samples(l, to[l].extra);
            }
            if std::mem::take(&mut self.begins[l]) {
                self.now[l].open = 0.0;
                for g in &mut self.gate {
                    let mut x = g.array();
                    x[l] = 0.0;
                    *g = F4::new(x);
                }
            }
        }
        let (a, b) = (self.drive(&self.now), self.drive(to));
        let back = self.back::<FMA>(to, &a, &b);
        let (mouth, leaving) = self.lips::<FMA>(&a, &b, &back, to);
        let mut rows = [[0.0f32; FINE]; LANES];
        F4::unravel(&mouth, &mut rows);
        for (past, x) in self.past.iter_mut().zip(&rows) {
            past.write(x);
        }
        let front = self.steepen::<FMA>(leaving, &a, &b);
        let y = self.outward.block::<FMA>(&front);
        let mut loud = F4::default();
        for y in &y {
            loud = loud.max(y.abs());
        }
        F4::unravel(&y, out);
        self.loud = loud.array();
        self.now = *to;
    }

    /// What comes back up the tube to the throat.
    #[inline(always)]
    fn back<const FMA: bool>(&mut self, to: &[Breath; LANES], a: &Drive, b: &Drive) -> [F4; FINE] {
        let mut rows = [[0.0f32; FINE]; LANES];
        for l in 0..LANES {
            let want = self.samples(l, to[l].extra);
            let off = want - self.delay[l];
            // A thousandth of a sample is a hundredth of a cent.
            let step = if off.abs() < 1e-3 { 0.0 } else { (off / FINE as f32).clamp(-0.6, 0.6) };
            let d = self.delay[l].clamp(FINE as f32 + 2.0, (LONGEST - FINE - 4) as f32);
            rows[l] = self.past[l].read(d, step);
            self.delay[l] = d + step * FINE as f32;
        }
        let (dk, ds) = ((b.keep - a.keep) * F4::splat(1.0 / FINE as f32), (b.shelf - a.shelf) * F4::splat(1.0 / FINE as f32));
        let (mut keep, mut shelf) = (a.keep, a.shelf);
        let rows = F4::weave(&rows);
        let k = self.under;
        let mut x = [F4::default(); FINE];
        let mut low = self.low;
        for (i, y) in x.iter_mut().enumerate() {
            let x = rows[i];
            low = k.mad::<FMA>(x - low, low);
            keep += dk;
            shelf += ds;
            *y = shelf.nmad::<FMA>(x - low, x * keep);
        }
        self.low = low;
        self.echo.block::<FMA>(&x)
    }

    /// Breath, lips, cup and throat. Returns the wave that goes down the
    /// tube, and the same with what the throat lets through as waves.
    #[inline(always)]
    fn lips<const FMA: bool>(&mut self, a: &Drive, b: &Drive, back: &[F4; FINE], to: &[Breath; LANES]) -> ([F4; FINE], [F4; FINE]) {
        const PER: f32 = 1.0 / FINE as f32;
        let one = F4::splat(1.0);
        let kk = self.kl * self.kd;
        let half_kc = F4::splat(0.5) * self.kc;
        let dull = F4::splat(0.4);
        let zero = F4::default();
        let per = F4::splat(PER);
        let step = |x: F4, y: F4| (y - x) * per;
        let mut d = *a;
        let s = Drive {
            p: step(a.p, b.p),
            w2: step(a.w2, b.w2),
            ring: step(a.ring, b.ring),
            rest: step(a.rest, b.rest),
            give: step(a.give, b.give),
            width: step(a.width, b.width),
            contact: zero,
            air: zero,
            growl: step(a.growl, b.growl),
            edge: zero,
            keep: zero,
            shelf: zero,
            open: zero,
        };
        let voice = F4::new(std::array::from_fn(|l| to[l].voice / self.fs as f32));
        let mut ph = F4::new(self.phase);
        let (mut h, mut v, mut cup, mut flow, mut lead, mut hiss) = (self.h, self.v, self.cup, self.flow, self.lead, self.hiss);
        let mut down = [zero; FINE];
        let mut leaving = [zero; FINE];
        let mut seen = [zero; FINE];
        let thrown = throws(&mut self.dice);
        let growls = to.iter().chain(&self.now).any(|b| b.growl > 0.0);
        for i in 0..FINE {
            d.p += s.p;
            d.w2 += s.w2;
            d.ring += s.ring;
            d.rest += s.rest;
            d.give += s.give;
            d.width += s.width;
            let mut p = d.p;
            if growls {
                // Vocal folds: open for a little over half of the time, and
                // quicker to close than to open.
                d.growl += s.growl;
                ph += voice;
                ph = ph - one.where_negative(one - ph);
                let open = (ph * F4::splat(1.7)).min(one);
                let folds = open * open * (one - open) * F4::splat(6.75);
                p = p * (one - d.growl * (one - folds));
            }
            // Turbulence in the gap.
            hiss = dull.mad::<FMA>(F4::new(thrown[i]) - hiss, hiss);
            let inn = back[i];
            let twice = inn + inn;
            // Each sample waits for the last one, by way of the cup and by
            // way of the lips. Whatever does not have to be on those two
            // ways is worked out beside them.
            let gap = d.width * h.max(zero);
            let half_kg = half_kc * gap;
            let blown = gap * d.air.mad::<FMA>(hiss, one);
            // Lips: a spring, stiffer when they meet.
            let shut = one + d.contact.where_negative(h);
            let stiff = d.w2 * d.ring;
            let free = stiff.mad::<FMA>(h.nmad::<FMA>(shut, d.rest), v * d.ring);
            let pushed = stiff * d.give;
            // Throat.
            flow = kk.mad::<FMA>(cup, kk.nmad::<FMA>(twice, flow * self.kd));
            // A jet through the gap, solved with the cup it fills.
            let push = self.kc.mad::<FMA>(flow, p - cup);
            let rest = self.kc.nmad::<FMA>(flow, cup);
            let root = half_kg.mad::<FMA>(half_kg, push.abs()).sqrt() - half_kg;
            let toward = root.signed(push);
            let across = root * toward;
            cup = (self.kc * blown).mad::<FMA>(toward, rest);
            v = pushed.mad::<FMA>(across, free);
            h = pushed.mad::<FMA>(across, h + free);
            let jet = blown * toward;
            let wave = flow + inn;
            down[i] = wave;
            seen[i] = h;
            let e = self.second.mad::<FMA>(jet - flow, self.first * self.friction.nmad::<FMA>(flow, cup - flow - twice));
            lead[0] = self.kv.mad::<FMA>(e - lead[0], lead[0]);
            lead[1] = self.kv.mad::<FMA>(lead[0] - lead[1], lead[1]);
            leaving[i] = wave + lead[1];
        }
        [self.h, self.v, self.cup, self.flow, self.hiss] = [h, v, cup, flow, hiss];
        self.lead = lead;
        self.phase = ph.array();
        Buzz::listen_all::<FMA>(&mut self.buzz, &seen, F4::splat(self.settle));
        (down, leaving)
    }

    /// The crests of a loud wave run ahead of its troughs. Each step moves
    /// every sample by as much as it is high (Lax and Wendroff), and lets
    /// the walls take a little of the edge off.
    #[inline(always)]
    fn steepen<const FMA: bool>(&mut self, mut x: [F4; FINE], a: &Drive, b: &Drive) -> [F4; FINE] {
        const WALLS: f32 = 1.0 / STEPS as f32;
        let (half, less, two, wall) = (F4::splat(0.5), F4::splat(-0.5), F4::splat(2.0), F4::splat(0.5 * WALLS));
        let mid = (a.edge + b.edge) * F4::splat(0.25);
        let step = (b.open - a.open) * F4::splat(1.0 / FINE as f32);
        let mut open = a.open;
        let [mut g, mut gate] = self.gate;
        for x in &mut x {
            open += step;
            g = self.gentle.mad::<FMA>(open - g, g);
            gate = self.gentle.mad::<FMA>(g - gate, gate);
            *x = *x * gate;
        }
        self.gate = [g, gate];
        // Two steps at a time: half as many trips to memory.
        const M: usize = 2;
        for steps in self.steps.as_chunks_mut::<M>().0 {
            let mut g = *steps;
            for x in &mut x {
                let mut now = *x;
                for g in &mut g {
                    let [p, q] = *g;
                    // Half of how far this one moves, against a sample.
                    let d = (mid * p).min(half).max(less);
                    let bend = two.nmad::<FMA>(p, now + q);
                    let y = d.mad::<FMA>(d + d, wall).mad::<FMA>(bend, d.mad::<FMA>(now - q, p));
                    *g = [now, p];
                    now = y;
                }
                *x = now;
            }
            *steps = g;
        }
        x
    }

    /// The wave that has just gone down the tube and where the lips are now
    /// (for the workbench).
    pub fn inside(&self, lane: usize) -> [f32; 2] {
        let p = &self.past[lane];
        [p.buf[(p.at + LONGEST - 1) & (LONGEST - 1)], self.h.array()[lane]]
    }

    /// Everything about one horn at rest.
    pub fn still(&self, lane: usize) -> bool {
        self.loud[lane] < 2e-4 && self.now[lane].pressure <= 0.0
    }
}
