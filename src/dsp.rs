use crate::{
    arrange::arrange,
    voice::{Voice, random},
};
use std::f32::consts::TAU;
use truce::prelude::EventBody;

#[derive(Clone, Copy)]
pub struct Controls {
    pub mode: usize,
    pub style: usize,
    pub heat: f32,
    pub air: f32,
    pub scoop: f32,
    pub loose: f32,
    pub fall: f32,
    pub room: f32,
    pub width: f32,
    pub volume: f32,
}

impl Controls {
    pub fn values(&self) -> [f32; 8] {
        [
            self.heat,
            self.air,
            self.scoop,
            self.loose,
            self.fall,
            self.room,
            self.width,
            self.volume,
        ]
    }
    pub fn new(mode: usize, style: usize, v: [f32; 8]) -> Self {
        let [heat, air, scoop, loose, fall, room, width, volume] = v.map(|x| {
            if x.is_finite() {
                x.clamp(0.0, 1.0)
            } else {
                0.0
            }
        });
        Self {
            mode,
            style,
            heat,
            air,
            scoop,
            loose,
            fall,
            room,
            width,
            volume,
        }
    }
}

fn slew(x: &mut f32, target: f32, k: f32) {
    let d = target - *x;
    if d != 0.0 {
        *x = if d.abs() < 0.00001 {
            target
        } else {
            *x + d * k
        };
    }
}

/// First-order Schroeder allpass diffuser (pre-allocated, RT-safe).
struct Allpass {
    buf: Vec<f32>,
    pos: usize,
    g: f32,
}

impl Allpass {
    fn new(len: usize, g: f32) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            pos: 0,
            g,
        }
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let d = self.buf[self.pos];
        let v = x + self.g * d;
        self.buf[self.pos] = v;
        self.pos += 1;
        if self.pos == self.buf.len() {
            self.pos = 0;
        }
        d - self.g * v
    }
}

fn is_prime(n: usize) -> bool {
    if n < 2 {
        return false;
    }
    if n == 2 || n == 3 {
        return true;
    }
    if n % 2 == 0 || n % 3 == 0 {
        return false;
    }
    let mut d = 5;
    while d * d <= n {
        if n % d == 0 || n % (d + 2) == 0 {
            return false;
        }
        d += 6;
    }
    true
}

/// Nearest prime >= 3 not already present in `used` (init-only, zero RT cost).
fn nearest_unique_prime(target: usize, used: &mut Vec<usize>) -> usize {
    let base = target.max(3);
    for delta in 0.. {
        if delta <= base {
            let low = base - delta;
            if low >= 3 && is_prime(low) && !used.contains(&low) {
                used.push(low);
                return low;
            }
        }
        let high = base + delta;
        if is_prime(high) && !used.contains(&high) {
            used.push(high);
            return high;
        }
    }
    unreachable!()
}

/// Kingston live tracking room: 6 stereo early reflections, 2 cascaded allpass
/// diffusers, and an 8-line Householder FDN with mutually prime sample lengths,
/// subtle prime-rate delay modulation, and low/high frequency damping.
struct Room {
    er_l: Vec<f32>,
    er_r: Vec<f32>,
    er_pos: usize,
    er_taps_l: [usize; 6],
    er_taps_r: [usize; 6],
    ap_l: [Allpass; 2],
    ap_r: [Allpass; 2],
    lines: [Vec<f32>; 8],
    delays: [f32; 8],
    pos: [usize; 8],
    mod_phase: [f32; 8],
    mod_inc: [f32; 8],
    mod_depth: f32,
    lp: [f32; 8],
    hp: [f32; 8],
    k_lp: f32,
    k_hp: f32,
}

impl Room {
    /// Initial LFO phases spread across the circle so the 8 FDN lines stay decorrelated.
    const MOD_INIT: [f32; 8] = [0.0, 0.81, 1.63, 2.41, 3.19, 3.97, 4.79, 5.57];

    fn new(sr: f32) -> Self {
        let ms = |t: f32| ((t * 0.001 * sr).round() as usize).max(3);

        let mut used_er = Vec::with_capacity(12);
        let er_taps_l = [6.3, 11.7, 17.9, 24.2, 31.4, 38.7]
            .map(|t| nearest_unique_prime(ms(t), &mut used_er));
        let er_taps_r = [7.1, 12.9, 19.3, 25.8, 33.1, 40.5]
            .map(|t| nearest_unique_prime(ms(t), &mut used_er));
        let max_er = er_taps_l
            .into_iter()
            .chain(er_taps_r)
            .max()
            .unwrap_or(ms(45.0));
        let er_len = max_er.max(ms(45.0)) + 4;

        let mut used_ap = Vec::with_capacity(4);
        let ap_l = [
            Allpass::new(nearest_unique_prime(ms(4.7), &mut used_ap), 0.52),
            Allpass::new(nearest_unique_prime(ms(7.9), &mut used_ap), 0.48),
        ];
        let ap_r = [
            Allpass::new(nearest_unique_prime(ms(5.1), &mut used_ap), 0.52),
            Allpass::new(nearest_unique_prime(ms(8.3), &mut used_ap), 0.48),
        ];

        // Mutually prime FDN delay lengths prevent common-divisor eigenmode
        // clustering and metallic flutter across 44.1 / 48 / 96 kHz.
        let mut used_fdn = Vec::with_capacity(8);
        let fdn_primes = [29.3, 35.9, 43.1, 50.9, 59.3, 68.3, 78.7, 89.3]
            .map(|t| nearest_unique_prime(ms(t), &mut used_fdn));
        // Subtle 0.25 ms modulation (~1.9 cents peak in the tail) at prime-scaled rates.
        let mod_depth = (0.00025 * sr).min(fdn_primes[0].saturating_sub(4) as f32);
        let mod_pad = mod_depth.ceil() as usize + 4;
        let mod_rates = [0.31, 0.37, 0.43, 0.47, 0.53, 0.59, 0.67, 0.71];

        Self {
            er_l: vec![0.0; er_len],
            er_r: vec![0.0; er_len],
            er_pos: 0,
            er_taps_l,
            er_taps_r,
            ap_l,
            ap_r,
            lines: fdn_primes.map(|p| vec![0.0; p + mod_pad]),
            delays: fdn_primes.map(|p| p as f32),
            pos: [0; 8],
            mod_phase: Self::MOD_INIT,
            mod_inc: mod_rates.map(|hz| TAU * hz / sr),
            mod_depth,
            lp: [0.0; 8],
            hp: [0.0; 8],
            k_lp: 1.0 - (-TAU * 4200.0 / sr).exp(),
            k_hp: 1.0 - (-TAU * 160.0 / sr).exp(),
        }
    }

    fn clear(&mut self) {
        self.er_l.fill(0.0);
        self.er_r.fill(0.0);
        self.er_pos = 0;
        for a in self.ap_l.iter_mut().chain(&mut self.ap_r) {
            a.clear();
        }
        for l in &mut self.lines {
            l.fill(0.0);
        }
        self.pos = [0; 8];
        self.mod_phase = Self::MOD_INIT;
        self.lp = [0.0; 8];
        self.hp = [0.0; 8];
    }

    fn tick(&mut self, l: f32, r: f32, wet: f32) -> [f32; 2] {
        // Stereo early reflections (wooden live-room slap & physical body).
        let er_len = self.er_l.len();
        self.er_l[self.er_pos] = l;
        self.er_r[self.er_pos] = r;
        let gains = [0.42, -0.34, 0.28, -0.23, 0.19, -0.15];
        let mut early_l = 0.0;
        let mut early_r = 0.0;
        for k in 0..6 {
            let idx_l = (self.er_pos + er_len - self.er_taps_l[k]) % er_len;
            let idx_r = (self.er_pos + er_len - self.er_taps_r[k]) % er_len;
            early_l += self.er_l[idx_l] * gains[k];
            early_r += self.er_r[idx_r] * gains[k];
        }
        self.er_pos += 1;
        if self.er_pos == er_len {
            self.er_pos = 0;
        }

        // Diffuse inputs before injecting into the 8-line Householder FDN.
        let mut dl = l + 0.35 * early_r;
        let mut dr = r + 0.35 * early_l;
        for a in &mut self.ap_l {
            dl = a.tick(dl);
        }
        for a in &mut self.ap_r {
            dr = a.tick(dr);
        }

        // Read (with subtle prime-rate modulation) and damp all 8 delay lines.
        let mut s = [0.0; 8];
        let mut sum = 0.0;
        for i in 0..8 {
            let len = self.lines[i].len();
            self.mod_phase[i] += self.mod_inc[i];
            if self.mod_phase[i] >= TAU {
                self.mod_phase[i] -= TAU;
            }
            let d = self.delays[i] + self.mod_depth * self.mod_phase[i].sin();
            let d_int = d as usize;
            let frac = d - d_int as f32;
            let idx0 = (self.pos[i] + len - d_int) % len;
            let idx1 = if idx0 == 0 { len - 1 } else { idx0 - 1 };
            let raw = self.lines[i][idx0] + frac * (self.lines[i][idx1] - self.lines[i][idx0]);
            self.lp[i] += self.k_lp * (raw - self.lp[i]);
            self.hp[i] += self.k_hp * (self.lp[i] - self.hp[i]);
            s[i] = self.lp[i] - self.hp[i];
            sum += s[i];
        }
        // Orthogonal Householder feedback matrix: H(s)_i = s_i - (2/N) * sum(s).
        let mean2 = 0.25 * sum;
        // Scale feedback slightly with Room so small Room = tight studio box, large Room = dub chamber.
        let fb = 0.44 + 0.24 * wet;
        let inj = [dl, dr, -dr, dl, dr, -dl, dl, -dr];
        for i in 0..8 {
            let scattered = s[i] - mean2;
            self.lines[i][self.pos[i]] = 0.35 * inj[i] + fb * scattered;
            self.pos[i] += 1;
            if self.pos[i] == self.lines[i].len() {
                self.pos[i] = 0;
            }
        }

        let tail_l = (s[0] + s[2] - s[4] + s[6]) * 0.28;
        let tail_r = (s[1] - s[3] + s[5] - s[7]) * 0.28;
        let wet_l = (0.48 * early_l + tail_l) * wet * 0.62;
        let wet_r = (0.48 * early_r + tail_r) * wet * 0.62;
        [l + wet_l, r + wet_r]
    }
}

/// Collective Kingston analog horn bus: stereo-linked optical bus compressor,
/// subtle asymmetric tube/tape glue, warm ribbon-mic chest weight, and silky
/// vintage top-end rolloff (glues all 4 chairs into one cohesive horn wall).
struct AnalogBus {
    env: f32,
    atk: f32,
    rel: f32,
    dc_l: f32,
    dc_r: f32,
    hp_k: f32,
    warm_l: crate::voice::Biq,
    warm_r: crate::voice::Biq,
    clear_l: crate::voice::Biq,
    clear_r: crate::voice::Biq,
    ribbon_l: f32,
    ribbon_r: f32,
    ribbon_k: f32,
    last_air: f32,
    sr: f32,
}

impl AnalogBus {
    fn new(sr: f32) -> Self {
        let cutoff = (8000.0f32 + 3600.0 * 0.33).min(sr * 0.44);
        Self {
            env: 0.0,
            atk: 1.0 - (-1.0 / (0.010 * sr)).exp(),
            rel: 1.0 - (-1.0 / (0.115 * sr)).exp(),
            dc_l: 0.0,
            dc_r: 0.0,
            hp_k: 1.0 - (-TAU * 48.0 / sr).exp(),
            warm_l: crate::voice::Biq::peaking(sr, 165.0, 1.0, 3.0),
            warm_r: crate::voice::Biq::peaking(sr, 165.0, 1.0, 3.0),
            clear_l: crate::voice::Biq::peaking(sr, 305.0, 1.35, -2.8),
            clear_r: crate::voice::Biq::peaking(sr, 305.0, 1.35, -2.8),
            ribbon_l: 0.0,
            ribbon_r: 0.0,
            ribbon_k: 1.0 - (-TAU * cutoff / sr).exp(),
            last_air: 0.33,
            sr,
        }
    }

    fn clear(&mut self) {
        self.env = 0.0;
        self.dc_l = 0.0;
        self.dc_r = 0.0;
        self.warm_l.reset();
        self.warm_r.reset();
        self.clear_l.reset();
        self.clear_r.reset();
        self.ribbon_l = 0.0;
        self.ribbon_r = 0.0;
    }

    #[inline]
    fn tick(&mut self, l: f32, r: f32, heat: f32, air: f32) -> [f32; 2] {
        // Stereo-linked optical bus envelope keeps L == R identically when mono.
        let det = l.abs().max(r.abs());
        let coeff = if det > self.env { self.atk } else { self.rel };
        self.env += coeff * (det - self.env);
        let thresh = 1.65;
        let comp = if self.env > thresh {
            // Smooth ~2.4:1 bus glue above threshold, preserving attack transients.
            (thresh + (self.env - thresh) * 0.42) / self.env
        } else {
            1.0
        };

        // Subtle asymmetric tube preamp + 1/4" tape intermodulation across the 4 chairs.
        let drive = 0.16 + 0.36 * heat;
        let bias = 0.055 * drive;
        let sat = |x: f32| {
            let s = x * comp;
            let u = drive * (s + bias);
            let y = (u / (1.0 + u * u).sqrt() - bias * drive) / drive;
            s * 0.62 + y * 0.38
        };
        let sl = sat(l);
        let sr = sat(r);

        // Clean 48 Hz console HPF + warm 165 Hz chest body + 305 Hz boxiness cleanup.
        self.dc_l += self.hp_k * (sl - self.dc_l);
        self.dc_r += self.hp_k * (sr - self.dc_r);
        let wl = self.clear_l.tick(self.warm_l.tick(sl - self.dc_l));
        let wr = self.clear_r.tick(self.warm_r.tick(sr - self.dc_r));

        // Vintage RCA-44 ribbon-mic & 1/4" tape gentle HF silk rolloff (8.0..11.6 kHz with Air).
        if (air - self.last_air).abs() > 1e-4 {
            let cutoff = (8000.0 + 3600.0 * air).min(self.sr * 0.44);
            self.ribbon_k = 1.0 - (-TAU * cutoff / self.sr).exp();
            self.last_air = air;
        }
        self.ribbon_l += self.ribbon_k * (wl - self.ribbon_l);
        self.ribbon_r += self.ribbon_k * (wr - self.ribbon_r);
        [self.ribbon_l, self.ribbon_r]
    }
}

pub struct Engine {
    pub sr: f32,
    pub latency: u32,
    current: Controls,
    voices: [Voice; 4],
    tails: [Voice; 4],
    keys: [u8; 128],
    held: [bool; 128],
    fresh: [bool; 128],
    last: [u8; 4],
    previous: [usize; 4],
    countdown: u32,
    off: [u32; 4],
    pedal: bool,
    seed: u32,
    bend: f32,
    wheel: f32,
    expression: f32,
    target_bend: f32,
    target_wheel: f32,
    cc_volume: f32,
    cc_expression: f32,
    bus: AnalogBus,
    room: Room,
    tail: u32,
    ramp: f32,
}

impl Engine {
    pub fn new(sr: f32, c: Controls) -> Self {
        let sr = if sr.is_finite() {
            sr.clamp(16000.0, 384000.0)
        } else {
            48000.0
        };
        let voices = || std::array::from_fn(|i| Voice::new(sr, i));
        Self {
            sr,
            latency: (0.006 * sr).round() as u32,
            current: c,
            voices: voices(),
            tails: voices(),
            keys: [0; 128],
            held: [false; 128],
            fresh: [false; 128],
            last: [0; 4],
            previous: [usize::MAX; 4],
            countdown: 0,
            off: [0; 4],
            pedal: false,
            seed: 0x84b8b7c1,
            bend: 0.0,
            wheel: 0.0,
            expression: 1.0,
            target_bend: 0.0,
            target_wheel: 0.0,
            cc_volume: 1.0,
            cc_expression: 1.0,
            bus: AnalogBus::new(sr),
            room: Room::new(sr),
            tail: 0,
            ramp: 1.0 - (-180.0 / sr).exp(),
        }
    }

    pub fn silence(&mut self) {
        self.keys.fill(0);
        self.held.fill(false);
        self.fresh.fill(false);
        self.last.fill(0);
        self.previous.fill(usize::MAX);
        self.off.fill(0);
        self.countdown = 0;
        self.tail = 0;
        self.pedal = false;
        for v in self.voices.iter_mut().chain(&mut self.tails) {
            v.live = false;
            v.down = false;
        }
        self.bus.clear();
        self.room.clear();
    }

    pub fn pitches(&self) -> [u8; 4] {
        std::array::from_fn(|i| {
            if self.voices[i].down {
                self.voices[i].part.pitch
            } else {
                0
            }
        })
    }

    pub fn asleep(&self) -> bool {
        self.tail == 0 && self.countdown == 0
    }

    pub fn note_on(&mut self, note: u8, velocity: u8) {
        if note >= 128 {
            return;
        }
        if velocity == 0 {
            self.note_off(note);
            return;
        }
        let key = note as usize;
        self.held[key] = true;
        self.fresh[key] = true;
        self.keys[key] = velocity.min(127);
        if self.countdown == 0 {
            self.countdown = self.latency + 1;
        }
    }

    pub fn note_off(&mut self, note: u8) {
        if note >= 128 {
            return;
        }
        let k = note as usize;
        self.held[k] = false;
        if self.pedal {
            return;
        }
        if !self.fresh[k] {
            self.keys[k] = 0;
        }
        // When the lead of an octave stack is released, restore the next
        // held pitch. Also recover pitches omitted from a dense voicing.
        let mut released = false;
        for (i, v) in self.voices.iter().enumerate() {
            if v.part.key == note && v.down {
                released = true;
                self.off[i] = self.latency + 1;
            }
        }
        if released
            && self.countdown == 0
            && self.keys.iter().enumerate().any(|(k, &v)| {
                v != 0 && !self.voices.iter().any(|part| part.part.key as usize == k)
            })
        {
            self.countdown = self.latency + 1;
        }
    }

    pub fn event(&mut self, event: &EventBody) {
        match *event {
            EventBody::NoteOn { note, velocity, .. } => self.note_on(note, velocity),
            EventBody::NoteOff { note, .. } => self.note_off(note),
            EventBody::PitchBend { value, .. } => {
                self.target_bend = (value as f32 - 8192.0) * (200.0 / 8192.0)
            }
            EventBody::ChannelPressure { pressure, .. } => {
                self.target_wheel = pressure as f32 / 127.0
            }
            EventBody::ControlChange { cc, value, .. } => match cc {
                1 => self.target_wheel = value as f32 / 127.0,
                7 => self.cc_volume = value as f32 / 127.0,
                11 | 2 => self.cc_expression = value as f32 / 127.0,
                64 => {
                    self.pedal = value >= 64;
                    if !self.pedal {
                        for i in 0..128 {
                            if !self.held[i] && self.keys[i] > 0 {
                                self.note_off(i as u8);
                            }
                        }
                    }
                }
                120 => self.silence(),
                123 => {
                    self.pedal = false;
                    self.fresh.fill(false);
                    self.countdown = 0;
                    self.keys.fill(0);
                    self.held.fill(false);
                    self.off.fill(self.latency + 1);
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn play(&mut self, c: &Controls) {
        let parts = arrange(&self.keys, self.last, c.mode);
        for (i, p) in parts.into_iter().enumerate() {
            self.off[i] = 0;
            let v = &mut self.voices[i];
            if p.velocity == 0 {
                v.stop(false);
                continue;
            }
            self.last[i] = p.pitch;
            if v.down && v.part.pitch == p.pitch && !self.fresh[p.key as usize] {
                v.part = p;
            } else {
                let was_down = v.down;
                let prev_pitch = v.part.pitch;
                let legato = was_down
                    && c.style != 1
                    && prev_pitch != p.pitch
                    && prev_pitch.abs_diff(p.pitch) <= 7;
                if v.live {
                    if legato {
                        v.stop_legato();
                    } else {
                        v.stop(true);
                    }
                    std::mem::swap(v, &mut self.tails[i]);
                }
                random(&mut self.seed);
                self.previous[i] = if legato {
                    v.start_legato(p, prev_pitch, c, self.seed, self.previous[i])
                } else {
                    v.start(p, c, self.seed, self.previous[i])
                };
            }
            if !self.held[p.key as usize] && !self.pedal {
                v.stop(false);
            }
        }
        self.fresh.fill(false);
        if !self.pedal {
            for i in 0..128 {
                if !self.held[i] {
                    self.keys[i] = 0;
                }
            }
        }
    }

    pub fn tick(&mut self, target: &Controls) -> [f32; 2] {
        if self.asleep() {
            self.current = *target;
            return [0.0; 2];
        }
        for i in 0..4 {
            if self.off[i] > 0 {
                self.off[i] -= 1;
                if self.off[i] == 0 {
                    self.voices[i].stop(false);
                }
            }
        }
        if self.countdown > 0 {
            self.countdown -= 1;
            if self.countdown == 0 {
                self.play(target);
            } else if self.tail == 0 {
                return [0.0; 2];
            }
        }
        let k = self.ramp;
        slew(&mut self.bend, self.target_bend, k);
        slew(&mut self.wheel, self.target_wheel, k);
        slew(&mut self.expression, self.cc_volume * self.cc_expression, k);
        let c = &mut self.current;
        slew(&mut c.heat, target.heat, k);
        slew(&mut c.air, target.air, k);
        slew(&mut c.scoop, target.scoop, k);
        slew(&mut c.loose, target.loose, k);
        slew(&mut c.fall, target.fall, k);
        slew(&mut c.room, target.room, k);
        slew(&mut c.width, target.width, k);
        slew(&mut c.volume, target.volume, k);

        let mut l = 0.0;
        let mut r = 0.0;
        let mut live = false;
        // Cohesive Jamaican studio semicircle placement (never overly detached).
        const PANS: [f32; 4] = [-0.52, 0.24, -0.18, 0.48];
        for i in 0..4 {
            let x = self.voices[i].tick(c, self.bend, self.wheel, self.expression)
                + self.tails[i].tick(c, self.bend, self.wheel, self.expression);
            live |= self.voices[i].live || self.tails[i].live;
            let pan = PANS[i] * c.width;
            l += x * (1.0 - pan);
            r += x * (1.0 + pan);
        }

        if live {
            self.tail = (self.sr * 1.35) as u32;
        } else if self.tail > 0 {
            self.tail -= 1;
            if self.tail == 0 {
                self.bus.clear();
                self.room.clear();
                self.last = [0; 4];
            }
        }

        // Collective Studio One ribbon/tube/optical bus glue across all 4 chairs.
        let [bl, br] = self.bus.tick(l, r, c.heat, c.air);
        let mut out = self.room.tick(bl, br, c.room);

        // Bring the room into exact mono over the bottom quarter of Width.
        // At Width == 0 (One Mic), L and R are bit-for-bit identical.
        if c.width < 0.25 {
            let mid = (out[0] + out[1]) * 0.5;
            out = out.map(|s| mid + 4.0 * c.width * (s - mid));
        }

        let gain = 0.19 * c.volume * c.volume * self.expression;
        out.map(|v| {
            let y = v * gain;
            y / (1.0 + y * y).sqrt()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn room_delays_are_distinct_primes_at_all_sample_rates() {
        for sr in [44_100.0, 48_000.0, 96_000.0] {
            let room = Room::new(sr);

            let fdn: Vec<usize> = room.delays.iter().map(|&d| d as usize).collect();
            assert!(fdn.iter().all(|&n| is_prime(n)), "non-prime FDN at {sr}: {fdn:?}");
            assert_eq!(fdn.iter().collect::<HashSet<_>>().len(), 8);

            let aps: Vec<usize> = room
                .ap_l
                .iter()
                .chain(&room.ap_r)
                .map(|a| a.buf.len())
                .collect();
            assert!(aps.iter().all(|&n| is_prime(n)), "non-prime AP at {sr}: {aps:?}");
            assert_eq!(aps.iter().collect::<HashSet<_>>().len(), 4);

            let ers: Vec<usize> = room.er_taps_l.into_iter().chain(room.er_taps_r).collect();
            assert!(ers.iter().all(|&n| is_prime(n)), "non-prime ER at {sr}: {ers:?}");
            assert_eq!(ers.iter().collect::<HashSet<_>>().len(), 12);
            assert!(ers.iter().all(|&t| t < room.er_l.len()));
        }
    }
}
