//! # Parser Module
//!
//! This module parses tokens from the lexer into an Abstract Syntax Tree (AST).
//!
//! ## Purpose
//! The parser is the second stage of the compilation pipeline. It takes the flat
//! stream of tokens from the lexer and builds a structured AST representing the
//! musical score.
//!
//! ## Two-Pass Parsing Algorithm
//!
//! ### First Pass: Context Collection
//! Scans the entire source to collect:
//! - YAML metadata (title, composer, key signature, time signature, tempo)
//! - Mod points (`@Eb:^`, `@Bb:`) for instrument-specific octave shifts
//! - Key changes (`@key:G`) for mid-score key signature changes
//! - Chord annotations (`{C}`, `{Am7}`, `{Cmaj7}:G` for attached) for chord symbols
//! - Measure octave modifiers (`@:^`, `@:_`) for measure-wide octave shifts
//!
//! ### Second Pass: Music Parsing
//! Parses music using context from first pass:
//! - Notes and rests with durations, dotted rhythms, tuplets
//! - Ties (`-` prefix/suffix) and slurs (`(`, `)`)
//! - Repeat markers (`<repeat>`, `</repeat>`) and endings (`<end:1>`, `<end:2>`)
//! - Octave modifiers (`^`, `_`) and accidentals (`#`, `b`, `%`)
//!
//! ## Key Data Structures
//!
//! ### Parser
//! Main parser state with token position, chord annotations, and measure tracking.
//!
//! ### ChordAnnotations
//! Maps measure and note indices to chord symbols for playback.
//!
//! ### TupletContext
//! Tracks default duration within tuplet/bracket groups.
//!
//! ## Entry Point
//! `parse(source: &str) -> Result<Score, GenError>`
//!
//! ## Example
//! ```rust
//! use gen::parse;
//!
//! let source = r#"---
//! title: My Song
//! time-signature: 4/4
//! ---
//! C D E F
//! "#;
//!
//! let score = parse(source).unwrap();
//! assert_eq!(score.metadata.title, Some("My Song".to_string()));
//! assert_eq!(score.measures.len(), 1);
//! assert_eq!(score.measures[0].elements.len(), 4);
//! ```
//!
//! ## Related Modules
//! - `lexer` - Provides tokens to parse
//! - `ast` - Defines all AST types (Score, Measure, Note, etc.)
//! - `error` - Returns ParseError with line/column info

use crate::ast::*;
use crate::error::GenError;
use crate::lexer::{Lexer, LocatedToken, Token};
use std::collections::{HashMap, HashSet};

/// Context for parsing tuplets
struct TupletContext {
    default_duration: Duration,
}

//// Parsed chord data from annotation (symbol + optional duration)
#[derive(Debug, Clone)]
pub(crate) struct ParsedChord {
    pub symbol: String,
    pub duration: Duration,
    pub dotted: bool,
    pub attached: bool, // If true, chord inherits duration from the note it's attached to
}

impl ParsedChord {
    /// Parse a chord annotation string like "Cmaj7" or "Abmp" (half note Abm)
    /// New syntax: chord symbol first, then rhythm at end
    /// Rhythm modifiers: o=whole, p=half, (none)=quarter, /=eighth, //=sixteenth
    /// Dotted: * after rhythm (e.g., Cmaj7p* = dotted half)
    /// Default duration is whole note
    pub fn parse(s: &str) -> Self {
        let mut duration = Duration::Whole; // Default to whole note
        let mut dotted = false;

        // Find where rhythm modifiers start (from the end)
        // Rhythm chars: o, p, /, *
        let s_bytes = s.as_bytes();
        let mut rhythm_start = s.len();

        // Scan backwards to find rhythm modifiers
        while rhythm_start > 0 {
            let c = s_bytes[rhythm_start - 1] as char;
            if c == 'o' || c == 'p' || c == '/' || c == '*' {
                rhythm_start -= 1;
            } else {
                break;
            }
        }

        let symbol = s[..rhythm_start].to_string();
        let rhythm_part = &s[rhythm_start..];

        // Parse rhythm modifiers from the suffix
        for c in rhythm_part.chars() {
            match c {
                'o' => duration = Duration::Whole,
                'p' => duration = Duration::Half,
                '/' => {
                    // Count slashes
                    let slash_count = rhythm_part.chars().filter(|&x| x == '/').count();
                    duration = match slash_count {
                        1 => Duration::Eighth,
                        2 => Duration::Sixteenth,
                        3 => Duration::ThirtySecond,
                        _ => Duration::Eighth,
                    };
                }
                '*' => dotted = true,
                _ => {}
            }
        }

        Self { symbol, duration, dotted, attached: false }
    }

    /// Parse a chord annotation, with optional attached flag
    /// If attached is true, the chord will inherit the note's duration
    pub fn parse_with_attached(s: &str, attached: bool) -> Self {
        let mut chord = Self::parse(s);
        chord.attached = attached;
        chord
    }
}

// Chord annotations: measure index → note index → parsed chord
#[derive(Debug, Clone, Default)]
pub(crate) struct ChordAnnotations {
    chords: HashMap<usize, HashMap<usize, ParsedChord>>,
}

impl ChordAnnotations {
    fn set_chord(&mut self, measure_idx: usize, note_idx: usize, chord: ParsedChord) {
        self.chords
            .entry(measure_idx)
            .or_insert_with(HashMap::new)
            .insert(note_idx, chord);
    }

    fn get_chord(&self, measure_idx: usize, note_idx: usize) -> Option<&ParsedChord> {
        self.chords
            .get(&measure_idx)
            .and_then(|notes| notes.get(&note_idx))
    }
}

/// Parser for Gen source code
pub struct Parser {
    tokens: Vec<LocatedToken>,
    position: usize,
    chord_annotations: ChordAnnotations,
    measure_octave_modifiers: HashMap<usize, i8>,
    current_measure_index: usize,
    in_slur: bool,  // Track whether we're inside a slur <~> ... </~>
    in_pedal: bool, // Track whether we're inside a pedal <ped> ... </ped>
}

impl Parser {
    pub fn new(tokens: Vec<LocatedToken>) -> Self {
        Self {
            tokens,
            position: 0,
            chord_annotations: ChordAnnotations::default(),
            measure_octave_modifiers: HashMap::new(),
            current_measure_index: 0,
            in_slur: false,
            in_pedal: false,
        }
    }

    fn current(&self) -> Option<&LocatedToken> {
        self.tokens.get(self.position)
    }

    fn advance(&mut self) -> Option<&LocatedToken> {
        let token = self.tokens.get(self.position);
        self.position += 1;
        token
    }

    /// Calculate source span from start position to current position.
    /// Used for mapping playback notes back to source code for editor highlighting.
    fn calculate_source_span(&self, start_line: usize, start_column: usize) -> Option<SourceSpan> {
        // Get the current position (after parsing the element)
        // The span goes from start to just before current token (or end of previous token)
        let end_column = if let Some(t) = self.current() {
            if t.line == start_line {
                // Same line: span ends just before current token
                t.column.saturating_sub(1).max(start_column)
            } else {
                // Different line: use a reasonable estimate for length
                // For notes this is typically 1-4 characters
                start_column + 1
            }
        } else {
            // At end of tokens: estimate length
            start_column + 1
        };

        let length = if end_column >= start_column {
            end_column - start_column + 1
        } else {
            1 // Minimum length of 1
        };

        Some(SourceSpan {
            line: start_line,
            column: start_column,
            length,
        })
    }

    fn skip_whitespace_and_newlines(&mut self) {
        while let Some(t) = self.current() {
            if t.token == Token::Whitespace || t.token == Token::Newline {
                self.advance();
            } else {
                break;
            }
        }
    }

    /// Check if the token stream contains multi-part markers
    fn is_multi_part(&self) -> bool {
        self.tokens.iter().any(|t| matches!(t.token, Token::PartDef { .. }))
    }

    /// Parse the music content into a Score (metadata already extracted)
    /// mod_points, line_to_measure, chord_annotations, key_changes, tempo_changes, time_sig_changes, measure_octave_modifiers, and pickup_measures are passed in from the outer parse function
    pub(crate) fn parse_music(&mut self, metadata: Metadata, mod_points: ModPoints, line_to_measure: HashMap<usize, usize>, chord_annotations: ChordAnnotations, key_changes: HashMap<usize, KeySignature>, tempo_changes: HashMap<usize, Tempo>, time_sig_changes: HashMap<usize, TimeSignature>, measure_octave_modifiers: HashMap<usize, i8>, pickup_measures: HashSet<usize>) -> Result<Score, GenError> {
        self.chord_annotations = chord_annotations;
        self.measure_octave_modifiers = measure_octave_modifiers;
        self.current_measure_index = 0;
        self.skip_whitespace_and_newlines();

        // Check if this is a multi-part score
        if self.is_multi_part() {
            return self.parse_multi_part_music(metadata, mod_points, line_to_measure, key_changes, tempo_changes, time_sig_changes, pickup_measures);
        }

        // Single-part score (original logic)
        let mut measures = Vec::new();
        let mut pending_tie_stop = false;  // Track whether next note should have tie_stop
        let mut current_ending: Option<Ending> = None;  // Track current ending state across measures
        let mut current_ottava: Option<OttavaType> = None;  // Track ottava state across measures

        while self.current().is_some() {
            let (measure_opt, new_pending_tie_stop, new_ending, new_ottava) = self.parse_measure(pending_tie_stop, current_ending, current_ottava)?;
            pending_tie_stop = new_pending_tie_stop;
            current_ending = new_ending;
            current_ottava = new_ottava;
            if let Some(mut measure) = measure_opt {
                // Apply key change if one exists for this measure
                if let Some(key_sig) = key_changes.get(&self.current_measure_index) {
                    measure.key_change = Some(key_sig.clone());
                }
                // Apply tempo change if one exists for this measure
                if let Some(tempo) = tempo_changes.get(&self.current_measure_index) {
                    measure.tempo_change = Some(tempo.clone());
                }
                // Apply time signature change if one exists for this measure
                if let Some(time_sig) = time_sig_changes.get(&self.current_measure_index) {
                    measure.time_sig_change = Some(time_sig.clone());
                }
                // Apply pickup flag if this measure has @pickup annotation
                if pickup_measures.contains(&self.current_measure_index) {
                    measure.is_pickup = true;
                }
                measures.push(measure);
                self.current_measure_index += 1;
            }
            self.skip_whitespace_and_newlines();

            // Check for voice continuation lines (&&)
            // These add additional voices to the previous measure
            while let Some(t) = self.current() {
                if t.token == Token::VoiceContinue {
                    self.advance(); // consume &&
                    // Skip whitespace after &&
                    while let Some(t) = self.current() {
                        if t.token == Token::Whitespace {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    // Parse the voice line as a measure (without incrementing measure index)
                    // We temporarily decrement to use the same chord annotations etc.
                    if self.current_measure_index > 0 {
                        self.current_measure_index -= 1;
                    }
                    // Voice lines start fresh with no ottava state (they're separate voices)
                    let (voice_measure_opt, voice_tie_stop, _, _) = self.parse_measure(false, None, None)?;
                    self.current_measure_index += 1; // restore

                    if let Some(voice_measure) = voice_measure_opt {
                        // Add this voice's elements to the previous measure
                        if let Some(prev_measure) = measures.last_mut() {
                            prev_measure.voices.push(voice_measure.elements);
                        }
                    }
                    // Note: we ignore tie state from voice lines for now
                    let _ = voice_tie_stop;

                    self.skip_whitespace_and_newlines();
                } else {
                    break;
                }
            }
        }

        Ok(Score { metadata, measures, parts: Vec::new(), mod_points, line_to_measure })
    }

    /// Parse multi-part music (conductor's score format)
    ///
    /// Format:
    /// ```text
    /// @part:trumpet C D E F
    /// @part:trombone G A B C
    ///
    /// E F G A      (trumpet measure 2)
    /// D E F G      (trombone measure 2)
    /// ```
    ///
    /// Each measure block is separated by blank lines. Within a block,
    /// each line corresponds to a part in the order they were defined.
    fn parse_multi_part_music(&mut self, metadata: Metadata, mod_points: ModPoints, line_to_measure: HashMap<usize, usize>, key_changes: HashMap<usize, KeySignature>, tempo_changes: HashMap<usize, Tempo>, time_sig_changes: HashMap<usize, TimeSignature>, pickup_measures: HashSet<usize>) -> Result<Score, GenError> {
        let mut parts: Vec<Part> = Vec::new();
        // Maps (instrument_name, staff_name) to part index - for handling grand staff
        let mut part_map: HashMap<String, usize> = HashMap::new();
        // Track which lines correspond to which (part_index, staff) for subsequent measures
        let mut line_to_part_staff: Vec<(usize, Option<Staff>)> = Vec::new();
        let mut current_measure_num: usize;
        // Track pending tie_stop state per (part_index, staff) - for ties across measures
        let mut pending_tie_stops: HashMap<(usize, Option<Staff>), bool> = HashMap::new();
        // Track ottava state per (part_index, staff) - for 8va/8vb across measures
        let mut part_ottavas: HashMap<(usize, Option<Staff>), Option<OttavaType>> = HashMap::new();

        self.skip_whitespace_and_newlines();

        // First, parse all @part: definitions for measure 1
        while let Some(t) = self.current() {
            if let Token::PartDef { instrument, staff } = &t.token {
                let instrument_name = instrument.clone();
                let staff_name = staff.clone();
                let line = t.line;
                self.advance(); // consume PartDef token

                // Parse the instrument
                let instrument = Instrument::from_str(&instrument_name).ok_or_else(|| {
                    GenError::ParseError {
                        line,
                        column: 1,
                        message: format!("Unknown instrument '{}'. Valid instruments: trumpet, trombone, alto-sax, tenor-sax, bari-sax, clarinet, flute, piano, violin, viola, cello, bass, guitar, french-horn, oboe, bassoon, tuba, soprano-sax", instrument_name),
                    }
                })?;

                // Check if this is a grand staff instrument with a staff qualifier (needed before parsing)
                let staff_enum = staff_name.as_ref().and_then(|s| Staff::from_str(s));

                // For measure 1, pending_tie_stop is always false and ottava is None (no previous measure)
                // Parse the measure content for this part/staff
                let (measure_opt, new_pending_tie_stop, _, new_ottava) = self.parse_measure(false, None, None)?;

                // For grand staff instruments, check if we already have this instrument
                if instrument.is_grand_staff() && staff_enum.is_some() {
                    let staff = staff_enum.unwrap();

                    if let Some(&part_idx) = part_map.get(&instrument_name) {
                        // Part already exists - this is either the bass staff of measure 1,
                        // or the treble staff of measure 2+
                        match staff {
                            Staff::Treble => {
                                // Seeing treble for an existing part means we've hit a new measure
                                // We need to "un-parse" this line - but we already advanced.
                                // Instead, let's break and let the subsequent measures loop handle it.
                                // But first we need to not add to the part_map etc.
                                // Actually, we should check BEFORE parsing the measure.
                                // For now, break out of the initial loop - the subsequent loop will re-parse.
                                // But we already consumed the PartDef token and parsed the measure.
                                // We need to add this as measure 2 instead of overwriting measure 1.
                                // Let's create a new measure for this.
                                if let Some(measure) = measure_opt {
                                    let new_measure = Measure {
                                        elements: vec![],
                                        voices: vec![],
                                        repeat_start: false,
                                        repeat_end: false,
                                        ending: None,
                                        key_change: key_changes.get(&1).cloned(), // Measure index 1
                                        tempo_change: tempo_changes.get(&1).cloned(),
                                        time_sig_change: time_sig_changes.get(&1).cloned(),
                                        is_pickup: pickup_measures.contains(&1),
                                        treble_elements: Some(measure.elements),
                                        bass_elements: None,
                                        treble_voices: vec![],
                                        bass_voices: vec![],
                                    };
                                    parts[part_idx].measures.push(new_measure);
                                }
                                line_to_part_staff.push((part_idx, Some(staff)));
                                // Store tie state and ottava state for this part/staff
                                pending_tie_stops.insert((part_idx, Some(staff)), new_pending_tie_stop);
                                part_ottavas.insert((part_idx, Some(staff)), new_ottava);
                            }
                            Staff::Bass => {
                                // Add bass to existing part's last measure
                                if let Some(measure) = measure_opt {
                                    if let Some(existing_measure) = parts[part_idx].measures.last_mut() {
                                        existing_measure.bass_elements = Some(measure.elements);
                                    }
                                }
                                line_to_part_staff.push((part_idx, Some(staff)));
                                // Store tie state and ottava state for this part/staff
                                pending_tie_stops.insert((part_idx, Some(staff)), new_pending_tie_stop);
                                part_ottavas.insert((part_idx, Some(staff)), new_ottava);
                            }
                        }
                    } else {
                        // Create new grand staff part
                        let mut new_measure = Measure {
                            elements: vec![],
                            voices: vec![],
                            repeat_start: false,
                            repeat_end: false,
                            ending: None,
                            key_change: key_changes.get(&0).cloned(),
                            tempo_change: tempo_changes.get(&0).cloned(),
                            time_sig_change: time_sig_changes.get(&0).cloned(),
                            is_pickup: pickup_measures.contains(&0),
                            treble_elements: None,
                            bass_elements: None,
                            treble_voices: vec![],
                            bass_voices: vec![],
                        };

                        // Store elements in appropriate staff
                        if let Some(measure) = measure_opt {
                            match staff {
                                Staff::Treble => {
                                    new_measure.treble_elements = Some(measure.elements);
                                }
                                Staff::Bass => {
                                    new_measure.bass_elements = Some(measure.elements);
                                }
                            }
                        }

                        let part_idx = parts.len();
                        part_map.insert(instrument_name.clone(), part_idx);
                        line_to_part_staff.push((part_idx, Some(staff)));
                        // Store tie state and ottava state for this part/staff
                        pending_tie_stops.insert((part_idx, Some(staff)), new_pending_tie_stop);
                        part_ottavas.insert((part_idx, Some(staff)), new_ottava);

                        parts.push(Part {
                            instrument,
                            measures: vec![new_measure],
                            staves: 2,
                        });
                    }
                } else {
                    // Regular single-staff part
                    let part = Part {
                        instrument,
                        measures: if let Some(mut measure) = measure_opt {
                            // Apply key/tempo/time changes to measure 0
                            if let Some(key_sig) = key_changes.get(&0) {
                                measure.key_change = Some(key_sig.clone());
                            }
                            if let Some(tempo) = tempo_changes.get(&0) {
                                measure.tempo_change = Some(tempo.clone());
                            }
                            if let Some(time_sig) = time_sig_changes.get(&0) {
                                measure.time_sig_change = Some(time_sig.clone());
                            }
                            if pickup_measures.contains(&0) {
                                measure.is_pickup = true;
                            }
                            vec![measure]
                        } else {
                            vec![]
                        },
                        staves: 1,
                    };

                    let part_idx = parts.len();
                    line_to_part_staff.push((part_idx, None));
                    // Store tie state and ottava state for this part (no staff)
                    pending_tie_stops.insert((part_idx, None), new_pending_tie_stop);
                    part_ottavas.insert((part_idx, None), new_ottava);
                    parts.push(part);
                }

                // Check for voice continuation lines (&&) for this part's first measure
                // Skip to next line, but stop if we see a blank line (measure boundary)
                // First skip whitespace on current line
                while let Some(t) = self.current() {
                    if t.token == Token::Whitespace {
                        self.advance();
                    } else {
                        break;
                    }
                }
                // Skip one newline if present
                let mut saw_newline = false;
                if let Some(t) = self.current() {
                    if t.token == Token::Newline {
                        self.advance();
                        saw_newline = true;
                    }
                }
                // Skip whitespace after newline
                while let Some(t) = self.current() {
                    if t.token == Token::Whitespace {
                        self.advance();
                    } else {
                        break;
                    }
                }
                // Check if next token is another newline (blank line = measure boundary)
                let at_measure_boundary = if saw_newline {
                    if let Some(t) = self.current() {
                        t.token == Token::Newline
                    } else {
                        true // end of file
                    }
                } else {
                    false
                };

                // Only continue parsing part definitions if we're not at a measure boundary
                if at_measure_boundary {
                    break;
                }

                while let Some(t) = self.current() {
                    if t.token == Token::VoiceContinue {
                        self.advance(); // consume &&
                        // Skip whitespace after &&
                        while let Some(t) = self.current() {
                            if t.token == Token::Whitespace {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                        // Parse the voice line as a measure (voice lines start fresh with no ottava)
                        let (voice_measure_opt, _, _, _) = self.parse_measure(false, None, None)?;

                        if let Some(voice_measure) = voice_measure_opt {
                            // Get the part index and staff from the last entry
                            if let Some(&(part_idx, ref staff_opt)) = line_to_part_staff.last() {
                                if let Some(first_measure) = parts[part_idx].measures.first_mut() {
                                    if let Some(staff) = staff_opt {
                                        // Grand staff - add to appropriate staff's voices
                                        match staff {
                                            Staff::Treble => {
                                                first_measure.treble_voices.push(voice_measure.elements);
                                            }
                                            Staff::Bass => {
                                                first_measure.bass_voices.push(voice_measure.elements);
                                            }
                                        }
                                    } else {
                                        // Regular part
                                        first_measure.voices.push(voice_measure.elements);
                                    }
                                }
                            }
                        }
                        self.skip_whitespace_and_newlines();
                    } else {
                        break;
                    }
                }
            } else {
                break;
            }
        }

        if parts.is_empty() {
            return Err(GenError::ParseError {
                line: 1,
                column: 1,
                message: "Multi-part score detected but no @part: definitions found".to_string(),
            });
        }

        current_measure_num = 1;

        // Now parse subsequent measures - each measure block is separated by blank lines
        // For grand staff parts, we track which lines map to which part/staff
        let num_lines = line_to_part_staff.len();

        while self.current().is_some() {
            // Skip blank lines to find the next measure block
            self.skip_whitespace_and_newlines();

            if self.current().is_none() {
                break;
            }

            // Check if we've hit metadata (end of music)
            if let Some(t) = self.current() {
                if t.token == Token::MetadataStart {
                    break;
                }
            }

            // Track which parts need new measures created this block
            let mut parts_needing_measure: HashSet<usize> = HashSet::new();

            // Parse one line per entry in line_to_part_staff
            let mut line_idx = 0;
            let mut parsed_any = false;

            while line_idx < num_lines {
                // Skip whitespace (but not newlines - those separate parts)
                while let Some(t) = self.current() {
                    if t.token == Token::Whitespace {
                        self.advance();
                    } else {
                        break;
                    }
                }

                if self.current().is_none() {
                    break;
                }

                // Check if we've hit metadata
                if let Some(t) = self.current() {
                    if t.token == Token::MetadataStart {
                        break;
                    }
                }

                // For subsequent measures, we may have @part: tokens again - consume them
                // and use them to determine which part/staff this line belongs to
                let (part_idx, staff_opt) = if let Some(t) = self.current() {
                    if let Token::PartDef { instrument, staff } = &t.token {
                        // Consume the PartDef token
                        let instrument_name = instrument.clone();
                        let staff_name = staff.clone();
                        self.advance();

                        // Look up the part index from the instrument name
                        if let Some(&idx) = part_map.get(&instrument_name) {
                            let staff_enum = staff_name.as_ref().and_then(|s| Staff::from_str(s));
                            (idx, staff_enum)
                        } else {
                            // Part not found - use line index as fallback
                            line_to_part_staff[line_idx].clone()
                        }
                    } else {
                        line_to_part_staff[line_idx].clone()
                    }
                } else {
                    line_to_part_staff[line_idx].clone()
                };

                // Look up pending tie state and ottava state for this part/staff
                let pending_tie = pending_tie_stops.get(&(part_idx, staff_opt.clone())).copied().unwrap_or(false);
                let current_ottava = part_ottavas.get(&(part_idx, staff_opt.clone())).copied().flatten();

                // Parse the measure content for this line
                let (measure_opt, new_pending_tie_stop, _, new_ottava) = self.parse_measure(pending_tie, None, current_ottava)?;

                // Update pending tie state and ottava state for this part/staff
                pending_tie_stops.insert((part_idx, staff_opt.clone()), new_pending_tie_stop);
                part_ottavas.insert((part_idx, staff_opt.clone()), new_ottava);

                if let Some(measure) = measure_opt {
                    parsed_any = true;

                    if let Some(staff) = staff_opt {
                        // Grand staff - add to appropriate staff
                        // First, check if we need to create a new measure for this part
                        if !parts_needing_measure.contains(&part_idx) {
                            // Create a new measure for this grand staff part
                            let new_measure = Measure {
                                elements: vec![],
                                voices: vec![],
                                repeat_start: false,
                                repeat_end: false,
                                ending: None,
                                key_change: key_changes.get(&current_measure_num).cloned(),
                                tempo_change: tempo_changes.get(&current_measure_num).cloned(),
                                time_sig_change: time_sig_changes.get(&current_measure_num).cloned(),
                                is_pickup: pickup_measures.contains(&current_measure_num),
                                treble_elements: None,
                                bass_elements: None,
                                treble_voices: vec![],
                                bass_voices: vec![],
                            };
                            parts[part_idx].measures.push(new_measure);
                            parts_needing_measure.insert(part_idx);
                        }

                        // Add elements to the appropriate staff
                        if let Some(last_measure) = parts[part_idx].measures.last_mut() {
                            match staff {
                                Staff::Treble => {
                                    last_measure.treble_elements = Some(measure.elements);
                                }
                                Staff::Bass => {
                                    last_measure.bass_elements = Some(measure.elements);
                                }
                            }
                        }
                    } else {
                        // Regular single-staff part
                        let mut measure = measure;
                        // Apply key/tempo/time changes
                        if let Some(key_sig) = key_changes.get(&current_measure_num) {
                            measure.key_change = Some(key_sig.clone());
                        }
                        if let Some(tempo) = tempo_changes.get(&current_measure_num) {
                            measure.tempo_change = Some(tempo.clone());
                        }
                        if let Some(time_sig) = time_sig_changes.get(&current_measure_num) {
                            measure.time_sig_change = Some(time_sig.clone());
                        }
                        if pickup_measures.contains(&current_measure_num) {
                            measure.is_pickup = true;
                        }
                        parts[part_idx].measures.push(measure);
                    }
                } else {
                    // Empty line or couldn't parse - stop this measure block
                    break;
                }

                // Check for voice continuation lines (&&) for this line
                while let Some(t) = self.current() {
                    if t.token == Token::VoiceContinue {
                        self.advance(); // consume &&
                        // Skip whitespace after &&
                        while let Some(t) = self.current() {
                            if t.token == Token::Whitespace {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                        // Parse the voice line as a measure (voice lines start fresh with no ottava)
                        let (voice_measure_opt, _, _, _) = self.parse_measure(false, None, None)?;

                        if let Some(voice_measure) = voice_measure_opt {
                            // Add this voice's elements to the current part's last measure
                            if let Some(last_measure) = parts[part_idx].measures.last_mut() {
                                if let Some(ref staff) = staff_opt {
                                    // Grand staff - add to appropriate staff's voices
                                    match staff {
                                        Staff::Treble => {
                                            last_measure.treble_voices.push(voice_measure.elements);
                                        }
                                        Staff::Bass => {
                                            last_measure.bass_voices.push(voice_measure.elements);
                                        }
                                    }
                                } else {
                                    // Regular part
                                    last_measure.voices.push(voice_measure.elements);
                                }
                            }
                        }
                    } else {
                        break;
                    }
                }

                // Skip newline to get to the next part line
                if let Some(t) = self.current() {
                    if t.token == Token::Newline {
                        self.advance();
                    }
                }

                line_idx += 1;
            }

            // Only increment measure number if we parsed at least one part
            if parsed_any {
                current_measure_num += 1;
            } else {
                // Nothing parsed - we're done
                break;
            }

            // If we didn't get all lines, that's an error (unless we're at end of file)
            if line_idx < num_lines && self.current().is_some() {
                // Check if we hit metadata - that's okay
                if let Some(t) = self.current() {
                    if t.token == Token::MetadataStart {
                        break;
                    }
                }
                return Err(GenError::ParseError {
                    line: self.current().map_or(0, |t| t.line),
                    column: 1,
                    message: format!(
                        "Expected {} lines for measure {}, but only found {}",
                        num_lines, current_measure_num, line_idx
                    ),
                });
            }
        }

        // Note: written-notation transposition is handled at playback time, not parse time.
        // This keeps the AST matching what the user wrote and what OSMD displays.

        Ok(Score {
            metadata,
            measures: Vec::new(), // Empty for multi-part scores
            parts,
            mod_points,
            line_to_measure,
        })
    }

    /// Static method to parse YAML metadata content
    fn parse_yaml_metadata_static(content: &str) -> Result<Metadata, GenError> {
        let parser = Parser::new(vec![]);
        parser.parse_yaml_metadata(content)
    }

    fn parse_yaml_metadata(&self, content: &str) -> Result<Metadata, GenError> {
        let raw: RawMetadata = serde_yaml::from_str(content)
            .map_err(|e| GenError::MetadataError(e.to_string()))?;

        let time_signature = if let Some(ts) = &raw.time_signature {
            self.parse_time_signature(ts)?
        } else {
            TimeSignature::default()
        };

        let key_signature = if let Some(ks) = &raw.key_signature {
            KeySignature::from_str(ks).ok_or_else(|| {
                GenError::MetadataError(format!("Invalid key signature: {}", ks))
            })?
        } else {
            KeySignature::default()
        };

        let written_notation = if let Some(wn) = &raw.written_notation {
            self.parse_written_notation(wn)?
        } else {
            WrittenNotation::default()
        };

        let tempo = if let Some(ref tempo_str) = raw.tempo {
            Some(self.parse_tempo(tempo_str)?)
        } else {
            None
        };

        let swing = if let Some(ref swing_str) = raw.swing {
            Some(self.parse_swing(swing_str)?)
        } else {
            None
        };

        Ok(Metadata {
            title: raw.title,
            composer: raw.composer,
            time_signature,
            key_signature,
            written_notation,
            tempo,
            swing,
        })
    }

    fn parse_time_signature(&self, s: &str) -> Result<TimeSignature, GenError> {
        let trimmed = s.trim().to_lowercase();

        // Check for common time (c) and cut time (c|)
        if trimmed == "c" {
            return Ok(TimeSignature {
                beats: 4,
                beat_type: 4,
                symbol: TimeSignatureSymbol::Common,
            });
        }
        if trimmed == "c|" {
            return Ok(TimeSignature {
                beats: 2,
                beat_type: 2,
                symbol: TimeSignatureSymbol::Cut,
            });
        }

        // Standard numeric time signature (e.g., 4/4, 3/4, 6/8)
        let parts: Vec<&str> = s.split('/').collect();
        if parts.len() != 2 {
            return Err(GenError::MetadataError(format!(
                "Invalid time signature: {}",
                s
            )));
        }

        let beats = parts[0]
            .parse()
            .map_err(|_| GenError::MetadataError(format!("Invalid time signature beats: {}", s)))?;
        let beat_type = parts[1]
            .parse()
            .map_err(|_| GenError::MetadataError(format!("Invalid time signature beat type: {}", s)))?;

        Ok(TimeSignature { beats, beat_type, symbol: TimeSignatureSymbol::Normal })
    }

    fn parse_written_notation(&self, s: &str) -> Result<WrittenNotation, GenError> {
        match s.trim().to_lowercase().as_str() {
            "concert" | "c" => Ok(WrittenNotation::Concert),
            "transposed" | "t" => Ok(WrittenNotation::Transposed),
            "concert-octave" | "co" => Ok(WrittenNotation::ConcertOctave),
            _ => Err(GenError::MetadataError(format!(
                "Invalid written-notation: '{}'. Use 'concert', 'transposed', or 'concert-octave'",
                s
            ))),
        }
    }

    fn parse_tempo(&self, s: &str) -> Result<Tempo, GenError> {
        let s = s.trim();

        // New syntax: BPM first, then rhythm modifiers at the end
        // Examples: 120 (quarter=120), 120p (half=120), 120o (whole=120), 120/ (eighth=120)
        // Dotted: 120p* (dotted half=120) - dot comes AFTER rhythm

        // Find where the BPM number ends (first non-digit)
        let bpm_end = s.chars().take_while(|c| c.is_ascii_digit()).count();

        if bpm_end == 0 {
            return Err(GenError::MetadataError(format!("Tempo must start with BPM number: {}", s)));
        }

        let bpm_str = &s[..bpm_end];
        let bpm = bpm_str.parse::<u16>().map_err(|_| {
            GenError::MetadataError(format!("Invalid tempo BPM: {}", bpm_str))
        })?;

        if bpm == 0 {
            return Err(GenError::MetadataError("Tempo BPM must be greater than 0".to_string()));
        }

        // Parse rhythm modifiers at the end
        let suffix = &s[bpm_end..];
        let mut chars = suffix.chars().peekable();
        let mut duration = Duration::Quarter; // Default to quarter note
        let mut dotted = false;

        while let Some(&c) = chars.peek() {
            match c {
                'o' => {
                    duration = Duration::Whole;
                    chars.next();
                }
                'p' => {
                    duration = Duration::Half;
                    chars.next();
                }
                '/' => {
                    // Count consecutive slashes for eighth/sixteenth/32nd
                    let mut slash_count = 0;
                    while chars.peek() == Some(&'/') {
                        slash_count += 1;
                        chars.next();
                    }
                    duration = match slash_count {
                        1 => Duration::Eighth,
                        2 => Duration::Sixteenth,
                        3 => Duration::ThirtySecond,
                        _ => return Err(GenError::MetadataError(format!(
                            "Invalid tempo rhythm: too many slashes ({})",
                            slash_count
                        ))),
                    };
                }
                '*' => {
                    dotted = true;
                    chars.next();
                }
                _ => break, // Stop at first unrecognized character
            }
        }

        Ok(Tempo { bpm, duration, dotted })
    }

    fn parse_swing(&self, s: &str) -> Result<Swing, GenError> {
        let s = s.trim();
        match s {
            "/" => Ok(Swing::Eighth),
            "//" => Ok(Swing::Sixteenth),
            _ => Err(GenError::MetadataError(format!(
                "Invalid swing value: '{}'. Use '/' for eighth note swing or '//' for sixteenth note swing",
                s
            ))),
        }
    }

    /// Parse a single measure (one line)
    /// Takes and returns tie state to track ties across measures, current ending state, and ottava state
    /// Returns: (Option<Measure>, pending_tie_stop, current_ending, current_ottava)
    fn parse_measure(&mut self, mut next_note_has_tie_stop: bool, _current_ending: Option<Ending>, mut current_ottava: Option<OttavaType>) -> Result<(Option<Measure>, bool, Option<Ending>, Option<OttavaType>), GenError> {
        let mut elements = Vec::new();
        let mut note_index_in_measure = 0;  // Track note index for chord application
        let mut repeat_start = false;
        let mut repeat_end = false;
        // Endings don't persist across measures - each measure starts fresh
        let mut ending: Option<Ending> = None;
        // Track if the next element needs slur_start (set to true when we see <~>)
        let mut next_element_needs_slur_start = false;
        // Track if the next element needs pedal_start (set to true when we see <ped>)
        let mut next_element_needs_pedal_start = false;
        // Track if the next element needs ottava_start (set to Some when we see <8va> or <8vb>)
        let mut next_element_needs_ottava_start: Option<OttavaType> = None;
        // current_ottava is now passed in as a parameter to persist across measures
        // Track pending ornaments to apply to the next note (from <trem/>: syntax)
        let mut pending_ornaments: Vec<Ornament> = Vec::new();
        // Track if we're inside a two-note tremolo <trem>...</trem>
        let mut in_two_note_tremolo: Option<u8> = None; // Some(strokes) if inside
        // Track elements collected for two-note tremolo
        let mut two_note_tremolo_elements: Vec<Element> = Vec::new();

        // Check for first/second ending or repeat start at beginning of measure
        // These use XML-style operators: <end:1>, <end:2>, <repeat>
        if let Some(t) = self.current() {
            if let Token::StartOperator(ref op) = t.token {
                if op == "end:1" {
                    ending = Some(Ending::First);
                    self.advance();
                } else if op == "end:2" {
                    ending = Some(Ending::Second);
                    self.advance();
                } else if op == "repeat" {
                    repeat_start = true;
                    self.advance();
                }
            }
        }

        // Skip whitespace after ending/repeat marker
        while let Some(t) = self.current() {
            if t.token == Token::Whitespace {
                self.advance();
            } else {
                break;
            }
        }

        // Check again for repeat start (it can come after ending marker)
        if let Some(t) = self.current() {
            if let Token::StartOperator(ref op) = t.token {
                if op == "repeat" {
                    repeat_start = true;
                    self.advance();
                    // Skip whitespace after repeat start
                    while let Some(t) = self.current() {
                        if t.token == Token::Whitespace {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                }
            }
        }

        while let Some(t) = self.current() {
            if t.token == Token::Newline {
                self.advance();
                break;
            }

            if t.token == Token::Whitespace {
                self.advance();
                continue;
            }

            // Handle equals sign for two-note tremolo connection (C=D syntax)
            if t.token == Token::Equals {
                if in_two_note_tremolo.is_some() {
                    // Inside tremolo: = connects the two notes, just skip it
                    self.advance();
                    continue;
                } else {
                    // Outside tremolo: = is invalid
                    let line = t.line;
                    let column = t.column;
                    return Err(GenError::ParseError {
                        line,
                        column,
                        message: "'=' can only be used inside <trem>...</trem> to connect tremolo notes".to_string(),
                    });
                }
            }

            // Check for repeat end (</repeat>) or ending close (</end:1>, </end:2>)
            if let Token::EndOperator(ref op) = t.token {
                if op == "repeat" {
                    repeat_end = true;
                    self.advance();
                    // After repeat end, consume remaining whitespace and newline
                    while let Some(t) = self.current() {
                        if t.token == Token::Whitespace {
                            self.advance();
                            continue;
                        }
                        if t.token == Token::Newline {
                            self.advance();
                            break;
                        }
                        // Allow other tokens after </repeat>, don't error
                        break;
                    }
                    break;
                } else if op == "end:1" || op == "end:2" {
                    // Ending close tags - just consume them, the ending was already marked at measure start
                    self.advance();
                    // After ending close, consume remaining whitespace and newline
                    while let Some(t) = self.current() {
                        if t.token == Token::Whitespace {
                            self.advance();
                            continue;
                        }
                        if t.token == Token::Newline {
                            self.advance();
                            break;
                        }
                        break;
                    }
                    break;
                }
            }

            // Check for bracket groups (rhythm grouping or tuplet)
            // Syntax options:
            //   [C D E F]//   - all sixteenth notes (rhythm after bracket)
            //   ^^[A B]       - two octaves up, quarter notes (octave before, no suffix)
            //   \mf [C D E]3/ - triplet with dynamic before
            //   sfz:(C E G)   - attack dynamic before chord

            // Parse attack dynamic prefix (sfz:, fp:, etc.) BEFORE octave/groups/notes
            let element_attack_dynamic = self.parse_attack_dynamic_prefix();

            // Parse dynamic prefix (\mf, \ff, etc.) BEFORE octave/groups/notes
            let element_dynamic = self.parse_dynamic_prefix();

            // Save position in case we need to backtrack
            let saved_position = self.position;

            // Parse optional octave modifiers BEFORE the bracket (^, _)
            let mut group_octave_offset = 0i8;
            while let Some(current_t) = self.current() {
                match &current_t.token {
                    Token::Underscore => {
                        group_octave_offset -= 1;
                        self.advance();
                    }
                    Token::Caret => {
                        group_octave_offset += 1;
                        self.advance();
                    }
                    _ => break,
                }
            }

            // Now check if we have a bracket or parenthesis (chord)
            if let Some(current_t) = self.current() {
                // Check for chord group (simultaneous notes)
                if current_t.token == Token::LeftParen {
                    let mut chord_element = self.parse_chord_group(group_octave_offset, element_dynamic, element_attack_dynamic)?;

                    // Apply measure octave modifier to all notes in the chord
                    if let Element::Chord { notes, .. } = &mut chord_element {
                        if let Some(&offset) = self.measure_octave_modifiers.get(&self.current_measure_index) {
                            for note in notes.iter_mut() {
                                note.octave = Self::apply_octave_offset(note.octave, offset);
                            }
                        }

                        // Apply tie_stop to all notes if pending from previous hyphen
                        if next_note_has_tie_stop {
                            for note in notes.iter_mut() {
                                note.tie_stop = true;
                            }
                            next_note_has_tie_stop = false;
                        }
                    }

                    // Check for plus after chord (tie to next chord/note)
                    if let Some(t) = self.current() {
                        if t.token == Token::Plus {
                            self.advance();
                            if let Element::Chord { notes, .. } = &mut chord_element {
                                for note in notes.iter_mut() {
                                    note.tie_start = true;
                                }
                            }
                            next_note_has_tie_stop = true;
                        }
                    }

                    // Apply slur_start if we just saw <~>
                    if next_element_needs_slur_start {
                        if let Element::Chord { slur_start, .. } = &mut chord_element {
                            *slur_start = true;
                        }
                        next_element_needs_slur_start = false;
                    }

                    // Apply pedal_start if we just saw <ped>
                    if next_element_needs_pedal_start {
                        if let Element::Chord { pedal_start, .. } = &mut chord_element {
                            *pedal_start = true;
                        }
                        next_element_needs_pedal_start = false;
                    }

                    // Apply ottava_start if we just saw <8va> or <8vb>
                    if let Some(ottava_type) = next_element_needs_ottava_start.take() {
                        if let Element::Chord { ottava_start, .. } = &mut chord_element {
                            *ottava_start = Some(ottava_type);
                        }
                    }

                    // Apply pending ornaments (from <trem/>: syntax)
                    if !pending_ornaments.is_empty() {
                        if let Element::Chord { ornaments, .. } = &mut chord_element {
                            ornaments.extend(pending_ornaments.drain(..));
                        }
                    }

                    // If inside a two-note tremolo, collect elements instead of pushing directly
                    if in_two_note_tremolo.is_some() {
                        two_note_tremolo_elements.push(chord_element);
                        continue;
                    }

                    // Count the chord as one element for note indexing
                    note_index_in_measure += 1;
                    elements.push(chord_element);
                    continue;
                }

                // Handle self-closing operators: <trem/> for single-note tremolo
                if let Token::SelfClosingOperator(op_name) = &current_t.token {
                    let (name, strokes) = Self::parse_ornament_operator(op_name);
                    match name {
                        "trem" => {
                            // <trem/> or <trem:N/> - add tremolo to pending ornaments
                            self.advance();
                            pending_ornaments.push(Ornament::Tremolo(strokes));
                            // Expect a colon to attach to the next note
                            if let Some(t) = self.current() {
                                if t.token == Token::Colon {
                                    self.advance();
                                }
                            }
                        }
                        _ => {
                            let line = current_t.line;
                            let column = current_t.column;
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: format!("Unknown self-closing operator '<{}/>'. Supported: <trem/>, <trem:1/>, <trem:2/>, <trem:3/>", op_name),
                            });
                        }
                    }
                    continue;
                }

                // Handle XML-style operators: <~> or <slur> for slur start, </~> or </slur> for slur end, <ped> for pedal start, </ped> for pedal end
                if let Token::StartOperator(op_name) = &current_t.token {
                    let (name, strokes) = Self::parse_ornament_operator(op_name);
                    match name {
                        "~" | "slur" => {
                            // <~> or <slur> marks the start of a slur - the next note gets slur_start
                            self.advance();
                            self.in_slur = true;
                            next_element_needs_slur_start = true;
                        }
                        "ped" => {
                            // <ped> marks the start of a pedal - the next note gets pedal_start
                            self.advance();
                            self.in_pedal = true;
                            next_element_needs_pedal_start = true;
                        }
                        "8va" => {
                            // <8va> marks the start of an ottava alta - play one octave higher
                            self.advance();
                            next_element_needs_ottava_start = Some(OttavaType::Alta);
                            current_ottava = Some(OttavaType::Alta);
                        }
                        "8vb" => {
                            // <8vb> marks the start of an ottava bassa - play one octave lower
                            self.advance();
                            next_element_needs_ottava_start = Some(OttavaType::Bassa);
                            current_ottava = Some(OttavaType::Bassa);
                        }
                        "trem" => {
                            // <trem> marks the start of a two-note tremolo
                            self.advance();
                            in_two_note_tremolo = Some(strokes);
                            two_note_tremolo_elements.clear();
                        }
                        _ => {
                            let line = current_t.line;
                            let column = current_t.column;
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: format!("Unknown operator '<{}>'. Supported operators: <~> or <slur> (slur), <ped> (pedal), <8va>, <8vb>, <trem> (two-note tremolo)", op_name),
                            });
                        }
                    }
                    continue;
                }

                if let Token::EndOperator(op_name) = &current_t.token {
                    let op_name = op_name.clone();
                    let err_line = current_t.line;
                    let err_column = current_t.column;
                    match op_name.as_str() {
                        "~" | "slur" => {
                            // </~> or </slur> marks the end of a slur - the previous note gets slur_stop
                            self.advance();
                            self.in_slur = false;
                            // Apply slur_stop to the last element we added
                            if let Some(last_element) = elements.last_mut() {
                                match last_element {
                                    Element::Note(note) => note.slur_stop = true,
                                    Element::Chord { slur_stop, .. } => *slur_stop = true,
                                    _ => {}
                                }
                            }
                        }
                        "ped" => {
                            // </ped> marks the end of a pedal - the previous note gets pedal_stop
                            self.advance();
                            self.in_pedal = false;
                            // Apply pedal_stop to the last element we added
                            if let Some(last_element) = elements.last_mut() {
                                match last_element {
                                    Element::Note(note) => note.pedal_stop = true,
                                    Element::Chord { pedal_stop, .. } => *pedal_stop = true,
                                    _ => {}
                                }
                            }
                        }
                        "8va" | "8vb" => {
                            // </8va> or </8vb> marks the end of an ottava - the previous note gets ottava_stop
                            self.advance();
                            // Apply ottava_stop to the last element we added
                            if let Some(last_element) = elements.last_mut() {
                                match last_element {
                                    Element::Note(note) => note.ottava_stop = true,
                                    Element::Chord { ottava_stop, .. } => *ottava_stop = true,
                                    _ => {}
                                }
                            }
                            // Clear the ottava state - we're no longer inside an ottava region
                            current_ottava = None;
                        }
                        "trem" => {
                            // </trem> marks the end of a two-note tremolo
                            self.advance();
                            if let Some(strokes) = in_two_note_tremolo.take() {
                                // Two-note tremolo requires exactly 2 elements (notes or chords)
                                if two_note_tremolo_elements.len() != 2 {
                                    return Err(GenError::ParseError {
                                        line: err_line,
                                        column: err_column,
                                        message: format!(
                                            "Two-note tremolo requires exactly 2 notes or chords, found {}. Use syntax: <trem> Cp=Dp </trem>",
                                            two_note_tremolo_elements.len()
                                        ),
                                    });
                                }
                                // Apply TremoloStart to first element, TremoloStop to second
                                let mut first = two_note_tremolo_elements.remove(0);
                                let mut second = two_note_tremolo_elements.remove(0);
                                match &mut first {
                                    Element::Note(note) => note.ornaments.push(Ornament::TremoloStart(strokes)),
                                    Element::Chord { ornaments, .. } => ornaments.push(Ornament::TremoloStart(strokes)),
                                    _ => {}
                                }
                                match &mut second {
                                    Element::Note(note) => note.ornaments.push(Ornament::TremoloStop(strokes)),
                                    Element::Chord { ornaments, .. } => ornaments.push(Ornament::TremoloStop(strokes)),
                                    _ => {}
                                }
                                elements.push(first);
                                elements.push(second);
                                note_index_in_measure += 2;
                            }
                        }
                        _ => {
                            return Err(GenError::ParseError {
                                line: err_line,
                                column: err_column,
                                message: format!("Unknown operator '</{}>'. Supported operators: </~> or </slur> (slur end), </ped> (pedal end), </8va>, </8vb>, </trem>", op_name),
                            });
                        }
                    }
                    continue;
                }

                if current_t.token == Token::LeftBracket {
                    // This is a bracket group - parse it, then get tuplet/rhythm AFTER
                    let (mut grouped_elements, has_pending_tie, _) = self.parse_bracket_group(group_octave_offset)?;

                    // Apply chord annotations, measure octave modifier, and ottava shift to notes/rests in the bracket group
                    for element in &mut grouped_elements {
                        match element {
                            Element::Note(note) => {
                                if let Some(parsed) = self.chord_annotations.get_chord(self.current_measure_index, note_index_in_measure) {
                                    // If attached, inherit duration from the note
                                    let (dur, dot) = if parsed.attached {
                                        (note.duration, note.dotted)
                                    } else {
                                        (parsed.duration, parsed.dotted)
                                    };
                                    note.chord = Some(ChordAnnotation::with_duration(
                                        parsed.symbol.clone(),
                                        dur,
                                        dot,
                                    ));
                                }
                                // Apply measure octave modifier
                                if let Some(&offset) = self.measure_octave_modifiers.get(&self.current_measure_index) {
                                    note.octave = Self::apply_octave_offset(note.octave, offset);
                                }
                                // Apply ottava octave shift
                                if let Some(ottava_type) = current_ottava {
                                    let ottava_offset = match ottava_type {
                                        OttavaType::Alta => 1,
                                        OttavaType::Bassa => -1,
                                    };
                                    note.octave = Self::apply_octave_offset(note.octave, ottava_offset);
                                }
                                note_index_in_measure += 1;
                            }
                            Element::Rest { duration, dotted, chord, .. } => {
                                if let Some(parsed) = self.chord_annotations.get_chord(self.current_measure_index, note_index_in_measure) {
                                    // If attached, inherit duration from the rest
                                    let (dur, dot) = if parsed.attached {
                                        (*duration, *dotted)
                                    } else {
                                        (parsed.duration, parsed.dotted)
                                    };
                                    *chord = Some(ChordAnnotation::with_duration(
                                        parsed.symbol.clone(),
                                        dur,
                                        dot,
                                    ));
                                }
                                note_index_in_measure += 1;
                            }
                            Element::Chord { notes, .. } => {
                                // Apply measure octave modifier to all notes in the chord
                                if let Some(&offset) = self.measure_octave_modifiers.get(&self.current_measure_index) {
                                    for note in notes.iter_mut() {
                                        note.octave = Self::apply_octave_offset(note.octave, offset);
                                    }
                                }
                                // Apply ottava octave shift to all notes in the chord
                                if let Some(ottava_type) = current_ottava {
                                    let ottava_offset = match ottava_type {
                                        OttavaType::Alta => 1,
                                        OttavaType::Bassa => -1,
                                    };
                                    for note in notes.iter_mut() {
                                        note.octave = Self::apply_octave_offset(note.octave, ottava_offset);
                                    }
                                }
                                note_index_in_measure += 1;
                            }
                        }
                    }

                    // If there's a pending tie_stop, apply it to the first note
                    if next_note_has_tie_stop {
                        if let Some(Element::Note(note)) = grouped_elements.first_mut() {
                            note.tie_stop = true;
                        }
                        next_note_has_tie_stop = false;
                    }

                    // Check if there's a plus after the group (tie from last note)
                    if let Some(t) = self.current() {
                        if t.token == Token::Plus {
                            self.advance();
                            if let Some(Element::Note(note)) = grouped_elements.last_mut() {
                                note.tie_start = true;
                            }
                            next_note_has_tie_stop = true;
                        }
                    }

                    // If the bracket group ended with a tie, propagate it
                    if has_pending_tie {
                        next_note_has_tie_stop = true;
                    }

                    // Apply slur_start to first element if we just saw <~>
                    if next_element_needs_slur_start {
                        if let Some(first_element) = grouped_elements.first_mut() {
                            match first_element {
                                Element::Note(note) => note.slur_start = true,
                                Element::Chord { slur_start, .. } => *slur_start = true,
                                _ => {}
                            }
                        }
                        next_element_needs_slur_start = false;
                    }

                    // Apply pedal_start to first element if we just saw <ped>
                    if next_element_needs_pedal_start {
                        if let Some(first_element) = grouped_elements.first_mut() {
                            match first_element {
                                Element::Note(note) => note.pedal_start = true,
                                Element::Chord { pedal_start, .. } => *pedal_start = true,
                                _ => {}
                            }
                        }
                        next_element_needs_pedal_start = false;
                    }

                    // Apply ottava_start to first element if we just saw <8va> or <8vb>
                    if let Some(ottava_type) = next_element_needs_ottava_start.take() {
                        if let Some(first_element) = grouped_elements.first_mut() {
                            match first_element {
                                Element::Note(note) => note.ottava_start = Some(ottava_type),
                                Element::Chord { ottava_start, .. } => *ottava_start = Some(ottava_type),
                                _ => {}
                            }
                        }
                    }

                    // Check for articulations after the bracket group (applies to all notes)
                    let group_articulations = self.parse_articulations();
                    if !group_articulations.is_empty() {
                        for element in &mut grouped_elements {
                            match element {
                                Element::Note(note) => {
                                    note.articulations = group_articulations.clone();
                                }
                                Element::Chord { articulations, .. } => {
                                    *articulations = group_articulations.clone();
                                }
                                _ => {}
                            }
                        }
                    }

                    elements.extend(grouped_elements);
                    continue;
                }
            }

            // Not a bracket or paren group, restore position and parse as normal element
            self.position = saved_position;

            {
                let mut element = self.parse_element(None)?;

                // Apply the dynamic that was parsed before the octave modifiers
                // (parse_element will have parsed its own dynamic, but we may have one from before)
                if element_dynamic != DynamicMarking::None {
                    match &mut element {
                        Element::Note(note) => note.dynamic = element_dynamic,
                        Element::Rest { dynamic, .. } => *dynamic = element_dynamic,
                        Element::Chord { dynamic, .. } => *dynamic = element_dynamic,
                    }
                }

                // Apply the attack dynamic that was parsed before the octave modifiers
                if element_attack_dynamic != DynamicMarking::None {
                    match &mut element {
                        Element::Note(note) => note.attack_dynamic = element_attack_dynamic,
                        Element::Rest { attack_dynamic, .. } => *attack_dynamic = element_attack_dynamic,
                        Element::Chord { attack_dynamic, .. } => *attack_dynamic = element_attack_dynamic,
                    }
                }

                // Apply chord annotation to notes or rests
                match &mut element {
                    Element::Note(note) => {
                        if let Some(parsed) = self.chord_annotations.get_chord(self.current_measure_index, note_index_in_measure) {
                            // If attached, inherit duration from the note
                            let (dur, dot) = if parsed.attached {
                                (note.duration, note.dotted)
                            } else {
                                (parsed.duration, parsed.dotted)
                            };
                            note.chord = Some(ChordAnnotation::with_duration(
                                parsed.symbol.clone(),
                                dur,
                                dot,
                            ));
                        }
                    }
                    Element::Rest { duration, dotted, chord, .. } => {
                        if let Some(parsed) = self.chord_annotations.get_chord(self.current_measure_index, note_index_in_measure) {
                            // If attached, inherit duration from the rest
                            let (dur, dot) = if parsed.attached {
                                (*duration, *dotted)
                            } else {
                                (parsed.duration, parsed.dotted)
                            };
                            *chord = Some(ChordAnnotation::with_duration(
                                parsed.symbol.clone(),
                                dur,
                                dot,
                            ));
                        }
                    }
                    Element::Chord { .. } => {
                        // Chords don't get lead sheet annotations (they ARE the chord)
                    }
                }

                // Apply tie_stop if pending from previous hyphen
                if next_note_has_tie_stop {
                    if let Element::Note(note) = &mut element {
                        note.tie_stop = true;
                    }
                    next_note_has_tie_stop = false;
                }

                // Check if there's a plus after this note (tie to next note)
                if let Some(t) = self.current() {
                    if t.token == Token::Plus {
                        self.advance();
                        if let Element::Note(note) = &mut element {
                            note.tie_start = true;
                        }
                        next_note_has_tie_stop = true;
                    }
                }

                // Apply measure octave modifier to notes
                if let Element::Note(note) = &mut element {
                    if let Some(&offset) = self.measure_octave_modifiers.get(&self.current_measure_index) {
                        note.octave = Self::apply_octave_offset(note.octave, offset);
                    }
                }

                // Apply ottava octave shift to notes inside 8va/8vb regions
                // 8va: notes sound one octave higher, so we add +1 to the octave
                // 8vb: notes sound one octave lower, so we add -1 to the octave
                if let Some(ottava_type) = current_ottava {
                    let ottava_offset = match ottava_type {
                        OttavaType::Alta => 1,  // 8va: +1 octave
                        OttavaType::Bassa => -1, // 8vb: -1 octave
                    };
                    match &mut element {
                        Element::Note(note) => {
                            note.octave = Self::apply_octave_offset(note.octave, ottava_offset);
                        }
                        Element::Chord { notes, .. } => {
                            for note in notes.iter_mut() {
                                note.octave = Self::apply_octave_offset(note.octave, ottava_offset);
                            }
                        }
                        _ => {}
                    }
                }

                // Apply slur_start if we just saw <~>
                if next_element_needs_slur_start {
                    match &mut element {
                        Element::Note(note) => note.slur_start = true,
                        Element::Chord { slur_start, .. } => *slur_start = true,
                        _ => {}
                    }
                    next_element_needs_slur_start = false;
                }

                // Apply pedal_start if we just saw <ped>
                if next_element_needs_pedal_start {
                    match &mut element {
                        Element::Note(note) => note.pedal_start = true,
                        Element::Chord { pedal_start, .. } => *pedal_start = true,
                        _ => {}
                    }
                    next_element_needs_pedal_start = false;
                }

                // Apply ottava_start if we just saw <8va> or <8vb>
                if let Some(ottava_type) = next_element_needs_ottava_start.take() {
                    match &mut element {
                        Element::Note(note) => note.ottava_start = Some(ottava_type),
                        Element::Chord { ottava_start, .. } => *ottava_start = Some(ottava_type),
                        _ => {}
                    }
                }

                // Apply pending ornaments (from <trem/>: syntax)
                if !pending_ornaments.is_empty() {
                    match &mut element {
                        Element::Note(note) => note.ornaments.extend(pending_ornaments.drain(..)),
                        Element::Chord { ornaments, .. } => ornaments.extend(pending_ornaments.drain(..)),
                        _ => { pending_ornaments.clear(); }
                    }
                }

                // If inside a two-note tremolo, collect elements instead of pushing directly
                if in_two_note_tremolo.is_some() {
                    two_note_tremolo_elements.push(element);
                    continue;
                }

                // Increment note index for both notes and rests
                if matches!(element, Element::Note(_) | Element::Rest { .. }) {
                    note_index_in_measure += 1;
                }

                elements.push(element);
            }
        }

        if elements.is_empty() && !repeat_start && !repeat_end && ending.is_none() {
            Ok((None, next_note_has_tie_stop, ending, current_ottava))
        } else {
            Ok((Some(Measure {
                elements,
                voices: vec![],
                repeat_start,
                repeat_end,
                ending,
                key_change: None,
                tempo_change: None,
                time_sig_change: None,
                is_pickup: false,
                treble_elements: None,
                bass_elements: None,
                treble_voices: vec![],
                bass_voices: vec![],
            }), next_note_has_tie_stop, ending, current_ottava))
        }
    }

    /// Parse a bracket group with new syntax: ^[C D E]3/ (octave before, tuplet+rhythm after)
    /// group_octave_offset: octave modifier parsed before the bracket
    /// Returns: (elements, has_pending_tie_stop, _unused)
    fn parse_bracket_group(&mut self, group_octave_offset: i8) -> Result<(Vec<Element>, bool, bool), GenError> {
        let (line, column) = self
            .current()
            .map(|t| (t.line, t.column))
            .unwrap_or((0, 0));

        // Consume the opening bracket
        self.advance(); // [

        // Parse the notes inside the bracket, tracking ties
        let mut raw_elements = Vec::new();
        let mut pending_tie_stop = false;

        while let Some(t) = self.current() {
            if t.token == Token::RightBracket {
                break;
            }
            if t.token == Token::Whitespace {
                self.advance();
                continue;
            }
            if t.token == Token::Newline {
                return Err(GenError::ParseError {
                    line,
                    column,
                    message: "Unexpected newline inside bracket group".to_string(),
                });
            }

            // Check for chord group inside bracket (simultaneous notes)
            if t.token == Token::LeftParen {
                let chord_element = self.parse_chord_group(0, DynamicMarking::None, DynamicMarking::None)?; // no additional octave offset, no dynamics
                raw_elements.push(chord_element);
                continue;
            }

            // Parse element without tuplet context for now
            let mut element = self.parse_element(None)?;

            // Apply tie_stop if there was a tie from the previous element
            if pending_tie_stop {
                if let Element::Note(note) = &mut element {
                    note.tie_stop = true;
                }
                pending_tie_stop = false;
            }

            // Check for tie (plus) after this element
            if let Some(t) = self.current() {
                if t.token == Token::Plus {
                    self.advance();
                    if let Element::Note(note) = &mut element {
                        note.tie_start = true;
                    }
                    pending_tie_stop = true;
                }
            }

            raw_elements.push(element);
        }

        // Consume the closing bracket
        if let Some(t) = self.current() {
            if t.token == Token::RightBracket {
                self.advance();
            } else {
                return Err(GenError::ParseError {
                    line,
                    column,
                    message: "Expected closing bracket ]".to_string(),
                });
            }
        }

        if raw_elements.is_empty() {
            return Err(GenError::ParseError {
                line,
                column,
                message: "Bracket group cannot be empty".to_string(),
            });
        }

        // Parse optional tuplet number AFTER the closing bracket
        let tuplet_number = if let Some(t) = self.current() {
            if let Token::Number(n) = t.token {
                self.advance();
                Some(n)
            } else {
                None
            }
        } else {
            None
        };

        // Parse rhythm modifiers AFTER the bracket (and after tuplet number if present)
        let (group_duration, group_dotted) = self.parse_rhythm()?;

        // If this is a tuplet (has a number), apply tuplet info to all elements
        if let Some(actual_notes) = tuplet_number {
            let tuplet_context = TupletContext {
                default_duration: group_duration,
            };

            let mut elements = Vec::with_capacity(raw_elements.len());
            let last_idx = raw_elements.len() - 1;

            for (i, element) in raw_elements.into_iter().enumerate() {
                let mut tuplet_info = TupletInfo::new(actual_notes);
                tuplet_info.is_start = i == 0;
                tuplet_info.is_stop = i == last_idx;

                let element_with_tuplet = match element {
                    Element::Note(mut note) => {
                        // If note doesn't have an explicit duration, use the tuplet's default
                        if note.duration == Duration::Quarter {
                            note.duration = tuplet_context.default_duration;
                        }
                        note.tuplet = Some(tuplet_info);

                        // Apply group octave offset
                        if group_octave_offset != 0 {
                            note.octave = Self::apply_octave_offset(note.octave, group_octave_offset);
                        }

                        Element::Note(note)
                    }
                    Element::Rest { duration, dotted, dynamic, attack_dynamic, source_span, .. } => {
                        // If rest doesn't have explicit duration, use tuplet's default
                        let final_duration = if duration == Duration::Quarter {
                            tuplet_context.default_duration
                        } else {
                            duration
                        };
                        Element::Rest {
                            duration: final_duration,
                            dotted,
                            tuplet: Some(tuplet_info),
                            chord: None,
                            dynamic,
                            attack_dynamic,
                            source_span,
                        }
                    }
                    Element::Chord { mut notes, duration, dotted, chord_annotation, slur_start, slur_stop, pedal_start, pedal_stop, dynamic, attack_dynamic, articulations, source_span, .. } => {
                        // If chord doesn't have explicit duration, use tuplet's default
                        let final_duration = if duration == Duration::Quarter {
                            tuplet_context.default_duration
                        } else {
                            duration
                        };
                        // Apply group octave offset to all notes in chord
                        if group_octave_offset != 0 {
                            for note in &mut notes {
                                note.octave = Self::apply_octave_offset(note.octave, group_octave_offset);
                            }
                        }
                        Element::Chord {
                            notes,
                            duration: final_duration,
                            dotted,
                            tuplet: Some(tuplet_info),
                            chord_annotation,
                            slur_start,
                            slur_stop,
                            pedal_start,
                            pedal_stop,
                            ottava_start: None,
                            ottava_stop: false,
                            dynamic,
                            attack_dynamic,
                            articulations,
                            ornaments: Vec::new(),
                            source_span,
                        }
                    }
                };
                elements.push(element_with_tuplet);
            }

            Ok((elements, pending_tie_stop, false))
        } else {
            // This is a rhythm grouping (no tuplet number)
            // Apply the group's rhythm to all elements that don't have an explicit rhythm
            let mut elements = Vec::with_capacity(raw_elements.len());

            for element in raw_elements.into_iter() {
                let element_with_rhythm = match element {
                    Element::Note(mut note) => {
                        // If note doesn't have an explicit duration, use the group's rhythm
                        if note.duration == Duration::Quarter && group_duration != Duration::Quarter {
                            note.duration = group_duration;
                            note.dotted = group_dotted;
                        }

                        // Apply group octave offset
                        if group_octave_offset != 0 {
                            note.octave = Self::apply_octave_offset(note.octave, group_octave_offset);
                        }

                        Element::Note(note)
                    }
                    Element::Rest { duration, dotted, tuplet, dynamic, attack_dynamic, source_span, .. } => {
                        // If rest doesn't have explicit duration, use group's rhythm
                        let final_duration = if duration == Duration::Quarter && group_duration != Duration::Quarter {
                            group_duration
                        } else {
                            duration
                        };
                        let final_dotted = if duration == Duration::Quarter && group_duration != Duration::Quarter {
                            group_dotted
                        } else {
                            dotted
                        };
                        Element::Rest {
                            duration: final_duration,
                            dotted: final_dotted,
                            tuplet,
                            chord: None,
                            dynamic,
                            attack_dynamic,
                            source_span,
                        }
                    }
                    Element::Chord { mut notes, duration, dotted, tuplet, chord_annotation, slur_start, slur_stop, pedal_start, pedal_stop, ottava_start, ottava_stop, dynamic, attack_dynamic, articulations, ornaments, source_span } => {
                        // If chord doesn't have explicit duration, use group's rhythm
                        let final_duration = if duration == Duration::Quarter && group_duration != Duration::Quarter {
                            group_duration
                        } else {
                            duration
                        };
                        let final_dotted = if duration == Duration::Quarter && group_duration != Duration::Quarter {
                            group_dotted
                        } else {
                            dotted
                        };
                        // Apply group octave offset to all notes in chord
                        if group_octave_offset != 0 {
                            for note in &mut notes {
                                note.octave = Self::apply_octave_offset(note.octave, group_octave_offset);
                            }
                        }
                        Element::Chord {
                            notes,
                            duration: final_duration,
                            dotted: final_dotted,
                            tuplet,
                            chord_annotation,
                            slur_start,
                            slur_stop,
                            pedal_start,
                            pedal_stop,
                            ottava_start,
                            ottava_stop,
                            dynamic,
                            attack_dynamic,
                            articulations,
                            ornaments,
                            source_span,
                        }
                    }
                };
                elements.push(element_with_rhythm);
            }

            Ok((elements, pending_tie_stop, false))
        }
    }

    /// Parse a chord group (simultaneous notes): (C E G)p
    /// group_octave_offset: octave modifier parsed before the parenthesis
    /// dynamic: dynamic marking parsed before the chord
    fn parse_chord_group(&mut self, group_octave_offset: i8, dynamic: DynamicMarking, attack_dynamic: DynamicMarking) -> Result<Element, GenError> {
        let (start_line, start_column) = self
            .current()
            .map(|t| (t.line, t.column))
            .unwrap_or((0, 0));

        // Consume the opening parenthesis
        self.advance(); // (

        // Parse the notes inside the parentheses
        let mut notes = Vec::new();

        while let Some(t) = self.current() {
            if t.token == Token::RightParen {
                break;
            }
            if t.token == Token::Whitespace {
                self.advance();
                continue;
            }
            if t.token == Token::Newline {
                return Err(GenError::ParseError {
                    line: start_line,
                    column: start_column,
                    message: "Unexpected newline inside chord group".to_string(),
                });
            }

            // Parse octave modifiers for this note
            let octave = self.parse_octave_modifiers();

            // Parse note name
            let current = self.current().ok_or(GenError::ParseError {
                line: start_line,
                column: start_column,
                message: "Expected note in chord group".to_string(),
            })?;

            match &current.token {
                Token::NoteA | Token::NoteB | Token::NoteC | Token::NoteD | Token::NoteE
                | Token::NoteF | Token::NoteG => {
                    let name = self.parse_note_name()?;
                    let accidental = self.parse_accidental();
                    // Notes inside chord don't have individual duration - it's applied to the whole chord

                    let mut note = Note {
                        name,
                        accidental,
                        octave,
                        duration: Duration::Quarter, // Placeholder, will be overwritten
                        dotted: false,
                        tuplet: None,
                        tie_start: false,
                        tie_stop: false,
                        slur_start: false,
                        slur_stop: false,
                        pedal_start: false,
                        pedal_stop: false,
                        ottava_start: None,
                        ottava_stop: false,
                        chord: None,
                        dynamic: DynamicMarking::None,
                        attack_dynamic: DynamicMarking::None,
                        articulations: Vec::new(),
                        ornaments: Vec::new(),
                        source_span: None, // Individual chord notes don't get spans; the chord does
                    };

                    // Apply group octave offset
                    if group_octave_offset != 0 {
                        note.octave = Self::apply_octave_offset(note.octave, group_octave_offset);
                    }

                    notes.push(note);
                }
                _ => {
                    return Err(GenError::ParseError {
                        line: current.line,
                        column: current.column,
                        message: format!("Expected note in chord group, got {:?}", current.token),
                    });
                }
            }
        }

        // Consume the closing parenthesis
        if let Some(t) = self.current() {
            if t.token == Token::RightParen {
                self.advance();
            } else {
                return Err(GenError::ParseError {
                    line: start_line,
                    column: start_column,
                    message: "Expected closing parenthesis )".to_string(),
                });
            }
        }

        if notes.is_empty() {
            return Err(GenError::ParseError {
                line: start_line,
                column: start_column,
                message: "Chord group cannot be empty".to_string(),
            });
        }

        // Parse rhythm modifiers AFTER the parenthesis
        let (duration, dotted) = self.parse_rhythm()?;
        // Parse articulations AFTER rhythm
        let articulations = self.parse_articulations();
        // Calculate source span for the entire chord group
        let source_span = self.calculate_source_span(start_line, start_column);

        Ok(Element::Chord {
            notes,
            duration,
            dotted,
            tuplet: None,
            chord_annotation: None,
            slur_start: false,
            slur_stop: false,
            pedal_start: false,
            pedal_stop: false,
            ottava_start: None,
            ottava_stop: false,
            dynamic,
            attack_dynamic,
            articulations,
            ornaments: Vec::new(),
            source_span,
        })
    }

    /// Parse a single element (note or rest with rhythm)
    /// Syntax order: [attack_dynamic:][dynamic][octave][note][accidental][rhythm][articulation]
    /// Examples: \ff ^C#/ (forte eighth C# up), \p _Bbp (piano half Bb down), C (quarter C)
    /// Dynamics are prefix tokens (\mf) and persist until the next dynamic marking
    /// Attack dynamics (sfz:, fp:, etc.) apply only to the single note they're attached to
    fn parse_element(&mut self, tuplet_info: Option<TupletInfo>) -> Result<Element, GenError> {
        let (start_line, start_column) = self
            .current()
            .map(|t| (t.line, t.column))
            .unwrap_or((0, 0));

        // Check for attack dynamic prefix (sfz:, fp:, etc.) - only applies to this note
        let attack_dynamic = self.parse_attack_dynamic_prefix();

        // Check for dynamic prefix (\mf, \ff, etc.) - only applies to this note
        let dynamic = self.parse_dynamic_prefix();

        // Parse octave modifiers (^ or _)
        let octave = self.parse_octave_modifiers();

        // Parse note or rest
        let current = self.current().ok_or(GenError::ParseError {
            line: start_line,
            column: start_column,
            message: "Expected note or rest".to_string(),
        })?;

        match &current.token {
            Token::Rest => {
                self.advance();
                // Parse rhythm suffix
                let (duration, dotted) = self.parse_rhythm()?;
                // Calculate source span
                let source_span = self.calculate_source_span(start_line, start_column);
                Ok(Element::Rest { duration, dotted, tuplet: tuplet_info, chord: None, dynamic, attack_dynamic, source_span })
            }
            Token::NoteA | Token::NoteB | Token::NoteC | Token::NoteD | Token::NoteE
            | Token::NoteF | Token::NoteG => {
                let name = self.parse_note_name()?;
                // Parse accidental (after note name)
                let accidental = self.parse_accidental();
                // Parse rhythm suffix
                let (duration, dotted) = self.parse_rhythm()?;
                // Parse articulations (after rhythm)
                let articulations = self.parse_articulations();
                // Calculate source span
                let source_span = self.calculate_source_span(start_line, start_column);

                Ok(Element::Note(Note {
                    name,
                    accidental,
                    octave,
                    duration,
                    dotted,
                    tuplet: tuplet_info,
                    tie_start: false,
                    tie_stop: false,
                    slur_start: false,
                    slur_stop: false,
                    pedal_start: false,
                    pedal_stop: false,
                    ottava_start: None,
                    ottava_stop: false,
                    chord: None,
                    dynamic,
                    attack_dynamic,
                    articulations,
                    ornaments: Vec::new(),
                    source_span,
                }))
            }
            _ => Err(GenError::ParseError {
                line: current.line,
                column: current.column,
                message: format!("Expected note or rest, found {:?}", current.token),
            }),
        }
    }

    /// Parse rhythm modifiers and return (Duration, dotted)
    fn parse_rhythm(&mut self) -> Result<(Duration, bool), GenError> {
        let mut slash_count = 0;
        let mut has_p = false;  // p = half note (changed from 'd' to avoid confusion with flat 'b')
        let mut has_o = false;
        let mut dotted = false;

        // Count rhythm modifiers
        loop {
            let Some(t) = self.current() else { break };

            match &t.token {
                Token::Slash => {
                    self.advance();
                    slash_count += 1;
                }
                Token::SmallP => {
                    self.advance();
                    has_p = true;
                }
                Token::SmallO => {
                    self.advance();
                    has_o = true;
                }
                Token::Asterisk => {
                    self.advance();
                    dotted = true;
                }
                _ => break,
            }
        }

        // Determine duration based on modifiers
        let duration = match (slash_count, has_p, has_o) {
            (0, false, true) => Duration::Whole,        // o
            (0, true, false) => Duration::Half,         // p
            (0, false, false) => Duration::Quarter,     // (none)
            (1, false, false) => Duration::Eighth,      // /
            (2, false, false) => Duration::Sixteenth,   // //
            (3, false, false) => Duration::ThirtySecond, // ///
            _ => Duration::Quarter, // fallback
        };

        Ok((duration, dotted))
    }

    /// Parse attack dynamic prefix (e.g., sfz:, fp:, sf:) BEFORE a note
    /// Returns the dynamic marking if found, otherwise None
    /// Attack dynamics apply only to the single note they're attached to (not persisted)
    fn parse_attack_dynamic_prefix(&mut self) -> DynamicMarking {
        if let Some(t) = self.current() {
            if let Token::AttackDynamic(dyn_str) = &t.token {
                let dynamic = DynamicMarking::from_str(dyn_str).unwrap_or(DynamicMarking::None);
                self.advance();
                // Skip whitespace after attack dynamic
                while let Some(t) = self.current() {
                    if t.token == Token::Whitespace {
                        self.advance();
                    } else {
                        break;
                    }
                }
                return dynamic;
            }
        }
        DynamicMarking::None
    }

    /// Parse dynamic prefix (e.g., \mf, \pp, \ff) BEFORE a note
    /// Returns the dynamic marking if found, otherwise None
    /// The dynamic only applies to the immediately following note (not persisted)
    fn parse_dynamic_prefix(&mut self) -> DynamicMarking {
        if let Some(t) = self.current() {
            if let Token::Dynamic(dyn_str) = &t.token {
                let dynamic = DynamicMarking::from_str(dyn_str).unwrap_or(DynamicMarking::None);
                self.advance();
                // Skip whitespace after dynamic
                while let Some(t) = self.current() {
                    if t.token == Token::Whitespace {
                        self.advance();
                    } else {
                        break;
                    }
                }
                return dynamic;
            }
        }
        DynamicMarking::None
    }

    /// Parse articulation suffixes (e.g., . ! - `) AFTER rhythm modifiers
    /// Returns a Vec of articulations (can be stacked, e.g., C!. = accent + staccato)
    /// Articulations do NOT persist - they apply only to this note
    fn parse_articulations(&mut self) -> Vec<Articulation> {
        let mut articulations = Vec::new();
        loop {
            let Some(t) = self.current() else { break };
            match &t.token {
                Token::Dot => {
                    self.advance();
                    articulations.push(Articulation::Staccato);
                }
                Token::Exclamation => {
                    self.advance();
                    articulations.push(Articulation::Accent);
                }
                Token::Hyphen => {
                    self.advance();
                    articulations.push(Articulation::Tenuto);
                }
                Token::Backtick => {
                    self.advance();
                    articulations.push(Articulation::Marcato);
                }
                _ => break,
            }
        }
        articulations
    }

    fn parse_note_name(&mut self) -> Result<NoteName, GenError> {
        let current = self.current().ok_or(GenError::ParseError {
            line: 0,
            column: 0,
            message: "Expected note name".to_string(),
        })?;

        let name = match &current.token {
            Token::NoteA => NoteName::A,
            Token::NoteB => NoteName::B,
            Token::NoteC => NoteName::C,
            Token::NoteD => NoteName::D,
            Token::NoteE => NoteName::E,
            Token::NoteF => NoteName::F,
            Token::NoteG => NoteName::G,
            _ => {
                return Err(GenError::ParseError {
                    line: current.line,
                    column: current.column,
                    message: format!("Expected note name, found {:?}", current.token),
                })
            }
        };

        self.advance();
        Ok(name)
    }

    /// Parse octave modifiers BEFORE the note name
    /// Examples: ^ (octave up), _ (octave down), ^^ (two octaves up)
    fn parse_octave_modifiers(&mut self) -> Octave {
        let mut octave_offset = 0i8;
        while let Some(t) = self.current() {
            match &t.token {
                Token::Underscore => {
                    octave_offset -= 1;
                    self.advance();
                }
                Token::Caret => {
                    octave_offset += 1;
                    self.advance();
                }
                _ => break,
            }
        }

        match octave_offset {
            i if i <= -2 => Octave::DoubleLow,
            -1 => Octave::Low,
            0 => Octave::Middle,
            1 => Octave::High,
            _ => Octave::DoubleHigh,
        }
    }

    /// Parse ornament operator name and optional stroke count
    /// Examples: "trem" -> ("trem", 2), "trem:1" -> ("trem", 1), "trem:3" -> ("trem", 3)
    fn parse_ornament_operator(op_name: &str) -> (&str, u8) {
        if let Some(colon_pos) = op_name.find(':') {
            let name = &op_name[..colon_pos];
            let strokes_str = &op_name[colon_pos + 1..];
            let strokes = strokes_str.parse::<u8>().unwrap_or(2).clamp(1, 3);
            (name, strokes)
        } else {
            (op_name, 2) // Default to 2 strokes
        }
    }

    /// Parse accidental AFTER the note name
    /// Examples: # (sharp), ## (double sharp), b (flat), bb (double flat), % (force natural)
    fn parse_accidental(&mut self) -> Accidental {
        if let Some(t) = self.current() {
            match &t.token {
                Token::DoubleSharp => {
                    self.advance();
                    Accidental::DoubleSharp
                }
                Token::Sharp => {
                    self.advance();
                    Accidental::Sharp
                }
                Token::DoubleFlat => {
                    self.advance();
                    Accidental::DoubleFlat
                }
                Token::Flat => {
                    self.advance();
                    Accidental::Flat
                }
                Token::Natural => {
                    self.advance();
                    Accidental::ForceNatural
                }
                _ => Accidental::Natural,
            }
        } else {
            Accidental::Natural
        }
    }

    /// Apply an octave offset to an existing octave value
    fn apply_octave_offset(base_octave: Octave, offset: i8) -> Octave {
        // Convert current octave to offset value
        let base_value = match base_octave {
            Octave::DoubleLow => -2,
            Octave::Low => -1,
            Octave::Middle => 0,
            Octave::High => 1,
            Octave::DoubleHigh => 2,
        };

        // Apply offset and convert back to Octave
        let new_value = base_value + offset;
        match new_value {
            i if i <= -2 => Octave::DoubleLow,
            -1 => Octave::Low,
            0 => Octave::Middle,
            1 => Octave::High,
            _ => Octave::DoubleHigh,
        }
    }
}
/// Extract metadata block from source (can be at top or bottom).
///
/// Returns (metadata_content, remaining_source)
///
/// # Example
/// ```ignore
/// use gen::parser::first_pass::extract_metadata;
///
/// let source = "---\ntitle: My Song\n---\nC D E F";
/// let (metadata, music) = extract_metadata(source);
/// assert!(metadata.is_some());
/// assert_eq!(music, "\nC D E F");
/// ```
pub(crate) fn extract_metadata(source: &str) -> (Option<String>, String) {
    let lines: Vec<&str> = source.lines().collect();

    // Find the metadata block (between --- markers)
    let mut start_idx = None;
    let mut end_idx = None;

    for (i, line) in lines.iter().enumerate() {
        if line.trim() == "---" {
            if start_idx.is_none() {
                start_idx = Some(i);
            } else {
                end_idx = Some(i);
                break;
            }
        }
    }

    match (start_idx, end_idx) {
        (Some(start), Some(end)) => {
            // Extract metadata content (between the --- markers)
            let metadata_content: String = lines[start + 1..end].join("\n");

            // Remove metadata lines from the source
            let remaining: Vec<&str> = lines[..start]
                .iter()
                .chain(lines[end + 1..].iter())
                .copied()
                .collect();

            (Some(metadata_content), remaining.join("\n"))
        }
        _ => (None, source.to_string()),
    }
}

/// Extract mod points from inline annotations in the source.
///
/// Annotations are in the format: `@Eb:^` or `@Bb:_`
///
/// Returns (ModPoints, line_to_measure mapping)
///
/// The line_to_measure maps 1-indexed source line numbers to measure indices.
pub(crate) fn extract_mod_points(source: &str) -> (ModPoints, HashMap<usize, usize>) {
    let mut mod_points = ModPoints::default();
    let mut line_to_measure: HashMap<usize, usize> = HashMap::new();
    let mut measure_index = 0;
    let mut in_metadata = false;

    for (line_idx, line) in source.lines().enumerate() {
        let line_num = line_idx + 1; // 1-indexed
        let trimmed = line.trim();

        // Track metadata blocks (between --- markers)
        if trimmed == "---" {
            in_metadata = !in_metadata;
            continue;
        }

        // Skip lines inside metadata blocks
        if in_metadata {
            continue;
        }

        // Check if this line has any music content (not just whitespace/annotations)
        // Find the first @ that starts a mod point annotation
        let content_before_annotation = if let Some(at_pos) = line.find('@') {
            // Check if this @ is followed by Eb: or Bb: pattern
            let rest = &line[at_pos..];
            if rest.len() >= 4
                && (rest[1..].to_lowercase().starts_with("eb:")
                    || rest[1..].to_lowercase().starts_with("bb:"))
            {
                &line[..at_pos]
            } else {
                line
            }
        } else {
            line
        };

        // Skip lines that are only whitespace
        let content_trimmed = content_before_annotation.trim();
        if !content_trimmed.is_empty() {
            line_to_measure.insert(line_num, measure_index);
            measure_index += 1;
        }

        // Parse mod points from annotations
        // Look for patterns like @Eb:^ or @Bb:_
        for (i, _) in line.match_indices('@') {
            let rest = &line[i + 1..]; // Skip the @

            // Parse Group:modifier pattern
            if let Some((group_str, remainder)) = rest.split_once(':') {
                let group_str = group_str.trim();
                if let Some(group) = InstrumentGroup::from_str(group_str) {
                    // Get the modifier (first non-whitespace chars after :)
                    let modifier = remainder.split_whitespace().next().unwrap_or("");
                    let shift = match modifier {
                        "^" => Some(1i8),
                        "_" => Some(-1i8),
                        "^^" => Some(2i8),
                        "__" => Some(-2i8),
                        _ => None,
                    };
                    if let Some(shift) = shift {
                        mod_points.set_shift(line_num, group, shift);
                    }
                }
            }
        }
    }

    (mod_points, line_to_measure)
}

/// Extract chord annotations from `{chord}` patterns in source.
///
/// Syntax:
/// - `{Cmaj7}:G` - attached chord (inherits note's duration)
/// - `{Cmaj7} G` - standalone chord (default whole note duration)
/// - `{Cmaj7}p G` - standalone chord with half note duration
/// - `{Cmaj7}/ G` - standalone chord with eighth note duration
///
/// Returns mapping: measure index → note index → chord symbol
pub(crate) fn extract_chords(source: &str) -> ChordAnnotations {
    let mut annotations = ChordAnnotations::default();
    let mut measure_index = 0;
    let mut in_metadata = false;

    for line in source.lines() {
        let trimmed = line.trim();

        // Track metadata blocks
        if trimmed == "---" {
            in_metadata = !in_metadata;
            continue;
        }
        if in_metadata || trimmed.is_empty() {
            continue;
        }

        // Parse line to find chords and map to notes
        let mut note_index = 0;
        let mut pending_chord: Option<ParsedChord> = None;
        let mut i = 0;
        let line_bytes = line.as_bytes();

        while i < line.len() {
            let ch = line_bytes[i] as char;

            // Check for {chord} annotation
            if ch == '{' {
                let start = i + 1;
                let mut end = start;

                // Find closing brace
                while end < line.len() && line_bytes[end] as char != '}' {
                    end += 1;
                }

                if end < line.len() {
                    let chord_symbol = &line[start..end];
                    let after_brace = end + 1;

                    // Check if next char is ':' (attached chord syntax)
                    let attached = after_brace < line.len() && line_bytes[after_brace] as char == ':';

                    if attached {
                        // Attached chord - inherits note's duration
                        pending_chord = Some(ParsedChord::parse_with_attached(chord_symbol, true));
                        i = after_brace + 1; // Skip past ':'
                    } else {
                        // Standalone chord - check for rhythm modifiers after '}'
                        let mut rhythm_end = after_brace;
                        while rhythm_end < line.len() {
                            let c = line_bytes[rhythm_end] as char;
                            if c == 'o' || c == 'p' || c == '/' || c == '*' {
                                rhythm_end += 1;
                            } else {
                                break;
                            }
                        }

                        // Build chord string with rhythm suffix for parsing
                        let chord_with_rhythm = if rhythm_end > after_brace {
                            format!("{}{}", chord_symbol, &line[after_brace..rhythm_end])
                        } else {
                            chord_symbol.to_string()
                        };

                        pending_chord = Some(ParsedChord::parse_with_attached(&chord_with_rhythm, false));
                        i = rhythm_end;

                        // Skip whitespace after chord annotation
                        while i < line.len() {
                            let c = line_bytes[i] as char;
                            if c != ' ' && c != '\t' {
                                break;
                            }
                            i += 1;
                        }
                    }
                    continue;
                }
            }

            // Check for note or rest
            if matches!(ch, 'A' | 'B' | 'C' | 'D' | 'E' | 'F' | 'G' | '$') {
                // Apply pending chord to this note
                if let Some(chord) = pending_chord.take() {
                    annotations.set_chord(measure_index, note_index, chord);
                }
                note_index += 1;
                i += 1;
            }
            // Check for bracket group [...] - contains multiple notes
            else if ch == '[' {
                let mut depth = 1;
                let bracket_start = i;
                i += 1;
                while i < line.len() && depth > 0 {
                    match line_bytes[i] as char {
                        '[' => depth += 1,
                        ']' => depth -= 1,
                        _ => {}
                    }
                    i += 1;
                }
                // Count notes in bracket
                for &byte in &line_bytes[bracket_start..i] {
                    let c = byte as char;
                    if matches!(c, 'A' | 'B' | 'C' | 'D' | 'E' | 'F' | 'G' | '$') {
                        if let Some(chord) = pending_chord.take() {
                            annotations.set_chord(measure_index, note_index, chord);
                        }
                        note_index += 1;
                    }
                }
            } else {
                i += 1;
            }
        }

        // Move to next measure if we had notes
        if note_index > 0 {
            measure_index += 1;
        }
    }

    annotations
}

/// Generic helper to extract annotations from source with measure tracking.
/// Handles metadata block skipping and both single-part and multi-part score formats.
///
/// # Arguments
/// * `source` - The source code to extract from
/// * `prefix` - The annotation prefix to look for (e.g., "@key:", "@tempo:", "@time:")
/// * `extra_terminators` - Additional characters that terminate the annotation value (beyond space/tab/newline/@)
/// * `parser` - A function that parses the extracted string into the target type
fn extract_annotations<T, F>(
    source: &str,
    prefix: &str,
    extra_terminators: &[char],
    parser: F,
) -> HashMap<usize, T>
where
    F: Fn(&str) -> Option<T>,
{
    let mut result: HashMap<usize, T> = HashMap::new();
    let mut measure_index = 0;
    let mut in_metadata = false;
    let mut is_multi_part = false;
    let mut seen_first_continuation = false;
    let mut prev_was_continuation = false;

    // First pass: detect if this is a multi-part score
    for line in source.lines() {
        if line.trim().starts_with("@part:") {
            is_multi_part = true;
            break;
        }
    }

    for line in source.lines() {
        let trimmed = line.trim();

        // Track metadata blocks
        if trimmed == "---" {
            in_metadata = !in_metadata;
            continue;
        }
        if in_metadata {
            continue;
        }

        if is_multi_part {
            // Multi-part logic: @part: lines are measure 0
            // Subsequent measures are separated by blank lines
            // Each non-empty line after @part: block is a part line for the current measure
            let has_music = trimmed
                .chars()
                .any(|c| matches!(c, 'A' | 'B' | 'C' | 'D' | 'E' | 'F' | 'G' | '$'));

            if trimmed.starts_with("@part:") {
                // Part definition lines are measure 0
                // measure_index stays at 0
            } else if trimmed.is_empty() {
                // Blank line: if we've seen content, the next non-empty line starts a new measure block
                if seen_first_continuation && prev_was_continuation {
                    // We were in a measure block, next content is a new measure
                    prev_was_continuation = false;
                }
            } else if has_music {
                // Non-empty line with music
                if !seen_first_continuation {
                    // First content line after @part: blocks
                    seen_first_continuation = true;
                    measure_index = 1;
                    prev_was_continuation = true;
                } else if !prev_was_continuation {
                    // First line of a new measure block (after blank line)
                    measure_index += 1;
                    prev_was_continuation = true;
                }
                // else: continuation of current measure block (another part's line)
            }

            // Look for the annotation
            if let Some(pos) = line.find(prefix) {
                let start = pos + prefix.len();
                let rest = &line[start..];

                // Extract value (until whitespace or @ or extra terminators)
                let end = rest
                    .char_indices()
                    .find(|(_, ch)| {
                        *ch == ' '
                            || *ch == '\t'
                            || *ch == '\n'
                            || *ch == '@'
                            || extra_terminators.contains(ch)
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(rest.len());

                let value_str = &rest[..end];
                if let Some(parsed) = parser(value_str) {
                    result.insert(measure_index, parsed);
                }
            }
        } else {
            // Single-part logic
            if trimmed.is_empty() {
                continue;
            }

            // Check if line has music content (notes or rests)
            let has_music = line
                .chars()
                .any(|c| matches!(c, 'A' | 'B' | 'C' | 'D' | 'E' | 'F' | 'G' | '$'));

            // Look for the annotation
            if let Some(pos) = line.find(prefix) {
                let start = pos + prefix.len();
                let rest = &line[start..];

                // Extract value (until whitespace or @ or extra terminators)
                let end = rest
                    .char_indices()
                    .find(|(_, ch)| {
                        *ch == ' '
                            || *ch == '\t'
                            || *ch == '\n'
                            || *ch == '@'
                            || extra_terminators.contains(ch)
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(rest.len());

                let value_str = &rest[..end];
                if let Some(parsed) = parser(value_str) {
                    result.insert(measure_index, parsed);
                }
            }

            // Move to next measure if we had notes
            if has_music {
                measure_index += 1;
            }
        }
    }

    result
}

/// Extract key change annotations from `@key:XXX` patterns in source.
///
/// Returns mapping: measure index → key signature
pub(crate) fn extract_key_changes(source: &str) -> HashMap<usize, KeySignature> {
    extract_annotations(source, "@key:", &[], |s| KeySignature::from_str(s))
}

/// Extract measure octave modifiers from `@:^` or `@:_` patterns in source.
///
/// Returns mapping: measure index → octave offset
pub(crate) fn extract_measure_octave_modifiers(source: &str) -> HashMap<usize, i8> {
    let mut modifiers = HashMap::new();
    let mut measure_index = 0;
    let mut in_metadata = false;

    for line in source.lines() {
        let trimmed = line.trim();

        // Track metadata blocks
        if trimmed == "---" {
            in_metadata = !in_metadata;
            continue;
        }
        if in_metadata {
            continue;
        }

        // Check if line has music content (not empty or just annotations)
        let has_music_content = line.chars().any(|c| matches!(c, 'A'..='G' | '$' | '['));

        if has_music_content {
            // Look for @:^ or @:_ pattern in this line
            for (i, _) in line.match_indices("@:") {
                let rest = &line[i + 2..]; // Skip "@:"

                // Extract the modifier (^, _, ^^, __)
                let modifier = if rest.starts_with("^^") {
                    "^^"
                } else if rest.starts_with("__") {
                    "__"
                } else if rest.starts_with('^') {
                    "^"
                } else if rest.starts_with('_') {
                    "_"
                } else {
                    continue;
                };

                let offset = match modifier {
                    "^" => 1,
                    "_" => -1,
                    "^^" => 2,
                    "__" => -2,
                    _ => continue,
                };

                modifiers.insert(measure_index, offset);
                break; // Only one measure modifier per measure
            }

            measure_index += 1;
        }
    }

    modifiers
}

/// Extract pickup measure annotations from `@pickup` patterns in source.
/// Returns a HashSet of measure indices that should skip duration validation.
pub(crate) fn extract_pickup_measures(source: &str) -> HashSet<usize> {
    let mut pickups = HashSet::new();
    let mut measure_index = 0;
    let mut in_metadata = false;

    for line in source.lines() {
        let trimmed = line.trim();

        // Track metadata blocks
        if trimmed == "---" {
            in_metadata = !in_metadata;
            continue;
        }
        if in_metadata {
            continue;
        }

        // Check if line has music content
        let has_music = line.chars().any(|c| matches!(c, 'A'..='G' | '$' | '['));

        // Look for @pickup annotation
        if line.contains("@pickup") {
            pickups.insert(measure_index);
        }

        // Move to next measure if we had notes
        if has_music {
            measure_index += 1;
        }
    }

    pickups
}

/// Extract tempo change annotations from `@tempo:XXX` patterns in source.
///
/// Returns mapping: measure index → Tempo
/// For multi-part scores, measure 0 is the @part: block, each blank-line-separated block is measure 1, 2, etc.
pub(crate) fn extract_tempo_changes(source: &str) -> HashMap<usize, Tempo> {
    let parser = Parser::new(vec![]);
    extract_annotations(source, "@tempo:", &[], |s| parser.parse_tempo(s).ok())
}

/// Extract time signature change annotations from `@time:X/Y` patterns in source.
///
/// Returns mapping: measure index → TimeSignature
/// For multi-part scores, measure 0 is the @part: block, each blank-line-separated block is measure 1, 2, etc.
pub(crate) fn extract_time_sig_changes(source: &str) -> HashMap<usize, TimeSignature> {
    let parser = Parser::new(vec![]);
    extract_annotations(source, "@time:", &[], |s| parser.parse_time_signature(s).ok())
}

/// Extract metadata block from source (can be at top or bottom)
/// Returns (metadata_content, remaining_source)
pub fn parse(source: &str) -> Result<Score, GenError> {
    // Extract mod points from comments first (before any other processing)
    // This needs the original source to get correct line numbers
    let (mod_points, line_to_measure) = extract_mod_points(source);

    // Extract chord annotations from source
    let chord_annotations = extract_chords(source);

    // Extract key change annotations from source
    let key_changes = extract_key_changes(source);

    // Extract tempo change annotations from source
    let tempo_changes = extract_tempo_changes(source);

    // Extract time signature change annotations from source
    let time_sig_changes = extract_time_sig_changes(source);

    // Extract measure octave modifiers from source
    let measure_octave_modifiers = extract_measure_octave_modifiers(source);

    // Extract pickup measure annotations from source
    let pickup_measures = extract_pickup_measures(source);

    // Extract metadata block (can be anywhere in the file)
    let (metadata_content, music_source) = extract_metadata(source);

    // Parse metadata
    let metadata = if let Some(content) = metadata_content {
        Parser::parse_yaml_metadata_static(&content)?
    } else {
        Metadata::default()
    };

    // Parse music content
    let mut lexer = Lexer::new(&music_source);
    let tokens = lexer.tokenize()?;
    let mut parser = Parser::new(tokens);
    parser.parse_music(metadata, mod_points, line_to_measure, chord_annotations, key_changes, tempo_changes, time_sig_changes, measure_octave_modifiers, pickup_measures)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_measure() {
        let score = parse("C D E F").unwrap();
        assert_eq!(score.measures.len(), 1);
        assert_eq!(score.measures[0].elements.len(), 4);
    }

    #[test]
    fn test_with_metadata() {
        let source = r#"---
title: Test Song
time-signature: 3/4
---
C D E"#;
        let score = parse(source).unwrap();
        assert_eq!(score.metadata.title, Some("Test Song".to_string()));
        assert_eq!(score.metadata.time_signature.beats, 3);
        assert_eq!(score.metadata.time_signature.beat_type, 4);
    }

    #[test]
    fn test_with_metadata_at_bottom() {
        let source = r#"C D E
G A B
---
title: Bottom Metadata
time-signature: 6/8
---"#;
        let score = parse(source).unwrap();
        assert_eq!(score.metadata.title, Some("Bottom Metadata".to_string()));
        assert_eq!(score.metadata.time_signature.beats, 6);
        assert_eq!(score.metadata.time_signature.beat_type, 8);
        assert_eq!(score.measures.len(), 2);
    }

    #[test]
    fn test_common_time() {
        let source = r#"---
time-signature: c
---
C D E F"#;
        let score = parse(source).unwrap();
        assert_eq!(score.metadata.time_signature.beats, 4);
        assert_eq!(score.metadata.time_signature.beat_type, 4);
        assert_eq!(score.metadata.time_signature.symbol, TimeSignatureSymbol::Common);
    }

    #[test]
    fn test_cut_time() {
        let source = r#"---
time-signature: c|
---
Cp Cp"#;
        let score = parse(source).unwrap();
        assert_eq!(score.metadata.time_signature.beats, 2);
        assert_eq!(score.metadata.time_signature.beat_type, 2);
        assert_eq!(score.metadata.time_signature.symbol, TimeSignatureSymbol::Cut);
    }

    #[test]
    fn test_rhythm_modifiers() {
        // New syntax: rhythm AFTER note, 'p' for half note
        let score = parse("C/ Dp Eo").unwrap();
        let elements = &score.measures[0].elements;

        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.duration, Duration::Eighth);
        }
        if let Element::Note(n) = &elements[1] {
            assert_eq!(n.duration, Duration::Half);
        }
        if let Element::Note(n) = &elements[2] {
            assert_eq!(n.duration, Duration::Whole);
        }
    }

    #[test]
    fn test_dotted_quarter_rest_asterisk_dollar() {
        // $* - dotted quarter rest (asterisk AFTER dollar)
        let score = parse("$*").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 1);

        if let Element::Rest { duration, dotted, .. } = &elements[0] {
            assert_eq!(*duration, Duration::Quarter);
            assert!(*dotted, "Rest should be dotted");
        } else {
            panic!("Expected rest");
        }
    }

    #[test]
    fn test_dotted_half_rest() {
        // $p* - dotted half rest (rest, half, dot) - 'p' for half note, dot at end
        let score = parse("$p*").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 1);

        if let Element::Rest { duration, dotted, .. } = &elements[0] {
            assert_eq!(*duration, Duration::Half);
            assert!(*dotted, "Rest should be dotted");
        } else {
            panic!("Expected rest");
        }
    }

    #[test]
    fn test_dotted_eighth_rest() {
        // $*/ - dotted eighth rest (rest, dot, eighth)
        let score = parse("$*/").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 1);

        if let Element::Rest { duration, dotted, .. } = &elements[0] {
            assert_eq!(*duration, Duration::Eighth);
            assert!(*dotted, "Rest should be dotted");
        } else {
            panic!("Expected rest");
        }
    }

    #[test]
    fn test_triplet_parsing() {
        // Quarter note triplet: [C D E]3 (tuplet number AFTER bracket)
        let score = parse("[C D E]3").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 3);

        // Check that all notes have triplet info
        for (i, element) in elements.iter().enumerate() {
            if let Element::Note(n) = element {
                assert!(n.tuplet.is_some(), "Note {} should have tuplet info", i);
                let tuplet = n.tuplet.unwrap();
                assert_eq!(tuplet.actual_notes, 3);
                assert_eq!(tuplet.normal_notes, 2);

                // Check start/stop markers
                if i == 0 {
                    assert!(tuplet.is_start);
                    assert!(!tuplet.is_stop);
                } else if i == 2 {
                    assert!(!tuplet.is_start);
                    assert!(tuplet.is_stop);
                } else {
                    assert!(!tuplet.is_start);
                    assert!(!tuplet.is_stop);
                }
            }
        }
    }

    #[test]
    fn test_eighth_note_triplet() {
        // Eighth note triplet: [C D E]3/ (tuplet and rhythm AFTER bracket)
        let score = parse("[C D E]3/").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 3);

        for element in elements.iter() {
            if let Element::Note(n) = element {
                assert_eq!(n.duration, Duration::Eighth);
                assert!(n.tuplet.is_some());
            }
        }
    }

    #[test]
    fn test_triplet_with_mixed_notes() {
        // Triplet with explicit rhythm on first note (C/ = eighth, others = default quarter)
        let score = parse("[C/ D E]3").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 3);

        // First note should be eighth (explicit), others should be quarter (default)
        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.duration, Duration::Eighth);
        }
        if let Element::Note(n) = &elements[1] {
            assert_eq!(n.duration, Duration::Quarter);
        }
    }

    #[test]
    fn test_rhythm_grouping_sixteenth() {
        // Sixteenth note grouping: [C D E F]// (rhythm AFTER bracket)
        let score = parse("[C D E F]//").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        // All notes should be sixteenth notes
        for element in elements.iter() {
            if let Element::Note(n) = element {
                assert_eq!(n.duration, Duration::Sixteenth);
                assert!(n.tuplet.is_none(), "Rhythm grouping should not have tuplet info");
            }
        }
    }

    #[test]
    fn test_rhythm_grouping_eighth() {
        // Eighth note grouping: [C D E F]/ (rhythm AFTER bracket)
        let score = parse("[C D E F]/").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        for element in elements.iter() {
            if let Element::Note(n) = element {
                assert_eq!(n.duration, Duration::Eighth);
                assert!(n.tuplet.is_none());
            }
        }
    }

    #[test]
    fn test_rhythm_grouping_with_override() {
        // Rhythm grouping with one note overriding: [C D E/ F]// (E/ is eighth, others sixteenth)
        let score = parse("[C D E/ F]//").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        // First, second, and fourth should be sixteenth
        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.duration, Duration::Sixteenth);
        }
        if let Element::Note(n) = &elements[1] {
            assert_eq!(n.duration, Duration::Sixteenth);
        }
        // Third should be eighth (explicit override)
        if let Element::Note(n) = &elements[2] {
            assert_eq!(n.duration, Duration::Eighth);
        }
        if let Element::Note(n) = &elements[3] {
            assert_eq!(n.duration, Duration::Sixteenth);
        }
    }

    #[test]
    fn test_quintuplet() {
        // Quintuplet: [C D E F G]5 (tuplet number AFTER bracket)
        let score = parse("[C D E F G]5").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 5);

        for (i, element) in elements.iter().enumerate() {
            if let Element::Note(n) = element {
                assert!(n.tuplet.is_some());
                let tuplet = n.tuplet.unwrap();
                assert_eq!(tuplet.actual_notes, 5);
                assert_eq!(tuplet.normal_notes, 4);

                if i == 0 {
                    assert!(tuplet.is_start);
                } else if i == 4 {
                    assert!(tuplet.is_stop);
                }
            }
        }
    }

    #[test]
    fn test_sextuplet() {
        // Sextuplet: [C D E F G A]6 (tuplet number AFTER bracket)
        let score = parse("[C D E F G A]6").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 6);

        for element in elements.iter() {
            if let Element::Note(n) = element {
                assert!(n.tuplet.is_some());
                let tuplet = n.tuplet.unwrap();
                assert_eq!(tuplet.actual_notes, 6);
                assert_eq!(tuplet.normal_notes, 4);
            }
        }
    }

    #[test]
    fn test_simple_tie() {
        // C tied to D (using + for tie)
        let score = parse("C+D").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 2);

        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.name, NoteName::C);
            assert!(n.tie_start, "First note should have tie_start");
            assert!(!n.tie_stop, "First note should not have tie_stop");
        } else {
            panic!("Expected note");
        }

        if let Element::Note(n) = &elements[1] {
            assert_eq!(n.name, NoteName::D);
            assert!(!n.tie_start, "Second note should not have tie_start");
            assert!(n.tie_stop, "Second note should have tie_stop");
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_chained_ties() {
        // C tied to D tied to E
        let score = parse("C+D+E").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 3);

        if let Element::Note(n) = &elements[0] {
            assert!(n.tie_start);
            assert!(!n.tie_stop);
        }

        if let Element::Note(n) = &elements[1] {
            assert!(n.tie_start, "Middle note should have tie_start");
            assert!(n.tie_stop, "Middle note should have tie_stop");
        }

        if let Element::Note(n) = &elements[2] {
            assert!(!n.tie_start);
            assert!(n.tie_stop);
        }
    }

    #[test]
    fn test_tie_with_rhythm_modifiers() {
        // Eighth note C tied to quarter note D (rhythm AFTER note)
        let score = parse("C/+D").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 2);

        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.duration, Duration::Eighth);
            assert!(n.tie_start);
        }

        if let Element::Note(n) = &elements[1] {
            assert_eq!(n.duration, Duration::Quarter);
            assert!(n.tie_stop);
        }
    }

    #[test]
    fn test_tie_mixed_with_regular_notes() {
        // Tie followed by regular notes
        let score = parse("C+D E F").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        if let Element::Note(n) = &elements[0] {
            assert!(n.tie_start);
        }

        if let Element::Note(n) = &elements[1] {
            assert!(n.tie_stop);
        }

        // E and F should have no ties
        if let Element::Note(n) = &elements[2] {
            assert!(!n.tie_start);
            assert!(!n.tie_stop);
        }

        if let Element::Note(n) = &elements[3] {
            assert!(!n.tie_start);
            assert!(!n.tie_stop);
        }
    }

    #[test]
    fn test_tie_across_measures() {
        // Tie that spans two measures: last note of measure 1 tied to first note of measure 2
        // New syntax: octave before note (^C instead of C^)
        let score = parse("C D E F+\nG A B ^C").unwrap();

        assert_eq!(score.measures.len(), 2);
        assert_eq!(score.measures[0].elements.len(), 4);
        assert_eq!(score.measures[1].elements.len(), 4);

        // Last note of first measure (F) should have tie_start
        if let Element::Note(n) = &score.measures[0].elements[3] {
            assert_eq!(n.name, NoteName::F);
            assert!(n.tie_start, "Last note of first measure should have tie_start");
            assert!(!n.tie_stop);
        } else {
            panic!("Expected note");
        }

        // First note of second measure (G) should have tie_stop
        if let Element::Note(n) = &score.measures[1].elements[0] {
            assert_eq!(n.name, NoteName::G);
            assert!(!n.tie_start, "First note of second measure should not have tie_start");
            assert!(n.tie_stop, "First note of second measure should have tie_stop");
        } else {
            panic!("Expected note");
        }

        // Other notes should have no ties
        if let Element::Note(n) = &score.measures[1].elements[1] {
            assert!(!n.tie_start);
            assert!(!n.tie_stop);
        }
    }

    // ===== Articulation Tests =====

    #[test]
    fn test_staccato() {
        let score = parse("C.").unwrap();
        let elements = &score.measures[0].elements;
        assert_eq!(elements.len(), 1);
        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.articulations.len(), 1);
            assert_eq!(n.articulations[0], Articulation::Staccato);
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_accent() {
        let score = parse("C!").unwrap();
        let elements = &score.measures[0].elements;
        assert_eq!(elements.len(), 1);
        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.articulations.len(), 1);
            assert_eq!(n.articulations[0], Articulation::Accent);
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_tenuto() {
        let score = parse("C-").unwrap();
        let elements = &score.measures[0].elements;
        assert_eq!(elements.len(), 1);
        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.articulations.len(), 1);
            assert_eq!(n.articulations[0], Articulation::Tenuto);
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_marcato() {
        let score = parse("C`").unwrap();
        let elements = &score.measures[0].elements;
        assert_eq!(elements.len(), 1);
        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.articulations.len(), 1);
            assert_eq!(n.articulations[0], Articulation::Marcato);
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_stacked_articulations() {
        // Accent + staccato (C!.)
        let score = parse("C!.").unwrap();
        let elements = &score.measures[0].elements;
        assert_eq!(elements.len(), 1);
        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.articulations.len(), 2);
            assert!(n.articulations.contains(&Articulation::Accent));
            assert!(n.articulations.contains(&Articulation::Staccato));
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_articulation_with_rhythm() {
        // Staccato eighth note (C/.)
        let score = parse("C/.").unwrap();
        let elements = &score.measures[0].elements;
        assert_eq!(elements.len(), 1);
        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.duration, Duration::Eighth);
            assert_eq!(n.articulations.len(), 1);
            assert_eq!(n.articulations[0], Articulation::Staccato);
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_articulation_on_chord() {
        // Accented chord ((C E G)!)
        let score = parse("(C E G)!").unwrap();
        let elements = &score.measures[0].elements;
        assert_eq!(elements.len(), 1);
        if let Element::Chord { articulations, .. } = &elements[0] {
            assert_eq!(articulations.len(), 1);
            assert_eq!(articulations[0], Articulation::Accent);
        } else {
            panic!("Expected chord");
        }
    }

    #[test]
    fn test_articulation_multiple_notes() {
        // Multiple notes with different articulations
        let score = parse("C. D! E- F`").unwrap();
        let elements = &score.measures[0].elements;
        assert_eq!(elements.len(), 4);

        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.articulations[0], Articulation::Staccato);
        }
        if let Element::Note(n) = &elements[1] {
            assert_eq!(n.articulations[0], Articulation::Accent);
        }
        if let Element::Note(n) = &elements[2] {
            assert_eq!(n.articulations[0], Articulation::Tenuto);
        }
        if let Element::Note(n) = &elements[3] {
            assert_eq!(n.articulations[0], Articulation::Marcato);
        }
    }

    #[test]
    fn test_new_tie_syntax() {
        // Verify the new + tie syntax works
        let score = parse("C+D").unwrap();
        let elements = &score.measures[0].elements;
        assert_eq!(elements.len(), 2);

        if let Element::Note(n) = &elements[0] {
            assert!(n.tie_start);
            assert!(!n.tie_stop);
            // Should NOT have tenuto articulation (- is for articulation, + is for tie)
            assert!(n.articulations.is_empty());
        } else {
            panic!("Expected note");
        }

        if let Element::Note(n) = &elements[1] {
            assert!(!n.tie_start);
            assert!(n.tie_stop);
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_repeat_start() {
        let score = parse("<repeat> C D E F").unwrap();
        assert_eq!(score.measures.len(), 1);
        assert!(score.measures[0].repeat_start);
        assert!(!score.measures[0].repeat_end);
        assert_eq!(score.measures[0].elements.len(), 4);
    }

    #[test]
    fn test_repeat_end() {
        let score = parse("C D E F </repeat>").unwrap();
        assert_eq!(score.measures.len(), 1);
        assert!(!score.measures[0].repeat_start);
        assert!(score.measures[0].repeat_end);
        assert_eq!(score.measures[0].elements.len(), 4);
    }

    #[test]
    fn test_repeat_both_same_measure() {
        let score = parse("<repeat> C D E F </repeat>").unwrap();
        assert_eq!(score.measures.len(), 1);
        assert!(score.measures[0].repeat_start);
        assert!(score.measures[0].repeat_end);
        assert_eq!(score.measures[0].elements.len(), 4);
    }

    #[test]
    fn test_repeat_across_measures() {
        // New syntax: octave before note (^C instead of C^)
        let score = parse("<repeat> C D E F\nG A B ^C </repeat>").unwrap();
        assert_eq!(score.measures.len(), 2);
        assert!(score.measures[0].repeat_start);
        assert!(!score.measures[0].repeat_end);
        assert!(!score.measures[1].repeat_start);
        assert!(score.measures[1].repeat_end);
    }

    #[test]
    fn test_simple_slur() {
        // [~ C D E ~] - three slurred notes
        let score = parse("<~> C D E </~>").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 3);

        // First note should have slur_start
        if let Element::Note(n) = &elements[0] {
            assert!(n.slur_start, "First note should have slur_start");
            assert!(!n.slur_stop, "First note should not have slur_stop");
        } else {
            panic!("Expected note");
        }

        // Middle note should have neither
        if let Element::Note(n) = &elements[1] {
            assert!(!n.slur_start, "Middle note should not have slur_start");
            assert!(!n.slur_stop, "Middle note should not have slur_stop");
        } else {
            panic!("Expected note");
        }

        // Last note should have slur_stop
        if let Element::Note(n) = &elements[2] {
            assert!(!n.slur_start, "Last note should not have slur_start");
            assert!(n.slur_stop, "Last note should have slur_stop");
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_slur_alternative_syntax() {
        // <slur> C D E </slur> - using the alternative slur syntax
        let score = parse("<slur> C D E </slur>").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 3);

        // First note should have slur_start
        if let Element::Note(n) = &elements[0] {
            assert!(n.slur_start, "First note should have slur_start");
            assert!(!n.slur_stop, "First note should not have slur_stop");
        } else {
            panic!("Expected note");
        }

        // Middle note should have neither
        if let Element::Note(n) = &elements[1] {
            assert!(!n.slur_start, "Middle note should not have slur_start");
            assert!(!n.slur_stop, "Middle note should not have slur_stop");
        } else {
            panic!("Expected note");
        }

        // Last note should have slur_stop
        if let Element::Note(n) = &elements[2] {
            assert!(!n.slur_start, "Last note should not have slur_start");
            assert!(n.slur_stop, "Last note should have slur_stop");
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_slur_with_accidentals_and_octaves() {
        // [~ _Bb D F ~] - slur with flat and octave modifier
        let score = parse("<~> _Bb D F </~>").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 3);

        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.name, NoteName::B);
            assert_eq!(n.accidental, Accidental::Flat);
            assert_eq!(n.octave, Octave::Low);
            assert!(n.slur_start);
        }

        if let Element::Note(n) = &elements[2] {
            assert_eq!(n.name, NoteName::F);
            assert!(n.slur_stop);
        }
    }

    #[test]
    fn test_slur_followed_by_regular_note() {
        // [~ C D E ~] F - slur followed by regular note
        let score = parse("<~> C D E </~> F").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        // First three notes should be slurred
        if let Element::Note(n) = &elements[0] {
            assert!(n.slur_start);
        }
        if let Element::Note(n) = &elements[2] {
            assert!(n.slur_stop);
        }

        // Fourth note should have no slur
        if let Element::Note(n) = &elements[3] {
            assert!(!n.slur_start);
            assert!(!n.slur_stop);
        }
    }

    #[test]
    fn test_slur_two_notes() {
        // [~ C D ~] - two note slur
        let score = parse("<~> C D </~>").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 2);

        if let Element::Note(n) = &elements[0] {
            assert!(n.slur_start);
            assert!(!n.slur_stop);
        }

        if let Element::Note(n) = &elements[1] {
            assert!(!n.slur_start);
            assert!(n.slur_stop);
        }
    }

    #[test]
    fn test_slur_with_rhythm_modifiers() {
        // [~ [C D E]/ ~] - eighth note slur with inner bracket group
        let score = parse("<~> [C D E]/ </~>").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 3);

        for element in elements {
            if let Element::Note(n) = element {
                assert_eq!(n.duration, Duration::Eighth);
            }
        }

        if let Element::Note(n) = &elements[0] {
            assert!(n.slur_start);
        }
        if let Element::Note(n) = &elements[2] {
            assert!(n.slur_stop);
        }
    }

    #[test]
    fn test_slur_single_measure() {
        // Slur within a single measure
        let score = parse("<~> C D E F </~>").unwrap();

        assert_eq!(score.measures.len(), 1);
        assert_eq!(score.measures[0].elements.len(), 4);

        // First note should have slur_start
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert!(n.slur_start, "First note should have slur_start");
            assert!(!n.slur_stop);
        }

        // Last note should have slur_stop
        if let Element::Note(n) = &score.measures[0].elements[3] {
            assert!(!n.slur_start);
            assert!(n.slur_stop, "Last note should have slur_stop");
        }
    }

    #[test]
    fn test_slur_across_measures() {
        // Slur spanning two measures: [~ C D
        //                              E F ~]
        let score = parse("<~> C D\nE F </~>").unwrap();

        assert_eq!(score.measures.len(), 2);
        assert_eq!(score.measures[0].elements.len(), 2);
        assert_eq!(score.measures[1].elements.len(), 2);

        // First note of first measure should have slur_start
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert!(n.slur_start, "First note should have slur_start");
            assert!(!n.slur_stop);
        } else {
            panic!("Expected note");
        }

        // Second note of first measure should have neither
        if let Element::Note(n) = &score.measures[0].elements[1] {
            assert!(!n.slur_start);
            assert!(!n.slur_stop);
        } else {
            panic!("Expected note");
        }

        // First note of second measure should have neither
        if let Element::Note(n) = &score.measures[1].elements[0] {
            assert!(!n.slur_start);
            assert!(!n.slur_stop);
        } else {
            panic!("Expected note");
        }

        // Last note of second measure should have slur_stop
        if let Element::Note(n) = &score.measures[1].elements[1] {
            assert!(!n.slur_start);
            assert!(n.slur_stop, "Last note should have slur_stop");
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_first_ending_parsing() {
        // <end:1> measure with </repeat> </end:1>
        let score = parse("<end:1> C C C C </repeat> </end:1>").unwrap();

        assert_eq!(score.measures.len(), 1);
        assert_eq!(score.measures[0].ending, Some(Ending::First));
        assert!(score.measures[0].repeat_end);
        assert_eq!(score.measures[0].elements.len(), 4);
    }

    #[test]
    fn test_second_ending_parsing() {
        // <end:2> measure without repeat (needs to be preceded by </repeat> for validation, but parser test)
        let score = parse("<end:2> C C C C </end:2>").unwrap();

        assert_eq!(score.measures.len(), 1);
        assert_eq!(score.measures[0].ending, Some(Ending::Second));
        assert!(!score.measures[0].repeat_end);
        assert_eq!(score.measures[0].elements.len(), 4);
    }

    #[test]
    fn test_first_and_second_endings() {
        // Full volta bracket pattern with new syntax
        let source = "Fo\n<end:1> C C C C </repeat> </end:1>\n<end:2> D D D D </end:2>";
        let score = parse(source).unwrap();

        assert_eq!(score.measures.len(), 3);

        // First measure - no ending
        assert_eq!(score.measures[0].ending, None);

        // Second measure - first ending with repeat
        assert_eq!(score.measures[1].ending, Some(Ending::First));
        assert!(score.measures[1].repeat_end);

        // Third measure - second ending without repeat
        assert_eq!(score.measures[2].ending, Some(Ending::Second));
        assert!(!score.measures[2].repeat_end);
    }

    #[test]
    fn test_force_natural() {
        // C% - C with explicit natural sign
        let score = parse("C% D E F").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.name, NoteName::C);
            assert_eq!(n.accidental, Accidental::ForceNatural);
        } else {
            panic!("Expected note");
        }

        // Other notes should have no accidental
        if let Element::Note(n) = &elements[1] {
            assert_eq!(n.accidental, Accidental::Natural);
        }
    }

    #[test]
    fn test_force_natural_with_octave() {
        // ^F% - octave up, F natural (octave BEFORE note, accidental AFTER)
        let score = parse("^F%").unwrap();
        let elements = &score.measures[0].elements;

        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.name, NoteName::F);
            assert_eq!(n.accidental, Accidental::ForceNatural);
            assert_eq!(n.octave, Octave::High);
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_mod_points_single() {
        // Single mod point on line 1
        let score = parse("C D E F @Eb:^").unwrap();

        assert_eq!(score.measures.len(), 1);
        assert_eq!(score.measures[0].elements.len(), 4);

        // Check mod point was extracted
        assert_eq!(score.mod_points.get_shift(1, InstrumentGroup::Eb), Some(1));
        assert_eq!(score.mod_points.get_shift(1, InstrumentGroup::Bb), None);
    }

    #[test]
    fn test_mod_points_multiple_groups() {
        // Multiple mod points on same line
        let score = parse("C D E F @Eb:^ @Bb:_").unwrap();

        assert_eq!(score.measures.len(), 1);

        // Check both mod points
        assert_eq!(score.mod_points.get_shift(1, InstrumentGroup::Eb), Some(1));
        assert_eq!(score.mod_points.get_shift(1, InstrumentGroup::Bb), Some(-1));
    }

    #[test]
    fn test_mod_points_multiple_lines() {
        // Mod points on different lines
        let score = parse("C D E F @Eb:^\nG A B C @Bb:_").unwrap();

        assert_eq!(score.measures.len(), 2);

        // Line 1 has Eb up
        assert_eq!(score.mod_points.get_shift(1, InstrumentGroup::Eb), Some(1));
        assert_eq!(score.mod_points.get_shift(1, InstrumentGroup::Bb), None);

        // Line 2 has Bb down
        assert_eq!(score.mod_points.get_shift(2, InstrumentGroup::Eb), None);
        assert_eq!(score.mod_points.get_shift(2, InstrumentGroup::Bb), Some(-1));
    }

    #[test]
    fn test_mod_points_down_octave() {
        let score = parse("C D E F @Eb:_").unwrap();

        assert_eq!(score.mod_points.get_shift(1, InstrumentGroup::Eb), Some(-1));
    }

    #[test]
    fn test_line_to_measure_mapping() {
        let score = parse("C D E F\nG A B C").unwrap();

        // Line 1 maps to measure 0
        assert_eq!(score.line_to_measure.get(&1), Some(&0));
        // Line 2 maps to measure 1
        assert_eq!(score.line_to_measure.get(&2), Some(&1));
    }

    #[test]
    fn test_line_to_measure_with_metadata() {
        let source = "---\ntitle: Test\n---\nC D E F\nG A B C";
        let score = parse(source).unwrap();

        assert_eq!(score.measures.len(), 2);
        // Lines 1-3 are metadata, so music starts at line 4
        assert_eq!(score.line_to_measure.get(&4), Some(&0));
        assert_eq!(score.line_to_measure.get(&5), Some(&1));
    }

    #[test]
    fn test_mod_points_with_metadata_at_bottom() {
        // Like spain.gen - metadata at bottom, mod points on music lines
        let source = "C D E F @Eb:^\nG A B C\n---\ntitle: Test\n---";
        let score = parse(source).unwrap();

        assert_eq!(score.measures.len(), 2);
        // Line 1 has music and mod point
        assert_eq!(score.line_to_measure.get(&1), Some(&0));
        assert_eq!(score.mod_points.get_shift(1, InstrumentGroup::Eb), Some(1));
        // Line 2 has music, no mod point
        assert_eq!(score.line_to_measure.get(&2), Some(&1));
        assert_eq!(score.mod_points.get_shift(2, InstrumentGroup::Eb), None);
    }

    #[test]
    fn test_slur_in_rhythm_grouping() {
        // Slurred rhythm grouping: [~ [_G _F# _G G]// ~]
        let score = parse("<~> [_G _F# _G G]// </~>").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        // All notes should be sixteenth notes
        for element in elements.iter() {
            if let Element::Note(n) = element {
                assert_eq!(n.duration, Duration::Sixteenth);
            }
        }

        // First note should have slur_start
        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.name, NoteName::G);
            assert_eq!(n.octave, Octave::Low);
            assert!(n.slur_start, "First note should have slur_start");
            assert!(!n.slur_stop);
        }

        // Second note should have neither
        if let Element::Note(n) = &elements[1] {
            assert_eq!(n.name, NoteName::F);
            assert_eq!(n.accidental, Accidental::Sharp);
            assert_eq!(n.octave, Octave::Low);
            assert!(!n.slur_start);
            assert!(!n.slur_stop);
        }

        // Third note should have neither (slur_stop is only on last note)
        if let Element::Note(n) = &elements[2] {
            assert_eq!(n.name, NoteName::G);
            assert_eq!(n.octave, Octave::Low);
            assert!(!n.slur_start);
            assert!(!n.slur_stop);
        }

        // Fourth note should have slur_stop
        if let Element::Note(n) = &elements[3] {
            assert_eq!(n.name, NoteName::G);
            assert_eq!(n.octave, Octave::Middle);
            assert!(!n.slur_start);
            assert!(n.slur_stop, "Last note should have slur_stop");
        }
    }

    #[test]
    fn test_slur_in_tuplet() {
        // Slur on tuplet: [~ [C D E]3/ ~]
        let score = parse("<~> [C D E]3/ </~>").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 3);

        // All notes should have tuplet info
        for element in elements.iter() {
            if let Element::Note(n) = element {
                assert!(n.tuplet.is_some());
                assert_eq!(n.duration, Duration::Eighth);
            }
        }

        // First note should have slur_start
        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.name, NoteName::C);
            assert!(n.slur_start);
            assert!(!n.slur_stop);
        }

        // Second note should have neither
        if let Element::Note(n) = &elements[1] {
            assert_eq!(n.name, NoteName::D);
            assert!(!n.slur_start);
            assert!(!n.slur_stop);
        }

        // Third note should have slur_stop
        if let Element::Note(n) = &elements[2] {
            assert_eq!(n.name, NoteName::E);
            assert!(!n.slur_start);
            assert!(n.slur_stop);
        }
    }

    #[test]
    fn test_chord_in_rhythm_grouping() {
        // Chords inside bracket group: [(C E G) (D F A)]// (two chords with rhythm)
        let score = parse("[(C E G) (D F A)]//").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 2); // Two chord elements

        // First chord: C E G
        if let Element::Chord { notes, duration, .. } = &elements[0] {
            assert_eq!(notes.len(), 3);
            assert_eq!(notes[0].name, NoteName::C);
            assert_eq!(notes[1].name, NoteName::E);
            assert_eq!(notes[2].name, NoteName::G);
            assert_eq!(*duration, Duration::Sixteenth);
        } else {
            panic!("Expected chord element");
        }

        // Second chord: D F A
        if let Element::Chord { notes, duration, .. } = &elements[1] {
            assert_eq!(notes.len(), 3);
            assert_eq!(notes[0].name, NoteName::D);
            assert_eq!(notes[1].name, NoteName::F);
            assert_eq!(notes[2].name, NoteName::A);
            assert_eq!(*duration, Duration::Sixteenth);
        } else {
            panic!("Expected chord element");
        }
    }

    /// Helper to extract chord symbol from a ChordAnnotation Option
    fn chord_symbol(chord: &Option<ChordAnnotation>) -> Option<&str> {
        chord.as_ref().map(|c| c.symbol.as_str())
    }

    #[test]
    fn test_chord_single() {
        let score = parse("{Cmaj7} C D E F").unwrap();
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("Cmaj7"));
            assert_eq!(n.name, NoteName::C);
            // Default duration should be whole note
            assert_eq!(n.chord.as_ref().unwrap().duration, Duration::Whole);
        } else {
            panic!("Expected Note element");
        }
        // Other notes should not have chords
        if let Element::Note(n) = &score.measures[0].elements[1] {
            assert_eq!(n.chord, None);
        }
    }

    #[test]
    fn test_chord_multiple() {
        let score = parse("{C} C D {G} E F").unwrap();
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("C"));
            assert_eq!(n.name, NoteName::C);
        } else {
            panic!("Expected Note element");
        }
        if let Element::Note(n) = &score.measures[0].elements[1] {
            assert_eq!(n.chord, None);
            assert_eq!(n.name, NoteName::D);
        }
        if let Element::Note(n) = &score.measures[0].elements[2] {
            assert_eq!(chord_symbol(&n.chord), Some("G"));
            assert_eq!(n.name, NoteName::E);
        } else {
            panic!("Expected Note element");
        }
    }

    #[test]
    fn test_chord_complex_symbols() {
        let score = parse("{Dm7b5} C {F#maj7#11} D").unwrap();
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("Dm7b5"));
        } else {
            panic!("Expected Note element");
        }
        if let Element::Note(n) = &score.measures[0].elements[1] {
            assert_eq!(chord_symbol(&n.chord), Some("F#maj7#11"));
        } else {
            panic!("Expected Note element");
        }
    }

    #[test]
    fn test_chord_with_bracket_group() {
        // Standalone chord with bracket group
        let score = parse("{Am} [C E A]/").unwrap();
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("Am"));
            assert_eq!(n.duration, Duration::Eighth);
        } else {
            panic!("Expected Note element");
        }
        // Other notes in bracket should not have chord
        if let Element::Note(n) = &score.measures[0].elements[1] {
            assert_eq!(n.chord, None);
        }
    }

    #[test]
    fn test_chord_empty_fails() {
        let result = parse("{} C");
        assert!(result.is_err());
    }

    #[test]
    fn test_chord_multiple_measures() {
        let source = "{C} C D E F\n{G} G A B ^C";
        let score = parse(source).unwrap();
        assert_eq!(score.measures.len(), 2);

        // First measure
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("C"));
        }

        // Second measure
        if let Element::Note(n) = &score.measures[1].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("G"));
        }
    }

    #[test]
    fn test_chord_with_duration() {
        // Test half note chord duration: {Am}p means standalone half note chord
        let score = parse("{Am}p C D E F").unwrap();
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("Am"));
            assert_eq!(n.chord.as_ref().unwrap().duration, Duration::Half);
            assert!(!n.chord.as_ref().unwrap().dotted);
        } else {
            panic!("Expected Note element");
        }
    }

    #[test]
    fn test_chord_with_dotted_duration() {
        // Test dotted half note chord duration: {G7}p*
        let score = parse("{G7}p* C D E F").unwrap();
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("G7"));
            assert_eq!(n.chord.as_ref().unwrap().duration, Duration::Half);
            assert!(n.chord.as_ref().unwrap().dotted);
        } else {
            panic!("Expected Note element");
        }
    }

    #[test]
    fn test_chord_eighth_duration() {
        // Test eighth note chord duration: {F}/
        let score = parse("{F}/ C D").unwrap();
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("F"));
            assert_eq!(n.chord.as_ref().unwrap().duration, Duration::Eighth);
        } else {
            panic!("Expected Note element");
        }
    }

    #[test]
    fn test_chord_attached_inherits_note_duration() {
        // Attached chord {C}:G inherits G's quarter note duration
        let score = parse("{C}:G D E F").unwrap();
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("C"));
            assert_eq!(n.chord.as_ref().unwrap().duration, Duration::Quarter);
            assert_eq!(n.duration, Duration::Quarter);
        } else {
            panic!("Expected Note element");
        }
    }

    #[test]
    fn test_chord_attached_inherits_half_note_duration() {
        // Attached chord {Am7}:Gp inherits Gp's half note duration
        let score = parse("{Am7}:Gp D E").unwrap();
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("Am7"));
            assert_eq!(n.chord.as_ref().unwrap().duration, Duration::Half);
            assert_eq!(n.duration, Duration::Half);
        } else {
            panic!("Expected Note element");
        }
    }

    #[test]
    fn test_chord_attached_inherits_eighth_note_duration() {
        // Attached chord {Dm}:E/ inherits E/'s eighth note duration
        let score = parse("{Dm}:E/ F G A").unwrap();
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("Dm"));
            assert_eq!(n.chord.as_ref().unwrap().duration, Duration::Eighth);
            assert_eq!(n.duration, Duration::Eighth);
        } else {
            panic!("Expected Note element");
        }
    }

    #[test]
    fn test_chord_attached_inherits_dotted_duration() {
        // Attached chord {G7}:Cp* inherits Cp*'s dotted half note duration
        let score = parse("{G7}:Cp* E").unwrap();
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("G7"));
            assert_eq!(n.chord.as_ref().unwrap().duration, Duration::Half);
            assert!(n.chord.as_ref().unwrap().dotted);
            assert_eq!(n.duration, Duration::Half);
            assert!(n.dotted);
        } else {
            panic!("Expected Note element");
        }
    }

    #[test]
    fn test_chord_attached_with_octave_modifier() {
        // Attached chord with octave modifier: {Fmaj7}:^C
        let score = parse("{Fmaj7}:^C D E F").unwrap();
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("Fmaj7"));
            assert_eq!(n.chord.as_ref().unwrap().duration, Duration::Quarter);
            assert_eq!(n.octave, Octave::High);
        } else {
            panic!("Expected Note element");
        }
    }

    #[test]
    fn test_chord_attached_vs_standalone() {
        // Compare attached vs standalone chord
        // Standalone: {C} G - chord gets default whole note duration
        let score1 = parse("{C} G D E F").unwrap();
        // Attached: {C}:G - chord inherits G's quarter note duration
        let score2 = parse("{C}:G D E F").unwrap();

        if let Element::Note(n1) = &score1.measures[0].elements[0] {
            assert_eq!(n1.chord.as_ref().unwrap().duration, Duration::Whole);
        }
        if let Element::Note(n2) = &score2.measures[0].elements[0] {
            assert_eq!(n2.chord.as_ref().unwrap().duration, Duration::Quarter);
        }
    }

    #[test]
    fn test_chord_attached_to_bracket_group() {
        // Attached chord to bracket group: {Am}:[C E A]/
        let score = parse("{Am}:[C E A]/").unwrap();
        // Chord should be on the first note of the bracket
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(chord_symbol(&n.chord), Some("Am"));
            // Should inherit eighth note duration from bracket group
            assert_eq!(n.chord.as_ref().unwrap().duration, Duration::Eighth);
            assert_eq!(n.duration, Duration::Eighth);
        } else {
            panic!("Expected Note element");
        }
    }

    #[test]
    fn test_rhythm_grouping_with_octave_modifier() {
        // ^[A B C D] - all notes should be octave up (octave BEFORE bracket)
        let score = parse("^[A B C D]").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        // All notes should be in high octave
        for (i, element) in elements.iter().enumerate() {
            if let Element::Note(n) = element {
                assert_eq!(n.octave, Octave::High, "Note {} should be in high octave", i);
            } else {
                panic!("Expected note at position {}", i);
            }
        }
    }

    #[test]
    fn test_rhythm_grouping_with_octave_modifier_down() {
        // _[E F G A] - all notes should be octave down (octave BEFORE bracket)
        let score = parse("_[E F G A]").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        // All notes should be in low octave
        for element in elements.iter() {
            if let Element::Note(n) = element {
                assert_eq!(n.octave, Octave::Low);
            } else {
                panic!("Expected note");
            }
        }
    }

    #[test]
    fn test_rhythm_grouping_with_double_octave_modifier() {
        // ^^[C D E F] - all notes should be double octave up (octave BEFORE bracket)
        let score = parse("^^[C D E F]").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        for element in elements.iter() {
            if let Element::Note(n) = element {
                assert_eq!(n.octave, Octave::DoubleHigh);
            }
        }
    }

    #[test]
    fn test_rhythm_grouping_with_rhythm_and_octave() {
        // ^[A B C D]/ - octave BEFORE bracket, rhythm AFTER bracket
        let score = parse("^[A B C D]/").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        for element in elements.iter() {
            if let Element::Note(n) = element {
                assert_eq!(n.duration, Duration::Eighth, "Note should be eighth note");
                assert_eq!(n.octave, Octave::High, "Note should be in high octave");
            } else {
                panic!("Expected note");
            }
        }
    }

    #[test]
    fn test_tuplet_with_octave_modifier() {
        // ^[C D E]3 - octave BEFORE bracket, triplet AFTER bracket
        let score = parse("^[C D E]3").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 3);

        for (i, element) in elements.iter().enumerate() {
            if let Element::Note(n) = element {
                assert!(n.tuplet.is_some(), "Note {} should have tuplet info", i);
                assert_eq!(n.octave, Octave::High, "Note {} should be in high octave", i);
            } else {
                panic!("Expected note at position {}", i);
            }
        }
    }

    #[test]
    fn test_tuplet_with_rhythm_and_octave_modifier() {
        // ^[C D E]3/ - octave BEFORE bracket, triplet and rhythm AFTER bracket
        let score = parse("^[C D E]3/").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 3);

        for element in elements.iter() {
            if let Element::Note(n) = element {
                assert!(n.tuplet.is_some());
                assert_eq!(n.duration, Duration::Eighth);
                assert_eq!(n.octave, Octave::High);
            }
        }
    }

    #[test]
    fn test_group_octave_modifier_with_individual_modifiers() {
        // ^[^A B _C] - group modifier should apply on top of individual modifiers
        // ^A becomes ^^A (double high), B becomes ^B (high), _C becomes C (middle)
        let score = parse("^[^A B _C]").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 3);

        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.name, NoteName::A);
            assert_eq!(n.octave, Octave::DoubleHigh, "^A with group ^ should be double high");
        } else {
            panic!("Expected note");
        }

        if let Element::Note(n) = &elements[1] {
            assert_eq!(n.name, NoteName::B);
            assert_eq!(n.octave, Octave::High, "B with group ^ should be high");
        } else {
            panic!("Expected note");
        }

        if let Element::Note(n) = &elements[2] {
            assert_eq!(n.name, NoteName::C);
            assert_eq!(n.octave, Octave::Middle, "_C with group ^ should be middle");
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_group_octave_modifier_equivalence() {
        // ^[A B C D] should be equivalent to ^A ^B ^C ^D
        let score1 = parse("^[A B C D]").unwrap();
        let score2 = parse("^A ^B ^C ^D").unwrap();

        assert_eq!(score1.measures.len(), 1);
        assert_eq!(score2.measures.len(), 1);
        assert_eq!(score1.measures[0].elements.len(), 4);
        assert_eq!(score2.measures[0].elements.len(), 4);

        for (i, (elem1, elem2)) in score1.measures[0].elements.iter()
            .zip(score2.measures[0].elements.iter())
            .enumerate() {
            if let (Element::Note(n1), Element::Note(n2)) = (elem1, elem2) {
                assert_eq!(n1.name, n2.name, "Note {} name should match", i);
                assert_eq!(n1.octave, n2.octave, "Note {} octave should match", i);
                assert_eq!(n1.duration, n2.duration, "Note {} duration should match", i);
            } else {
                panic!("Expected notes at position {}", i);
            }
        }
    }

    #[test]
    fn test_rhythm_group_with_octave_equivalence() {
        // ^[A B C D]/ should be equivalent to ^A/ ^B/ ^C/ ^D/
        let score1 = parse("^[A B C D]/").unwrap();
        let score2 = parse("^A/ ^B/ ^C/ ^D/").unwrap();

        assert_eq!(score1.measures.len(), 1);
        assert_eq!(score2.measures.len(), 1);
        assert_eq!(score1.measures[0].elements.len(), 4);
        assert_eq!(score2.measures[0].elements.len(), 4);

        for (i, (elem1, elem2)) in score1.measures[0].elements.iter()
            .zip(score2.measures[0].elements.iter())
            .enumerate() {
            if let (Element::Note(n1), Element::Note(n2)) = (elem1, elem2) {
                assert_eq!(n1.name, n2.name, "Note {} name should match", i);
                assert_eq!(n1.octave, n2.octave, "Note {} octave should match", i);
                assert_eq!(n1.duration, n2.duration, "Note {} duration should match", i);
            } else {
                panic!("Expected notes at position {}", i);
            }
        }
    }

    #[test]
    fn test_measure_octave_modifier_up() {
        // @:^ at end of measure raises all notes by one octave
        let score = parse("A B C D @:^").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        for (i, element) in elements.iter().enumerate() {
            if let Element::Note(n) = element {
                assert_eq!(n.octave, Octave::High, "Note {} should be in high octave", i);
            } else {
                panic!("Expected note at position {}", i);
            }
        }
    }

    #[test]
    fn test_measure_octave_modifier_down() {
        // @:_ at end of measure lowers all notes by one octave
        let score = parse("E F G A @:_").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        for element in elements.iter() {
            if let Element::Note(n) = element {
                assert_eq!(n.octave, Octave::Low);
            } else {
                panic!("Expected note");
            }
        }
    }

    #[test]
    fn test_measure_octave_modifier_double() {
        // @:^^ raises all notes by two octaves
        let score = parse("C D E F @:^^").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        for element in elements.iter() {
            if let Element::Note(n) = element {
                assert_eq!(n.octave, Octave::DoubleHigh);
            }
        }
    }

    #[test]
    fn test_measure_octave_modifier_with_bracket_groups() {
        // Measure octave modifier should apply to bracket groups too
        let score = parse("[A B C D] @:^").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        for element in elements.iter() {
            if let Element::Note(n) = element {
                assert_eq!(n.octave, Octave::High);
            }
        }
    }

    #[test]
    fn test_measure_octave_modifier_with_individual_modifiers() {
        // Measure modifier applies on top of individual modifiers
        // ^A with measure @:^ becomes ^^A (double high)
        // New syntax: octave BEFORE note
        let score = parse("^A B _C D @:^").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.name, NoteName::A);
            assert_eq!(n.octave, Octave::DoubleHigh, "^A with @:^ should be double high");
        }

        if let Element::Note(n) = &elements[1] {
            assert_eq!(n.name, NoteName::B);
            assert_eq!(n.octave, Octave::High, "B with @:^ should be high");
        }

        if let Element::Note(n) = &elements[2] {
            assert_eq!(n.name, NoteName::C);
            assert_eq!(n.octave, Octave::Middle, "_C with @:^ should be middle");
        }

        if let Element::Note(n) = &elements[3] {
            assert_eq!(n.name, NoteName::D);
            assert_eq!(n.octave, Octave::High, "D with @:^ should be high");
        }
    }

    #[test]
    fn test_measure_octave_modifier_with_group_modifier() {
        // Measure modifier and group modifier should stack
        // ^[A B C D] with @:^ should make all notes ^^
        // New syntax: octave BEFORE bracket
        let score = parse("^[A B C D] @:^").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        for element in elements.iter() {
            if let Element::Note(n) = element {
                assert_eq!(n.octave, Octave::DoubleHigh, "Group ^ + measure ^ should be ^^");
            }
        }
    }

    #[test]
    fn test_measure_octave_modifier_multiple_measures() {
        // Only the measure with @:^ should be affected
        let source = "A B C D\nE F G A @:^";
        let score = parse(source).unwrap();

        assert_eq!(score.measures.len(), 2);

        // First measure - normal octave
        for element in &score.measures[0].elements {
            if let Element::Note(n) = element {
                assert_eq!(n.octave, Octave::Middle);
            }
        }

        // Second measure - all high octave
        for element in &score.measures[1].elements {
            if let Element::Note(n) = element {
                assert_eq!(n.octave, Octave::High);
            }
        }
    }

    #[test]
    fn test_measure_octave_modifier_equivalence() {
        // A B C D @:^ should be equivalent to ^A ^B ^C ^D
        // New syntax: octave BEFORE note
        let score1 = parse("A B C D @:^").unwrap();
        let score2 = parse("^A ^B ^C ^D").unwrap();

        assert_eq!(score1.measures.len(), 1);
        assert_eq!(score2.measures.len(), 1);

        for (i, (elem1, elem2)) in score1.measures[0].elements.iter()
            .zip(score2.measures[0].elements.iter())
            .enumerate() {
            if let (Element::Note(n1), Element::Note(n2)) = (elem1, elem2) {
                assert_eq!(n1.name, n2.name, "Note {} name should match", i);
                assert_eq!(n1.octave, n2.octave, "Note {} octave should match", i);
            } else {
                panic!("Expected notes at position {}", i);
            }
        }
    }

    #[test]
    fn test_key_change_single_measure() {
        let score = parse("@key:G C D E F").unwrap();
        assert_eq!(score.measures.len(), 1);
        assert!(score.measures[0].key_change.is_some());
        assert_eq!(score.measures[0].key_change.as_ref().unwrap().fifths, 1); // G major = 1 sharp
    }

    #[test]
    fn test_key_change_multiple_measures() {
        // New syntax: octave BEFORE note (^C instead of C^)
        let source = "C D E F\n@key:D G A B ^C\n@key:F D E F G";
        let score = parse(source).unwrap();
        assert_eq!(score.measures.len(), 3);

        // First measure: no key change
        assert!(score.measures[0].key_change.is_none());

        // Second measure: changes to D major (2 sharps)
        assert!(score.measures[1].key_change.is_some());
        assert_eq!(score.measures[1].key_change.as_ref().unwrap().fifths, 2);

        // Third measure: changes to F major (1 flat)
        assert!(score.measures[2].key_change.is_some());
        assert_eq!(score.measures[2].key_change.as_ref().unwrap().fifths, -1);
    }

    #[test]
    fn test_key_change_with_flats() {
        let score = parse("@key:Bb C D E F").unwrap();
        assert_eq!(score.measures.len(), 1);
        assert!(score.measures[0].key_change.is_some());
        assert_eq!(score.measures[0].key_change.as_ref().unwrap().fifths, -2); // Bb major = 2 flats
    }

    #[test]
    fn test_key_change_notation_styles() {
        // Test sharp count notation
        let score1 = parse("@key:## C D E F").unwrap();
        assert_eq!(score1.measures[0].key_change.as_ref().unwrap().fifths, 2);

        // Test flat count notation
        let score2 = parse("@key:bb C D E F").unwrap();
        assert_eq!(score2.measures[0].key_change.as_ref().unwrap().fifths, -2);
    }

    #[test]
    fn test_key_change_invalid() {
        let result = parse("@key:InvalidKey C D E F");
        assert!(result.is_ok()); // Should parse but key change will be ignored if invalid
        // The invalid key simply won't set a key_change
        let score = result.unwrap();
        assert!(score.measures[0].key_change.is_none());
    }

    #[test]
    fn test_tempo_change_single_measure() {
        let score = parse("@tempo:140 C D E F").unwrap();
        assert_eq!(score.measures.len(), 1);
        assert!(score.measures[0].tempo_change.is_some());
        assert_eq!(score.measures[0].tempo_change.as_ref().unwrap().bpm, 140);
    }

    #[test]
    fn test_tempo_change_multiple_measures() {
        let source = "C D E F\n@tempo:100 G A B ^C\n@tempo:160 D E F G";
        let score = parse(source).unwrap();
        assert_eq!(score.measures.len(), 3);

        // First measure: no tempo change
        assert!(score.measures[0].tempo_change.is_none());

        // Second measure: changes to 100 BPM
        assert!(score.measures[1].tempo_change.is_some());
        assert_eq!(score.measures[1].tempo_change.as_ref().unwrap().bpm, 100);

        // Third measure: changes to 160 BPM
        assert!(score.measures[2].tempo_change.is_some());
        assert_eq!(score.measures[2].tempo_change.as_ref().unwrap().bpm, 160);
    }

    #[test]
    fn test_tempo_change_with_rhythm_modifiers() {
        // Test tempo with half note base (120p = half note at 120 BPM)
        let score = parse("@tempo:120p C D E F").unwrap();
        assert!(score.measures[0].tempo_change.is_some());
        let tempo = score.measures[0].tempo_change.as_ref().unwrap();
        assert_eq!(tempo.bpm, 120);
        assert_eq!(tempo.duration, Duration::Half);

        // Test tempo with dotted quarter (120*)
        let score2 = parse("@tempo:90* C D E F").unwrap();
        let tempo2 = score2.measures[0].tempo_change.as_ref().unwrap();
        assert_eq!(tempo2.bpm, 90);
        assert!(tempo2.dotted);
    }

    #[test]
    fn test_time_sig_change_single_measure() {
        let score = parse("@time:3/4 C D E").unwrap();
        assert_eq!(score.measures.len(), 1);
        assert!(score.measures[0].time_sig_change.is_some());
        let ts = score.measures[0].time_sig_change.as_ref().unwrap();
        assert_eq!(ts.beats, 3);
        assert_eq!(ts.beat_type, 4);
    }

    #[test]
    fn test_time_sig_change_multiple_measures() {
        let source = "C D E F\n@time:3/4 G A B\n@time:6/8 C D E F G A";
        let score = parse(source).unwrap();
        assert_eq!(score.measures.len(), 3);

        // First measure: no time signature change
        assert!(score.measures[0].time_sig_change.is_none());

        // Second measure: changes to 3/4
        assert!(score.measures[1].time_sig_change.is_some());
        let ts1 = score.measures[1].time_sig_change.as_ref().unwrap();
        assert_eq!(ts1.beats, 3);
        assert_eq!(ts1.beat_type, 4);

        // Third measure: changes to 6/8
        assert!(score.measures[2].time_sig_change.is_some());
        let ts2 = score.measures[2].time_sig_change.as_ref().unwrap();
        assert_eq!(ts2.beats, 6);
        assert_eq!(ts2.beat_type, 8);
    }

    #[test]
    fn test_combined_key_tempo_time_changes() {
        // Test multiple annotation types on same measure
        let score = parse("@key:G @tempo:140 @time:3/4 C D E").unwrap();
        assert!(score.measures[0].key_change.is_some());
        assert!(score.measures[0].tempo_change.is_some());
        assert!(score.measures[0].time_sig_change.is_some());

        assert_eq!(score.measures[0].key_change.as_ref().unwrap().fifths, 1);
        assert_eq!(score.measures[0].tempo_change.as_ref().unwrap().bpm, 140);
        assert_eq!(score.measures[0].time_sig_change.as_ref().unwrap().beats, 3);
    }

    #[test]
    fn test_tempo_change_multi_part() {
        // Multi-part score with tempo change on measure 2 (second measure block)
        let source = r#"@part:trumpet C D E F
@part:trombone G A B C

E F G A
D E F G

@tempo:140 G A B C
F G A B"#;
        let score = parse(source).unwrap();

        // Should have 2 parts with 3 measures each
        assert_eq!(score.parts.len(), 2);
        assert_eq!(score.parts[0].measures.len(), 3);

        // Measure 0 (from @part:): no tempo change
        assert!(score.parts[0].measures[0].tempo_change.is_none());

        // Measure 1 (first block): no tempo change
        assert!(score.parts[0].measures[1].tempo_change.is_none());

        // Measure 2 (second block with @tempo:140): has tempo change
        assert!(score.parts[0].measures[2].tempo_change.is_some());
        assert_eq!(score.parts[0].measures[2].tempo_change.as_ref().unwrap().bpm, 140);
    }

    #[test]
    fn test_time_sig_change_multi_part() {
        // Multi-part score with time signature change
        let source = r#"@part:trumpet C D E F
@part:trombone G A B C

E F G A
D E F G

@time:3/4 G A B
F G A"#;
        let score = parse(source).unwrap();

        // Measure 2 should have time signature change
        assert!(score.parts[0].measures[2].time_sig_change.is_some());
        let ts = score.parts[0].measures[2].time_sig_change.as_ref().unwrap();
        assert_eq!(ts.beats, 3);
        assert_eq!(ts.beat_type, 4);
    }

    #[test]
    fn test_chord_on_rest_in_bracket() {
        // This is the real-world case from the-wizard-and-i.gen
        let score = parse("{Ab} [$ C D]3 [E D C]3").unwrap();

        // First element should be the rest with chord attached
        if let Element::Rest { chord, .. } = &score.measures[0].elements[0] {
            assert!(chord.is_some(), "Rest should have chord attached");
            assert_eq!(chord_symbol(chord), Some("Ab"));
            // Default duration should be whole note
            assert_eq!(chord.as_ref().unwrap().duration, Duration::Whole);
        } else {
            panic!("Expected first element to be a Rest");
        }

        // Verify total element count (6 notes/rests in the two triplets)
        assert_eq!(score.measures[0].elements.len(), 6);
    }

    #[test]
    fn test_chord_attached_inherits_half_note() {
        // Test that {Am7}:Gp parses correctly - attached chord inherits half note
        let score = parse("{Am7}:Gp D E").unwrap();
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(n.duration, Duration::Half);
            assert_eq!(n.chord.as_ref().unwrap().symbol, "Am7");
            assert_eq!(n.chord.as_ref().unwrap().duration, Duration::Half);
        } else {
            panic!("Expected Note element");
        }
    }

    // Multi-part tests

    #[test]
    fn test_multi_part_basic() {
        let source = "@part:trumpet C D E F\n@part:trombone G A B C";
        let score = parse(source).unwrap();

        // Should be multi-part score
        assert!(score.is_multi_part());
        assert_eq!(score.parts.len(), 2);
        assert!(score.measures.is_empty());

        // Check instruments
        assert_eq!(score.parts[0].instrument, Instrument::Trumpet);
        assert_eq!(score.parts[1].instrument, Instrument::Trombone);

        // Check measures
        assert_eq!(score.parts[0].measures.len(), 1);
        assert_eq!(score.parts[1].measures.len(), 1);
        assert_eq!(score.parts[0].measures[0].elements.len(), 4);
        assert_eq!(score.parts[1].measures[0].elements.len(), 4);
    }

    #[test]
    fn test_multi_part_with_continuations() {
        let source = "@part:trumpet C D E F\n@part:trombone G A B C\n\nE F G A\nB C D E";
        let score = parse(source).unwrap();

        assert!(score.is_multi_part());
        assert_eq!(score.parts.len(), 2);

        // Each part should have 2 measures
        assert_eq!(score.parts[0].measures.len(), 2);
        assert_eq!(score.parts[1].measures.len(), 2);

        // Check measure 2 content
        assert_eq!(score.parts[0].measures[1].elements.len(), 4);
        assert_eq!(score.parts[1].measures[1].elements.len(), 4);
    }

    #[test]
    fn test_multi_part_with_metadata() {
        let source = r#"---
title: Fanfare
time-signature: 4/4
---
@part:trumpet C D E F
@part:trombone G A B C"#;
        let score = parse(source).unwrap();

        assert!(score.is_multi_part());
        assert_eq!(score.metadata.title, Some("Fanfare".to_string()));
        assert_eq!(score.parts.len(), 2);
    }

    #[test]
    fn test_multi_part_instruments() {
        // Test various instrument names
        let source = "@part:alto-sax C D E F\n@part:tenor-sax G A B C\n@part:clarinet E F G A";
        let score = parse(source).unwrap();

        assert_eq!(score.parts.len(), 3);
        assert_eq!(score.parts[0].instrument, Instrument::AltoSax);
        assert_eq!(score.parts[1].instrument, Instrument::TenorSax);
        assert_eq!(score.parts[2].instrument, Instrument::Clarinet);
    }

    #[test]
    fn test_single_part_unchanged() {
        // Ensure single-part scores still work
        let source = "C D E F\nG A B C";
        let score = parse(source).unwrap();

        assert!(!score.is_multi_part());
        assert!(score.parts.is_empty());
        assert_eq!(score.measures.len(), 2);
    }

    #[test]
    fn test_multi_part_unknown_instrument() {
        let source = "@part:kazoo C D E F";
        let result = parse(source);
        assert!(result.is_err());
        if let Err(GenError::ParseError { message, .. }) = result {
            assert!(message.contains("Unknown instrument"));
        }
    }

    // Voice continuation tests

    #[test]
    fn test_voice_continuation_basic() {
        // Two voices: half note C + eighth note Gs
        let source = "Cp Cp\n&& G/ G/ G/ G/";
        let score = parse(source).unwrap();

        // Should have one measure with voice continuation
        assert_eq!(score.measures.len(), 1);

        // Voice 1 (primary): two half notes
        assert_eq!(score.measures[0].elements.len(), 2);
        if let Element::Note(n) = &score.measures[0].elements[0] {
            assert_eq!(n.name, NoteName::C);
            assert_eq!(n.duration, Duration::Half);
        }

        // Voice 2: four eighth notes
        assert_eq!(score.measures[0].voices.len(), 1);
        assert_eq!(score.measures[0].voices[0].len(), 4);
        if let Element::Note(n) = &score.measures[0].voices[0][0] {
            assert_eq!(n.name, NoteName::G);
            assert_eq!(n.duration, Duration::Eighth);
        }
    }

    #[test]
    fn test_voice_continuation_multiple_voices() {
        // Three voices in one measure
        let source = "Co\n&& Ep Ep\n&& G/ G/ G/ G/ G/ G/ G/ G/";
        let score = parse(source).unwrap();

        assert_eq!(score.measures.len(), 1);
        assert_eq!(score.measures[0].elements.len(), 1);  // Voice 1: whole note
        assert_eq!(score.measures[0].voices.len(), 2);     // Two additional voices
        assert_eq!(score.measures[0].voices[0].len(), 2);  // Voice 2: two half notes
        assert_eq!(score.measures[0].voices[1].len(), 8);  // Voice 3: eight eighth notes
    }

    #[test]
    fn test_voice_continuation_returns_to_single() {
        // Voice split in measure 1, back to single voice in measure 2
        let source = "Cp Cp\n&& G/ G/ G/ G/\nC D E F";
        let score = parse(source).unwrap();

        assert_eq!(score.measures.len(), 2);

        // Measure 1 has voices
        assert_eq!(score.measures[0].voices.len(), 1);

        // Measure 2 is single voice (no voice continuation)
        assert_eq!(score.measures[1].voices.len(), 0);
        assert_eq!(score.measures[1].elements.len(), 4);
    }

    #[test]
    fn test_voice_continuation_with_rests() {
        // Voice 2 starts with a rest
        let source = "Co\n&& $p G/ G/";
        let score = parse(source).unwrap();

        assert_eq!(score.measures.len(), 1);
        assert_eq!(score.measures[0].voices.len(), 1);
        assert_eq!(score.measures[0].voices[0].len(), 3);

        // First element should be a rest
        if let Element::Rest { duration, .. } = &score.measures[0].voices[0][0] {
            assert_eq!(*duration, Duration::Half);
        } else {
            panic!("Expected rest as first element of voice 2");
        }
    }

    #[test]
    fn test_slur_on_chords() {
        // Slur on chords: [~ (C E) (D F) (E G) ~]
        let score = parse("<~> (C E) (D F) (E G) </~>").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 3); // Three chord elements

        // First chord should have slur_start
        if let Element::Chord { notes, slur_start, slur_stop, .. } = &elements[0] {
            assert_eq!(notes.len(), 2);
            assert_eq!(notes[0].name, NoteName::C);
            assert_eq!(notes[1].name, NoteName::E);
            assert!(*slur_start, "First chord should have slur_start");
            assert!(!*slur_stop, "First chord should not have slur_stop");
        } else {
            panic!("Expected chord element");
        }

        // Middle chord should have neither
        if let Element::Chord { slur_start, slur_stop, .. } = &elements[1] {
            assert!(!*slur_start, "Middle chord should not have slur_start");
            assert!(!*slur_stop, "Middle chord should not have slur_stop");
        } else {
            panic!("Expected chord element");
        }

        // Last chord should have slur_stop
        if let Element::Chord { notes, slur_start, slur_stop, .. } = &elements[2] {
            assert_eq!(notes.len(), 2);
            assert_eq!(notes[0].name, NoteName::E);
            assert_eq!(notes[1].name, NoteName::G);
            assert!(!*slur_start, "Last chord should not have slur_start");
            assert!(*slur_stop, "Last chord should have slur_stop");
        } else {
            panic!("Expected chord element");
        }
    }

    #[test]
    fn test_slur_on_chords_with_rhythm() {
        // Slur on chords with rhythm: [~ (C E)/// (D F)/// ~]
        let score = parse("<~> (C E)/// (D F)/// </~>").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 2);

        // First chord: slur_start, 32nd note duration
        if let Element::Chord { duration, slur_start, slur_stop, .. } = &elements[0] {
            assert_eq!(*duration, Duration::ThirtySecond);
            assert!(*slur_start);
            assert!(!*slur_stop);
        } else {
            panic!("Expected chord element");
        }

        // Last chord: slur_stop
        if let Element::Chord { duration, slur_start, slur_stop, .. } = &elements[1] {
            assert_eq!(*duration, Duration::ThirtySecond);
            assert!(!*slur_start);
            assert!(*slur_stop);
        } else {
            panic!("Expected chord element");
        }
    }

    #[test]
    fn test_slur_mixed_notes_and_chords() {
        // Slur starting on note, ending on chord: [~ C (D F) ~]
        let score = parse("<~> C (D F) </~>").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 2);

        // First element: Note with slur_start
        if let Element::Note(n) = &elements[0] {
            assert_eq!(n.name, NoteName::C);
            assert!(n.slur_start);
            assert!(!n.slur_stop);
        } else {
            panic!("Expected note element");
        }

        // Second element: Chord with slur_stop
        if let Element::Chord { notes, slur_start, slur_stop, .. } = &elements[1] {
            assert_eq!(notes[0].name, NoteName::D);
            assert_eq!(notes[1].name, NoteName::F);
            assert!(!*slur_start);
            assert!(*slur_stop);
        } else {
            panic!("Expected chord element");
        }
    }

    #[test]
    fn test_piano_grand_staff_multi_measure() {
        let source = r#"@part:piano:treble ^C E G ^C
@part:piano:bass _C G E C

@part:piano:treble ^D F A ^D
@part:piano:bass _D A F D

---
title: Piano Test
time-signature: 4/4
---"#;

        let score = parse(source).unwrap();

        // Should have 1 part (piano)
        assert_eq!(score.parts.len(), 1, "Should have 1 piano part");

        let piano = &score.parts[0];
        assert_eq!(piano.staves, 2, "Piano should have 2 staves");

        // Should have 2 measures
        assert_eq!(piano.measures.len(), 2, "Piano should have 2 measures, got {}", piano.measures.len());

        // Measure 1: C E G C
        let m1 = &piano.measures[0];
        assert!(m1.treble_elements.is_some(), "Measure 1 should have treble elements");
        assert!(m1.bass_elements.is_some(), "Measure 1 should have bass elements");

        let treble1 = m1.treble_elements.as_ref().unwrap();
        assert_eq!(treble1.len(), 4, "Treble 1 should have 4 elements");

        if let Element::Note(n) = &treble1[0] {
            assert_eq!(n.name, NoteName::C, "First note of treble should be C");
        } else {
            panic!("Expected note");
        }

        // Measure 2: D F A D
        let m2 = &piano.measures[1];
        assert!(m2.treble_elements.is_some(), "Measure 2 should have treble elements");
        assert!(m2.bass_elements.is_some(), "Measure 2 should have bass elements");

        let treble2 = m2.treble_elements.as_ref().unwrap();
        assert_eq!(treble2.len(), 4, "Treble 2 should have 4 elements");

        if let Element::Note(n) = &treble2[0] {
            assert_eq!(n.name, NoteName::D, "First note of treble 2 should be D");
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_multipart_tie_across_measures() {
        // Test tie across measures in multi-part (piano) score
        let source = r#"@part:piano:treble  $o
@part:piano:bass    Go+

$o
Go
"#;
        let score = parse(source).unwrap();

        // Should have 1 part (piano) with 2 measures
        assert_eq!(score.parts.len(), 1);
        let piano = &score.parts[0];
        assert_eq!(piano.measures.len(), 2);

        // Measure 1: bass should have G with tie_start
        let m1 = &piano.measures[0];
        let bass1 = m1.bass_elements.as_ref().expect("Measure 1 should have bass elements");
        assert_eq!(bass1.len(), 1);
        if let Element::Note(n) = &bass1[0] {
            assert_eq!(n.name, NoteName::G);
            assert!(n.tie_start, "Bass note in measure 1 should have tie_start");
            assert!(!n.tie_stop, "Bass note in measure 1 should not have tie_stop");
        } else {
            panic!("Expected note in bass");
        }

        // Measure 2: bass should have G with tie_stop
        let m2 = &piano.measures[1];
        let bass2 = m2.bass_elements.as_ref().expect("Measure 2 should have bass elements");
        assert_eq!(bass2.len(), 1);
        if let Element::Note(n) = &bass2[0] {
            assert_eq!(n.name, NoteName::G);
            assert!(!n.tie_start, "Bass note in measure 2 should not have tie_start");
            assert!(n.tie_stop, "Bass note in measure 2 should have tie_stop");
        } else {
            panic!("Expected note in bass");
        }
    }

    #[test]
    fn test_multipart_chord_tie_across_measures() {
        // Test chord tie across measures in multi-part (piano) score
        let source = r#"@part:piano:treble  $o
@part:piano:bass    (_G G)o+

$o
(_G G)o
"#;
        let score = parse(source).unwrap();

        // Should have 1 part (piano) with 2 measures
        assert_eq!(score.parts.len(), 1);
        let piano = &score.parts[0];
        assert_eq!(piano.measures.len(), 2);

        // Measure 1: bass should have chord with tie_start on all notes
        let m1 = &piano.measures[0];
        let bass1 = m1.bass_elements.as_ref().expect("Measure 1 should have bass elements");
        assert_eq!(bass1.len(), 1);
        if let Element::Chord { notes, .. } = &bass1[0] {
            assert_eq!(notes.len(), 2);
            for (i, note) in notes.iter().enumerate() {
                assert!(note.tie_start, "Note {} in chord (measure 1) should have tie_start", i);
                assert!(!note.tie_stop, "Note {} in chord (measure 1) should not have tie_stop", i);
            }
        } else {
            panic!("Expected chord in bass");
        }

        // Measure 2: bass should have chord with tie_stop on all notes
        let m2 = &piano.measures[1];
        let bass2 = m2.bass_elements.as_ref().expect("Measure 2 should have bass elements");
        assert_eq!(bass2.len(), 1);
        if let Element::Chord { notes, .. } = &bass2[0] {
            assert_eq!(notes.len(), 2);
            for (i, note) in notes.iter().enumerate() {
                assert!(!note.tie_start, "Note {} in chord (measure 2) should not have tie_start", i);
                assert!(note.tie_stop, "Note {} in chord (measure 2) should have tie_stop", i);
            }
        } else {
            panic!("Expected chord in bass");
        }
    }

    // ===== Pedal Tests =====

    #[test]
    fn test_simple_pedal() {
        // <ped> C D E </ped> - three notes with pedal
        let score = parse("<ped> C D E </ped>").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 3);

        // First note should have pedal_start
        if let Element::Note(n) = &elements[0] {
            assert!(n.pedal_start, "First note should have pedal_start");
            assert!(!n.pedal_stop, "First note should not have pedal_stop");
        } else {
            panic!("Expected note");
        }

        // Middle note should have neither
        if let Element::Note(n) = &elements[1] {
            assert!(!n.pedal_start, "Middle note should not have pedal_start");
            assert!(!n.pedal_stop, "Middle note should not have pedal_stop");
        } else {
            panic!("Expected note");
        }

        // Last note should have pedal_stop
        if let Element::Note(n) = &elements[2] {
            assert!(!n.pedal_start, "Last note should not have pedal_start");
            assert!(n.pedal_stop, "Last note should have pedal_stop");
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_pedal_two_notes() {
        // <ped> C D </ped>
        let score = parse("<ped> C D </ped>").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 2);

        if let Element::Note(n) = &elements[0] {
            assert!(n.pedal_start, "First note should have pedal_start");
            assert!(!n.pedal_stop, "First note should not have pedal_stop");
        } else {
            panic!("Expected note");
        }

        if let Element::Note(n) = &elements[1] {
            assert!(!n.pedal_start, "Last note should not have pedal_start");
            assert!(n.pedal_stop, "Last note should have pedal_stop");
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_pedal_on_chords() {
        // <ped> (C E G) (D F A) </ped>
        let score = parse("<ped> (C E G) (D F A) </ped>").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 2);

        // First chord should have pedal_start
        if let Element::Chord { pedal_start, pedal_stop, .. } = &elements[0] {
            assert!(*pedal_start, "First chord should have pedal_start");
            assert!(!*pedal_stop, "First chord should not have pedal_stop");
        } else {
            panic!("Expected chord");
        }

        // Second chord should have pedal_stop
        if let Element::Chord { pedal_start, pedal_stop, .. } = &elements[1] {
            assert!(!*pedal_start, "Second chord should not have pedal_start");
            assert!(*pedal_stop, "Second chord should have pedal_stop");
        } else {
            panic!("Expected chord");
        }
    }

    #[test]
    fn test_pedal_and_slur_combined() {
        // <ped> <~> C D E </~> F </ped>
        let score = parse("<ped> <~> C D E </~> F </ped>").unwrap();
        let elements = &score.measures[0].elements;

        assert_eq!(elements.len(), 4);

        // First note: pedal_start AND slur_start
        if let Element::Note(n) = &elements[0] {
            assert!(n.pedal_start, "First note should have pedal_start");
            assert!(n.slur_start, "First note should have slur_start");
            assert!(!n.pedal_stop, "First note should not have pedal_stop");
            assert!(!n.slur_stop, "First note should not have slur_stop");
        } else {
            panic!("Expected note");
        }

        // Third note (E): slur_stop only
        if let Element::Note(n) = &elements[2] {
            assert!(!n.pedal_start, "Third note should not have pedal_start");
            assert!(!n.slur_start, "Third note should not have slur_start");
            assert!(!n.pedal_stop, "Third note should not have pedal_stop");
            assert!(n.slur_stop, "Third note should have slur_stop");
        } else {
            panic!("Expected note");
        }

        // Fourth note (F): pedal_stop only
        if let Element::Note(n) = &elements[3] {
            assert!(!n.pedal_start, "Fourth note should not have pedal_start");
            assert!(!n.slur_start, "Fourth note should not have slur_start");
            assert!(n.pedal_stop, "Fourth note should have pedal_stop");
            assert!(!n.slur_stop, "Fourth note should not have slur_stop");
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_pedal_across_measures() {
        // Pedal spanning two measures
        let score = parse("<ped> C D E F\nG A B C </ped>").unwrap();

        assert_eq!(score.measures.len(), 2);

        // First measure, first note: pedal_start
        let m1 = &score.measures[0].elements;
        if let Element::Note(n) = &m1[0] {
            assert!(n.pedal_start, "First note should have pedal_start");
        } else {
            panic!("Expected note");
        }

        // Second measure, last note: pedal_stop
        let m2 = &score.measures[1].elements;
        if let Element::Note(n) = &m2[3] {
            assert!(n.pedal_stop, "Last note should have pedal_stop");
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_unknown_operator_error() {
        // Unknown operator should produce an error
        let result = parse("<unknown> C D E </unknown>");
        assert!(result.is_err(), "Unknown operator should produce error");
        let err = result.unwrap_err();
        match err {
            crate::error::GenError::ParseError { message, .. } => {
                assert!(message.contains("Unknown operator"), "Error should mention unknown operator: {}", message);
            }
            _ => panic!("Expected ParseError"),
        }
    }

    #[test]
    fn test_attack_dynamic_parsed() {
        let score = parse("\\sfz:C D E F").unwrap();
        assert_eq!(score.measures.len(), 1);
        assert_eq!(score.measures[0].elements.len(), 4);
        // First note should have sfz attack dynamic
        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.attack_dynamic, DynamicMarking::Sforzato);
        } else {
            panic!("Expected note");
        }
        // Second note should have no attack dynamic
        if let Element::Note(note) = &score.measures[0].elements[1] {
            assert_eq!(note.attack_dynamic, DynamicMarking::None);
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_attack_dynamic_fp() {
        let score = parse("\\fp:C D \\fp:E F").unwrap();
        assert_eq!(score.measures.len(), 1);
        // First and third notes should have fp attack dynamic
        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.attack_dynamic, DynamicMarking::FortePiano);
        } else {
            panic!("Expected note");
        }
        if let Element::Note(note) = &score.measures[0].elements[2] {
            assert_eq!(note.attack_dynamic, DynamicMarking::FortePiano);
        } else {
            panic!("Expected note");
        }
    }

    #[test]
    fn test_attack_dynamic_with_regular_dynamic() {
        // Attack dynamic should work with regular dynamic
        let score = parse("\\mf \\sfz:C D E F").unwrap();
        if let Element::Note(note) = &score.measures[0].elements[0] {
            assert_eq!(note.dynamic, DynamicMarking::MezzoForte);
            assert_eq!(note.attack_dynamic, DynamicMarking::Sforzato);
        } else {
            panic!("Expected note");
        }
    }
}
