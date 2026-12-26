//! Paper and scissors: the palettes, the lettering, and the shapes that
//! everything in the editor is cut from. Flat colours; circles, squares and
//! triangles as they were taught in Weimar, leaves as they were cut in Nice.

use egui::epaint::{CornerRadiusF32, PathShape, RectShape};
use egui::{Align2, Color32, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use std::f32::consts::TAU;
use std::sync::Arc;

/// What a piece of a musician is cut from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Of {
    Ink,
    Cream,
    Brass,
    Coat,
    Trim,
}

/// One piece: a polygon with its triangles, or a line with a width.
pub struct Layer {
    pub paper: Of,
    pub points: &'static [[f32; 2]],
    pub triangles: &'static [[u16; 3]],
    pub width: f32,
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

pub const INK: Color32 = rgb(0x14_1626);
pub const CREAM: Color32 = rgb(0xFF_F4DC);
const BLUE: Color32 = rgb(0x21_3FBE);
const DEEP: Color32 = rgb(0x16_2A80);
const GOLD: Color32 = rgb(0xFF_C62E);
const RED: Color32 = rgb(0xF9_5A3C);
const PINK: Color32 = rgb(0xFF_9CC0);
const MINT: Color32 = rgb(0x7F_DCCB);
const JADE: Color32 = rgb(0x0F_8F6B);
const PLUM: Color32 = rgb(0x5B_2A86);

/// A page: what the controls lie on, and what the five plates are cut from.
pub struct Page {
    pub paper: Color32,
    /// A tone deeper: tracks, and what is not chosen.
    pub tone: Color32,
    pub ink: Color32,
    pub dim: Color32,
    /// What is chosen, and lettering on it.
    pub mark: Color32,
    pub on_mark: Color32,
    /// The plates, the geometry on them, and the leaves.
    pub plate: [Color32; 5],
    pub shape: [Color32; 5],
    pub second: [Color32; 5],
    pub leaf: [Color32; 5],
    /// The musicians' coats.
    pub coat: [Color32; 5],
    pub trim: [Color32; 5],
    /// What each goes by, on the dark foot of a plate.
    pub sign: [Color32; 5],
    pub body: Color32,
    pub brass: Color32,
    /// The dials take these in turn.
    pub dial: [Color32; 4],
}

pub const PAGES: [Page; 3] = [
    // Daylight.
    Page {
        paper: rgb(0xFF_F7E6),
        tone: rgb(0xEA_DFC8),
        ink: INK,
        dim: rgb(0x6A_6254),
        mark: BLUE,
        on_mark: CREAM,
        plate: [BLUE, RED, GOLD, JADE, PINK],
        shape: [GOLD, PINK, RED, GOLD, RED],
        second: [DEEP, rgb(0xD9_3F25), CREAM, rgb(0x0A_6F55), CREAM],
        leaf: [PINK, CREAM, BLUE, PINK, BLUE],
        coat: [GOLD, BLUE, JADE, RED, MINT],
        trim: [CREAM, GOLD, RED, CREAM, RED],
        sign: [GOLD, PINK, rgb(0x8C_D67A), rgb(0xFF_7B5E), MINT],
        body: INK,
        brass: GOLD,
        dial: [RED, BLUE, GOLD, JADE],
    },
    // By lamplight.
    Page {
        paper: rgb(0xF6_D9A4),
        tone: rgb(0xE2_BD80),
        ink: rgb(0x2B_1420),
        dim: rgb(0x7A_5638),
        mark: rgb(0x9E_2F2A),
        on_mark: rgb(0xFF_EFCF),
        plate: [rgb(0x7B_1F34), rgb(0xE9_7B2A), rgb(0x24_3A6B), rgb(0xF2_B632), rgb(0x2F_6B52)],
        shape: [rgb(0xF6_A9A0), rgb(0xFF_E1A6), rgb(0xE9_7B2A), rgb(0x9E_2F2A), rgb(0xF6_A9A0)],
        second: [rgb(0x5C_1326), rgb(0xCF_6216), rgb(0x18_294F), rgb(0xFF_E1A6), rgb(0x1F_4F3B)],
        leaf: [rgb(0xF2_B632), rgb(0x7B_1F34), rgb(0xF2_B632), rgb(0x24_3A6B), rgb(0xF2_B632)],
        coat: [rgb(0xE9_7B2A), rgb(0x24_3A6B), rgb(0xF6_A9A0), rgb(0x2F_6B52), rgb(0xF2_B632)],
        trim: [rgb(0xFF_EFCF); 5],
        sign: [rgb(0xF2_B632), rgb(0xF6_A9A0), rgb(0xE9_9A4A), rgb(0xFF_E1A6), rgb(0x9C_CBA6)],
        body: rgb(0x2B_1420),
        brass: rgb(0xF9_C648),
        dial: [rgb(0x9E_2F2A), rgb(0x2F_6B52), rgb(0xE9_7B2A), rgb(0x24_3A6B)],
    },
    // Night.
    Page {
        paper: rgb(0x17_1930),
        tone: rgb(0x2E_3154),
        ink: CREAM,
        dim: rgb(0xA9_AACB),
        mark: GOLD,
        on_mark: INK,
        plate: [PLUM, BLUE, rgb(0x0B_6B62), rgb(0xC2_3A2B), rgb(0x24_2A5E)],
        shape: [PINK, MINT, RED, PINK, RED],
        second: [rgb(0x41_1B66), DEEP, rgb(0x08_514B), rgb(0x95_2519), rgb(0x18_1C45)],
        leaf: [MINT, PINK, GOLD, MINT, GOLD],
        coat: [MINT, RED, PINK, GOLD, rgb(0x4F_8BFF)],
        trim: [CREAM, CREAM, GOLD, CREAM, GOLD],
        sign: [MINT, rgb(0xFF_7B5E), PINK, GOLD, rgb(0x8F_B4FF)],
        body: rgb(0x0B_0C1A),
        brass: GOLD,
        dial: [RED, MINT, GOLD, PINK],
    },
];

/// Renamed subsets of an open typeface (assets/OFL.txt).
const FACES: [(&str, &[u8]); 2] = [("skankbrass-poster", include_bytes!("../../assets/skankbrass-poster.ttf")), ("skankbrass-label", include_bytes!("../../assets/skankbrass-label.ttf"))];

/// Sizes and colours every drawing needs.
#[derive(Clone, Copy)]
pub struct Look {
    /// Size of the controls, 1 = as drawn.
    pub s: f32,
    pub page: &'static Page,
    /// The lettering is loaded.
    pub letters: bool,
}

impl Look {
    fn font(&self, face: usize, size: f32) -> FontId {
        let size = size.max(8.0);
        if self.letters { FontId::new(size, FontFamily::Name(FACES[face].0.into())) } else { FontId::proportional(size) }
    }

    pub fn poster(&self, size: f32) -> FontId {
        self.font(0, size)
    }

    pub fn label(&self, size: f32) -> FontId {
        self.font(1, size)
    }
}

/// Load the lettering once; it is there from the next pass on.
pub fn load_letters(ctx: &egui::Context) -> bool {
    let family = FontFamily::Name(FACES[0].0.into());
    if ctx.fonts(|f| f.definitions().families.contains_key(&family)) {
        return true;
    }
    let id = egui::Id::new("skankbrass-letters");
    if !ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) {
        let mut defs = ctx.fonts(|f| f.definitions().clone());
        for (name, data) in FACES {
            defs.font_data.insert(name.into(), Arc::new(egui::FontData::from_static(data)));
            // Whatever the subset lacks comes from the standard faces.
            let mut chain = vec![name.to_owned()];
            chain.extend(defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
            defs.families.insert(FontFamily::Name(name.into()), chain);
        }
        ctx.set_fonts(defs);
        ctx.data_mut(|d| d.insert_temp(id, true));
        // Lay this very frame out again with the face in place.
        ctx.request_discard("lettering");
    }
    false
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Ink or cream, whichever can be read on `on`.
pub fn readable(on: Color32) -> Color32 {
    let l = 0.299 * f32::from(on.r()) + 0.587 * f32::from(on.g()) + 0.114 * f32::from(on.b());
    if l > 140.0 { INK } else { CREAM }
}

/// A line of lettering, made smaller until it fits into `room`.
pub fn text(pt: &Painter, at: Pos2, align: Align2, s: &str, font: FontId, col: Color32, room: f32) -> Rect {
    let mut g = pt.layout_no_wrap(s.to_owned(), font.clone(), col);
    if g.size().x > room && room > 0.0 {
        g = pt.layout_no_wrap(s.to_owned(), FontId::new((font.size * room / g.size().x).max(6.0), font.family), col);
    }
    let r = align.anchor_size(at, g.size());
    pt.galley(r.min, g, col);
    r
}

pub fn pill(pt: &Painter, r: Rect, col: Color32) {
    pt.add(RectShape::filled(r, CornerRadiusF32::same(0.5 * r.height().min(r.width())), col));
}

pub fn card(pt: &Painter, r: Rect, round: f32, col: Color32) {
    pt.add(RectShape::filled(r, CornerRadiusF32::same(round), col));
}

/// A ring in a card's outline.
pub fn ring(pt: &Painter, r: Rect, round: f32, wide: f32, col: Color32) {
    pt.add(RectShape::stroke(r, CornerRadiusF32::same(round), Stroke::new(wide, col), StrokeKind::Inside));
}

/// Part of a disc, from `from` to `to` in turns, clockwise from the top.
pub fn slice(pt: &Painter, c: Pos2, r: f32, from: f32, to: f32, col: Color32) {
    if to - from <= 1e-3 || r <= 0.0 {
        return;
    }
    if to - from >= 0.999 {
        pt.circle_filled(c, r, col);
        return;
    }
    // Convex pieces: never more than a third of a turn at once.
    let pieces = ((to - from) / 0.33).ceil().max(1.0) as usize;
    for i in 0..pieces {
        let (a, b) = (from + (to - from) * i as f32 / pieces as f32, from + (to - from) * (i + 1) as f32 / pieces as f32);
        let n = ((b - a) * (24.0 + r)).ceil().clamp(3.0, 48.0) as usize;
        let mut p = vec![c];
        p.extend((0..=n).map(|k| on_circle(c, r, a + (b - a) * k as f32 / n as f32)));
        pt.add(PathShape::convex_polygon(p, col, Stroke::new(0.6_f32, col)));
    }
}

/// `turn` clockwise from the top.
pub fn on_circle(c: Pos2, r: f32, turn: f32) -> Pos2 {
    let a = TAU * turn;
    c + r * vec2(a.sin(), -a.cos())
}

/// A band along a circle, as wide as `wide`.
pub fn arc(pt: &Painter, c: Pos2, r: f32, from: f32, to: f32, wide: f32, col: Color32) {
    let n = ((to - from).abs() * (20.0 + 1.2 * r)).ceil().clamp(2.0, 96.0) as usize;
    let p: Vec<Pos2> = (0..=n).map(|k| on_circle(c, r, from + (to - from) * k as f32 / n as f32)).collect();
    pt.add(PathShape::line(p, Stroke::new(wide, col)));
}

pub fn triangle(pt: &Painter, p: [Pos2; 3], col: Color32) {
    pt.add(PathShape::convex_polygon(p.to_vec(), col, Stroke::NONE));
}

/// How a drawing is laid on the page: about its zero, turned, sized, and
/// perhaps the other way round.
#[derive(Clone, Copy)]
pub struct Laid {
    pub at: Pos2,
    pub size: f32,
    pub turn: f32,
    pub flip: bool,
}

impl Laid {
    pub fn point(&self, p: [f32; 2]) -> Pos2 {
        let x = if self.flip { -p[0] } else { p[0] };
        let (s, c) = self.turn.sin_cos();
        self.at + self.size * vec2(c * x - s * p[1], s * x + c * p[1])
    }
}

/// Lays pieces on the page, each cut from the paper that `of` says.
pub fn lay(pt: &Painter, layers: &[Layer], how: Laid, of: impl Fn(Of) -> Color32) {
    for l in layers {
        let col = of(l.paper);
        let p: Vec<Pos2> = l.points.iter().map(|q| how.point(*q)).collect();
        if l.width > 0.0 {
            let w = l.width * how.size;
            let closed = p.len() > 2 && (p[0] - p[p.len() - 1]).length() < 0.5;
            for end in [p[0], p[p.len() - 1]] {
                pt.circle_filled(end, 0.5 * w, col);
            }
            pt.add(if closed { PathShape::closed_line(p, Stroke::new(w, col)) } else { PathShape::line(p, Stroke::new(w, col)) });
            continue;
        }
        let mut m = Mesh::default();
        for q in &p {
            m.colored_vertex(*q, col);
        }
        for t in l.triangles {
            m.add_triangle(t[0].into(), t[1].into(), t[2].into());
        }
        pt.add(Shape::mesh(m));
        // The edge of a mesh is as jagged as the screen: a hair of the same
        // paper around it is not.
        pt.add(PathShape::closed_line(p, Stroke::new(1.0_f32, col)));
    }
}

/// A plain arrow head.
pub fn chevron(pt: &Painter, c: Pos2, to: Vec2, r: f32, col: Color32) {
    let side = vec2(-to.y, to.x);
    pt.add(PathShape::line(vec![c - 0.5 * r * to + r * side, c + 0.5 * r * to, c - 0.5 * r * to - r * side], Stroke::new(0.42 * r, col)));
}

pub fn cell(r: Rect, i: usize, n: usize) -> Rect {
    let w = r.width() / n.max(1) as f32;
    Rect::from_min_size(pos2(r.left() + i as f32 * w, r.top()), vec2(w, r.height()))
}
