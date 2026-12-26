//! The editor: five plates with a musician on each, rows of segments, twelve
//! discs. Colours and leaves after cut paper, geometry after the Bauhaus,
//! manners after Material Design: large targets, one shape for one kind of
//! thing, and what is chosen is filled.
//!
//! - [`plan`]: where everything goes in a window of any size;
//! - [`cut`]: the papers, the lettering, the shapes;
//! - [`cutouts`]: the musicians, written by tools/cutouts.py;
//! - [`stage`]: the plates;
//! - [`controls`]: what one can take hold of;
//! - [`shelf`]: the presets;
//! - [`clock`]: when to paint, and when not to.

pub mod clock;
pub mod controls;
pub mod cut;
#[rustfmt::skip]
pub mod cutouts;
pub mod plan;
pub mod shelf;
pub mod stage;

use crate::params::{SkankParams, SkankParamsParamId as P};
use cut::{Look, PAGES, card, load_letters, mix, pill, slice, text, triangle};
use egui::{Align2, CursorIcon, Rect, Sense, Ui, pos2, vec2};
use plan::{Plan, plan};
use std::sync::Arc;
use truce_core::editor::{PluginContext, PluginContextReadF32};
use truce_egui::EditorUi;

pub const WINDOW_W: u32 = 1120;
pub const WINDOW_H: u32 = 720;
pub const MIN_W: u32 = 360;
pub const MIN_H: u32 = 380;
pub const MAX_W: u32 = 2800;
pub const MAX_H: u32 = 1900;

type Ctx = PluginContext<SkankParams>;

pub fn visuals() -> egui::Visuals {
    let mut v = egui::Visuals::light();
    v.panel_fill = PAGES[0].paper;
    v.window_fill = PAGES[0].paper;
    v
}

/// The plan for this window, made again only when it has changed.
fn planned(ui: &Ui, win: Rect) -> Arc<Plan> {
    let id = egui::Id::new("skankbrass-plan");
    let kept = ui.data(|d| d.get_temp::<Arc<Plan>>(id)).filter(|p| p.win == win);
    kept.unwrap_or_else(|| {
        let p = Arc::new(plan(win));
        ui.data_mut(|d| d.insert_temp(id, p.clone()));
        p
    })
}

/// The editor as the framework keeps it: from one opening of the window to
/// the next.
pub struct Window {
    params: Arc<SkankParams>,
    clock: clock::Clock,
    open: bool,
}

impl Window {
    pub fn new(params: Arc<SkankParams>) -> Self {
        Self { params, clock: clock::Clock::default(), open: false }
    }
}

impl EditorUi<SkankParams> for Window {
    fn opened(&mut self, _: &Ctx) {
        // Another window: the clock of the last one is of no use to it.
        self.clock.stop();
        self.open = true;
    }

    fn ui(&mut self, ui: &mut Ui, ctx: &Ctx) {
        let moves = panel(ui, ctx);
        // (Pictures are taken without a window.)
        if self.open {
            self.clock.painted(ui.ctx(), &self.params, moves);
        }
    }
}

/// A disc, a square, a triangle and a slice: a bell, seen by somebody from
/// Dessau.
fn mark(ui: &Ui, k: Look, r: Rect) {
    let (pt, g) = (ui.painter(), k.page);
    let q = 0.5 * r.height();
    card(pt, Rect::from_min_size(r.min, vec2(q, q)), 0.0, g.dial[1]);
    slice(pt, r.min + vec2(q, q), q, 0.0, 0.25, g.dial[2]);
    pt.circle_filled(r.min + vec2(0.5 * q, 1.5 * q), 0.5 * q, g.dial[0]);
    triangle(pt, [r.min + vec2(q, q), r.min + vec2(2.0 * q, q), r.min + vec2(q, 2.0 * q)], g.ink);
}

/// One frame. Returns whether anything in it moves by itself.
pub fn panel(ui: &mut Ui, ctx: &Ctx) -> bool {
    let win = ui.max_rect();
    let p = planned(ui, win);
    let page = &PAGES[((ctx.get_param(P::Palette) * 2.0).round() as usize).min(2)];
    let k = Look { s: p.s, page, letters: load_letters(ui.ctx()) };
    let s = p.s;
    ui.painter().rect_filled(win, 0.0, page.paper);

    let side = 0.80 * p.title.height();
    let logo = Rect::from_min_size(p.title.min + vec2(2.0 * s, 0.10 * p.title.height()), vec2(side, side));
    mark(ui, k, logo);
    text(ui.painter(), pos2(logo.right() + 10.0 * s, p.title.center().y), Align2::LEFT_CENTER, "Skankbrass", k.poster(29.0 * s), page.ink, p.title.right() - logo.right() - 10.0 * s);

    let open = shelf::is_open(ui);
    let mut moves = false;
    if !open {
        moves |= stage::stage(ui, ctx, k, &p.plates);
        for (i, r) in p.choices.iter().enumerate() {
            controls::choice(ui, ctx, k, i, *r);
        }
        for (i, r) in p.dials.iter().enumerate() {
            controls::dial(ui, ctx, k, i, *r);
        }
    }

    // What comes out, the light, and an end to everything.
    let b = p.buttons;
    let h = b.height();
    let round = Rect::from_min_size(pos2(b.right() - h, b.top()), vec2(h, h));
    let light = round.translate(vec2(-h - 6.0 * s, 0.0));
    let bars = Rect::from_min_max(pos2(b.left(), b.center().y - 6.0 * s), pos2(light.left() - 8.0 * s, b.center().y + 6.0 * s));
    if bars.width() > 8.0 {
        moves |= stage::meter(ui, ctx, k, bars);
    }
    let pt = ui.painter();
    let resp = ui.interact(light, ui.id().with("light"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    pill(pt, light, if resp.hovered() { mix(page.tone, page.mark, 0.2) } else { page.tone });
    let c = light.center();
    pt.circle_filled(c, 0.24 * h, page.dial[2]);
    let now = (ctx.get_param(P::Palette) * 2.0).round() as usize;
    if now == 1 {
        slice(pt, c, 0.24 * h, 0.0, 0.5, page.ink);
    } else if now == 2 {
        pt.circle_filled(c + vec2(0.11 * h, -0.08 * h), 0.20 * h, page.tone);
    }
    if resp.clicked() {
        ctx.automate(P::Palette, ((now + 1) % 3) as f64 / 2.0);
    }
    let resp = ui.interact(round, ui.id().with("stop"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    pill(pt, round, if resp.hovered() { mix(page.dial[0], page.ink, 0.25) } else { page.dial[0] });
    card(pt, Rect::from_center_size(round.center(), vec2(0.30 * h, 0.30 * h)), 0.05 * h, cut::CREAM);
    if resp.clicked() {
        ctx.params().ui.preset_epoch.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    shelf::shelf(ui, ctx, k, Rect::from_min_max(pos2(win.left(), p.presets.bottom() + 6.0 * s), win.max));
    shelf::header(ui, ctx, k, p.presets);
    moves
}

#[cfg(test)]
mod tests;
