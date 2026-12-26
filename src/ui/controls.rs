//! The controls: rows of segments for a choice, discs for an amount.

use super::Ctx;
use super::cut::*;
use crate::params::{SkankParamsParamId as P, choices};
use egui::{Align2, Color32, CursorIcon, Rect, Response, Sense, Ui, pos2, vec2};
use truce_core::editor::PluginContextReadF32;

pub const CHOICES: [(P, &str); 4] = [(P::Lineup, "Line-up"), (P::Voicing, "Voicing"), (P::Style, "Phrasing"), (P::Place, "Place")];

/// What it is, and where its middle is: at the bottom, or half way.
pub const DIALS: [(P, &str, bool); 12] = [
    (P::Heat, "Heat", true),
    (P::Tongue, "Tongue", false),
    (P::Scoop, "Scoop", false),
    (P::Fall, "Fall", false),
    (P::Vibrato, "Vibrato", false),
    (P::Rasp, "Rasp", false),
    (P::Air, "Air", false),
    (P::Loose, "Loose", false),
    (P::Room, "Room", false),
    (P::Tape, "Tape", false),
    (P::Width, "Width", false),
    (P::Volume, "Level", false),
];

pub fn chosen(ctx: &Ctx, id: P) -> usize {
    let n = choices(id).len().max(3);
    (ctx.get_param(id) * (n - 1) as f32).round() as usize
}

pub fn choose(ctx: &Ctx, id: P, i: usize) {
    let n = choices(id).len().max(3);
    ctx.automate(id, i as f64 / (n - 1) as f64);
}

/// The value a parameter has out of the box, 0 … 1.
pub fn at_first(id: P) -> f64 {
    static FIRST: std::sync::OnceLock<crate::params::Values> = std::sync::OnceLock::new();
    FIRST.get_or_init(crate::params::Values::default).normal(id)
}

/// Dragging, the wheel, and a double click for how it was: the same for
/// everything that has an amount. `along`: travel for the whole range,
/// pixels, to the right and up.
pub fn turn(ui: &Ui, ctx: &Ctx, id: P, resp: &Response, along: [f32; 2]) {
    if resp.drag_started() {
        ctx.begin_edit(id);
    }
    if resp.dragged() {
        let d = resp.drag_delta();
        let fine = if ui.input(|i| i.modifiers.shift) { 0.15 } else { 1.0 };
        let by = fine * (d.x / along[0] - d.y / along[1]);
        ctx.set_param(id, f64::from((ctx.get_param(id) + by).clamp(0.0, 1.0)));
    }
    if resp.drag_stopped() {
        ctx.end_edit(id);
    }
    if resp.double_clicked() {
        ctx.automate(id, at_first(id));
    }
    if resp.hovered() {
        let wheel = ui.input(|i| i.smooth_scroll_delta.y);
        if wheel != 0.0 {
            ctx.automate(id, f64::from((ctx.get_param(id) + 0.0012 * wheel).clamp(0.0, 1.0)));
        }
    }
}

pub fn choice(ui: &Ui, ctx: &Ctx, k: Look, i: usize, r: Rect) {
    let (id, name) = CHOICES[i];
    let (pt, g, s) = (ui.painter(), k.page, k.s);
    let names = choices(id);
    let track = Rect::from_min_max(pos2(r.left(), r.top() + 19.0 * s), pos2(r.right(), r.bottom() - 3.0 * s));
    text(pt, pos2(r.left() + 0.35 * track.height(), r.top() + 9.0 * s), Align2::LEFT_CENTER, name, k.label(12.5 * s), g.dim, r.width());
    pill(pt, track, g.tone);
    let now = chosen(ctx, id);
    let inner = track.shrink(3.0 * s);
    for (j, n) in names.iter().enumerate() {
        let c = cell(inner, j, names.len());
        let resp = ui.interact(c, ui.id().with((name, j)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if resp.clicked() && j != now {
            choose(ctx, id, j);
        }
        let on = j == now;
        if on {
            pill(pt, c, g.mark);
        } else if resp.hovered() {
            pill(pt, c, mix(g.tone, g.mark, 0.16));
        }
        text(pt, c.center(), Align2::CENTER_CENTER, n, k.label(13.5 * s), if on { g.on_mark } else { g.ink }, c.width() - 10.0 * s);
    }
}

pub fn dial(ui: &Ui, ctx: &Ctx, k: Look, i: usize, r: Rect) {
    let (id, name, middle) = DIALS[i];
    let (g, s) = (k.page, k.s);
    let resp = ui.interact(r, ui.id().with(name), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
    turn(ui, ctx, id, &resp, [260.0 * s.max(0.7), 170.0 * s.max(0.7)]);
    let v = ctx.get_param(id).clamp(0.0, 1.0);
    let held = resp.hovered() || resp.dragged();
    let pt = ui.painter();
    // With room beside it the disc is as high as its row; without, the
    // lettering goes underneath.
    let beside = r.width() > 1.62 * r.height();
    let radius = if beside { 0.5 * r.height() - 9.0 * s } else { (0.5 * r.width() - 6.0 * s).min(29.0 * s) };
    let words = 62.0 * s;
    let c = if beside { pos2(r.center().x - 0.5 * (words + 8.0 * s), r.center().y) } else { pos2(r.center().x, r.top() + 4.0 * s + radius) };
    let col: Color32 = g.dial[i % g.dial.len()];
    pt.circle_filled(c, radius, if held { mix(g.tone, col, 0.25) } else { g.tone });
    // As much of the disc as there is of it: from the top, all the way round;
    // or from the top to either side for what can be less than usual.
    let (from, to) = if middle { ((0.5 * v - 0.25).min(0.0) * 2.0, (0.5 * v - 0.25).max(0.0) * 2.0) } else { (0.0, v) };
    if from < 0.0 {
        slice(pt, c, radius, 1.0 + from, 1.0, col);
    }
    slice(pt, c, radius, from.max(0.0), to, col);
    let here = if middle { v - 0.5 } else { v };
    // A hand, so that nothing and everything can be told apart.
    let tip = on_circle(c, radius - 5.5 * s, here);
    pt.line_segment([c, tip], egui::Stroke::new(2.6 * s, g.ink));
    pt.circle_filled(c, 3.4 * s, g.ink);
    pt.circle_filled(tip, 4.2 * s, g.ink);
    pt.circle_filled(tip, 1.8 * s, g.paper);
    let shown = if middle { format!("{:+.0}", 200.0 * (v - 0.5)) } else { format!("{:.0}", 100.0 * v) };
    let shown = if shown == "+0" || shown == "-0" { "0".to_owned() } else { shown };
    let dim = if held { g.ink } else { g.dim };
    if beside {
        let x = c.x + radius + 10.0 * s;
        text(pt, pos2(x, c.y - 9.0 * s), Align2::LEFT_CENTER, name, k.label(14.5 * s), g.ink, words);
        text(pt, pos2(x, c.y + 9.5 * s), Align2::LEFT_CENTER, &shown, k.label(14.0 * s), dim, words);
    } else {
        text(pt, pos2(c.x, c.y + radius + 11.5 * s), Align2::CENTER_CENTER, name, k.label(13.0 * s), g.ink, r.width());
        text(pt, pos2(c.x, c.y + radius + 25.5 * s), Align2::CENTER_CENTER, &shown, k.label(11.5 * s), dim, r.width());
    }
}

/// A level: a thick line with a hand on it.
pub fn slider(ui: &Ui, ctx: &Ctx, k: Look, id: P, r: Rect, full: Color32, rest: Color32, hand: Color32) {
    let grip = r.expand2(vec2(4.0 * k.s, 6.0 * k.s));
    let resp = ui.interact(grip, ui.id().with(("level", id as u32)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
    if (resp.drag_started() || resp.clicked())
        && let Some(p) = resp.interact_pointer_pos()
    {
        // To where it was taken hold of, unless that is the hand.
        let x = r.left() + ctx.get_param(id) * r.width();
        if (p.x - x).abs() > 10.0 * k.s {
            ctx.automate(id, f64::from(((p.x - r.left()) / r.width()).clamp(0.0, 1.0)));
        }
    }
    turn(ui, ctx, id, &resp, [r.width(), 400.0]);
    let v = ctx.get_param(id).clamp(0.0, 1.0);
    let pt = ui.painter();
    let x = r.left() + v * r.width();
    let gap = 4.0 * k.s;
    let thick = r.height();
    if x - gap > r.left() + 1.0 {
        card(pt, Rect::from_min_max(r.min, pos2(x - gap, r.bottom())), 0.35 * thick, full);
    }
    if x + gap < r.right() - 1.0 {
        card(pt, Rect::from_min_max(pos2(x + gap, r.top()), r.max), 0.35 * thick, rest);
    }
    let h = if resp.hovered() || resp.dragged() { 1.7 } else { 1.45 };
    pill(pt, Rect::from_center_size(pos2(x, r.center().y), vec2(3.6 * k.s, h * thick)), hand);
}
