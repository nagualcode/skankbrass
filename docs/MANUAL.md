# Skankbrass, the manual

*Five people who were told to come at ten, and a guitarist who was there at ten.*

This is for whoever plays it. How it is built is in the [README](../README.md); what was measured and what was made up is in the [engineering record](ACOUSTICS.md).

![Skankbrass](screenshot.png)

## What is it, exactly?

A Jamaican horn section: trumpet, alto, two tenors and a trombone, around a microphone, on tape. You play chords or a line; who plays which note is their business, not yours.

There are no samples in here. There are lips and reeds. A breath pushes them open or shut, the pressure runs down a tube, some of it comes back and pushes them again, and if all of that agrees with itself there is a note. That is why no two notes are alike, why a hard one is brighter without anybody having turned anything, and why now and then somebody is a little flat. After that comes a room, a desk with valves in it, and a tape that does not run quite straight.

What it is good at: stabs on the afterbeat, lines in unison and octaves, long chords behind a singer. What it is not: a saxophone solo. There is a tenor player in here who thinks otherwise. Do not encourage him.

## Installing

| System | What to do |
|---|---|
| macOS (Apple Silicon), Audio Unit | Unzip and run `./install.sh`, or copy `Skankbrass.component` into `~/Library/Audio/Plug-Ins/Components`. The plug-in is not notarised: if macOS objects, `xattr -cr ~/Library/Audio/Plug-Ins/Components/Skankbrass.component` (the script does it for you) |

In Ableton Live it appears under Plug-ins → Audio Units → Jardim Sonoro → Skankbrass; in Logic, under Instruments → AU Instruments → Jardim Sonoro. VST3 and CLAP are built from the same source, see the [README](../README.md#1-build-test-run).

## The first side (in three minutes)

Key names here count middle C as C4, which is note 60. Ableton Live calls the same key C3; if in doubt, go by the numbers.

1. Load it. You get **Orange Street**.
2. Play one key, say B♭4 (70). That is everybody, in unison and octaves. A line played with one finger is a horn line. Let one key overlap the next and it is a slur.
3. Play a chord, short, on the afterbeat. The trumpet has the top note and the others share what is under it. Play the next chord. Nobody jumps: each of them looks for the nearest note that makes sense.
4. Set **Phrasing** to **Chop** and lean on the keys. The stabs stay short.
5. Hold a chord and push the mod wheel. First a vibrato, and past the middle they shake.
6. Turn **Fall** up and let go of a long chord.
7. Click on the trumpeter. He goes out for a smoke. Click again and he is back, as loud as before.

Then turn **Room** up and down with the band playing. Half of what you know as that sound is the wall behind them.

## Who plays what

| You hold | They play |
|---|---|
| one key | that note, all of them, each in the octave that suits the horn |
| two keys | two lines: half of them have the upper one, half the lower |
| three or more | a chord: the trumpet has the top, everybody else a note under it |

A chord is voiced the way an arranger would: third and seventh are never left out, nothing sits a semitone under the lead, there are no holes in the middle, and the trombone looks for the root. If there are more horns than notes, the ones that can bear it are doubled; if there are more notes than horns, the fifth goes first. From one chord to the next everybody moves as little as possible. **Voicing** changes the rules:

| Voicing | |
|---|---|
| Smart | as above |
| Open | the same, spread out over two octaves |
| Octaves | only the top note, by everybody: a chord in the left hand of a piano part becomes a horn line |
| Played | the keys you hold and no others, from the top down. If you have written the voicing yourself, this is the one |

**Line-up**: *Five* is trumpet, alto, two tenors, trombone. *Three* is trumpet, tenor, trombone. *Seven* adds a second trumpet and a second trombone.

They look at your hand for 8 milliseconds before they breathe in, so that a chord is a chord even if your fingers disagree; the host is told and makes up for it. A key that comes a little later still belongs to the chord. A new chord ends the old one, whether you have let go or not; if a finger is still down after that, it was meant.

## Hands and feet

| | |
|---|---|
| Velocity | How hard they blow: louder, and brighter because louder |
| Overlapping keys | A slur, in one breath; above velocity 79 they are tongued all the same |
| Pitch wheel | Two semitones either way |
| Mod wheel (CC 1) | Vibrato up to the middle; past it a shake |
| Aftertouch | They sing into the horn |
| Breath, expression (CC 2, 11) | The breath itself. A wind controller works, so does a pedal. Ignored until it is moved for the first time |
| Volume (CC 7) | Volume |
| Sustain (CC 64) | Keeps the notes |
| CC 120, 123 | Silence at once; everybody stops |

## The panel

Five plates, a musician on each. The click sends him out, the slider under him says how loud he is, the pill shows what he plays. What grows out of the bell is sound: it is as large as it is loud. The sun in the corner changes the light (paper, lamp, night); the red button stops everybody.

Every disc is turned by dragging up and down. Hold Shift for small steps, double-click for the factory setting. The window takes any size.

**Four choices**: Line-up and Voicing, see above.

| Phrasing | |
|---|---|
| Natural | as long as your finger is down |
| Chop | a stab, whatever your finger does |
| Swell | hit, drop back, and grow again: hold the chord and wait for it |

| Place | |
|---|---|
| Studio | a small wooden room with a hard back wall |
| Hall | a dance hall |
| Yard | out of doors, between a wall and a zinc fence |

**Twelve discs**

| | |
|---|---|
| Heat | Everybody blows harder, or softer, than your velocities say, and with all that it changes in the sound |
| Tongue | How a note begins: breathed, or spat |
| Scoop | How far from below they come. Not every note: they agree on which |
| Fall | How many notes fall when they are let go of, and how far |
| Vibrato | On notes that last long enough for it |
| Rasp | A voice in the throat, never quite in tune with the note |
| Air | Breath that did not become a note |
| Loose | How far from each other they are, in time, in tune and in temper. At 0 nobody has ever been nervous |
| Room | How far they stand from the microphone |
| Tape | From a machine of today to a record that has been to every dance: valves, a leveller, less treble, a little wow |
| Width | From one microphone, which is mono exactly, to a seat in the middle of them |
| Level | How loud it leaves |

## The shelf

Click on the name in the middle. The arrows go from one preset to the next; a dot before the name says that something has been turned since.

| One-Track | Dance Hall | Roots | Strange |
|---|---|---|---|
| Orange Street | Saturday, Late | Three of Us | Brass Only |
| First Take | Seven Up Front | Minor Procession | Sand in the Horn |
| Afterbeat | Slow Dance | Yard Session | Falling Down Stairs |
| All on the Line | Hit and Grow | Saxophones Only | Breath, Mostly |

## Advice nobody asked for

- **The afterbeat.** Chop, Tongue all the way up, Fall at 0. Play the chord on two and four, and in between, and leave the rest of the bar alone. It is the rest of the bar that dances.
- **A line.** One finger, Smart, Scoop up a little. If it sounds like a keyboard, play fewer notes.
- **An answer to the singer.** Two keys, thirds or sixths, Natural. Let the last one fall.
- **For your own echo.** Turn Room down first. A spring on top of a room is two rooms.
- **In a dense mix**, Width at 0 and Tape past the middle. One microphone was enough for all of them.
- **They are late.** Yes. Turn Loose down; or move the bass.

## Coming from 0.3

It is another instrument. 0.3 played recorded notes, this one has no recordings in it. Projects open, the controls that had a name still have it and keep their values, and everything sounds different. There are new ones: Line-up, Place, Tongue, Vibrato, Rasp, Tape and a level for each of them. Bounce what you want to keep before you update.

## If something is wrong

| | |
|---|---|
| Nothing to hear | Is a musician there who can play it? A breath controller or a pedal that was moved and now stands at 0 is somebody who does not blow |
| A note hangs | The red button |
| The wrong inversion | Voicing: Played |
| Too much of the machine | Five horns take some 4 % of one core of an Apple Silicon machine, see the [README](../README.md#6-speed-and-memory). When nobody plays it sleeps |
| Logic or Live do not find it | Close the host, run `killall -9 AudioComponentRegistrar` in a terminal, open the host again |
