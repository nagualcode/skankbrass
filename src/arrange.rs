//! Four chairs, one keyboard. All pitches here are concert MIDI numbers.
pub const RANGES: [(u8, u8); 4] = [(40, 65), (46, 72), (51, 79), (55, 84)];

#[derive(Clone, Copy, Default, Debug)]
pub struct Part {
    pub key: u8, // original key, for note-off
    pub pitch: u8,
    pub velocity: u8,
}

struct Search {
    best: [Part; 4],
    cost: i32,
    targets: [i32; 4],
    last: [u8; 4],
    tones: [Part; 4],
    count: usize,
    open: bool,
}
impl Search {
    // Bounded branch-and-bound. Every selected class must occur at least once.
    fn visit(&mut self, parts: &mut [Part; 4], i: usize, used: u8, cost: i32) {
        if cost >= self.cost {
            return;
        }
        if i == 4 {
            self.cost = cost;
            self.best = *parts;
            return;
        }
        let (low, high) = RANGES[i];
        let floor = if i == 0 {
            low
        } else {
            low.max(parts[i - 1].pitch)
        };
        for j in 0..self.count {
            let mask = used | (1 << j);
            if self.count - mask.count_ones() as usize > 3 - i {
                continue;
            }
            let tone = self.tones[j];
            let mut pitch = floor + (tone.key % 12 + 12 - floor % 12) % 12;
            while pitch <= high {
                let p = i32::from(pitch);
                let mut extra = (p - self.targets[i]).pow(2) * 2;
                if self.last[i] != 0 {
                    extra += (p - i32::from(self.last[i])).abs() * 5;
                }
                if i > 0 {
                    let gap = p - i32::from(parts[i - 1].pitch);
                    extra += match gap {
                        0 => 85,
                        1 if i == 1 => 55,
                        _ => (gap - if self.open { 7 } else { 4 }).pow(2),
                    };
                }
                // Reward the played outside voices without forcing parallel motion.
                if i == 3 && j + 1 != self.count {
                    extra += 48;
                }
                if i == 0 && j != 0 {
                    extra += 35;
                }
                parts[i] = Part { pitch, ..tone };
                self.visit(parts, i + 1, mask, cost + extra);
                pitch += 12;
            }
        }
    }
}

pub fn arrange(keys: &[u8; 128], last: [u8; 4], mode: usize) -> [Part; 4] {
    let mut unique = [Part::default(); 12];
    let mut n = 0;
    // Keep the highest occurrence of doubled classes. Dense chords keep the
    // outer pitches and two inner voices, omitting a fifth first if possible.
    let mut seen = 0u16;
    for (key, &velocity) in keys.iter().enumerate().rev() {
        let bit = 1 << (key % 12);
        if velocity > 0 && seen & bit == 0 {
            seen |= bit;
            unique[n] = Part {
                key: key as u8,
                pitch: 0,
                velocity,
            };
            n += 1;
        }
    }
    if n == 0 {
        return [Part::default(); 4];
    }
    unique[..n].reverse();
    let mut tones = [Part::default(); 4];
    if n > 4 {
        let mut inner = unique[1..n - 1]
            .iter()
            .filter(|p| (p.key - unique[0].key) % 12 != 7);
        tones = [
            unique[0],
            *inner.next().unwrap(),
            *inner.next_back().unwrap(),
            unique[n - 1],
        ];
        n = 4;
    } else {
        tones[..n].copy_from_slice(&unique[..n]);
    }
    let top = tones[n - 1];
    if mode == 2 || (n == 1 && mode == 0) {
        return std::array::from_fn(|i| {
            let (lo, hi) = RANGES[i];
            let mut p = top.key as i32;
            if mode == 2 && i < 2 {
                p -= 12;
            }
            while p < i32::from(lo) {
                p += 12;
            }
            while p > i32::from(hi) {
                p -= 12;
            }
            Part {
                pitch: p as u8,
                ..top
            }
        });
    }
    let lead = (top.key as i32).clamp(61, 80);
    let open = mode == 1;
    let targets = if open {
        [lead - 21, lead - 12, lead - 5, lead + 1]
    } else {
        [lead - 12, lead - 7, lead - 3, lead]
    };
    let mut s = Search {
        cost: i32::MAX,
        best: Default::default(),
        targets,
        last,
        tones,
        count: n,
        open,
    };
    s.visit(&mut [Part::default(); 4], 0, 0, 0);
    s.best
}
