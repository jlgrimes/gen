---
title: Notes
description: Basic note names and rests in Gen
sidebar:
  order: 1
---

Notes are the foundation of Gen. Each note is a letter from A to G.

## Note Names

The seven note names:

| Note | Name |
|------|------|
| `C` | C |
| `D` | D |
| `E` | E |
| `F` | F |
| `G` | G |
| `A` | A |
| `B` | B |

```
C D E F G A B ^C
```

## Note Anatomy

A complete note can have multiple parts:

```
\mf ^Ab/
│   │││└─ Rhythm: / = eighth note
│   ││└── Accidental: b = flat
│   │└─── Note name: A
│   └──── Octave: ^ = one octave up
└──────── Dynamic: \mf = mezzo-forte
```

**Format:** `[dynamic][octave][note][accidental][rhythm]`

Only the note name is required. Everything else is optional.

## Rests

Use `$` for rests:

```
C D $ F      # Quarter rest on beat 3
C $/ $/ D    # Two eighth rests
$o           # Whole rest
$p           # Half rest
```

Rests accept rhythm modifiers but not pitch modifiers.

## Examples

### Simple Melody

```
---
title: Simple Melody
time-signature: 4/4
---

C D E F
G A B ^C
^C B A G
F E D C
```

### With Rests

```
---
title: With Rests
time-signature: 4/4
---

C D E $
$ F G A
B $ $ ^C
^C B A G
```
