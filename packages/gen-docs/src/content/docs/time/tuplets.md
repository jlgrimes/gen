---
title: Tuplets
description: Triplets and other tuplet groupings in Gen
sidebar:
  order: 2
---

Tuplets fit an unusual number of notes into a beat. The most common is the triplet (3 notes in the time of 2).

## Basic Tuplets

Add a number after a bracket group to create a tuplet:

```
[C D E]3        # Triplet: 3 notes in the time of 2
[C D E F]4      # Quadruplet: 4 in the time of 3 (rare)
[C D E F G]5    # Quintuplet: 5 in the time of 4
[C D E F G A]6  # Sextuplet: 6 in the time of 4
[C D E F G A B]7  # Septuplet: 7 in the time of 4
```

## Triplets

The most common tuplet. Three notes in the time of two:

```
[C D E]3        # Quarter note triplet (fills 2 beats)
[C D E]3/       # Eighth note triplet (fills 1 beat)
[C D E]3//      # Sixteenth note triplet (fills ½ beat)
[C D E]3p       # Half note triplet (fills 4 beats)
```

### Triplet Duration

| Syntax | Base Duration | Total Time |
|--------|---------------|------------|
| `[C D E]3` | Quarter notes | 2 beats |
| `[C D E]3/` | Eighth notes | 1 beat |
| `[C D E]3//` | Sixteenth notes | ½ beat |
| `[C D E]3p` | Half notes | 4 beats |

## Triplets with Octaves

Put the octave modifier before the bracket:

```
^[C D E]3       # Triplet, all notes up one octave
^[C D E]3/      # Eighth note triplet, all up one octave
_[G A B]3       # Triplet, all notes down one octave
```

## Dotted Tuplets

Add `*` for dotted tuplet duration:

```
[C D E]3*       # Dotted quarter note triplet
[C D E]3/*      # Dotted eighth note triplet
```

## Mixed Octaves in Tuplets

Individual notes can have their own octave modifiers:

```
[C ^D E]3       # C middle, D high, E middle
^[_A B C]3      # Group shifts all up, then _A brings it back to middle
```

The rule: individual octave + group octave = final octave.

## Examples

### Triplet Exercises

```
---
title: Triplet Study
time-signature: 4/4
---

# Quarter note triplets (2 per measure)
[C D E]3 [F G A]3

# Eighth note triplets (4 per measure)
[C D E]3/ [E F G]3/ [G A B]3/ [B ^C ^D]3/

# Mixed rhythms
C [D E F]3/ G [A B ^C]3/
```

### Jazz Triplet Feel

```
---
title: Jazz Triplets
time-signature: 4/4
swing: /
---

[C E G]3/ [E G ^C]3/ [G ^C ^E]3/ [^C ^E ^G]3/
[^G ^E ^C]3/ [^E ^C G]3/ [^C G E]3/ [G E C]3/
[C D E]3 [F G A]3
[B ^C ^D]3 ^Ep
```

### Quintuplets

```
---
title: Quintuplet Study
time-signature: 4/4
---

[C D E F G]5 [A B ^C ^D ^E]5
[^F ^E ^D ^C B]5 [A G F E D]5
Co
```

### Sextuplets

```
---
title: Sextuplet Runs
time-signature: 4/4
---

[C D E F G A]6/ [B ^C ^D ^E ^F ^G]6/
[^A ^G ^F ^E ^D ^C]6/ [B A G F E D]6/
Co
```

## Tuplet Math

The duration of each note in a tuplet is:

```
(normal_notes / actual_notes) × base_duration
```

For a triplet (3 in 2):
- Each note = (2/3) × base duration
- Three notes total = 2 × base duration

For a quintuplet (5 in 4):
- Each note = (4/5) × base duration
- Five notes total = 4 × base duration
