//! Where to aim. Lips that open outwards play a little above the resonance
//! that holds them, by an amount that depends on the horn, the note and how
//! hard one blows; a reed a little below. Real players learn this in the
//! first years; the model learned it from `skankbrass-render tune`, which
//! wrote the table.

/// Strengths the tables were made for.
pub const STRENGTHS: [f32; 4] = [0.0, 1.0, 2.0, 3.0];

/// The resonance to aim at, against the pitch wanted: a row for each key.
#[derive(Clone, Copy, Debug)]
pub struct Aim {
    pub first: i32,
    pub rows: &'static [[f32; 4]],
}

include!("tuning_table.rs");

impl Aim {
    pub fn at(&self, key: f32, d: f32) -> f32 {
        let t = self.rows;
        let x = (key - self.first as f32).clamp(0.0, (t.len() - 1) as f32 - 0.001);
        let y = d.clamp(0.0, 2.999);
        let (i, j) = (x as usize, y as usize);
        let (u, v) = (x - i as f32, y - j as f32);
        let row = |i: usize| t[i][j] * (1.0 - v) + t[i][j + 1] * v;
        row(i) * (1.0 - u) + row((i + 1).min(t.len() - 1)) * u
    }
}
