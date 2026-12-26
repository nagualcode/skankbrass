//! Where everything goes, in a window of any size. A pure function from the
//! window to rectangles: it tries every way to stack the controls and keeps
//! the one that best balances large controls against a large picture.

use egui::{Rect, pos2, vec2};

/// Choices with segments, and dials.
pub const CHOICES: usize = 4;
pub const DIALS: usize = 12;
pub const PLATES: usize = 5;

#[derive(Clone, PartialEq, Debug)]
pub struct Plan {
    pub win: Rect,
    /// Size of the controls, 1 = as drawn.
    pub s: f32,
    pub title: Rect,
    pub presets: Rect,
    pub buttons: Rect,
    pub plates: [Rect; PLATES],
    pub choices: [Rect; CHOICES],
    pub dials: [Rect; DIALS],
}

/// Sizes at 1, pixels.
const HEADER: f32 = 46.0;
const CHOICE: [f32; 2] = [232.0, 58.0];
const DIAL: [f32; 2] = [74.0, 98.0];
const GAP: f32 = 12.0;

pub fn plan(win: Rect) -> Plan {
    let mut best: Option<(f32, Plan)> = None;
    for two_lines in [false, true] {
        for across in [4usize, 2, 1] {
            for dials in [12usize, 6, 4, 3] {
                for i in 0..56 {
                    let s = 0.50 + 0.025 * i as f32;
                    let Some((score, p)) = attempt(win, s, two_lines, across, dials) else { continue };
                    if best.as_ref().is_none_or(|b| score > b.0) {
                        best = Some((score, p));
                    }
                }
            }
        }
    }
    // Smaller than anything it was made for: as small as it gets.
    best.map_or_else(|| squeeze(win), |b| b.1)
}

fn attempt(win: Rect, s: f32, two_lines: bool, across: usize, dials: usize) -> Option<(f32, Plan)> {
    let m = 0.9 * GAP * s.max(0.8);
    let inner = win.shrink2(vec2(1.25 * m, m));
    let gap = GAP * s;
    let head = HEADER * s;
    // The name, a preset that can be read, two buttons.
    let least = if two_lines { 372.0 } else { 760.0 };
    if inner.width() < least * s || inner.width() < across as f32 * CHOICE[0] * s + (across - 1) as f32 * gap || inner.width() < dials as f32 * DIAL[0] * s {
        return None;
    }
    let lines = if two_lines { 2.0 } else { 1.0 };
    let rows = [CHOICES.div_ceil(across), DIALS.div_ceil(dials)];
    let below = rows[0] as f32 * CHOICE[1] * s + rows[1] as f32 * DIAL[1] * s + 1.6 * gap;
    let top = lines * head + (lines - 1.0) * 0.6 * gap + gap;
    let stage = inner.height() - below - top;
    if stage < 128.0 {
        return None;
    }
    // A plate is at its best a little higher than wide.
    let wide = (inner.width() - (PLATES - 1) as f32 * 0.7 * gap) / PLATES as f32;
    let picture = (stage / (1.45 * wide)).min(1.0) * (1.9 * wide / stage).min(1.0);
    let controls = (s / 1.05).min(1.0) * (1.35 / s).min(1.0);
    let score = controls.powf(0.55) * picture.powf(0.45);

    let y0 = inner.top();
    let title_w = 236.0 * s;
    // As much of a meter as there is room for.
    let buttons_w = (100.0 * s + (inner.width() - least * s).max(0.0) * 0.25 + 24.0 * s).min(210.0 * s);
    let title = Rect::from_min_size(inner.min, vec2(title_w, head));
    let buttons = Rect::from_min_size(pos2(inner.right() - buttons_w, y0), vec2(buttons_w, head));
    let presets = if two_lines {
        Rect::from_min_size(pos2(inner.left(), y0 + head + 0.6 * gap), vec2(inner.width(), head))
    } else {
        // In the middle of the window, if there is room for that.
        let free = Rect::from_min_max(pos2(title.right() + 1.5 * gap, y0), pos2(buttons.left() - 1.5 * gap, y0 + head));
        let w = free.width().min(440.0 * s);
        let x = (win.center().x - 0.5 * w).min(free.right() - w).max(free.left());
        Rect::from_min_size(pos2(x, y0), vec2(w, head))
    };
    let stage_r = Rect::from_min_size(pos2(inner.left(), y0 + top), vec2(inner.width(), stage));
    let between = 0.7 * gap;
    let plates = std::array::from_fn(|i| Rect::from_min_size(pos2(stage_r.left() + i as f32 * (wide + between), stage_r.top()), vec2(wide, stage)));
    let grid = |i: usize, columns: usize, top: f32, height: f32, gap: f32| {
        let w = (inner.width() - (columns - 1) as f32 * gap) / columns as f32;
        Rect::from_min_size(pos2(inner.left() + (i % columns) as f32 * (w + gap), top + (i / columns) as f32 * height), vec2(w, height))
    };
    let y1 = stage_r.bottom() + 0.8 * gap;
    let choices = std::array::from_fn(|i| grid(i, across, y1, CHOICE[1] * s, gap));
    let y2 = y1 + rows[0] as f32 * CHOICE[1] * s + 0.8 * gap;
    let dials = std::array::from_fn(|i| grid(i, dials, y2, DIAL[1] * s, 0.0));
    Some((score, Plan { win, s, title, presets, buttons, plates, choices, dials }))
}

/// Everything in proportion, whatever that looks like.
fn squeeze(win: Rect) -> Plan {
    let made_for = Rect::from_min_size(win.min, vec2(win.width().max(420.0), win.height().max(560.0)));
    let p = plan_or_default(made_for);
    let k = vec2(win.width() / made_for.width(), win.height() / made_for.height());
    let fit = |r: Rect| Rect::from_min_size(win.min + (r.min - win.min) * k, r.size() * k);
    Plan { win, s: p.s * k.min_elem(), title: fit(p.title), presets: fit(p.presets), buttons: fit(p.buttons), plates: p.plates.map(fit), choices: p.choices.map(fit), dials: p.dials.map(fit) }
}

fn plan_or_default(win: Rect) -> Plan {
    attempt(win, 0.5, true, 1, 4).or_else(|| attempt(win, 0.5, true, 1, 6)).map_or_else(
        || {
            let r = Rect::from_min_size(win.min, vec2(10.0, 10.0));
            Plan { win, s: 0.5, title: r, presets: r, buttons: r, plates: [r; PLATES], choices: [r; CHOICES], dials: [r; DIALS] }
        },
        |p| p.1,
    )
}

#[cfg(test)]
pub const WINDOWS: [(u32, u32); 14] = [(1120, 720), (960, 620), (800, 560), (640, 480), (480, 380), (360, 640), (480, 860), (700, 900), (900, 900), (1400, 700), (1600, 1000), (2400, 1500), (1000, 420), (420, 1100)];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits_and_nothing_overlaps() {
        for (w, h) in WINDOWS {
            let win = Rect::from_min_size(pos2(0.0, 0.0), vec2(w as f32, h as f32));
            let p = plan(win);
            let mut all = vec![p.title, p.presets, p.buttons];
            all.extend(p.plates);
            all.extend(p.choices);
            all.extend(p.dials);
            for (i, a) in all.iter().enumerate() {
                assert!(win.expand(0.5).contains_rect(*a), "{w} × {h}: {i} is at {a:?}");
                for (j, b) in all.iter().enumerate().skip(i + 1) {
                    let both = a.intersect(*b);
                    assert!(both.width() < 0.5 || both.height() < 0.5, "{w} × {h}: {i} and {j}");
                }
            }
            println!("{w:4} × {h:4}: size {:.2}, plates {:.0} × {:.0}, choices {:.0}, dials {:.0}", p.s, p.plates[0].width(), p.plates[0].height(), p.choices[0].width(), p.dials[0].width());
        }
    }
}
