# Skankbrass

*Four musicians, two hands and absolutely no agreement on where the beat is.*

A MIDI instrument for ska, rocksteady and reggae. AUv2 and VST3 on Apple Silicon, VST3 on Linux. Built with Rust, Truce and egui.

![Skankbrass playing G7](docs/screenshot.png)

## First take

Put Skankbrass on an instrument track. Leave **Smart** and **Natural** on. Play a short middle C, then a G7 chord (G3, B3, D4, F4). The first gesture brings all four players to one pitch. The second gives the trombone, tenor sax, alto sax and trumpet a line each. The coloured strip shows their concert pitches, with middle C labelled C4.

Play short chords on the offbeats and leave space. **Chop** will do the cutting for you if your left hand is busy. Hold a chord, turn the mod wheel, then release with **Fall** around 70 for a long slide out. Take **Room** down before sending the group to your own spring or tape echo.

Version 0.3 combines **347 embedded 44.1 kHz [CC0 1.0 recordings](docs/SAMPLES.md)** — a 1950s Olds Super jazz trombone, Brett tenor sax, phase-aligned dual-mic Weresax alto, and bright `susvib` + `stac` trumpet — with 4-point Cubic Hermite playback, physical Hirschberg–Gilbert nonlinear brass wave-steepening, asymmetric single-reed harmonic excitation, acoustic formant calibration matched against separated Skatalites horn stems, slurred legato glides, duration-gated phrase fall-offs, a collective Studio One optical/tube/ribbon analog bus, and an 8-line diffused Kingston live room. All four chairs have dedicated short Chop takes and brass/alto alternate recorded round-robins on repeated accents. Everything runs locally with zero audio-thread allocations. See the [research and measurements](docs/RESEARCH.md) for the full stem comparison and limits of the model. Older sessions keep their control values cleanly, though 0.3 sounds much brighter, punchier, and warmer than 0.2 — bounce any parts you want to keep before upgrading.

## The desk

| Control | What changes |
|---|---|
| Smart | A single melody in unison where playable. Chords become four close voices with a preference for small moves. Overlapping melody notes trigger smooth legato slurs/slides. |
| Open | More distance between chairs. Single notes spread across octaves. |
| Octaves | The top note leads. The two lower players aim an octave down. |
| Natural / Chop / Swell | Follow the key (with subtle breath bloom on holds), cut after about 95–155 ms using short staccato takes, or swell smoothly into the note. |
| Heat | Drives the louder playing layer, physical brass *cuivré* wave-steepening, reed bite/growl, and analog bus tube saturation. Velocity also shapes brightness and loudness. |
| Air | Breath-coupled tongue/reed noise and vintage ribbon-mic top-end openness. |
| Scoop | Idiomatic upward pitch travel into tongued attacks. |
| Loose | Differences in arrival time, pitch, drift, and delayed jazz vibrato. |
| Fall | Duration-gated phrase-ending fall-offs (quick stabs release cleanly; held notes rip downward). Chop keeps a short tail. |
| Room | Diffused Kingston live room (6 stereo early reflections, cascaded allpasses, and an 8-line damped FDN). |
| Width | Cohesive semicircle stereo placement. Below 25% the room narrows too. Zero gives exact mono, even with Room up. |
| Level | Section gain before soft limiting. |
| Moon / Panic | Cycle paper, lamp and night. Clear players, pending notes and room. |

Drag a knob vertically, hold Shift for fine moves or double-click to reset. Click a segment or drag vertically. The arrows recall six starting points. **Studio One Take** is the balanced default, **Offbeat Club** has short bright accents, **Kingston Dusk** spreads the chord, **Big Downbeat** doubles a falling melody, **Slow Tide** swells and **One Mic** gathers everyone and the room into mono. From the default, press the left arrow once for One Mic. A preset change cuts the previous sound. Save edits with your DAW session.

MIDI channels share one section. Mod wheel or channel pressure controls vibrato and brightness. Pitch bend travels two semitones each way. CC2 or CC11 controls expression, CC7 volume, CC64 sustain, CC123 releases notes and CC120 cuts sound. Voicing changes take effect at the next attack. The host sees 6 ms of chord collection latency. Player offsets and the attack itself follow that window.

Repeated pitch classes collapse to their highest occurrence. With more than four classes, outer notes take priority and a fifth above the bass is a candidate for omission. No extra pitch classes are invented. Low and high notes move by octaves into the players' ranges. This is one ensemble with four chairs. The sax player will not be taking requests for a solo.

## Installing

Use a native Apple Silicon host. Close the DAW first. Unzip the AU package and run `bash install.sh` in the extracted folder. It installs only the AU for your account, signs it locally and runs Apple's validator. Move any previous copy out of Components first. The test builds have ad hoc signatures and no Apple notarization. Follow your Mac's security policy. Alternatively build locally from source.

| Format | Manual destination |
|---|---|
| macOS AUv2 | `~/Library/Audio/Plug-Ins/Components/Skankbrass.component` |
| macOS VST3 | `~/Library/Audio/Plug-Ins/VST3/Skankbrass.vst3` |
| Linux x86-64 VST3 | `~/.vst3/Skankbrass.vst3` |

Restart the DAW and scan for **Jardim Sonoro → Skankbrass**. To uninstall, remove the bundle from that folder.

## Building and testing

Use stable Rust, Python 3.11+ and the platform development tools. On macOS install Xcode Command Line Tools. On Linux provide a C++ compiler and the X11, xkbcommon and OpenGL development libraries. No training data or external sample library is needed.

```sh
# macOS
export TRUCE_AU_PLUGIN_ID=com.jardimsonoro.skankbrass
cargo build --release --lib --locked --no-default-features --features au
python3 tools/bundle.py component target/release/libskankbrass.dylib
bash install.sh
cargo build --release --lib --locked --no-default-features --features vst3
python3 tools/bundle.py vst3 target/release/libskankbrass.dylib
codesign --force --sign - target/bundles/Skankbrass.vst3

# Linux
cargo build --release --lib --locked --no-default-features --features vst3
python3 tools/bundle.py linux target/release/libskankbrass.so

# Either platform
cargo test --release --lib --locked --no-default-features --features rt-paranoid
cargo test --release --lib --locked --no-default-features --features rt-paranoid screenshots -- --ignored
cargo run --release --locked --bin skankbrass-render -- target/section.wav 0 48000
python3 tools/analyze.py target/section.wav
python3 tools/host.py target/bundles/Skankbrass.vst3
```

The screenshot test needs a GPU or software graphics adapter. Analysis uses NumPy and SciPy. The VST3 probe uses NumPy, Pedalboard and Mido. Pass a patch number from 0 to 5 to the renderer. For reports please include the host, sample rate, patch and a short MIDI example.

## Credits

Code under MIT © Jardim Sonoro. [Truce](https://github.com/truce-audio/truce) under its [framework licence](https://github.com/truce-audio/truce/blob/main/LICENSE), [MIT notice](docs/TRUCE-MIT.txt). Archivo Black under the [SIL Open Font License](assets/OFL.txt). Embedded recordings by Versilian Studios (VSCO 2 CE, VCSL) and Karoryfer Samples (Weresax), all **CC0 1.0 Public Domain**, adapted by Jardim Sonoro. See [sample credits and licences](docs/SAMPLES.md). Independent project without endorsement by any band or recording studio.

<a href="https://buymeacoffee.com/jardimsonoro" rel="noopener">Buy Jardim Sonoro a coffee</a>
