# Skankbrass sample credits

The code is MIT licensed. All embedded wind recordings in `src/takes.pcm` are released under **CC0 1.0 Universal (Public Domain Dedication)**. This notice travels with the instrument and demo renders.

## Trombone and trumpet · CC0 1.0

- Versilian Studios, [VSCO 2 Community Edition](https://github.com/sgossner/VSCO-2-CE/tree/440300901dfe9275fd84e0b7763af1f8443ae62e), [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/):
  - **1950s Olds Super Tenor Trombone (`Brass/OldTrombone`)**: 77 individual recordings (33 sustains across `v2`, `v4`, `v5` and 44 short attacks across `v2`, `v3`, two round-robins).
  - **Trumpet (`Brass/Trumpet`)**: 76 individual recordings (32 sustains across `sus v1`, `sus v3`, and `susvib v1`/`v2`, plus 44 `stac` attacks across `v2`, `v3`, two round-robins).

## Tenor saxophone · CC0 1.0

- Versilian Studios, [Versilian Community Sample Library](https://github.com/sgossner/VCSL/tree/c1ea7bcc3c7309650ab0da9d15c9cd1fbc4a4c7e), [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/):
  - **Brett Tenor Saxophone**: 54 individual recordings (28 non-vibrato sustains across `vl2`, `vl3`, and 26 staccato notes across `vl1`, `vl2`).

## Alto saxophone · CC0 1.0

- Karoryfer Samples, [Weresax](https://github.com/sfzinstruments/karoryfer.weresax/tree/a4d756b21d2a573aca0d840cce7e71ba5effd4c6), [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/):
  - **Close-miked Alto Saxophone**: 90 paired dynamic (`dnm`) and condenser (`cnd`) recordings across 15 pitches (`Eb3`–`G5`), `p` and `f` dynamics, and two round-robins, phase-aligned and blended into 45 sustain takes and 30 short chop takes.

*(Version 0.3.0 replaced the CC BY 4.0 `MTG.SoloSax` classical conservatory alto recordings used in 0.2.0 with CC0 1.0 `Weresax`, making the entire embedded sample bank 100% CC0 1.0. No copyrighted music recordings are bundled in this repository or binary.)*

## Changes by Jardim Sonoro

We selected individual pitches and playing dynamics, converted to mono at 44.1 kHz, applied a causal 45 Hz–16.8 kHz bandpass filter, trimmed leading silence, phase-aligned paired dynamic/condenser alto microphones, gently levelled only post-attack sustain bodies while leaving acoustic attack transients uncompressed, centred tuning by autocorrelation and resampling (including post-splice tuning on brass), built 72 ms raised-cosine sustain loops, and quantized to signed 16-bit PCM (`347` bank entries, `19.15 MB`). The instrument transposes, modulates, and applies real-time physical brass/reed nonlinearity, acoustic formant EQ, bus saturation, and room reverberation. No affiliation or endorsement by the musicians or libraries is implied.

[Exact source filenames](https://github.com/nagualcode/skankbrass/blob/main/tools/takes.tsv) and [conversion script](https://github.com/nagualcode/skankbrass/blob/main/tools/takes.py) are available in the Skankbrass repository.
