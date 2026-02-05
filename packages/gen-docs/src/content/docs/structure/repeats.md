---
title: Repeats
description: Repeat signs and endings in Gen
sidebar:
  order: 1
---

Mark sections to repeat using repeat signs and endings.

## Basic Repeats

Use `||:` to start a repeat and `:||` to end it:

```
||: C D E F
G A B ^C :||
```

- `||:` at the **start** of a measure begins a repeat
- `:||` at the **end** of a measure ends a repeat

The section plays twice.

## First and Second Endings

Use `1.` and `2.` for different endings:

```
||: C D E F
G A B ^C
1. ^D ^E ^F ^G :||    # First time through
2. ^C B A Gp          # Second time through
```

### Rules

- `1.` must end with `:||`
- `2.` must immediately follow `1.`
- `2.` cannot have a repeat sign

## Repeat Without Start

If you don't have `||:`, the repeat goes back to the beginning:

```
C D E F
G A B ^C :||    # Repeats from the beginning
```

## Examples

### Simple Repeat

```
---
title: Repeated Section
time-signature: 4/4
---

||: C D E F
G A B ^C
^D ^E ^F ^G :||
^Go
```

### With Endings

```
---
title: Two Endings
time-signature: 4/4
---

||: C D E F
G A B ^C
1. ^D ^E ^F ^G :||
2. ^C B A Gp
F E D C
Co
```

### Multiple Repeated Sections

```
---
title: A-B-A Form
time-signature: 4/4
---

||: C D E F :||
||: G A B ^C :||
C D E F
Co
```

### Full Song Structure

```
---
title: Verse-Chorus
time-signature: 4/4
---

# Intro
C D E F

# Verse (repeated)
||: G A B ^C
^D ^E ^F ^G
1. ^G ^F ^E ^D :||
2. ^Go

# Chorus
^C ^D ^E ^F
^G ^A ^B ^^C
^^Co
```

## Nested Repeats

Gen does not support nested repeats. Use separate repeated sections:

```
# This works:
||: C D E F :||
||: G A B ^C :||

# NOT supported:
||: C D ||: E F :|| G A :||
```

## Pickups with Repeats

Pickup measures work with repeats:

```
---
time-signature: 4/4
---

@pickup C/ D/
||: E F G A
B ^C ^D ^E :||
^Fo
```
