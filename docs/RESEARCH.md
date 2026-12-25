# Four chairs on a small stage

Engineering notes, 2026-12-25. These are the boundaries of the first model. There has been no blind listening test against a Jamaican horn section.

## Evidence and choices

- **[ART]** Manuel Planton, [Physical Modeling konischer Holzblasinstrumente](https://github.com/mplanton/pm_sax/blob/master/Seminararbeit_Manuel_Planton.pdf), IEM Graz, 2020, in particular pp. 26–27. Coupling a cylindrical reed model to a cone can give unstable attacks. The discussion suggests combining physical playability with spectral synthesis. This informed the choice of a forced oscillator with a bounded return path.
- **[ART]** P.-A. Grumiaux, R. Michon, E. Gallego Arias and P. Jouvelot, [Impulse-Response and CAD-Model-Based Physical Modeling in Faust](https://github.com/grame-cncm/faust/blob/master-dev/tools/physicalModeling/ir2dsp/lacPaper2017.pdf), LAC 2017. Their modal analysis uses spectral peaks and decay times from impulse responses. Our isolated notes include a player, microphone and room. We use the peaks as voicing targets only. They cannot identify a bare tube impedance or modal T60.
- **[TECH]** Studied the two-way pressure interaction and stability comments in [Faust physmodels.lib](https://github.com/grame-cncm/faustlibraries/blob/master/physmodels.lib), and the lip displacement and reed scattering examples in STK [Brass](https://github.com/thestk/stk/blob/master/include/Brass.h) and [Saxofony](https://github.com/thestk/stk/blob/master/include/Saxofony.h). These are conceptual references. No STK or Faust source is linked.
- **[LIMIT]** STK's header notes point to the Stanford waveguide patent family. Access to Google Patents, the Stanford PASP site and YouTube was denied by the build network. No patent claims, performance videos or commercial recordings were analysed. No patent clearance is implied.

## From an isolated note to a playable driver

**[MEASURED]** 69 sustained note files were inspected by FFT, including 31 tenor trombone, 20 trumpet and 18 tenor sax files. Both collections are CC0. [VSCO 2 CE](https://github.com/sgossner/VSCO-2-CE) provided tenor trombone and trumpet, [VCSL](https://github.com/sgossner/VCSL) provided the Brett tenor non-vibrato layers. The libraries label concert middle C as C3. We verified this against the first harmonic near 262 Hz. The strongest peak can be an overtone. The loud trumpet C3 peaked near 1311 Hz in our 200–550 ms window.

**[DESIGN]** The fit uses 65 of those notes, excluding four very low trombone files. Run `python3 tools/profiles.py --fetch` with NumPy and SciPy to rebuild the 602112-byte bank from the pinned source revisions. Recordings stay under ignored `reference/`. After a threshold onset, collect the first 40 harmonic peaks in a 70 ms window and three later 140 ms Hann windows. Use the loud attack and two steady profiles, interpolate over the keyboard, taper the top partials, assign coherent synthetic phases, normalize each cycle and quantize. No PCM phrases or sampled attacks play back. No neural weights, inference service or DDSP training were used.

**[INFER]** The alto uses a tenor profile from four semitones below the desired pitch with a different phase law, air filter, propagation losses and player. That shift raises its spectral envelope. It needs real alto measurements. Only the harmonic magnitudes are grounded in instrument recordings.

**[DESIGN]** The periodic driver is pressure- and velocity-dependent. A damped spring responds to mouth pressure less reflected pressure. Aperture closes for reeds and opens for brass. A regularized square-root flow term couples it to the driver. A fractional delay line runs for one pitch period less the low-frequency group delay of the one-pole bell return. Aperture changes the reflected fraction from 0.56 to 0.31. A high-pass stage removes the steady pressure. The rendered pitch comes from the driver, so this model cannot spontaneously overblow. It does not solve each tone hole, valve, mouthpiece or slide geometry. The room is a four-line damped feedback delay network. Soft limiting follows stereo placement.

**[DESIGN]** A 6 ms collection window precedes the first onset. The arranger searches noncrossing concert pitches in four ranges. Costs include motion since the last voicing, spacing, bass and lead preference. A single pressed class can be doubled, and more than four classes are reduced before search. A player's slight lateness, tongue, lip scoop, detuning, pitch drift, pressure and vibrato vary independently. Style choices reflect a musical interpretation of ensemble accents, falls and unison answers. They were not estimated from record stems.

## Bench, Linux x86-64

- 12 Rust checks passed with the real-time allocator active, including a deliberate allocation as a negative control. All 4095 nonempty pitch-class sets were checked in both Smart and Open. Individual test pitches across the four ranges stayed within the 5-cent tolerance with scoop and looseness off. The separate screenshot test passed at eight sizes.
- The VST3 passed pluginval 1.0.4 at strictness 10, first without the GUI and then including editor creation and automation under Xvfb. Pedalboard rendered the same note events at 44.1, 48 and 96 kHz, each with 32, 64, 127, 512, 1024 and 2048 frames. Within each rate the outputs matched sample for sample, including the release to zero. Adding CC1 changed the result across block sizes. In this host path CC1 took effect at the block start, up to 1099 samples early at 44.1 kHz. Use 64 or 128 frames for playing. See `tools/host.py`.
- The 48 kHz default exercise peaked at −5.3 dBFS, RMS −20.8 dBFS, mono loss 0.6 dB, energy above 10 kHz −36.4 dB relative to total. 157 channel differences exceeded six global standard deviations, max 0.078. This detector also flags intentional attacks. No buffer-size dependency was found in the note-only test. Listening is still needed. All five patches ended at exact digital silence, peaks −6.7 to −3.9 dBFS.
- A 12 s sustained five-key input initially measured 15× real time in the offline renderer. Stopping the attack blend below 1e-9 avoids subnormals outside the host guard. The benchmark then ran 66–90× real time (1.1–1.5% of one core), idle over 6500×. The 24-bit exercise WAV remained byte-identical. These are cloud CPU wall times, not Mac or DAW measurements.

## Roadmap

1. Record a dry quartet across velocities, short releases, scoops and legato. Fit the alto separately. Compare randomized takes in mono as well as stereo.
2. Measure player timing and spectral envelopes against an authorized ska or reggae session. Separate mic colour from source colour before attempting a learned residual.
3. Test native host editor resizing, project recall and automation on Apple Silicon. Check expressive MIDI timing in multiple hosts.
