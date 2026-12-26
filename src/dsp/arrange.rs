//! The arranger: who in the section plays which note of what is held.
//!
//! One key is a line, and a line is played by everybody, in unison and
//! octaves. Two keys are two lines, and each gets half of the section. From
//! three on it is a chord: the trumpet has the top, and everybody else is
//! given a note under it by [`Desk::voice`], which tries all the ways to do
//! that (a search over seats, notes and what has been played already, so
//! that nothing is tried twice) and keeps the cheapest. What makes a voicing
//! expensive is what an arranger would strike out: a missing third, a
//! semitone under the lead, a doubled seventh, a hole in the middle, a
//! trombone in the cellar, a leap where a step would do.

/// Seats, from the top of a chord to the bottom.
pub const SEATS: usize = 7;
pub const TRUMPET: usize = 0;
pub const TRUMPET_2: usize = 1;
pub const ALTO: usize = 2;
pub const TENOR: usize = 3;
pub const TENOR_2: usize = 4;
pub const TROMBONE: usize = 5;
pub const TROMBONE_2: usize = 6;

/// Who has come today.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Lineup {
    /// Trumpet, alto, two tenors, trombone.
    Five = 0,
    /// Trumpet, tenor, trombone.
    Three = 1,
    /// A second trumpet and a second trombone as well.
    Seven = 2,
}

impl Lineup {
    pub const fn seats(self) -> [bool; SEATS] {
        match self {
            Self::Three => [true, false, false, true, false, true, false],
            Self::Five => [true, false, true, true, true, true, false],
            Self::Seven => [true; SEATS],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Voicing {
    /// As above.
    Smart = 0,
    /// The same, spread out.
    Open = 1,
    /// The top line only, by everybody.
    Octaves = 2,
    /// The keys that are held, and no others.
    Played = 3,
}

/// What one seat is given: the key it comes from, the note, and how hard. A
/// velocity of nothing is a rest.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Part {
    pub key: u8,
    pub pitch: u8,
    pub velocity: u8,
}

/// Where a horn sounds, and where it sounds best.
#[derive(Clone, Copy, Debug)]
struct Compass {
    low: i32,
    high: i32,
    best: [i32; 2],
}

const COMPASS: [Compass; SEATS] = [
    Compass { low: 53, high: 85, best: [60, 78] },
    Compass { low: 53, high: 82, best: [57, 75] },
    Compass { low: 50, high: 80, best: [57, 74] },
    Compass { low: 45, high: 75, best: [52, 69] },
    Compass { low: 45, high: 75, best: [50, 67] },
    Compass { low: 40, high: 70, best: [46, 63] },
    Compass { low: 40, high: 67, best: [43, 58] },
];

/// Pitch classes at most: more than a hand of them is reduced to these.
const TONES: usize = 6;

#[derive(Clone, Copy, Debug)]
struct Chord {
    /// Pitch classes from the root up, and how badly each is needed.
    tones: [(i32, f32); TONES],
    count: usize,
    bass: i32,
    lead: i32,
}

/// What an interval from the root is worth when there is not room for all.
fn need(interval: i32) -> f32 {
    match interval {
        0 => 3.0,
        3 | 4 => 9.0,
        10 | 11 => 8.0,
        6 | 8 => 6.0,
        7 => 1.2,
        _ => 5.0,
    }
}

/// The root that explains the notes best: fifths and thirds stand on it.
fn root(present: u16, bass: i32) -> i32 {
    let has = |pc: i32| f32::from(present >> pc.rem_euclid(12) & 1);
    let mut best = (f32::MIN, bass);
    for r in 0..12 {
        if has(r) == 0.0 {
            continue;
        }
        let third = has(r + 3).max(has(r + 4));
        let odd = has(r + 1) + 0.6 * has(r + 6) + 0.6 * has(r + 8) + has(r + 3) * has(r + 4);
        let s = 3.0 * has(r + 7) + 2.4 * third + 0.7 * has(r + 10) + 0.5 * has(r + 11) + 0.3 * has(r + 2) + 0.2 * has(r + 9) + if r == bass { 1.3 } else { 0.0 } - 1.2 * odd;
        if s > best.0 {
            best = (s, r);
        }
    }
    best.1
}

/// Whatever octave puts `key` between `low` and `high`, moving as little as
/// possible.
fn within(key: i32, low: i32, high: i32) -> i32 {
    let mut k = key;
    while k < low {
        k += 12;
    }
    while k > high {
        k -= 12;
    }
    k
}

/// Steps from one seat down to the next: what they cost close and open.
fn gap(d: i32, open: bool, under_lead: bool) -> f32 {
    if d < 0 {
        return 4.0 + 0.8 * -d as f32;
    }
    let x = match d {
        0 => 2.2,
        1 => 3.0,
        2 => 0.9,
        3..=5 => 0.0,
        6 | 7 => 0.35,
        8 | 9 => 0.9,
        10..=12 => 1.7,
        _ => 3.0 + 0.6 * (d - 12) as f32,
    };
    let x = if open {
        match d {
            0 => 3.0,
            1 | 2 => 2.6,
            3 | 4 => 1.1,
            5..=9 => 0.0,
            10..=12 => 0.4,
            _ => 1.6 + 0.4 * (d - 12) as f32,
        }
    } else {
        x
    };
    if under_lead && d == 1 { x + 4.0 } else { x }
}

const NOTES: usize = 48;
const LOWEST: i32 = 40;
const SETS: usize = 1 << TONES;

/// The arranger's desk: room for one search. Made once, so that nobody has
/// to clear a table while the band plays.
pub struct Desk {
    cost: Box<[[f32; SETS]; NOTES]>,
    next: Box<[[f32; SETS]; NOTES]>,
    /// For each seat, note and set: note and set of the seat above.
    came: Box<[[[u16; SETS]; NOTES]; SEATS]>,
}

impl Default for Desk {
    fn default() -> Self {
        Self::new()
    }
}

impl Desk {
    pub fn new() -> Self {
        Self { cost: Box::new([[0.0; SETS]; NOTES]), next: Box::new([[0.0; SETS]; NOTES]), came: Box::new([[[0; SETS]; NOTES]; SEATS]) }
    }

    /// `keys`: velocities, nothing for a key that is not held. `last`: what
    /// each seat played before, nothing if it has rested for a while.
    pub fn arrange(&mut self, keys: &[u8; 128], last: &[u8; SEATS], lineup: Lineup, voicing: Voicing) -> [Part; SEATS] {
        let mut out = [Part::default(); SEATS];
        let held = |k: i32| (0..128).contains(&k) && keys[k as usize] > 0;
        let Some(top) = (0..128).rev().find(|k| held(*k)) else { return out };
        let bottom = (0..128).find(|k| held(*k)).unwrap_or(top);
        let count = (0..128).filter(|k| held(*k)).count();
        let seats = lineup.seats();
        let mut give = |seat: usize, key: i32, pitch: i32| {
            if seats[seat] {
                out[seat] = Part { key: key as u8, pitch: pitch as u8, velocity: keys[key as usize] };
            }
        };
        if voicing == Voicing::Played {
            self.as_played(keys, &seats, &mut give);
            return out;
        }
        if count == 1 || voicing == Voicing::Octaves || (0..128).all(|k| !held(k) || (top - k) % 12 == 0) {
            for seat in 0..SEATS {
                give(seat, top, line(seat, top));
            }
            return out;
        }
        if count == 2 {
            // Two lines: trumpets and first tenor have the upper one.
            for seat in 0..SEATS {
                let upper = matches!(seat, TRUMPET | TENOR | TROMBONE_2);
                let key = if upper { top } else { bottom };
                let lead = line(TRUMPET, top);
                let p = line(seat, key + lead - top);
                // Under the trumpet, if there is anything under it.
                give(seat, key, if upper || p <= lead || p - 12 < COMPASS[seat].low { p } else { p - 12 });
            }
            if lineup == Lineup::Three {
                // The one in the middle has the other line.
                give(TENOR, bottom, line(TENOR, bottom));
                give(TROMBONE, top, line(TROMBONE, top));
            }
            return out;
        }
        let present = (0..128).filter(|k| held(*k)).fold(0u16, |m, k| m | 1 << (k % 12));
        let bass = bottom % 12;
        let r = root(present, bass);
        let mut chord = Chord { tones: [(0, 0.0); TONES], count: 0, bass, lead: line(TRUMPET, top) };
        // The lead's note first: it is played whatever happens.
        chord.tones[0] = (top % 12, 0.0);
        chord.count = 1;
        let mut rest: [(f32, i32); 12] = [(0.0, 0); 12];
        let mut n = 0;
        for i in 0..12 {
            let pc = (r + i) % 12;
            if present >> pc & 1 == 1 && pc != top % 12 {
                rest[n] = (need(i), pc);
                n += 1;
            }
        }
        rest[..n].sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        for &(w, pc) in rest[..n].iter().take(TONES - 1) {
            chord.tones[chord.count] = (pc, w);
            chord.count += 1;
        }
        let pitches = self.voice(&chord, r, &seats, last, voicing == Voicing::Open);
        for (seat, p) in pitches.into_iter().enumerate() {
            if p > 0 {
                // The key it comes from: the same note, as near as there is one.
                let key = (0..128).filter(|k| held(*k) && (k - p) % 12 == 0).min_by_key(|k| (k - p).abs()).unwrap_or(top);
                give(seat, key, p);
            }
        }
        out
    }

    /// The cheapest way to put a chord under its lead.
    fn voice(&mut self, chord: &Chord, root: i32, seats: &[bool; SEATS], last: &[u8; SEATS], open: bool) -> [i32; SEATS] {
        let tones = &chord.tones[..chord.count];
        let tone = |p: i32| tones.iter().position(|t| t.0 == p.rem_euclid(12));
        let sets = 1usize << chord.count;
        let mut out = [0; SEATS];
        out[TRUMPET] = chord.lead;
        for row in self.cost.iter_mut() {
            row[..sets].fill(f32::INFINITY);
        }
        let at = |p: i32| (p - LOWEST) as usize;
        self.cost[at(chord.lead)][1] = 0.0;
        let bottom = (1..SEATS).rev().find(|s| seats[*s]).unwrap_or(TRUMPET);
        for seat in 1..SEATS {
            if !seats[seat] {
                continue;
            }
            for row in self.next.iter_mut() {
                row[..sets].fill(f32::INFINITY);
            }
            let c = COMPASS[seat];
            for p in c.low..=c.high.min(chord.lead) {
                let Some(t) = tone(p) else { continue };
                // What it costs whoever is above.
                let mut own = 0.10 * ((c.best[0] - p).max(p - c.best[1]).max(0)) as f32;
                if last[seat] > 0 {
                    let d = (p - i32::from(last[seat])).abs();
                    own += 0.11 * d as f32 + if d > 7 { 0.7 } else { 0.0 };
                }
                let step = (p - root).rem_euclid(12);
                if seat == bottom {
                    own += if step == 0 || p.rem_euclid(12) == chord.bass {
                        0.0
                    } else if step == 7 {
                        0.4
                    } else {
                        1.0
                    };
                }
                let twice = match step {
                    0 | 7 => 0.5,
                    _ if t == 0 => 0.6,
                    3 | 4 => 1.6,
                    _ => 2.4,
                };
                for q in (p - 3).max(LOWEST)..=(p + 19).min(chord.lead) {
                    let w = gap(q - p, open || (seat == bottom && q - p > 5), q == chord.lead);
                    // Two of a kind in unison are one player too many; the
                    // saxophones double the lead an octave down instead.
                    let from = &self.cost[at(q)];
                    for set in 0..sets {
                        let before = from[set];
                        if before == f32::INFINITY {
                            continue;
                        }
                        let had = set >> t & 1 == 1;
                        let x = before + w + own + if had { twice } else { 0.0 };
                        let to = set | 1 << t;
                        if x < self.next[at(p)][to] {
                            self.next[at(p)][to] = x;
                            self.came[seat][at(p)][to] = (at(q) as u16) << 8 | set as u16;
                        }
                    }
                }
            }
            std::mem::swap(&mut self.cost, &mut self.next);
        }
        let mut best = (f32::INFINITY, 0, 0);
        for (p, row) in self.cost.iter().enumerate() {
            for (set, x) in row[..sets].iter().enumerate() {
                let missing: f32 = tones.iter().enumerate().filter(|(i, _)| set >> i & 1 == 0).map(|(_, t)| t.1).sum();
                if x + missing < best.0 {
                    best = (x + missing, p, set);
                }
            }
        }
        if best.0 == f32::INFINITY {
            // Nothing fits under so low a lead: a line, then.
            return std::array::from_fn(|s| if seats[s] { line(s, chord.lead) } else { 0 });
        }
        let (mut p, mut set) = (best.1, best.2);
        for seat in (1..SEATS).rev() {
            if !seats[seat] {
                continue;
            }
            out[seat] = p as i32 + LOWEST;
            let c = self.came[seat][p][set];
            (p, set) = (usize::from(c >> 8), usize::from(c & 0xff));
        }
        out
    }

    /// Every key that is held, from the top down; seats that are left over
    /// double, keys that are left over are not heard.
    fn as_played(&self, keys: &[u8; 128], seats: &[bool; SEATS], give: &mut impl FnMut(usize, i32, i32)) {
        let mut held = [0i32; SEATS];
        let mut n = 0;
        for k in (0..128i32).rev().filter(|k| keys[*k as usize] > 0) {
            if n == SEATS {
                // The lowest one counts for more than what is above it.
                held[n - 1] = k;
            } else {
                held[n] = k;
                n += 1;
            }
        }
        let chairs = seats.iter().filter(|s| **s).count();
        if n > chairs {
            held[chairs - 1] = held[n - 1];
            n = chairs;
        }
        let mut i = 0;
        for seat in (0..SEATS).filter(|s| seats[*s]) {
            // Spread n keys over the chairs, in order.
            let k = held[(i * n) / chairs];
            let c = COMPASS[seat];
            give(seat, k, within(k, c.low, c.high));
            i += 1;
        }
    }
}

/// Where a seat plays a line that everybody plays.
fn line(seat: usize, key: i32) -> i32 {
    let lead = within(key, 54, 85);
    let c = COMPASS[seat];
    let p = match seat {
        TRUMPET => lead,
        TRUMPET_2 => {
            if lead > 76 {
                lead - 12
            } else {
                lead
            }
        }
        ALTO => {
            if lead > 77 {
                lead - 12
            } else {
                lead
            }
        }
        TENOR => {
            if lead > 69 {
                lead - 12
            } else {
                lead
            }
        }
        TENOR_2 => {
            if lead > 65 {
                lead - 12
            } else {
                lead
            }
        }
        _ => {
            if lead > 59 {
                lead - 12
            } else {
                lead
            }
        }
    };
    within(p, c.low, c.high)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINEUPS: [Lineup; 3] = [Lineup::Five, Lineup::Three, Lineup::Seven];
    const REST: [u8; SEATS] = [0; SEATS];

    fn keys(held: &[i32]) -> [u8; 128] {
        let mut k = [0; 128];
        held.iter().for_each(|h| k[*h as usize] = 90);
        k
    }

    fn sits(seat: usize, p: Part) {
        let c = COMPASS[seat];
        assert!((c.low..=c.high).contains(&i32::from(p.pitch)), "seat {seat} plays {p:?}");
    }

    /// Major, minor, sevenths, sixths, ninths, suspended, diminished.
    const CHORDS: [&[i32]; 10] = [&[0, 4, 7], &[0, 3, 7], &[0, 4, 7, 10], &[0, 3, 7, 10], &[0, 4, 7, 11], &[0, 4, 7, 9], &[0, 3, 7, 9], &[0, 4, 7, 10, 14], &[0, 5, 7], &[0, 3, 6, 9]];

    /// Everything a hand would do with a chord between C3 and C5.
    fn hands() -> Vec<(Vec<i32>, &'static [i32], i32)> {
        let mut out = vec![];
        for root in 48..60 {
            for c in CHORDS {
                for turn in 0..c.len() {
                    let mut h: Vec<i32> = c.iter().map(|i| root + i).collect();
                    h.iter_mut().take(turn).for_each(|k| *k += 12);
                    h.sort_unstable();
                    h.dedup();
                    out.push((h, c, root));
                }
            }
        }
        out
    }

    #[test]
    fn a_line_belongs_to_everybody() {
        let mut d = Desk::new();
        for lineup in LINEUPS {
            for k in 0..128 {
                let p = d.arrange(&keys(&[k]), &REST, lineup, Voicing::Smart);
                for seat in 0..SEATS {
                    assert_eq!(p[seat].velocity > 0, lineup.seats()[seat], "key {k}, seat {seat}");
                    if p[seat].velocity > 0 {
                        sits(seat, p[seat]);
                        assert_eq!(i32::from(p[seat].pitch) % 12, k % 12, "key {k}, seat {seat}");
                    }
                }
                if (54..=85).contains(&k) {
                    assert_eq!(i32::from(p[TRUMPET].pitch), k, "the lead is where it is played");
                }
            }
        }
    }

    #[test]
    fn a_chord_is_all_there_and_its_top_is_on_top() {
        let mut d = Desk::new();
        for lineup in LINEUPS {
            for voicing in [Voicing::Smart, Voicing::Open] {
                for (h, c, root) in hands() {
                    let p = d.arrange(&keys(&h), &REST, lineup, voicing);
                    let who: Vec<usize> = (0..SEATS).filter(|s| p[*s].velocity > 0).collect();
                    assert_eq!(who.len(), lineup.seats().iter().filter(|s| **s).count());
                    let lead = i32::from(p[TRUMPET].pitch);
                    assert_eq!(lead % 12, h[h.len() - 1] % 12, "{h:?}: the trumpet has {lead}");
                    let heard = |i: i32| who.iter().any(|s| (i32::from(p[*s].pitch) - root - i) % 12 == 0);
                    for s in &who {
                        sits(*s, p[*s]);
                        let pitch = i32::from(p[*s].pitch);
                        assert!(pitch <= lead, "{h:?}: seat {s} is above the lead");
                        assert!(lead - pitch != 1, "{h:?}: a semitone under the lead");
                        assert!(c.iter().any(|i| (pitch - root - i) % 12 == 0), "{h:?}: {pitch} is not in it");
                    }
                    // What makes it this chord and no other.
                    // (A sixth for three people is a minor seventh as well.)
                    let third = c[1];
                    let sixth = c.contains(&9) && lineup == Lineup::Three;
                    assert!(sixth || heard(third) || h[h.len() - 1] % 12 == (root + third) % 12, "{h:?}: no third in {p:?}");
                    if let Some(seventh) = c.iter().find(|i| matches!(i, 10 | 11)).filter(|_| lineup != Lineup::Three) {
                        assert!(heard(*seventh), "{h:?}: no seventh in {p:?}");
                    }
                    if c.len() <= 3 && lineup != Lineup::Three {
                        assert!(c.iter().all(|i| heard(*i)), "{h:?}: not all of it in {p:?}");
                    }
                    // No holes.
                    let mut order: Vec<i32> = who.iter().map(|s| i32::from(p[*s].pitch)).collect();
                    order.sort_unstable();
                    assert!(order.windows(2).all(|w| w[1] - w[0] <= 16), "{h:?}: a hole in {order:?}");
                }
            }
        }
    }

    /// Nobody jumps about while a tune goes round.
    #[test]
    fn a_progression_moves_in_small_steps() {
        let mut d = Desk::new();
        let mut moves = vec![];
        for root in 48..60 {
            let mut last = REST;
            for (r, c) in [(0, CHORDS[0]), (5, CHORDS[0]), (7, CHORDS[2]), (0, CHORDS[0]), (-3, CHORDS[1]), (2, CHORDS[1]), (7, CHORDS[2]), (0, CHORDS[0])] {
                let h: Vec<i32> = c.iter().map(|i| root + r + i).collect();
                let p = d.arrange(&keys(&h), &last, Lineup::Five, Voicing::Smart);
                for s in [ALTO, TENOR, TENOR_2, TROMBONE] {
                    if last[s] > 0 {
                        moves.push((i32::from(p[s].pitch) - i32::from(last[s])).abs());
                    }
                }
                last = p.map(|p| p.pitch);
            }
        }
        let mean = moves.iter().sum::<i32>() as f32 / moves.len() as f32;
        assert!(mean < 3.0, "{mean:.1} semitones on average");
        assert!(moves.iter().filter(|m| **m > 9).count() * 50 < moves.len(), "too many leaps: {moves:?}");
    }

    #[test]
    fn two_keys_are_two_lines() {
        let mut d = Desk::new();
        for lineup in LINEUPS {
            for (a, b) in [(60, 64), (62, 71), (55, 74), (65, 69), (48, 60)] {
                let p = d.arrange(&keys(&[a, b]), &REST, lineup, Voicing::Smart);
                let has = |k: i32| (0..SEATS).any(|s| p[s].velocity > 0 && i32::from(p[s].pitch) % 12 == k % 12);
                assert!(has(a) && has(b), "{a} and {b}: {p:?}");
                assert_eq!(i32::from(p[TRUMPET].pitch) % 12, b % 12);
            }
        }
    }

    #[test]
    fn as_played_is_as_played() {
        let mut d = Desk::new();
        let h = [50, 57, 62, 66, 71];
        let p = d.arrange(&keys(&h), &REST, Lineup::Five, Voicing::Played);
        let mut got: Vec<i32> = p.iter().filter(|p| p.velocity > 0).map(|p| i32::from(p.pitch)).collect();
        got.sort_unstable();
        assert_eq!(got, h);
    }

    /// Elbows, cats, and everything at once.
    #[test]
    fn nonsense_is_arranged_too() {
        let mut d = Desk::new();
        let mut rng = crate::dsp::rng::Rng::new(62);
        let mut last = REST;
        for round in 0..6000 {
            let mut k = [0u8; 128];
            let many = (rng.uniform() * if round % 7 == 0 { 128.0 } else { 9.0 }) as usize;
            for _ in 0..many {
                k[(rng.uniform() * 127.99) as usize] = 1 + (rng.uniform() * 126.9) as u8;
            }
            let lineup = LINEUPS[round % 3];
            let voicing = [Voicing::Smart, Voicing::Open, Voicing::Octaves, Voicing::Played][round / 3 % 4];
            let p = d.arrange(&k, &last, lineup, voicing);
            for (seat, p) in p.iter().enumerate() {
                if p.velocity > 0 {
                    sits(seat, *p);
                    assert!(lineup.seats()[seat]);
                    assert_eq!(p.velocity, k[usize::from(p.key)], "a velocity from nowhere");
                }
            }
            if k.iter().all(|v| *v == 0) {
                assert!(p.iter().all(|p| p.velocity == 0));
            }
            last = p.map(|p| if p.velocity > 0 { p.pitch } else { 0 });
        }
    }
}
