---
title: Metadata
description: Document metadata and settings in Gen
sidebar:
  order: 4
---

Gen documents can include YAML metadata at the beginning or end, enclosed in `---` markers.

## Basic Structure

```
---
title: My Song
composer: Artist Name
time-signature: 4/4
key-signature: G
tempo: 120
---

G A B ^C
```

Or metadata at the end:

```
G A B ^C

---
title: My Song
composer: Artist Name
---
```

## All Metadata Fields

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `title` | String | (none) | Song title |
| `composer` | String | (none) | Composer/artist name |
| `time-signature` | String | `4/4` | Time signature |
| `key-signature` | String | `C` | Key signature |
| `tempo` | String | `120` | Tempo in BPM |
| `swing` | String | (none) | Swing feel |
| `written-notation` | String | `concert` | Notation mode for multi-part |

## title

The song title, displayed in the score header:

```yaml
title: Ode to Joy
```

## composer

The composer or artist name:

```yaml
composer: Ludwig van Beethoven
```

## time-signature

The time signature as a fraction:

```yaml
time-signature: 4/4
time-signature: 3/4
time-signature: 6/8
time-signature: 2/2
time-signature: 5/4
time-signature: 7/8
```

## key-signature

The key signature. Accepts key names or sharp/flat counts.

### Major Keys

```yaml
key-signature: C      # No sharps/flats
key-signature: G      # 1 sharp
key-signature: D      # 2 sharps
key-signature: A      # 3 sharps
key-signature: E      # 4 sharps
key-signature: B      # 5 sharps
key-signature: F#     # 6 sharps
key-signature: C#     # 7 sharps
key-signature: F      # 1 flat
key-signature: Bb     # 2 flats
key-signature: Eb     # 3 flats
key-signature: Ab     # 4 flats
key-signature: Db     # 5 flats
key-signature: Gb     # 6 flats
key-signature: Cb     # 7 flats
```

### Minor Keys

Add `m` suffix:

```yaml
key-signature: Am     # A minor (no sharps/flats)
key-signature: Em     # E minor (1 sharp)
key-signature: Bm     # B minor (2 sharps)
key-signature: F#m    # F# minor (3 sharps)
key-signature: Dm     # D minor (1 flat)
key-signature: Gm     # G minor (2 flats)
key-signature: Cm     # C minor (3 flats)
```

### By Sharp/Flat Count

```yaml
key-signature: "#"     # 1 sharp (needs quotes)
key-signature: "##"    # 2 sharps
key-signature: "###"   # 3 sharps
key-signature: bb      # 2 flats
key-signature: bbb     # 3 flats
```

## tempo

Tempo in BPM, optionally specifying which note gets the beat.

### Basic Tempo

```yaml
tempo: 120           # Quarter note = 120 BPM
```

### With Rhythm Modifier

The rhythm modifier goes **after** the BPM:

```yaml
tempo: 120           # Quarter note = 120 (default)
tempo: 160p          # Half note = 160 BPM
tempo: 180/          # Eighth note = 180 BPM
tempo: 60o           # Whole note = 60 BPM
```

### Dotted Note Tempos

Use quotes for dotted tempos:

```yaml
tempo: "120*"        # Dotted quarter = 120 BPM
tempo: "80p*"        # Dotted half = 80 BPM
```

## swing

Adds swing feel to the playback and notation.

```yaml
swing: /             # Swing eighth notes (jazz)
swing: //            # Swing sixteenth notes (funk)
```

## written-notation

Controls how notes are interpreted for transposing instruments in multi-part scores.

```yaml
written-notation: concert      # Notes are concert pitch (default)
written-notation: transposed   # Notes are as written on parts
```

See [Multi-Part Scores](/structure/multi-part/) for details.

## Complete Example

```yaml
---
title: Jazz Ballad
composer: Example Artist
time-signature: 4/4
key-signature: Bb
tempo: "72*"
swing: /
---

{Bbmaj7}:Bbp {Cm7}:Cp
{Dm7}:Dp {G7}:Gp
```

## YAML Tips

1. **Quotes**: Use quotes for values with special characters:
   ```yaml
   key-signature: "F#"    # Sharp is YAML comment char
   tempo: "120*"          # Asterisk needs quoting
   ```

2. **No quotes needed** for simple values:
   ```yaml
   title: My Song
   tempo: 120
   key-signature: G
   ```

3. **Colons in values** need quotes:
   ```yaml
   title: "Song: Part 1"
   ```
