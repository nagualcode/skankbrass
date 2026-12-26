# How it works, and how we know

The engineering record of Skankbrass 0.4. Each statement says what it stands on:

- **[MEASURED]** read from a recording or from the program;
- **[ART]** from the literature, see [§11](#11-sources);
- **[DESIGN]** a choice;
- **[INFER]** a conclusion that something else would explain as well.

No number in here says that it sounds good. That takes ears.

## 1. The question

Versions 0.1 to 0.3 were built from cycles and later from recorded notes. The
verdict of the person who plays it was: still very far from the real thing. So the
question for 0.4 was not what a horn is but what is missing, and it was asked of
recordings: horn sections and solos from Jamaica in the sixties, and later concerts.
None of these recordings is in the repository or in the plug-in.

The video site that was asked for wanted proof that nobody automatic was at the door.
That was left alone; the recordings come from the Internet Archive.

**[DESIGN]** The answer is a model, not a bank: a bank had been tried, and what was
missing were things a recorded note cannot do twice, namely begin differently, be a
little flat, lean on the note before, and share a tape with four others.

## 2. The brass

Trumpet and trombone are those of [Second Brass](https://github.com/nagualcode/secondbrass),
without a change to their bores and bells: lips that are pushed outwards, a tube, a bell
as a bank of resonances, and a wave that steepens on its way. How they were found is in
[that record, §2 to §6](https://github.com/nagualcode/secondbrass/blob/main/docs/ACOUSTICS.md).
One thing did change. **[MEASURED]** Their breath was some 20 dB louder between 4 and 8 kHz
than that of recorded trumpets; it now follows the square of Air.

## 3. The saxophones

A reed that the breath pushes shut, a mouthpiece, a cone, holes **[ART]**. The tenor comes
from Second Brass too, the alto was fitted to 30 recorded notes **[MEASURED]**. Then they
were made to play the tunes of the recordings, and compared.

**[MEASURED]** Exchanging recorded and modelled musicians seat by seat, with the same
arrangement, room and tape, said where the fault was: with recorded brass the distance to
the records (§8) went from 22.2 to 20.8, with recorded tenors to 13.1. Exchanging parts of
single notes said what it was:

| What was wrong | Found how | What was done |
|---|---|---|
| Before each note there was breath, up to 30 ms of it | Pictures of the beginnings | The jet is heard once the reed cuts it up |
| One alto note in six began with a squeak, one tenor note in six in another register | Periodicity of 10 to 35 ms after the beginning | The bore holds a little of the note's own wave when the tongue lets go; the note begins softer than it is meant and is all there 20 ms later. Squeaks: 1 to 2 in 100 |
| Reeds spoke 68 to 84 ms after the key, the trumpet after 42 | Time to 70 % of the level | The breath waits behind the tongue and hits harder at first: 37 to 55 ms |
| The harmonics of one note were too much like those of the next | A recorded note with our harmonics was no saxophone any more, ours with recorded ones was one | §4 |

**[MEASURED]** What is not harmonic in a held note, against the note, in octaves from 200 Hz
to 6.4 kHz: recorded −47 −40 −30 −23 −13 dB, ours −45 −37 −32 −21 −15 dB (without vibrato).

## 4. Fingerings

The cone has the same hole at every length; on a saxophone other holes are open for every
note, some of them forked. What that does is a table: for 31 keys and two saxophones, what
each of the first sixteen harmonics has more or less than the model gives it, read from
recorded notes, less what depends on frequency alone, so that the colour of the instrument
is not counted twice **[MEASURED]**. Sixteen narrow bands ride on the harmonics and put it
in **[DESIGN]**. This is the idea of DDSP, a synthesiser that learns its harmonics from
recordings, without the network: the table can be read, and the physics does the rest.

The tenor was recorded on every other key; those in between have the pattern of a neighbour
**[INFER]**.

## 5. The arranger

One key: everybody, each in the octave that suits the horn. Two: two lines. From three on
the trumpet has the top, and a dynamic programme goes through all the ways to give the
others a note under it (seat by seat, note by note, and which notes of the chord have been
played already), so the cheapest voicing is found and not approached. It costs what an
arranger would strike out: a missing third or seventh, a semitone under the lead, a doubled
seventh, a hole, a trombone that is not on the root, a leap **[DESIGN]**. It takes about
60 µs, once per chord **[MEASURED]**.

This is the intelligent part, and there is no learning in it: rules can be tested for every
chord a hand can hold, and are (§10).

## 6. The people

**[MEASURED]** in separated horns: single notes of the records lie 12 to 21 cents apart,
held ones wander by 5 to 9; notes last 105 to 126 ms above −10 dB; they reach −3 dB from
−20 in 16 to 27 ms. With 0.3 the first two were 5.5 and 1.9.

**[DESIGN]** A note is shown to everybody: how far from below, how hard, whether it falls.
What each makes of it is up to him. One of them is on time, the others a little after.

## 7. Room, valves, tape

A box by mirror images, then eight delay lines **[ART]**; a high pass, four broad bands, a
valve stage that leans to one side, a leveller, a tape with treble first in and last out and
a path that is not quite steady **[DESIGN]**.

**[MEASURED]** The room matters more than anything else in this chapter. A tenor without
first reflections, or without what follows them, is 24 to 27 away from the recorded solos;
with both, 7 to 8.

**[MEASURED]** The leveller and the tape did next to nothing until their level was set right:
12 dB more into them. The loudness of 20 ms pieces, against the mean of the tune (75th, 90th, 99th percentile):
recorded +1.9 +4.8 +8.5 dB, before −1.2 +4.7 +11.2, with it +2.7 +5.1 +8.0.

## 8. Against the records

The measure is a network that was trained to say what is heard in two million videos
(Cnn14), and that nobody here has touched. It gives a point for every two seconds; the
distance is that of Fréchet between two clouds of them, over the 14 directions in which the
records differ most.

The records reach it as horns that a separator has taken out of the mix, with what that
leaves behind. The fair test therefore puts our horns into the recorded backing, and sends
the mix through the same separator. **[MEASURED]**, six passages, 110 s, notes
transcribed from the records:

| | distance | saxophone | brass | trumpet | trombone | synthesiser |
|---|---|---|---|---|---|---|
| The records, once more through it | 2.9 | .23 | .41 | .31 | .17 | .003 |
| 0.3.1 | 6.3 | .12 | .46 | .46 | .22 | .002 |
| 0.4, as it comes | 7.4 | .24 | .44 | .34 | .17 | .001 |

Other tunes by the same people are 3.8 to 15.2 away from all of them together. So: which
instruments are heard is now what is heard on the records; the distance as a whole is not
smaller than that of the recorded notes in 0.3.1. Without backing and separator it is
(22.3 before, 11.5 now), but that comparison is not fair to either.

The first tenor by himself, on four recorded solos: distance 23.5 at first, 4.0 now, and
the solos are 5.2 from each other; saxophone .21, now .55, recorded .57. (With the room
turned up as far as those solos want it, Room at about 80.)

**[INFER]** The settings were searched for with this measure, by an evolution strategy, on
these tunes. On others it will be less good.

### What was not measured

- Whether anybody likes it.
- The alto against a recorded solo: there was none by itself.
- The trumpet: behind the only solo at hand there are other horns.
- Hall and Yard: they are drawn, not measured.

## 9. What it costs

One core of a rented Linux machine, 48 kHz: three horns 40 to 54 times real time, five 31 to 33, seven
24; on a rented Apple Silicon machine 38, 25 to 27 and 23. Asleep when nobody plays. At 96 kHz
the section runs at 48 and is upsampled.

## 10. Checks

| | |
|---|---|
| In tune | five seats, 25 keys, four sample rates: within 10 cents |
| Together | from first to last horn less than 40 ms, each within 62 |
| Every chord | 12 roots, ten kinds, every inversion, three line-ups, close and open: the top on top, third and seventh there, nobody above the lead, no semitone under it, no hole |
| Nothing ticks | 24 controls moved all the way in a held chord |
| The rest | no allocation, the same for every block size, sleep, panic, mono at no width, nonsense from controllers, every preset |

Outside of that: `pluginval` 10 and `clap-validator` on Linux, `auval -strict` on a rented Mac.

## 11. Sources

The physics of lips, tubes, reeds and cones: the list in
[Second Brass, §13](https://github.com/nagualcode/secondbrass/blob/main/docs/ACOUSTICS.md#13-sources),
with the patents, all of which have run out. Besides:

| Source | What it gave |
|---|---|
| J. B. Allen and D. A. Berkley, "Image method for efficiently simulating small-room acoustics", *JASA* 65, 1979 | First reflections |
| J.-M. Jot and A. Chaigne, "Digital delay networks for designing artificial reverberators", AES 90, 1991 | What follows them |
| J. Engel and others, "DDSP: Differentiable Digital Signal Processing", ICLR 2020 | Harmonics that are learned, §4 |
| Q. Kong and others, "PANNs: Large-Scale Pretrained Audio Neural Networks", *IEEE/ACM TASLP* 28, 2020 | The listener of §8 |
| N. Hansen, the CMA evolution strategy | The search |

| Recording | Licence | Used for |
|---|---|---|
| University of Iowa Musical Instrument Samples | free for any use | Alto, trumpet, trombone: harmonics, beginnings, fingerings |
| Versilian Community Sample Library, tenor | CC0 | Tenor: harmonics, beginnings, fingerings |
| Sessions at Randy's, 1964, and Studio One ska: the Skatalites, Tommy McCook, Roland Alphonso, Don Drummond; concerts of 1999 and 2017; Internet Archive | not ours: measured, never copied | Everything in §6 to §8 |

## 12. Tried and dropped

- **More breath noise** to hide what is synthetic. It is what gave it away.
- **A faster tongue.** Clean, exact and dead: the distance grew.
- **Comparing dry horns with separated ones.** It favoured whatever was least like 0.3
  and hid that our own dynamics were wrong.
- **The transcribed notes as they were.** They ended too early, and the search answered
  with a room large enough to fill the gaps.
