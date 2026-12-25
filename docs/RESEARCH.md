# Four chairs on a small stage

## 0.3 · Skatalites stem study, nonlinear brassiness, and the Studio One bus

Version 0.2 still sounded dark, boxy, and synthetic next to real Jamaican horn sections. To diagnose the gap objectively rather than by guesswork, we separated five authentic Skatalites recordings (four 1964 Studio 17 tracks from Internet Archive *The Skatalites and Friends at Randy's* — *Malcolm X*, *Ska Beat*, *Blow Roland Blow*, *Rico's Farewell* — plus a live *Guns of Navarone* recording from SoundCloud) using Demucs `htdemucs_6s` (`other + vocals` isolated horn stems). Copyrighted recordings were kept strictly offline for acoustic analysis and target calibration; none are bundled in the repository or binary.

**[MEASURED]** Comparing active horn segments (80 Hz–12 kHz) revealed why 0.2 missed the mark:

| Acoustic metric (active horn segments) | Skatalites 5-stem avg (range) | 0.2 (`Studio One Take`) | 0.3 (`Studio One Take`) | 0.3 (`One Mic`) |
|---|---:|---:|---:|---:|
| Spectral centroid | 1540 Hz (1016–2159) | 787 Hz | **1443 Hz** | **1580 Hz** |
| 85% spectral rolloff | 2900 Hz (1884–4167) | 1242 Hz | **2496 Hz** | **2801 Hz** |
| Crest factor (p99.5 / RMS) | 10.2 dB (9.2–11.5) | 8.8 dB | **9.5 dB** | **9.5 dB** |
| 250–400 Hz (low-mid mud) | −12.2 dB | −4.9 dB (+7.3) | **−10.4 dB (+1.8)** | **−11.3 dB (+0.9)** |
| 2.5–4.0 kHz (horn bite) | −8.8 dB | −17.5 dB (−8.6) | **−9.1 dB (−0.2)** | **−7.9 dB (+1.0)** |
| 4.0–6.3 kHz (brass flare) | −14.5 dB | −26.2 dB (−11.6) | **−16.4 dB (−1.8)** | **−16.1 dB (−1.6)** |
| 6.3–10.0 kHz (ribbon air) | −26.0 dB | −32.1 dB (−6.1) | **−26.5 dB (−0.6)** | **−25.3 dB (+0.7)** |
| RMS error vs Skatalites avg (160 Hz–10 kHz) | 0.0 dB (tracks: 1.6–5.9) | 5.9 dB | **1.4 dB** | **1.5 dB** |

Five root causes were isolated and replaced in 0.3:

1. **Removed double-resonated bore comb filtering (`src/voice.rs`)**: 0.2 fed already-radiated recordings into a pitch-period feedback delay (`bore`) whose linear delay mismatched each take's internal pitch movement, creating hollow comb notches and stripping high frequencies.
2. **Upgraded to a 100% CC0 1.0, 44.1 kHz jazz-appropriate bank (`tools/takes.py`, `docs/SAMPLES.md`)**: Replaced the orchestral symphonic trombone and conservatory CC BY alto sax with a **1950s Olds Super jazz trombone** (`VSCO-2-CE/Brass/OldTrombone`), phase-aligned **dynamic + condenser close-miked alto sax** (`karoryfer.weresax`, giving all four chairs dedicated short Chop takes), Brett tenor sax (`VCSL`), and VSCO-2-CE trumpet adding the bright **`susvib v2`** top layer. Raised bank rate from 32 kHz (11.4 kHz cutoff) to **44.1 kHz** (16.8 kHz cutoff, `347` takes, `19.15 MB`), preserved uncompressed attack transients, re-centred brass tuning after attack splicing, and upgraded runtime playback (`src/acoustic.rs`) to **4-point Catmull–Rom Cubic Hermite interpolation**.
3. **Physical nonlinear brass wave-steepening & reed excitation (`src/voice.rs`)**:
   - **[ART]** Brass (*Trombone*, *Trumpet*) uses a band-limited pressure-driven shock-wave steepening model ($p + \beta\,\frac{d(p^2)}{dt}$ + cubic edge, following Hirschberg, Gilbert, Msallam & Wijnands, *JASA* 1996, and Menguy & Gilbert, *Acustica* 2000) radiated through a bell high-pass filter (`760 Hz` / `1450 Hz`), generating coherent upper *cuivré* harmonics proportional to blowing pressure without aliasing.
   - **[ART]** Saxophones (*Tenor*, *Alto*) use slope-normalized asymmetric single-reed lay clipping (pure even + odd harmonic residual with zero fundamental shift, informed by Benade 1976 and Dalmont reed acoustics) plus optional vocal-tract growl flutter at high `Heat` / mod wheel and breath-coupled air turbulence.
   - Per-seat zero-allocation biquads apply empirical acoustic chest/formant/flare calibration derived from the five Skatalites horn stems.
4. **Expressive Jamaican phrasing (`src/voice.rs`, `src/dsp.rs`)**: Added slurred legato detection (skipping tongued transients and gliding pitch with trombone slide / sax key / trumpet lip time constants), subtle sustained *fp* breath bloom, delayed asymmetric jaw/diaphragm vibrato, and **duration-gated fall-offs** (short 16th-note stabs release cleanly even at high `Fall`, while held phrase endings rip downward authentically).
5. **Studio One analog bus & Kingston live room (`src/dsp.rs`)**: Summed all four chairs through a stereo-linked optical bus compressor, asymmetric tube/tape intermodulation stage, 165 Hz chest / 305 Hz boxiness console EQ, and `Air`-controlled vintage ribbon-mic top rolloff (8.0–11.6 kHz), feeding a diffused room with 6 stereo early reflections, 2 cascaded Schroeder allpasses, and an 8-line Householder FDN with low/high damping.

### 0.3 verification measurements (Linux x86-64)

- **[MEASURED]** Isolated voice probe (`tools/articulation.py --originals`, `n=224` plugin voices vs `n=138` raw sustained sources): median attack **24 ms** (sources **29 ms**), harmonic variation **5.49%** (sources **5.39%**).
- **[MEASURED]** All six 48 kHz renders (`tools/analyze.py`) ended in exact digital silence and peaked between **−5.6 and −3.1 dBFS**. `Studio One Take` measured −21.0 dBFS RMS, **−0.3 dB** mono loss, centroid 1440 Hz, >10 kHz −38.5 dBr; `One Mic` measured **0.0 dB** mono loss (bit-for-bit `L == R` through sustain and release). Offline CPU benchmark: **51–58× real time** (`1.7–1.9%` of one core) on sustained 5-key chords, **>9000×** idle.
- **[MEASURED]** All **18 Rust tests** passed under `--features rt-paranoid` (zero audio-thread heap allocations, tuning within `< 5 cents` across all chairs, all 4095 chord masks, legato smoothness, duration-gated falls, exact mono, silence tail).
- **[MEASURED]** The Linux VST3 (`tools/host.py` under Pedalboard) was sample-identical (`difference 0.0`) across all six buffer sizes (`32, 64, 127, 512, 1024, 2048`) at **44.1, 48, and 96 kHz**, with consistent peaks (`0.618`–`0.621`) and verified CC1 modulation.

## 0.2 · Preserving the attack

The first version repeated a single synthetic cycle at each pitch and dynamic. Its onset was abrupt and the balance of the harmonics barely moved after the attack. Here the exciter is an actual isolated wind recording, followed by a pressure-dependent spectral tilt, a damped lip or reed, a fractional bore return and a shared room. The resonator is driven by recorded audio that already includes the radiating instrument. This hybrid is an approximation, without a learned model or any extracted musical phrases.

**[MEASURED]** We compared the original MIDI exercise in both versions and checked isolated output against individual notes from [the source libraries](SAMPLES.md). The reference set includes 103 sustained takes and 90 short takes. It contains no Jamaican ensemble session. We could not access the requested YouTube search or compare a Skatalites recording. The emphasis, timing and voicings are design choices.

**[DESIGN]** After onset detection, each take is pitch-centred by autocorrelation and resampling. We keep the player’s pitch movement within the note. Recordings are filtered and levelled before quantization. Sustained trumpet and trombone notes start with one of two actual staccato takes. The best correlated region of the sustained note joins the attack over 58–100 ms. A 72 ms raised-cosine crossfade closes each sustain loop. On a repeated key, the brass can alternate tongued attacks at the same dynamic and the saxes can switch to a nearby fingering. Chop uses short takes except for alto, where a shortened gate shapes the sustained recording. Releases are modelled. Long holds can still reveal the loop. The One Mic preset sums both players and room to mono. It does not model a specific microphone.

### Attack and sustain measurements

| Median across notes | 0.1 | 0.2 | Source recordings |
|---|---:|---:|---:|
| Notes measured | 224 | 224 | 103 |
| Time to 70% of early level | 7 ms | 25 ms | 31 ms |
| Variation in harmonic balance | 0.33% | 5.65% | 5.54% |

We tested every playable key per chair at velocities 55 and 105, 48 kHz, Heat 62%, Air, Loose and Scoop off, with no room or chord collection. The reference column uses the original sustained takes once each, trimmed near onset, with no retuning or dynamic levelling. The key and dynamic distributions differ. These are calibration sources, so agreement is an in-sample check. The figures cannot measure perceived realism or ensemble phrasing.

The attack measure uses 1 ms RMS windows smoothed over 8 ms. The threshold is 70% of the mean from 100 to 300 ms. For each of fifteen 50 ms Hann frames from 250 to 1000 ms, we measure up to twelve harmonic bands, normalize their amplitude vector and compute the RMS distance from its temporal mean, expressed as a percentage of a unit vector. These measurements exclude the host latency and player delays.

The bank is already embedded. To rebuild it with Python, NumPy, SciPy and FFmpeg, or reproduce the current measurements, run from the repository root.

```sh
# Optional, downloads the individual sources to ignored reference/ and rebuilds the bank
python3 tools/takes.py --fetch
cargo test --release --lib --locked --no-default-features --features rt-paranoid export_voices -- --ignored
python3 tools/articulation.py --originals
```

Omit `--originals` to measure the plug-in voices without the source files. The six 48 kHz exercise renders ended in exact silence and peaked between −4.6 and −3.3 dBFS. The default measured −19.5 dBFS RMS. Summing it to mono cost 0.7 dB. The One Mic channels matched exactly, including the tail. A held chord ran 55–86 times faster than real time in the Linux offline bench.

Sixteen Rust tests passed with the real-time allocation checker. Tests include the two brass attacks, fractional loop boundaries, long mono notes and 4095 nonempty chord masks. The separate screenshot run covered eight sizes. The Linux VST3 passed pluginval at strictness 10 with the editor. Under Pedalboard, note events were sample-identical across six buffer sizes at each of 44.1, 48 and 96 kHz. CC1 still follows host block boundaries here and could arrive up to 1099 samples early at 44.1 kHz.

## 0.1 · Original design and validation

The following sections describe the [original periodic model](https://github.com/nagualcode/skankbrass/tree/7388b9f747c450df98f116d7c379dabd8e01a4c6), kept here for comparison.

### Evidence and choices

- **[ART]** Manuel Planton, [Physical Modeling konischer Holzblasinstrumente](https://github.com/mplanton/pm_sax/blob/master/Seminararbeit_Manuel_Planton.pdf), IEM Graz, 2020, in particular pp. 26–27. Coupling a cylindrical reed model to a cone can give unstable attacks. The discussion suggests combining physical playability with spectral synthesis. This informed the choice of a forced oscillator with a bounded return path.
- **[ART]** P.-A. Grumiaux, R. Michon, E. Gallego Arias and P. Jouvelot, [Impulse-Response and CAD-Model-Based Physical Modeling in Faust](https://github.com/grame-cncm/faust/blob/master-dev/tools/physicalModeling/ir2dsp/lacPaper2017.pdf), LAC 2017. Their modal analysis uses spectral peaks and decay times from impulse responses. Our isolated notes include a player, microphone and room. We use the peaks as voicing targets only. They cannot identify a bare tube impedance or modal T60.
- **[TECH]** Studied the two-way pressure interaction and stability comments in [Faust physmodels.lib](https://github.com/grame-cncm/faustlibraries/blob/master/physmodels.lib), and the lip displacement and reed scattering examples in STK [Brass](https://github.com/thestk/stk/blob/master/include/Brass.h) and [Saxofony](https://github.com/thestk/stk/blob/master/include/Saxofony.h). These are conceptual references. No STK or Faust source is linked.
- **[VIDEO TRANSCRIPT]** Julius O. Smith, [Sound synthesis based on physical models](https://www.cirmmt.org/en/events/distinguished-lectures/Smith), via [CIRMMT lecture captions](https://github.com/GameCult/AquaSynth/blob/HEAD/research/physical-voice-modeling/talks/transcripts/julius-smith-cirmmt-physical-modeling.vtt). Around 38:38 Smith explains loss of highs at the returning bell wave and nonlinear reed reflection. At 41:34 he describes keyboard, mouth pressure and wheel as separate controls for tenor sax. Here velocity substitutes for initial pressure, CC2/11 adjusts the sustained drive and the wheel adds vibrato.
- **[PATENT REFERENCES]** The [WolfSound bibliography](https://github.com/JanWilczek/wolf-sound-blog/blob/HEAD/_posts/podcast/2026-11-08-julius-smith.md) and [wind-model prior art survey](https://github.com/luis314159/cantus-daw/blob/HEAD/research/instruments-next/winds-design.md) identify Smith’s US 4,984,276 on waveguide networks, US 5,212,334 on closed waveguides and US 5,248,844 on tone synthesis. Our reduced bore represents a round trip with one delay. Google Patents, Stanford PASP and YouTube were blocked. The survey was secondary, with no direct review of patent claims, performance footage or commercial recordings. No patent clearance is implied.

### From an isolated note to a playable driver

**[MEASURED]** 69 sustained note files were inspected by FFT, including 31 tenor trombone, 20 trumpet and 18 tenor sax files. Both collections are CC0. [VSCO 2 CE](https://github.com/sgossner/VSCO-2-CE) provided tenor trombone and trumpet, [VCSL](https://github.com/sgossner/VCSL) provided the Brett tenor non-vibrato layers. The libraries label concert middle C as C3. We verified this against the first harmonic near 262 Hz. The strongest peak can be an overtone. The loud trumpet C3 peaked near 1311 Hz in our 200–550 ms window.

**[DESIGN]** The fit uses 65 of those notes, excluding four very low trombone files. In the 0.1 checkout, run `python3 tools/profiles.py --fetch` with NumPy and SciPy to rebuild the 602112-byte bank from the pinned source revisions. Recordings stay under ignored `reference/`. After a threshold onset, collect the first 40 harmonic peaks in a 70 ms window and three later 140 ms Hann windows. Use the loud attack and two steady profiles, interpolate over the keyboard, taper the top partials, assign coherent synthetic phases, normalize each cycle and quantize. No PCM phrases or sampled attacks play back. No neural weights, inference service or DDSP training were used.

**[INFER]** The alto uses a tenor profile from four semitones below the desired pitch with a different phase law, air filter, propagation losses and player. That shift raises its spectral envelope. It needs real alto measurements. Only the harmonic magnitudes are grounded in instrument recordings.

**[DESIGN]** The periodic driver is pressure- and velocity-dependent. A damped spring responds to mouth pressure less reflected pressure. Aperture closes for reeds and opens for brass. A regularized square-root flow term couples it to the driver. A fractional delay line runs for one pitch period less the low-frequency group delay of the one-pole bell return. Aperture changes the reflected fraction from 0.56 to 0.31. A high-pass stage removes the steady pressure. The rendered pitch comes from the driver, so this model cannot spontaneously overblow. It does not solve each tone hole, valve, mouthpiece or slide geometry. The room is a four-line damped feedback delay network. Soft limiting follows stereo placement.

**[DESIGN]** A 6 ms collection window precedes the first onset. The arranger searches noncrossing concert pitches in four ranges. Costs include motion since the last voicing, spacing, bass and lead preference. A single pressed class can be doubled, and more than four classes are reduced before search. A player's slight lateness, tongue, lip scoop, detuning, pitch drift, pressure and vibrato vary independently. Style choices reflect a musical interpretation of ensemble accents, falls and unison answers. They were not estimated from record stems.

### Bench, Linux x86-64

- 12 Rust checks passed with the real-time allocator active, including a deliberate allocation as a negative control. All 4095 nonempty pitch-class sets were checked in both Smart and Open. Individual test pitches across the four ranges stayed within the 5-cent tolerance with scoop and looseness off. The separate screenshot test passed at eight sizes.
- The VST3 passed pluginval 1.0.4 at strictness 10, first without the GUI and then including editor creation and automation under Xvfb. Pedalboard rendered the same note events at 44.1, 48 and 96 kHz, each with 32, 64, 127, 512, 1024 and 2048 frames. Within each rate the outputs matched sample for sample, including the release to zero. Adding CC1 changed the result across block sizes. In this host path CC1 took effect at the block start, up to 1099 samples early at 44.1 kHz. Use 64 or 128 frames for playing. See `tools/host.py`.
- A separate direct voice probe compared normalized first-40-harmonic vectors against six of the loud calibration files. At 48 kHz, maximum Heat and velocity, with Air, Loose and Scoop off, cosine similarity ranged from 0.9970 to 0.9994 (trombone MIDI 60, 63, 65, tenor 60, trumpet 60 and 63). The strongest partial matched in five of six cases. The trumpet at 60 switched from the sixth to the second using the three-window median. This is an in-sample check on steady magnitudes. It says nothing about phase, human timing, the alto or perceived authenticity.
- The 48 kHz default exercise peaked at −5.3 dBFS, RMS −20.8 dBFS, mono loss 0.6 dB, energy above 10 kHz −36.4 dB relative to total. 157 channel differences exceeded six global standard deviations, max 0.078. This detector also flags intentional attacks. No buffer-size dependency was found in the note-only test. Listening is still needed. All five patches ended at exact digital silence, peaks −6.7 to −3.9 dBFS.
- A 12 s sustained five-key input initially measured 15× real time in the offline renderer. Stopping the attack blend below 1e-9 avoids subnormals outside the host guard. The benchmark then ran 66–90× real time (1.1–1.5% of one core), idle over 6500×. The 24-bit exercise WAV remained byte-identical. These are cloud CPU wall times, not Mac or DAW measurements.

### Apple Silicon verification

The [macOS 15 job](https://github.com/nagualcode/skankbrass/actions/runs/51800932577) built the AU from source, verified the signed bundle and factory symbol, installed it and passed `auval -strict -v aumu SkBr JdSn`. The first attempt ran the install and check in one step and exited with status 2. The current installer signs in a staging folder before moving the component into the scan path and allows time for registration.

The downloadable AU and VST3 were separately cross-built from the same Rust code for arm64 macOS, using the 14.5 SDK, a Clang 19 driver, LLVM's Darwin linker and ad hoc bundle signing. During cross-linking the redundant force-load of the AU shim was omitted because the same objects were already in the Rust archive. The binaries were checked for architecture, entry points, library paths, bundle metadata and SHA-256 code-directory page hashes. The native validator result applies to the native build. The delivered bundles still need host testing on a Mac. They have no Developer ID signature or notarization.

## Roadmap

1. Record a dry quartet across velocities, short releases, scoops and legato. Compare randomized takes in mono as well as stereo.
2. Measure player timing and spectral envelopes against an authorized ska or reggae session. Separate mic colour from source colour before attempting a learned residual.
3. Test native host editor resizing, project recall and automation on Apple Silicon. Check expressive MIDI timing in multiple hosts.
