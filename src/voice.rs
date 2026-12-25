//! A forced, lossy waveguide. The periodic driver uses measured harmonic
//! magnitudes. The tube and pressure-controlled valve supply the memory.
use crate::{arrange::Part, dsp::Controls};
use std::f32::consts::TAU;

const WAVES: &[u8; 4 * 49 * 3 * 512 * 2] = include_bytes!("profiles.bin");

#[inline]
fn wave(start: usize, phase: f32) -> f32 {
    let x = phase * 512.;
    let i = x as usize;
    let at = |k: usize| {
        let a = start + 2 * (k & 511);
        i16::from_le_bytes([WAVES[a], WAVES[a + 1]]) as f32
    };
    let a = at(i);
    (a + (at(i + 1) - a) * (x - i as f32)) * (1. / 4095.)
}

pub fn random(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed as i32 as f32 / 2147483648.
}

#[derive(Default)]
pub struct Voice {
    pub part: Part,
    pub down: bool,
    pub live: bool,
    bore: Vec<f32>,
    pos: usize,
    seat: usize,
    base: usize,
    seed: u32,
    hz: f32,
    phase: f32,
    time: f32,
    wait: u32,
    pressure: f32,
    velocity: f32,
    attack: f32,
    release: f32,
    fall: f32,
    drift: f32,
    offset: f32,
    scoop: f32,
    vibrato: f32,
    speed: f32,
    air: f32,
    slow: f32,
    loss: f32,
    damping: f32,
    highpass: f32,
    dc: f32,
    hiss: f32,
    low: f32,
    // Lip/reed displacement and velocity in the normalized valve model.
    opening: f32,
    motion: f32,
    stiffness: f32,
    tongue: f32,
    tongue_decay: f32,
    dt: f32,
    chop: bool,
}

impl Voice {
    pub fn new(sr: f32, seat: usize) -> Self {
        let pole = |hz: f32| 1. - (-TAU * hz / sr).exp();
        Self {
            seat,
            dt: 1. / sr,
            bore: vec![0.; (sr / 32.).ceil() as usize + 4],
            damping: pole([4600., 6200., 7600., 9100.][seat]),
            highpass: pole([54., 80., 105., 125.][seat]),
            air: pole([3800., 5700., 6800., 5300.][seat]),
            slow: pole(1150.),
            tongue_decay: (-1. / (0.032 * sr)).exp(),
            ..Default::default()
        }
    }

    pub fn start(&mut self, part: Part, c: &Controls, mut seed: u32) {
        self.bore.fill(0.);
        let i = self.seat;
        self.part = part;
        self.down = true;
        self.live = true;
        self.hz = 440. * ((part.pitch as f32 - 69.) / 12.).exp2();
        self.base = (i * 49 + (part.pitch - 36) as usize) * 3072;
        self.time = 0.;
        self.phase = 0.5 + 0.49 * random(&mut seed);
        self.wait =
            ((1. + random(&mut seed)) * [0.010, 0.007, 0.006, 0.003][i] * c.loose / self.dt) as u32;
        self.velocity = part.velocity as f32 / 127.;
        self.chop = c.style == 1;
        let rise = if c.style == 2 {
            0.115
        } else {
            [0.010, 0.008, 0.007, 0.006][i] * (1.48 - self.velocity * 0.8)
        };
        self.attack = 1. - (-self.dt / rise).exp();
        self.release = 1. - (-self.dt / (0.021 + 0.072 * c.fall)).exp();
        self.offset = ([-3., 2., -1., 4.][i] + 8. * random(&mut seed)) * c.loose;
        self.speed = [4.7, 5.1, 5.6, 5.3][i] + 0.36 * random(&mut seed);
        self.scoop = [105., 78., 53., 65.][i] * (1. + 0.23 * random(&mut seed));
        self.vibrato = random(&mut seed) * 3.;
        self.seed = seed;
        let reed = i == 1 || i == 2;
        self.stiffness = (TAU
            * self.dt
            * if reed {
                1550. + self.hz
            } else {
                self.hz * 1.15
            })
        .min(0.75);
        self.pressure = 0.;
        self.opening = 0.;
        self.motion = 0.;
        self.dc = 0.;
        self.hiss = 0.;
        self.low = 0.;
        self.loss = 0.;
        self.drift = 0.;
        self.fall = 0.;
        self.tongue = 1.;
    }

    pub fn stop(&mut self, fast: bool) {
        self.down = false;
        if fast || self.chop {
            self.release = 1. - (-self.dt / 0.008).exp();
        }
    }

    pub fn tick(&mut self, c: &Controls, bend: f32, wheel: f32, expression: f32) -> f32 {
        if !self.live {
            return 0.;
        }
        if self.wait > 0 {
            self.wait -= 1;
            return 0.;
        }
        let dt = self.dt;
        self.time += dt;
        if self.chop && self.down && self.time > 0.095 + 0.042 * self.velocity {
            self.stop(false);
        }
        let noise = random(&mut self.seed);
        // Do not carry a denormal attack weight through a long sustain.
        if self.tongue > 1e-9 {
            self.tongue *= self.tongue_decay;
        } else {
            self.tongue = 0.;
        }
        // Even a gate shorter than the ensemble window gets a tongue attack.
        if self.down || self.time < 0.016 {
            self.pressure += self.attack * (1. - self.pressure);
        } else {
            self.pressure *= 1. - self.release;
            self.fall = (self.fall + dt * 5.5).min(1.);
            if self.pressure < 0.00001 {
                self.live = false;
                return 0.;
            }
        }
        self.drift += dt * 27. * (noise - self.drift);
        self.vibrato += TAU * self.speed * dt;
        if self.vibrato > std::f32::consts::PI {
            self.vibrato -= TAU;
        }
        let v = self.vibrato;
        let sine = v * (1.2732395 - 0.40528473 * v.abs());
        let vibrato =
            sine * (wheel * 48. + (self.time * 4. - 0.35).clamp(0., 1.) * (4. + 7. * c.loose));
        let cents = bend + self.offset + c.loose * self.drift * 210. + vibrato
            - self.tongue * self.scoop * c.scoop
            - self.fall * self.fall * c.fall * 510.;
        // Third order pitch ratio, updated continuously through scoops and falls.
        let x = cents * 0.00057762265;
        let step = self.hz * dt * (1. + x * (1. + x * (0.5 + x * 0.16666667)));
        self.phase += step;
        if self.phase >= 1. {
            self.phase -= 1.;
        }

        let breath = self.pressure * (0.9 + 0.1 * self.tongue);
        let drive = (0.78 * self.velocity + c.heat * 0.84 - 0.46
            + 0.23 * wheel
            + 0.32 * (expression - 1.)
            + 0.18 * vibrato / 50.)
            .clamp(0., 1.)
            * breath;
        let soft = wave(self.base, self.phase);
        let loud = wave(self.base + 1024, self.phase);

        let steady = soft + (loud - soft) * drive;
        let voiced = if self.tongue > 0. {
            steady + (wave(self.base + 2048, self.phase) - steady) * self.tongue
        } else {
            steady
        };
        self.hiss += self.air * (noise - self.hiss);
        self.low += self.slow * (self.hiss - self.low);
        let reed = self.seat == 1 || self.seat == 2;
        let turbulence =
            (self.hiss - self.low) * c.air * (if reed { 0.33 } else { 0.17 } + 1.3 * self.tongue);

        // Delay includes the phase lag of the single-pole bell reflection.
        let delay = (step.recip() - (1. - self.damping) / self.damping)
            .clamp(2., (self.bore.len() - 2) as f32);
        let k = delay as usize;
        let r = if self.pos >= k {
            self.pos - k
        } else {
            self.bore.len() + self.pos - k
        };
        let prev = if r == 0 { self.bore.len() - 1 } else { r - 1 };
        let reflected = self.bore[r] + (self.bore[prev] - self.bore[r]) * (delay - k as f32);
        self.loss += self.damping * (reflected - self.loss);

        // Damped mass-spring valve. A reed closes with pressure, a lip opens.
        let dp = breath * (0.48 + 0.48 * self.velocity) - 0.24 * self.loss;
        let target = if reed {
            1. - 0.78 * dp
        } else {
            0.17 + 0.73 * dp
        };
        self.motion += self.stiffness * (target - self.opening - 0.8 * self.motion);
        self.opening += self.stiffness * self.motion;
        let aperture = self.opening.clamp(0., 1.);
        let flow = aperture * dp / (0.25 + dp.abs()).sqrt();
        let reflection = 0.56 - 0.25 * aperture;
        let incident = (voiced + turbulence) * (0.93 + 0.12 * aperture) + 0.42 * flow;
        let pressure = reflection * self.loss + (1. - reflection) * incident;
        self.bore[self.pos] = pressure;
        self.pos += 1;
        if self.pos == self.bore.len() {
            self.pos = 0;
        }
        self.dc += self.highpass * (pressure - self.dc);
        let bell = pressure - self.dc;
        let gain = [1.08, 0.97, 0.86, 0.91][self.seat];
        bell * breath
            * (0.15 + 0.85 * self.velocity)
            * gain
            * (1. + 0.32 * self.tongue + 0.16 * self.drift)
    }
}
