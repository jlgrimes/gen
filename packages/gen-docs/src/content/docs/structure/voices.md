---
title: Multiple Voices
description: Writing multiple simultaneous voice lines in Gen
sidebar:
  order: 2
---

Add multiple simultaneous voices with different rhythms using `&&`.

## Basic Voices

The `&&` at the start of a line means "add this voice to the previous measure":

```
Cp Cp
&& G/ G/ G/ G/ G/ G/ G/ G/
```

- Line without `&&` = voice 1 (primary voice)
- First `&&` line = voice 2
- Second `&&` line = voice 3, etc.

## Voice Structure

```
Co                    # Voice 1: whole note
&& Ep Ep              # Voice 2: two half notes
&& G/ G/ G/ G/ G/ G/ G/ G/  # Voice 3: eight eighth notes
```

All three voices play simultaneously, each filling the measure.

## Duration Validation

Each voice is validated independently - they must all fill the same measure duration:

```
# Both voices fill 4 beats in 4/4
Cp Cp                 # Voice 1: 2 + 2 = 4 beats
&& G G G G            # Voice 2: 1 + 1 + 1 + 1 = 4 beats
```

If a voice doesn't fill the measure, you'll get an error.

## Returning to Single Voice

Lines without `&&` return to single voice:

```
Cp Cp                 # Two voices
&& G/ G/ G/ G/ G/ G/ G/ G/
C D E F               # Back to single voice
```

## Examples

### Bach-Style Counterpoint

```
---
title: Two-Voice Counterpoint
time-signature: 4/4
---

Co
&& E/ F/ G/ A/ B/ ^C/ ^D/ ^E/

^Dp* ^C/
&& ^F/ ^E/ ^D/ ^C/ B/ A/ G/ F/

^Co
&& E/ D/ C/ _B/ _A/ _G/ _F/ _E/

_Dp* C/
&& _D/ _E/ _F/ _G/ _A/ _B/ C/ D/
```

### Melody with Accompaniment

```
---
title: Melody and Bass
time-signature: 4/4
---

^Cp ^Dp
&& C/ E/ G/ E/ C/ E/ G/ E/

^Ep ^Fp
&& C/ F/ A/ F/ C/ F/ A/ F/

^Go
&& C/ G/ B/ G/ C/ G/ B/ G/
```

### Three Voices

```
---
title: Three-Part Writing
time-signature: 4/4
---

^^Co
&& ^Ep ^Gp
&& C/ E/ G/ E/ C/ E/ G/ E/

^^Dp
&& ^Fp ^Ap
&& D/ F/ A/ F/ D/ F/ A/ F/

^^Eo
&& ^Gp ^Bp
&& E/ G/ B/ G/ E/ G/ B/ G/

^^Fo
&& ^Ap ^^Cp
&& F/ A/ ^C/ A/ F/ A/ ^C/ A/
```

### Voice Independence

Each voice can have its own articulations:

```
<~> ^C ^D ^E ^F </~>
&& C/ D/ E/ F/ G/ A/ B/ ^C/
```

## Piano Grand Staff

For piano with separate staves, use `@part:piano:treble` and `@part:piano:bass` instead of voices. See [Multi-Part](/structure/multi-part/).

## When to Use Voices

- **Voices**: Same instrument, different rhythmic lines (counterpoint, melody + accompaniment)
- **Grand staff**: Piano or organ with two staves
- **Multi-part**: Different instruments entirely
