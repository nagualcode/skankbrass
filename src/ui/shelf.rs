//! The presets: a pill in the header, and the shelf behind it.

use super::Ctx;
use super::controls::choose;
use super::cut::*;
use super::cutouts;
use crate::params::{SOUND, Values, choices};
use crate::presets::{PRESETS, SHELVES};
use egui::{Align2, CursorIcon, Rect, Sense, Ui, pos2, vec2};
use std::sync::atomic::Ordering;
use truce_core::editor::PluginContextReadF32;

/// Everything as this preset has it.
pub fn load(ctx: &Ctx, i: usize) {
    let v = PRESETS[i].values();
    for id in SOUND {
        if choices(id).is_empty() {
            ctx.automate(id, v.normal(id));
        } else {
            choose(ctx, id, v.get(id) as usize);
        }
    }
    ctx.params().ui.preset_epoch.fetch_add(1, Ordering::Relaxed);
}

/// The preset that is loaded, if nothing has been turned since.
pub fn current(ctx: &Ctx) -> Option<usize> {
    let same = |v: &Values| SOUND.iter().all(|id| (f64::from(ctx.get_param(*id)) - v.normal(*id)).abs() < 2e-3);
    PRESETS.iter().position(|p| same(&p.values()))
}

fn open_id() -> egui::Id {
    egui::Id::new("skankbrass-shelf")
}

pub fn is_open(ui: &Ui) -> bool {
    #[cfg(test)]
    if FOR_A_PICTURE.load(Ordering::Relaxed) {
        return true;
    }
    ui.data(|d| d.get_temp(open_id())).unwrap_or(false)
}

/// Pictures are taken without anybody to open it.
#[cfg(test)]
pub static FOR_A_PICTURE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn set_open(ui: &Ui, open: bool) {
    ui.data_mut(|d| d.insert_temp(open_id(), open));
}

/// What was last chosen here: where the arrows go on from.
fn last(ui: &Ui, ctx: &Ctx) -> (Option<usize>, usize) {
    let id = open_id().with("last");
    let now = current(ctx);
    let at = now.or_else(|| ui.data(|d| d.get_temp(id))).unwrap_or(0);
    ui.data_mut(|d| d.insert_temp(id, at));
    (now, at)
}

pub fn header(ui: &Ui, ctx: &Ctx, k: Look, r: Rect) {
    let (g, s) = (k.page, k.s);
    let pt = ui.painter();
    let (now, at) = last(ui, ctx);
    pill(pt, r, g.ink);
    let h = r.height();
    for (j, dir) in [(0usize, -1.0f32), (1, 1.0)] {
        let c = Rect::from_min_size(pos2(if j == 0 { r.left() } else { r.right() - h }, r.top()), vec2(h, h));
        let resp = ui.interact(c, ui.id().with(("step", j)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if resp.hovered() {
            pt.circle_filled(c.center(), 0.40 * h, mix(g.ink, g.paper, 0.18));
        }
        chevron(pt, c.center(), vec2(dir, 0.0), 5.5 * s, g.paper);
        if resp.clicked() {
            let n = PRESETS.len();
            load(ctx, if j == 0 { (at + n - 1) % n } else { (at + 1) % n });
        }
    }
    let name = Rect::from_min_max(pos2(r.left() + h, r.top()), pos2(r.right() - h, r.bottom()));
    let resp = ui.interact(name, ui.id().with("preset"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        set_open(ui, !is_open(ui));
    }
    let words = PRESETS[at].name;
    let changed = now.is_none();
    let t = text(pt, name.center() - vec2(6.0 * s, 0.0), Align2::CENTER_CENTER, words, k.poster(16.0 * s), g.paper, name.width() - 44.0 * s);
    if changed {
        // Something has been turned.
        pt.circle_filled(pos2(t.left() - 11.0 * s, t.center().y), 3.6 * s, g.dial[2]);
    }
    chevron(pt, pos2(t.right() + 14.0 * s, t.center().y + 1.0 * s), vec2(0.0, if is_open(ui) { -1.0 } else { 1.0 }), 4.0 * s, g.paper);
}

/// A row of them, no two alike, in every colour there is.
fn leaves(pt: &egui::Painter, k: Look, r: Rect) {
    let tall = r.height().min(230.0 * k.s);
    let n = ((r.width() / (0.80 * tall)).round() as usize).clamp(1, 40);
    let step = r.width() / n as f32;
    for i in 0..n {
        let u = (i * 7 % 5) as f32 / 4.0;
        let size = tall * (0.74 + 0.26 * u) / 138.0;
        let flip = i % 3 == 1;
        // Its stem is not in the middle of it.
        let aside = if flip { 24.0 } else { -24.0 };
        let at = pos2(r.left() + (i as f32 + 0.5) * step + aside * size, r.bottom());
        let col = k.page.dial[(3 * i + 1) % k.page.dial.len()];
        lay(pt, cutouts::LEAF, Laid { at, size, turn: 0.22 * (u - 0.5), flip }, |_| col);
    }
}

/// The open shelf lies on top of everything under the header.
pub fn shelf(ui: &Ui, ctx: &Ctx, k: Look, r: Rect) {
    if !is_open(ui) {
        return;
    }
    let (g, s) = (k.page, k.s);
    // Whatever is under it does not feel the mouse.
    let back = ui.interact(r, ui.id().with("shelf"), Sense::click_and_drag());
    let pt = ui.painter();
    pt.rect_filled(r, 0.0, g.paper);
    let inner = r.shrink2(vec2(14.0 * s, 6.0 * s));
    let now = current(ctx);
    let columns = if inner.width() > 760.0 * s {
        4
    } else if inner.width() > 400.0 * s {
        2
    } else {
        1
    };
    let rows = SHELVES.len().div_ceil(columns);
    let most = (0..SHELVES.len()).map(|c| PRESETS.iter().filter(|p| p.shelf == c).count()).max().unwrap_or(1) as f32;
    // As large as fits.
    let unit = (inner.height() / (rows as f32 * (1.25 + most) + 0.9)).min(48.0 * s);
    let w = inner.width() / columns as f32;
    // What room is left belongs to the leaves.
    let free = Rect::from_min_max(pos2(inner.left(), inner.top() + rows as f32 * unit * (1.25 + most) + 0.1 * unit), pos2(inner.right(), inner.bottom() - 0.9 * unit));
    if free.height() > 1.2 * unit {
        leaves(pt, k, free);
    }
    let mut said = None;
    for (c, title) in SHELVES.iter().enumerate() {
        let x = inner.left() + (c % columns) as f32 * w;
        let y = inner.top() + (c / columns) as f32 * unit * (1.25 + most);
        let col = g.dial[c % g.dial.len()];
        pt.circle_filled(pos2(x + 0.36 * unit, y + 0.55 * unit), 0.17 * unit, col);
        text(pt, pos2(x + 0.72 * unit, y + 0.55 * unit), Align2::LEFT_CENTER, title, k.poster(0.38 * unit), g.ink, w - unit);
        for (j, (i, p)) in PRESETS.iter().enumerate().filter(|(_, p)| p.shelf == c).enumerate() {
            let b = Rect::from_min_size(pos2(x, y + (1.10 + j as f32) * unit), vec2(w - 0.3 * unit, 0.86 * unit));
            let resp = ui.interact(b, ui.id().with(("on the shelf", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let on = now == Some(i);
            pill(
                pt,
                b,
                if on {
                    g.mark
                } else if resp.hovered() {
                    mix(g.tone, col, 0.35)
                } else {
                    g.tone
                },
            );
            text(pt, b.left_center() + vec2(0.45 * unit, 0.0), Align2::LEFT_CENTER, p.name, k.label(0.36 * unit), if on { g.on_mark } else { g.ink }, b.width() - 0.8 * unit);
            if resp.hovered() || (on && said.is_none()) {
                said = Some(p.comment);
            }
            if resp.clicked() {
                load(ctx, i);
                set_open(ui, false);
            }
        }
    }
    if let Some(words) = said {
        text(pt, pos2(inner.left() + 0.2 * unit, inner.bottom() - 0.4 * unit), Align2::LEFT_CENTER, words, k.label(0.34 * unit), g.dim, inner.width());
    }
    if back.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        set_open(ui, false);
    }
}
