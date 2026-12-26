//! What can be turned, and what the engine makes of it.

use crate::SkankParamsParamId as P;
use crate::dsp::arrange::{Lineup as Seats, SEATS, Voicing as Voices};
use crate::dsp::band::{Phrasing as Shape, Rules};
use crate::dsp::engine::Settings;
use crate::dsp::player::Style;
use crate::dsp::studio::{Place as Where, Tone};
use std::sync::atomic::{AtomicU32, Ordering};
use truce::prelude::*;

#[derive(ParamEnum)]
pub enum Lineup {
    Five,
    Three,
    Seven,
}

// New voicings go last: sessions save the index.
#[derive(ParamEnum)]
pub enum Voicing {
    Smart,
    Open,
    Octaves,
    #[name = "As Played"]
    Played,
}

#[derive(ParamEnum)]
pub enum Phrasing {
    Natural,
    Chop,
    Swell,
}

#[derive(ParamEnum)]
pub enum Place {
    Studio,
    Hall,
    Yard,
}

#[derive(ParamEnum)]
pub enum Paper {
    Paper,
    Lamp,
    Night,
}

#[derive(Params)]
pub struct SkankParams {
    #[param(name = "Line-up", group = "Section", default = 0)]
    pub lineup: EnumParam<Lineup>,
    #[param(name = "Voicing", group = "Section", default = 0)]
    pub voicing: EnumParam<Voicing>,
    #[param(name = "Phrasing", group = "Section", default = 0)]
    pub style: EnumParam<Phrasing>,
    #[param(name = "Place", group = "Studio", default = 0)]
    pub place: EnumParam<Place>,
    #[param(name = "Heat", group = "Playing", range = "linear(0,1)", default = 0.5, unit = "%")]
    pub heat: FloatParam,
    #[param(name = "Tongue", group = "Playing", range = "linear(0,1)", default = 0.55, unit = "%")]
    pub tongue: FloatParam,
    #[param(name = "Scoop", group = "Playing", range = "linear(0,1)", default = 0.8, unit = "%")]
    pub scoop: FloatParam,
    #[param(name = "Fall", group = "Playing", range = "linear(0,1)", default = 0.28, unit = "%")]
    pub fall: FloatParam,
    #[param(name = "Vibrato", group = "Playing", range = "linear(0,1)", default = 0.4, unit = "%")]
    pub vibrato: FloatParam,
    #[param(name = "Rasp", group = "Playing", range = "linear(0,1)", default = 0.0, unit = "%")]
    pub rasp: FloatParam,
    #[param(name = "Air", group = "Playing", range = "linear(0,1)", default = 0.25, unit = "%")]
    pub air: FloatParam,
    #[param(name = "Loose", group = "Playing", range = "linear(0,1)", default = 0.6, unit = "%")]
    pub loose: FloatParam,
    #[param(name = "Room", group = "Studio", range = "linear(0,1)", default = 0.45, unit = "%")]
    pub room: FloatParam,
    #[param(name = "Tape", group = "Studio", range = "linear(0,1)", default = 0.58, unit = "%")]
    pub tape: FloatParam,
    #[param(name = "Width", group = "Studio", range = "linear(0,1)", default = 0.4, unit = "%")]
    pub width: FloatParam,
    #[param(name = "Level", group = "Studio", range = "linear(0,1)", default = 0.7, unit = "%")]
    pub volume: FloatParam,
    #[param(name = "Trumpet", group = "Levels", range = "linear(0,1)", default = 0.7, unit = "%")]
    pub lv_trumpet: FloatParam,
    #[param(name = "Alto", group = "Levels", range = "linear(0,1)", default = 0.7, unit = "%")]
    pub lv_alto: FloatParam,
    #[param(name = "Tenor", group = "Levels", range = "linear(0,1)", default = 0.7, unit = "%")]
    pub lv_tenor: FloatParam,
    #[param(name = "Second Tenor", group = "Levels", range = "linear(0,1)", default = 0.7, unit = "%")]
    pub lv_second: FloatParam,
    #[param(name = "Trombone", group = "Levels", range = "linear(0,1)", default = 0.7, unit = "%")]
    pub lv_trombone: FloatParam,
    #[param(name = "Palette", group = "Panel", default = 0)]
    pub palette: EnumParam<Paper>,
    #[param(name = "Panic", group = "Panel", default = 0)]
    pub panic: BoolParam,
    #[skip]
    pub ui: UiShared,
}

/// Everything that a preset sets.
pub const SOUND: [P; 21] = [P::Lineup, P::Voicing, P::Style, P::Place, P::Heat, P::Tongue, P::Scoop, P::Fall, P::Vibrato, P::Rasp, P::Air, P::Loose, P::Room, P::Tape, P::Width, P::Volume, P::LvTrumpet, P::LvAlto, P::LvTenor, P::LvSecond, P::LvTrombone];

/// Choices that a control has, for those that have any.
pub fn choices(id: P) -> &'static [&'static str] {
    match id {
        P::Lineup => &["Five", "Three", "Seven"],
        P::Voicing => &["Smart", "Open", "Octaves", "Played"],
        P::Style => &["Natural", "Chop", "Swell"],
        P::Place => &["Studio", "Hall", "Yard"],
        _ => &[],
    }
}

/// The name of a control on a command line: that of its field.
pub fn key(id: P) -> &'static str {
    match id {
        P::Lineup => "lineup",
        P::Voicing => "voicing",
        P::Style => "phrasing",
        P::Place => "place",
        P::Heat => "heat",
        P::Tongue => "tongue",
        P::Scoop => "scoop",
        P::Fall => "fall",
        P::Vibrato => "vibrato",
        P::Rasp => "rasp",
        P::Air => "air",
        P::Loose => "loose",
        P::Room => "room",
        P::Tape => "tape",
        P::Width => "width",
        P::Volume => "level",
        P::LvTrumpet => "trumpet",
        P::LvAlto => "alto",
        P::LvTenor => "tenor",
        P::LvSecond => "second",
        P::LvTrombone => "trombone",
        P::Palette => "palette",
        P::Panic => "panic",
    }
}

/// Plain values in the order of [`SOUND`]: an index for a choice.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Values(pub [f32; SOUND.len()]);

impl Default for Values {
    /// As it comes out of the box.
    fn default() -> Self {
        SkankParams::new().values()
    }
}

impl Values {
    pub fn get(&self, id: P) -> f32 {
        SOUND.iter().position(|p| *p == id).map_or(0.0, |i| self.0[i])
    }

    pub fn set(&mut self, id: P, v: f32) {
        if let Some(i) = SOUND.iter().position(|p| *p == id) {
            self.0[i] = v;
        }
    }

    /// 0 … 1, as hosts have it.
    pub fn normal(&self, id: P) -> f64 {
        let n = choices(id).len();
        f64::from(if n > 1 { self.get(id) / (n - 1) as f32 } else { self.get(id) })
    }

    pub fn settings(&self) -> Settings {
        let i = |id| self.get(id) as usize;
        let v = |id| self.get(id).clamp(0.0, 1.0);
        let level = |id| (v(id) / 0.7).powi(2);
        let phrasing = [Shape::Natural, Shape::Chop, Shape::Swell][i(P::Style).min(2)];
        let mut faders = [1.0; SEATS];
        for (seats, id) in [(&[0usize, 1][..], P::LvTrumpet), (&[2], P::LvAlto), (&[3], P::LvTenor), (&[4], P::LvSecond), (&[5, 6], P::LvTrombone)] {
            seats.iter().for_each(|s| faders[*s] = level(id));
        }
        Settings {
            rules: Rules { lineup: [Seats::Five, Seats::Three, Seats::Seven][i(P::Lineup).min(2)], voicing: [Voices::Smart, Voices::Open, Voices::Octaves, Voices::Played][i(P::Voicing).min(3)], phrasing },
            style: Style {
                // In steps of the score, a little over one either way of what the
                // recordings have at an ordinary velocity.
                blow: 2.6 * (v(P::Heat) - 0.5) - 0.55,
                attack: 0.3 + 0.7 * v(P::Tongue),
                slide: 0.3,
                scoop: 1.9 * v(P::Scoop),
                fall: v(P::Fall),
                vibrato: 45.0 * v(P::Vibrato),
                rate: 5.3,
                growl: 0.8 * v(P::Rasp),
                swell: if phrasing == Shape::Swell { 0.95 } else { 0.0 },
                loose: v(P::Loose),
                air: v(P::Air),
                edge: 1.0,
                pitch: 0.0,
            },
            level: faders,
            place: [Where::Studio, Where::Hall, Where::Yard][i(P::Place).min(2)],
            room: v(P::Room),
            age: v(P::Tape),
            width: v(P::Width),
            gain: level(P::Volume),
            // A leveller would take back what a swell is for.
            tone: Tone { squeeze: if phrasing == Shape::Swell { 0.35 } else { Tone::RECORD.squeeze }, ..Tone::RECORD },
            ..Settings::default()
        }
    }
}

impl SkankParams {
    pub fn values(&self) -> Values {
        Values([
            self.lineup.value().to_index() as f32,
            self.voicing.value().to_index() as f32,
            self.style.value().to_index() as f32,
            self.place.value().to_index() as f32,
            self.heat.value(),
            self.tongue.value(),
            self.scoop.value(),
            self.fall.value(),
            self.vibrato.value(),
            self.rasp.value(),
            self.air.value(),
            self.loose.value(),
            self.room.value(),
            self.tape.value(),
            self.width.value(),
            self.volume.value(),
            self.lv_trumpet.value(),
            self.lv_alto.value(),
            self.lv_tenor.value(),
            self.lv_second.value(),
            self.lv_trombone.value(),
        ])
    }
}

/// Editor ⇄ audio thread, lock-free.
#[derive(Default)]
pub struct UiShared {
    /// Loudest of each horn, Pa at a metre, and its key (0: silent).
    pub horns: [AtomicU32; SEATS],
    pub notes: [AtomicU32; SEATS],
    /// Loudest sample of each side since the picture looked.
    pub peaks: [AtomicU32; 2],
    /// Bumped by the editor when it loads a preset: everybody stops.
    pub preset_epoch: AtomicU32,
}

#[inline]
pub fn store_f32(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Ordering::Relaxed);
}

/// Leave the louder of the two; the picture takes it away.
#[inline]
pub fn raise_f32(a: &AtomicU32, v: f32) {
    if v > load_f32(a) {
        store_f32(a, v);
    }
}

#[inline]
pub fn take_f32(a: &AtomicU32) -> f32 {
    f32::from_bits(a.swap(0, Ordering::Relaxed))
}

#[inline]
pub fn load_f32(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}
