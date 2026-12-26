//! Skankbrass: a Jamaican horn section, modelled from the lips and reeds
//! out. The sound lives in [`dsp`], one file per physical stage; this file
//! maps parameters and MIDI.

pub mod denormals;
pub mod dsp;
pub mod params;
pub mod presets;
pub mod ui;

use dsp::engine::Engine;
pub use params::{SkankParams, SkankParamsParamId};
use params::{UiShared, raise_f32, store_f32};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use truce::prelude::*;
use truce_core::bus::{BusLayout, ChannelConfig};
use truce_egui::EguiEditor;

const MAX_CHUNK: usize = 512;

pub struct SkankState {
    engine: Option<Engine>,
    left: Vec<f32>,
    right: Vec<f32>,
    last_epoch: u32,
    panic: bool,
    /// Some hosts open with every controller at zero: a breath controller or
    /// pedal that has never said anything else is one nobody has touched.
    breath: bool,
}

impl Default for SkankState {
    fn default() -> Self {
        Self { engine: None, left: vec![0.0; MAX_CHUNK], right: vec![0.0; MAX_CHUNK], last_epoch: 0, panic: false, breath: false }
    }
}

pub struct Skankbrass;

fn unit32(v: u32) -> f32 {
    (f64::from(v) / f64::from(u32::MAX)) as f32
}

/// Semitones either way of the pitch wheel.
const BEND: f32 = 2.0;

impl Skankbrass {
    fn event(state: &mut SkankState, body: &EventBody) {
        let Some(e) = state.engine.as_mut() else { return };
        match *body {
            EventBody::NoteOn { note, velocity, .. } => e.note_on(note, velocity),
            EventBody::NoteOn2 { note, velocity, .. } => e.note_on(note, (velocity >> 9).max(1) as u8),
            EventBody::NoteOff { note, .. } | EventBody::NoteOff2 { note, .. } => e.note_off(note),
            EventBody::PitchBend { value, .. } => e.live.bend = BEND * (f32::from(value) - 8192.0) / 8192.0,
            EventBody::PitchBend2 { value, .. } => e.live.bend = BEND * (2.0 * unit32(value) - 1.0),
            EventBody::ChannelPressure { pressure, .. } => e.live.press = f32::from(pressure) / 127.0,
            EventBody::ChannelPressure2 { pressure, .. } => e.live.press = unit32(pressure),
            EventBody::ControlChange { cc, value, .. } => Self::controller(state, cc, f32::from(value) / 127.0),
            EventBody::ControlChange2 { cc, value, .. } => Self::controller(state, cc, unit32(value)),
            _ => {}
        }
    }

    fn controller(state: &mut SkankState, cc: u8, v: f32) {
        match cc {
            2 | 11 if v == 0.0 && !state.breath => return,
            2 | 11 => state.breath = true,
            121 => state.breath = false,
            _ => {}
        }
        if let Some(e) = state.engine.as_mut() {
            e.control(cc, v);
        }
    }

    fn publish(engine: &Engine, ui: &UiShared) {
        for (a, v) in ui.horns.iter().zip(engine.shown.horns) {
            raise_f32(a, v);
        }
        for (a, v) in ui.notes.iter().zip(engine.shown.notes) {
            store_f32(a, v);
        }
    }
}

impl PluginLogic for Skankbrass {
    type Params = SkankParams;
    type DspState = SkankState;

    fn bus_layouts() -> Vec<BusLayout> {
        vec![BusLayout::new().with_output("Main", ChannelConfig::Stereo)]
    }

    fn reset(state: &mut SkankState, params: &SkankParams, config: &AudioConfig) {
        let rebuild = state.engine.as_ref().is_none_or(|e| (e.host_rate() - config.sample_rate).abs() > 0.5);
        if rebuild {
            state.engine = Some(Engine::new(config.sample_rate));
        } else if let Some(e) = state.engine.as_mut() {
            e.panic();
        }
        state.breath = false;
        state.last_epoch = params.ui.preset_epoch.load(Ordering::Relaxed);
    }

    fn latency(state: &SkankState) -> u32 {
        state.engine.as_ref().map_or(0, Engine::latency)
    }

    fn tail(state: &SkankState) -> u32 {
        state.engine.as_ref().map_or(0, Engine::tail)
    }

    fn process(state: &mut SkankState, params: &SkankParams, buffer: &mut AudioBuffer, events: &EventList, _: &mut ProcessContext) -> ProcessStatus {
        let _ftz = denormals::NoDenormals::new();
        let n = buffer.num_samples();
        let Some(engine) = state.engine.as_mut() else { return ProcessStatus::Normal };
        if n == 0 {
            return ProcessStatus::Normal;
        }
        // Another preset is another band: the last one stops at once.
        let epoch = params.ui.preset_epoch.load(Ordering::Relaxed);
        let panic = params.panic.value();
        if epoch != state.last_epoch || (panic && !state.panic) {
            engine.panic();
        }
        (state.last_epoch, state.panic) = (epoch, panic);
        engine.set(&params.values().settings());
        let channels = buffer.num_output_channels();
        let (mut next, mut done) = (0, 0);
        let mut peaks = [0.0f32; 2];
        while done < n {
            while let Some(e) = events.get(next).filter(|e| e.sample_offset as usize <= done) {
                Self::event(state, &e.body);
                next += 1;
            }
            let until = events.get(next).map_or(n, |e| (e.sample_offset as usize).min(n));
            let end = until.max(done + 1).min(done + MAX_CHUNK).min(n);
            let len = end - done;
            let Some(engine) = state.engine.as_mut() else { break };
            let (l, r) = (&mut state.left[..len], &mut state.right[..len]);
            engine.process(l, r);
            for (p, x) in peaks.iter_mut().zip([&*l, &*r]) {
                *p = x.iter().fold(*p, |m, x| m.max(x.abs()));
            }
            if channels >= 2 {
                buffer.output(0)[done..end].copy_from_slice(l);
                buffer.output(1)[done..end].copy_from_slice(r);
            } else if channels == 1 {
                for (o, (l, r)) in buffer.output(0)[done..end].iter_mut().zip(l.iter().zip(&*r)) {
                    *o = 0.5 * (l + r);
                }
            }
            done = end;
        }
        for (a, p) in params.ui.peaks.iter().zip(peaks) {
            raise_f32(a, p);
        }
        if let Some(engine) = state.engine.as_ref() {
            Self::publish(engine, &params.ui);
        }
        ProcessStatus::Normal
    }

    fn editor(params: Arc<SkankParams>) -> Box<dyn Editor> {
        EguiEditor::with_ui(params.clone(), (ui::WINDOW_W, ui::WINDOW_H), ui::Window::new(params)).with_visuals(ui::visuals()).resizable(true).min_size((ui::MIN_W, ui::MIN_H)).max_size((ui::MAX_W, ui::MAX_H)).into_editor()
    }
}

truce::plugin! {
    logic: Skankbrass,
    params: SkankParams,
}

// Makes the allocation gate real under `--features rt-paranoid`; expands to
// nothing in shipped builds.
truce::enable_rt_paranoid!();

#[cfg(test)]
mod tests;
