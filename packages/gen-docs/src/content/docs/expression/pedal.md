---
title: Piano Pedal
description: Sustain pedal markings in Gen
sidebar:
  order: 4
---

Mark sustain pedal sections for piano using XML-style tags.

## Basic Pedal

Use `<ped>` to start and `</ped>` to end a pedal marking:

```
<ped> C D E F </ped>     # Pedal over four notes
<ped> Co </ped>          # Pedal for a whole note
```

This produces "Ped." symbol at start and "*" symbol at end in notation.

## Pedal Across Measures

Pedal can span multiple measures:

```
<ped> C E G ^C           # Pedal starts
^E ^G ^^C ^^E </ped>     # Pedal ends
```

## Combined with Slurs

Pedal and slurs can be combined:

```
<ped> <~> C D E </~> F </ped>  # Slur inside pedal
<ped> <~> C D E F </~> </ped>  # Slur matches pedal
```

## Multiple Pedal Sections

Use separate pedal markings for pedal changes:

```
<ped> C E G ^C </ped> <ped> ^D ^F ^A ^^D </ped>
```

## Examples

### Arpeggiated Chords

```
---
title: Pedaled Arpeggios
time-signature: 4/4
---

<ped> C/ E/ G/ ^C/ ^E/ ^G/ ^^C/ ^^E/ </ped>
<ped> ^^D/ ^^B/ ^G/ ^D/ B/ G/ D/ _B/ </ped>
<ped> _C/ _E/ _G/ C/ E/ G/ ^C/ ^E/ </ped>
<ped> ^Go </ped>
```

### With Dynamics

```
---
title: Expressive Piano
time-signature: 4/4
---

<ped> \p C E G ^C </ped>
<ped> \mf ^D ^F# ^A ^^D </ped>
<ped> \f ^^E ^^G# ^^B ^^^E </ped>
<ped> \ff ^^^Eo </ped>
```

### Chord Progression

```
---
title: Pedaled Chords
time-signature: 4/4
---

<ped> (C E G)p (C E G)p </ped>
<ped> (D F A)p (D F A)p </ped>
<ped> (E G B)p (E G B)p </ped>
<ped> (F A ^C)o </ped>
```

## Piano Grand Staff

When writing for piano with separate staves, pedal typically applies to both:

```
---
title: Piano Piece
time-signature: 4/4
---

@part:piano:treble <ped> ^C ^E ^G ^^C </ped>
@part:piano:bass <ped> C E G ^C </ped>
```
