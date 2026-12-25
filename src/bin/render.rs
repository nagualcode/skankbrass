//! Offline test bench. Only the synthetic performance below is rendered.
use skankbrass::{dsp::Engine, patches};
use std::{env, error::Error, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args().collect();
    let path = args.get(1).map_or("target/section.wav", String::as_str);
    let patch = args.get(2).map_or(Ok(0), |p| p.parse::<usize>())?;
    let (name, controls) = *patches().get(patch).ok_or("patch is 0..5")?;
    let sr = args.get(3).map_or(Ok(48000), |p| p.parse::<u32>())?;
    if !(32000..=192000).contains(&sr) {
        return Err("rate must be 32000..192000".into());
    }
    let mut engine = Engine::new(sr as f32, controls);
    let mut writer = hound::WavWriter::create(
        path,
        hound::WavSpec {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 24,
            sample_format: hound::SampleFormat::Int,
        },
    )?;
    // Original exercise. Start, duration (sixteenths), velocity, keys.
    let score: &[(u32, u32, u8, &[u8])] = &[
        (2, 1, 115, &[58, 62, 65, 69]),
        (6, 1, 97, &[58, 62, 65, 69]),
        (9, 2, 108, &[60, 63, 67]),
        (12, 1, 91, &[62]),
        (14, 1, 118, &[65]),
        (16, 4, 103, &[67]),
        (22, 1, 114, &[57, 60, 63, 67]),
        (26, 1, 107, &[57, 60, 63, 67]),
        (29, 2, 116, &[55, 59, 62, 65]),
        (32, 6, 104, &[60, 63, 67, 70]),
        (40, 1, 87, &[63]),
        (42, 1, 93, &[65]),
        (44, 1, 112, &[68]),
        (46, 1, 104, &[67]),
        (50, 2, 115, &[56, 60, 63, 67]),
        (54, 1, 88, &[58, 62, 65]),
        (58, 6, 110, &[55, 59, 62, 65]),
    ];
    let sixteenth = sr as f64 * 15. / 106.;
    for frame in 0..(sixteenth * 79.) as u32 {
        for &(start, len, velocity, keys) in score {
            if frame == (sixteenth * start as f64) as u32 {
                for &note in keys {
                    engine.note_on(note, velocity);
                }
            }
            if frame == (sixteenth * (start + len) as f64) as u32 {
                for &note in keys {
                    engine.note_off(note);
                }
            }
        }
        for x in engine.tick(&controls) {
            writer.write_sample((x * 8388607.) as i32)?;
        }
    }
    writer.finalize()?;
    println!("{name} at {sr} Hz");
    for sounding in [false, true] {
        let c = patches()[0].1;
        let mut engine = Engine::new(sr as f32, c);
        if sounding {
            for n in [55, 59, 62, 65, 69] {
                engine.note_on(n, 110);
            }
        }
        let then = Instant::now();
        for _ in 0..sr * 12 {
            std::hint::black_box(engine.tick(&c));
        }
        let speed = 12. / then.elapsed().as_secs_f64();
        println!(
            "{} {speed:.1}x, {:.2}% of one core",
            if sounding { "chord" } else { "idle" },
            100. / speed
        );
    }
    Ok(())
}
