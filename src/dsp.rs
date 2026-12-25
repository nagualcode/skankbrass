use crate::{
    arrange::arrange,
    voice::{Voice, random},
};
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
        let [heat, air, scoop, loose, fall, room, width, volume] =
            v.map(|x| if x.is_finite() { x.clamp(0., 1.) } else { 0. });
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
    if d != 0. {
        *x = if d.abs() < 0.00001 {
            target
        } else {
            *x + d * k
        };
    }
}

// Four unequal damped paths, orthogonal Hadamard scattering.
struct Room {
    lines: [Vec<f32>; 4],
    pos: [usize; 4],
    lp: [f32; 4],
    k: f32,
}
impl Room {
    fn new(sr: f32) -> Self {
        Self {
            lines: [0.0131, 0.0197, 0.0307, 0.0473].map(|s| vec![0.; (s * sr) as usize | 1]),
            pos: [0; 4],
            lp: [0.; 4],
            k: 1. - (-22000. / sr).exp(),
        }
    }
    fn clear(&mut self) {
        for l in &mut self.lines {
            l.fill(0.);
        }
        self.lp = [0.; 4];
    }
    fn tick(&mut self, l: f32, r: f32, wet: f32) -> [f32; 2] {
        for i in 0..4 {
            self.lp[i] += self.k * (self.lines[i][self.pos[i]] - self.lp[i]);
        }
        let [a, b, c, d] = self.lp;
        let taps = [a + b + c + d, a - b + c - d, a + b - c - d, a - b - c + d];
        for i in 0..4 {
            self.lines[i][self.pos[i]] = [l, r, -r, l][i] + 0.30 * taps[i];
            self.pos[i] += 1;
            if self.pos[i] == self.lines[i].len() {
                self.pos[i] = 0;
            }
        }
        [l + wet * (a + c - d) * 0.38, r + wet * (b + d - a) * 0.38]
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
    room: Room,
    tail: u32,
    ramp: f32,
}
impl Engine {
    pub fn new(sr: f32, c: Controls) -> Self {
        let sr = if sr.is_finite() {
            sr.clamp(16000., 384000.)
        } else {
            48000.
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
            bend: 0.,
            wheel: 0.,
            expression: 1.,
            target_bend: 0.,
            target_wheel: 0.,
            cc_volume: 1.,
            cc_expression: 1.,
            room: Room::new(sr),
            tail: 0,
            ramp: 1. - (-180. / sr).exp(),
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
                self.target_bend = (value as f32 - 8192.) * (200. / 8192.)
            }
            EventBody::ChannelPressure { pressure, .. } => {
                self.target_wheel = pressure as f32 / 127.
            }
            EventBody::ControlChange { cc, value, .. } => match cc {
                1 => self.target_wheel = value as f32 / 127.,
                7 => self.cc_volume = value as f32 / 127.,
                11 | 2 => self.cc_expression = value as f32 / 127.,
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
                if v.live {
                    v.stop(true);
                    std::mem::swap(v, &mut self.tails[i]);
                }
                random(&mut self.seed);
                self.previous[i] = v.start(p, c, self.seed, self.previous[i]);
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
            return [0.; 2];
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
                return [0.; 2];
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
        let mut l = 0.;
        let mut r = 0.;
        let mut live = false;
        for i in 0..4 {
            let x = self.voices[i].tick(c, self.bend, self.wheel, self.expression)
                + self.tails[i].tick(c, self.bend, self.wheel, self.expression);
            live |= self.voices[i].live || self.tails[i].live;
            let pan = [-0.7, 0.32, -0.22, 0.66][i] * c.width;
            l += x * (1. - pan);
            r += x * (1. + pan);
        }
        if live {
            self.tail = (self.sr * 1.2) as u32;
        } else if self.tail > 0 {
            self.tail -= 1;
            if self.tail == 0 {
                self.room.clear();
                self.last = [0; 4];
            }
        }
        let gain = 0.18 * c.volume * c.volume * self.expression;
        let mut out = self.room.tick(l, r, c.room);
        // Bring the room into mono with the players over the last quarter
        // of Width. At zero, both channels include the same reflections.
        if c.width < 0.25 {
            let mid = (out[0] + out[1]) * 0.5;
            out = out.map(|s| mid + 4. * c.width * (s - mid));
        }
        out.map(|v| {
            let y = v * gain;
            y / (1. + y * y).sqrt()
        })
    }
}
