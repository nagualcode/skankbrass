//! Horns and the people who blow them: up to four to a [`Section`], each a
//! [`Player`] whose gestures are turned into breath, lips and tube.

use super::horn::{Attack, Breath, Buzz, FINE, LANES, Pack};
use super::mouth::{Horn, Mouth, hz};
use super::player::{Gesture, Live, Manner, Player, Style, TROMBONIST, TRUMPETER, open};
use super::quick::{exp, exp2};

/// The part of playing that needs an ear: which resonance one is on, how
/// far out the slide is, whether that was the note.
struct Lip {
    mouth: &'static Mouth,
    n: u8,
    /// Correction the ear has asked for, cents, and the squeeze that gets a
    /// player back who has landed on the wrong resonance.
    ear: f32,
    grip: f32,
    lost: f32,
    at: f32,
    tube: f32,
    /// Between two steps of the ladder the breath gives way for a moment.
    pause: f32,
    /// What is left of the last note's end before that, s.
    hush: f32,
    over: bool,
    /// Thrown to the resonance above by a shake, or on the way there or back.
    up: bool,
    thrown: bool,
}

/// The ear corrects no further than this, cents.
const EAR: f32 = 60.0;
/// Time it takes to shut a horn between two steps of the ladder, s, and how
/// long it stays shut before the next note is let into it.
const HUSH: f32 = SHUTS + SHUT;
const SHUT: f32 = 0.0015;
const SHARE: f32 = 0.6;
/// How much of the next note is there at once when lips are thrown to it by a
/// shake, and how much of the breath gives way.
const THROWN: [f32; 2] = [0.85, 0.6];
/// Where lips cannot be thrown anywhere, hands shake the horn: by so many
/// cents.
const WAG: f32 = 110.0;
/// A horn that still says this much, Pa, is shut before the next note. Not
/// much: there is more in the tube than gets out of it.
pub const RINGS: f32 = 0.004;
/// How long it is remembered to have said so, s.
pub const FADES: f32 = 0.020;
/// Whatever shuts a horn, it takes at least this long, s.
const SHUTS: f32 = 0.003;

impl Lip {
    fn new(h: Horn) -> Self {
        Self { mouth: Mouth::of(h), n: 4, ear: 0.0, grip: 1.0, lost: 0.0, at: 0.0, tube: 0.0, pause: 0.0, hush: 0.0, over: false, up: false, thrown: false }
    }

    /// The resonance for the end of a slur. Valves have one for every key.
    /// An arm stays on the one it has, if the note is near and there is
    /// slide for it: that is a smear.
    fn step(&self, g: &Gesture, s: &Style) -> u8 {
        let m = self.mouth;
        let near = g.leap <= 2.5 + 6.0 * s.slide && g.to < 69.0;
        if m.horn == Horn::Trombone && near && (0.0..1.25).contains(&m.tube(self.n, hz(g.to), 1.0)) { self.n } else { m.resonance(g.to) }
    }

    /// What the gesture asks of this horn; and, when the tongue lets go, how
    /// the note begins.
    fn shape(&mut self, g: &Gesture, s: &Style, dt: f32) -> (Breath, Option<Attack>) {
        let m = self.mouth;
        let d = g.strength;
        self.over &= g.way < 1.0 && !g.start;
        // Half way through a slur the lips take the next step of the ladder,
        // if that is where the new note is.
        // It takes a moment, for which the horn is shut. A shake is the same
        // with nobody's fingers moving, up a step and down again; and so is a
        // note that is bent up and away.
        let up = if g.falling { self.up } else { g.shake > 0.5 && g.way >= 1.0 && m.shakes(self.n) };
        let mut step = false;
        if g.start {
            self.hush = 0.0;
        } else if self.hush > 0.0 {
            self.hush -= dt;
            step = self.hush <= 0.0;
        } else if g.way >= 1.0 && up != self.up {
            (self.hush, self.thrown) = (HUSH, true);
        } else if g.way < 1.0 && g.way >= 0.5 && (self.up || self.step(g, s) != self.n) || g.way >= 1.0 && !g.falling && g.tongue > 0.5 && m.leaves(self.n, g.to) {
            (self.hush, self.thrown) = (HUSH, false);
        }
        if step && self.thrown {
            self.up = up;
        } else if g.start || step {
            self.up = false;
            self.n = if step { self.step(g, s) } else { m.resonance(g.to) };
            self.ear *= 0.5;
            self.grip = 1.0;
            self.lost = 0.0;
            self.over = step;
        }
        // There is nothing between two steps: past it, this is the new note.
        let f0 = hz(if self.over { g.to } else { g.key });
        if g.way >= 1.0 && self.hush <= 0.0 {
            self.n = m.follow(self.n, f0, d);
        }
        let wag = if self.up || m.shakes(self.n) { 0.0 } else { WAG * g.shake };
        let f = f0 * exp2((g.cents + wag) / 1200.0);
        let want = m.tube(self.n, f * exp2(self.ear / 1200.0), d);
        // An arm moves at a few metres a second, a valve at once.
        let most = if m.horn == Horn::Trombone { 9.0 } else { 40.0 } * dt;
        // Between two notes the tongue hides it, and there is time.
        self.tube = if g.start || step { want } else { self.tube + (want - self.tube).clamp(-most, most) };
        // The tube knows nothing of a shake.
        let f = if self.up { m.sounds(self.n + 1, self.tube, d) } else { f };
        // A fall lets the lips go and the tube only half follow: down the
        // stairs, not down the banister.
        let mut b = m.breath(f, d);
        let share = match (step, self.thrown) {
            (true, true) => THROWN[0],
            (true, false) => SHARE,
            _ => 0.18 + 0.70 * s.attack,
        };
        let start = (g.start || step).then(|| m.attack(f, &b, share));
        self.pause = if step { if self.thrown { THROWN[1] } else { 1.0 } } else { self.pause * exp(-dt / 0.006) };
        b.pressure *= g.breath * (1.0 - self.pause);
        b.width *= g.tongue * (1.0 - self.pause);
        b.open = if self.hush > 0.0 { (self.hush - SHUT).max(0.0) / (HUSH - SHUT) } else { open(g.tongue) * (1.0 - self.pause) };
        b.lips *= self.grip;
        self.at = f;
        b.extra = self.tube;
        b.leak = g.leak;
        b.growl = 0.85 * g.growl;
        b.voice = g.voice;
        b.air = 0.08 * s.air * s.air;
        b.edge *= s.edge;
        (b, start)
    }

    /// Compare what the lips do with what was meant.
    fn listen(&mut self, buzz: &mut Buzz, g: &Gesture, fs: f32) {
        // On the way to another note there is nothing to compare with.
        if !g.sounding || g.falling || g.way < 1.0 || g.shake > 0.02 || g.since < 0.03 {
            buzz.forget();
            return;
        }
        let least = (0.030 * self.at).ceil().max(3.0) as u32;
        let Some(f) = buzz.take(least, fs) else { return };
        let off = 1200.0 * (f / self.at).log2();
        let took = least as f32 / self.at;
        if off.abs() < 130.0 {
            self.lost = 0.0;
            self.ear = (self.ear - off * (took / 0.11).min(0.5)).clamp(-EAR, EAR);
            self.grip += (1.0 - self.grip) * (took / 0.8).min(1.0);
        } else if g.since > 0.06 {
            // On the wrong step of the ladder: squeeze or let go.
            self.lost += took;
            if self.lost > 0.05 {
                self.grip = (self.grip * if off > 0.0 { 0.965 } else { 1.035 }).clamp(0.80, 1.25);
            }
        }
    }
}

pub struct Section {
    pack: Pack,
    pub horns: [Horn; LANES],
    pub players: [Player; LANES],
    lips: [Lip; LANES],
    pub breath: [Breath; LANES],
    pub now: [Gesture; LANES],
    rung: [f32; LANES],
    fade: f32,
    dt: f32,
    quiet: u32,
    asleep: bool,
}

fn manner(h: Horn) -> Manner {
    match h {
        Horn::Trumpet => TRUMPETER,
        Horn::Trombone => TROMBONIST,
    }
}

impl Section {
    /// `fs`: the band's rate; the horns run at twice that.
    pub fn new(horns: [Horn; LANES], fs: f64, seed: u64) -> Self {
        let dt = (FINE as f64 / (2.0 * fs)) as f32;
        Self {
            pack: Pack::new(horns.map(|h| Mouth::of(h).spec), 2.0 * fs, seed as u32 ^ 0x2B2B),
            horns,
            players: std::array::from_fn(|l| Player::new(manner(horns[l]), dt, seed.wrapping_add(l as u64 * 7919))),
            lips: horns.map(Lip::new),
            breath: [Breath::default(); LANES],
            now: [Gesture::default(); LANES],
            rung: [0.0; LANES],
            fade: exp(-dt / FADES),
            dt,
            quiet: 0,
            asleep: true,
        }
    }

    pub fn silence(&mut self) {
        self.pack.clear();
        for p in &mut self.players {
            p.silence();
        }
        for l in &mut self.lips {
            l.ear = 0.0;
            l.at = 0.0;
        }
        self.breath = [Breath::default(); LANES];
        self.now = [Gesture::default(); LANES];
        self.rung = [0.0; LANES];
        self.asleep = true;
    }

    pub fn is_idle(&self) -> bool {
        self.asleep && self.players.iter().all(Player::is_idle)
    }

    /// Loudest thing out of each bell just now, Pa at a metre.
    pub fn loud(&self) -> [f32; LANES] {
        if self.asleep { [0.0; LANES] } else { self.pack.loud }
    }

    /// One turn of the clock. Returns false, and leaves `out` alone, if
    /// nobody makes a sound.
    pub fn run(&mut self, style: &Style, live: &[Live; LANES], out: &mut [[f32; FINE]; LANES]) -> bool {
        if self.is_idle() {
            return false;
        }
        for l in 0..LANES {
            // The loudest of the last period or so: a wave goes through zero.
            self.rung[l] = self.pack.loud[l].max(self.rung[l] * self.fade);
            self.players[l].rings = self.rung[l] > RINGS;
            let g = self.players[l].tick(style, &live[l]);
            let fresh = !self.now[l].sounding;
            self.now[l] = g;
            if g.sounding {
                let (mut b, attack) = self.lips[l].shape(&g, style, self.dt);
                if attack.is_none() {
                    b.open = b.open.max(self.breath[l].open - self.dt / SHUTS);
                }
                self.breath[l] = b;
                if fresh || attack.is_some() {
                    self.pack.place(l, b.extra);
                }
                if let Some(a) = attack {
                    self.pack.start(l, &a, !g.start);
                }
            } else {
                // Lips at rest, tube as it was, the horn rings out.
                self.breath[l] = Breath { pressure: 0.0, growl: 0.0, air: 0.0, width: self.breath[l].width * 0.9, ..self.breath[l] };
            }
        }
        self.pack.run(&self.breath, out);
        let rate = self.pack.rate() as f32;
        for (l, lip) in self.lips.iter_mut().enumerate() {
            lip.listen(&mut self.pack.buzz[l], &self.now[l], rate);
        }
        if self.players.iter().all(Player::is_idle) && (0..LANES).all(|l| self.pack.still(l)) {
            self.quiet += 1;
            if self.quiet as f32 * self.dt > 0.25 {
                self.silence();
            }
        } else {
            self.quiet = 0;
            self.asleep = false;
        }
        true
    }

    /// The ear's correction, for the workbench.
    pub fn ear(&self, lane: usize) -> (u8, f32, f32) {
        (self.lips[lane].n, self.lips[lane].ear, self.lips[lane].grip)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Whatever is in a horn when nobody blows it dies away.
    #[test]
    fn left_alone_it_falls_silent() {
        let st = Style { loose: 0.0, ..Style::default() };
        for (h, keys) in [(Horn::Trumpet, 52..88), (Horn::Trombone, 35..77)] {
            for key in keys.step_by(3) {
                let mut s = Section::new([h, Horn::Trumpet, Horn::Trumpet, Horn::Trumpet], 48_000.0, 1);
                s.players[0].play(key as f32, 0.9, false, 0.0, 0.0, true);
                let mut b = [[0.0f32; FINE]; LANES];
                let mut top = 0.0f32;
                for i in 0..9000 {
                    if i == 600 {
                        s.players[0].stop(0.0, 0.0);
                    }
                    if s.run(&st, &[Live::default(); LANES], &mut b) && (300..600).contains(&i) {
                        top = b[0].iter().fold(top, |m, x| m.max(x.abs()));
                    }
                }
                assert!(top > 0.1 && top < 90.0, "{h:?} {key}: {top} Pa");
                assert!(s.is_idle(), "{h:?} {key} still at {} Pa", s.loud()[0]);
            }
        }
    }

    /// Which resonance a note lands on is decided in its first moments, and
    /// the wrong one is a semitone or two away. The ear says where it is: as
    /// long as it has not run out of what it can correct, that was the note.
    #[test]
    fn notes_and_slurs_land_where_they_should() {
        let st = Style { loose: 0.0, scoop: 0.0, vibrato: 0.0, ..Style::default() };
        for (h, keys) in [(Horn::Trumpet, 54..87), (Horn::Trombone, 38..76)] {
            for from in keys.clone().step_by(4) {
                for by in [-7, -3, -2, -1, 1, 2, 5, 12] {
                    let to = from + by;
                    if !keys.contains(&to) {
                        continue;
                    }
                    let mut s = Section::new([h, Horn::Trumpet, Horn::Trumpet, Horn::Trumpet], 48_000.0, 3 + from as u64);
                    let mut b = [[0.0f32; FINE]; LANES];
                    s.players[0].play(from as f32, 0.6, false, 0.0, 0.0, true);
                    for i in 0..3600 {
                        if i == 1500 {
                            assert!(s.lips[0].ear.abs() < 45.0, "{h:?} {from}: {:+.0} cents of help", s.lips[0].ear);
                            s.players[0].play(to as f32, 0.6, true, 0.0, 0.0, true);
                        }
                        s.run(&st, &[Live::default(); LANES], &mut b);
                    }
                    assert!(s.lips[0].ear.abs() < 45.0, "{h:?} {from} to {to}: {:+.0} cents of help", s.lips[0].ear);
                }
            }
        }
    }

    /// What a tick would be heard by: differences take the bass away, two
    /// slack springs what only bats hear.
    #[derive(Default)]
    pub struct Treble([f32; 6]);

    impl Treble {
        pub fn of(&mut self, x: f32) -> f32 {
            let mut x = x;
            let (soft, hard) = self.0.split_at_mut(2);
            for s in soft {
                *s += 0.5 * (x - *s);
                x = *s;
            }
            for d in hard {
                (x, *d) = (x - *d, x);
            }
            x.abs()
        }
    }

    /// Notes that follow one another do not tick, whether on one breath,
    /// tongued, or a moment after the last one has stopped: above five
    /// kilohertz the seam is hardly more than either note.
    #[test]
    fn a_new_note_does_not_tick() {
        use Horn::{Trombone, Trumpet};
        let st = Style { loose: 0.0, scoop: 0.0, vibrato: 0.0, air: 0.0, ..Style::default() };
        // Slurred, tongued, or so many ms after the end of the last.
        for how in [-1i32, 0, 20, 50, 80] {
            for (h, from, to) in [(Trumpet, 74.0, 70.0), (Trumpet, 65.0, 67.0), (Trumpet, 55.0, 60.0), (Trombone, 53.0, 58.0), (Trombone, 44.0, 47.0), (Trombone, 50.0, 48.0)] {
                let mut s = Section::new([h, Trumpet, Trumpet, Trumpet], 48_000.0, 3);
                let mut b = [[0.0f32; FINE]; LANES];
                s.players[0].play(from, 0.45, false, 0.0, 0.0, true);
                let (mut treble, mut notes, mut seam) = (Treble::default(), 0.0f32, 0.0f32);
                // A slur takes its time; a tongue has done with the last note
                // in a hundredth of a second.
                let over = if how < 0 { 2400 } else { 1836 };
                for i in 0..3300 {
                    if how > 0 && i == 1800 - 3 * how {
                        s.players[0].stop(0.0, 0.0);
                    }
                    if i == 1800 {
                        s.players[0].play(to, 0.45, how < 0, 0.0, 0.0, true);
                    }
                    s.run(&st, &[Live::default(); LANES], &mut b);
                    for x in b[0] {
                        let t = treble.of(x);
                        if (1200..1500).contains(&i) || i >= 2700 {
                            notes = notes.max(t);
                        } else if (1540..over).contains(&i) {
                            seam = seam.max(t);
                        }
                    }
                }
                assert!(seam < 4.0 * notes, "{h:?} {from} to {to}, {how}: {notes} -> {seam}");
            }
        }
    }
}
