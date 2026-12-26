//! A person with a horn: what they do between reading a note and blowing
//! it. Lateness, tongue, slides, scoops, falls, vibrato, shakes, a voice in
//! the throat. Nothing here makes a sound; [`Gesture`] says what the mouth
//! is about to do, once per turn of the clock.

use super::quick::{exp, pow};
use super::rng::Rng;
use std::f32::consts::TAU;

/// How the band plays. The same for everybody; people differ by themselves.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Style {
    /// Harder or softer than the keys say, in steps (pp, mf, ff …).
    pub blow: f32,
    /// Tongue: breathed (0) to spat (1).
    pub attack: f32,
    /// Slurs: changed at once (0) or smeared (1).
    pub slide: f32,
    /// How far below the note one starts.
    pub scoop: f32,
    /// Released notes fall off.
    pub fall: f32,
    /// Cents either way.
    pub vibrato: f32,
    pub rate: f32,
    pub growl: f32,
    /// Hit, drop back and grow.
    pub swell: f32,
    /// How far from each other they are, in time and in tune.
    pub loose: f32,
    pub air: f32,
    /// How brassy the horns are, against the horns as built.
    pub edge: f32,
    /// Concert pitch, cents from 440.
    pub pitch: f32,
}

impl Default for Style {
    fn default() -> Self {
        Self { blow: 0.0, attack: 0.6, slide: 0.35, scoop: 0.25, fall: 0.0, vibrato: 14.0, rate: 5.4, growl: 0.0, swell: 0.0, loose: 0.35, air: 0.3, edge: 1.0, pitch: 0.0 }
    }
}

/// Knobs, wheels and pedals come in steps, and sometimes in leaps; people do
/// not. They follow in two goes of this many seconds.
const FOLLOWS: f32 = 0.007;
/// Semitones a second that take the valves as far as a slur does.
const HURRY: f32 = 60.0;

impl Style {
    /// Part of the way to `to`. What counts only when a note begins or ends
    /// is there at once, and so is the growl, which the hands see to.
    fn lean(&mut self, to: &Self, k: f32) {
        let was = *self;
        *self = *to;
        for (x, was) in [(&mut self.blow, was.blow), (&mut self.vibrato, was.vibrato), (&mut self.rate, was.rate), (&mut self.swell, was.swell), (&mut self.loose, was.loose), (&mut self.air, was.air), (&mut self.edge, was.edge), (&mut self.pitch, was.pitch)] {
            *x = was + k * (*x - was);
        }
    }
}

/// How everybody plays just now, on the way to how they were told to.
#[derive(Clone, Copy, Default, Debug)]
pub struct Mood([Style; 2]);

impl Mood {
    /// At once: there is nobody to hear it.
    pub fn set(&mut self, to: &Style) {
        self.0 = [*to; 2];
    }

    /// `dt` later.
    pub fn follow(&mut self, to: &Style, dt: f32) -> Style {
        let [half, there] = &mut self.0;
        half.lean(to, dt / FOLLOWS);
        there.lean(half, dt / FOLLOWS);
        *there
    }
}

/// What the hands and feet at the keyboard are doing right now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Live {
    /// Semitones.
    pub bend: f32,
    pub wheel: f32,
    pub press: f32,
    /// Breath or expression pedal, 1 when there is none.
    pub breath: f32,
}

impl Default for Live {
    fn default() -> Self {
        Self { bend: 0.0, wheel: 0.0, press: 0.0, breath: 1.0 }
    }
}

impl Live {
    /// Whatever is not a number is what it would be if nobody had touched it.
    pub fn sane(self) -> Self {
        let or = |x: f32, lo: f32, hi: f32, else_: f32| if x.is_finite() { x.clamp(lo, hi) } else { else_ };
        Self { bend: or(self.bend, -24.0, 24.0, 0.0), wheel: or(self.wheel, 0.0, 1.0, 0.0), press: or(self.press, 0.0, 1.0, 0.0), breath: or(self.breath, 0.0, 1.0, 1.0) }
    }

    fn lean(&mut self, to: &Self, k: f32) {
        self.bend += k * (to.bend - self.bend);
        self.wheel += k * (to.wheel - self.wheel);
        self.press += k * (to.press - self.press);
        self.breath += k * (to.breath - self.breath);
    }
}

/// What one of them shows the others before a note, so that five people make
/// one gesture of it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cue {
    /// Against what the control says: most notes begin where they are, a few
    /// come from far below.
    pub scoop: f32,
    /// How hard the tongue hits, against the control.
    pub push: f32,
    /// Where the section hears this note, cents.
    pub off: f32,
    /// What the breath does with a held note, steps after a third of a
    /// second.
    pub lean: f32,
    /// This note falls when it is let go of if the control says more than
    /// this.
    pub fall: f32,
}

impl Default for Cue {
    fn default() -> Self {
        Self { scoop: 1.0, push: 1.0, off: 0.0, lean: 0.0, fall: 0.0 }
    }
}

/// How a kind of player goes about it.
#[derive(Clone, Copy, Debug)]
pub struct Manner {
    /// Time a slur of one semitone and one of an octave take at the two ends
    /// of the slide control, s.
    pub slur: [[f32; 2]; 2],
    /// Semitones of the deepest scoop, and of a fall.
    pub scoop: f32,
    pub fall: f32,
    /// Vibrato against the control.
    pub vibrato: f32,
    /// How much of a slur is hidden by the tongue.
    pub tuck: f32,
    /// How much a valve on its way loses.
    pub leak: f32,
    /// Notes of the bass are let go of a little by themselves.
    pub droop: f32,
    /// Lateness against the control.
    pub late: f32,
    /// A reed stops at once when it is not blown enough; lips do not.
    pub reed: bool,
    /// How little a held note keeps still: the breath, relative, and the
    /// pitch, cents. From recorded notes, see docs/ACOUSTICS.md, §6.
    pub tremble: [f32; 2],
    /// How far from the middle a note may lie, and how far attention wanders
    /// while it is held, cents.
    pub sour: f32,
    pub wander: f32,
    /// A throat that is never quite open.
    pub rough: f32,
    /// How little the jaw keeps still on a reed, relative.
    pub bite: f32,
    /// How hard the tongue is, against the control.
    pub tongue: f32,
    /// How long a scoop takes, against that of the brass; and how long a
    /// note has to be there before it gets any vibrato, s.
    pub reach: f32,
    pub patience: f32,
}

pub const TRUMPETER: Manner = Manner {
    slur: [[0.018, 0.026], [0.060, 0.160]],
    scoop: 1.6,
    fall: 9.0,
    vibrato: 1.0,
    tuck: 0.0,
    leak: 0.30,
    droop: 0.0,
    late: 1.0,
    reed: false,
    tremble: [0.0050, 0.9],
    sour: 16.0,
    wander: 9.0,
    rough: 0.0,
    bite: 0.0,
    tongue: 1.0,
    reach: 1.0,
    patience: 0.22,
};
pub const TROMBONIST: Manner = Manner {
    slur: [[0.050, 0.095], [0.170, 0.420]],
    scoop: 3.2,
    fall: 8.0,
    vibrato: 0.9,
    tuck: 0.75,
    leak: 0.0,
    droop: 0.0,
    late: 1.0,
    reed: false,
    tremble: [0.0065, 1.2],
    sour: 16.0,
    wander: 9.0,
    rough: 0.0,
    bite: 0.0,
    tongue: 1.0,
    reach: 1.0,
    patience: 0.22,
};
pub const SAXOPHONIST: Manner = Manner {
    slur: [[0.012, 0.018], [0.050, 0.140]],
    scoop: 2.0,
    fall: 7.0,
    vibrato: 1.25,
    tuck: 1.3,
    leak: 0.0,
    droop: 0.0,
    late: 0.9,
    reed: true,
    tremble: [0.0045, 0.0],
    sour: 16.0,
    wander: 6.0,
    rough: 0.0,
    bite: 0.020,
    tongue: 1.0,
    reach: 0.68,
    patience: 0.30,
};
/// An alto is easily hit too hard.
pub const LIGHT: Manner = Manner { tongue: 0.62, bite: 0.016, sour: 18.0, ..SAXOPHONIST };
/// Two tenors, and nobody would take one for the other.
pub const SMOOTH: Manner = Manner { vibrato: 1.4, sour: 13.0, ..SAXOPHONIST };
pub const FIERY: Manner = Manner { vibrato: 0.9, sour: 17.0, late: 1.05, rough: 0.5, ..SAXOPHONIST };

/// What the mouth does during the next turn of the clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gesture {
    /// The note, on its way from the last one.
    pub key: f32,
    /// Where a slur is going, how far it is from where it began (keys), and
    /// how much of the way is behind it.
    pub to: f32,
    pub leap: f32,
    pub way: f32,
    /// Everything that is not the note: vibrato, bad ears.
    pub cents: f32,
    /// 0 pp, 1 mf, 2 ff.
    pub strength: f32,
    /// Pressure against what the strength asks for.
    pub breath: f32,
    /// 0: the tongue is in the way.
    pub tongue: f32,
    /// How much of it is let out, by somebody who has to go on blowing.
    pub ebb: f32,
    /// How far up a shake has got: from half way on it is another note.
    pub shake: f32,
    pub growl: f32,
    pub voice: f32,
    /// How much wider the jaw opens a reed than it means to, relative.
    pub bite: f32,
    pub leak: f32,
    /// The lips are let go of now.
    pub start: bool,
    /// Falling off a note: nobody listens to the pitch any more.
    pub falling: bool,
    /// Seconds since the note began.
    pub since: f32,
    pub sounding: bool,
}

/// A breath that is not quite steady, lips that are not quite still: much the
/// same in every octave from two to forty times a second.
#[derive(Clone, Copy, Default, Debug)]
struct Tremor([f32; 3]);

/// How long each part of it remembers, s.
const TREMOR: [f32; 3] = [0.064, 0.016, 0.004];

/// A jaw is heavier than a lip: s.
const JAW: [f32; 3] = [0.200, 0.080, 0.032];

impl Tremor {
    fn run(&mut self, rng: &mut Rng, by: &[[f32; 2]; 3]) -> f32 {
        for (x, [k, s]) in self.0.iter_mut().zip(by) {
            *x += k * (s * rng.bipolar() - *x);
        }
        self.0.iter().sum()
    }
}

#[derive(Clone, Copy, Debug)]
enum Do {
    Play { key: f32, vel: f32, slur: bool, cue: Cue },
    Stop,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Silent,
    /// The tongue is up; the breath waits behind it (s left).
    Ready(f32),
    Blowing,
    Leaving,
}

const QUEUE: usize = 12;

pub struct Player {
    pub manner: Manner,
    /// How loosely the last note was played: notes end as they began.
    pub ease: f32,
    dt: f32,
    rng: Rng,
    queue: [(f32, Do); QUEUE],
    queued: usize,
    state: State,
    /// The horn still rings with the last note (told by whoever hears it).
    pub rings: bool,
    /// Key and velocity of the note behind the tongue, and how it was shown.
    next: [f32; 2],
    cue: Cue,
    /// Where this player's fingers put every note of the octave, cents, and
    /// this one, for as long as it lasts.
    fingers: [f32; 12],
    lies: f32,
    /// What the hands do, half way to the horn, and as it has it.
    hands: [Live; 2],
    // The note.
    key: f32,
    vel: f32,
    from: f32,
    way: f32,
    time: f32,
    /// Semitones below, and the share of it left.
    scoop: f32,
    since: f32,
    gone: f32,
    // The body.
    breath: f32,
    tongue: f32,
    accent: f32,
    /// How quick tongue and breath are this time, against usual.
    quick: f32,
    /// Off by this much at the attack; off by this much all day; and where
    /// attention wanders, cents.
    miss: f32,
    seat: f32,
    drift: [f32; 2],
    /// How far a mind jumps in one turn of the clock.
    restless: f32,
    tremor: [Tremor; 3],
    trembles: [[f32; 2]; 3],
    jaws: [[f32; 2]; 3],
    /// Stronger or weaker than asked, steps.
    mood: f32,
    vib: f32,
    pace: f32,
    shake: f32,
    voice: f32,
    /// Usually late by this much of the control, s.
    habit: f32,
    fallen: f32,
    drop: f32,
    /// As it was when the note was let go of, when it began, and when the
    /// slur did: the time a fall takes, the time a scoop takes, and how much
    /// of the breath a slide hides.
    falls: f32,
    ebb: f32,
    settles: f32,
    tuck: f32,
    bent: f32,
    /// Whether the wheel has them shaking, how far up they are, and how much
    /// room that leaves for vibrato.
    shaking: bool,
    thrown: f32,
    sway: f32,
    /// Whether the last note fell, or stopped.
    pub now: Gesture,
}

/// Share of the way and size of a step, for noise of unit variance that
/// remembers itself for `t` seconds.
fn steps(dt: f32, t: f32) -> [f32; 2] {
    let k = dt / t;
    [k, (3.0 * (2.0 - k) / k).sqrt()]
}

fn smooth(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * u * (10.0 - u * (15.0 - 6.0 * u))
}

impl Player {
    pub fn new(manner: Manner, dt: f32, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let seat = 7.0 * rng.gauss().clamp(-2.0, 2.0);
        let habit = 0.5 + 0.5 * rng.bipolar();
        let fingers = std::array::from_fn(|_| rng.gauss().clamp(-2.0, 2.0));
        Self {
            manner,
            ease: 0.0,
            dt,
            rng,
            queue: [(0.0, Do::Stop); QUEUE],
            queued: 0,
            state: State::Silent,
            rings: false,
            next: [60.0, 0.7],
            cue: Cue::default(),
            fingers,
            lies: 0.0,
            hands: [Live::default(); 2],
            key: 60.0,
            vel: 0.7,
            from: 60.0,
            way: 1.0,
            time: 0.0,
            scoop: 0.0,
            since: 0.0,
            gone: 0.0,
            breath: 0.0,
            tongue: 0.0,
            accent: 0.0,
            quick: 1.0,
            miss: 0.0,
            seat,
            drift: [0.0; 2],
            restless: (2.0 * 0.35 / dt).sqrt(),
            tremor: [Tremor::default(); 3],
            trembles: TREMOR.map(|t| steps(dt, t)),
            jaws: JAW.map(|t| steps(dt, t)),
            mood: 0.0,
            vib: 0.0,
            pace: 1.0,
            shake: 0.0,
            voice: 0.0,
            habit,
            fallen: 0.0,
            falls: 0.0,
            ebb: 1.0,
            settles: 0.05,
            tuck: 0.0,
            bent: 0.0,
            shaking: false,
            thrown: 0.0,
            sway: 1.0,
            drop: 0.0,
            now: Gesture::default(),
        }
    }

    /// Late by how much this time, s. `first`: somebody has to be on time.
    fn lateness(&mut self, loose: f32, first: bool) -> f32 {
        if first {
            return 0.0;
        }
        self.manner.late * loose * (0.030 * self.habit + 0.010 * self.rng.gauss().abs())
    }

    pub fn play(&mut self, key: f32, vel: f32, slur: bool, wait: f32, loose: f32, first: bool) {
        self.show(key, vel, slur, wait, loose, first, Cue::default());
    }

    /// The same, as it was shown.
    pub fn show(&mut self, key: f32, vel: f32, slur: bool, wait: f32, loose: f32, first: bool, cue: Cue) {
        let late = self.lateness(loose, first);
        self.push(wait + late, Do::Play { key, vel, slur, cue });
    }

    pub fn stop(&mut self, wait: f32, loose: f32) {
        let late = 0.6 * self.lateness(loose, false);
        self.push(wait + late, Do::Stop);
    }

    fn push(&mut self, wait: f32, what: Do) {
        // A new note does away with whatever was still to come after it.
        let mut kept = 0;
        for i in 0..self.queued {
            if self.queue[i].0 < wait {
                self.queue[kept] = self.queue[i];
                kept += 1;
            }
        }
        self.queued = kept.min(QUEUE - 1);
        self.queue[self.queued] = (wait, what);
        self.queued += 1;
    }

    pub fn silence(&mut self) {
        self.queued = 0;
        self.state = State::Silent;
        self.breath = 0.0;
        self.tongue = 0.0;
        self.now = Gesture::default();
    }

    /// Neither blowing nor about to.
    pub fn is_idle(&self) -> bool {
        self.state == State::Silent && self.queued == 0
    }

    /// The note being played or about to be, if any.
    pub fn note(&self) -> Option<f32> {
        (0..self.queued).rev().find_map(|i| if let Do::Play { key, .. } = self.queue[i].1 { Some(key) } else { None }).or(match self.state {
            State::Ready(_) => Some(self.next[0]),
            State::Blowing => Some(self.key),
            _ => None,
        })
    }

    fn begin(&mut self, what: Do, style: &Style) {
        match what {
            Do::Stop => {
                if matches!(self.state, State::Ready(_)) {
                    self.state = State::Silent;
                } else if self.state == State::Blowing {
                    self.state = State::Leaving;
                    self.gone = 0.0;
                    self.fallen = 0.0;
                    // Not every note falls, and a stab hardly ever.
                    let fall = if self.cue.fall < style.fall && self.since > 0.15 - 0.10 * style.fall { 0.35 + 0.65 * style.fall } else { 0.0 };
                    self.falls = fall;
                    self.drop = if fall > 0.0 { fall * self.manner.fall * (0.8 + 0.4 * self.rng.uniform() as f32) } else { 0.0 };
                }
            }
            Do::Play { key, vel, slur, cue } => {
                let sounding = matches!(self.state, State::Blowing) || (self.state == State::Leaving && self.gone < 0.02);
                if slur && sounding {
                    let here = self.pitch();
                    self.vel = vel;
                    self.from = here;
                    self.key = key;
                    self.way = 0.0;
                    let far = ((key - here).abs() / 12.0).clamp(0.05, 1.5);
                    let [quick, slow] = self.manner.slur;
                    let time = |k: usize| quick[k] * (slow[k] / quick[k]).powf(style.slide);
                    self.time = (time(0) + (time(1) - time(0)) * far) * (0.9 + 0.2 * self.rng.uniform() as f32);
                    self.tuck = self.manner.tuck * (1.0 - style.slide).powi(2);
                    self.scoop = 0.0;
                    self.cue = cue;
                    self.lies = self.place(key, style);
                    self.state = State::Blowing;
                    return;
                }
                // Straight from the last note, the tongue has to come up
                // first, and until it has, that one is what is heard.
                self.next = [key, vel];
                self.cue = cue;
                self.state = State::Ready(match self.state {
                    State::Ready(left) => left,
                    _ if sounding => 0.010,
                    _ if self.rings => 0.0045,
                    _ => 0.0,
                });
            }
        }
    }

    /// How far from the middle of the note this player hears it, cents.
    fn place(&mut self, key: f32, style: &Style) -> f32 {
        let own = self.fingers[(key.max(0.0) as usize) % 12];
        style.loose * (self.manner.sour * (0.75 * own + 0.65 * self.rng.gauss().clamp(-2.0, 2.0)) + self.cue.off)
    }

    /// The tongue lets go of the next note.
    fn speak(&mut self, style: &Style) {
        let [key, vel] = self.next;
        self.key = key;
        self.from = key;
        self.vel = vel;
        self.way = 1.0;
        self.mood = (0.10 + 0.30 * style.loose) * self.rng.gauss().clamp(-2.0, 2.0);
        self.quick = exp(-0.55 * style.loose * self.rng.gauss());
        self.miss = (6.0 + 26.0 * style.loose) * self.rng.gauss().clamp(-1.8, 1.2);
        self.lies = self.place(key, style);
        let scoop = style.scoop * self.cue.scoop;
        self.scoop = scoop * self.manner.scoop * (0.55 + 0.45 * self.rng.uniform() as f32) * (0.4 + 0.6 * vel);
        self.settles = (0.022 + 0.055 * scoop.min(1.0)) * self.manner.reach;
        self.pace = 0.93 + 0.14 * self.rng.uniform() as f32;
        self.vib = 0.0;
        self.shake = 0.0;
        self.thrown = 0.0;
        self.since = 0.0;
        self.accent = 0.16 * style.attack * self.manner.tongue * self.cue.push * (0.35 + 0.65 * vel);
        self.tongue = 0.0;
        if self.manner.reed {
            // The breath waits behind the tongue.
            self.breath = self.breath.max(style.attack * self.manner.tongue);
        }
        self.state = State::Blowing;
    }

    fn pitch(&self) -> f32 {
        self.from + (self.key - self.from) * smooth(self.way)
    }

    /// One turn of the clock.
    pub fn tick(&mut self, style: &Style, live: &Live) -> Gesture {
        let dt = self.dt;
        let mut i = 0;
        while i < self.queued {
            if self.queue[i].0 <= 0.0 {
                let what = self.queue[i].1;
                self.queue.copy_within(i + 1..self.queued, i);
                self.queued -= 1;
                self.begin(what, style);
            } else {
                self.queue[i].0 -= dt;
                i += 1;
            }
        }
        let mut want = *live;
        want.press = (style.growl * (1.0 + 2.0 * self.manner.rough) + live.press).min(1.0);
        if self.now.sounding {
            let k = dt / FOLLOWS;
            let [half, there] = &mut self.hands;
            half.lean(&want, k);
            there.lean(half, k);
        } else {
            self.hands = [want; 2];
            self.bent = want.bend;
        }
        let live = self.hands[1];
        let mut start = false;
        if let State::Ready(left) = self.state {
            if left <= 0.0 {
                self.speak(style);
                start = true;
            } else {
                self.state = State::Ready(left - dt);
            }
        }
        if self.state == State::Silent {
            self.breath = 0.0;
            self.tongue = 0.0;
            self.now = Gesture { key: self.key, to: self.key, way: 1.0, ..Gesture::default() };
            return self.now;
        }
        // Breath and tongue. A reed is blown to the end of a fall, and what
        // ebbs is the sound.
        let dropping = self.state == State::Leaving && self.drop > 0.0;
        let (want, time) = match self.state {
            State::Ready(_) => (1.0, 0.004),
            State::Blowing => (1.0, (0.0022 + 0.030 * (1.0 - style.attack * self.manner.tongue).powi(2)) / self.quick),
            _ if dropping => (f32::from(self.manner.reed), 0.10 + 0.25 * self.falls),
            _ => (0.0, 0.016),
        };
        self.breath += (1.0 - exp(-dt / time)) * (want - self.breath);
        self.ebb = if dropping && self.manner.reed { self.ebb * exp(-dt / time) } else { (self.ebb + dt / 0.010).min(1.0) };
        let (open, quick) = match self.state {
            State::Ready(_) => (0.0, 0.0018),
            State::Blowing => (1.0, (0.0012 + 0.012 * (1.0 - style.attack * self.manner.tongue).powi(2)) / self.quick),
            // A short note is stopped, a fall is not.
            _ => (if dropping { 1.0 } else { 0.25 }, 0.012),
        };
        self.tongue += (1.0 - exp(-dt / quick)) * (open - self.tongue);
        // The way from the last note.
        let mut leak = 0.0;
        let mut tuck = 1.0;
        if self.way < 1.0 {
            self.way = (self.way + dt / self.time).min(1.0);
            let mid = (std::f32::consts::PI * self.way).sin();
            leak = self.manner.leak * mid;
            tuck = (1.0 - self.tuck * mid * mid).max(0.0);
        }
        // A bent note is the note that it is bent to. In a hurry, valves are
        // half way down in between.
        let rush = (live.bend - self.bent).abs() / dt;
        self.bent = live.bend;
        leak = f32::max(leak, self.manner.leak * (rush / HURRY).min(1.0));
        self.since += dt;
        self.accent *= exp(-dt / 0.055);
        let mut key = self.pitch() + live.bend;
        let scoop = self.scoop * exp(-self.since / self.settles);
        key -= scoop;
        if self.state == State::Leaving {
            self.gone += dt;
            if dropping {
                let u = self.gone / (0.16 + 0.30 * self.falls);
                self.fallen = self.drop * u * u / (0.35 + 0.65 * u);
                key -= self.fallen;
            }
            if self.breath.min(self.ebb) < 0.02 {
                self.state = State::Silent;
            }
        }
        // The ear settles the note; the mind wanders.
        self.miss *= exp(-dt / 0.085);
        let k = dt / 0.35;
        self.drift[0] += k * (self.rng.gauss() * self.restless - self.drift[0]);
        self.drift[1] += k * (self.drift[0] - self.drift[1]);
        let loose = 0.25 + 0.75 * style.loose;
        let mut cents = style.pitch + self.miss + self.lies + loose * (self.seat + self.manner.wander * self.drift[1]);
        // As still as in a laboratory with Loose where it is at first; a
        // machine with none of it.
        let still = (style.loose / 0.35).min(0.45 + 0.55 * style.loose / 0.35);
        let [puff, lips, jaw] = &mut self.tremor;
        let [puff, lips] = [puff, lips].map(|t| still * t.run(&mut self.rng, &self.trembles));
        let jaw = still * jaw.run(&mut self.rng, &self.jaws);
        cents += self.manner.tremble[1] * lips;
        // Past the middle, the wheel shakes: up to the resonance above and
        // back, as long on one as on the other, and the faster the further.
        // Not on the way to another note, and not when it has been let go of.
        self.shaking = live.wheel > if self.shaking { 0.50 } else { 0.58 };
        self.shake = if self.shaking && self.way >= 1.0 && self.state == State::Blowing { (self.shake + dt * self.pace * (4.4 + 2.4 * live.wheel)).fract() } else { 0.0 };
        let up = 0.5 - 0.5 * (TAU * self.shake).cos();
        if self.state == State::Blowing {
            self.thrown += (up - self.thrown).clamp(-dt / 0.030, dt / 0.030);
        }
        self.sway += (f32::from(!self.shaking) - self.sway).clamp(-dt / 0.060, dt / 0.060);
        // Vibrato: once the note is there. The wheel asks for more.
        let deep = (style.vibrato * self.manner.vibrato + 34.0 * (live.wheel * 2.0).min(1.0) * self.manner.vibrato.max(0.5)) * self.sway;
        let grown = ((self.since - self.manner.patience) / 0.35).clamp(0.0, 1.0);
        self.vib = (self.vib + dt * style.rate * self.pace * (1.0 + 0.03 * self.drift[1])).fract();
        let wave = (TAU * self.vib).sin();
        cents += deep * grown * wave;
        // A voice below the note, never quite in tune with it.
        let growl = live.press;
        let sung = super::mouth::hz(key) * 0.5;
        let sung = if sung > 230.0 { 0.5 * sung } else { sung } * 1.045;
        self.voice += dt * 8.0 * (sung.clamp(62.0, 240.0) * (1.0 + 0.02 * self.drift[0]) - self.voice);
        // Strength: what the key says, what the breath says, how the note
        // goes on.
        let hit = 1.0 - 0.75 * style.swell * (1.0 - exp(-(self.since - 0.06).max(0.0) / 0.08)) * (1.0 - ((self.since - 0.15) / 1.3).clamp(0.0, 1.0));
        let droop = 1.0 - self.manner.droop * (1.0 - exp(-self.since / 0.30));
        // A held note leans one way or the other; which, was shown.
        let lean = self.cue.lean * style.loose * smooth((self.since - 0.06) / 0.45);
        let level = strength_of(self.vel) + style.blow + lean + self.mood + 0.05 * self.drift[1] + 0.35 * style.swell * ((self.since - 0.9) / 0.8).clamp(0.0, 1.0);
        // A reed is hit harder than it is held.
        let level = level - if self.manner.reed { 0.33 * (1.0 - exp(-self.since / 0.12)) } else { 0.0 };
        let strength = (level + 0.8) * hit * droop - 0.8 + 0.04 * grown * wave * (deep / 20.0).min(2.0);
        let bellows = live.breath.clamp(0.0, 1.0);
        let strength = if bellows < 1.0 { (strength + 1.0) * pow(bellows, 0.8) - 1.0 } else { strength };
        let gate = (bellows * 12.0).min(1.0);
        self.now = Gesture {
            key,
            to: self.key + live.bend,
            leap: (self.key - self.from).abs(),
            way: self.way,
            cents,
            strength,
            breath: self.breath * (1.0 + self.accent + if self.manner.reed { 0.30 * exp(-self.since / 0.014) } else { 0.0 }) * gate * (1.0 + self.manner.tremble[0] * puff),
            tongue: self.tongue * tuck,
            ebb: self.ebb,
            shake: self.thrown,
            growl,
            voice: self.voice,
            bite: self.manner.bite * jaw,
            leak,
            start,
            falling: self.state == State::Leaving,
            since: self.since,
            sounding: true,
        };
        self.now
    }
}

/// How open a horn is for a tongue that is this far out of the way: shut some
/// time before it lets go, open as soon as it is not in front of the lips.
pub fn open(tongue: f32) -> f32 {
    ((tongue - 0.045) / 0.2).clamp(0.0, 1.0)
}

/// From a key's velocity (0 … 1) to a strength: the street starts at mf.
pub fn strength_of(vel: f32) -> f32 {
    -0.2 + 2.7 * pow(vel.clamp(0.0, 1.0), 1.15)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 16.0 / 48_000.0;

    fn run(p: &mut Player, s: &Style, secs: f32) -> Vec<Gesture> {
        (0..(secs / DT) as usize).map(|_| p.tick(s, &Live::default())).collect()
    }

    #[test]
    fn a_slur_does_not_start_again_and_arrives() {
        let s = Style { loose: 0.0, scoop: 0.0, ..Style::default() };
        let mut p = Player::new(TROMBONIST, DT, 5);
        p.play(58.0, 0.8, false, 0.0, 0.0, true);
        let a = run(&mut p, &s, 0.4);
        assert_eq!(a.iter().filter(|g| g.start).count(), 1);
        p.play(62.0, 0.8, true, 0.0, 0.0, true);
        let b = run(&mut p, &s, 0.5);
        assert!(b.iter().all(|g| !g.start && g.sounding));
        assert!((b[b.len() - 1].key - 62.0).abs() < 1e-3);
        assert!(b.windows(2).all(|w| w[1].key >= w[0].key - 1e-4), "goes back on its way up");
        p.play(62.0, 0.8, false, 0.0, 0.0, true);
        let c = run(&mut p, &s, 0.2);
        assert_eq!(c.iter().filter(|g| g.start).count(), 1, "a tongued note starts");
        assert!(c.iter().any(|g| g.tongue < 0.1), "without a tongue");
    }

    #[test]
    fn a_stopped_note_ends_and_a_falling_one_falls() {
        for fall in [0.0, 1.0] {
            let s = Style { fall, ..Style::default() };
            let mut p = Player::new(TRUMPETER, DT, 9);
            p.play(70.0, 0.9, false, 0.0, 0.0, true);
            run(&mut p, &s, 0.3);
            p.stop(0.0, 0.0);
            let g = run(&mut p, &s, 1.6);
            assert!(p.is_idle());
            let low = g.iter().filter(|g| g.sounding).fold(99.0f32, |m, g| m.min(g.key));
            assert!(if fall > 0.0 { low < 64.0 } else { low > 69.5 }, "fall {fall}: down to {low}");
        }
    }
}
