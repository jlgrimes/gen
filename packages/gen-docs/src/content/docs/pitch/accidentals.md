---
title: Accidentals
description: Sharps, flats, and naturals in Gen
sidebar:
  order: 3
---

Accidentals modify the pitch of a note. They go after the note name.

## Accidental Types

| Modifier | Result |
|----------|--------|
| `#` | Sharp (half step up) |
| `b` | Flat (half step down) |
| `##` | Double sharp (whole step up) |
| `bb` | Double flat (whole step down) |
| `%` | Natural (force natural sign) |

```
F#     # F sharp
Bb     # B flat
F##    # F double sharp (sounds like G)
Abb    # A double flat (sounds like G)
F%     # F natural (explicitly shows natural sign)
```

## Sticky Accidentals

Like real sheet music, accidentals "stick" within a measure. An accidental on a note applies to all subsequent notes of the **same pitch** (same note name AND octave) within the same measure.

```
F# F F          # All three are F# (only first shows the sharp)
F# ^F           # F# (middle), F natural (high) - different octaves
F# F% F         # F#, F natural, F natural (% cancels sticky)
```

### Measure Boundaries

Accidentals reset at measure boundaries:

```
F# G A B        # F is sharp in this measure
F G A B         # F is natural again (new measure)
```

## Key Signatures

When you set a key signature, notes automatically follow it:

```
---
key-signature: G    # One sharp (F#)
---

F G A B    # The F is automatically F#
F% G A B   # Force F natural with %
```

### Overriding Key Signature

Use explicit accidentals to override the key signature:

```
---
key-signature: F    # One flat (Bb)
---

B C D E    # B is automatically Bb
B% C D E   # Force B natural with %
```

## Key Signature Reference

### Major Keys

| Key | Sharps/Flats |
|-----|--------------|
| `C` | None |
| `G` | 1 sharp (F#) |
| `D` | 2 sharps (F#, C#) |
| `A` | 3 sharps (F#, C#, G#) |
| `E` | 4 sharps |
| `B` | 5 sharps |
| `F#` | 6 sharps |
| `C#` | 7 sharps |
| `F` | 1 flat (Bb) |
| `Bb` | 2 flats (Bb, Eb) |
| `Eb` | 3 flats |
| `Ab` | 4 flats |
| `Db` | 5 flats |
| `Gb` | 6 flats |
| `Cb` | 7 flats |

### Minor Keys

Add `m` suffix for minor keys:

| Key | Sharps/Flats | Relative Major |
|-----|--------------|----------------|
| `Am` | None | C |
| `Em` | 1 sharp | G |
| `Bm` | 2 sharps | D |
| `F#m` | 3 sharps | A |
| `Dm` | 1 flat | F |
| `Gm` | 2 flats | Bb |
| `Cm` | 3 flats | Eb |

### By Sharp/Flat Count

You can also specify key by count:

| Notation | Meaning |
|----------|---------|
| `#` | 1 sharp |
| `##` | 2 sharps |
| `###` | 3 sharps |
| `bb` | 2 flats |
| `bbb` | 3 flats |

## Key Changes

Change key mid-piece with `@key:`:

```
---
key-signature: C
---

C D E F              # C major
@key:G G A B ^C      # Now G major (F# in key)
@key:F F G A Bb      # Now F major (Bb in key)
```

## Examples

### Chromatic Scale

```
---
title: Chromatic Scale
time-signature: 4/4
key-signature: C
---

C C# D D#
E F F# G
G# A A# B
^C ^C# ^D ^D#
```

### Using Naturals

```
---
title: Courtesy Accidentals
time-signature: 4/4
key-signature: G
---

F# G A B         # F# from key signature
F% G A B         # F natural (courtesy reminder)
F# G A B         # Back to F#
```
