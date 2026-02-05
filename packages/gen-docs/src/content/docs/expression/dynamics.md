---
title: Dynamics
description: Volume and intensity markings in Gen
sidebar:
  order: 1
---

Dynamics indicate how loud or soft to play. They use a backslash prefix and go **before** the note.

## Dynamic Markings

| Marking | Name | Volume |
|---------|------|--------|
| `\ppp` | Pianississimo | Very very soft |
| `\pp` | Pianissimo | Very soft |
| `\p` | Piano | Soft |
| `\mp` | Mezzo-piano | Moderately soft |
| `\mf` | Mezzo-forte | Moderately loud |
| `\f` | Forte | Loud |
| `\ff` | Fortissimo | Very loud |
| `\fff` | Fortississimo | Very very loud |

```
\mf C D E F     # Mezzo-forte on C
\p G A B ^C     # Piano on G
\ff ^Dp         # Fortissimo on high D half note
```

## Dynamic Persistence

Dynamics persist until the next dynamic marking (just like real music):

```
\f C D E F          # All four notes are forte
\p G A B ^C         # Piano from G onwards
\ff ^D ^E ^F ^G     # Fortissimo for the last four
```

## Combining with Other Modifiers

Dynamics come first, before octave modifiers:

```
\f ^C#/             # Forte, octave up, C#, eighth note
\mp _Bbp*           # Mezzo-piano, octave down, Bb, dotted half
\pp ^^Go            # Pianissimo, two octaves up, G whole note
```

**Full format:** `[dynamic][octave][note][accidental][rhythm]`

## Examples

### Dynamic Contrast

```
---
title: Loud and Soft
time-signature: 4/4
---

\f C D E F           # Forte
\p G A B ^C          # Sudden piano
\f ^D ^E ^F ^G       # Back to forte
\pp ^Go              # Pianissimo ending
```

### Gradual Changes

```
---
title: Getting Louder
time-signature: 4/4
---

\pp C D E F
\p G A B ^C
\mp ^D ^E ^F ^G
\mf ^^C ^^D ^^E ^^F
\f ^^G ^^A ^^B ^^^C
\ff ^^^D ^^^E ^^^F ^^^G
```

### With Chords

```
---
title: Dynamic Chords
time-signature: 4/4
---

\f (C E G)p (D F A)p
\p (E G B)p (F A ^C)p
\ff (G B ^D)o
```

## MIDI Velocity

Dynamics map to MIDI velocity for playback:

| Dynamic | Velocity |
|---------|----------|
| `\ppp` | 20 |
| `\pp` | 36 |
| `\p` | 52 |
| `\mp` | 68 |
| `\mf` | 80 |
| `\f` | 96 |
| `\ff` | 112 |
| `\fff` | 127 |
