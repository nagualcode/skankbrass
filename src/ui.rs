//! The poster stays free of gestures. The strip below is the live score.
use crate::{SectionParams, SectionParamsParamId as P, patches};
use egui::{
    Align2, Color32 as Color, FontId, Pos2, Rect, Sense, Shape, Stroke, TextureHandle, Ui, pos2,
    vec2,
};
use std::sync::atomic::Ordering;
use truce_core::editor::{PluginContext, PluginContextReadF32};

type Ctx = PluginContext<SectionParams>;
const INK: Color = Color::from_rgb(19, 21, 37);
const CREAM: Color = Color::from_rgb(255, 247, 225);
const GOLD: Color = Color::from_rgb(255, 204, 55);
const CORAL: Color = Color::from_rgb(255, 116, 84);
const MINT: Color = Color::from_rgb(121, 220, 200);
const PINK: Color = Color::from_rgb(255, 158, 193);
const COLORS: [Color; 4] = [GOLD, CORAL, PINK, MINT];
const DIALS: [(P, &str); 8] = [
    (P::Heat, "Heat"),
    (P::Air, "Air"),
    (P::Scoop, "Scoop"),
    (P::Loose, "Loose"),
    (P::Fall, "Fall"),
    (P::Room, "Room"),
    (P::Width, "Width"),
    (P::Volume, "Level"),
];

struct Frame<'a> {
    ui: &'a Ui,
    ctx: &'a Ctx,
    o: Pos2,
    s: f32,
    bg: Color,
    fg: Color,
    muted: Color,
    accent: Color,
}
impl Frame<'_> {
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        self.o + vec2(x, y) * self.s
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.pt(x, y), self.s * vec2(w, h))
    }
    fn fill(&self, r: Rect, radius: f32, c: Color) {
        self.ui.painter().rect_filled(r, radius * self.s, c);
    }
    fn label(&self, r: Rect, text: &str, size: f32, c: Color) {
        let p = self.ui.painter();
        let galley = |s| p.layout_no_wrap(text.to_string(), FontId::proportional(s), c);
        let mut g = galley(size * self.s);
        if g.size().x > r.width() {
            g = galley(size * self.s * r.width() / g.size().x);
        }
        let origin = Align2::CENTER_CENTER.anchor_size(r.center(), g.size()).min;
        p.galley(origin, g, c);
    }
    fn button(&self, r: Rect, id: &str) -> bool {
        self.ui
            .interact(r, self.ui.id().with(id), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    }
    fn header(&self, w: f32, tall: bool) {
        let ctx = self.ctx;
        let p = self.ui.painter();
        let (x, y) = if tall { (20., 83.) } else { (432., 21.) };
        // A rising sun cut from a stack of four strips of paper.
        for j in 0..4 {
            let y = 20. + j as f32 * 12.;
            let d = [10., 3., 0., 5.][j];
            self.fill(
                self.rect(20. + d, y, 56. - 2. * d, 9.),
                4.,
                [GOLD, CORAL, self.accent, self.fg][j],
            );
        }
        self.label(self.rect(85., 13., 310., 59.), "Skankbrass", 48., self.fg);
        let palette = (ctx.get_param(P::Palette) * 2.).round() as usize;
        let swatch = self.rect(w - 169., 21., 43., 43.);
        self.fill(swatch, 24., self.fg);
        p.circle_filled(swatch.center(), 10. * self.s, GOLD);
        p.circle_filled(
            swatch.center() + vec2(5., -4.) * self.s,
            8. * self.s,
            self.fg,
        );
        if self.button(swatch, "Light") {
            ctx.automate(P::Palette, ((palette + 1) % 3) as f64 * 0.5);
        }
        let cut = self.rect(w - 115., 21., 95., 43.);
        self.fill(cut, 23., self.muted);
        self.label(cut, "PANIC", 13., self.fg);
        if self.button(cut, "Cut") {
            ctx.params().display.cut.fetch_add(1, Ordering::Relaxed);
        }
        let width = if tall { w - 40. } else { w - x - 190. };
        let r = self.rect(x, y, width, 43.);
        self.fill(r, 24., self.fg);
        let patches = patches();
        let c = ctx.params().controls();
        let active = patches.iter().position(|(_, v)| {
            v.mode == c.mode
                && v.style == c.style
                && v.values()
                    .iter()
                    .zip(c.values())
                    .all(|(a, b)| (a - b).abs() < 0.0005)
        });
        let name = active.map_or("Custom", |i| patches[i].0);
        self.label(self.rect(x + 42., y, width - 84., 43.), name, 16., self.bg);
        for (j, d) in [-1., 1.].into_iter().enumerate() {
            let a = x + 22. + j as f32 * (width - 44.);
            p.add(Shape::line(
                vec![
                    self.pt(a - d * 3., y + 15.),
                    self.pt(a + d * 3., y + 21.),
                    self.pt(a - d * 3., y + 27.),
                ],
                Stroke::new(self.s * 2.5, self.bg),
            ));
        }
        let back = self.button(self.rect(x, y, 44., 43.), "Previous");
        if back || self.button(self.rect(x + 44., y, width - 44., 43.), "Next") {
            let n = patches.len();
            let idx = if back {
                (active.unwrap_or(0) + n - 1) % n
            } else {
                (active.unwrap_or(n - 1) + 1) % n
            };
            let patch = patches[idx].1;
            ctx.automate(P::Voicing, patch.mode as f64 * 0.5);
            ctx.automate(P::Style, patch.style as f64 * 0.5);
            for ((id, _), value) in DIALS.iter().zip(patch.values()) {
                ctx.automate(*id, value as f64);
            }
            ctx.params().display.cut.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn band(&self, w: f32, y: f32) -> f32 {
        let tex_id = self.ui.id().with("band");
        let texture = self
            .ui
            .ctx()
            .data_mut(|d| d.get_temp::<TextureHandle>(tex_id));
        let texture = texture.unwrap_or_else(|| {
            let decoder =
                png::Decoder::new(std::io::Cursor::new(include_bytes!("../assets/band.png")));
            let mut reader = decoder.read_info().unwrap();
            let mut data = vec![0; reader.output_buffer_size().unwrap()];
            let info = reader.next_frame(&mut data).unwrap();
            let img =
                egui::ColorImage::from_rgb([info.width as usize, info.height as usize], &data);
            let t = self
                .ui
                .ctx()
                .load_texture("Four chairs", img, egui::TextureOptions::LINEAR);
            self.ui.ctx().data_mut(|d| d.insert_temp(tex_id, t.clone()));
            t
        });
        let h = (w - 40.) * 0.2625;
        let r = self.rect(20., y, w - 40., h);
        self.fill(self.rect(20., y, w - 40., h + 47.), 16., INK);
        self.ui.painter().add(egui::Shape::image(
            texture.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color::WHITE,
        ));
        let cell = (w - 40.) / 4.;
        for (i, name) in ["TROMBONE", "TENOR", "ALTO", "TRUMPET"].iter().enumerate() {
            let key = self.ctx.params().display.notes[i].load(Ordering::Relaxed);
            let x = 20. + i as f32 * cell;
            let center = y + h + 23.;
            let note = if key == 0 {
                "--".into()
            } else {
                format!(
                    "{}{}",
                    [
                        "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"
                    ][key as usize % 12],
                    key / 12 - 1
                )
            };
            let lamp = self.rect(x + cell * 0.68, center - 13., cell * 0.25, 26.);
            let color = if key == 0 {
                Color::from_rgb(51, 53, 70)
            } else {
                COLORS[i]
            };
            self.fill(lamp, 12., color);
            self.label(lamp, &note, 14., if key == 0 { CREAM } else { INK });
            self.label(
                self.rect(x + 7., center - 14., cell * 0.61, 28.),
                name,
                14.,
                COLORS[i],
            );
        }
        y + h + 47.
    }
    fn select(&self, x: f32, y: f32, width: f32, id: P, name: &str, labels: [&str; 3]) {
        self.label(self.rect(x, y, 99., 48.), name, 13., self.fg);
        let r = self.rect(x + 105., y, width - 105., 48.);
        self.fill(r, 25., self.muted);
        let step = r.width() / 3.;
        let value = (self.ctx.get_param(id) * 2.).round() as usize;
        let response = self
            .ui
            .interact(r, self.ui.id().with(name), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            self.ctx.automate(
                id,
                ((p.x - r.left()) / step).floor().clamp(0., 2.) as f64 / 2.,
            );
        }
        if response.dragged() {
            let amount = response.drag_delta().y;
            let drag_id = response.id.with("turn");
            let mut d = self
                .ui
                .data(|data| data.get_temp::<f32>(drag_id))
                .unwrap_or_default()
                - amount;
            if d.abs() > 18. * self.s {
                self.ctx
                    .automate(id, ((value as f32 + d.signum()).clamp(0., 2.) / 2.) as f64);
                d = 0.;
            }
            self.ui.data_mut(|data| data.insert_temp(drag_id, d));
        }
        for (i, label) in labels.iter().enumerate() {
            let cell =
                Rect::from_min_size(r.min + vec2(i as f32 * step, 0.), vec2(step, r.height()))
                    .shrink(4. * self.s);
            if i == value {
                self.fill(cell, 22., self.accent);
            }
            self.label(cell, label, 15., if i == value { self.bg } else { self.fg });
        }
    }

    fn dial(&self, i: usize, x: f32, y: f32, w: f32) {
        let (id, name) = DIALS[i];
        let r = self.rect(x - w * 0.5, y, w, 128.);
        let response = self
            .ui
            .interact(r, self.ui.id().with(name), Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::ResizeVertical);
        let v = self.ctx.get_param(id);
        if response.drag_started() {
            self.ctx.begin_edit(id);
        }
        if response.dragged() {
            let scale = if self.ui.input(|i| i.modifiers.shift) {
                750.
            } else {
                150.
            };
            self.ctx.set_param(
                id,
                (v - response.drag_delta().y / (scale * self.s)).clamp(0., 1.) as f64,
            );
        }
        if response.drag_stopped() {
            self.ctx.end_edit(id);
        }
        if response.double_clicked() {
            self.ctx.automate(id, patches()[0].1.values()[i] as f64);
        }
        let p = self.ui.painter();
        let center = self.pt(x, y + 45.);
        let point = |t: f32, r: f32| {
            let a = 2.32 + 4.785 * t;
            center + vec2(a.cos(), a.sin()) * r * self.s
        };
        let color = COLORS[[1, 3, 0, 2, 2, 0, 3, 1][i]];
        for (t, c) in [(1., self.muted), (v, color)] {
            let arc = (0..=48).map(|j| point(t * j as f32 / 48., 41.)).collect();
            p.add(Shape::line(arc, Stroke::new(7. * self.s, c)));
        }
        p.circle_filled(
            center,
            32. * self.s,
            if response.hovered() {
                self.accent
            } else {
                self.fg
            },
        );
        p.line_segment(
            [point(v, 17.), point(v, 29.)],
            Stroke::new(3.5 * self.s, self.bg),
        );
        self.label(
            self.rect(x - 25., y + 34., 50., 22.),
            &format!("{:.0}", 100. * v),
            14.,
            self.bg,
        );
        self.label(
            self.rect(x - w * 0.48, y + 90., w * 0.96, 26.),
            name,
            18.,
            self.fg,
        );
    }
}

pub fn panel(ui: &mut Ui, ctx: &Ctx) {
    let full = ui.max_rect();
    let tall = full.aspect_ratio() < 1.04;
    let (w, h) = if tall { (620., 810.) } else { (1000., 650.) };
    let s = (full.width() / w).min(full.height() / h);
    let (bg, fg, muted, accent) = match (ctx.get_param(P::Palette) * 2.).round() as usize {
        1 => (
            Color::from_rgb(249, 217, 165),
            INK,
            Color::from_rgb(224, 186, 129),
            Color::from_rgb(120, 51, 37),
        ),
        2 => (
            Color::from_rgb(28, 31, 50),
            CREAM,
            Color::from_rgb(61, 65, 88),
            MINT,
        ),
        _ => (
            CREAM,
            INK,
            Color::from_rgb(232, 222, 198),
            Color::from_rgb(33, 60, 180),
        ),
    };
    let f = Frame {
        ui,
        ctx,
        o: full.center() - vec2(w, h) * s * 0.5,
        s,
        bg,
        fg,
        muted,
        accent,
    };
    ui.painter().rect_filled(full, 0., bg);
    f.header(w, tall);
    let top = f.band(w, if tall { 145. } else { 86. }) + 19.;
    let width = if tall { w - 40. } else { 468. };
    f.select(
        20.,
        top,
        width,
        P::Voicing,
        "VOICING",
        ["Smart", "Open", "Octaves"],
    );
    f.select(
        if tall { 20. } else { 512. },
        top + if tall { 60. } else { 0. },
        width,
        P::Style,
        "PHRASING",
        ["Natural", "Chop", "Swell"],
    );
    let cols = if tall { 4 } else { 8 };
    let cell = (w - 40.) / cols as f32;
    for i in 0..8 {
        f.dial(
            i,
            20. + cell * (0.5 + (i % cols) as f32),
            top + if tall { 134. } else { 74. } + 134. * (i / cols) as f32,
            cell,
        );
    }
    f.fill(f.rect(20., h - 44., w - 40., 2.), 0., muted);
    f.label(f.rect(20., h - 37., 145., 30.), "JARDIM SONORO", 13., fg);
    let width: f32 = if tall { 136. } else { 175. };
    f.label(f.rect(w - 232., h - 37., 53., 30.), "OUT", 11., fg);
    for (j, id) in [P::MeterL, P::MeterR].iter().enumerate() {
        let val = ctx.get_meter(*id).sqrt().clamp(0., 1.);
        let y = h - 28. + 8. * j as f32;
        f.fill(f.rect(w - 176., y, width.min(156.), 5.), 2., muted);
        f.fill(f.rect(w - 176., y, width.min(156.) * val, 5.), 2., accent);
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(33));
}
