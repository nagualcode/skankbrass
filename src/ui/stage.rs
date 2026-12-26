//! The section: five plates in a row, a musician on each. What leaves a bell
//! grows leaves; a click sends somebody out for a smoke, and calls them back.

use super::Ctx;
use super::controls::{chosen, slider};
use super::cut::*;
use super::cutouts;
use crate::params::{SkankParamsParamId as P, load_f32, take_f32};
use egui::{Align2, Color32, CursorIcon, Pos2, Rect, Sense, Ui, pos2, vec2};
use truce_core::editor::PluginContextReadF32;

/// Quieter than this, Pa at a metre, is not worth a picture.
pub const AUDIBLE: f32 = 0.05;

struct Musician {
    name: &'static str,
    /// For a narrow plate.
    short: &'static str,
    level: P,
    /// Seats of the band: who is always here, and who comes with seven.
    seats: [Option<usize>; 2],
    drawn: &'static [Layer],
    /// The middle of the bell as drawn, and where it points, in turns
    /// clockwise from up.
    bell: [f32; 2],
    to: f32,
    flip: bool,
    /// How far the figure reaches from the face: left, right, up, down.
    reach: [f32; 4],
}

const BAND: [Musician; 5] = [
    Musician { name: "Trombone", short: "Trombone", level: P::LvTrombone, seats: [Some(5), Some(6)], drawn: cutouts::TROMBONE, bell: [142.0, -16.0], to: 0.20, flip: false, reach: [80.0, 195.0, 56.0, 176.0] },
    Musician { name: "Tenor", short: "Tenor", level: P::LvTenor, seats: [Some(3), None], drawn: cutouts::TENOR, bell: [106.0, 94.0], to: 0.13, flip: false, reach: [84.0, 140.0, 56.0, 184.0] },
    Musician { name: "Second Tenor", short: "Tenor 2", level: P::LvSecond, seats: [Some(4), None], drawn: cutouts::FIERY, bell: [106.0, 94.0], to: 0.13, flip: true, reach: [84.0, 140.0, 56.0, 184.0] },
    Musician { name: "Alto", short: "Alto", level: P::LvAlto, seats: [Some(2), None], drawn: cutouts::ALTO, bell: [124.0, 38.0], to: 0.13, flip: false, reach: [70.0, 150.0, 56.0, 176.0] },
    Musician { name: "Trumpet", short: "Trumpet", level: P::LvTrumpet, seats: [Some(0), Some(1)], drawn: cutouts::TRUMPET, bell: [158.0, -36.0], to: 0.19, flip: false, reach: [72.0, 172.0, 62.0, 176.0] },
];

/// What is remembered from one frame to the next.
#[derive(Clone, Copy, Default)]
struct Moving {
    /// How loud each seat is, smoothly, 0 … 1.
    loud: [f32; crate::dsp::arrange::SEATS],
    /// Levels of those who have been sent out.
    out: [Option<f32>; 5],
}

const NAMES: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];

fn note(key: f32) -> String {
    let k = key.round() as i32;
    format!("{}{}", NAMES[k.rem_euclid(12) as usize], k.div_euclid(12) - 1)
}

/// The geometry behind each musician; it breathes a little with them.
fn ground(pt: &egui::Painter, r: Rect, i: usize, g: &Page, loud: f32) {
    let (a, b) = (g.shape[i], g.second[i]);
    let w = r.width().min(0.8 * r.height());
    let grow = 1.0 + 0.07 * loud;
    match i {
        0 => {
            // A disc, and stairs.
            pt.circle_filled(r.min + vec2(0.30 * r.width(), 0.33 * r.height()), 0.31 * w * grow, a);
            for j in 0..4 {
                let h = 0.10 * r.height();
                let x = r.right() - (j + 1) as f32 * 0.16 * r.width();
                pt.rect_filled(Rect::from_min_max(pos2(x, r.bottom() - (4 - j) as f32 * h), pos2(x + 0.16 * r.width() + 0.5, r.bottom())), 0.0, b);
            }
        }
        1 => {
            // Quarter circles, one inside the other.
            let c = pos2(r.right(), r.top());
            for (q, col) in [(0.92, b), (0.68, a), (0.44, b), (0.20, a)] {
                pt.circle_filled(c, q * w * grow, col);
            }
        }
        2 => {
            // A triangle on stripes.
            for j in 0..5 {
                let y = r.top() + (0.10 + 0.115 * j as f32) * r.height();
                pt.rect_filled(Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 0.05 * r.height())), 0.0, b);
            }
            let c = pos2(r.left() + 0.64 * r.width(), r.top() + 0.40 * r.height());
            let q = 0.40 * w * grow;
            triangle(pt, [c + vec2(0.0, -q), c + vec2(0.95 * q, 0.75 * q), c + vec2(-0.95 * q, 0.75 * q)], a);
        }
        3 => {
            // Two halves of a disc that do not meet.
            let c = r.min + vec2(0.52 * r.width(), 0.36 * r.height());
            let q = 0.42 * w * grow;
            slice(pt, c + vec2(-0.03 * w, 0.0), q, 0.5, 1.0, a);
            slice(pt, c + vec2(0.03 * w, 0.16 * w), q, 0.0, 0.5, b);
        }
        _ => {
            // The sun behind a square.
            let c = r.min + vec2(0.62 * r.width(), 0.36 * r.height());
            pt.rect_filled(Rect::from_min_max(pos2(r.left(), c.y), pos2(c.x, r.bottom())), 0.0, b);
            pt.circle_filled(c, 0.36 * w * grow, a);
        }
    }
}

/// Rounds the corners of a plate that has been painted over: four pieces of
/// the page.
fn round(pt: &egui::Painter, r: Rect, q: f32, page: Color32) {
    const N: u32 = 10;
    for (c, dx, dy) in [(r.left_top(), 1.0f32, 1.0f32), (r.right_top(), -1.0, 1.0), (r.right_bottom(), -1.0, -1.0), (r.left_bottom(), 1.0, -1.0)] {
        let m = c + vec2(dx * q, dy * q);
        let arc: Vec<Pos2> = (0..=N)
            .map(|i| {
                let a = std::f32::consts::FRAC_PI_2 * i as f32 / N as f32;
                m - vec2(dx * q * a.cos(), dy * q * a.sin())
            })
            .collect();
        let mut fan = egui::Mesh::default();
        // A little further than the corner: edges lie between pixels.
        fan.colored_vertex(c - vec2(dx, dy), page);
        for p in [c - vec2(dx, -dy * q)].into_iter().chain(arc.iter().copied()).chain([c - vec2(-dx * q, dy)]) {
            fan.colored_vertex(p, page);
        }
        for i in 1..N + 3 {
            fan.add_triangle(0, i, i + 1);
        }
        pt.add(egui::Shape::mesh(fan));
        pt.add(egui::epaint::PathShape::line(arc, egui::Stroke::new(1.0_f32, page)));
    }
}

/// Returns whether anything in the picture moves by itself.
pub fn stage(ui: &Ui, ctx: &Ctx, k: Look, plates: &[Rect; 5]) -> bool {
    let id = egui::Id::new("skankbrass-stage");
    let mut m: Moving = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.1);
    let shared = &ctx.params().ui;
    let mut moves = false;
    for (l, a) in m.loud.iter_mut().zip(&shared.horns) {
        let now = take_f32(a);
        let now = if now > AUDIBLE { (0.42 * (1.0 + now).ln()).min(1.0) } else { 0.0 };
        // Up at once, down in a quarter of a second.
        *l = if now > *l { now } else { *l + (now - *l) * (1.0 - (-dt / 0.13).exp()) };
        if *l < 0.004 {
            *l = 0.0;
        }
        moves |= *l > 0.0;
    }
    let seats = [crate::dsp::arrange::Lineup::Five, crate::dsp::arrange::Lineup::Three, crate::dsp::arrange::Lineup::Seven][chosen(ctx, P::Lineup).min(2)].seats();
    for (i, (who, r)) in BAND.iter().zip(plates).enumerate() {
        plate(ui, ctx, k, i, who, *r, seats, &mut m);
    }
    ui.data_mut(|d| d.insert_temp(id, m));
    moves
}

fn plate(ui: &Ui, ctx: &Ctx, k: Look, i: usize, who: &Musician, r: Rect, seats: [bool; crate::dsp::arrange::SEATS], m: &mut Moving) {
    let (g, s) = (k.page, k.s);
    let shared = &ctx.params().ui;
    let foot = (56.0 * s).min(0.34 * r.height());
    let picture = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() - foot));
    let base = Rect::from_min_max(pos2(r.left(), picture.bottom()), r.max);
    let here = who.seats.iter().flatten().any(|s| seats[*s]);
    let muted = ctx.get_param(who.level) < 0.005;
    let loud = who.seats.iter().flatten().map(|s| m.loud[*s]).fold(0.0, f32::max);
    let resp = ui.interact(picture, ui.id().with(who.name), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() && here {
        if muted {
            ctx.automate(who.level, f64::from(m.out[i].take().unwrap_or(super::controls::at_first(who.level) as f32)));
        } else {
            m.out[i] = Some(ctx.get_param(who.level));
            ctx.automate(who.level, 0.0);
        }
    }

    let pt = ui.painter().with_clip_rect(picture.intersect(ui.clip_rect()));
    pt.rect_filled(picture, 0.0, g.plate[i]);
    ground(&pt, picture, i, g, loud);
    let quiet = !here || muted;
    // The figure: as large as the plate allows, its lower edge out of sight.
    let [left, right, up, down] = who.reach;
    let size = ((picture.width() * 0.98) / (left + right)).max(0.62 * picture.height() / (up + down)).min(0.90 * picture.height() / (up + down));
    let side = if who.flip { -1.0 } else { 1.0 };
    let middle = picture.center().x - side * 0.5 * (right - left) * size;
    let floor = picture.bottom() + 4.0 * s;
    let cut = |of: Of, away: f32| {
        let c = match of {
            Of::Ink => g.body,
            Of::Cream => CREAM,
            Of::Brass => g.brass,
            Of::Coat => g.coat[i],
            Of::Trim => g.trim[i],
        };
        mix(c, g.plate[i], away)
    };
    for (j, seat) in who.seats.iter().enumerate().rev() {
        let Some(seat) = seat.filter(|s| j == 0 || seats[*s]) else { continue };
        let l = if quiet { 0.0 } else { m.loud[seat] };
        // Behind and to the side stands the second one.
        let (dx, small, away) = if j == 1 {
            (-0.30 * picture.width(), 0.86, 0.10)
        } else if who.seats[1].is_some_and(|s| seats[s]) {
            (0.10 * picture.width(), 0.96, 0.0)
        } else {
            (0.0, 1.0, 0.0)
        };
        let size = size * small;
        let away = if !here {
            0.90
        } else if muted {
            0.72
        } else {
            away
        };
        // Leaning back into it.
        let at = pos2(middle + side * dx - side * 0.05 * l * picture.width(), floor - down * size - 0.035 * l * picture.height());
        let how = Laid { at, size, turn: -side * 0.13 * l, flip: who.flip };
        if l > 0.02 {
            grow(&pt, how, who, l, g.leaf[i]);
        }
        lay(&pt, who.drawn, how, |of| cut(of, away));
    }

    // The foot of the plate: a name, a note, a level. The note moves up into
    // the picture where there is not room for both.
    let pt = ui.painter();
    pt.rect_filled(base, 0.0, g.body);
    round(pt, r, (20.0 * s).min(0.2 * r.width()), g.paper);
    let narrow = r.width() < 168.0 * s;
    let pad = (13.0 * s).min(0.10 * r.width());
    let line = base.top() + 0.34 * base.height();
    let sign = if quiet { mix(g.sign[i], g.body, 0.55) } else { g.sign[i] };
    let playing = who.seats[0].map(|s| load_f32(&shared.notes[s])).filter(|n| *n > 0.0 && !quiet);
    if let Some(key) = playing {
        let tag = vec2(38.0 * s, 20.0 * s);
        let spot = if narrow { Rect::from_min_size(r.min + vec2(0.6 * pad, 0.6 * pad), tag) } else { Rect::from_min_size(pos2(base.right() - pad - tag.x, line - 0.5 * tag.y), tag) };
        pill(pt, spot, sign);
        text(pt, spot.center(), Align2::CENTER_CENTER, &note(key), k.label(13.0 * s), readable(sign), tag.x - 6.0 * s);
    }
    // All five in one size: that of the longest.
    let room = base.width() - 2.0 * pad - if narrow { 0.0 } else { 42.0 * s };
    let names = BAND.each_ref().map(|m| if narrow { m.short } else { m.name });
    let size = names.iter().fold(15.0 * s, |size, n| {
        let wide = pt.layout_no_wrap((*n).to_owned(), k.poster(15.0 * s), CREAM).size().x;
        size.min(15.0 * s * room / wide)
    });
    text(pt, pos2(base.left() + pad, line), Align2::LEFT_CENTER, names[i], k.poster(size), if quiet { mix(CREAM, g.body, 0.5) } else { CREAM }, room);
    let track = Rect::from_min_max(pos2(base.left() + pad, base.top() + 0.66 * base.height()), pos2(base.right() - pad, base.top() + 0.66 * base.height() + 7.0 * s));
    slider(ui, ctx, k, who.level, track, sign, mix(g.body, CREAM, 0.22), CREAM);
}

/// Leaves out of a bell: as large as it is loud.
fn grow(pt: &egui::Painter, how: Laid, who: &Musician, loud: f32, col: Color32) {
    let bell: Pos2 = how.point(who.bell);
    let up = if who.flip { -who.to } else { who.to } * std::f32::consts::TAU + how.turn;
    for (turn, size) in [(-0.62, 0.62), (0.58, 0.70), (0.0, 0.92)] {
        let size = how.size * size * loud.sqrt() * 1.05;
        lay(pt, cutouts::LEAF, Laid { at: bell, size, turn: up + turn, flip: turn < 0.0 }, |_| col);
    }
}

/// Two bars for what comes out, in the header.
pub fn meter(ui: &Ui, ctx: &Ctx, k: Look, r: Rect) -> bool {
    let id = egui::Id::new("skankbrass-meter");
    let mut peaks: [f32; 2] = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.1);
    let mut moves = false;
    let bar = 0.36 * r.height();
    for (j, (p, a)) in peaks.iter_mut().zip(&ctx.params().ui.peaks).enumerate() {
        let now = take_f32(a);
        *p = if now > *p { now } else { *p * (-dt / 0.22).exp() };
        if *p < 1e-4 {
            *p = 0.0;
        }
        moves |= *p > 0.0;
        // −48 dB … 0.
        let v = ((20.0 * p.max(1e-6).log10() + 48.0) / 48.0).clamp(0.0, 1.0);
        let row = Rect::from_min_size(pos2(r.left(), r.top() + j as f32 * (r.height() - bar)), vec2(r.width(), bar));
        pill(ui.painter(), row, k.page.tone);
        if v > 0.0 {
            let full = Rect::from_min_size(row.min, vec2((v * row.width()).max(bar), bar));
            pill(ui.painter(), full, if *p > 0.95 { k.page.dial[0] } else { k.page.mark });
        }
    }
    ui.data_mut(|d| d.insert_temp(id, peaks));
    moves
}
