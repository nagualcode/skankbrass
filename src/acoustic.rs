//! Recorded wind excitation. A take is mono 32 kHz PCM with an optional
//! phase-matched sustain seam. Reads borrow the static bank in the plug-in.
//! See docs/SAMPLES.md for CC0 and CC BY 4.0 provenance.
#[path = "bank.rs"]
mod bank;
use bank::BANK;

static PCM: &[u8] = include_bytes!("takes.pcm");

struct Take {
    seat: usize,
    key: u8,
    force: f32,
    first: usize,
    frames: usize,
    restart: usize,
}

impl Take {
    const fn new(
        seat: usize,
        key: u8,
        force: f32,
        first: usize,
        frames: usize,
        restart: usize,
    ) -> Self {
        Self {
            seat,
            key,
            force,
            first,
            frames,
            restart,
        }
    }
    #[inline]
    fn at(&self, frame: usize) -> f32 {
        let offset = (self.first + frame) * 2;
        i16::from_le_bytes([PCM[offset], PCM[offset + 1]]) as f32 * (1. / 4096.)
    }
}

#[derive(Default)]
pub struct Wind {
    index: usize,
    cursor: f64,
    stride: f64,
}

impl Wind {
    pub fn id(&self) -> usize {
        self.index
    }
    pub fn trigger(
        &mut self,
        seat: usize,
        key: u8,
        drive: f32,
        chop: bool,
        dt: f32,
        previous: usize,
    ) {
        // Prefer the right dynamic over stretching a distant key. Repeated
        // notes can use a neighbouring fingering or another tonguing take.
        let short = chop && seat != 2;
        let mut best = f32::MAX;
        for (i, t) in BANK.iter().enumerate() {
            if t.seat != seat || (t.restart == 0) != short {
                continue;
            }
            let distance = t.key.abs_diff(key) as f32;
            let repeat = if i == previous { 4.6 } else { 0. };
            let cost = distance * distance + 13. * (drive - t.force).powi(2) + repeat;
            if cost < best {
                best = cost;
                self.index = i;
            }
        }
        let source = &BANK[self.index];
        self.stride = 32000. * dt as f64 * ((key as f64 - source.key as f64) / 12.).exp2();
        self.cursor = 0.;
    }

    #[inline]
    pub fn read(&mut self, ratio: f32) -> f32 {
        let t = &BANK[self.index];
        if self.cursor >= t.frames as f64 {
            if t.restart == 0 {
                return 0.;
            }
            self.cursor -= (t.frames - t.restart) as f64;
        }
        let k = self.cursor as usize;
        let frac = (self.cursor - k as f64) as f32;
        self.cursor += self.stride * ratio as f64;
        let next = if k + 1 < t.frames { k + 1 } else { t.restart };
        let a = t.at(k);
        a + (t.at(next) - a) * frac
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_take_fits_and_every_seat_has_a_body() {
        let mut end = 0;
        for t in BANK {
            assert_eq!(t.first, end);
            assert!(t.restart < t.frames);
            end += t.frames;
            assert!(t.force >= 0. && t.force <= 1.);
        }
        assert_eq!(end * 2, PCM.len());
        for (i, (lo, hi)) in crate::arrange::RANGES.into_iter().enumerate() {
            for key in lo..=hi {
                for short in [true, false] {
                    let mut w = Wind::default();
                    w.trigger(i, key, 0.8, short, 1. / 48000., usize::MAX);
                    let t = &BANK[w.id()];
                    assert_eq!(t.seat, i);
                    assert!(t.key.abs_diff(key) <= 4);
                    assert_eq!(t.restart == 0, short && i != 2);
                    let mut energy = 0.;
                    for _ in 0..9600 {
                        energy += w.read(1.).powi(2);
                    }
                    assert!(energy > 100.);
                }
            }
        }
    }

    #[test]
    fn repeated_brass_has_another_tongue_at_the_same_dynamic() {
        for seat in [0, 3] {
            let (lo, hi) = crate::arrange::RANGES[seat];
            for key in lo..=hi {
                for drive in [0., 0.5, 1.] {
                    for chop in [true, false] {
                        let mut w = Wind::default();
                        w.trigger(seat, key, drive, chop, 1. / 48000., usize::MAX);
                        let a = &BANK[w.id()];
                        w.trigger(seat, key, drive, chop, 1. / 48000., w.id());
                        let b = &BANK[w.id()];
                        assert_eq!((a.key, a.force), (b.key, b.force));
                        assert!((0..1600).any(|k| a.at(k) != b.at(k)));
                    }
                }
            }
        }
    }

    #[test]
    fn each_loop_preserves_fractional_position_and_short_takes_end() {
        for (index, t) in BANK.iter().enumerate() {
            let mut w = Wind {
                index,
                cursor: t.frames as f64 - 0.25,
                stride: 1.,
            };
            let last = t.at(t.frames - 1);
            if t.restart == 0 {
                assert_eq!(last, 0.);
                assert_eq!(t.at(0), 0.);
                assert_eq!(w.read(1.), 0.);
                assert_eq!(w.read(1.), 0.);
            } else {
                let start = t.at(t.restart);
                assert_eq!(w.read(1.), last + 0.75 * (start - last));
                assert_eq!(w.read(1.), start + 0.75 * (t.at(t.restart + 1) - start));
            }
        }
    }
}
