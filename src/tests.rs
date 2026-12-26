//! The plug-in as a host meets it.

use crate::dsp::arrange::{Lineup, SEATS, TROMBONE, TRUMPET, Voicing};
use crate::dsp::band::Phrasing;
use crate::dsp::brass::tests::Treble;
use crate::dsp::engine::{Engine, Settings};
use crate::dsp::studio::Place;
use crate::params::{SkankParams, SkankParamsParamId as P, Values, store_f32};
use crate::presets::PRESETS;
use crate::{Skankbrass, ui};
use std::sync::Arc;
use std::time::Duration;
use truce::prelude::*;
use truce_test::{InputSource, assert_no_audio_alloc, assertions, driver};

type Plugin = crate::Plugin;

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0f32, |m, v| m.max(v.abs()))
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// People without moods, in a room without walls, on a machine without a
/// past.
fn plain() -> Settings {
    let mut s = SkankParams::new().values().settings();
    (s.style.loose, s.style.scoop, s.style.vibrato, s.style.air, s.style.fall) = (0.0, 0.0, 0.0, 0.0, 0.0);
    (s.room, s.age, s.width) = (0.0, 0.0, 0.0);
    s
}

/// Nobody but one seat.
fn alone(seat: usize) -> Settings {
    let mut s = plain();
    s.rules.lineup = Lineup::Seven;
    s.level = std::array::from_fn(|i| f32::from(i == seat));
    s
}

fn engine(fs: f64, s: &Settings) -> Engine {
    let mut e = Engine::new(fs);
    e.set(s);
    e
}

fn render(e: &mut Engine, seconds: f64) -> Vec<f32> {
    let n = (e.host_rate() * seconds) as usize;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    e.process(&mut l, &mut r);
    l
}

/// Pitch near `guess`, Hz, from how the sound repeats itself.
fn pitch(x: &[f32], fs: f64, guess: f64) -> f64 {
    let p = fs / guess;
    let n = (x.len() / 2).min((60.0 * p) as usize);
    // Over many periods, so that a sample is a fraction of a cent.
    let many = ((x.len() - n) as f64 / p).floor().clamp(1.0, 40.0);
    let like = |lag: usize| x[..n].iter().zip(&x[lag..lag + n]).map(|(a, b)| f64::from(a * b)).sum::<f64>();
    let mut best = p;
    let mut k = 1.0;
    loop {
        let (lo, hi) = ((best * k * (1.0 - 0.03 / k)) as usize, ((best * k * (1.0 + 0.03 / k)) as usize + 2).min(x.len() - n - 2));
        let j = (lo.max(1)..hi).max_by(|a, b| like(*a).total_cmp(&like(*b))).expect("a lag");
        let (a, b, c) = (like(j - 1), like(j), like(j + 1));
        best = (j as f64 + 0.5 * (a - c) / (a - 2.0 * b + c)) / k;
        if k >= many {
            return fs / best;
        }
        k = (k * 2.0).min(many);
    }
}

fn hz(key: f64) -> f64 {
    440.0 * 2f64.powf((key - 69.0) / 12.0)
}

fn cents(f: f64, key: f64) -> f64 {
    1200.0 * (f / hz(key)).log2()
}

/// How much of the note `key` there is, dB against everything.
fn share(x: &[f32], fs: f64, key: f64) -> f32 {
    let all = x.iter().map(|v| f64::from(v * v)).sum::<f64>().max(1e-12);
    let mut got = 0.0;
    for h in 1..=4 {
        // A bin as wide as a third of a semitone, one either side as well.
        for off in [-0.25, 0.0, 0.25] {
            let w = std::f64::consts::TAU * hz(key + off) * f64::from(h) / fs;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, v) in x.iter().enumerate() {
                let win = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / x.len() as f64).cos();
                let (s, c) = (w * i as f64).sin_cos();
                re += win * f64::from(*v) * c;
                im += win * f64::from(*v) * s;
            }
            got += (re * re + im * im) / (0.75 * x.len() as f64);
        }
    }
    (10.0 * (got / all).log10()) as f32
}

const RATES: [f64; 4] = [44_100.0, 48_000.0, 88_200.0, 96_000.0];

// ---------------------------------------------------------------------------
// The plug-in
// ---------------------------------------------------------------------------

#[test]
fn info_and_buses_are_valid() {
    truce_test::assert_valid_info::<Plugin>();
    truce_test::assert_bus_config_instrument::<Plugin>();
    truce_test::assert_no_duplicate_param_ids::<Plugin>();
    truce_test::assert_param_defaults_match::<Plugin>();
    truce_test::assert_param_normalized_clamped::<Plugin>();
    truce_test::assert_param_normalized_roundtrip::<Plugin>();
    truce_test::assert_au_type_codes_ascii::<Plugin>();
    truce_test::assert_fourcc_roundtrip::<Plugin>();
}

#[test]
fn state_round_trips_and_survives_garbage() {
    truce_test::assert_state_round_trip::<Plugin>();
    truce_test::assert_corrupt_state_no_crash::<Plugin>();
    truce_test::assert_empty_state_no_crash::<Plugin>();
}

/// A plug-in just loaded is its first preset.
#[test]
fn a_fresh_instance_is_the_first_preset() {
    let (have, first) = (SkankParams::new().values(), PRESETS[0].values());
    for id in crate::params::SOUND {
        assert!((have.normal(id) - first.normal(id)).abs() < 1e-6, "{id:?}");
    }
}

#[test]
fn untouched_it_is_silent() {
    let r = driver!(Plugin).sample_rate(48_000.0).channels(2).block_size(256).duration(Duration::from_millis(500)).input(InputSource::Silence).run();
    assertions::assert_no_nans(&r);
    assert_eq!(peak(&r.output[0]), 0.0);
}

#[test]
fn a_chord_sounds_and_stops() {
    let r = driver!(Plugin)
        .sample_rate(44_100.0)
        .channels(2)
        .block_size(128)
        .duration(Duration::from_millis(5000))
        .script(|s| {
            s.wait_ms(100);
            for k in [57, 60, 64, 67] {
                s.note_on(k, 0.8);
            }
            s.wait_ms(1000);
            for k in [57, 60, 64, 67] {
                s.note_off(k);
            }
        })
        .run();
    assertions::assert_no_nans(&r);
    let sr = 44_100;
    let on = db(rms(&r.output[0][sr / 4..sr]));
    let late = db(rms(&r.output[0][sr * 9 / 2..]));
    assert!((-26.0..-8.0).contains(&on), "a chord at {on:.1} dBFS");
    assert!(late < on - 60.0, "does not stop: {on:.1} -> {late:.1}");
}

// ---------------------------------------------------------------------------
// In tune, on time, everybody there
// ---------------------------------------------------------------------------

/// Held notes of every seat, at every rate: the ear finds the middle.
#[test]
fn everybody_is_in_tune() {
    for fs in RATES {
        for (seat, keys) in [(0, &[56u8, 62, 68, 74, 80][..]), (2, &[54, 60, 66, 72, 77]), (3, &[48, 54, 59, 63, 68, 73]), (4, &[47, 52, 58, 62, 66]), (5, &[43, 49, 55, 60, 66])] {
            for &key in keys {
                let mut s = alone(seat);
                s.rules.voicing = Voicing::Played;
                let mut e = engine(fs, &s);
                e.note_on(key, 90);
                let x = render(&mut e, 1.7);
                let off = cents(pitch(&x[(fs * 0.8) as usize..], fs, hz(f64::from(key))), f64::from(key));
                assert!(off.abs() < 10.0, "seat {seat} key {key} at {fs}: {off:+.1} cents");
            }
        }
    }
}

/// With loose people nobody is exactly in tune, no two notes are the same,
/// and nobody is out of the room.
#[test]
fn loose_people_are_human() {
    let fs = 48_000.0;
    let mut s = alone(TRUMPET);
    s.style.loose = 0.6;
    let mut e = engine(fs, &s);
    let mut off = vec![];
    for _ in 0..10 {
        e.note_on(67, 90);
        let x = render(&mut e, 0.7);
        e.note_off(67);
        render(&mut e, 0.35);
        off.push(cents(pitch(&x[14_000..], fs, hz(67.0)), 67.0));
    }
    let mean = off.iter().sum::<f64>() / off.len() as f64;
    let sd = (off.iter().map(|o| (o - mean).powi(2)).sum::<f64>() / off.len() as f64).sqrt();
    assert!((2.0..30.0).contains(&sd), "{sd:.1} cents apart: {off:.1?}");
    assert!(off.iter().all(|o| o.abs() < 60.0), "{off:.1?}");
}

/// A tongued note is there in the time a player takes, whatever the horn:
/// five people who are not make a mess of a stab.
#[test]
fn a_section_speaks_together() {
    let fs = 48_000.0;
    let mut when = vec![];
    for (seat, keys) in [(0, [60u8, 67, 74]), (2, [56, 63, 70]), (3, [50, 57, 64]), (4, [50, 57, 64]), (5, [46, 53, 58])] {
        for key in keys {
            let mut s = alone(seat);
            s.rules.voicing = Voicing::Played;
            let mut e = engine(fs, &s);
            e.note_on(key, 105);
            let x = render(&mut e, 0.9);
            let w = (2.0 * fs / hz(f64::from(key))) as usize;
            let full = rms(&x[24_000..40_000]);
            let there = x.windows(w).step_by(48).position(|w| rms(w) > 0.5 * full).expect("a note") as f64 / 1000.0 + 0.5 * w as f64 / fs - f64::from(e.latency()) / fs;
            assert!(there < 0.062, "seat {seat} key {key}: {:.0} ms", 1e3 * there);
            when.push(there);
        }
    }
    let (a, b) = when.iter().fold((f64::MAX, 0.0f64), |(a, b), t| (a.min(*t), b.max(*t)));
    assert!(b - a < 0.040, "from {:.0} to {:.0} ms", 1e3 * a, 1e3 * b);
}

/// A chord on the keys is a chord in the room, and one key is everybody.
#[test]
fn chords_and_lines_are_heard() {
    let fs = 48_000.0;
    let mut e = engine(fs, &plain());
    for k in [57u8, 60, 64, 67] {
        e.note_on(k, 90);
    }
    let x = render(&mut e, 1.2);
    let x = &x[24_000..48_000];
    for pc in [57.0, 60.0, 64.0, 67.0] {
        let got = [-12.0, 0.0, 12.0].map(|o| share(x, fs, pc + o)).into_iter().fold(f32::MIN, f32::max);
        assert!(got > -21.0, "{pc}: {got:.0} dB of it");
    }
    for wrong in [58.0, 61.0, 63.0, 66.0] {
        assert!(share(x, fs, wrong) < -27.0, "{wrong} is not in the chord: {:.0} dB", share(x, fs, wrong));
    }
    // One key: nothing but this note and its octave.
    let mut e = engine(fs, &plain());
    e.note_on(70, 90);
    let x = render(&mut e, 1.2);
    let off = cents(pitch(&x[24_000..], fs, hz(58.0)), 58.0);
    assert!(off.abs() < 15.0, "a line is {off:.0} cents off");
}

/// The fingers of a chord never come down together; the section does.
#[test]
fn a_rolled_chord_is_one_stab() {
    let fs = 48_000.0;
    let run = |spread: f64| {
        let mut e = engine(fs, &plain());
        let mut x = vec![];
        for (i, k) in [57u8, 60, 64, 67].into_iter().enumerate() {
            if i > 0 && spread > 0.0 {
                x.extend(render(&mut e, spread));
            }
            e.note_on(k, 90);
        }
        x.extend(render(&mut e, 0.8));
        x
    };
    // Two milliseconds between fingers: a hand on a keyboard.
    let (a, b) = (run(0.0), run(0.002));
    let shape = |x: &[f32]| x[..9_600].chunks(960).map(|c| db(rms(c)).max(-60.0)).collect::<Vec<_>>();
    for (i, (p, q)) in shape(&a).into_iter().zip(shape(&b)).enumerate() {
        assert!(i < 2 || (p - q).abs() < 4.0, "after {} ms: {p:.0} and {q:.0} dB", 20 * i);
    }
}

/// An overlapping key goes on in one breath and gets there.
#[test]
fn an_overlapping_key_is_a_slur() {
    let fs = 48_000.0;
    for (seat, from, to) in [(0, 65u8, 70u8), (5, 53, 58), (5, 58, 57), (3, 57, 62), (3, 62, 55), (2, 60, 67)] {
        let mut e = engine(fs, &alone(seat));
        e.note_on(from, 74);
        let a = render(&mut e, 0.8);
        e.note_on(to, 74);
        render(&mut e, 0.03);
        e.note_off(from);
        let way = render(&mut e, 0.5);
        let b = render(&mut e, 0.9);
        let sounds = f64::from(to) - 12.0 * ((f64::from(to) - pitch_key(&b, fs)) / 12.0).round();
        let off = cents(pitch(&b, fs, hz(sounds)), sounds);
        assert!(off.abs() < 14.0, "seat {seat} {from} -> {to}: {off:+.1} cents");
        // Nobody stops blowing on the way.
        let floor = way.chunks(2400).map(rms).fold(f32::MAX, f32::min);
        assert!(floor > 0.10 * rms(&a[24_000..]), "seat {seat} {from} -> {to}: a hole in the slur");
    }
}

/// The key a sound is nearest to, by its lowest strong repetition.
fn pitch_key(x: &[f32], fs: f64) -> f64 {
    let n = 6_000.min(x.len() / 2);
    let like = |lag: usize| x[..n].iter().zip(&x[lag..lag + n]).map(|(a, b)| f64::from(a * b)).sum::<f64>();
    let top = (40..1_200).map(like).fold(0.0, f64::max);
    let lag = (40..1_200).find(|l| like(*l) > 0.93 * top && like(*l) >= like(l - 1) && like(*l) >= like(l + 1)).unwrap_or(400);
    (69.0 + 12.0 * (fs / lag as f64 / 440.0).log2()).round()
}

#[test]
fn harder_is_louder_and_brighter() {
    let fs = 48_000.0;
    for seat in [0, 2, 3, 5] {
        let run = |v: u8| {
            let mut e = engine(fs, &alone(seat));
            e.note_on(62, v);
            let x = render(&mut e, 1.2);
            let x = &x[30_000..];
            let d: Vec<f32> = x.windows(2).map(|w| w[1] - w[0]).collect();
            (db(rms(x)), db(rms(&d)) - db(rms(x)))
        };
        let (soft, hard) = (run(35), run(127));
        assert!(hard.0 > soft.0 + 5.0, "seat {seat}: {:.1} -> {:.1} dB", soft.0, hard.0);
        assert!(hard.1 > soft.1 + 1.0, "seat {seat}: brightness {:.1} -> {:.1} dB", soft.1, hard.1);
    }
}

#[test]
fn bend_pedal_and_controllers_do_their_jobs() {
    let fs = 48_000.0;
    let s = alone(TROMBONE);
    let mut e = engine(fs, &s);
    e.note_on(58, 90);
    render(&mut e, 0.4);
    e.live.bend = 2.0;
    let x = render(&mut e, 1.4);
    let off = cents(pitch(&x[30_000..], fs, hz(60.0)), 60.0);
    assert!(off.abs() < 14.0, "bent {off:+.1} cents off");
    // The pedal keeps a chord; letting go stops it.
    let mut e = engine(fs, &plain());
    e.control(64, 1.0);
    for k in [57, 60, 64] {
        e.note_on(k, 90);
    }
    render(&mut e, 0.3);
    for k in [57, 60, 64] {
        e.note_off(k);
    }
    let held = rms(&render(&mut e, 0.4));
    e.control(64, 0.0);
    render(&mut e, 0.6);
    let gone = rms(&render(&mut e, 0.1));
    assert!(gone < 0.02 * held, "{held} -> {gone}");
    // Expression is breath: softer, and with none of it nothing.
    let breath = |v: f32| {
        let mut e = engine(fs, &plain());
        e.control(11, v);
        e.note_on(62, 90);
        db(rms(&render(&mut e, 0.8)[10_000..]))
    };
    let [full, half, none] = [1.0, 0.4, 0.0].map(breath);
    assert!(half < full - 3.0 && none < full - 40.0, "{full:.0} {half:.0} {none:.0} dB");
}

/// A stab is as short as a stab, however long the finger stays.
#[test]
fn chop_is_short_and_swell_grows() {
    let fs = 48_000.0;
    let run = |style: Phrasing| {
        let mut s = plain();
        s.rules.phrasing = style;
        if style == Phrasing::Swell {
            (s.style.swell, s.tone.squeeze) = (0.95, 0.35);
        }
        let mut e = engine(fs, &s);
        for k in [57, 60, 64, 67] {
            e.note_on(k, 100);
        }
        render(&mut e, 1.7).chunks(4_800).map(|c| db(rms(c))).collect::<Vec<_>>()
    };
    let (chop, long, swell) = (run(Phrasing::Chop), run(Phrasing::Natural), run(Phrasing::Swell));
    assert!(chop[4] < long[4] - 25.0, "a stab is still there: {chop:.0?}");
    assert!((chop[0] - long[0]).abs() < 2.0 && chop[1] > long[1] - 8.0, "a stab is weaker: {chop:.0?} {long:.0?}");
    assert!(swell[3] < swell[0] - 4.0 && swell[14] > swell[3] + 4.0, "{swell:.0?}");
}

// ---------------------------------------------------------------------------
// Nothing breaks it
// ---------------------------------------------------------------------------

#[test]
fn panic_silences_everything_at_once() {
    let r = driver!(Plugin)
        .sample_rate(48_000.0)
        .channels(2)
        .block_size(64)
        .duration(Duration::from_millis(1600))
        .script(|s| {
            s.set_param(P::Room, 1.0);
            s.set_param(P::Place, 1.0);
            s.cc(64, 1.0);
            for n in [48, 55, 60, 64, 70] {
                s.note_on(n, 1.0);
            }
            s.wait_ms(1000);
            s.cc(120, 0.0);
            s.wait_ms(580);
        })
        .run();
    assertions::assert_no_nans(&r);
    let sr = 48_000;
    let before = rms(&r.output[0][sr * 8 / 10..sr]);
    let after = peak(&r.output[0][sr + sr / 50..sr + sr / 4]);
    assert!(before > 0.01, "nothing sounding before the panic");
    assert!(after < 1e-4, "still sounding after it: {after}");
}

#[test]
fn process_is_allocation_free() {
    assert!(truce_core::rt::is_active(), "run with --features rt-paranoid");
    truce_core::rt::set_check_dealloc(true);
    assert_no_audio_alloc(|| {
        driver!(Plugin)
            .duration(Duration::from_millis(500))
            .script(|s| {
                s.cc(64, 1.0);
                for n in [48, 55, 60, 64, 70] {
                    s.note_on(n, 0.9);
                }
                s.set_param(P::Scoop, 1.0);
                s.set_param(P::Rasp, 0.7);
                s.wait_ms(60);
                for n in [53, 60, 65, 69] {
                    s.note_on(n, 0.7);
                }
                s.cc(1, 1.0);
                s.pitch_bend(0.7);
                s.set_param(P::Place, 2.0);
                s.set_param(P::Lineup, 2.0);
                s.set_param(P::Tape, 1.0);
                s.wait_ms(60);
                s.cc(64, 0.0);
                s.set_param(P::Voicing, 1.0);
                s.note_on(70, 1.0);
                s.set_param(P::LvTenor, 0.0);
                s.set_param(P::Style, 1.0);
                s.note_on(72, 0.8);
                s.wait_ms(60);
                for n in 40..90 {
                    s.note_on(n, 0.5);
                }
                s.set_param(P::Voicing, 3.0);
                for n in 35..60 {
                    s.note_on(n, 0.9);
                }
                s.wait_ms(40);
                s.cc(120, 0.0);
                s.wait_ms(40);
            })
            .run()
    });
    truce_core::rt::set_check_dealloc(false);
}

/// The gate above is only worth something if it can fail.
#[test]
fn the_rt_checker_catches_an_allocation() {
    assert!(truce_core::rt::is_active(), "run with --features rt-paranoid");
    truce_test::assert_audio_alloc(|| {
        let _rt = truce_core::rt::RtSection::enter();
        std::hint::black_box(vec![0u8; 64]);
    });
}

#[test]
fn extreme_settings_stay_finite_and_bounded() {
    let choices = [P::Lineup, P::Voicing, P::Style, P::Place, P::Panic, P::Palette];
    for (hi, lineup, voicing, style, place) in [(true, 0.0, 0.0, 0.0, 0.0), (true, 1.0, 1.0, 1.0, 1.0), (true, 2.0, 2.0, 2.0, 2.0), (true, 2.0, 3.0, 0.0, 1.0), (false, 2.0, 0.0, 0.0, 1.0), (false, 0.0, 1.0, 2.0, 0.0)] {
        let r = driver!(Plugin)
            .sample_rate(48_000.0)
            .channels(2)
            .duration(Duration::from_millis(2500))
            .script(move |s| {
                for i in &SkankParams::new().param_infos() {
                    if choices.iter().all(|q| u32::from(*q) != i.id) {
                        s.set_param(i.id, i.range.denormalize(if hi { 1.0 } else { 0.0 }));
                    }
                }
                if !hi {
                    // Somebody has to play.
                    for p in [P::LvTrumpet, P::LvAlto, P::LvTenor, P::LvSecond, P::LvTrombone, P::Volume] {
                        s.set_param(p, 1.0);
                    }
                }
                s.set_param(P::Lineup, lineup);
                s.set_param(P::Voicing, voicing);
                s.set_param(P::Style, style);
                s.set_param(P::Place, place);
                s.cc(64, 1.0);
                s.cc(1, 1.0);
                for n in (0..128u8).step_by(3) {
                    s.note_on(n, 1.0);
                    s.wait_ms(8);
                }
                s.pitch_bend(1.0);
                for n in (1..128u8).step_by(3) {
                    s.note_on(n, 1.0);
                }
                s.wait_ms(900);
            })
            .run();
        assertions::assert_no_nans(&r);
        assertions::assert_peak_below(&r, 1.0);
        assert!(peak(&r.output[0]) > 1e-3, "nobody plays");
    }
}

/// Numbers that are not numbers go in where controllers do; nothing but
/// sound comes out, and the next note is as good as new.
#[test]
fn nonsense_from_a_controller_does_not_stay() {
    let fs = 48_000.0;
    let mut e = engine(fs, &SkankParams::new().values().settings());
    e.note_on(60, 100);
    render(&mut e, 0.2);
    e.live.bend = f32::NAN;
    e.live.press = f32::NAN;
    e.control(1, f32::NAN);
    e.control(2, f32::INFINITY);
    e.control(7, f32::NAN);
    e.note_on(200, 90);
    e.note_off(255);
    e.note_on(64, 127);
    let x = render(&mut e, 0.3);
    assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
    e.control(121, 0.0);
    e.panic();
    e.note_on(60, 100);
    let x = render(&mut e, 0.5);
    assert!(x.iter().all(|v| v.is_finite()) && peak(&x) > 0.01, "the band does not recover");
}

/// `cargo test --release --lib every_preset -- --nocapture` for the levels.
#[test]
fn every_preset_sounds_and_stays_bounded() {
    let mut loud = vec![];
    for p in PRESETS {
        let mut e = engine(48_000.0, &p.values().settings());
        let (mut l, mut r) = (vec![0.0f32; 512], vec![0.0f32; 512]);
        let (mut top, mut sum) = (0.0f32, 0.0f32);
        for k in 0..220 {
            if k % 40 == 0 {
                for n in [57u8, 60, 64, 67] {
                    e.note_on(n + (k / 40) as u8 % 3, 100);
                }
            }
            if k % 40 == 24 {
                for n in 50..80 {
                    e.note_off(n);
                }
            }
            e.process(&mut l, &mut r);
            for s in l.iter().chain(&r) {
                assert!(s.is_finite() && s.abs() < 1.0, "{}", p.name);
                top = top.max(s.abs());
                sum += s * s;
            }
        }
        let level = db((sum / (220.0 * 1024.0)).sqrt());
        println!("{:24} peak {:5.1} rms {level:5.1} dBFS", p.name, db(top));
        assert!(top > 0.05, "{} is silent ({top})", p.name);
        loud.push(level);
    }
    let (lo, hi) = loud.iter().fold((0.0f32, -99.0f32), |(a, b), v| (a.min(*v), b.max(*v)));
    assert!(hi - lo < 12.0, "one preset is {:.0} dB louder than another", hi - lo);
}

/// The output does not depend on how the host slices time.
#[test]
fn block_size_does_not_matter() {
    for fs in [48_000.0, 96_000.0] {
        let run = |sizes: &[usize]| {
            let mut e = engine(fs, &SkankParams::new().values().settings());
            for k in [53, 57, 60, 65] {
                e.note_on(k, 100);
            }
            let mut out = Vec::new();
            let mut k = 0;
            while out.len() < 48_000 {
                let n = sizes[k % sizes.len()].min(48_000 - out.len());
                let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
                e.process(&mut l, &mut r);
                out.extend_from_slice(&l);
                k += 1;
            }
            out
        };
        let a = run(&[512]);
        for sizes in [&[32usize][..], &[2048], &[1, 7, 64, 333, 1024, 3]] {
            assert!(a == run(sizes), "blocks of {sizes:?} differ at {fs}");
        }
    }
}

/// With nobody playing, the engine stops and gives exact zeros; a key wakes
/// it at once.
#[test]
fn a_silent_section_sleeps_and_wakes_on_a_key() {
    let mut s = SkankParams::new().values().settings();
    (s.place, s.room) = (Place::Hall, 1.0);
    let mut e = engine(48_000.0, &s);
    for k in [57, 60, 64] {
        e.note_on(k, 100);
    }
    render(&mut e, 0.5);
    assert!(!e.is_asleep(), "asleep under a held key");
    for k in [57, 60, 64] {
        e.note_off(k);
    }
    render(&mut e, 12.0);
    assert!(e.is_asleep(), "still at it twelve seconds after the last note");
    assert!(render(&mut e, 0.01).iter().all(|v| *v == 0.0));
    e.note_on(65, 90);
    let top = peak(&render(&mut e, 0.2));
    assert!(top > 0.01, "no sound after waking: {top}");
}

/// Too much level is turned down, not squared off.
#[test]
fn the_ceiling_is_never_reached() {
    let mut s = SkankParams::new().values().settings();
    s.gain = 12.0;
    let mut e = engine(48_000.0, &s);
    for k in [53, 58, 62, 65, 70] {
        e.note_on(k, 127);
    }
    let x = render(&mut e, 1.0);
    assert!((0.7..1.0).contains(&peak(&x)), "{}", peak(&x));
}

/// Silence for one of them does not touch the others.
#[test]
fn faders_move_their_own_musician() {
    let fs = 48_000.0;
    for seat in [0usize, 2, 3, 4, 5] {
        let run = |own: f32, rest: f32| {
            let mut s = plain();
            s.level = std::array::from_fn(|i| if i == seat { own } else { rest });
            let mut e = engine(fs, &s);
            e.note_on(62, 90);
            rms(&render(&mut e, 0.8)[12_000..])
        };
        let (only, nobody, all) = (run(1.0, 0.0), run(0.0, 0.0), run(1.0, 1.0));
        assert!(only > 1e-3 && nobody < 1e-5 && all > only, "seat {seat}: {only} {nobody} {all}");
    }
}

/// At no width at all there is one microphone, whatever else is turned up.
#[test]
fn no_width_is_mono() {
    let mut s = SkankParams::new().values().settings();
    (s.width, s.room, s.age, s.place) = (0.0, 1.0, 1.0, Place::Yard);
    let mut e = engine(48_000.0, &s);
    for k in [57, 60, 64, 67] {
        e.note_on(k, 100);
    }
    let (mut l, mut r) = (vec![0.0f32; 40_000], vec![0.0f32; 40_000]);
    e.process(&mut l, &mut r);
    let d: Vec<f32> = l.iter().zip(&r).map(|(a, b)| a - b).collect();
    assert!(peak(&d) < 1e-4 * peak(&l), "{} of {}", peak(&d), peak(&l));
}

/// A knob, a wheel, a pedal or another place, all the way at once in the
/// middle of a chord. Above five kilohertz that is hardly more than there
/// would have been without it.
#[test]
fn nothing_one_can_turn_ticks() {
    type Turn = fn(&mut Engine, &mut Settings, bool);
    const CHORD: [u8; 4] = [57, 62, 65, 70];
    let turns: [(&str, Turn); 24] = [
        ("heat", |_, s, up| s.style.blow = if up { 1.2 } else { -1.2 }),
        ("tongue", |_, s, up| s.style.attack = f32::from(up)),
        ("scoop", |_, s, up| s.style.scoop = f32::from(up)),
        ("fall", |_, s, up| s.style.fall = f32::from(up)),
        ("vibrato", |_, s, up| s.style.vibrato = 45.0 * f32::from(up)),
        ("rasp", |_, s, up| s.style.growl = 0.8 * f32::from(up)),
        ("loose", |_, s, up| s.style.loose = f32::from(up)),
        ("air", |_, s, up| s.style.air = f32::from(up)),
        ("bend", |e, _, up| e.live.bend = 2.0 * f32::from(up)),
        ("bend down", |e, _, up| e.live.bend = -2.0 * f32::from(up)),
        ("wheel", |e, _, up| e.control(1, 0.5 * f32::from(up))),
        ("pressure", |e, _, up| e.live.press = f32::from(up)),
        ("breath", |e, _, up| e.control(11, if up { 1.0 } else { 0.3 })),
        ("volume pedal", |e, _, up| e.control(7, if up { 1.0 } else { 0.4 })),
        ("place", |_, s, up| s.place = if up { Place::Hall } else { Place::Studio }),
        ("room", |_, s, up| s.room = f32::from(up)),
        ("tape", |_, s, up| s.age = f32::from(up)),
        ("width", |_, s, up| s.width = f32::from(up)),
        ("volume", |_, s, up| s.gain = 0.5 + f32::from(up)),
        ("trumpet", |_, s, up| s.level[0] = 2.0 * f32::from(up)),
        ("tenor", |_, s, up| s.level[3] = 2.0 * f32::from(up)),
        ("lineup", |_, s, up| s.rules.lineup = if up { Lineup::Seven } else { Lineup::Three }),
        ("voicing", |_, s, up| s.rules.voicing = if up { Voicing::Open } else { Voicing::Smart }),
        ("style", |_, s, up| s.rules.phrasing = if up { Phrasing::Swell } else { Phrasing::Natural }),
    ];
    let loudest = |turn: Turn, from: bool, to: bool| {
        let mut s = plain();
        s.room = 0.3;
        let mut e = Engine::new(48_000.0);
        turn(&mut e, &mut s, from);
        e.set(&s);
        for key in CHORD {
            e.note_on(key, 64);
        }
        let (mut treble, mut most) = (Treble::default(), 0.0f32);
        for ms in 0..960 {
            if ms == 900 {
                turn(&mut e, &mut s, to);
                e.set(&s);
            }
            let x = render(&mut e, 0.001).into_iter().fold(0.0f32, |m, x| m.max(treble.of(x)));
            if ms >= 900 {
                most = most.max(x);
            }
        }
        most
    };
    for (name, turn) in turns {
        let still = loudest(turn, false, false).max(loudest(turn, true, true));
        for up in [true, false] {
            let t = loudest(turn, !up, up);
            // More tape is more distortion before it is less treble.
            let most = if name == "tape" { 4.5 } else { 3.0 };
            assert!(t < most * still, "{name}, {}: {still} -> {t}", if up { "up" } else { "down" });
        }
    }
}

// ---------------------------------------------------------------------------
// Pictures
// ---------------------------------------------------------------------------

/// Sets every control of the sound.
fn load(params: &SkankParams, v: &Values) {
    for id in crate::params::SOUND {
        params.set_normalized(id.into(), v.normal(id));
    }
}

/// Horns that play, for a picture: seat, key, Pa at a metre.
fn pose(params: &SkankParams, horns: &[(usize, f32, f32)]) {
    for s in 0..SEATS {
        let h = horns.iter().find(|h| h.0 == s);
        store_f32(&params.ui.horns[s], h.map_or(0.0, |h| h.2));
        store_f32(&params.ui.notes[s], h.map_or(0.0, |h| h.1));
    }
    for (a, v) in params.ui.peaks.iter().zip([0.5, 0.42]) {
        store_f32(a, if horns.is_empty() { 0.0 } else { v });
    }
}

fn shoot(path: &str, params: &Arc<SkankParams>, w: u32, h: u32) {
    let mut editor = Skankbrass::editor(params.clone());
    editor.set_scale_factor(2.0);
    assert!(editor.set_size(w, h) || (w, h) == (ui::WINDOW_W, ui::WINDOW_H), "{w}x{h} refused");
    let (px, pw, ph) = editor.screenshot(params.clone()).expect("the editor renders headless");
    truce_test::save_png(std::path::Path::new(path), &px, pw, ph);
}

const TUTTI: [(usize, f32, f32); 7] = [(0, 77.0, 9.0), (1, 72.0, 5.0), (2, 68.0, 6.0), (3, 65.0, 4.0), (4, 60.0, 8.0), (5, 56.0, 7.0), (6, 53.0, 5.0)];

/// Renders the editor for the README.
/// `cargo test --release --lib --no-default-features screenshots -- --ignored`
#[test]
#[ignore = "writes PNGs for a visual check"]
fn screenshots() {
    let params = Arc::new(SkankParams::new());
    for (file, preset, palette) in [("screenshot", 0, 0.0), ("screenshot-lamp", 5, 0.5), ("screenshot-night", 8, 1.0)] {
        load(&params, &PRESETS[preset].values());
        params.set_normalized(P::Palette.into(), palette);
        let seats = params.values().settings().rules.lineup.seats();
        let who: Vec<_> = TUTTI.into_iter().filter(|h| seats[h.0]).collect();
        pose(&params, &who);
        shoot(&format!("docs/{file}.png"), &params, ui::WINDOW_W, ui::WINDOW_H);
    }
}

/// `cargo test --release --lib --no-default-features screenshot_sizes -- --ignored`,
/// then look at every picture in target/sizes.
#[test]
#[ignore = "writes PNGs for a visual check"]
fn screenshot_sizes() {
    std::fs::create_dir_all("target/sizes").unwrap();
    let params = Arc::new(SkankParams::new());
    for (i, (w, h)) in ui::plan::WINDOWS.into_iter().filter(|(w, h)| *w >= ui::MIN_W && *h >= ui::MIN_H).enumerate() {
        load(&params, &PRESETS[(3 * i) % PRESETS.len()].values());
        params.set_normalized(P::Palette.into(), (i % 3) as f64 / 2.0);
        pose(&params, if i % 4 == 3 { &[] } else { &TUTTI });
        shoot(&format!("target/sizes/{w}x{h}.png"), &params, w, h);
    }
    ui::shelf::FOR_A_PICTURE.store(true, std::sync::atomic::Ordering::Relaxed);
    for (i, (w, h)) in [(ui::WINDOW_W, ui::WINDOW_H), (480, 860), (640, 480), (1000, 420)].into_iter().enumerate() {
        params.set_normalized(P::Palette.into(), (i % 3) as f64 / 2.0);
        shoot(&format!("target/sizes/shelf-{w}x{h}.png"), &params, w, h);
    }
    ui::shelf::FOR_A_PICTURE.store(false, std::sync::atomic::Ordering::Relaxed);
}
