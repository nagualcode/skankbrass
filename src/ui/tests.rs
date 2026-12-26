//! The editor as a hand meets it: pointer events in, parameters out.

use super::controls::{CHOICES, DIALS, at_first, chosen};
use super::*;
use crate::params::{SOUND, choices};
use crate::presets::PRESETS;
use egui::{Pos2, Vec2};
use std::sync::atomic::Ordering;
use truce::prelude::*;

const SIZE: (f32, f32) = (WINDOW_W as f32, WINDOW_H as f32);
/// From left to right.
const LEVELS: [P; 5] = [P::LvTrombone, P::LvTenor, P::LvSecond, P::LvAlto, P::LvTrumpet];

fn window((w, h): (f32, f32)) -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(w, h))
}

/// A host that does what it is told.
fn live(params: &Arc<SkankParams>) -> Ctx {
    let (a, b, c, d) = (params.clone(), params.clone(), params.clone(), params.clone());
    PluginContext::from_closures(
        truce_core::editor::ClosureBridge {
            begin_edit: Box::new(|_| {}),
            set_param: Box::new(move |id, v| a.set_normalized(id, v)),
            end_edit: Box::new(|_| {}),
            request_resize: Box::new(|_, _| false),
            get_param: Box::new(move |id| b.get_normalized(id).unwrap_or(0.5)),
            get_param_plain: Box::new(move |id| c.get_plain(id).unwrap_or(0.0)),
            format_param: Box::new(move |id| d.format_value(id, d.get_plain(id).unwrap_or(0.0)).unwrap_or_default()),
            get_meter: Box::new(|_| 0.0),
            get_state: Box::new(Vec::new),
            set_state: Box::new(|_| {}),
            transport: Box::new(|| None),
        },
        params.clone() as Arc<dyn Params>,
    )
    .with_params(params.clone())
}

struct Hand {
    params: Arc<SkankParams>,
    ctx: Ctx,
    egui: egui::Context,
    size: (f32, f32),
    clock: f64,
}

impl Hand {
    fn new(size: (f32, f32)) -> Self {
        let params = Arc::new(SkankParams::new());
        let ctx = live(&params);
        let mut h = Self { params, ctx, egui: egui::Context::default(), size, clock: 0.0 };
        h.frame(vec![]);
        h.frame(vec![]);
        h
    }

    /// One frame of the editor with these events.
    fn frame(&mut self, events: Vec<egui::Event>) {
        self.clock += 0.016;
        let input = egui::RawInput { screen_rect: Some(window(self.size)), events, focused: true, time: Some(self.clock), ..Default::default() };
        let _ = self.egui.run_ui(input, |ui| {
            panel(ui, &self.ctx);
        });
    }

    fn press(&mut self, pos: Pos2, pressed: bool) {
        self.frame(vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::default() }]);
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![egui::Event::PointerMoved(at)]);
        self.press(at, true);
        self.press(at, false);
        self.frame(vec![]);
        // Not the first half of a double click.
        self.clock += 1.0;
    }

    /// Press at `from`, move by `by` in steps, let go.
    fn drag(&mut self, from: Pos2, by: Vec2) {
        self.frame(vec![egui::Event::PointerMoved(from)]);
        self.press(from, true);
        for i in 1..=8 {
            self.frame(vec![egui::Event::PointerMoved(from + by * (i as f32 / 8.0))]);
        }
        self.press(from + by, false);
        self.frame(vec![]);
        self.clock += 1.0;
    }

    fn get(&self, id: P) -> f32 {
        self.ctx.get_param(id)
    }

    fn epoch(&self) -> u32 {
        self.params.ui.preset_epoch.load(Ordering::Relaxed)
    }

    fn open(&self) -> bool {
        self.egui.data(|d| d.get_temp(egui::Id::new("skankbrass-shelf"))).unwrap_or(false)
    }
}

/// Every control of the sound is somewhere on the panel, and nothing is
/// there twice.
#[test]
fn every_parameter_has_a_control() {
    let mut on: Vec<u32> = CHOICES.iter().map(|c| c.0 as u32).chain(DIALS.iter().map(|d| d.0 as u32)).chain(LEVELS.iter().map(|l| *l as u32)).collect();
    on.sort_unstable();
    let mut want: Vec<u32> = SOUND.iter().map(|id| *id as u32).collect();
    want.sort_unstable();
    assert_eq!(on, want);
}

#[test]
fn choices_answer_a_click() {
    for size in [SIZE, (420.0, 900.0)] {
        for (i, (id, name)) in CHOICES.into_iter().enumerate() {
            let mut h = Hand::new(size);
            let r = plan(window(size)).choices[i];
            let n = choices(id).len();
            for j in (0..n).rev() {
                h.click(pos2(r.left() + (j as f32 + 0.5) / n as f32 * r.width(), r.bottom() - 0.32 * r.height()));
                assert_eq!(chosen(&h.ctx, id), j, "{name} in {size:?}");
            }
        }
    }
}

/// Up is more, down is less, twice is as it was, and the wheel turns it as
/// well.
#[test]
fn dials_turn() {
    for size in [SIZE, (420.0, 900.0)] {
        for (i, (id, name, _)) in DIALS.into_iter().enumerate() {
            let mut h = Hand::new(size);
            let c = plan(window(size)).dials[i].center();
            let first = h.get(id);
            h.drag(c, vec2(0.0, -30.0));
            let up = h.get(id);
            assert!(up > first + 0.02 || first > 0.95, "{name}: {first} -> {up}");
            h.drag(c, vec2(0.0, 60.0));
            assert!(h.get(id) < up, "{name} does not go down");
            h.click(c);
            h.clock -= 1.0;
            h.click(c);
            assert!((f64::from(h.get(id)) - at_first(id)).abs() < 1e-3, "{name}: twice does not reset it");
            let before = h.get(id);
            for _ in 0..8 {
                h.frame(vec![egui::Event::PointerMoved(c), egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -40.0), phase: egui::TouchPhase::Move, modifiers: egui::Modifiers::default() }]);
            }
            for _ in 0..20 {
                h.frame(vec![]);
            }
            assert!(h.get(id) < before || before == 0.0, "{name}: the wheel does nothing");
        }
    }
}

/// A musician who is clicked goes for a smoke, and comes back as loud as
/// before.
#[test]
fn musicians_can_be_sent_out() {
    let mut h = Hand::new(SIZE);
    for (i, id) in LEVELS.into_iter().enumerate() {
        let r = plan(window(SIZE)).plates[i];
        let at = pos2(r.center().x, r.top() + 0.4 * r.height());
        let before = h.get(id);
        h.click(at);
        assert!(h.get(id) < 0.01, "{id:?} still plays");
        h.click(at);
        assert!((h.get(id) - before).abs() < 1e-3, "{id:?} comes back at {}", h.get(id));
    }
}

/// Under each of them there is a slider, and it goes where the pointer goes.
#[test]
fn levels_follow_the_pointer() {
    for size in [SIZE, (480.0, 860.0), (1000.0, 420.0)] {
        for (i, id) in LEVELS.into_iter().enumerate() {
            let r = plan(window(size)).plates[i];
            let mut found = false;
            let mut y = r.bottom() - 4.0;
            while y > r.top() + 0.5 * r.height() && !found {
                let mut h = Hand::new(size);
                h.drag(pos2(r.left() + 0.25 * r.width(), y), vec2(0.5 * r.width(), 0.0));
                found = h.get(id) > 0.6 && (f64::from(h.get(id)) - at_first(id)).abs() > 0.01;
                y -= 5.0;
            }
            assert!(found, "no slider for {id:?} in {size:?}");
        }
    }
}

/// The shelf opens, loads what is touched, silences the band and closes; a
/// click beside the names closes it without loading anything.
#[test]
fn the_shelf_answers() {
    let mut h = Hand::new(SIZE);
    let pill = plan(window(SIZE)).presets;
    let current = |h: &Hand| shelf::current(&h.ctx);
    assert_eq!(current(&h), Some(0));
    h.click(pill.center());
    assert!(h.open(), "the shelf did not open");
    let epoch = h.epoch();
    // Down the second column until a line answers.
    let mut y = 120.0;
    while h.open() {
        assert!(y < 500.0, "nothing on the shelf answers");
        h.click(pos2(0.36 * SIZE.0, y));
        y += 11.0;
    }
    // (A gap between two lines closes it as well: that is not what we want.)
    if h.epoch() == epoch {
        h.click(pill.center());
        h.click(pos2(0.36 * SIZE.0, y + 6.0));
    }
    assert_eq!(h.epoch(), epoch + 1, "the band was not silenced");
    let now = current(&h).expect("a preset is loaded");
    assert_ne!(now, 0);
    // The arrows, once round.
    let half = 0.5 * pill.height();
    h.click(pos2(pill.right() - half, pill.center().y));
    assert_eq!(current(&h), Some((now + 1) % PRESETS.len()));
    h.click(pos2(pill.left() + half, pill.center().y));
    h.click(pos2(pill.left() + half, pill.center().y));
    assert_eq!(current(&h), Some((now + PRESETS.len() - 1) % PRESETS.len()));
    // Beside the names.
    let (epoch, before) = (h.epoch(), current(&h));
    h.click(pill.center());
    assert!(h.open());
    h.click(pos2(SIZE.0 - 5.0, SIZE.1 - 5.0));
    assert!(!h.open());
    assert_eq!((h.epoch(), current(&h)), (epoch, before));
    // Whatever has been turned is no preset any more.
    let c = plan(window(SIZE)).dials[2].center();
    h.drag(c, vec2(0.0, -40.0));
    assert_eq!(current(&h), None);
}

#[test]
fn light_and_stop() {
    let mut h = Hand::new(SIZE);
    let b = plan(window(SIZE)).buttons;
    let stop = pos2(b.right() - 0.5 * b.height(), b.center().y);
    let light = stop - vec2(b.height() + 6.0 * plan(window(SIZE)).s, 0.0);
    for want in [0.5, 1.0, 0.0] {
        h.click(light);
        assert!((h.get(P::Palette) - want).abs() < 1e-6);
    }
    let epoch = h.epoch();
    h.click(stop);
    assert_eq!(h.epoch(), epoch + 1);
}

/// Every window there is a plan for paints, open shelf and all, and so do
/// some there is none for.
#[test]
fn any_window_paints() {
    for (w, h) in plan::WINDOWS.into_iter().chain([(MIN_W, MIN_H), (MAX_W, MAX_H), (90, 40), (3000, 60)]) {
        let mut hand = Hand::new((w as f32, h as f32));
        let pill = plan(window(hand.size)).presets;
        hand.click(pill.center());
        hand.frame(vec![]);
    }
}

/// `cargo test --release --lib editor_cost -- --ignored --nocapture`
#[test]
#[ignore = "prints a time"]
fn editor_cost() {
    let mut h = Hand::new(SIZE);
    for s in 0..7 {
        crate::params::store_f32(&h.params.ui.notes[s], 60.0 + s as f32);
    }
    let t = std::time::Instant::now();
    for i in 0..400 {
        for s in 0..7 {
            crate::params::store_f32(&h.params.ui.horns[s], 3.0 + (i % 7) as f32);
        }
        h.frame(vec![]);
    }
    println!("{:.2} ms a frame, without the graphics card", t.elapsed().as_secs_f64() * 1e3 / 400.0);
}
