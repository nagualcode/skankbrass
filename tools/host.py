"""Exercise the compiled VST3 with MIDI, independent of our Rust renderer."""
import sys
import mido
import numpy as np
from pedalboard import load_plugin

instrument = load_plugin(sys.argv[1])
assert instrument.is_instrument
notes = (55, 59, 62, 65)
events = [mido.Message('note_on', note=n, velocity=112, time=.1) for n in notes]
mod = mido.Message('control_change', control=1, value=70, time=.35)
events += [mido.Message('note_off', note=n, time=.65) for n in notes]
for rate in (44100, 48000, 96000):
    reference = None
    for size in (32, 64, 127, 512, 1024, 2048):
        x = instrument(events, duration=3., sample_rate=rate, num_channels=2, buffer_size=size)
        assert np.isfinite(x).all() and np.max(abs(x)) < 1
        assert x[:, rate//5:rate//2].std() > .03
        assert not x[:, -rate//2:].any()
        assert not x[:, :rate//12].any()
        if reference is None:
            reference = x
        d = abs(x-reference).max()
        print(rate, size, 'peak', abs(x).max(), 'difference', d, flush=True)
        assert d < 1e-5
        # VST3 hosts can translate CCs into automation at block boundaries.
        modulated = instrument(events[:4]+[mod]+events[4:], duration=3., sample_rate=rate,
                               num_channels=2, buffer_size=size)
        changed = np.flatnonzero(abs(modulated[0]-x[0]) > 1e-5)
        assert len(changed) > rate//8 and np.isfinite(modulated).all()
        print('CC1 onset offset', int(changed[0]) - round(.35*rate))
        assert abs(changed[0] - round(.35*rate)) <= size+3
