"""Rebuild the embedded 44.1 kHz CC0 acoustic bank from individual recordings."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from urllib.parse import quote
from urllib.request import urlopen

import numpy as np
from scipy import signal
from scipy.io import wavfile

REPOS = {
    'bones': 'sgossner/VSCO-2-CE/440300901dfe9275fd84e0b7763af1f8443ae62e',
    'tenor': 'sgossner/VCSL/c1ea7bcc3c7309650ab0da9d15c9cd1fbc4a4c7e',
    'alto': 'sfzinstruments/karoryfer.weresax/a4d756b21d2a573aca0d840cce7e71ba5effd4c6',
}
SOURCES = [row.split('\t') for row in Path('tools/takes.tsv').read_text().splitlines() if row.strip()]
RATE = 44100
SCALE = 3072.0


def remote_files(row):
    lib, remote = row[4], row[5]
    files = [(lib, remote)]
    if lib == 'alto' and '_dnm.wav' in remote:
        files.append((lib, remote.replace('_dnm.wav', '_cnd.wav')))
    return files


def fetch_one(item):
    lib, remote = item
    path = Path('reference', Path(remote).name)
    if not path.exists():
        url = f'https://raw.githubusercontent.com/{REPOS[lib]}/{quote(remote)}'
        with urlopen(url, timeout=60) as r:
            data = r.read()
        assert data[:4] == b'RIFF', path
        path.write_bytes(data)


def read_wav(name):
    path = Path('reference', Path(name).name)
    sr, x = wavfile.read(path)
    if x.dtype == np.int16:
        x = x.astype(np.float64) / 32768.0
    elif x.dtype == np.int32:
        x = x.astype(np.float64) / 2147483648.0
    elif x.dtype == np.uint8:
        x = (x.astype(np.float64) - 128.0) / 128.0
    else:
        x = x.astype(np.float64)
    if x.ndim > 1:
        x = x.mean(axis=1)
    if sr != RATE:
        g = np.gcd(RATE, sr)
        x = signal.resample_poly(x, RATE // g, sr // g)
    return x


def read(row):
    short = int(row[2])
    lib, remote = row[4], row[5]
    x = read_wav(remote)
    if lib == 'alto' and '_dnm.wav' in remote:
        cnd = read_wav(remote.replace('_dnm.wav', '_cnd.wav'))
        n = min(len(x), len(cnd))
        x, cnd = x[:n], cnd[:n]
        # Phase-align condenser mic to close dynamic mic before summing.
        probe = min(n, RATE)
        max_lag = 48
        lags = np.arange(-max_lag, max_lag + 1)
        corrs = [
            float(np.dot(x[max_lag:probe - max_lag], cnd[max_lag + lag:probe - max_lag + lag]))
            for lag in lags
        ]
        lag = int(lags[int(np.argmax(corrs))])
        if lag > 0:
            cnd = np.pad(cnd[lag:], (0, lag))
        elif lag < 0:
            cnd = np.pad(cnd[:lag], (-lag, 0))
        # Match mic RMS so blend weight is acoustic balance, not preamp gain.
        rx, rc = rms(x[:probe]), rms(cnd[:probe])
        if rc > 1e-9:
            cnd = cnd * (rx / rc)
        w_cnd = 0.12 if short else 0.28
        x = (1.0 - w_cnd) * x + w_cnd * cnd
    return x


def rms(x):
    return float(np.sqrt(np.mean(x * x) + 1e-18))


def samples(ms):
    return round(RATE * ms / 1000.0)


def pitch_error(y, f):
    """Estimate tuning in cents from the autocorrelation peak near one period."""
    k = RATE / f
    lo, hi = int(0.92 * k), int(1.08 * k) + 2
    ref = y[:-hi]
    cor = signal.correlate(y, ref, mode='valid', method='fft')
    energy = np.r_[0.0, np.cumsum(y * y)]
    cor /= np.sqrt(np.maximum(1e-18, energy[len(ref):] - energy[:-len(ref)]))
    n = lo + int(np.argmax(cor[lo:hi]))
    denom = cor[n - 1] + cor[n + 1] - 2.0 * cor[n]
    d = 0.5 * (cor[n - 1] - cor[n + 1]) / denom if abs(denom) > 1e-12 else 0.0
    d = float(np.clip(d, -0.5, 0.5))
    return 1200.0 * np.log2(k / (n + d))


def prepare(row):
    seat, key, short, layer = map(int, row[:4])
    x = read(row)[:RATE * 3]
    # Causal 2nd-order bandpass: strip sub-rumble while preserving full brass air up to 16.8 kHz.
    x = signal.sosfilt(signal.butter(2, [45, 16800], 'bandpass', fs=RATE, output='sos'), x)
    # Trim leading silence tight to the acoustic onset.
    hop = 64
    env = np.sqrt(np.mean(x[:len(x) // hop * hop].reshape(-1, hop) ** 2, axis=1))
    start = max(0, int(np.argmax(env > 0.085 * env.max())) * hop - samples(2.5))
    dur_ms = 260 if short else 960
    x = x[start:start + samples(dur_ms)]
    if len(x) < samples(dur_ms):
        x = np.pad(x, (0, samples(dur_ms) - len(x)))

    # Only gently level slow orchestral swells in the sustain body (after 110 ms),
    # leaving the natural acoustic tongue attack completely uncompressed.
    if not short:
        win = samples(110)
        level = np.sqrt(np.maximum(0.0, signal.fftconvolve(x * x, np.ones(win) / win, 'same')))
        ref_lvl = float(np.percentile(level[samples(150):], 70))
        gain = (ref_lvl / np.maximum(level, ref_lvl * 0.35)) ** 0.55
        gain = np.clip(gain, 0.55, 2.2)
        # Keep first 90 ms 100% untouched, ramp leveling in smoothly over 90..170 ms.
        ramp = np.ones_like(gain)
        a0, a1 = samples(90), samples(170)
        ramp[:a0] = 0.0
        ramp[a0:a1] = np.linspace(0.0, 1.0, a1 - a0)
        x = x * (1.0 + ramp * (gain - 1.0))

    f = 440.0 * 2.0 ** ((key - 69) / 12.0)
    body = x[samples(28):samples(115)] if short else x[samples(110):samples(430)]
    cents = pitch_error(body, f)
    assert abs(cents) < 85, (row, cents)
    # Re-centre each take to exact concert pitch while preserving internal vibrato & inflection.
    x = signal.resample(x, round(len(x) * 2.0 ** (cents / 1200.0)))
    # Normalize against steady body energy (not peak) so punchy attacks keep full crest.
    norm_seg = x[samples(12):samples(110)] if short else x[samples(135):samples(480)]
    x /= rms(norm_seg)
    # Short 1.5 ms de-click fade at frame 0.
    n_fade = samples(1.5)
    x[:n_fade] *= np.linspace(0.0, 1.0, n_fade)
    return x, cents


def align(needle, haystack):
    """Offset of best normalized correlation, independent of recording gain."""
    dots = signal.correlate(haystack, needle, mode='valid', method='fft')
    e = np.r_[0.0, np.cumsum(haystack ** 2)]
    denom = np.sqrt(np.maximum(1e-18, (e[len(needle):] - e[:-len(needle)]) * np.sum(needle ** 2)))
    return int(np.argmax(dots / denom))


def splice(x, attack, semitones, key):
    """Join a recorded tongued brass attack to a phase-matched body of the held take."""
    a = signal.resample(attack, round(len(attack) * 2.0 ** (-semitones / 12.0)))
    left, right = samples(52), samples(92)
    pos = samples(115) + align(a[left:right], x[samples(115):samples(260)])
    # Match join energy gently so the splice has no amplitude step while keeping attack punch.
    ratio = np.clip(rms(x[pos:pos + (right - left)]) / rms(a[left:right]), 0.72, 1.38)
    a = a * ratio
    t = 0.5 - 0.5 * np.cos(np.linspace(0.0, np.pi, right - left))
    join = (1.0 - t) * a[left:right] + t * x[pos:pos + len(t)]
    out = np.concatenate((a[:left], join, x[pos + len(t):]))
    # Re-center tuning over the post-splice steady body (104-500 ms) so every note is dead in tune.
    f = 440.0 * 2.0 ** ((key - 69) / 12.0)
    c = pitch_error(out[samples(104):min(len(out), samples(500))], f)
    if abs(c) < 40.0:
        out = signal.resample(out, round(len(out) * 2.0 ** (c / 1200.0)))
    out[:samples(1.5)] *= np.linspace(0.0, 1.0, samples(1.5))
    return out


def loop(x):
    """Bake a 72 ms raised-cosine phase-matched loop seam into the end of a sustain."""
    n = samples(72)
    lo = samples(290)
    hi = min(len(x) - n - samples(120), samples(600))
    pos = lo + align(x[-n:], x[lo:hi])
    t = 0.5 - 0.5 * np.cos(np.linspace(0.0, np.pi, n))
    x[-n:] = x[-n:] * (1.0 - t) + x[pos:pos + n] * t
    return pos + n


def build():
    prepared = [prepare(row) for row in SOURCES]
    waves = [w for w, _ in prepared]
    max_cents = max(abs(c) for _, c in prepared)
    meta = [tuple(map(int, row[:4])) for row in SOURCES]
    data = bytearray()
    index = [
        '// Generated by tools/takes.py (44.1 kHz mono 16-bit CC0 bank).',
        'use super::Take;',
        '#[rustfmt::skip]',
        'pub(super) const BANK: &[Take] = &[',
    ]
    max_peak = 0.0
    for i, (seat, key, short, layer) in enumerate(meta):
        if short:
            # 2 dynamic layers on short takes for seats 0, 1, 3; seat 2 short is forte chop.
            force = {0: (layer - 1) / 1.0, 1: (layer - 1) / 1.0, 2: float(layer == 2), 3: (layer - 1) / 1.0}[seat]
        else:
            force = {0: (layer - 1) / 2.0, 1: float(layer - 2), 2: float(layer - 1), 3: (layer - 1) / 2.0}[seat]
        variants = [waves[i].copy()]
        if not short and seat in (0, 3):
            # Splice both recorded tongued attacks onto each sustain dynamic layer.
            target_short_layer = 1 if layer == 1 else 2
            candidates = [
                (abs(key - k), abs(l - target_short_layer), j)
                for j, (s, k, st, l) in enumerate(meta)
                if s == seat and st
            ]
            _, _, match = min(candidates)
            variants = [
                splice(waves[i], waves[j], key - meta[j][1], key)
                for _, _, j in candidates
                if meta[j] == meta[match]
            ]
            assert len(variants) == 2, (i, meta[i], len(variants))
            if i % 2:
                variants.reverse()
        for x in variants:
            if short:
                # Natural crisp staccato fade-out so short takes hit exact digital zero at the end.
                fade = samples(45) if seat == 2 else samples(32)
                x[-fade:] *= np.linspace(1.0, 0.0, fade)
                x[0] = 0.0
                x[-1] = 0.0
                restart = 0
            else:
                restart = loop(x)
            first = len(data) // 2
            scaled = x * SCALE
            max_peak = max(max_peak, float(np.max(np.abs(scaled))))
            # Transparent safety ceiling well above normal musical crests (> +20 dB over RMS).
            over = np.abs(scaled) > 30000.0
            if np.any(over):
                scaled[over] = np.sign(scaled[over]) * (30000.0 + 2500.0 * np.tanh((np.abs(scaled[over]) - 30000.0) / 2500.0))
            pcm = np.rint(scaled)
            assert np.max(np.abs(pcm)) < 32768, (i, np.max(np.abs(pcm)))
            data.extend(pcm.astype('<i2').tobytes())
            index.append(f'    Take::new({seat}, {key}, {force:.1f}, {first}, {len(x)}, {restart}),')
    Path('src/takes.pcm').write_bytes(data)
    Path('src/bank.rs').write_text('\n'.join(index + ['];', '']))
    print(f'Built {len(index) - 4} takes -> src/takes.pcm ({len(data) / 1e6:.2f} MB @ {RATE} Hz), max pitch shift={max_cents:.1f}c, max raw peak={max_peak:.0f}/32767')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--fetch', action='store_true')
    if parser.parse_args().fetch:
        Path('reference').mkdir(exist_ok=True)
        items = []
        seen = set()
        for row in SOURCES:
            for item in remote_files(row):
                if item not in seen:
                    seen.add(item)
                    items.append(item)
        print(f'Fetching {len(items)} CC0 recordings into reference/...')
        with ThreadPoolExecutor(8) as pool:
            list(pool.map(fetch_one, items))
    build()
