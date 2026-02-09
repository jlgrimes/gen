# The Philosophy of Gen

Gen is a text-based music notation language. This document explains why it exists and the thinking behind its design.

## Why Gen Exists

Music has a portability problem.

Traditional notation software locks your music inside proprietary formats and specific applications. Want to edit a score? You need the right software on the right device. Want to transpose for a different instrument? Open the app, click through menus, export again. Want to quickly jot down a musical idea on your phone? Good luck.

Text doesn't have this problem. Text works everywhere. You can write it on your phone, your tablet, your computer, in a terminal, in a web browser, in a notes app. Text is lightweight, portable, and universal.

Gen treats music the way programmers treat code: as plain text that compiles to a rendered output. A `.gen` file is the source code for sheet music.

## Design Principles

### Text as Universal Medium

Every electronic device can edit text. No special software required, no app store, no compatibility issues. This is the foundation of Gen's design.

You should be able to sketch a musical idea on your phone during a commute and polish it on your computer later. The file is just text.

### Musicians First, Code Second

Gen is a music notation language that happens to compile, not a programming language that happens to do music. The syntax is designed for people who read music, not people who read code.

If you understand standard music notation, you can learn Gen. Notes are letters (A-G), sharps and flats use familiar symbols (# and b), rhythms have simple modifiers. The learning curve should feel like learning a shorthand for something you already know.

### Minimal Syntax

Every symbol in Gen earns its place. The goal is the fewest keystrokes for the most common musical ideas.

- A note is a single letter: `C`
- An eighth note adds one character: `C/`
- A chord is notes in parentheses: `(C E G)`
- An octave shift is a single symbol: `^C`

The syntax draws from Markdown's philosophy: readable as plain text, meaningful when rendered. A Gen score like `C D E F` is immediately parseable by a musician without any rendering at all.

### Permissive by Default

Music composition is messy. Ideas come in fragments. Measures don't always add up while you're sketching.

Gen supports this workflow. The compiler can validate that your measures have correct durations, but it doesn't have to. You can work on incomplete ideas, experiment with fragments, and tighten things up when you're ready.

Strict validation is available when you need it. But the default mode lets you create.

### Open Standards

Gen compiles to MusicXML, the universal interchange format for music notation. Your music isn't locked into Gen's ecosystem. Any notation software that reads MusicXML can render a Gen score.

No vendor lock-in. Your music remains yours.

## Syntax Choices Explained

### Notes as Letters

`A B C D E F G` - the same letters musicians have used for centuries. No solfa, no numbers, no invented notation. If you can read a lead sheet, you can read Gen.

Rests use `$` because it's a single character that doesn't conflict with note names.

### Rhythm Modifiers

- `/` for eighth notes (visually "shorter")
- `//` for sixteenth (shorter still)
- `p` for half notes
- `o` for whole notes (looks round, like a whole note)
- `*` for dotted (added at the end)

One or two characters, always at the end of the note. `Cp*` is a dotted half note C. Compact and predictable.

### Octave Modifiers

- `^` shifts up (points up)
- `_` shifts down (points down)
- Stack them: `^^` for two octaves up

Octave modifiers come before the note: `^C` is C one octave up. The boundary is always at C, matching how musicians think about octaves regardless of key signature.

### Brackets vs. Parentheses

This is the one concept that might feel unfamiliar, but it maps to a fundamental musical distinction:

- **Parentheses `()` = vertical** - notes that sound together (chords)
- **Brackets `[]` = horizontal** - a group of sequential notes sharing modifiers

`(C E G)` is a chord. All three notes ring at once.

`[C D E F]//` is four sixteenth notes. The rhythm modifier applies to all of them.

Vertical vs. horizontal. Simultaneous vs. sequential.

### XML-Style Operators

Slurs, pedal markings, and other range-based notation use `<>` tags:

```
<~> C D E </~>     # slur
<ped> C D E </ped> # pedal
```

This syntax will feel familiar if you've worked with HTML or XML. Open a range, close it later. It's explicit about where things start and end, which matters when ranges span multiple measures.

## What Gen Is Not

Gen is not trying to replace professional engraving software. If you need precise control over every notehead position, beam angle, and text placement, use Finale or Dorico.

Gen is for getting music written down quickly and portably. It prioritizes creation speed and accessibility over publication-quality layout. The output is correct and readable, but "camera-ready" engraving isn't the goal.

Think of it like Markdown vs. InDesign. Both produce documents. They optimize for different things.

## The Vision

Gen aims to be the universal source format for sheet music.

One `.gen` file should be able to:
- Render to any instrument's transposition
- Display in concert pitch or written pitch
- Export to any notation software via MusicXML
- Be searched, versioned, and shared like code

A musician looking for "Fly Me to the Moon" for trumpet shouldn't have to hunt for a trumpet-specific PDF. They should be able to pull the Gen source and render it for their instrument.

A band director shouldn't need to manually transpose each part. The source contains the music; the rendering handles the instrumentation.

This is the promise of text-based music: write once, render anywhere.
