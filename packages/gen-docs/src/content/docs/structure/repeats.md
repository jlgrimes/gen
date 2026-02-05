---
title: Repeats
description: Repeat signs and endings in Gen
sidebar:
  order: 1
---

Mark sections to repeat using repeat signs and endings.

## Basic Repeats

Use `<repeat>` to start a repeat and `</repeat>` to end it:

```
<repeat> C D E F
G A B ^C </repeat>
```

- `<repeat>` at the **start** of a measure begins a repeat
- `</repeat>` at the **end** of a measure ends a repeat

The section plays twice.

## First and Second Endings

Use `<end:1>` and `<end:2>` for different endings:

```
<repeat> C D E F
G A B ^C
<end:1> ^D ^E ^F ^G </repeat> </end:1>
<end:2> ^C B A Gp </end:2>
```

### Rules

- `<end:1>` must contain `</repeat>` before `</end:1>`
- `<end:2>` must immediately follow `</end:1>`
- `<end:2>` cannot have a repeat sign

## Repeat Without Start

If you don't have `<repeat>`, the repeat goes back to the beginning:

```
C D E F
G A B ^C </repeat>
```

## Examples

### Simple Repeat

```
---
title: Repeated Section
time-signature: 4/4
---

<repeat> C D E F
G A B ^C
^D ^E ^F ^G </repeat>
^Go
```

### With Endings

```
---
title: Two Endings
time-signature: 4/4
---

<repeat> C D E F
G A B ^C
<end:1> ^D ^E ^F ^G </repeat> </end:1>
<end:2> ^C B A Gp </end:2>
F E D C
Co
```

### Multiple Repeated Sections

```
---
title: A-B-A Form
time-signature: 4/4
---

<repeat> C D E F </repeat>
<repeat> G A B ^C </repeat>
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
<repeat> G A B ^C
^D ^E ^F ^G
<end:1> ^G ^F ^E ^D </repeat> </end:1>
<end:2> ^Go </end:2>

# Chorus
^C ^D ^E ^F
^G ^A ^B ^^C
^^Co
```

## Nested Repeats

Gen does not support nested repeats. Use separate repeated sections:

```
# This works:
<repeat> C D E F </repeat>
<repeat> G A B ^C </repeat>

# NOT supported:
<repeat> C D <repeat> E F </repeat> G A </repeat>
```

## Pickups with Repeats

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
