---
title: Ties
description: Connecting notes with ties in Gen
sidebar:
  order: 3
---

Ties connect two notes of the same pitch, combining their durations into one sustained sound.

## Basic Ties

Use `-` between notes to tie them:

```
C-Cp            # Quarter tied to half = 3 beats total
Gp-G            # Half tied to quarter = 3 beats total
E/-E/           # Two tied eighths = 1 beat total
```

The `-` can be attached to either note or have spaces:

```
C-D             # C tied to D
C- D            # Same thing
C -D            # Same thing
```

## Ties Across Measures

Ties work across barlines:

```
C D E G-        # G tied to...
-Gp F E D       # ...the half note G here
```

The first measure ends with `G-` (tie start), and the next measure begins with `-G` (tie end).

## Chained Ties

Multiple notes can be tied together:

```
C-Cp-Co         # Quarter + half + whole = 7 beats
```

## When to Use Ties

### Sustaining Across Barlines

```
---
time-signature: 4/4
---

C D E G-        # Hold G into next measure
-G A B ^C       # G continues, then A B C
```

### Creating Complex Rhythms

Some rhythms can only be written with ties:

```
C/ D E/-        # Syncopated: eighth + (eighth tied to...
-E/ F G A       # ...eighth) + eighth + quarters
```

### Syncopation

```
---
title: Syncopated Rhythm
time-signature: 4/4
---

C/ D/ E/ F/-
-F/ G/ A/ B/-
-B/ ^C/ ^D/ ^E/-
-^E/ ^F/ ^G/ ^Ap
```

## Ties vs. Slurs

- **Ties** connect the same pitch and combine duration (one sustained note)
- **Slurs** connect different pitches and indicate legato (smooth playing)

```
C-C             # Tie: one long C
<~> C D </~>    # Slur: play C and D smoothly
```

## Ties with Chords

Tie entire chords:

```
(C E G)-(C E G)p    # Chord tied to same chord
```

## Examples

### Held Notes

```
---
title: Sustained Notes
time-signature: 4/4
---

C D E G-
-Gp F E-
-Ep D C-
-Co
```

### Complex Rhythm

```
---
title: Syncopation Study
time-signature: 4/4
---

C/ D E/-
-E/ F G/-
-G/ A B/-
-B/ ^C ^Dp
```

### With Other Features

```
---
title: Combined Features
time-signature: 4/4
---

\mf <~> C D E- </~>
<~> -E F G- </~>
<~> -G A B ^C </~>
\f ^Co
```
