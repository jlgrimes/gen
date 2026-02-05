---
title: Octaves
description: Octave modifiers for pitch range in Gen
sidebar:
  order: 2
---

Gen uses an **absolute octave system** centered on middle C. Octave modifiers go before the note name.

## Octave Modifiers

| Modifier | Octave | Range |
|----------|--------|-------|
| `__` | 2 | Two octaves below middle |
| `_` | 3 | One octave below middle |
| *(none)* | 4 | Middle octave (contains middle C) |
| `^` | 5 | One octave above middle |
| `^^` | 6 | Two octaves above middle |

```
__C _C C ^C ^^C    # C in five different octaves
```

## Octave Boundaries

**The octave always resets at C**, regardless of key signature:

- Base octave: C D E F G A B
- Next octave up: ^C ^D ^E ^F ^G ^A ^B

This means going from B to the next C up requires changing octave:

```
G A B ^C ^D    # Ascending through the break at C
^D ^C B A G    # Descending through the break
```

## Common Patterns

### Ascending Scale

```
C D E F G A B ^C
```

### Descending Scale

```
^C B A G F E D C
```

### Arpeggio Spanning Octaves

```
C E G ^C ^E ^G ^^C
```

### Low Melody

```
_G _A _B C D E F G
```

### High Melody

```
^C ^D ^E ^F ^G ^A ^B ^^C
```

## Examples

| Example | Note | Octave |
|---------|------|--------|
| `C` | Middle C | 4 |
| `^C` | C above middle | 5 |
| `_C` | C below middle | 3 |
| `^^G` | G two octaves up | 6 |
| `__D` | D two octaves down | 2 |

### Full Range Example

```
---
title: Range Demonstration
time-signature: 4/4
---

__C __E __G _C
_E _G C E
G ^C ^E ^G
^^C ^^E ^^G ^^C
```

## Octave with Other Modifiers

Octave modifiers combine with accidentals and rhythms:

```
^F#/        # High F sharp, eighth note
_Bbp        # Low B flat, half note
^^C#o       # Very high C sharp, whole note
```
