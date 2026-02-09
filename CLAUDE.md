# Gen - Music Notation Language

Gen is a text-based music notation language that compiles to MusicXML for rendering as sheet music.

## Project Structure

```
gen/
├── packages/
│   ├── gen-compiler/     # Rust compiler (parses .gen → MusicXML)
│   ├── gen-scores/       # Embedded score library
│   └── gen-ui/           # Tauri + React desktop application
├── gen-docs/             # Language documentation
└── target/               # Rust build artifacts
```

## Packages

### gen-compiler
The core Rust compiler that parses Gen syntax and outputs MusicXML.

**Key modules:**
- `ast.rs` - Type definitions (Note, Measure, Score, Metadata, etc.)
- `lexer.rs` - Tokenizes Gen source code
- `parser.rs` - Parses tokens into AST, handles YAML metadata
- `semantic.rs` - Validates measure durations against time signature
- `musicxml.rs` - Generates MusicXML output
- `error.rs` - Error types with line/column info

**Public API:**
```rust
gen::compile(source: &str) -> Result<String, GenError>      // With validation
gen::compile_unchecked(source: &str) -> Result<String, GenError>  // Without validation
gen::parse(source: &str) -> Result<Score, GenError>
gen::validate(score: &Score) -> Result<(), GenError>
gen::to_musicxml(score: &Score) -> String
```

### gen-scores
Rust library that embeds `.gen` score files at compile time.

**Usage:**
- Place `.gen` files in `packages/scores/examples/`
- Scores are embedded via `build.rs` at compile time
- Access via `gen_scores::get_all_scores()` or `gen_scores::get_score(name)`

**To add a new score:**
1. Create a `.gen` file in `packages/scores/examples/`
2. Rebuild the project (`cargo build` in root or `pnpm tauri build` in gen-ui)

### gen-ui
Tauri v2 + React desktop application for editing and viewing Gen scores.

**Tech stack:**
- Tauri v2 (Rust backend)
- React + TypeScript (frontend)
- Tailwind CSS v4
- OpenSheetMusicDisplay (OSMD) for MusicXML rendering

**Key files:**
- `src/App.tsx` - Main application with editor and sheet music view
- `src/components/ui/sidebar.tsx` - Score browser sidebar
- `src-tauri/src/lib.rs` - Tauri commands (compile_gen, list_scores, etc.)

**Development:**
```bash
cd packages/gen-ui
pnpm install
pnpm tauri dev
```

## Gen Language Syntax

### Document Structure
YAML metadata **MUST** go at the **end** of the file (between `---` delimiters). Music comes first, metadata follows:

```
# CORRECT: Metadata at end (ALWAYS do this)
C D E F
G A B ^C
---
title: Song Title
composer: Composer Name
time-signature: 4/4
key-signature: G
tempo: 120
---
```

```
# WRONG: Metadata at beginning (do NOT do this)
# The parser accepts it, but all Gen code should use metadata at the END
---
title: Song Title
...
---
C D E F
```

**IMPORTANT:** When generating Gen code (MIDI import, MusicXML import, or any other code generation), metadata **ALWAYS** goes at the bottom. No exceptions.

**Tempo field:**
The `tempo` field accepts BPM with optional rhythm modifiers at the END:
- `tempo: 120` - Quarter note at 120 BPM (default)
- `tempo: 160p` - Half note at 160 BPM (quarter = 320 BPM)
- `tempo: 180/` - Eighth note at 180 BPM (quarter = 90 BPM)
- `tempo: 60o` - Whole note at 60 BPM (quarter = 240 BPM)
- `tempo: "120*"` - Dotted quarter at 120 BPM (quarter = 180 BPM, must quote)
- `tempo: "80p*"` - Dotted half at 80 BPM (quarter = 240 BPM, must quote)

**Written notation mode (for multi-part scores):**
The `written-notation` field controls how notes are interpreted for transposing instruments:
- `written-notation: concert` (default) - Notes are in concert pitch. A "C" for trumpet sounds as C.
- `written-notation: transposed` - Notes are as written on each instrument's part. A "C" for trumpet IS C on the page (sounds Bb). This is useful when transcribing from conductor's scores where parts are already transposed.

**Key signatures support both major and minor keys:**
- Major keys: `C`, `G`, `D`, `A`, `E`, `B`, `F#`, `C#`, `F`, `Bb`, `Eb`, `Ab`, `Db`, `Gb`, `Cb`
- Minor keys: Add 'm' suffix (e.g., `Am`, `Em`, `Dm`, `Cm`, `F#m`, `Bbm`, `Ebm`)
- Sharp/flat count: `#`, `##`, `###` (sharps) or `bb`, `bbb`, `bbbb` (flats)

### Note Format
`[dynamic][octave][note][accidental][rhythm][dot][articulation(s)]`

**Octave modifiers (at BEGINNING):**
- `^` = octave up, `^^` = two octaves up
- `_` = octave down, `__` = two octaves down

**Notes:** `A B C D E F G` or `$` for rest

**Accidentals (after note name):**
- `#` = sharp, `b` = flat, `%` = natural (explicitly cancel key signature or sticky accidental)

**Sticky Accidentals (like real sheet music):**
- An accidental on a note applies to all subsequent notes of the **same pitch** (name + octave) within the **same measure**
- `F# F F` → all three F notes are F# (only first shows the sharp symbol)
- `F# F% F` → F#, F natural, F natural (the `%` cancels the sticky accidental)
- `F# ^F` → F# (middle octave), F natural (high octave) - different octaves are independent
- Accidentals reset at measure boundaries (new measure = start fresh)
- Use `%` to explicitly show a natural sign when needed

**Rhythm modifiers (at END):**
- (none) = quarter note
- `/` = eighth note
- `//` = sixteenth note
- `///` = 32nd note
- `p` = half note
- `o` = whole note
- `*` = dotted (always at end, after rhythm)

### Ties
Ties connect two notes together, combining their durations. Use `+` after a note to tie it to the following note.

**Syntax:**
```
C+D         # C tied to D (durations combine)
C/+D/       # Eighth C tied to eighth D
C+D+E       # Chained ties: C to D to E
```

**Ties across measures:**
```
C D E F+    # F ties across the barline
G A B ^C    # G receives the tie from F
```

**Key points:**
- The `+` symbol means "add" - tying durations together
- Ties work with any rhythm modifier
- Ties can chain across multiple notes
- Ties work with chords: `(C E G)+`

### Articulations
Articulations mark how notes should be played (attack, duration, emphasis). They come AFTER the rhythm modifier and can be stacked.

**Full note format:** `[dynamic][octave]NOTE[accidental][rhythm][dot][articulation(s)]`

**Available articulations:**
- `.` = Staccato (short, detached)
- `!` = Accent (emphasized attack)
- `-` = Tenuto (held for full value)
- `` ` `` = Marcato (strong accent with full value)

**Syntax:**
```
C.          # Staccato quarter note
C!          # Accented quarter note
C-          # Tenuto quarter note
C`          # Marcato quarter note
C/.         # Staccato eighth note
C!.         # Accent + staccato (stackable)
^C#/-       # Octave up, C#, eighth, tenuto
```

**On chords and groups:**
```
(C E G)!    # Accented chord
[C D E].    # All three notes get staccato
```

**Behavior:**
- Articulations are per-note (do NOT persist)
- Multiple articulations can stack (e.g., `C!.` = accent + staccato)
- Articulations on bracket groups apply to all notes in the group

### Dynamics
Dynamics use backslash prefix syntax (LilyPond-inspired) and come BEFORE the note:

```
\mf C D E F     # mezzo-forte applies to C and persists through F
\p G A B        # piano starts at G
\ff ^Cp         # fortissimo on high C half note
```

**Full format with dynamics:** `[dynamic][octave][note][accidental][rhythm][dot][articulation(s)]`

**Syntax:** `\` followed by dynamic marking
- `\ppp` - pianississimo
- `\pp` - pianissimo
- `\p` - piano
- `\mp` - mezzo-piano
- `\mf` - mezzo-forte
- `\f` - forte
- `\ff` - fortissimo
- `\fff` - fortississimo

**Behavior:**
- Dynamics persist until the next dynamic marking (just like real music)
- A dynamic applies to the note immediately following it
- Can be combined with all other modifiers: `\f ^C#/` = forte, octave up, C#, eighth note

**CRITICAL - Octave System (ALWAYS ABSOLUTE):**
- **The octave range is ALWAYS C through B, regardless of key signature**
- **Base octave (no modifier): C D E F G A B** - this is the "middle" octave
- **High octave (^ modifier): ^C ^D ^E ^F ^G ^A ^B** - this is one octave up
- **Low octave (_ modifier): _C _D _E _F _G _A _B** - this is one octave down
- **The octave ALWAYS "resets" at C** - so B to ^C is going up, but ^B to ^C is staying in the same octave
- **Key signature does NOT affect octave boundaries** - even in F major or Eb minor, the octave break is still at C
- Example: A melody that goes G A B ^C ^D is going up through the octave break at C
- Example: In "Happy Birthday", the sustained "you" notes are ^C, ^D because they're above B
- Example: If jumping from high notes to low, you might go ^E ^D ^C B A G (going down through octaves)

### Examples
```
C           # C quarter note
E/          # E eighth note
Gp          # G half note
_Ab/        # Ab eighth note, one octave down
^F#//       # F# sixteenth note, one octave up
$           # quarter rest
$/          # eighth rest
Gp*         # G dotted half note
\mf C       # C quarter note, mezzo-forte
\ff ^Cp     # high C half note, fortissimo
C.          # C staccato quarter note
C!          # C accented quarter note
C-          # C tenuto quarter note
C`          # C marcato quarter note
C+D         # C tied to D (durations combine)
C!.         # C with accent + staccato (stacked)
```

### Key Changes
Change the key signature in the middle of a piece:
```
@key:G      # Change to G major (1 sharp)
@key:Bb     # Change to Bb major (2 flats)
@key:##     # Change to 2 sharps (D major)
```

**Placement:** At the beginning of a measure
**Effect:** Changes key signature from this point forward
**Works with:** All key notation (key names or sharp/flat count)
**Transposition:** Automatically transposes for instrument groups

### Tempo Changes
Change the tempo in the middle of a piece:
```
@tempo:140      # Change to 140 BPM (quarter note)
@tempo:100p     # Change to 100 BPM (half note)
@tempo:90*      # Change to 90 BPM (dotted quarter)
```

**Placement:** At the beginning of a measure
**Effect:** Changes tempo from this point forward
**Syntax:** Same as YAML `tempo` field (BPM followed by optional rhythm modifiers)

### Time Signature Changes
Change the time signature in the middle of a piece:
```
@time:3/4       # Change to 3/4 time
@time:6/8       # Change to 6/8 time
@time:2/2       # Change to cut time
```

**Placement:** At the beginning of a measure
**Effect:** Changes time signature from this point forward
**Note:** Measure validation will use the new time signature

### Combined Mid-Score Changes
Multiple annotations can be combined on the same line:
```
@key:G @tempo:140 @time:3/4 C D E
```
This changes key to G major, tempo to 140 BPM, and time signature to 3/4 all at once.

### Bracket Groups
Groups apply modifiers to multiple notes at once. Octave goes BEFORE the bracket, rhythm and tuplet go AFTER.

**Rhythm grouping:**
- `[C D E F]//` = `C// D// E// F//` (all sixteenth notes)

**Tuplets:**
- `[C D E]3` = quarter note triplet (3 notes in time of 2)
- `[C D E]3/` = eighth note triplet

**Octave modifiers on groups:**
- `^[A B C D]` = `^A ^B ^C ^D` (all notes up one octave)
- `^[A B C D]/` = `^A/ ^B/ ^C/ ^D/` (eighth notes, all up one octave)
- `^[C D E]3` = quarter note triplet, all up one octave
- `^[C D E]3/` = eighth note triplet, all up one octave

Group octave modifiers are applied **after** individual note modifiers:
- `^[^A B _C]` results in ^^A, ^B, C (middle)

### XML-Style Operators
Gen uses XML-style operators `<X>` and `</X>` for marking ranges in music notation.

#### Slurs
Slurs (legato) use `<~>` to start and `</~>` to end. Alternatively, `<slur>` and `</slur>` can be used:

**Syntax:**
```
<~> C D E </~>           # Slurred quarter notes
<~> C/ D/ E/ </~>        # Slurred eighth notes
<~> [C D E]3/ </~>       # Slurred eighth note triplet
<~> [C D E]// F G </~>   # Slur containing a rhythm group and individual notes

# Alternative syntax:
<slur> C D E </slur>     # Same as <~> C D E </~>
```

**Cross-measure slurs:**
```
<~> C D E F              # Slur starts in measure 1
G A B C </~>             # Slur ends in measure 2
```

**Key points:**
- First element after `<~>` gets `slur_start`, element before `</~>` gets `slur_stop`
- Can span multiple measures
- Can contain individual notes, chords `()`, and bracket groups `[]`
- Ties work inside slurs: `<~> C+D E </~>` = slur with tie from C to D

#### Piano Pedal
Piano sustain pedal uses `<ped>` to start and `</ped>` to end:

**Syntax:**
```
<ped> C D E F </ped>     # Pedal marking over four notes
<ped> Co </ped>          # Pedal for a whole note
```

**Combined with slurs:**
```
<ped> <~> C D E </~> F </ped>  # Slur inside pedal marking
```

**Key points:**
- Produces "Ped." symbol at start and "*" symbol at end in notation
- Can span multiple measures
- Can be combined with other operators

### Simultaneous Notes (Chords)
Play multiple notes at the same time using parentheses:

**Syntax:**
```
(C E G)       # Quarter note chord (C major triad)
(C E G)p      # Half note chord
(C E G)/     # Eighth note chord
(C ^E G)      # Chord with mixed octaves (C4, E5, G4)
^(C E G)      # All notes shifted up one octave
(C# E G#)     # Accidentals on individual notes
```

**Key points:**
- Parentheses `()` = vertical (simultaneous notes at same time)
- Brackets `[]` = horizontal (modifiers across sequential notes)
- Rhythm modifier applies to entire chord: `(C E G)p` = all notes are half note duration
- Each note can have its own octave: `(C ^E G)` = C4, E5, G4
- Group octave modifier shifts all: `^(C E G)` = C5, E5, G5

**Examples:**
```
(C E G) (D F A) (E G B) (F A C)  # Four quarter note chords
[(C E) (D F)]//                   # Two sixteenth note chords (in bracket group)
(C E G)o                          # Whole note C major chord
```

### Measure Octave Modifiers
Apply octave shift to ALL notes in a measure:
- `A B C D @:^` = `^A ^B ^C ^D` (all notes up one octave)
- `@:_`, `@:^^`, `@:__` also supported
- Stacks with individual and group modifiers: `^[A B] @:^` results in all notes ^^
- Similar to instrument group modifiers (@Eb:^) but affects all notes

### Chord Symbols
Add chord symbols (lead sheet notation) above notes using curly braces:

**Syntax:**
```
{Cmaj7}:G B D     # Attached - chord inherits G's duration
{Cmaj7} G B D     # Standalone - chord has whole note duration (default)
{Am7}p G B D      # Standalone - chord has half note duration
{F}/ G B D        # Standalone - chord has eighth note duration
```

**Rule:**
- `:` after `}` = attached (chord inherits the note's duration for playback)
- No `:` = standalone with its own duration (default whole note, or specify with rhythm modifier)

**Chord notation:**
- Root note: `C`, `D`, `E`, `F`, `G`, `A`, `B`
- Accidentals: `#` (sharp), `b` (flat) - e.g., `{F#}`, `{Bb7}`
- Quality: `m` (minor), `maj7`, `7`, `m7`, `dim`, `aug`, etc.
- Slash chords: `{C/E}` (C major with E in bass)

**Examples:**
```
{C} C E G         # C major chord, whole note duration
{Am7}:Gp E D      # Am7 attached to Gp, inherits half note duration
{Dm7} [C E A]/    # Dm7 whole note, eighth note arpeggio
{G7}p {C} G       # G7 half note, then C whole note on G
```

### Voice Continuation (Multiple Voices)
Add multiple simultaneous voices with different rhythms using `&&`:

**Syntax:**
```
Cp Cp
&& G/ G/ G/ G/ G/ G/ G/ G/
```

**How it works:**
- Line starting with `&&` = "add this voice to the previous measure"
- Each voice must fill the measure duration independently
- Multiple `&&` lines stack additional voices (voice 2, 3, 4...)
- No `&&` after voices = return to single voice

**Examples:**
```
# Voice 1: 2 half notes, Voice 2: 8 eighth notes
Cp Cp
&& G/ G/ G/ G/ G/ G/ G/ G/

# Three voices
Co
&& Ep Ep
&& G/ G/ G/ G/ G/ G/ G/ G/

# Voice split then return to unison
Cp Cp
&& G/ G/ G/ G/
C D E F               # Back to single voice
```

**Validation:**
- Each voice is validated independently against the time signature
- If voice 2 duration doesn't match the measure, you get an error like:
  "Voice 2 duration mismatch: expected 4 beats, got 2 beats"

**MusicXML Output:**
- Generates proper `<voice>` tags (1, 2, 3, etc.)
- Uses `<backup>` elements to rewind between voices

## Building

### Full project
```bash
cargo build --release
```

### Just the compiler
```bash
cd packages/gen-compiler
cargo build --release
```

### Desktop app
```bash
cd packages/gen-ui
pnpm install
pnpm tauri build
```

## Testing the Compiler

```bash
cd packages/gen-compiler
cargo run -- path/to/score.gen > output.musicxml
```

Or use the library:
```rust
let musicxml = gen::compile(source)?;
```

## Common Tasks

### Add a new metadata field
1. Add field to `RawMetadata` in `ast.rs`
2. Add parsed field to `Metadata` struct
3. Update parser in `parser.rs` to handle the field
4. Update `musicxml.rs` if it affects XML output
5. Update documentation in `gen-docs/src/content/docs/`

### Add a new rhythm modifier
1. Update `lexer.rs` to recognize the token
2. Update `Duration` enum in `ast.rs`
3. Update parser in `parser.rs`
4. Update `musicxml_type()` in `ast.rs`
5. Update documentation

## UI Guidelines

### Tailwind CSS Colors
When fixing styling issues in components (e.g., missing colors, black outlines), edit the component's Tailwind classes directly rather than adding new CSS variables to `index.css`. Use existing theme colors like `border-border`, `bg-background`, `text-foreground`, `focus-visible:border-primary`, etc.
