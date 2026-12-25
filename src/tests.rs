use super::*;
use std::time::Duration;
use truce_test::{assertions, driver};

#[test]
fn info_and_buses_are_valid() {
    truce_test::assert_valid_info::<Plugin>();
    truce_test::assert_bus_config_instrument::<Plugin>();
    truce_test::assert_no_duplicate_param_ids::<Plugin>();
    truce_test::assert_param_defaults_match::<Plugin>();
    truce_test::assert_au_type_codes_ascii::<Plugin>();
    truce_test::assert_fourcc_roundtrip::<Plugin>();
}

#[test]
fn state_round_trips_and_survives_garbage() {
    truce_test::assert_state_round_trip::<Plugin>();
    truce_test::assert_corrupt_state_no_crash::<Plugin>();
    truce_test::assert_empty_state_no_crash::<Plugin>();
}

#[test]
fn chord_coverage_in_all_inversions() {
    for mask in 1u16..4096 {
        let mut keys = [0; 128];
        for n in 0..12 {
            if mask & (1 << n) != 0 {
                keys[60 + n] = 100;
            }
        }
        for mode in [0, 1] {
            let parts = arrange::arrange(&keys, [50, 55, 58, 64], mode);
            let mut classes = 0;
            for (i, p) in parts.into_iter().enumerate() {
                let (lo, hi) = arrange::RANGES[i];
                assert!((lo..=hi).contains(&p.pitch));
                assert_eq!(p.pitch % 12, p.key % 12);
                assert!(keys[p.key as usize] > 0);
                if i > 0 {
                    assert!(p.pitch >= parts[i - 1].pitch);
                }
                classes |= 1u16 << (p.pitch % 12);
            }
            assert_eq!(classes.count_ones(), mask.count_ones().min(4));
        }
    }
}

#[test]
fn every_preset_plays_then_sleeps() {
    for (_, c) in patches() {
        for sr in [44100, 48000, 96000] {
            let mut e = Engine::new(sr as f32, c);
            assert_eq!(e.tick(&c), [0.; 2]);
            for key in [55, 59, 62, 65] {
                e.note_on(key, 110);
            }
            let mut peak = 0.0f32;
            for i in 0..sr * 3 {
                if i == sr / 2 {
                    for key in [55, 59, 62, 65] {
                        e.note_off(key);
                    }
                }
                for x in e.tick(&c) {
                    assert!(x.is_finite() && x.abs() <= 1.);
                    peak = peak.max(x.abs());
                }
            }
            assert!(peak > 0.1);
            assert!(e.asleep());
            assert_eq!(e.tick(&c), [0.; 2]);
            e.note_on(69, 127);
            assert!(!e.asleep());
        }
    }
}

#[test]
fn rolled_chord_latency_and_release() {
    let c = patches()[0].1;
    let mut e = Engine::new(48000., c);
    e.note_on(60, 90);
    for i in 0..288 {
        if i == 100 {
            e.note_on(64, 90);
        }
        if i == 192 {
            e.note_on(67, 90);
        }
        assert_eq!(e.tick(&c), [0.; 2]);
    }
    e.tick(&c);
    assert!(e.pitches().iter().any(|k| k % 12 == 4));
    e.note_off(64);
    for _ in 0..320 {
        e.tick(&c);
    }
    assert!(!e.pitches().iter().any(|k| k % 12 == 4));
    assert!(e.pitches().iter().any(|k| k % 12 == 7));
}

#[test]
fn keys_are_in_tune() {
    let mut c = patches()[0].1;
    c.scoop = 0.;
    c.loose = 0.;
    c.air = 0.;
    for (i, (lo, hi)) in arrange::RANGES.into_iter().enumerate() {
        for n in [lo, (lo + hi) / 2, hi] {
            let mut v = voice::Voice::new(48000., i);
            v.start(
                arrange::Part {
                    key: n,
                    pitch: n,
                    velocity: 105,
                },
                &c,
                12121,
                usize::MAX,
            );
            let x: Vec<_> = (0..24000)
                .map(|_| v.tick(&c, 0., 0., 1.))
                .skip(5000)
                .collect();
            let expected = 48000. / (440. * ((n as f32 - 69.) / 12.).exp2());
            let corr = |k: usize| {
                x[..16000]
                    .iter()
                    .zip(&x[k..])
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f32>()
            };
            let k = (expected.round() as usize - 2..=expected.round() as usize + 2)
                .min_by(|&a, &b| corr(a).total_cmp(&corr(b)))
                .unwrap();
            let delta =
                0.5 * (corr(k - 1) - corr(k + 1)) / (corr(k - 1) + corr(k + 1) - 2. * corr(k));
            let cents = 1200. * (expected / (k as f32 + delta)).log2();
            assert!(cents.abs() < 5., "{n} {cents} cents");
        }
    }
}

#[test]
fn extreme_parameters_and_nonfinite_controls() {
    for x in [0., 1., f32::NAN, f32::INFINITY] {
        let mut c = Controls::new(0, 0, [x; 8]);
        c.volume = 1.;
        let mut e = Engine::new(48000., c);
        for i in 0..120000 {
            if i % 800 == 0 {
                e.note_on((i / 800 % 128) as u8, 127);
            }
            if i % 800 == 700 {
                e.note_off((i / 800 % 128) as u8);
            }
            assert!(e.tick(&c).iter().all(|x| x.is_finite() && x.abs() <= 1.));
        }
    }
}

#[test]
fn pedal_and_all_sound_off() {
    let r = driver!(Plugin)
        .sample_rate(48000.)
        .channels(2)
        .block_size(64)
        .duration(Duration::from_millis(900))
        .script(|s| {
            s.wait_ms(100);
            s.note_on(60, 0.9);
            s.cc(64, 1.);
            s.wait_ms(150);
            s.note_off(60);
            s.wait_ms(400);
            s.cc(120, 0.);
        })
        .run();
    assertions::assert_no_nans(&r);
    assert!(r.output[0][..4700].iter().all(|x| *x == 0.));
    assert!(r.output[0][26000..30000].iter().any(|x| x.abs() > 0.1));
    assert!(r.output[0][31300..].iter().all(|x| *x == 0.));
}

#[test]
#[cfg(feature = "rt-paranoid")]
fn the_rt_checker_catches_an_allocation() {
    use truce_core::rt;
    assert!(rt::is_active());
    let (_, count) = rt::audit(|| {
        let _guard = rt::RtSection::enter();
        std::hint::black_box(vec![0u8; 1234]);
    });
    assert!(count > 0);
}

#[test]
#[cfg(feature = "rt-paranoid")]
fn process_is_allocation_free() {
    assert!(truce_core::rt::is_active());
    truce_test::assert_realtime_clean(|| {
        driver!(Plugin)
            .duration(Duration::from_millis(450))
            .script(|s| {
                s.note_on(48, 1.);
                s.note_on(64, 0.7);
                s.note_on(67, 0.6);
                s.wait_ms(70);
                s.set_param(SectionParamsParamId::Heat, 0.8);
                s.note_on(72, 1.);
                s.wait_ms(90);
                s.note_off(64);
                s.set_param(SectionParamsParamId::Room, 1.);
                s.cc(120, 0.);
            })
            .run()
    });
}

#[test]
#[ignore = "needs a graphics adapter"]
fn screenshots() {
    std::fs::create_dir_all("target/sizes").unwrap();
    for (i, (w, h)) in [
        (1000, 650),
        (620, 810),
        (360, 360),
        (1280, 720),
        (744, 1133),
        (1194, 834),
        (390, 844),
        (640, 480),
    ]
    .into_iter()
    .enumerate()
    {
        let p = Arc::new(SectionParams::new());
        p.set_plain(SectionParamsParamId::Palette.into(), (i % 3) as f64);
        let mut e = Engine::new(48000., p.controls());
        for n in [55, 59, 62, 65] {
            e.note_on(n, 110);
        }
        for _ in 0..900 {
            e.tick(&p.controls());
        }
        for (a, n) in p.display.notes.iter().zip(e.pitches()) {
            a.store(n, Ordering::Relaxed);
        }
        let mut editor = Skankbrass::editor(p.clone());
        editor.set_size(w, h);
        let (pixels, width, height) = editor.screenshot(p).expect("offscreen renderer");
        assert_eq!((width, height), (w, h));
        let path = if i == 0 {
            "docs/screenshot.png".to_owned()
        } else {
            format!("target/sizes/{w}x{h}.png")
        };
        truce_test::save_png(std::path::Path::new(&path), &pixels, width, height);
    }
}

#[test]
fn octaves_return_to_the_held_note() {
    let c = patches()[3].1;
    let mut e = Engine::new(48000., c);
    for key in [60, 67] {
        e.note_on(key, 100);
    }
    for _ in 0..1200 {
        e.tick(&c);
    }
    assert!(e.pitches().iter().all(|k| k % 12 == 7));
    e.note_off(67);
    for _ in 0..1200 {
        e.tick(&c);
    }
    assert!(e.pitches().iter().all(|k| *k > 0 && k % 12 == 0));
}

#[test]
fn chop_stops_a_held_chord_and_swell_grows() {
    for (index, expected) in [(1, false), (4, true)] {
        let c = patches()[index].1;
        let mut e = Engine::new(48000., c);
        e.note_on(64, 120);
        let energy = |e: &mut Engine, n| (0..n).map(|_| e.tick(&c)[0].powi(2)).sum::<f32>();
        let start = energy(&mut e, 2400);
        energy(&mut e, 12000);
        let late = energy(&mut e, 2400);
        assert_eq!(late > start, expected);
    }
}

#[test]
fn one_mic_retains_mono_through_sustain_and_release() {
    let c = patches()[5].1;
    assert!(c.room > 0.);
    let mut e = Engine::new(44100., c);
    e.note_on(60, 98);
    for frame in 0..44100 * 6 {
        if frame == 44100 * 4 {
            e.note_off(60);
        }
        let [l, r] = e.tick(&c);
        assert_eq!(l, r);
    }
    assert!(e.asleep());
}

#[test]
fn legato_overlap_is_smooth_and_finite() {
    let c = patches()[0].1;
    let mut e = Engine::new(48000., c);
    e.note_on(62, 108);
    let mut prev = 0.0f32;
    let mut max_step_at_join = 0.0f32;
    for frame in 0..48000 {
        if frame == 14000 {
            // Overlap next melody note by 2 semitones while D4 is still held -> legato slur.
            e.note_on(64, 104);
        }
        if frame == 14600 {
            e.note_off(62);
        }
        if frame == 30000 {
            e.note_off(64);
        }
        let [l, r] = e.tick(&c);
        assert!(l.is_finite() && r.is_finite() && l.abs() <= 1. && r.abs() <= 1.);
        if (14250..14650).contains(&frame) {
            max_step_at_join = max_step_at_join.max((l - prev).abs());
        }
        prev = l;
    }
    assert!(max_step_at_join < 0.35, "join step {max_step_at_join}");
}

#[test]
fn duration_gated_fall_protects_short_stabs() {
    let mut c = patches()[3].1; // Big Downbeat (fall = 0.78)
    c.loose = 0.;
    c.scoop = 0.;
    c.air = 0.;
    let mut short_v = voice::Voice::new(48000., 3);
    short_v.start(
        arrange::Part {
            key: 67,
            pitch: 67,
            velocity: 112,
        },
        &c,
        777,
        usize::MAX,
    );
    let mut long_v = voice::Voice::new(48000., 3);
    long_v.start(
        arrange::Part {
            key: 67,
            pitch: 67,
            velocity: 112,
        },
        &c,
        777,
        usize::MAX,
    );
    // Short stab (90 ms) vs sustained note (350 ms), then release both.
    for _ in 0..4320 {
        short_v.tick(&c, 0., 0., 1.);
    }
    short_v.stop(false);
    let mut short_tail = 0usize;
    while short_v.live && short_tail < 48000 {
        short_v.tick(&c, 0., 0., 1.);
        short_tail += 1;
    }

    for _ in 0..16800 {
        long_v.tick(&c, 0., 0., 1.);
    }
    long_v.stop(false);
    let mut long_tail = 0usize;
    while long_v.live && long_tail < 48000 {
        long_v.tick(&c, 0., 0., 1.);
        long_tail += 1;
    }
    // Held note carries the fall rip hold; short stab releases swiftly.
    assert!(
        long_tail > short_tail + 2000,
        "long={long_tail} short={short_tail}"
    );
}

#[test]
#[ignore = "writes the isolated voice probe for tools/articulation.py"]
fn export_voices() {
    use std::io::{BufWriter, Write};
    let mut c = patches()[0].1;
    c.air = 0.;
    c.loose = 0.;
    c.scoop = 0.;
    std::fs::create_dir_all("target").unwrap();
    let mut out = BufWriter::new(std::fs::File::create("target/voices.f32").unwrap());
    for (i, (lo, hi)) in arrange::RANGES.into_iter().enumerate() {
        for key in lo..=hi {
            for velocity in [55, 105] {
                let mut v = voice::Voice::new(48000., i);
                let part = arrange::Part {
                    pitch: key,
                    key,
                    velocity,
                };
                v.start(part, &c, 12121, usize::MAX);
                for _ in 0..48000 {
                    out.write_all(&v.tick(&c, 0., 0., 1.).to_le_bytes())
                        .unwrap();
                }
            }
        }
    }
    out.flush().unwrap();
}
