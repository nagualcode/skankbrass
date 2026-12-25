//! Hybrid acoustic-physical horn voice: 44.1 kHz CC0 acoustic driver,
//! Hirschberg-Gilbert nonlinear brass wave-steepening, asymmetric single-reed
//! harmonic excitation, DDSP-calibrated acoustic formant EQ, dynamic breath
//! bloom, and duration-gated Jamaican scoop, vibrato, legato, and fall-off.
use crate::{acoustic::Wind, arrange::Part, dsp::Controls};
use std::f32::consts::{PI, TAU};

pub fn random(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed as i32 as f32 / 2147483648.0
}

#[inline]
fn fast_sin(x: f32) -> f32 {
    // Smooth parabolic sine on [-PI, PI], zero branches, RT-fast.
    let y = x * (1.2732395 - 0.40528473 * x.abs());
    0.225 * (y * y.abs() - y) + y
}

/// Direct Form II Transposed biquad filter (zero allocations, stable 16-384 kHz).
#[derive(Clone, Copy, Default)]
pub(crate) struct Biq {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biq {
    pub(crate) fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub(crate) fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    fn from_coeffs(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Self {
        let inv = 1.0 / a0;
        Self {
            b0: b0 * inv,
            b1: b1 * inv,
            b2: b2 * inv,
            a1: a1 * inv,
            a2: a2 * inv,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub(crate) fn lowpass(sr: f32, hz: f32, q: f32) -> Self {
        let w = TAU * hz.clamp(20.0, sr * 0.44) / sr;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        Self::from_coeffs(
            (1.0 - c) * 0.5,
            1.0 - c,
            (1.0 - c) * 0.5,
            1.0 + alpha,
            -2.0 * c,
            1.0 - alpha,
        )
    }

    pub(crate) fn highpass(sr: f32, hz: f32, q: f32) -> Self {
        let w = TAU * hz.clamp(20.0, sr * 0.44) / sr;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        Self::from_coeffs(
            (1.0 + c) * 0.5,
            -(1.0 + c),
            (1.0 + c) * 0.5,
            1.0 + alpha,
            -2.0 * c,
            1.0 - alpha,
        )
    }

    pub(crate) fn peaking(sr: f32, hz: f32, q: f32, db: f32) -> Self {
        let a = 10.0f32.powf(db / 40.0);
        let w = TAU * hz.clamp(20.0, sr * 0.44) / sr;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        Self::from_coeffs(
            1.0 + alpha * a,
            -2.0 * c,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * c,
            1.0 - alpha / a,
        )
    }
}

#[derive(Default)]
pub struct Voice {
    pub part: Part,
    pub down: bool,
    pub live: bool,
    seat: usize,
    wind: Wind,

    // Dynamics, articulation, and timing
    dt: f32,
    sr_scale: f32,
    time: f32,
    held_time: f32,
    wait: u32,
    velocity: f32,
    emphasis: f32,
    length: f32,
    chop: bool,
    swell: bool,
    pressure: f32,
    attack: f32,
    release: f32,
    release_fast: bool,
    fall_time: f32,
    fall_hold: f32,
    fall_scale: f32,
    tongue: f32,
    tongue_decay: f32,

    // Pitch gestures (scoop, legato slide/slur, organic vibrato, drift)
    seed: u32,
    offset: f32,
    drift: f32,
    scoop: f32,
    scoop_env: f32,
    scoop_decay: f32,
    glide_cents: f32,
    glide_decay: f32,
    vibrato: f32,
    speed: f32,
    vib_delay: f32,
    growl_phase: f32,
    growl_hz: f32,

    // Physical nonlinear brassiness / reed excitation & DDSP-calibrated acoustic EQ
    nl_lp: Biq,
    bell_hp: Biq,
    prev_sq: f32,
    tone: f32,
    tone_pole: f32,
    body_eq: Biq,
    formant_eq: Biq,
    flare_eq: Biq,
    highpass: f32,
    dc: f32,
    air_pole: f32,
    slow_pole: f32,
    hiss: f32,
    low: f32,
}

impl Voice {
    pub fn new(sr: f32, seat: usize) -> Self {
        let pole = |hz: f32| 1.0 - (-TAU * hz.clamp(15.0, sr * 0.44) / sr).exp();
        // Per-seat acoustic calibration fit against 5 Demucs-separated Skatalites stems:
        // [0] Trombone (1950s Olds Super), [1] Tenor Sax, [2] Alto Sax, [3] Trumpet.
        let nl_cutoff = [3300.0, 3200.0, 3600.0, 4100.0][seat];
        let bell_fc = [760.0, 720.0, 960.0, 1450.0][seat];

        // Body EQ: warm chest punch for trombone/tenor; gentle boxiness cleanup for alto/trumpet.
        let body_hz = [185.0, 210.0, 330.0, 340.0][seat];
        let body_q = [0.85, 0.90, 1.35, 1.30][seat];
        let body_db = [4.6, 3.0, -2.0, -1.6][seat];

        // Horn/vocal-tract projection formant (moderate, woody, never nasal).
        let fmt_hz = [980.0, 1380.0, 1850.0, 2650.0][seat];
        let fmt_q = [1.05, 1.00, 1.10, 1.05][seat];
        let fmt_db = [2.2, 3.4, 2.2, 3.2][seat];

        // Focused brass flare / reed bite bell in the 3.0-5.5 kHz Skatalites sweet spot
        // (avoids boosting harsh >10 kHz hiss).
        let flare_hz = [3100.0, 3500.0, 3900.0, 4500.0][seat];
        let flare_q = [0.95, 0.95, 0.95, 0.88][seat];
        let flare_db = [3.6, 4.4, 3.5, 6.2][seat];

        let scoop_tau = [0.056, 0.044, 0.036, 0.028][seat];
        let glide_tau = [0.044, 0.020, 0.017, 0.014][seat];

        Self {
            seat,
            dt: 1.0 / sr,
            sr_scale: 44100.0 / sr,
            nl_lp: Biq::lowpass(sr, nl_cutoff, 0.707),
            bell_hp: Biq::highpass(sr, bell_fc, 0.707),
            tone_pole: pole([1850.0, 2150.0, 2450.0, 2850.0][seat]),
            body_eq: Biq::peaking(sr, body_hz, body_q, body_db),
            formant_eq: Biq::peaking(sr, fmt_hz, fmt_q, fmt_db),
            flare_eq: Biq::peaking(sr, flare_hz, flare_q, flare_db),
            highpass: pole([42.0, 68.0, 96.0, 125.0][seat]),
            air_pole: pole([4200.0, 6000.0, 7200.0, 5600.0][seat]),
            slow_pole: pole(1350.0),
            tongue_decay: (-1.0 / (0.030 * sr)).exp(),
            scoop_decay: (-1.0 / (scoop_tau * sr)).exp(),
            glide_decay: (-1.0 / (glide_tau * sr)).exp(),
            ..Default::default()
        }
    }

    pub fn start(&mut self, part: Part, c: &Controls, seed: u32, previous: usize) -> usize {
        self.start_inner(part, None, c, seed, previous)
    }

    pub fn start_legato(
        &mut self,
        part: Part,
        from_pitch: u8,
        c: &Controls,
        seed: u32,
        previous: usize,
    ) -> usize {
        self.start_inner(part, Some(from_pitch), c, seed, previous)
    }

    fn start_inner(
        &mut self,
        part: Part,
        legato_from: Option<u8>,
        c: &Controls,
        mut seed: u32,
        previous: usize,
    ) -> usize {
        let i = self.seat;
        let is_legato = legato_from.is_some();
        self.part = part;
        self.down = true;
        self.live = true;
        self.time = 0.0;
        self.held_time = 0.0;
        self.velocity = part.velocity as f32 / 127.0;
        self.emphasis = 1.0 + random(&mut seed) * 0.14 * c.loose;
        self.chop = c.style == 1;
        self.swell = c.style == 2;

        // Subtle Jamaican player pocket: trumpet leads slightly, trombone lays back.
        self.wait = if is_legato {
            0
        } else {
            ((1.0 + random(&mut seed)) * [0.011, 0.008, 0.007, 0.004][i] * c.loose / self.dt) as u32
        };

        // Crisp ska offbeat stab length (95..155 ms).
        self.length = 0.095 + 0.044 * self.velocity + random(&mut seed) * 0.032 * c.loose;

        // Choose acoustic dynamic layer matching velocity + Heat.
        let drive = (0.72 * self.velocity + 0.78 * c.heat - 0.34).clamp(0.0, 1.0);
        self.wind.trigger(
            i, part.pitch, drive, self.chop, is_legato, self.dt, previous,
        );

        // Recorded tongues carry real acoustic attacks; soften gate on legato/swell.
        let rise = if self.swell {
            0.122
        } else if is_legato {
            0.016
        } else {
            0.0022
        };
        self.attack = 1.0 - (-self.dt / rise).exp();

        let fall_amt = ((c.fall - 0.14) / 0.86).clamp(0.0, 1.0);
        let rel_tau = (0.026 + 0.038 * fall_amt) * (1.0 + random(&mut seed) * 0.25 * c.loose);
        self.release = 1.0 - (-self.dt / rel_tau).exp();
        self.release_fast = false;
        self.fall_hold = if self.chop { 0.0 } else { 0.105 * fall_amt };
        self.fall_scale = 1.0 + random(&mut seed) * 0.26 * c.loose;
        self.fall_time = 0.0;

        // Per-player intonation offset, prime-scaled vibrato/growl rates (no phase-lock), scoop depth.
        self.offset = ([-2.5, 1.8, -1.2, 3.2][i] + 7.0 * random(&mut seed)) * c.loose;
        self.speed = [4.67, 5.09, 5.57, 5.23][i] + 0.38 * random(&mut seed);
        self.vib_delay = [0.24, 0.21, 0.20, 0.26][i] + 0.05 * random(&mut seed);
        self.vibrato = random(&mut seed) * PI;
        self.growl_hz = [27.1, 29.3, 31.7, 25.7][i] + 2.5 * random(&mut seed);
        self.growl_phase = random(&mut seed) * PI;

        // Idiomatic scoop on tongued attacks; legato uses slide/slur pitch glide instead.
        self.scoop = [115.0, 88.0, 62.0, 68.0][i] * (1.0 + 0.22 * random(&mut seed));
        self.scoop_env = if is_legato { 0.15 } else { 1.0 };
        self.glide_cents = match legato_from {
            Some(prev) => ((prev as f32 - part.pitch as f32) * 100.0).clamp(-700.0, 700.0),
            None => 0.0,
        };

        self.seed = seed;
        self.pressure = 0.0;
        self.drift = 0.0;
        self.tongue = if is_legato { 0.15 } else { 1.0 };
        self.prev_sq = 0.0;
        self.tone = 0.0;
        self.dc = 0.0;
        self.hiss = 0.0;
        self.low = 0.0;
        self.nl_lp.reset();
        self.bell_hp.reset();
        self.body_eq.reset();
        self.formant_eq.reset();
        self.flare_eq.reset();
        self.wind.id()
    }

    pub fn stop(&mut self, fast: bool) {
        self.down = false;
        if fast || self.chop {
            self.release_fast = true;
            self.fall_hold = 0.0;
            let t = if fast { 0.011 } else { 0.018 };
            self.release = 1.0 - (-self.dt / t).exp();
        }
    }

    pub fn stop_legato(&mut self) {
        self.down = false;
        self.release_fast = true;
        self.fall_hold = 0.0;
        self.release = 1.0 - (-self.dt / 0.018).exp();
    }

    pub fn tick(&mut self, c: &Controls, bend: f32, wheel: f32, expression: f32) -> f32 {
        if !self.live {
            return 0.0;
        }
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        let dt = self.dt;
        self.time += dt;
        if self.chop && self.down && self.time > self.length {
            self.stop(false);
        }
        let noise = random(&mut self.seed);

        // Flush tiny attack envelopes cleanly to zero (prevent denormals).
        if self.tongue > 1e-6 {
            self.tongue *= self.tongue_decay;
        } else {
            self.tongue = 0.0;
        }
        if self.scoop_env > 1e-6 {
            self.scoop_env *= self.scoop_decay;
        } else {
            self.scoop_env = 0.0;
        }
        if self.glide_cents.abs() > 1e-4 {
            self.glide_cents *= self.glide_decay;
        } else {
            self.glide_cents = 0.0;
        }

        // Only notes held long enough to establish a sustained phrase trigger full fall-offs;
        // fast 16th-note runs and short stabs release cleanly without cartoon swoops.
        let fall_amt = ((c.fall - 0.14) / 0.86).clamp(0.0, 1.0);
        let held_gate = ((self.held_time - 0.14) / 0.16).clamp(0.0, 1.0);
        let eff_fall = fall_amt * held_gate;

        if self.down || self.time < 0.032 {
            if self.down {
                self.held_time += dt;
            }
            self.pressure += self.attack * (1.0 - self.pressure);
        } else {
            self.fall_time += dt;
            let active_hold = self.fall_hold * held_gate;
            if !self.release_fast && self.fall_time < active_hold {
                // Keep breath driving briefly as the horn rips downward.
                self.pressure *= 1.0 - 3.6 * dt;
            } else {
                self.pressure *= 1.0 - self.release;
            }
            if self.pressure < 0.00008 {
                self.live = false;
                return 0.0;
            }
        }

        // Slow organic player breath drift (~22 Hz filtered random walk).
        self.drift += dt * 22.0 * (noise - self.drift);

        // Delayed jazz vibrato (rate subtly modulated by player drift).
        let vib_rate = self.speed * (1.0 + 0.08 * self.drift);
        self.vibrato += TAU * vib_rate * dt;
        if self.vibrato > PI {
            self.vibrato -= TAU;
        }
        let sine = fast_sin(self.vibrato);
        let reed = self.seat == 1 || self.seat == 2;
        // Saxophone jaw vibrato bends slightly deeper downward than upward.
        let vib_wave = if reed {
            sine - 0.18 * (sine * sine - 0.5)
        } else {
            sine
        };
        let vib_env = if self.chop {
            0.0
        } else {
            ((self.time - self.vib_delay) * 2.4).clamp(0.0, 1.0)
        };
        let vib_cents = vib_wave * (wheel * 44.0 + vib_env * 16.0 * c.loose);

        // Musical fall-off: silent on quick stabs, realistic 280-460 cent rip on sustained endings.
        let fall_prog = if self.release_fast {
            0.0
        } else {
            (self.fall_time / (0.16 + 0.10 * eff_fall)).clamp(0.0, 1.0)
        };
        let fall_cents = if fall_prog > 0.0 {
            let curve = fall_prog * fall_prog.sqrt();
            curve * (c.fall * 28.0 * held_gate + eff_fall * 420.0 * self.fall_scale)
        } else {
            0.0
        };

        let cents = bend + self.offset + c.loose * self.drift * 85.0 + vib_cents + self.glide_cents
            - self.scoop_env * self.scoop * c.scoop * 0.78
            - fall_cents;

        // 3rd-order Taylor exp2(cents / 1200), accurate across scoops, slides, and falls.
        let x = cents * 0.00057762265;
        let ratio = (1.0 + x * (1.0 + x * (0.5 + x * 0.16666667))).clamp(0.45, 2.0);
        let raw = self.wind.read(ratio);

        let breath = self.pressure;
        // Natural human "fp / breath bloom" on sustained horns: crisp accent,
        // brief pocket, then warm growing breath push into the held chord.
        let bloom = if self.chop || self.swell {
            1.0
        } else {
            let push = ((self.time - 0.14) / 0.52).clamp(0.0, 1.0);
            0.94 + 0.06 * self.tongue + 0.15 * push * (0.4 + 0.6 * c.heat)
        };

        // Coupled diaphragm vibrato modulates loudness subtly with pitch.
        let vib_depth = (wheel * 0.65 + vib_env * c.loose).clamp(0.0, 1.0);
        let diaphragm = 1.0 + vib_wave * 0.055 * vib_depth;

        // Dynamic blowing intensity controlling brassiness / reed bite & upper opening.
        let fall_darken = 1.0 - 0.58 * fall_prog * eff_fall;
        let dyn_drive = (0.24
            + 0.80 * c.heat
            + 0.42 * self.velocity
            + 0.42 * wheel
            + 0.35 * (expression - 1.0)
            + 0.06 * self.drift
            + 0.15 * self.tongue)
            .clamp(0.0, 1.65)
            * bloom
            * fall_darken;
        let p_nl = dyn_drive * breath * breath.sqrt();

        // Band-limited core prevents aliasing inside nonlinear harmonic generation.
        let core = self.nl_lp.tick(raw);
        let nl_sig = if reed {
            // Single-reed asymmetric lay clipping: pure even + odd harmonic residual (zero f0 shift).
            let g = 1.18 + 1.08 * p_nl;
            let bias = 0.28;
            let tb = (g * bias).tanh();
            let slope = (g * (1.0 - tb * tb)).max(0.15);
            let shaped = ((g * (core + bias)).tanh() - tb) / slope;
            let harm = self.bell_hp.tick(core - shaped);
            // Subtle vocal-tract growl flutter when pushing Heat or Mod Wheel.
            let growl_amt = ((c.heat - 0.56).max(0.0) * 0.52 + wheel * 0.78).clamp(0.0, 0.9);
            self.growl_phase += TAU * self.growl_hz * dt;
            if self.growl_phase > PI {
                self.growl_phase -= TAU;
            }
            let growl = 1.0 + growl_amt * 0.35 * fast_sin(self.growl_phase);
            harm * (if self.seat == 1 { 0.88 } else { 0.68 }) * p_nl * growl
        } else {
            // Hirschberg-Gilbert nonlinear acoustic wave-steepening: d(p^2)/dt + cubic brass flare.
            let sq = core * core;
            let d_sq = (sq - self.prev_sq) * self.sr_scale;
            self.prev_sq = sq;
            let cubic = core - core / (1.0 + 0.38 * sq);
            let cuivre = self.bell_hp.tick(0.65 * d_sq + 0.58 * cubic);
            cuivre * (if self.seat == 3 { 0.62 } else { 0.46 }) * p_nl
        };

        // Smooth dynamic brightness tilt (opens fully on loud notes, warms naturally on soft tails).
        self.tone += self.tone_pole * (raw - self.tone);
        let bright = (0.34 + 0.88 * dyn_drive * breath).clamp(0.24, 1.18);
        let voiced = self.tone + bright * (raw - self.tone);

        // Breath-coupled reed/lip air turbulence + attack tongue chiff.
        self.hiss += self.air_pole * (noise - self.hiss);
        self.low += self.slow_pole * (self.hiss - self.low);
        let air_mod = 0.55 + 0.45 * raw.abs().min(1.8);
        let air_base = if reed { 0.11 } else { 0.055 };
        let turbulence = (self.hiss - self.low)
            * c.air
            * air_mod
            * (air_base + 0.34 * self.tongue + 0.14 * fall_prog * eff_fall);

        // DDSP-calibrated per-horn body EQ (chest weight + formant focus + brass flare).
        let mixed = voiced + nl_sig + turbulence;
        let shaped = self
            .flare_eq
            .tick(self.formant_eq.tick(self.body_eq.tick(mixed)));

        // Clean DC / sub-rumble blocker.
        self.dc += self.highpass * (shaped - self.dc);
        let bell = shaped - self.dc;

        // Authentic Skatalites seat authority: fat trombone & tenor anchoring alto & trumpet.
        let seat_gain = [1.22, 1.06, 0.90, 1.02][self.seat];
        bell * breath
            * bloom
            * diaphragm
            * (0.20 + 0.80 * self.velocity)
            * seat_gain
            * self.emphasis
            * (1.0 + 0.12 * self.tongue + 0.09 * self.drift)
    }
}
