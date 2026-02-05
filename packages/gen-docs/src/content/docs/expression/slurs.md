---
title: Slurs
description: Legato phrasing with slurs in Gen
sidebar:
  order: 2
---

Slurs indicate legato playing (smooth, connected notes). Use XML-style tags to mark slur regions.

## Basic Slurs

Use `<~>` to start a slur and `</~>` to end it. Alternatively, you can use `<slur>` and `</slur>` for more readable notation:

```
<~> C D E F </~>           # Slurred quarter notes
<~> C/ D/ E/ F/ </~>       # Slurred eighth notes
<~> [C D E]3/ </~>         # Slurred eighth note triplet

# Alternative syntax using <slur>:
<slur> C D E F </slur>     # Same as <~> C D E F </~>
```

The slur connects from the first element after `<~>` to the element before `</~>`.

## Cross-Measure Slurs

Slurs can span multiple measures:

```
<~> C D E F              # Slur starts in measure 1
G A B ^C </~>            # Slur ends in measure 2
```

## Slurs with Chords

Slurs work with simultaneous notes (chords):

```
<~> (C E) (D F) (E G) (F A) </~>    # Slurred chord progression
```

## Slurs with Ties

Ties work inside slurs. The slur shows phrasing while the tie connects specific pitches:

```
<~> C-D E F </~>         # Slur over phrase, tie from C to D
```

## Slurs with Tuplets

```
<~> [C D E]3 </~>         # Slurred triplet
<~> [C D E]3/ [F G A]3/ </~>  # Slur over two triplets
```

## Multiple Slurs

You can have multiple separate slurs:

```
<~> C D E F </~> <~> G A B ^C </~>
```

## Examples

### Legato Melody

```
---
title: Smooth Melody
time-signature: 4/4
---

<~> C D E F </~> <~> G A B ^C </~>
<~> ^D ^C B A </~> <~> G F E D </~>
<~> C E G ^C </~> <~> ^E ^G ^^C ^G </~>
<~> ^E ^C G E </~> Co
```

### Long Phrase

```
---
title: Extended Phrase
time-signature: 4/4
---

<~> C D E F
G A B ^C
^D ^E ^F ^G </~>
^Go
```

### With Dynamics

```
---
title: Expressive Phrase
time-signature: 4/4
---

<~> \p C D E F </~>
<~> \mf G A B ^C </~>
<~> \f ^D ^E ^F ^G </~>
\ff ^Go
```

### Slurred Triplets

```
---
title: Flowing Triplets
time-signature: 4/4
---

<~> [C E G]3/ </~> <~> [E G ^C]3/ </~> <~> [G ^C ^E]3/ </~> <~> [^C ^E ^G]3/ </~>
<~> [^G ^E ^C]3/ </~> <~> [^E ^C G]3/ </~> <~> [^C G E]3/ </~> <~> [G E C]3/ </~>
```
