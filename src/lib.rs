mod acoustic;
pub mod arrange;
mod denormals;
pub mod dsp;
#[cfg(test)]
mod tests;
mod ui;
mod voice;

use dsp::{Controls, Engine};
use std::sync::{
    Arc,
    atomic::{AtomicU8, AtomicU32, Ordering},
};
use truce::prelude::*;
use truce_core::bus::{BusLayout, ChannelConfig};
use truce_egui::EguiEditor;

#[derive(ParamEnum)]
pub enum Voicing {
    Smart,
    Open,
    Octaves,
}
#[derive(ParamEnum)]
pub enum Style {
    Natural,
    Chop,
    Swell,
}
#[derive(ParamEnum)]
pub enum Paper {
    Paper,
    Lamp,
    Night,
}

#[derive(Default)]
pub struct DisplayState {
    notes: [AtomicU8; 4],
    cut: AtomicU32,
}

#[derive(Params)]
pub struct SectionParams {
    #[param(name = "Voicing", default = 0)]
    pub voicing: EnumParam<Voicing>,
    #[param(name = "Articulation", default = 0)]
    pub style: EnumParam<Style>,
    #[param(name = "Palette", default = 0)]
    pub palette: EnumParam<Paper>,
    #[param(name = "Heat", range = "linear(0,1)", default = 0.62, unit = "%")]
    pub heat: FloatParam,
    #[param(name = "Air", range = "linear(0,1)", default = 0.33, unit = "%")]
    pub air: FloatParam,
    #[param(name = "Scoop", range = "linear(0,1)", default = 0.36, unit = "%")]
    pub scoop: FloatParam,
    #[param(name = "Loose", range = "linear(0,1)", default = 0.42, unit = "%")]
    pub loose: FloatParam,
    #[param(name = "Fall", range = "linear(0,1)", default = 0.13, unit = "%")]
    pub fall: FloatParam,
    #[param(name = "Room", range = "linear(0,1)", default = 0.28, unit = "%")]
    pub room: FloatParam,
    #[param(name = "Width", range = "linear(0,1)", default = 0.65, unit = "%")]
    pub width: FloatParam,
    #[param(name = "Level", range = "linear(0,1)", default = 0.72, unit = "%")]
    pub volume: FloatParam,
    #[param(name = "Panic", default = 0)]
    pub panic: BoolParam,
    #[meter]
    pub meter_l: MeterSlot,
    #[meter]
    pub meter_r: MeterSlot,
    #[skip]
    pub display: DisplayState,
}
impl SectionParams {
    pub fn controls(&self) -> Controls {
        Controls::new(
            self.voicing.value().to_index(),
            self.style.value().to_index(),
            [
                self.heat.value(),
                self.air.value(),
                self.scoop.value(),
                self.loose.value(),
                self.fall.value(),
                self.room.value(),
                self.width.value(),
                self.volume.value(),
            ],
        )
    }
}

pub fn patches() -> [(&'static str, Controls); 6] {
    [
        (
            "Studio One Take",
            Controls::new(0, 0, [0.62, 0.33, 0.36, 0.42, 0.13, 0.28, 0.65, 0.72]),
        ),
        (
            "Offbeat Club",
            Controls::new(0, 1, [0.87, 0.21, 0.24, 0.25, 0., 0.15, 0.5, 0.67]),
        ),
        (
            "Kingston Dusk",
            Controls::new(1, 0, [0.4, 0.55, 0.58, 0.65, 0.32, 0.6, 0.82, 0.71]),
        ),
        (
            "Big Downbeat",
            Controls::new(2, 0, [0.82, 0.38, 0.76, 0.51, 0.78, 0.33, 0.45, 0.66]),
        ),
        (
            "Slow Tide",
            Controls::new(1, 2, [0.32, 0.45, 0.27, 0.7, 0.24, 0.84, 0.95, 0.75]),
        ),
        (
            "One Mic",
            Controls::new(0, 0, [0.71, 0.18, 0.23, 0.58, 0.08, 0.36, 0., 0.72]),
        ),
    ]
}

pub struct Skankbrass;
#[derive(Default)]
pub struct State {
    engine: Option<Engine>,
    cut: u32,
    panic: bool,
}

impl PluginLogic for Skankbrass {
    type Params = SectionParams;
    type DspState = State;
    fn bus_layouts() -> Vec<BusLayout> {
        vec![BusLayout::new().with_output("Main", ChannelConfig::Stereo)]
    }
    fn reset(s: &mut State, p: &SectionParams, cfg: &AudioConfig) {
        s.engine = Some(Engine::new(cfg.sample_rate as f32, p.controls()));
        s.cut = p.display.cut.load(Ordering::Relaxed);
    }
    fn latency(s: &State) -> u32 {
        s.engine.as_ref().map_or(0, |e| e.latency)
    }
    fn tail(s: &State) -> u32 {
        s.engine.as_ref().map_or(0, |e| (e.sr * 2.5) as u32)
    }
    fn process(
        s: &mut State,
        p: &SectionParams,
        b: &mut AudioBuffer,
        events: &EventList,
        ctx: &mut ProcessContext,
    ) -> ProcessStatus {
        let _guard = denormals::NoDenormals::new();
        let Some(engine) = &mut s.engine else {
            return ProcessStatus::Normal;
        };
        let cut = p.display.cut.load(Ordering::Relaxed);
        if s.cut != cut || (p.panic.value() && !s.panic) {
            engine.silence();
        }
        s.panic = p.panic.value();
        s.cut = cut;
        let c = p.controls();
        let mut ev = 0;
        let channels = b.num_output_channels();
        let mut peaks = [0.0f32; 2];
        for sample in 0..b.num_samples() {
            while let Some(event) = events.get(ev) {
                if event.sample_offset as usize > sample {
                    break;
                }
                engine.event(&event.body);
                ev += 1;
            }
            let [l, r] = engine.tick(&c);
            peaks[0] = peaks[0].max(l.abs());
            peaks[1] = peaks[1].max(r.abs());
            if channels >= 2 {
                b.output(0)[sample] = l;
                b.output(1)[sample] = r;
            } else if channels == 1 {
                b.output(0)[sample] = (l + r) * 0.5;
            }
        }
        for (note, pitch) in p.display.notes.iter().zip(engine.pitches()) {
            note.store(pitch, Ordering::Relaxed);
        }
        ctx.set_meter(SectionParamsParamId::MeterL, peaks[0]);
        ctx.set_meter(SectionParamsParamId::MeterR, peaks[1]);
        ProcessStatus::Normal
    }
    fn editor(p: Arc<SectionParams>) -> Box<dyn Editor> {
        EguiEditor::new(p, (1000, 650), ui::panel)
            .with_font(include_bytes!("../assets/ArchivoBlack-Regular.ttf"))
            .resizable(true)
            .min_size((360, 360))
            .max_size((2400, 2400))
            .into_editor()
    }
}

truce::plugin! {logic:Skankbrass,params:SectionParams,}
truce::enable_rt_paranoid!();
