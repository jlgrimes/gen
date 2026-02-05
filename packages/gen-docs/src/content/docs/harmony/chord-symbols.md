---
title: Chord Symbols
description: Lead sheet chord notation in Gen
sidebar:
  order: 2
---

Chord symbols are lead sheet notation that appears above the staff. Use curly braces.

## Basic Chord Symbols

```
{C} G B D           # C major chord symbol above the melody
{Am} A ^C E         # A minor chord symbol
{G7} G B D F        # G7 chord symbol
```

## Attachment Modes

### Standalone (Default)

Without `:`, the chord has its own duration (default: whole note):

```
{Cmaj7} G B D       # Cmaj7 whole note, melody continues
{Am7}p G B D        # Am7 half note duration
{Dm7}/ G B D        # Dm7 eighth note duration
```

### Attached

With `:` after `}`, the chord inherits the next note's duration:

```
{Cmaj7}:Gp B D      # Cmaj7 attached to Gp (half note duration)
{Am7}:A ^C E        # Am7 attached to A (quarter note duration)
```

## Chord Symbol Syntax

### Root Notes

Any note name: `C`, `D`, `E`, `F`, `G`, `A`, `B`

With accidentals: `C#`, `Db`, `F#`, `Bb`, etc.

### Quality

| Symbol | Meaning |
|--------|---------|
| (none) | Major |
| `m` | Minor |
| `7` | Dominant 7th |
| `maj7` | Major 7th |
| `m7` | Minor 7th |
| `dim` | Diminished |
| `aug` | Augmented |
| `sus4` | Suspended 4th |
| `sus2` | Suspended 2nd |
| `add9` | Added 9th |

```
{C}         # C major
{Cm}        # C minor
{C7}        # C dominant 7
{Cmaj7}     # C major 7
{Cm7}       # C minor 7
{Cdim}      # C diminished
{Caug}      # C augmented
{Csus4}     # C suspended 4
```

### Extensions

```
{C9}        # C9
{Cm9}       # C minor 9
{C11}       # C11
{C13}       # C13
{Cmaj9}     # C major 9
```

### Slash Chords

Use `/` for bass notes:

```
{C/E}       # C major with E in bass
{Am/G}      # A minor with G in bass
{G/B}       # G major with B in bass
```

## Examples

### Jazz Lead Sheet

```
---
title: Jazz Standard
time-signature: 4/4
key-signature: Bb
swing: /
---

{Bbmaj7}:Bbp {Cm7}:Cp
{Dm7}:Dp {Eb7}:Ebp
{Dm7}:Dp {G7}:Gp
{Cm7}:Cp {F7}:Fp
{Bbmaj7}:Bbo
```

### Pop Progression

```
---
title: Pop Song
time-signature: 4/4
---

{C}:Co
{Am}:Ao
{F}:Fo
{G}:Go
```

### With Melody

```
---
title: Melody with Chords
time-signature: 4/4
---

{C} C E G ^C
{F} ^C A F A
{G} B D G B
{C} ^C G E C
```

### Chord Duration Variety

```
---
title: Rhythm Changes
time-signature: 4/4
---

{Cmaj7}p {Dm7}p
{Em7}/ {A7}/ {Dm7}/ {G7}/
{Cmaj7}o
```

## Chord Playback

Chord symbols generate MIDI notes for accompaniment playback. The chord voicing is determined automatically based on the chord type.

## Combining with Voicings

Use both chord symbols and explicit voicings:

```
{Cmaj7}:(C E G B)p    # Symbol shows Cmaj7, plays specific voicing
```
