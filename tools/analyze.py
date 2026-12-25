"""Measure a stereo render. A large difference is a candidate, not proof of a click."""
import sys
from scipy.io.wavfile import read
import numpy as np

def db(v):
    return 20*np.log10(max(1e-12, v))

def rms(v):
    return np.sqrt(np.mean(v**2))

for path in sys.argv[1:]:
    sr, x = read(path)
    if x.dtype.kind == 'i':
        x = x.astype(float)/(np.iinfo(x.dtype).max+1)
    assert x.shape[1] == 2 and np.isfinite(x).all()
    peak = np.max(abs(x))
    assert .05 < peak < 1 and not x[-sr//10:].any()
    f = np.fft.rfftfreq(len(x), d=1/sr)
    power = np.sum(abs(np.fft.rfft(x,axis=0))**2,axis=1)
    hf = db(np.sqrt(power[f>10000].sum()/power.sum()))
    d = np.diff(x,axis=0)
    impulses = np.sum(abs(d)>6*d.std())
    print(f'{path} {sr} Hz, {len(x)/sr:.2f} s, peak {db(peak):.1f}, RMS {db(rms(x)):.1f} dBFS, '
          f'mono {db(rms(x.mean(axis=1))/rms(x)):.1f} dB, >10 kHz {hf:.1f} dBr, '
          f'centroid {f@power/power.sum():.0f} Hz, >6 sigma {impulses}, max delta {abs(d).max():.3f}')
