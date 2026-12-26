//! From keys to people. What is pressed together is a chord, however crooked
//! the fingers; what is pressed on top of a single key is the next note of a
//! line; and what is still held when a new chord comes gives way to it, and
//! comes back if it was meant.
//!
//! All of them get their parts at the same moment from the [`Desk`], and are
//! shown by a [`Cue`] how the note is meant. What each one makes of it is up
//! to the [`Player`].

use super::arrange::{ALTO, Desk, Lineup, Part, SEATS, TENOR, TROMBONE, TROMBONE_2, TRUMPET, TRUMPET_2, Voicing};
use super::brass::Section;
use super::horn::{FINE, LANES};
use super::mouth::Horn;
use super::player::{Cue, FIERY, LIGHT, Live, Player, SMOOTH, Style};
use super::rng::Rng;
use super::sax::{self, Sax};

/// Which lane of the brass, or which saxophone, sits where.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Brass(usize),
    Sax(usize),
}

pub const fn place(seat: usize) -> Place {
    match seat {
        TRUMPET => Place::Brass(0),
        TRUMPET_2 => Place::Brass(1),
        TROMBONE => Place::Brass(2),
        TROMBONE_2 => Place::Brass(3),
        ALTO => Place::Sax(0),
        TENOR => Place::Sax(1),
        _ => Place::Sax(2),
    }
}

/// How long a note is meant to be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Phrasing {
    /// As long as the key is down.
    Natural = 0,
    /// Short, whatever the key does.
    Chop = 1,
    /// Hit, drop back and grow.
    Swell = 2,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rules {
    pub lineup: Lineup,
    pub voicing: Voicing,
    pub phrasing: Phrasing,
}

impl Default for Rules {
    fn default() -> Self {
        Self { lineup: Lineup::Five, voicing: Voicing::Smart, phrasing: Phrasing::Natural }
    }
}

/// Time to look at the whole chord before anybody blows, s. Reported to the
/// host.
pub const LOOK: f32 = 0.008;
/// Keys that come within this time of the first belong together, s.
const TOGETHER: f32 = 0.045;
/// Keys of an old chord that are still down after this time were meant, s.
const MEANT: f32 = 0.070;
/// Nobody plays shorter than this, s.
const SHORTEST: f32 = 0.065;
/// A stab, s.
const STAB: f32 = 0.115;
/// Harder than this is tongued, even without a gap.
const HARD: f32 = 0.62;

#[derive(Clone, Copy, Default, Debug)]
struct Key {
    /// Nothing: up.
    velocity: u8,
    /// A finger is on it, or only the pedal.
    finger: bool,
    /// Which handful it came with; whether it came by itself.
    grip: u32,
    alone: bool,
    /// Not played yet; and let go of before it was.
    fresh: bool,
    over: bool,
    /// Something newer has taken its place.
    behind: bool,
}

pub struct Band {
    pub brass: Section,
    pub saxes: [Sax; 3],
    desk: Desk,
    rng: Rng,
    keys: [Key; 128],
    grip: u32,
    /// Times in seconds of the band's own clock.
    clock: f64,
    gripped: f64,
    due: Option<f64>,
    check: Option<f64>,
    /// What each seat plays, or played last, and when it began and ended.
    pub parts: [Part; SEATS],
    begun: [f64; SEATS],
    ended: [f64; SEATS],
    pedal: bool,
    /// Where this section hears each note of the octave, cents.
    ear: [f32; 12],
    dt: f64,
}

impl Band {
    /// `fs`: the band's rate; the horns run at twice that.
    pub fn new(fs: f64, seed: u64) -> Self {
        let mut rng = Rng::new(seed.wrapping_add(41));
        let ear = std::array::from_fn(|_| rng.gauss().clamp(-2.0, 2.0));
        Self {
            brass: Section::new([Horn::Trumpet, Horn::Trumpet, Horn::Trombone, Horn::Trombone], fs, seed),
            saxes: [Sax::new(sax::ALTO, LIGHT, fs, seed + 1), Sax::new(sax::TENOR, SMOOTH, fs, seed + 2), Sax::new(sax::TENOR, FIERY, fs, seed + 3)],
            desk: Desk::new(),
            rng,
            keys: [Key::default(); 128],
            grip: 0,
            clock: 10.0,
            gripped: 0.0,
            due: None,
            check: None,
            parts: [Part::default(); SEATS],
            begun: [0.0; SEATS],
            ended: [0.0; SEATS],
            pedal: false,
            ear,
            dt: FINE as f64 / (2.0 * fs),
        }
    }

    pub fn player(&mut self, seat: usize) -> &mut Player {
        match place(seat) {
            Place::Brass(lane) => &mut self.brass.players[lane],
            Place::Sax(i) => &mut self.saxes[i].player,
        }
    }

    fn plays(&self, seat: usize) -> bool {
        match place(seat) {
            Place::Brass(lane) => self.brass.players[lane].note(),
            Place::Sax(i) => self.saxes[i].player.note(),
        }
        .is_some()
    }

    /// The note a seat is heard with, for the picture.
    pub fn heard(&self, seat: usize) -> Option<f32> {
        let g = match place(seat) {
            Place::Brass(lane) => &self.brass.now[lane],
            Place::Sax(i) => &self.saxes[i].now,
        };
        (g.sounding && !g.falling).then_some(g.key)
    }

    /// Loudest thing out of each horn just now, Pa at a metre.
    pub fn loud(&self) -> [f32; SEATS] {
        let brass = self.brass.loud();
        std::array::from_fn(|s| match place(s) {
            Place::Brass(lane) => brass[lane],
            Place::Sax(i) => self.saxes[i].loud(),
        })
    }

    pub fn is_idle(&self) -> bool {
        self.due.is_none() && self.check.is_none() && self.brass.is_idle() && self.saxes.iter().all(Sax::is_idle)
    }

    /// Everybody stops, at once.
    pub fn silence(&mut self) {
        self.brass.silence();
        self.saxes.iter_mut().for_each(Sax::silence);
        self.keys = [Key::default(); 128];
        self.pedal = false;
        self.due = None;
        self.check = None;
        self.parts = [Part::default(); SEATS];
    }

    pub fn note_on(&mut self, key: u8, velocity: u8) {
        let Some(k) = self.keys.get(usize::from(key)) else { return };
        if velocity == 0 {
            self.note_off(key);
            return;
        }
        // The same key twice within a handful is a second blow.
        let again = k.fresh;
        let joins = self.clock - self.gripped < f64::from(TOGETHER) && !again;
        if !joins {
            self.grip = self.grip.wrapping_add(1);
            self.gripped = self.clock;
        }
        let grip = self.grip;
        let mut alone = true;
        for (i, k) in self.keys.iter_mut().enumerate() {
            if k.velocity > 0 && k.grip == grip && i != usize::from(key) {
                k.alone = false;
                alone = false;
            }
        }
        self.keys[usize::from(key)] = Key { velocity: velocity.min(127), finger: true, grip, alone, fresh: true, over: false, behind: false };
        // Who comes late to a chord does not keep the others waiting.
        let look = if joins && self.due.is_none() { 0.0015 } else { LOOK };
        self.due = Some(self.due.unwrap_or(self.clock + f64::from(look)));
        self.check = None;
    }

    pub fn note_off(&mut self, key: u8) {
        let Some(k) = self.keys.get_mut(usize::from(key)) else { return };
        k.finger = false;
        if self.pedal || k.velocity == 0 {
            return;
        }
        if k.fresh {
            k.over = true;
        } else {
            *k = Key::default();
            self.let_go(key);
        }
    }

    pub fn pedal(&mut self, down: bool) {
        self.pedal = down;
        if !down {
            for key in 0..128u8 {
                if self.keys[usize::from(key)].velocity > 0 && !self.keys[usize::from(key)].finger {
                    self.note_off(key);
                }
            }
        }
    }

    /// Every key is up.
    pub fn all_off(&mut self) {
        self.pedal = false;
        for key in 0..128u8 {
            self.note_off(key);
        }
    }

    /// A key has come up: whoever plays it stops. A line goes back to the key
    /// it left, if that is still down.
    fn let_go(&mut self, key: u8) {
        let mut line = true;
        for seat in 0..SEATS {
            if self.parts[seat].velocity > 0 && self.parts[seat].key == key {
                self.end(seat, LOOK);
            } else if self.parts[seat].velocity > 0 {
                line = false;
            }
        }
        if line && self.due.is_none() && self.keys.iter().any(|k| k.velocity > 0) {
            // Fingers do not all come up at once.
            let back = self.keys.iter().any(|k| k.velocity > 0 && k.alone);
            for k in &mut self.keys {
                k.behind = false;
            }
            self.check = Some(self.clock + if back { 0.004 } else { f64::from(MEANT) });
        }
    }

    /// `seat` stops, not before it has played something worth hearing.
    fn end(&mut self, seat: usize, wait: f32) {
        let played = (self.clock - self.begun[seat]) as f32;
        let wait = wait.max(SHORTEST + LOOK - played);
        let loose = self.player(seat).ease;
        self.player(seat).stop(wait, loose);
        self.parts[seat].velocity = 0;
        self.ended[seat] = self.clock + f64::from(wait);
    }

    /// Who counts, out of everything that is down; `all`: whatever is still
    /// down was meant.
    fn active(&mut self, all: bool) -> [u8; 128] {
        let newest = self.grip;
        let single = self.keys.iter().any(|k| k.velocity > 0 && k.grip == newest && k.alone);
        for k in &mut self.keys {
            if k.velocity > 0 && k.grip != newest {
                let line = single && k.alone;
                let chord = !single && !(all && k.finger);
                if line || chord {
                    k.behind = true;
                } else if all && !k.alone {
                    k.behind = false;
                }
            }
        }
        std::array::from_fn(|i| if self.keys[i].behind { 0 } else { self.keys[i].velocity })
    }

    /// Everybody gets a part.
    fn deal(&mut self, rules: &Rules, style: &Style, soft: bool) {
        let active = self.active(soft);
        let long_ago = self.clock - 4.0;
        let last = std::array::from_fn(|s| if self.parts[s].velocity > 0 || self.ended[s] > long_ago { self.parts[s].pitch } else { 0 });
        let new = self.desk.arrange(&active, &last, rules.lineup, rules.voicing);
        let lead = new[TRUMPET];
        let vel = f32::from(new.iter().map(|p| p.velocity).max().unwrap_or(0)) / 127.0;
        let sounding: [bool; SEATS] = std::array::from_fn(|s| self.parts[s].velocity > 0 && self.plays(s));
        let rest = self.ended.iter().fold(0.0f64, |m, e| m.max(*e));
        let gap = if sounding.iter().any(|s| *s) { 0.0 } else { (self.clock - rest).max(0.0) as f32 };
        let cue = self.cue(lead.pitch, vel, gap, rules);
        let blowing = new.iter().filter(|p| p.velocity > 0).count().max(1);
        // Somebody has to be on time, and it is not always the trumpet.
        let on_time = (self.rng.uniform() * (blowing + 1) as f64) as usize;
        let mut nth = 0;
        for seat in 0..SEATS {
            let (was, part) = (self.parts[seat], new[seat]);
            if part.velocity == 0 {
                if was.velocity > 0 {
                    self.end(seat, 0.0);
                }
                continue;
            }
            let first = nth == on_time || (on_time == blowing && seat == TRUMPET);
            nth += 1;
            let fresh = self.keys[usize::from(part.key)].fresh;
            if sounding[seat] && was.pitch == part.pitch && !fresh {
                self.parts[seat] = Part { velocity: was.velocity, ..part };
                continue;
            }
            let v = f32::from(part.velocity) / 127.0;
            // One breath for as long as keys overlap, unless they are hit.
            let slur = sounding[seat] && was.pitch != part.pitch && (soft || v < HARD) && rules.phrasing != Phrasing::Chop;
            let mut cue = cue;
            cue.off += 3.0 * self.rng.gauss();
            self.parts[seat] = part;
            self.begun[seat] = self.clock;
            let loose = style.loose;
            let p = self.player(seat);
            p.ease = loose;
            p.show(f32::from(part.pitch), v, slur, 0.0, loose, first || slur, cue);
            if rules.phrasing == Phrasing::Chop {
                let long = STAB * (1.12 - 0.24 * v) * (1.0 + 0.10 * self.rng.gauss() * loose);
                self.player(seat).stop(long, 0.5 * loose);
                self.parts[seat].velocity = 0;
                self.ended[seat] = self.clock + f64::from(long);
            }
        }
        for key in 0..128u8 {
            let k = &mut self.keys[usize::from(key)];
            if k.fresh {
                k.fresh = false;
                if k.over {
                    *k = Key::default();
                    self.let_go(key);
                }
            }
        }
        // An old chord that somebody still holds comes back, softly.
        if !soft && self.keys.iter().any(|k| k.velocity > 0 && k.behind && !k.alone) {
            self.check = Some(self.gripped + f64::from(MEANT));
        }
    }

    /// How the next note is shown to everybody.
    fn cue(&mut self, lead: u8, vel: f32, gap: f32, rules: &Rules) -> Cue {
        let u = |r: &mut Rng| r.uniform() as f32;
        // After a rest there is time to come from below, and so there is on
        // the notes that matter.
        let deep = 0.10 + if gap > 0.30 { 0.16 } else { 0.0 } + if vel > 0.85 { 0.08 } else { 0.0 };
        let scoop = if u(&mut self.rng) < deep { 1.4 + 1.2 * u(&mut self.rng) } else { 0.20 + 0.55 * u(&mut self.rng) };
        let short = rules.phrasing == Phrasing::Chop;
        Cue {
            scoop: if short { 0.6 * scoop } else { scoop },
            push: 0.80 + 0.45 * u(&mut self.rng) + if short { 0.25 } else { 0.0 },
            off: 9.0 * self.ear[usize::from(lead) % 12] + 5.0 * self.rng.gauss(),
            lean: -0.35 + 0.55 * self.rng.gauss(),
            fall: 0.95 * u(&mut self.rng).sqrt(),
        }
    }

    /// One turn of the clock: `out` gets what each horn sends into the room,
    /// Pa at a metre, at twice the band's rate. Returns who is heard.
    pub fn run(&mut self, rules: &Rules, style: &Style, live: &Live, out: &mut [[f32; FINE]; SEATS]) -> [bool; SEATS] {
        self.clock += self.dt;
        if self.due.is_some_and(|t| t <= self.clock) {
            self.due = None;
            self.deal(rules, style, false);
        } else if self.check.is_some_and(|t| t <= self.clock) {
            self.check = None;
            self.deal(rules, style, true);
        }
        let mut heard = [false; SEATS];
        let mut lanes = [[0.0f32; FINE]; LANES];
        if self.brass.run(style, &[*live; LANES], &mut lanes) {
            for (seat, h) in heard.iter_mut().enumerate() {
                if let Place::Brass(l) = place(seat) {
                    out[seat] = lanes[l];
                    *h = true;
                }
            }
        }
        for (seat, h) in heard.iter_mut().enumerate() {
            if let Place::Sax(i) = place(seat) {
                *h = self.saxes[i].run(style, live, &mut out[seat]);
            }
        }
        heard
    }
}
