//! The whole section: who sits where, what the studio does to it, the last
//! fader.
//!
//! Everything goes round once every [`TURN`] samples of the section's own
//! rate (44.1 or 48 kHz): the players make up their minds, the horns run at
//! twice that rate, four lines are mixed (left and right as they reach the
//! microphone, left and right as they fill the room) and halved. What the
//! host asks for is taken from the last turn, so its block sizes make no
//! difference to the sound.

use super::arrange::SEATS;
use super::band::{Band, LOOK, Rules};
use super::four::F4;
use super::horn::FINE;
use super::player::{Live, Mood, Style};
use super::studio::{Place, Studio, Tone};
use super::upsample::Upsampler;

/// Samples of the section in one turn.
pub const TURN: usize = FINE / 2;
/// Full scale, Pa at one metre from everybody.
const FULL: f32 = 15.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    pub rules: Rules,
    pub style: Style,
    /// Of each seat.
    pub level: [f32; SEATS],
    pub place: Place,
    pub room: f32,
    /// From a machine of today to a worn record.
    pub age: f32,
    /// From one microphone to the whole width of the room.
    pub width: f32,
    pub gain: f32,
    pub tone: Tone,
    pub balance: [f32; SEATS],
}

/// How the horns stand around the microphone when every fader is in the
/// middle (docs/ACOUSTICS.md, §8).
pub const BALANCE: [f32; SEATS] = [1.25, 0.95, 1.50, 1.75, 1.10, 0.30, 0.24];
/// −1 left … 1 right, at full width.
const PLACES: [f32; SEATS] = [0.30, 0.62, 0.05, -0.28, -0.62, 0.72, -0.78];

impl Default for Settings {
    fn default() -> Self {
        Self { rules: Rules::default(), style: Style::default(), level: [1.0; SEATS], place: Place::Studio, room: 0.35, age: 0.5, width: 0.5, gain: 1.0, tone: Tone::RECORD, balance: BALANCE }
    }
}

/// Nothing on the panel jumps: this much of the way in every turn.
const WALK: f32 = 0.02;

/// Taps of the filter that halves the rate, and its middle.
const TAPS: usize = 47;
const MID: usize = TAPS / 2;

/// Four lines at twice the rate in, four at the section's out.
struct Half {
    h: [f32; MID.div_ceil(2)],
    past: [F4; TAPS - 1 + FINE],
}

impl Half {
    fn new() -> Self {
        let mut h = [0.0; MID.div_ceil(2)];
        let mut sum = 0.0;
        for (j, h) in h.iter_mut().enumerate() {
            // Distance from the middle: odd, or the tap would be zero.
            let t = (MID - 2 * j) as f64;
            let x = std::f64::consts::PI * t / (MID + 1) as f64;
            let window = 0.358_75 + 0.488_29 * x.cos() + 0.141_28 * (2.0 * x).cos() + 0.011_68 * (3.0 * x).cos();
            let sinc = (std::f64::consts::FRAC_PI_2 * t).sin() / (std::f64::consts::PI * t);
            *h = (sinc * window) as f32;
            sum += 2.0 * sinc * window;
        }
        // Unity at the bottom, whatever the window took.
        h.iter_mut().for_each(|h| *h *= (0.5 / sum) as f32);
        Self { h, past: [F4::default(); TAPS - 1 + FINE] }
    }

    fn block(&mut self, x: &[F4; FINE]) -> [F4; TURN] {
        self.past[TAPS - 1..].copy_from_slice(x);
        let half = F4::splat(0.5);
        let y = std::array::from_fn(|m| {
            let p = &self.past[2 * m + 1..2 * m + 1 + TAPS];
            let mut y = p[MID] * half;
            for (j, h) in self.h.iter().enumerate() {
                y += F4::splat(*h) * (p[2 * j] + p[TAPS - 1 - 2 * j]);
            }
            y
        });
        self.past.copy_within(FINE.., 0);
        y
    }

    fn clear(&mut self) {
        self.past = [F4::default(); TAPS - 1 + FINE];
    }
}

/// What the picture is drawn from.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Shown {
    /// Loudest of each horn, Pa at a metre, and its key (0: silent).
    pub horns: [f32; SEATS],
    pub notes: [f32; SEATS],
}

pub struct Engine {
    host: f64,
    /// The section's rate.
    fs: f32,
    over: usize,
    up: Upsampler,
    pub band: Band,
    pub live: Live,
    set: Settings,
    fresh: bool,
    /// Of each horn to left and right, on its way.
    stands: [[f32; 2]; SEATS],
    half: Half,
    studio: Studio,
    room: f32,
    width: f32,
    gain: f32,
    mood: Mood,
    /// Channel volume and expression.
    volume: f32,
    // The last turn, and how much of it the host has had.
    out: [[f32; TURN]; 2],
    used: usize,
    quiet: usize,
    /// Samples of silence that have gone to the upsampler.
    still: usize,
    asleep: bool,
    pub shown: Shown,
}

impl Engine {
    pub fn new(host: f64) -> Self {
        let host = if host.is_finite() { host.clamp(16_000.0, 400_000.0) } else { 48_000.0 };
        let over = Upsampler::factor(host);
        let fs = host / over as f64;
        Self {
            host,
            fs: fs as f32,
            over,
            up: Upsampler::new(over),
            band: Band::new(fs, 7),
            live: Live::default(),
            set: Settings::default(),
            fresh: true,
            stands: [[0.0; 2]; SEATS],
            half: Half::new(),
            studio: Studio::new(fs),
            room: 0.35,
            width: 0.5,
            gain: 1.0,
            mood: Mood::default(),
            volume: 1.0,
            out: [[0.0; TURN]; 2],
            used: TURN,
            quiet: 0,
            still: 0,
            asleep: true,
            shown: Shown::default(),
        }
    }

    pub fn host_rate(&self) -> f64 {
        self.host
    }

    /// A turn, the look at the chord, the filters, and what the tape takes.
    pub fn latency(&self) -> u32 {
        let own = TURN as u32 + (f64::from(LOOK) * f64::from(self.fs)).round() as u32 + (MID / 2) as u32 + self.studio.latency();
        own * self.over as u32 + self.up.latency()
    }

    /// Longest that anything rings, samples of the host.
    pub fn tail(&self) -> u32 {
        (2.5 * self.host) as u32
    }

    pub fn settings(&self) -> &Settings {
        &self.set
    }

    pub fn set(&mut self, s: &Settings) {
        if s.tone != self.set.tone || self.fresh {
            self.studio.tune(&s.tone);
        }
        self.set = *s;
        if self.fresh || self.asleep {
            // There is nobody to hear it.
            self.mood.set(&s.style);
            (self.room, self.width, self.gain) = (s.room, s.width, s.gain * self.volume);
            for seat in 0..SEATS {
                self.stands[seat] = self.stand(seat);
            }
            self.fresh = false;
        }
    }

    /// Where a seat is on its way to: left and right.
    fn stand(&self, seat: usize) -> [f32; 2] {
        let s = &self.set;
        let pan = PLACES[seat] * self.width.clamp(0.0, 1.0);
        let g = s.level[seat] * s.balance[seat] / FULL;
        // Equal power, unity in the middle.
        let a = (1.0 + pan) * std::f32::consts::FRAC_PI_4;
        [g * std::f32::consts::SQRT_2 * a.cos(), g * std::f32::consts::SQRT_2 * a.sin()]
    }

    pub fn note_on(&mut self, key: u8, velocity: u8) {
        self.band.note_on(key, velocity);
    }

    pub fn note_off(&mut self, key: u8) {
        self.band.note_off(key);
    }

    /// 0 … 1.
    pub fn control(&mut self, cc: u8, v: f32) {
        match cc {
            1 => self.live.wheel = v,
            2 | 11 => self.live.breath = v,
            7 if v.is_finite() => self.volume = v.clamp(0.0, 1.0).powi(2),
            64 => self.band.pedal(v >= 0.5),
            120 => self.panic(),
            121 => {
                self.live = Live::default();
                self.volume = 1.0;
                self.band.pedal(false);
            }
            123..=127 => self.band.all_off(),
            _ => {}
        }
    }

    pub fn panic(&mut self) {
        self.band.silence();
        self.studio.clear();
        self.half.clear();
        self.up.clear();
        self.out = [[0.0; TURN]; 2];
        self.asleep = true;
        self.shown = Shown::default();
    }

    pub fn is_asleep(&self) -> bool {
        self.asleep && self.band.is_idle()
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        if self.over == 1 {
            self.take(l, r);
            return;
        }
        const PIECE: usize = 256;
        for (l, r) in l.chunks_mut(PIECE).zip(r.chunks_mut(PIECE)) {
            let (mut a, mut b) = ([0.0f32; PIECE], [0.0f32; PIECE]);
            let n = self.up.needed(l.len());
            self.take(&mut a[..n], &mut b[..n]);
            // Nothing in, and nothing left inside: nothing out.
            let silent = a[..n].iter().chain(&b[..n]).all(|x| *x == 0.0);
            self.still = if silent { self.still.saturating_add(n) } else { 0 };
            if self.still > Upsampler::REACH + n {
                l.fill(0.0);
                r.fill(0.0);
                self.up.skip(l.len());
                continue;
            }
            self.up.run([&a[..n], &b[..n]], [&mut *l, &mut *r]);
            // What lies between the samples can still go past the ceiling.
            for x in l.iter_mut().chain(r.iter_mut()) {
                *x = x.clamp(-0.999, 0.999);
            }
        }
    }

    /// Samples of the section, from the last turn as long as there are any.
    fn take(&mut self, l: &mut [f32], r: &mut [f32]) {
        let mut done = 0;
        while done < l.len() {
            if self.used == TURN {
                self.turn();
                self.used = 0;
            }
            let n = (TURN - self.used).min(l.len() - done);
            l[done..done + n].copy_from_slice(&self.out[0][self.used..self.used + n]);
            r[done..done + n].copy_from_slice(&self.out[1][self.used..self.used + n]);
            self.used += n;
            done += n;
        }
    }

    fn turn(&mut self) {
        if self.is_asleep() {
            self.out = [[0.0; TURN]; 2];
            return;
        }
        let dt = TURN as f32 / self.fs;
        let style = self.mood.follow(&self.set.style, dt);
        self.room += WALK * (self.set.room - self.room);
        self.width += WALK * (self.set.width - self.width);
        let mut horns = [[0.0f32; FINE]; SEATS];
        let heard = self.band.run(&self.set.rules, &style, &self.live.sane(), &mut horns);
        let mut bus = [F4::default(); FINE];
        const PER: f32 = 1.0 / FINE as f32;
        for seat in 0..SEATS {
            let to = self.stand(seat);
            let from = self.stands[seat];
            let now: [f32; 2] = std::array::from_fn(|k| from[k] + 2.0 * WALK * (to[k] - from[k]));
            self.stands[seat] = now;
            if !heard[seat] {
                continue;
            }
            // Into the room everybody blows the same way, wherever they sit.
            let a = F4::new([from[0], from[1], from[0], from[1]]);
            let step = F4::new([(now[0] - from[0]) * PER, (now[1] - from[1]) * PER, (now[0] - from[0]) * PER, (now[1] - from[1]) * PER]);
            let mut g = a;
            for (b, x) in bus.iter_mut().zip(&horns[seat]) {
                g += step;
                *b += g * F4::splat(*x);
            }
        }
        let lines = self.half.block(&bus);
        let [mut l, mut r] = [[0.0f32; TURN]; 2];
        self.studio.run(&lines, [&mut l, &mut r], self.set.place, self.room, self.set.age);
        // The two ears of the room move together with the players: at no
        // width at all there is one microphone.
        let side = (self.width * 1.6).min(1.0);
        let to = self.set.gain * self.volume;
        let step = WALK * (to - self.gain) / TURN as f32;
        let mut top = 0.0f32;
        for i in 0..TURN {
            self.gain += step;
            let (m, s) = (0.5 * (l[i] + r[i]), 0.5 * side * (l[i] - r[i]));
            self.out[0][i] = ceiling(self.gain * (m + s));
            self.out[1][i] = ceiling(self.gain * (m - s));
            top = top.max(m.abs()).max(s.abs());
        }
        let loud = self.band.loud();
        for seat in 0..SEATS {
            self.shown.horns[seat] = if heard[seat] { loud[seat] } else { 0.0 };
            self.shown.notes[seat] = self.band.heard(seat).unwrap_or(0.0);
        }
        self.asleep = false;
        if self.band.is_idle() && top < 3e-6 {
            self.quiet += TURN;
            if self.quiet as f32 > 0.1 * self.fs {
                self.studio.clear();
                self.half.clear();
                self.quiet = 0;
                self.asleep = true;
                self.shown = Shown::default();
            }
        } else {
            self.quiet = 0;
        }
    }
}

/// Straight up to −3 dBFS, then bends, never reaching 0.
#[inline]
pub fn ceiling(x: f32) -> f32 {
    const T: f32 = 0.708;
    let a = x.abs();
    if a <= T {
        return x;
    }
    let u = (a - T) / (1.0 - T);
    let y = T + (1.0 - T) * 0.985 * u / (1.0 + u.powi(3)).cbrt();
    y.copysign(x)
}
