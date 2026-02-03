//! # Public API
//!
//! This module contains the main entry points for the Gen compiler library.
//!
//! ## Compilation Functions
//!
//! - [`compile()`] - Full compilation with validation (recommended for complete scores)
//! - [`compile_unchecked()`] - Skip validation (useful for partial/incomplete scores)
//! - [`compile_with_options()`] - Custom clef, octave shift, and transposition
//! - [`compile_with_mod_points()`] - Instrument-specific rendering with mod points
//!
//! ## Typical Usage
//!
//! ```rust
//! use gen::compile;
//!
//! let source = r#"---
//! title: My Song
//! composer: Me
//! ---
//! C D E F
//! G A B ^C
//! "#;
//!
//! let musicxml = compile(source)?;
//! // Write to .musicxml file or render with notation software
//! # Ok::<(), gen::GenError>(())
//! ```
//!
//! ## Advanced Usage
//!
//! For transposing instruments or custom clefs:
//!
//! ```rust
//! use gen::{compile_with_options, Transposition};
//!
//! let source = "C D E F";
//!
//! // Compile for Bb clarinet (transposes down a major 2nd)
//! let musicxml = compile_with_options(
//!     source,
//!     "treble",
//!     0,
//!     Transposition::for_key("Bb")
//! )?;
//! # Ok::<(), gen::GenError>(())
//! ```

use crate::{
    parse, to_musicxml, to_musicxml_with_mod_points, to_musicxml_with_options,
    to_musicxml_with_display_pitch, validate, Clef, DisplayPitch,
    GenError, InstrumentGroup, Transposition,
    tab::{to_tab, format_tab, Tab},
};

/// Compile a Gen source string to MusicXML.
///
/// This is the main entry point for the library. It performs full compilation with validation.
///
/// # Pipeline
/// 1. Tokenize source with lexer
/// 2. Parse tokens into AST
/// 3. Validate AST (measure durations, repeats, endings)
/// 4. Generate MusicXML output
///
/// # Example
/// ```rust
/// use gen::compile;
///
/// let source = "C D E F";
/// let musicxml = compile(source)?;
/// // Write to .musicxml file or render
/// # Ok::<(), gen::GenError>(())
/// ```
///
/// # Errors
/// Returns [`GenError`] if parsing, validation, or generation fails.
pub fn compile(source: &str) -> Result<String, GenError> {
    let score = parse(source)?;
    validate(&score)?;
    Ok(to_musicxml(&score))
}

/// Compile without validation (useful for partial/incomplete scores).
///
/// Skips semantic validation, allowing compilation of scores with:
/// - Incomplete measures (duration doesn't match time signature)
/// - Unmatched repeat markers
/// - Invalid ending structures
///
/// # Example
/// ```rust
/// use gen::compile_unchecked;
///
/// // Incomplete measure (only 3 beats in 4/4 time)
/// let source = "C D E";
/// let musicxml = compile_unchecked(source)?;
/// # Ok::<(), gen::GenError>(())
/// ```
pub fn compile_unchecked(source: &str) -> Result<String, GenError> {
    let score = parse(source)?;
    Ok(to_musicxml(&score))
}

/// Compile with display pitch mode control.
///
/// # Parameters
/// - `source` - Gen source code
/// - `display_pitch` - "concert" or "transposed" to control how notes are displayed
///
/// When "concert", notes are displayed as concert pitch (what they sound like).
/// When "transposed", notes are displayed as written pitch (what the player reads).
pub fn compile_with_display_pitch(source: &str, display_pitch: &str) -> Result<String, GenError> {
    let score = parse(source)?;
    validate(&score)?;
    let dp = match display_pitch.to_lowercase().as_str() {
        "transposed" | "written" => DisplayPitch::Transposed,
        _ => DisplayPitch::Concert,
    };
    Ok(to_musicxml_with_display_pitch(&score, dp))
}

/// Compile with custom clef, octave shift, and transposition options.
///
/// # Parameters
/// - `source` - Gen source code
/// - `clef` - "treble" or "bass"
/// - `octave_shift` - Octave adjustment (-2 to +2)
/// - `transposition` - Optional transposition for instruments (Bb, Eb, F)
///
/// # Example
/// ```rust
/// use gen::{compile_with_options, Transposition};
///
/// let source = "C D E F";
///
/// // Bass clef, down one octave, for Bb instrument
/// let musicxml = compile_with_options(
///     source,
///     "bass",
///     -1,
///     Transposition::for_key("Bb")
/// )?;
/// # Ok::<(), gen::GenError>(())
/// ```
pub fn compile_with_options(
    source: &str,
    clef: &str,
    octave_shift: i8,
    transposition: Option<Transposition>,
) -> Result<String, GenError> {
    let score = parse(source)?;
    let clef = match clef {
        "bass" => Clef::Bass,
        "tab" => Clef::Tab,
        _ => Clef::Treble,
    };
    Ok(to_musicxml_with_options(
        &score,
        transposition,
        clef,
        octave_shift,
    ))
}

/// Compile Gen source to guitar tablature MusicXML.
///
/// Outputs MusicXML with TAB clef, 6-line staff, and string/fret technical notations.
/// The fingering algorithm prefers:
/// 1. Open strings (easiest to play)
/// 2. Same string as previous note (smooth playing)
/// 3. Same string as next note (look-ahead)
/// 4. Proximity to previous fret position
///
/// # Example
/// ```rust
/// use gen::compile_to_tab;
///
/// let source = r#"---
/// title: My Riff
/// time-signature: 4/4
/// key-signature: C
/// ---
/// C D E F
/// G A B ^C
/// "#;
///
/// let musicxml = compile_to_tab(source)?;
/// // Write to .musicxml file or render with notation software
/// # Ok::<(), gen::GenError>(())
/// ```
///
/// # Returns
/// MusicXML string with TAB clef notation
pub fn compile_to_tab(source: &str) -> Result<String, GenError> {
    let score = parse(source)?;
    Ok(to_musicxml_with_options(&score, None, Clef::Tab, 0))
}

/// Compile Gen source to guitar tablature, returning structured data.
///
/// Returns the [`Tab`] struct for programmatic access to string/fret positions.
/// Use [`compile_to_tab`] for MusicXML output.
///
/// # Example
/// ```rust
/// use gen::compile_to_tab_data;
///
/// let source = "C D E F";
/// let tab = compile_to_tab_data(source)?;
///
/// for measure in &tab.measures {
///     for note in &measure.notes {
///         if let Some(pos) = note.position {
///             println!("String {}, Fret {}", pos.string, pos.fret);
///         }
///     }
/// }
/// # Ok::<(), gen::GenError>(())
/// ```
pub fn compile_to_tab_data(source: &str) -> Result<Tab, GenError> {
    let score = parse(source)?;
    Ok(to_tab(&score))
}

/// Compile Gen source to ASCII guitar tablature (for terminal display).
///
/// # Example
/// ```rust
/// use gen::compile_to_ascii_tab;
///
/// let source = "C D E F";
/// let tab = compile_to_ascii_tab(source)?;
/// println!("{}", tab);
/// # Ok::<(), gen::GenError>(())
/// ```
pub fn compile_to_ascii_tab(source: &str) -> Result<String, GenError> {
    let score = parse(source)?;
    let tab = to_tab(&score);
    Ok(format_tab(&tab))
}

/// Compile with mod points support for instrument-specific octave shifts.
///
/// Mod points (`@Eb:^`, `@Bb:_`) allow different instruments to render the same
/// score with different octave shifts based on their instrument group.
///
/// # Parameters
/// - `source` - Gen source code with optional mod points
/// - `clef` - "treble" or "bass"
/// - `octave_shift` - Base octave adjustment
/// - `instrument_group` - "eb", "bb", or None
/// - `transpose_key` - "C" (concert pitch), "Bb", "Eb", or "F"
/// - `additional_transpose` - Additional chromatic transposition in semitones (-12 to +12)
///
/// # Example
/// ```rust
/// use gen::compile_with_mod_points;
///
/// let source = r#"
/// C D @Eb:^ E F
/// "#;
///
/// // Compile for Eb alto sax (applies @Eb: mod points)
/// let musicxml = compile_with_mod_points(
///     source,
///     "treble",
///     0,
///     Some("eb"),
///     Some("Eb"),
///     None
/// )?;
/// # Ok::<(), gen::GenError>(())
/// ```
pub fn compile_with_mod_points(
    source: &str,
    clef: &str,
    octave_shift: i8,
    instrument_group: Option<&str>,
    transpose_key: Option<&str>,
    additional_transpose: Option<i8>,
) -> Result<String, GenError> {
    let score = parse(source)?;
    let clef = match clef {
        "bass" => Clef::Bass,
        "tab" => Clef::Tab,
        _ => Clef::Treble,
    };
    let group = instrument_group.and_then(InstrumentGroup::from_str);
    let transposition = transpose_key.and_then(Transposition::for_key);
    Ok(to_musicxml_with_mod_points(
        &score,
        transposition,
        clef,
        octave_shift,
        group,
        additional_transpose,
    ))
}
