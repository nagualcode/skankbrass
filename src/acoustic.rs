//! Recorded wind excitation. Each take is mono 44.1 kHz 16-bit PCM with an
//! optional phase-matched sustain seam, read with 4-point Cubic Hermite
//! interpolation. See docs/SAMPLES.md for 100% CC0 1.0 provenance.
#[path = "bank.rs"]
mod bank;
use bank::BANK;

static PCM: &[u8] = include_bytes!("takes.pcm");

const BANK_RATE: f64 = 44100.0;
const INV_SCALE: f32 = 1.0 / 3072.0;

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
        i16::from_le_bytes([PCM[offset], PCM[offset + 1]]) as f32 * INV_SCALE
    }
}

#[derive(Default)]
pub struct Wind {
    index: usize,
    cursor: f64,
    stride: f64,
    looped: bool,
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
        legato: bool,
        dt: f32,
        previous: usize,
    ) {
        // Prefer the matching dynamic layer over stretching a distant pitch.
        // Repeated notes switch to the alternate round-robin take or neighbour.
        let short = chop;
        let mut best = f32::MAX;
        for (i, t) in BANK.iter().enumerate() {
            if t.seat != seat || (t.restart == 0) != short {
                continue;
            }
            let distance = t.key.abs_diff(key) as f32;
            let repeat = if i == previous { 4.6 } else { 0.0 };
            let cost = distance * distance + 13.0 * (drive - t.force).powi(2) + repeat;
            if cost < best {
                best = cost;
                self.index = i;
            }
        }
        let source = &BANK[self.index];
        self.stride = BANK_RATE * dt as f64 * ((key as f64 - source.key as f64) / 12.0).exp2();
        // On slurred legato entries, skip past the tongued transient directly into the steady body.
        self.cursor = if legato && !short && source.frames > 6000 {
            5070.0
        } else {
            0.0
        };
        self.looped = false;
    }

    #[inline]
    pub fn read(&mut self, ratio: f32) -> f32 {
        let t = &BANK[self.index];
        if self.cursor >= t.frames as f64 {
            if t.restart == 0 {
                return 0.0;
            }
            self.cursor -= (t.frames - t.restart) as f64;
            self.looped = true;
        }
        let k = self.cursor as usize;
        let frac = (self.cursor - k as f64) as f32;
        self.cursor += self.stride * ratio as f64;

        let (y0, y1, y2, y3) = if t.restart == 0 {
            let y0 = if k > 0 { t.at(k - 1) } else { 0.0 };
            let y1 = t.at(k);
            let y2 = if k + 1 < t.frames { t.at(k + 1) } else { 0.0 };
            let y3 = if k + 2 < t.frames { t.at(k + 2) } else { 0.0 };
            (y0, y1, y2, y3)
        } else {
            let y0 = if k == 0 {
                0.0
            } else if k == t.restart && self.looped {
                t.at(t.frames - 1)
            } else {
                t.at(k - 1)
            };
            let y1 = t.at(k);
            let i2 = if k + 1 < t.frames { k + 1 } else { t.restart };
            let i3 = if k + 2 < t.frames {
                k + 2
            } else {
                t.restart + (k + 2 - t.frames)
            };
            (y0, y1, t.at(i2), t.at(i3))
        };

        // 4-point Catmull-Rom cubic Hermite interpolation preserves upper brass harmonics.
        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * frac + c2) * frac + c1) * frac + c0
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
            assert!(t.force >= 0.0 && t.force <= 1.0);
        }
        assert_eq!(end * 2, PCM.len());
        for (i, (lo, hi)) in crate::arrange::RANGES.into_iter().enumerate() {
            for key in lo..=hi {
                for short in [true, false] {
                    let mut w = Wind::default();
                    w.trigger(i, key, 0.8, short, false, 1.0 / 48000.0, usize::MAX);
                    let t = &BANK[w.id()];
                    assert_eq!(t.seat, i);
                    assert!(t.key.abs_diff(key) <= 3);
                    assert_eq!(t.restart == 0, short);
                    let mut energy = 0.0;
                    for _ in 0..9600 {
                        energy += w.read(1.0).powi(2);
                    }
                    assert!(energy > 80.0);
                }
            }
        }
    }

    #[test]
    fn repeated_brass_has_another_tongue_at_the_same_dynamic() {
        for seat in [0, 3] {
            let (lo, hi) = crate::arrange::RANGES[seat];
            for key in lo..=hi {
                for drive in [0.0, 0.5, 1.0] {
                    for chop in [true, false] {
                        let mut w = Wind::default();
                        w.trigger(seat, key, drive, chop, false, 1.0 / 48000.0, usize::MAX);
                        let a = &BANK[w.id()];
                        w.trigger(seat, key, drive, chop, false, 1.0 / 48000.0, w.id());
                        let b = &BANK[w.id()];
                        assert_eq!((a.key, a.force), (b.key, b.force));
                        assert!((0..2200).any(|k| a.at(k) != b.at(k)));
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
                stride: 1.0,
                looped: false,
            };
            if t.restart == 0 {
                assert_eq!(t.at(t.frames - 1), 0.0);
                assert_eq!(t.at(0), 0.0);
                let _ = w.read(1.0);
                assert_eq!(w.read(1.0), 0.0);
                assert_eq!(w.read(1.0), 0.0);
            } else {
                let s1 = w.read(1.0);
                let s2 = w.read(1.0);
                assert!(s1.is_finite() && s2.is_finite());
                assert!(w.looped);
                assert!((w.cursor - (t.restart as f64 + 1.75)).abs() < 1e-9);
            }
        }
    }
}
