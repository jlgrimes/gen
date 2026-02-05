---
title: Multi-Part Scores
description: Writing for multiple instruments in Gen
sidebar:
  order: 3
---

Gen supports writing music for multiple instruments with automatic transposition for Bb, Eb, and F instruments.

## Basic Multi-Part Structure

Define parts with `@part:instrument`, one per line:

```
---
title: Duet
time-signature: 4/4
---

@part:trumpet C D E F
@part:trombone G A B ^C
```

Each `@part:` line defines one measure for that instrument.

## Part Continuation

Use `\\` to continue all parts to the next measure:

```
@part:trumpet C D E F
@part:trombone G A B ^C

\\ E F G A
\\ B ^C ^D ^E

\\ ^C ^D ^E ^F
\\ ^E ^F ^G ^A
```

The `\\` lines are paired in order with the original `@part:` definitions:
- First `\\` continues trumpet
- Second `\\` continues trombone

## Supported Instruments

### Concert Pitch (C)

| Instrument | Clef | Gen Name |
|------------|------|----------|
| Flute | Treble | `flute` |
| Oboe | Treble | `oboe` |
| Bassoon | Bass | `bassoon` |
| Trombone | Bass | `trombone` |
| Tuba | Bass | `tuba` |
| Piano | Grand | `piano` |
| Violin | Treble | `violin` |
| Viola | Alto | `viola` |
| Cello | Bass | `cello` |
| Bass | Bass | `bass` |
| Guitar | Treble | `guitar` |

### Bb Instruments

Transpose down a major 2nd (written C sounds as Bb):

| Instrument | Clef | Gen Name |
|------------|------|----------|
| Bb Trumpet | Treble | `trumpet` |
| Bb Clarinet | Treble | `clarinet` |
| Soprano Sax | Treble | `soprano-sax` |
| Tenor Sax | Treble | `tenor-sax` |

### Eb Instruments

| Instrument | Clef | Gen Name |
|------------|------|----------|
| Alto Sax | Treble | `alto-sax` |
| Baritone Sax | Treble | `baritone-sax` |

### F Instruments

| Instrument | Clef | Gen Name |
|------------|------|----------|
| French Horn | Treble | `french-horn` |

## Piano (Grand Staff)

For piano, specify treble and bass staves separately:

```
@part:piano:treble ^C ^E ^G ^^C
@part:piano:bass C E G ^C

\\ ^^D ^^E ^^F ^^G
\\ ^D ^E ^F ^G
```

## Written Notation Mode

The `written-notation` metadata field controls how notes are interpreted:

### Concert Mode (Default)

```
---
written-notation: concert
---

@part:trumpet C D E F
```

Notes are in **concert pitch**. A `C` for trumpet sounds as C concert and displays as D on the trumpet part.

### Transposed Mode

```
---
written-notation: transposed
---

@part:trumpet C D E F
```

Notes are **as written** on the part. A `C` for trumpet IS C on the page (sounds as Bb). Use this when transcribing from conductor's scores where parts are already transposed.

## Mod Points

Mod points let you write instrument-specific octave adjustments on a single line:

```
C D E F @Bb:^ @Eb:_
```

This means:
- Bb instruments play one octave up
- Eb instruments play one octave down
- Concert pitch instruments play as written

### Mod Point Syntax

| Syntax | Meaning |
|--------|---------|
| `@Bb:^` | Bb instruments up one octave |
| `@Bb:_` | Bb instruments down one octave |
| `@Eb:^` | Eb instruments up one octave |
| `@Eb:_` | Eb instruments down one octave |
| `@F:^` | F instruments up one octave |
| `@F:_` | F instruments down one octave |

## Measure Octave Modifiers

Shift all notes in a measure regardless of instrument:

```
@part:trumpet C D E F @:^
@part:trombone G A B ^C @:_
```

- `@:^` shifts all notes up one octave
- `@:_` shifts all notes down one octave
- `@:^^` and `@:__` for two octaves

## Examples

### Brass Quartet

```
---
title: Brass Quartet
time-signature: 4/4
key-signature: Bb
tempo: 100
---

@part:trumpet ^Bbp ^Dp
@part:trumpet Fp Ap
@part:french-horn Dp Fp
@part:trombone Bbp Dp

\\ ^Fp ^Ep ^Dp ^C
\\ Ap Gp Fp Eb
\\ Fp Ebp Dp C
\\ Dp Cp Bbp Ab

\\ ^Bbo
\\ Fo
\\ Do
\\ Bbo
```

### Woodwind Trio

```
---
title: Woodwind Trio
time-signature: 4/4
key-signature: G
---

@part:flute ^G ^A ^B ^^C
@part:clarinet ^D ^E ^F# ^G
@part:bassoon G A B ^C

\\ ^^D ^^E ^^F# ^^G
\\ ^A ^B ^^C ^^D
\\ ^D ^E ^F# ^G

\\ ^^Go
\\ ^^Do
\\ ^Go
```

### Lead Sheet with Mod Points

```
---
title: Jazz Lead Sheet
time-signature: 4/4
swing: /
---

{Cmaj7} C E G B @Bb:^ @Eb:_
{Am7} A ^C ^E ^G @Bb:^ @Eb:_
{Dm7} D F A ^C @Bb:^ @Eb:_
{G7} G B ^D ^F @Bb:^ @Eb:_
```

## Tips

1. **Keep parts aligned**: Each measure should have the same number of `\\` lines as `@part:` definitions
2. **Use blank lines**: Separate measures with blank lines for readability
3. **Concert pitch by default**: Unless transcribing transposed parts, write in concert pitch
4. **Check instrument names**: Use exact names like `trumpet`, `alto-sax`, `french-horn`
