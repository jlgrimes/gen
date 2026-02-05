---
title: Chords
description: Simultaneous notes (voicings) in Gen
sidebar:
  order: 1
---

Play multiple notes at the same time using parentheses.

## Basic Chords

Wrap notes in parentheses to play them simultaneously:

```
(C E G)         # C major triad
(D F A)         # D minor triad
(G B D)         # G major triad
```

## Chord Duration

Apply rhythm modifiers to the entire chord:

```
(C E G)         # Quarter note chord
(C E G)p        # Half note chord
(C E G)o        # Whole note chord
(C E G)/        # Eighth note chord
(C E G)*        # Dotted quarter chord
```

## Octave Modifiers

### Per-Note Octaves

Each note can have its own octave:

```
(C ^E G)        # C4, E5, G4
(_C E ^G)       # C3, E4, G5
```

### Group Octave

Put octave modifier before the parentheses to shift all notes:

```
^(C E G)        # ^C ^E ^G (all up one octave)
_(C E G)        # _C _E _G (all down one octave)
```

Group and individual octaves combine:

```
^(C _E G)       # ^C, E (middle), ^G
```

## Accidentals in Chords

Each note can have accidentals:

```
(C# E G#)       # C# major
(C Eb G)        # C minor
(C E G Bb)      # C7 chord
```

## Chord Progressions

```
---
title: Simple Progression
time-signature: 4/4
---

(C E G)p (C E G)p
(D F A)p (D F A)p
(E G B)p (E G B)p
(F A ^C)p (G B ^D)p
(C E G)o
```

## Chords with Other Features

### With Dynamics

```
\f (C E G)p \p (D F A)p
```

### With Slurs

```
<~> (C E) (D F) (E G) (F A) </~>
```

### With Ties

```
(C E G)-(C E G)p    # Chord tied to chord
```

### In Tuplets

```
[(C E) (D F) (E G)]3/    # Triplet of dyads
```

## Examples

### Arpeggiated Then Block

```
---
title: Arpeggio to Chord
time-signature: 4/4
---

C/ E/ G/ ^C/ ^E/ ^G/ ^^C/ ^^E/
^^(C E G)o
```

### Voice Leading

```
---
title: Smooth Voice Leading
time-signature: 4/4
---

(C E G)p (B D G)p
(C E A)p (C E G)p
(B D G)p (C E G)p
(C E G)o
```

### Rhythm Variety

```
---
title: Mixed Rhythms
time-signature: 4/4
---

(C E G)/ (C E G)/ (D F A)/ (D F A)/
(E G B)p (F A ^C)/ (G B ^D)/
(C E G)o
```

## Chords vs. Chord Symbols

- **Chords `(C E G)`**: Specific notes played together (voicing)
- **Chord symbols `{Cmaj7}`**: Lead sheet notation (see [Chord Symbols](/harmony/chord-symbols/))

You can use both together:

```
{C}:(C E G)p     # C chord symbol with specific voicing
```
