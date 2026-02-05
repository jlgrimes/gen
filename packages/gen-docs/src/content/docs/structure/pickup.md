---
title: Pickup Measures
description: Incomplete measures at the beginning of a piece
sidebar:
  order: 5
---

Pickup measures (anacrusis) are incomplete measures at the beginning of a piece.

## Basic Pickup

Mark a pickup measure with `@pickup`:

```
---
title: Oh When The Saints
time-signature: 4/4
---

@pickup C/ D/ E/ F/
Go $ E/ D/
Co $ $ $
```

The `@pickup` annotation tells the compiler to skip duration validation for that measure.

## Syntax

Put `@pickup` at the beginning of the measure:

```
@pickup D/ E/     # Correct
D/ E/ @pickup     # Wrong - parser may not recognize it
```

## Examples

### Eighth Note Pickup

```
---
title: Happy Birthday
time-signature: 3/4
---

@pickup G/ G/
A G ^C
Bp $ G/ G/
A G ^D
^Cp
```

### Triplet Pickup

```
---
title: Beethoven's Fifth
time-signature: 2/4
---

@pickup [G G G]3/
Ebp*
@pickup [F F F]3/
Dp*
```

### Quarter Note Pickup

```
---
title: Star-Spangled Banner
time-signature: 3/4
key-signature: Bb
---

@pickup F/ D/
Bbp D F
^Bbp* ^A/ ^G
```

## Pickup with Repeats

Pickup measures work with repeats:

```
---
time-signature: 4/4
---

@pickup C/ D/
<repeat> E F G A
B ^C ^D ^E </repeat>
^Fo
```

## Pickup with Swing

When swing is enabled, pickup measures should still use whole beats for cleaner timing:

```
---
time-signature: 4/4
swing: /
---

@pickup [D/ E/ F/]3
G/ A/ Bb/ ^C/ ^D/ ^E/ ^F/ ^G/
```

## Multiple Pickups

You can have pickup measures at key changes or section starts:

```
---
time-signature: 4/4
key-signature: C
---

@pickup C/ D/
E F G A
B ^C ^D ^E

@key:G @pickup ^F#/ ^G/
^A ^B ^^C ^^D
^^E ^^F# ^^G ^^A
```
