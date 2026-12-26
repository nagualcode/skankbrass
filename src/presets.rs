//! The factory presets, shown in the plug-in's own shelf. Each says only what
//! is different from the way it comes out of the box.

use crate::SkankParamsParamId as P;
use crate::params::Values;

pub struct Preset {
    pub name: &'static str,
    /// Which of [`SHELVES`] it stands on.
    pub shelf: usize,
    pub comment: &'static str,
    /// Plain values: 0 … 1, or the index of a choice.
    pub turns: &'static [(P, f32)],
}

impl Preset {
    pub fn values(&self) -> Values {
        let mut v = Values::default();
        for (id, x) in self.turns {
            v.set(*id, *x);
        }
        v
    }
}

pub const SHELVES: [&str; 4] = ["One-Track", "Dance Hall", "Roots", "Strange"];

pub const PRESETS: &[Preset] = &[
    Preset { name: "Orange Street", shelf: 0, comment: "Five horns, one microphone's worth of room. Play a line with one finger, or chords with one hand.", turns: &[] },
    Preset { name: "First Take", shelf: 0, comment: "The same five, blown harder, on a machine that has seen a lot.", turns: &[(P::Heat, 0.72), (P::Tape, 0.8), (P::Width, 0.0), (P::Loose, 0.7), (P::Scoop, 0.9)] },
    Preset { name: "Afterbeat", shelf: 0, comment: "Short, whatever the fingers do: chords on two and four, and in between.", turns: &[(P::Style, 1.0), (P::Tongue, 0.9), (P::Heat, 0.6), (P::Fall, 0.0), (P::Scoop, 0.35), (P::Loose, 0.45)] },
    Preset { name: "All on the Line", shelf: 0, comment: "Everybody plays the top note, in octaves.", turns: &[(P::Voicing, 2.0), (P::Heat, 0.62), (P::Scoop, 0.95)] },
    Preset { name: "Saturday, Late", shelf: 1, comment: "A hall with a wooden floor, and people in it.", turns: &[(P::Place, 1.0), (P::Room, 0.55), (P::Heat, 0.6), (P::Width, 0.6), (P::Fall, 0.4)] },
    Preset { name: "Seven Up Front", shelf: 1, comment: "A second trumpet and a second trombone have come along.", turns: &[(P::Lineup, 2.0), (P::Heat, 0.66), (P::Width, 0.75), (P::Place, 1.0), (P::Room, 0.3)] },
    Preset { name: "Slow Dance", shelf: 1, comment: "Soft tongues, long notes, a little more vibrato than is good for you.", turns: &[(P::Tongue, 0.25), (P::Heat, 0.32), (P::Vibrato, 0.65), (P::Voicing, 1.0), (P::Place, 1.0), (P::Room, 0.45), (P::Air, 0.5)] },
    Preset { name: "Hit and Grow", shelf: 1, comment: "Strikes, falls back, and comes up again under the singer.", turns: &[(P::Style, 2.0), (P::Heat, 0.68), (P::Width, 0.6), (P::Fall, 0.6)] },
    Preset { name: "Three of Us", shelf: 2, comment: "Trumpet, tenor, trombone, close together.", turns: &[(P::Lineup, 1.0), (P::Tape, 0.3), (P::Room, 0.3), (P::Heat, 0.45), (P::Vibrato, 0.45)] },
    Preset { name: "Minor Procession", shelf: 2, comment: "Three horns, spread out, low and unhurried.", turns: &[(P::Lineup, 1.0), (P::Voicing, 1.0), (P::Tongue, 0.45), (P::Heat, 0.38), (P::Vibrato, 0.55), (P::Room, 0.55), (P::LvTrombone, 0.82)] },
    Preset { name: "Yard Session", shelf: 2, comment: "Out of doors, between a wall and a zinc fence.", turns: &[(P::Place, 2.0), (P::Room, 0.6), (P::Tape, 0.25), (P::Heat, 0.58), (P::Width, 0.6)] },
    Preset { name: "Saxophones Only", shelf: 2, comment: "The brass has gone out for a smoke.", turns: &[(P::LvTrumpet, 0.0), (P::LvTrombone, 0.0), (P::Voicing, 0.0), (P::Air, 0.45)] },
    Preset { name: "Brass Only", shelf: 3, comment: "Two trumpets and two trombones. The saxophones have gone out for a smoke.", turns: &[(P::Lineup, 2.0), (P::LvAlto, 0.0), (P::LvTenor, 0.0), (P::LvSecond, 0.0), (P::Heat, 0.6)] },
    Preset { name: "Sand in the Horn", shelf: 3, comment: "Everybody sings into it.", turns: &[(P::Rasp, 0.6), (P::Heat, 0.75), (P::Tape, 0.7), (P::Loose, 0.7)] },
    Preset { name: "Falling Down Stairs", shelf: 3, comment: "No note ends where it began.", turns: &[(P::Fall, 1.0), (P::Scoop, 1.0), (P::Loose, 0.8), (P::Heat, 0.6)] },
    Preset { name: "Breath, Mostly", shelf: 3, comment: "Hardly blown at all.", turns: &[(P::Heat, 0.05), (P::Air, 1.0), (P::Tongue, 0.1), (P::Place, 1.0), (P::Room, 0.7), (P::Voicing, 1.0)] },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_is_itself_and_in_range() {
        for (i, a) in PRESETS.iter().enumerate() {
            assert!(a.shelf < SHELVES.len() && !a.name.is_empty() && !a.comment.is_empty());
            for (id, x) in a.turns {
                let most = crate::params::choices(*id).len().max(2) - 1;
                assert!((0.0..=most as f32).contains(x), "{}: {x}", a.name);
            }
            for b in &PRESETS[..i] {
                assert!(a.name != b.name && a.values() != b.values(), "{} and {}", a.name, b.name);
            }
        }
        assert_eq!(PRESETS[0].values(), Values::default());
        // They stand on the shelf in the order of the arrows.
        assert!(PRESETS.windows(2).all(|w| w[0].shelf <= w[1].shelf));
    }
}
