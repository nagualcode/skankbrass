"""Measure isolated voice attacks and time variation in their harmonic balance."""
import argparse
from pathlib import Path

import numpy as np
from scipy import signal


def measure(x, key):
    # One second at 48 kHz. Time in ms to 70% of the mean early envelope.
    envelope = np.sqrt(np.mean(x.reshape(1000, 48)**2, axis=1))
    envelope = signal.convolve(envelope, np.ones(8)/8, 'same')
    onset = np.flatnonzero(envelope > .7 * np.mean(envelope[100:300]))[0]

    # Energy around each partial in fifteen 50 ms Hann frames. Normalize
    # each frame to remove loudness, then take RMS distance from the mean.
    f0 = 440 * 2**((key-69)/12)
    frames = x[12000:].reshape(15, 2400)
    spectrum = abs(np.fft.rfft(frames * np.hanning(2400), axis=1))
    radius = max(1, round(f0/60))
    bands = []
    for j in range(1, min(13, int(7500/f0))):
        centre = round(j*f0/20)
        bands.append(np.linalg.norm(spectrum[:, centre-radius:centre+radius+1], axis=1))
    h = np.array(bands)
    h /= np.linalg.norm(h, axis=0)
    motion = np.linalg.norm(h - h.mean(axis=1, keepdims=True), axis=0)
    return onset, 100 * np.sqrt(np.mean(motion**2))


def probe(path):
    keys = [k for lo, hi in [(40, 65), (46, 72), (51, 79), (55, 84)]
            for k in range(lo, hi + 1) for _ in (55, 105)]
    waves = np.fromfile(path, dtype='<f4').reshape(len(keys), 48000)
    return [measure(wave.astype(float), k) for wave, k in zip(waves, keys)]


def originals():
    from takes import SOURCES, RATE, read, samples
    result = []
    for row in SOURCES:
        if int(row[2]):
            continue
        x = read(row)[:RATE*3]
        env = np.sqrt(np.mean(x[:len(x)//64*64].reshape(-1, 64)**2, axis=1))
        start = max(0, np.argmax(env > .095*env.max())*64 - samples(3))
        g = int(np.gcd(48000, RATE))
        result.append(measure(signal.resample_poly(x[start:start+RATE], 48000 // g, RATE // g), int(row[1])))
    return result


def report(name, rows):
    attack, motion = np.median(rows, axis=0)
    print(f'{name}  n={len(rows)}  median attack {attack:g} ms  harmonic variation {motion:.2f}%')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('path', nargs='?', type=Path, default=Path('target/voices.f32'))
    parser.add_argument('--originals', action='store_true')
    args = parser.parse_args()
    report(args.path, probe(args.path))
    if args.originals:
        report('isolated recordings', originals())
