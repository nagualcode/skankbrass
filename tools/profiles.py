"""Regenerate source tables from isolated CC0 notes. No recordings in the build."""
import argparse
from pathlib import Path
from urllib.parse import quote
from urllib.request import urlopen

import numpy as np
from scipy.io.wavfile import read

LIBRARIES = {
    'bones': ('VSCO-2-CE/440300901dfe9275fd84e0b7763af1f8443ae62e',
              'Brass/Tenor Trombone/sus/tenortbn_sus_{}_v{}_1.wav',
              'D#1 F1 A#1 D2 F2 C3 C#3 D#3 F3'),
    'tenor': ('VCSL/c1ea7bcc3c7309650ab0da9d15c9cd1fbc4a4c7e',
              'Aerophones/Reed Aerophones/Tenor Saxophone/Non-Vibrato/BrettTenor_NV_Main_{}_vl{}_rr1.wav',
              'C2 E2 G#2 C3 E3 G#3 C4 E4 G#4'),
    'lead': ('VSCO-2-CE/440300901dfe9275fd84e0b7763af1f8443ae62e',
             'Brass/Trumpet/sus/Sum_SHTrumpet_sus_{}_v{}_rr1.wav',
             'F2 A2 C3 D#3 G3 A#3 D4 F4 A4 C5'),
}
N = 40
H = np.arange(1, N+1)


def measure(file, note):
    sr, x = read(file)
    x = x[:sr].astype(float)
    if x.ndim == 2:
        x = x.mean(axis=1)
    f = 440 * 2**((note-69)/12)
    onset = np.argmax(abs(x) > .08 * max(abs(x)))
    x = x[onset:]

    def spectrum(start, end):
        y = x[int(start*sr):int(end*sr)]
        a = abs(np.fft.rfft(y*np.hanning(len(y)), sr))
        # Local search permits slight mistuning without admitting adjacent harmonics.
        hw = np.minimum(.42*f, 12 + .012*f*H)
        peaks = np.array([a[round(p-w):round(p+w)+1].max(initial=0)
                          for p, w in zip(f*H, hw)])
        return peaks / np.linalg.norm(peaks)
    return spectrum(0, .07), np.median([spectrum(t, t+.14) for t in (.12, .28, .45)], axis=0)


def sources(fetch):
    banks = {}
    for key, (repo, path, notes) in LIBRARIES.items():
        bank = {}
        for name in notes.split():
            midi = 24 + 12*int(name[-1]) + 'C D EF G A B'.index(name[0]) + ('#' in name)
            layers = []
            for v in ([2, 3] if key == 'tenor' else [1, 2, 3] if key == 'bones' else [1, 3]):
                remote = path.format(name, v)
                file = Path('reference', Path(remote).name)
                if fetch and not file.exists():
                    file.parent.mkdir(exist_ok=True)
                    with urlopen('https://raw.githubusercontent.com/sgossner/'+repo+'/'+quote(remote)) as r:
                        file.write_bytes(r.read())
                layers.append(measure(file, midi))
            soft = layers[0][1]
            loud = layers[-1][1]
            if len(layers) == 3:
                soft = .7*soft + .3*layers[1][1]
            bank[midi] = np.array([soft, loud, layers[-1][0]])
        banks[key] = bank
    return banks


def build(banks):
    tables = []
    phase = np.arange(512) * (2*np.pi/512)
    for seat, key in enumerate(['bones', 'tenor', 'tenor', 'lead']):
        bank = banks[key]
        notes = list(bank)
        # Common phases per seat keep interpolation coherent, even on attacks.
        modes = np.sin(H[:, None]*phase + (.16+.07*seat)*H[:, None]**1.68)
        for midi in range(36, 85):
            ref = midi - (4 if seat == 2 else 0)
            i = np.clip(np.searchsorted(notes, ref), 1, len(notes)-1)
            a, b = notes[i-1:i+1]
            t = np.clip((ref-a)/(b-a), 0, 1)
            amp = (1-t)*bank[a] + t*bank[b]
            freq = H * 440 * 2**((midi-69)/12)
            amp *= np.clip((12800-freq)/3200, 0, 1)
            wave = amp @ modes
            wave /= np.sqrt(np.mean(wave**2, axis=1, keepdims=True))
            assert abs(wave).max() < 8
            tables.append(np.rint(wave*4095).astype('<i2'))
    Path('src/profiles.bin').write_bytes(np.stack(tables).tobytes())


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--fetch', action='store_true')
    build(sources(parser.parse_args().fetch))
