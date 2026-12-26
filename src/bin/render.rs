//! Offline renderer for listening tests and analysis.
//!
//! skankbrass-render <out.wav> <preset> <file.mid | events> [key=value …]
//!
//! A preset is a name from the shelf, or `default`. Events are written as
//! `seconds:key:duration:velocity` or `seconds:cc<number>:value`,
//! `seconds:bend:semitones`, `seconds:press:value`, separated by commas.
//! Besides the controls (`skankbrass-render keys`) there are `rate`, `secs`
//! and `chunk`.
//!
//! skankbrass-render tune      every horn plays every note at four
//!                             strengths; writes src/dsp/tuning_table.rs
//! skankbrass-render bench     how many times faster than real time
//! skankbrass-render keys      the names of the controls and their defaults
//! skankbrass-render presets   what is on the shelf

use skankbrass::denormals::NoDenormals;
use skankbrass::dsp::engine::{Engine, Settings};
use skankbrass::dsp::horn::{Breath, FINE, LANES, Pack};
use skankbrass::dsp::mouth::{Horn, Mouth, hz};
use skankbrass::dsp::player::{Live, SAXOPHONIST, Style};
use skankbrass::dsp::sax::{ALTO, Make, Sax, TENOR};
use skankbrass::dsp::tuning::STRENGTHS;
use skankbrass::params::{SOUND, Values, choices, key};
use skankbrass::presets::{PRESETS, SHELVES};

#[derive(Clone, Copy, Debug)]
enum E {
    On(u8, u8),
    Off(u8),
    Cc(u8, f32),
    Bend(f32),
    Press(f32),
}

type Score = Vec<(f64, E)>;

fn events(text: &str) -> Score {
    let mut e = Score::new();
    for w in text.split(',').filter(|w| !w.is_empty()) {
        let q: Vec<&str> = w.split(':').collect();
        let num = |i: usize| q[i].parse::<f64>().unwrap_or_else(|_| panic!("number expected: {w}"));
        let t = num(0);
        if let Some(cc) = q[1].strip_prefix("cc") {
            e.push((t, E::Cc(cc.parse().expect("controller"), num(2) as f32)));
        } else if q[1] == "bend" {
            e.push((t, E::Bend(num(2) as f32)));
        } else if q[1] == "press" {
            e.push((t, E::Press(num(2) as f32)));
        } else {
            let key = num(1) as u8;
            e.push((t, E::On(key, (127.0 * num(3)).round().clamp(1.0, 127.0) as u8)));
            e.push((t + num(2), E::Off(key)));
        }
    }
    e
}

/// A standard MIDI file: notes, controllers, bends, tempo.
fn midi_file(path: &str) -> Score {
    let b = std::fs::read(path).expect("midi file");
    let be = |i: usize, n: usize| b[i..i + n].iter().fold(0usize, |a, x| a << 8 | usize::from(*x));
    assert!(&b[..4] == b"MThd", "not a midi file");
    let division = be(12, 2) as f64;
    let mut raw: Vec<(usize, usize, E)> = Vec::new();
    let mut tempo: Vec<(usize, f64)> = vec![(0, 0.5)];
    let mut at = 8 + be(4, 4);
    let mut order = 0;
    while at + 8 <= b.len() {
        let end = at + 8 + be(at + 4, 4);
        let mut i = at + 8;
        let (mut tick, mut status) = (0usize, 0u8);
        let long = |i: &mut usize| {
            let mut v = 0usize;
            loop {
                let x = b[*i];
                *i += 1;
                v = v << 7 | usize::from(x & 127);
                if x < 128 {
                    return v;
                }
            }
        };
        while i < end {
            tick += long(&mut i);
            if b[i] >= 128 {
                status = b[i];
                i += 1;
            }
            order += 1;
            match status & 0xF0 {
                0x80 | 0x90 => {
                    let (k, v) = (b[i], b[i + 1]);
                    i += 2;
                    raw.push((tick, order, if status & 0xF0 == 0x90 && v > 0 { E::On(k, v) } else { E::Off(k) }));
                }
                0xB0 => {
                    raw.push((tick, order, E::Cc(b[i], f32::from(b[i + 1]) / 127.0)));
                    i += 2;
                }
                0xE0 => {
                    raw.push((tick, order, E::Bend((f32::from(b[i]) + 128.0 * f32::from(b[i + 1]) - 8192.0) / 4096.0)));
                    i += 2;
                }
                0xA0 => i += 2,
                0xC0 | 0xD0 => i += 1,
                _ if status == 0xFF => {
                    let kind = b[i];
                    i += 1;
                    let n = long(&mut i);
                    if kind == 0x51 {
                        tempo.push((tick, be(i, 3) as f64 * 1e-6));
                    }
                    i += n;
                }
                _ => {
                    let n = long(&mut i);
                    i += n;
                }
            }
        }
        at = end;
    }
    tempo.sort_by_key(|x| x.0);
    raw.sort_by_key(|x| (x.0, matches!(x.2, E::On(..)), x.1));
    let secs = |tick: usize| {
        let (mut t, mut last, mut beat) = (0.0, 0, 0.5);
        for &(at, b) in tempo.iter().take_while(|x| x.0 <= tick) {
            t += (at - last) as f64 / division * beat;
            (last, beat) = (at, b);
        }
        t + (tick - last) as f64 / division * beat
    };
    raw.into_iter().map(|(t, _, e)| (secs(t), e)).collect()
}

fn play(s: &Settings, score: &Score, fs: f64, secs: f64, chunk: usize) -> ([Vec<f32>; 2], f64) {
    let _ftz = NoDenormals::new();
    let mut e = Engine::new(fs);
    e.set(s);
    let n = (secs * fs) as usize;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    let start = std::time::Instant::now();
    let (mut t, mut k) = (0, 0);
    while t < n {
        while k < score.len() && (score[k].0 * fs) as usize <= t {
            match score[k].1 {
                E::On(key, v) => e.note_on(key, v),
                E::Off(key) => e.note_off(key),
                E::Cc(cc, v) => e.control(cc, v),
                E::Bend(b) => e.live.bend = b,
                E::Press(p) => e.live.press = p,
            }
            k += 1;
        }
        let end = score.get(k).map_or(n, |x| ((x.0 * fs) as usize).min(n)).max(t + 1).min(t + chunk);
        e.process(&mut l[t..end], &mut r[t..end]);
        t = end;
    }
    ([l, r], start.elapsed().as_secs_f64())
}

fn write(path: &str, fs: f64, [l, r]: &[Vec<f32>; 2]) {
    let spec = hound::WavSpec { channels: 2, sample_rate: fs as u32, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(path, spec).expect("wav");
    for (a, b) in l.iter().zip(r) {
        w.write_sample(*a).expect("write");
        w.write_sample(*b).expect("write");
    }
    w.finalize().expect("write");
}

fn levels([l, r]: &[Vec<f32>; 2]) -> String {
    let peak = l.iter().chain(r).fold(0.0f32, |m, s| m.max(s.abs()));
    let rms = (l.iter().chain(r).map(|s| f64::from(*s).powi(2)).sum::<f64>() / (2 * l.len()) as f64).sqrt();
    format!("peak {:.1} dBFS, rms {:.1} dBFS", 20.0 * f64::from(peak).log10(), 20.0 * rms.log10())
}

const RATE: f64 = 96_000.0;

/// The resonance four players must aim at to be in tune, against the pitch,
/// or nothing where the note does not speak.
fn aims(h: Horn, notes: &[(f32, f32)]) -> Vec<Option<f32>> {
    let m = Mouth::of(h);
    let other = Mouth::of(Horn::Trumpet).spec;
    let mut out = Vec::new();
    for four in notes.chunks(LANES) {
        let mut specs = [other; LANES];
        specs[..four.len()].fill(m.spec);
        let mut p = Pack::new(specs, RATE, 77);
        let mut b = [Breath::default(); LANES];
        let mut ear = [-50.0f32; LANES];
        let mut off = [999.0f32; LANES];
        let low = four.iter().map(|n| hz(n.0)).fold(9e9, f32::min);
        let turns = ((0.5 + 40.0 / f64::from(low)) * RATE / FINE as f64) as usize;
        let mut buf = [[0.0; FINE]; LANES];
        for i in 0..turns {
            let t = (i * FINE) as f32 / RATE as f32;
            for (l, (key, d)) in four.iter().enumerate() {
                let f = hz(*key);
                let n = m.resonance(*key);
                let aim = f * 2f32.powf(ear[l] / 1200.0);
                b[l] = m.breath(f, *d);
                b[l].pressure *= 1.0 - (-t / 0.004).exp();
                b[l].extra = m.tube_at(n, aim);
                if i == 0 {
                    p.place(l, b[l].extra);
                    p.start(l, &m.attack(f, &m.breath(f, *d), 0.5), false);
                }
            }
            p.run(&b, &mut buf);
            for (l, (key, _)) in four.iter().enumerate() {
                let f = hz(*key);
                if t < 0.03 {
                    p.buzz[l].forget();
                    continue;
                }
                let least = (0.030 * f).ceil().max(3.0);
                if let Some(now) = p.buzz[l].take(least as u32, RATE as f32) {
                    let far = 1200.0 * (now / f).log2();
                    // Slow notes waver a little however long one waits.
                    off[l] = if i < turns / 2 { far } else { 0.7 * off[l] + 0.3 * far };
                    if far.abs() < 250.0 {
                        ear[l] = (ear[l] - far * (least / f / 0.09).min(0.45)).clamp(-300.0, 250.0);
                    }
                }
            }
        }
        for l in 0..four.len() {
            out.push((off[l].abs() < 9.0).then(|| 2f32.powf(ear[l] / 1200.0)));
        }
    }
    out
}

fn aims_sax(make: Make, notes: &[(f32, f32)]) -> Vec<Option<f32>> {
    let style = Style { loose: 0.0, scoop: 0.0, vibrato: 0.0, air: 0.0, ..Style::default() };
    notes
        .iter()
        .map(|&(key, d)| {
            let mut s = Sax::new(make, SAXOPHONIST, RATE / 2.0, 3);
            s.steady = Some(d);
            s.player.play(key, 0.8, false, 0.0, 0.0, true);
            let mut buf = [0.0; FINE];
            for _ in 0..(0.6 * RATE / FINE as f64) as usize {
                s.run(&style, &Live::default(), &mut buf);
            }
            (s.heard.abs() < 4.0).then(|| 2f32.powf(s.ear().1 / 1200.0))
        })
        .collect()
}

type Aims<'a> = dyn Fn(&[(f32, f32)]) -> Vec<Option<f32>> + 'a;

/// Every horn plays every note at four strengths and is listened to.
fn tune() {
    let _ftz = NoDenormals::new();
    let table = |name: &str, first: i32, count: usize, f: &Aims<'_>| {
        let notes: Vec<(f32, f32)> = (0..count).flat_map(|k| STRENGTHS.map(|d| ((first + k as i32) as f32, d))).collect();
        let mut got = f(&notes);
        let bad: Vec<String> = notes.iter().zip(&got).filter(|x| x.1.is_none()).map(|((k, d), _)| format!("{k}/{d}")).collect();
        println!("{name}: {} of {} notes do not settle {}", bad.len(), notes.len(), bad.join(" "));
        // Borrow from the next strength, or the next key, that did.
        for i in 0..got.len() {
            if got[i].is_none() {
                let near = (0..got.len()).filter(|j| got[*j].is_some()).min_by_key(|&j| 3 * (i / 4).abs_diff(j / 4) + (i % 4).abs_diff(j % 4));
                got[i] = near.and_then(|j| got[j]).or(Some(0.97));
            }
        }
        let rows: String = got.chunks(4).map(|r| format!("    [{}],\n", r.iter().map(|x| format!("{:.5}", x.expect("filled"))).collect::<Vec<_>>().join(", "))).collect();
        format!("#[rustfmt::skip]\npub const {}: Aim = Aim {{ first: {first}, rows: &[\n{rows}] }};\n", name.to_uppercase())
    };
    let text = [table("Trumpet", 50, 42, &|x| aims(Horn::Trumpet, x)), table("Trombone", 33, 46, &|x| aims(Horn::Trombone, x)), table("Alto", 47, 40, &|x| aims_sax(ALTO, x)), table("Tenor", 42, 39, &|x| aims_sax(TENOR, x))].concat();
    let text = format!("// Written by `skankbrass-render tune`: every horn has played every note at\n// four strengths and listened. Do not edit.\n{text}");
    std::fs::write("src/dsp/tuning_table.rs", text).expect("run it from the root of the repository");
}

/// Everybody at once, for as long as it takes to be sure.
fn bench() {
    let secs = 20.0;
    let mut stabs = String::new();
    for i in 0..(secs / 0.5) as usize {
        for k in [55, 60, 63, 67, 70] {
            stabs += &format!("{}:{}:0.4:0.9,", i as f64 * 0.5, k + i % 3);
        }
    }
    let mut stabs = events(&stabs);
    stabs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let held = events(&format!("0:55:{secs}:0.8,0:60:{secs}:0.8,0:63:{secs}:0.8,0:67:{secs}:0.8,0:70:{secs}:0.8"));
    for (name, preset) in [("seven", "Seven Up Front"), ("five", "Orange Street"), ("three", "Three of Us")] {
        let s = find(preset).settings();
        for (what, score) in [("stabs", &stabs), ("a chord, held", &held), ("silence", &Score::new())] {
            for fs in [48_000.0, 96_000.0] {
                let best = (0..5).map(|_| play(&s, score, fs, secs, 128).1).fold(f64::MAX, f64::min);
                println!("{name:6} {what:14} {fs:5.0} Hz: {:7.1} times real time", secs / best);
            }
        }
    }
}

fn find(name: &str) -> Values {
    if name == "default" {
        return Values::default();
    }
    PRESETS.iter().find(|p| p.name.eq_ignore_ascii_case(name)).unwrap_or_else(|| panic!("no preset called {name}: try skankbrass-render presets")).values()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("tune") => return tune(),
        Some("bench") => return bench(),
        Some("keys") => {
            let v = Values::default();
            for id in SOUND {
                println!("{} = {}{}", key(id), v.get(id), if choices(id).is_empty() { String::new() } else { format!("  ({})", choices(id).join(", ")) });
            }
            return;
        }
        Some("presets") => {
            PRESETS.iter().for_each(|p| println!("{:12} {:20} {}", SHELVES[p.shelf], p.name, p.comment));
            return;
        }
        _ => {}
    }
    let (opts, pos): (Vec<String>, Vec<String>) = a.into_iter().partition(|s| s.contains('=') && !s.contains('/'));
    let [out, preset, score] = &pos[..] else { panic!("skankbrass-render <out.wav> <preset | default> <file.mid | events> [key=value …]") };
    let mut v = find(preset);
    let mut score = if score.ends_with(".mid") { midi_file(score) } else { events(score) };
    score.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut secs = score.iter().map(|e| e.0).fold(0.0, f64::max) + 2.5;
    let (mut fs, mut chunk) = (48_000.0, 128usize);
    for o in &opts {
        let (k, x) = o.split_once('=').expect("=");
        let x: f64 = x.parse().expect("number");
        match k {
            "secs" => secs = x,
            "rate" => fs = x,
            "chunk" => chunk = x as usize,
            _ => v.set(SOUND.into_iter().find(|id| key(*id) == k).unwrap_or_else(|| panic!("unknown control {k}")), x as f32),
        }
    }
    let (sound, took) = play(&v.settings(), &score, fs, secs, chunk.max(1));
    eprintln!("{out}: {secs:.1} s in {took:.2} s ({:.1} times real time), {}", secs / took, levels(&sound));
    write(out, fs, &sound);
}
