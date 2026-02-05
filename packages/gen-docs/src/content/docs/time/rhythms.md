---
title: Rhythms
description: Note durations and dotted rhythms in Gen
sidebar:
  order: 1
---

Rhythm modifiers control how long a note lasts. They go at the end of a note.

## Duration Modifiers

| Modifier | Duration | Beats (in 4/4) |
|----------|----------|----------------|
| *(none)* | Quarter note | 1 beat |
| `p` | Half note | 2 beats |
| `o` | Whole note | 4 beats |
| `/` | Eighth note | ½ beat |
| `//` | Sixteenth note | ¼ beat |
| `///` | 32nd note | ⅛ beat |

```
C       # Quarter note (1 beat)
Cp      # Half note (2 beats)
Co      # Whole note (4 beats)
C/      # Eighth note (½ beat)
C//     # Sixteenth note (¼ beat)
C///    # 32nd note (⅛ beat)
```

## Dotted Notes

Add `*` after the rhythm modifier to dot the note. A dot adds 50% to the duration:

| Example | Duration | Beats |
|---------|----------|-------|
| `C*` | Dotted quarter | 1.5 beats |
| `Cp*` | Dotted half | 3 beats |
| `C/*` | Dotted eighth | 0.75 beats |
| `Co*` | Dotted whole | 6 beats |

```
Cp* C/          # Dotted half + eighth = 3.5 beats
C* C/           # Dotted quarter + eighth = 1.5 beats
```

## Rhythm Groups

Use brackets `[]` to apply the same rhythm to multiple notes:

```
[C D E F]//     # All sixteenth notes
[G A B ^C]/     # All eighth notes
[C E G]p        # All half notes
```

This is equivalent to writing each note individually:

```
[C D E F]//     # Same as: C// D// E// F//
```

## Time Signatures

Time signatures are set in the metadata:

```
---
time-signature: 4/4
---
```

Common time signatures:

| Time Sig | Beats per measure | Beat unit |
|----------|-------------------|-----------|
| `4/4` | 4 | Quarter note |
| `3/4` | 3 | Quarter note |
| `2/4` | 2 | Quarter note |
| `6/8` | 6 | Eighth note |
| `2/2` | 2 | Half note |

### Time Signature Changes

Change time signature mid-piece with `@time:`:

```
---
time-signature: 4/4
---

C D E F              # 4/4 time
@time:3/4 G A B      # Now 3/4 time
@time:6/8 C D E F G A # Now 6/8 time
```

## Tempo

Set the tempo (speed) in metadata:

```
---
tempo: 120           # 120 BPM, quarter note gets the beat
tempo: 160p          # 160 BPM, half note gets the beat
tempo: 180/          # 180 BPM, eighth note gets the beat
tempo: "120*"        # 120 BPM, dotted quarter (needs quotes)
---
```

### Tempo Changes

Change tempo mid-piece with `@tempo:`:

```
---
tempo: 100
---

C D E F              # 100 BPM
@tempo:140 G A B ^C  # Now 140 BPM
@tempo:80 ^D ^E ^F ^G # Now 80 BPM
```

## Examples

### Rhythmic Variety

```
---
title: Mixed Rhythms
time-signature: 4/4
---

C D E F              # All quarters (4 beats)
Cp Ep                # Two halves (4 beats)
C/ D/ E/ F/ G/ A/ B/ ^C/  # Eight eighths (4 beats)
Co                   # One whole (4 beats)
```

### Dotted Rhythms

```
---
title: Dotted Notes
time-signature: 4/4
---

Cp* C/               # Dotted half + eighth
E* F/ G* A/          # Two dotted quarters + eighths
C/* D// E/* F//      # Dotted eighths + sixteenths
```

### Fast Passage

```
---
title: Sixteenth Notes
time-signature: 4/4
tempo: 100
---

[C D E F]// [G A B ^C]// [^D ^E ^F ^G]// [^A ^B ^^C ^^D]//
^^Ep [^^D ^^C ^B ^A]// [^G ^F ^E ^D]// [^C B A G]//
```

## Swing Feel

Add swing to make eighth notes uneven (jazz feel):

```
---
swing: /         # Swing eighth notes
---

C/ D/ E/ F/      # These will swing
```

| Value | Effect |
|-------|--------|
| `/` | Swing eighth notes (jazz) |
| `//` | Swing sixteenth notes (funk) |
