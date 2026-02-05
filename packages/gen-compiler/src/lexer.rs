//! # Lexer Module
//!
//! This module tokenizes Gen source code into a stream of tokens.
//!
//! ## Purpose
//! The lexer (lexical analyzer) is the first stage of the compilation pipeline.
//! It reads the raw Gen source string and converts it into a sequence of tokens
//! with line and column information for error reporting.
//!
//! ## Token Types
//! - **Rhythm modifiers**: `/` (eighth), `p` (half), `o` (whole), `*` (dotted)
//! - **Note names**: A-G, `$` (rest)
//! - **Pitch modifiers**: `#` (sharp), `b` (flat), `%` (natural), `^` (up octave), `_` (down octave)
//! - **Tuplets**: `[`, `]`, numbers (2-9)
//! - **Ties**: `+` (plus)
//! - **Articulations**: `.` (staccato), `!` (accent), `-` (tenuto), `` ` `` (marcato)
//! - **Operators**: `<X>` (start), `</X>` (end) - e.g., `<~>` for slur start, `</~>` for slur end
//! - **Repeats**: `<repeat>` (start), `</repeat>` (end)
//! - **Endings**: `<end:1>`, `<end:2>` (first/second endings)
//! - **Structure**: Newline, whitespace, `---` (metadata delimiter)
//!
//! ## Entry Point
//! `Lexer::tokenize(source: &str) -> Vec<LocatedToken>`
//!
//! ## Example
//! ```rust
//! use gen::lexer::Lexer;
//!
//! let source = "C D E F";
//! let mut lexer = Lexer::new(source);
//! let tokens = lexer.tokenize().unwrap();
//! // Returns tokens: [NoteC, Whitespace, NoteD, Whitespace, NoteE, Whitespace, NoteF, Newline]
//! ```
//!
//! ## Location Tracking
//! Every token includes line and column information via `LocatedToken`.
//! This enables precise error messages pointing to the exact location in the source.
//!
//! ## Related Modules
//! - `parser` - Consumes tokens to build AST
//! - `error` - Returns ParseError with line/column from LocatedToken

use crate::error::GenError;

/// Token types for the Gen language
///
/// Each variant represents a distinct lexical element in Gen syntax.
/// These tokens are produced by the lexer and consumed by the parser.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    // Rhythm modifiers
    Slash,          // /
    SmallP,         // p (half note) - changed from 'd' to avoid confusion with flat 'b'
    SmallO,         // o (whole note)
    Asterisk,       // * (dotted)

    // Dynamic markings (prefix, LilyPond-style)
    Dynamic(String), // \pp, \p, \mp, \mf, \f, \ff

    // Attack dynamics (single-note, colon-attached)
    AttackDynamic(String), // sfz:, fp:, sf:, etc.

    // Note names
    NoteA,
    NoteB,
    NoteC,
    NoteD,
    NoteE,
    NoteF,
    NoteG,
    Rest,           // $

    // Pitch modifiers
    Sharp,          // #
    DoubleSharp,    // ##
    Flat,           // b
    DoubleFlat,     // bb
    Natural,        // %
    Underscore,     // _
    Caret,          // ^

    // Tuplet/grouping
    LeftBracket,    // [
    RightBracket,   // ]
    Number(u8),     // 2, 3, 4, 5, 6, etc.

    // Ties
    Plus,           // + (ties notes together)

    // Tremolo connection
    Equals,         // = (connects two notes in a two-note tremolo)

    // Articulations
    Dot,            // . (staccato)
    Exclamation,    // ! (accent)
    Hyphen,         // - (tenuto)
    Backtick,       // ` (marcato)

    // Chords (simultaneous notes)
    LeftParen,      // (
    RightParen,     // )

    // XML-style operators: <X> starts, </X> ends, <X/> self-closing
    StartOperator(String),   // <X> where X is any content (e.g., <~> for slur, <ped> for pedal)
    EndOperator(String),     // </X> where X is any content (e.g., </~> for slur end, </ped> for pedal end)
    SelfClosingOperator(String),  // <X/> self-closing (e.g., <trem/> for tremolo, <tr/> for trill)

    // Attachment operator
    Colon,  // : - attaches preceding modifier to following note (e.g., <trem/>:C)

    // Endings are now handled via StartOperator("1")/EndOperator("1") and StartOperator("2")/EndOperator("2")

    // Structure
    Newline,
    Whitespace,
    MetadataStart,  // ---

    // Metadata content (raw string until next ---)
    MetadataContent(String),

    // Multi-part support
    PartDef {
        instrument: String,
        staff: Option<String>,  // For grand staff: "treble" or "bass"
    },
    VoiceContinue,     // && - adds a voice layer to the previous measure
}

/// A token with its position in the source
#[derive(Debug, Clone)]
pub struct LocatedToken {
    pub token: Token,
    pub line: usize,
    pub column: usize,
}

/// Lexer for tokenizing Gen source code
pub struct Lexer<'a> {
    input: &'a str,
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    line: usize,
    column: usize,
    position: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            input,
            chars: input.chars().peekable(),
            line: 1,
            column: 1,
            position: 0,
        }
    }

    fn advance(&mut self) -> Option<char> {
        let c = self.chars.next()?;
        self.position += c.len_utf8();
        if c == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(c)
    }

    fn peek(&mut self) -> Option<&char> {
        self.chars.peek()
    }

    fn check_metadata_marker(&mut self) -> bool {
        // Check if we're at the start of ---
        let remaining = &self.input[self.position..];
        remaining.starts_with("---")
    }

    fn line_contains_part_def(&self) -> bool {
        // Check if the rest of the current line contains @part:
        let remaining = &self.input[self.position..];
        if let Some(newline_pos) = remaining.find('\n') {
            remaining[..newline_pos].contains("@part:")
        } else {
            remaining.contains("@part:")
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<LocatedToken>, GenError> {
        let mut tokens = Vec::new();
        let mut metadata_started = false;
        let mut seen_part_on_line = false; // Track if we've seen @part: on current line

        while let Some(&c) = self.peek() {
            let line = self.line;
            let column = self.column;

            // Check for metadata markers - skip entire metadata block
            if self.check_metadata_marker() {
                // Consume the three dashes
                self.advance(); // -
                self.advance(); // -
                self.advance(); // -

                // Skip the newline after ---
                if let Some(&'\n') = self.peek() {
                    self.advance();
                }

                // If this is the opening ---, skip until the closing ---
                if !metadata_started {
                    metadata_started = true;

                    // Consume everything until the closing ---
                    while self.peek().is_some() {
                        if self.check_metadata_marker() {
                            // Consume the closing ---
                            self.advance(); // -
                            self.advance(); // -
                            self.advance(); // -
                            // Skip trailing newline
                            if let Some(&'\n') = self.peek() {
                                self.advance();
                            }
                            break;
                        }
                        self.advance();
                    }
                }
                continue;
            }

            // Endings are now handled via <end:1> </end:1> and <end:2> </end:2> XML-style operators

            let token = match c {
                '/' => {
                    self.advance();
                    Token::Slash
                }
                '|' => {
                    self.advance();
                    // | is no longer valid - repeats now use <repeat> </repeat> syntax
                    return Err(GenError::ParseError {
                        line,
                        column,
                        message: "Unexpected '|'. Repeats now use <repeat> and </repeat> syntax.".to_string(),
                    });
                }
                ':' => {
                    self.advance();
                    // Standalone : is the attachment operator (e.g., <trem/>:C)
                    Token::Colon
                }
                'p' => {
                    self.advance();
                    Token::SmallP
                }
                'o' => {
                    self.advance();
                    Token::SmallO
                }
                '*' => {
                    self.advance();
                    Token::Asterisk
                }
                '\\' => {
                    self.advance();

                    // Check for dynamic marking: \pp, \p, \mp, \mf, \f, \ff, \sf, \sfz, etc. (prefix notation)
                    let start_pos = self.position;

                    // Collect dynamic letters (p, m, f, s, z)
                    while let Some(&ch) = self.peek() {
                        if ch == 'p' || ch == 'm' || ch == 'f' || ch == 's' || ch == 'z' {
                            self.advance();
                        } else {
                            break;
                        }
                    }

                    let dynamic_str = &self.input[start_pos..self.position];

                    // Check if followed by colon (attack dynamic - single note only)
                    let is_attack = if let Some(&':') = self.peek() {
                        self.advance(); // consume the colon
                        true
                    } else {
                        false
                    };

                    // Validate dynamic marking
                    match dynamic_str {
                        "ppp" | "pp" | "p" | "mp" | "mf" | "f" | "ff" | "fff" |
                        "sf" | "sfz" | "sff" | "sffz" | "sfp" | "sfpp" | "fp" | "fz" => {
                            if is_attack {
                                Token::AttackDynamic(dynamic_str.to_string())
                            } else {
                                Token::Dynamic(dynamic_str.to_string())
                            }
                        }
                        "" => {
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: "Single backslash '\\' is not valid. Use '\\mf' for dynamics.".to_string(),
                            });
                        }
                        _ => {
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: format!("Invalid dynamic marking '\\{}'. Valid options: \\ppp, \\pp, \\p, \\mp, \\mf, \\f, \\ff, \\fff, \\sf, \\sfz, \\sff, \\sffz, \\sfp, \\sfpp, \\fp, \\fz", dynamic_str),
                            });
                        }
                    }
                }
                // Articulations
                '.' => {
                    self.advance();
                    Token::Dot
                }
                '!' => {
                    self.advance();
                    Token::Exclamation
                }
                '`' => {
                    self.advance();
                    Token::Backtick
                }
                'A' => {
                    self.advance();
                    Token::NoteA
                }
                'B' => {
                    self.advance();
                    Token::NoteB
                }
                'C' => {
                    self.advance();
                    Token::NoteC
                }
                'D' => {
                    self.advance();
                    Token::NoteD
                }
                'E' => {
                    self.advance();
                    Token::NoteE
                }
                'F' => {
                    self.advance();
                    Token::NoteF
                }
                'G' => {
                    self.advance();
                    Token::NoteG
                }
                '$' => {
                    self.advance();
                    Token::Rest
                }
                '#' => {
                    self.advance();
                    // Check for ## (double sharp)
                    if let Some(&'#') = self.peek() {
                        self.advance();
                        Token::DoubleSharp
                    } else {
                        Token::Sharp
                    }
                }
                'b' => {
                    self.advance();
                    // Check for bb (double flat)
                    if let Some(&'b') = self.peek() {
                        self.advance();
                        Token::DoubleFlat
                    } else {
                        Token::Flat
                    }
                }
                '%' => {
                    self.advance();
                    Token::Natural
                }
                '_' => {
                    self.advance();
                    Token::Underscore
                }
                '^' => {
                    self.advance();
                    Token::Caret
                }
                '[' => {
                    self.advance();
                    Token::LeftBracket
                }
                ']' => {
                    self.advance();
                    Token::RightBracket
                }
                '<' => {
                    self.advance();
                    // Parse XML-style operators: <X>, </X>, or <X/>
                    let is_end = if let Some(&'/') = self.peek() {
                        self.advance(); // consume the '/'
                        true
                    } else {
                        false
                    };

                    // Collect the operator name until '>' or '/'
                    let start_pos = self.position;
                    while let Some(&ch) = self.peek() {
                        if ch == '>' || ch == '/' {
                            break;
                        }
                        if ch == '\n' || ch == ' ' || ch == '\t' {
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: "Unclosed operator - missing '>'".to_string(),
                            });
                        }
                        self.advance();
                    }

                    let operator_name = self.input[start_pos..self.position].to_string();

                    if operator_name.is_empty() && !is_end {
                        return Err(GenError::ParseError {
                            line,
                            column,
                            message: "Empty operator '<>' or '</>".to_string(),
                        });
                    }

                    // Check for self-closing: <X/>
                    let is_self_closing = if let Some(&'/') = self.peek() {
                        self.advance(); // consume the '/'
                        true
                    } else {
                        false
                    };

                    // Consume the closing '>'
                    if self.peek() == Some(&'>') {
                        self.advance();
                    } else {
                        return Err(GenError::ParseError {
                            line,
                            column,
                            message: "Unclosed operator - missing '>'".to_string(),
                        });
                    }

                    if is_end {
                        Token::EndOperator(operator_name)
                    } else if is_self_closing {
                        Token::SelfClosingOperator(operator_name)
                    } else {
                        Token::StartOperator(operator_name)
                    }
                }
                '0'..='9' => {
                    self.advance();
                    Token::Number(c.to_digit(10).unwrap() as u8)
                }
                '+' => {
                    self.advance();
                    Token::Plus
                }
                '=' => {
                    self.advance();
                    Token::Equals
                }
                '-' => {
                    self.advance();
                    Token::Hyphen
                }
                '(' => {
                    self.advance();
                    Token::LeftParen
                }
                ')' => {
                    self.advance();
                    Token::RightParen
                }
                '\n' => {
                    self.advance();
                    seen_part_on_line = false; // Reset for new line
                    Token::Newline
                }
                ' ' | '\t' | '\r' => {
                    self.advance();
                    Token::Whitespace
                }
                '{' => {
                    // Chord annotation: {Cmaj7}:G (attached) or {Cmaj7} G (standalone)
                    // Syntax:
                    //   {Gm}:G  - attached, inherits G's duration
                    //   {Gm} G  - standalone, whole note (default)
                    //   {Gm}p G - standalone, half note
                    //   {Gm}/ G - standalone, eighth note
                    self.advance();
                    let start_pos = self.position;

                    // Find closing brace
                    while let Some(&ch) = self.peek() {
                        if ch == '}' {
                            break;
                        }
                        if ch == '\n' {
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: "Unclosed chord annotation - missing '}'".to_string(),
                            });
                        }
                        self.advance();
                    }

                    let chord_symbol = &self.input[start_pos..self.position];
                    if chord_symbol.is_empty() {
                        return Err(GenError::ParseError {
                            line,
                            column,
                            message: "Empty chord annotation '{}'".to_string(),
                        });
                    }

                    // Skip the closing brace
                    if self.peek() == Some(&'}') {
                        self.advance();
                    }

                    // After '}', check what follows:
                    // - ':' = attached chord (skip the colon, note follows)
                    // - rhythm modifier (o, p, /, *) = standalone with duration (skip them)
                    // - space/note = standalone with default whole note
                    if self.peek() == Some(&':') {
                        self.advance(); // Skip ':' for attached syntax
                    } else {
                        // Skip any rhythm modifiers for standalone chords
                        // These are parsed by extract_chords in the parser
                        while let Some(&ch) = self.peek() {
                            if ch == 'o' || ch == 'p' || ch == '/' || ch == '*' {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                    }

                    // Chord annotation processed - continue (parser will extract it)
                    continue;
                }
                '&' => {
                    self.advance();
                    // Check for && (voice continuation marker)
                    if let Some(&'&') = self.peek() {
                        self.advance();
                        Token::VoiceContinue
                    } else {
                        return Err(GenError::ParseError {
                            line,
                            column,
                            message: "Single '&' is not valid. Use '&&' for voice continuation.".to_string(),
                        });
                    }
                }
                '@' => {
                    // Annotation/mod point - validate format: @part:instrument, @Eb:^, @Bb:_, @key:G, or @:^
                    self.advance();

                    // Collect the annotation content until whitespace, @ or newline
                    let start_pos = self.position;
                    while let Some(&ch) = self.peek() {
                        if ch == '\n' || ch == ' ' || ch == '\t' || ch == '@' {
                            break;
                        }
                        self.advance();
                    }
                    let annotation = &self.input[start_pos..self.position];

                    // Check if this is a part definition (@part:instrument or @part:instrument:staff)
                    if annotation.starts_with("part:") {
                        let rest = &annotation[5..];
                        if rest.is_empty() {
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: "Part definition '@part:' requires an instrument name".to_string(),
                            });
                        }

                        // Check for staff qualifier (e.g., piano:treble, piano:bass)
                        let (instrument_name, staff) = if let Some(colon_pos) = rest.find(':') {
                            let instr = &rest[..colon_pos];
                            let staff_str = &rest[colon_pos + 1..];
                            if staff_str.is_empty() {
                                return Err(GenError::ParseError {
                                    line,
                                    column,
                                    message: format!("Staff qualifier missing after '@part:{}:'", instr),
                                });
                            }
                            // Validate staff name
                            if staff_str != "treble" && staff_str != "bass" {
                                return Err(GenError::ParseError {
                                    line,
                                    column,
                                    message: format!("Invalid staff '{}'. Expected 'treble' or 'bass'", staff_str),
                                });
                            }
                            (instr.to_string(), Some(staff_str.to_string()))
                        } else {
                            (rest.to_string(), None)
                        };

                        seen_part_on_line = true; // Mark that we've seen @part: on this line
                        // Emit PartDef token with instrument name and optional staff
                        tokens.push(LocatedToken {
                            token: Token::PartDef {
                                instrument: instrument_name,
                                staff,
                            },
                            line,
                            column,
                        });
                        continue;
                    }

                    // Check if this is a key change annotation (@key:XXX)
                    if annotation.starts_with("key:") {
                        if annotation.len() <= 4 {
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: "Key change annotation '@key:' requires a key signature".to_string(),
                            });
                        }
                        // In multi-part scores, @key: must come after @part: on the same line
                        if !seen_part_on_line && self.line_contains_part_def() {
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: "@key: must come after @part: on the same line (e.g., '@part:trumpet @key:Bb')".to_string(),
                            });
                        }
                        // Valid key change annotation - skip it (will be extracted by parser)
                        continue;
                    }

                    // Check if this is a tempo change annotation (@tempo:XXX)
                    if annotation.starts_with("tempo:") {
                        if annotation.len() <= 6 {
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: "Tempo change annotation '@tempo:' requires a tempo value".to_string(),
                            });
                        }
                        // In multi-part scores, @tempo: must come after @part: on the same line
                        if !seen_part_on_line && self.line_contains_part_def() {
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: "@tempo: must come after @part: on the same line (e.g., '@part:trumpet @tempo:120')".to_string(),
                            });
                        }
                        // Valid tempo change annotation - skip it (will be extracted by parser)
                        continue;
                    }

                    // Check if this is a time signature change annotation (@time:X/Y)
                    if annotation.starts_with("time:") {
                        if annotation.len() <= 5 {
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: "Time signature change annotation '@time:' requires a time signature (e.g., @time:3/4)".to_string(),
                            });
                        }
                        // In multi-part scores, @time: must come after @part: on the same line
                        if !seen_part_on_line && self.line_contains_part_def() {
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: "@time: must come after @part: on the same line (e.g., '@part:trumpet @time:3/4')".to_string(),
                            });
                        }
                        // Valid time signature change annotation - skip it (will be extracted by parser)
                        continue;
                    }

                    // Check if this is a measure octave modifier (@:^, @:_, @:^^, @:__)
                    if annotation.starts_with(':') {
                        let modifier = &annotation[1..];
                        let valid_modifier = matches!(modifier, "^" | "_" | "^^" | "__");
                        if !valid_modifier {
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: format!("Invalid measure octave modifier '@{}'. Expected: @:^, @:_, @:^^, or @:__", annotation),
                            });
                        }
                        // Valid measure octave modifier - skip it (will be extracted by parser)
                        continue;
                    }

                    // Check if this is a pickup annotation (@pickup)
                    if annotation == "pickup" {
                        // Valid pickup annotation - skip it (will be extracted by parser)
                        continue;
                    }

                    // Otherwise, validate mod point format: should be like "Eb:^" or "Bb:_"
                    // Format: Group (Eb or Bb) + colon + modifier (^ or _)
                    if !annotation.is_empty() {
                        let valid = if let Some(colon_pos) = annotation.find(':') {
                            let group = &annotation[..colon_pos];
                            let modifier = &annotation[colon_pos + 1..];
                            let valid_group = group.eq_ignore_ascii_case("Eb") || group.eq_ignore_ascii_case("Bb");
                            let valid_modifier = modifier == "^" || modifier == "_" || modifier == "^^" || modifier == "__";
                            valid_group && valid_modifier
                        } else {
                            false
                        };

                        if !valid {
                            return Err(GenError::ParseError {
                                line,
                                column,
                                message: format!("Invalid annotation '@{}'. Expected: @part:instrument, @key:KeySig, @tempo:BPM, @time:X/Y, @Eb:^, @Bb:_, @:^, or @pickup", annotation.trim()),
                            });
                        }
                    } else {
                        return Err(GenError::ParseError {
                            line,
                            column,
                            message: "Empty annotation. Expected: @part:instrument, @key:KeySig, @tempo:BPM, @time:X/Y, @Eb:^, @Bb:_, @:^, or @pickup".to_string(),
                        });
                    }

                    // Don't emit a token, continue to process more characters (possibly another @)
                    continue;
                }
                _ => {
                    return Err(GenError::ParseError {
                        line,
                        column,
                        message: format!("Unexpected character: '{}'", c),
                    });
                }
            };

            tokens.push(LocatedToken {
                token,
                line,
                column,
            });
        }

        Ok(tokens)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_notes() {
        let mut lexer = Lexer::new("C D E");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::NoteE,
            ]
        );
    }

    #[test]
    fn test_rhythm_modifiers() {
        // New syntax: rhythm AFTER note, 'p' for half note
        let mut lexer = Lexer::new("C/ Dp");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::NoteC,
                &Token::Slash,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::SmallP,
            ]
        );
    }

    #[test]
    fn test_repeat_start() {
        let mut lexer = Lexer::new("<repeat> C D");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::StartOperator("repeat".to_string()),
                &Token::Whitespace,
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
            ]
        );
    }

    #[test]
    fn test_repeat_end() {
        let mut lexer = Lexer::new("C D </repeat>");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::EndOperator("repeat".to_string()),
            ]
        );
    }

    #[test]
    fn test_repeat_both() {
        let mut lexer = Lexer::new("<repeat> C D </repeat>");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::StartOperator("repeat".to_string()),
                &Token::Whitespace,
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::EndOperator("repeat".to_string()),
            ]
        );
    }

    #[test]
    fn test_first_ending() {
        let mut lexer = Lexer::new("<end:1> C D </repeat>");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::StartOperator("end:1".to_string()),
                &Token::Whitespace,
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::EndOperator("repeat".to_string()),
            ]
        );
    }

    #[test]
    fn test_second_ending() {
        let mut lexer = Lexer::new("<end:2> C D </end:2>");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::StartOperator("end:2".to_string()),
                &Token::Whitespace,
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::EndOperator("end:2".to_string()),
            ]
        );
    }

    #[test]
    fn test_comment_skipped() {
        let mut lexer = Lexer::new("C D E @Eb:^");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::NoteE,
                &Token::Whitespace,
            ]
        );
    }

    #[test]
    fn test_comment_with_newline() {
        let mut lexer = Lexer::new("C D E @Eb:^\nF G A");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::NoteE,
                &Token::Whitespace,
                &Token::Newline,
                &Token::NoteF,
                &Token::Whitespace,
                &Token::NoteG,
                &Token::Whitespace,
                &Token::NoteA,
            ]
        );
    }

    #[test]
    fn test_multiple_annotations() {
        let mut lexer = Lexer::new("C D @Eb:^ @Bb:_");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        // Annotations are skipped, but whitespace between them is captured
        assert_eq!(
            token_types,
            vec![
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::Whitespace, // space between the two annotations
            ]
        );
    }

    #[test]
    fn test_invalid_annotation_missing_modifier() {
        let mut lexer = Lexer::new("C D E @Eb:");
        let result = lexer.tokenize();
        assert!(result.is_err());
        let err = result.unwrap_err();
        match err {
            GenError::ParseError { message, .. } => {
                assert!(message.contains("Invalid annotation"));
            }
            _ => panic!("Expected ParseError"),
        }
    }

    #[test]
    fn test_invalid_annotation_wrong_format() {
        let mut lexer = Lexer::new("C D E @foo");
        let result = lexer.tokenize();
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_annotation_missing_colon() {
        let mut lexer = Lexer::new("C D E @Eb^");
        let result = lexer.tokenize();
        assert!(result.is_err());
    }

    #[test]
    fn test_part_definition() {
        let mut lexer = Lexer::new("@part:trumpet C D E");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::PartDef {
                    instrument: "trumpet".to_string(),
                    staff: None,
                },
                &Token::Whitespace,
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::NoteE,
            ]
        );
    }

    #[test]
    fn test_part_definition_with_staff() {
        let mut lexer = Lexer::new("@part:piano:treble C D E");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::PartDef {
                    instrument: "piano".to_string(),
                    staff: Some("treble".to_string()),
                },
                &Token::Whitespace,
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::NoteE,
            ]
        );
    }

    #[test]
    fn test_part_definition_bass_staff() {
        let mut lexer = Lexer::new("@part:piano:bass _C _G _E _C");
        let tokens = lexer.tokenize().unwrap();
        assert!(matches!(
            &tokens[0].token,
            Token::PartDef { instrument, staff } if instrument == "piano" && staff == &Some("bass".to_string())
        ));
    }

    #[test]
    fn test_invalid_staff_name() {
        let mut lexer = Lexer::new("@part:piano:alto C D E");
        let result = lexer.tokenize();
        assert!(result.is_err());
        let err = result.unwrap_err();
        match err {
            GenError::ParseError { message, .. } => {
                assert!(message.contains("Invalid staff"));
            }
            _ => panic!("Expected ParseError"),
        }
    }

    #[test]
    fn test_empty_staff_name() {
        let mut lexer = Lexer::new("@part:piano: C D E");
        let result = lexer.tokenize();
        assert!(result.is_err());
        let err = result.unwrap_err();
        match err {
            GenError::ParseError { message, .. } => {
                assert!(message.contains("Staff qualifier missing"));
            }
            _ => panic!("Expected ParseError"),
        }
    }

    #[test]
    fn test_multi_part_score() {
        // Multi-part scores use blank lines to separate measure blocks (no more \\ markers)
        let mut lexer = Lexer::new("@part:trumpet C D\n@part:trombone E F\n\nG A\nB C");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::PartDef {
                    instrument: "trumpet".to_string(),
                    staff: None,
                },
                &Token::Whitespace,
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Newline,
                &Token::PartDef {
                    instrument: "trombone".to_string(),
                    staff: None,
                },
                &Token::Whitespace,
                &Token::NoteE,
                &Token::Whitespace,
                &Token::NoteF,
                &Token::Newline,
                &Token::Newline,
                &Token::NoteG,
                &Token::Whitespace,
                &Token::NoteA,
                &Token::Newline,
                &Token::NoteB,
                &Token::Whitespace,
                &Token::NoteC,
            ]
        );
    }

    #[test]
    fn test_invalid_single_backslash() {
        // Single backslash is only valid for dynamics
        let mut lexer = Lexer::new("\\ C D");
        let result = lexer.tokenize();
        assert!(result.is_err());
        let err = result.unwrap_err();
        match err {
            GenError::ParseError { message, .. } => {
                assert!(message.contains("Single backslash"));
            }
            _ => panic!("Expected ParseError"),
        }
    }

    #[test]
    fn test_invalid_empty_part() {
        let mut lexer = Lexer::new("@part: C D");
        let result = lexer.tokenize();
        assert!(result.is_err());
        let err = result.unwrap_err();
        match err {
            GenError::ParseError { message, .. } => {
                assert!(message.contains("requires an instrument name"));
            }
            _ => panic!("Expected ParseError"),
        }
    }

    #[test]
    fn test_voice_continue() {
        let mut lexer = Lexer::new("&& C D E");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::VoiceContinue,
                &Token::Whitespace,
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::NoteE,
            ]
        );
    }

    #[test]
    fn test_voice_continue_multiline() {
        let mut lexer = Lexer::new("Cp Cp\n&& G/ G/ G/ G/");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::NoteC,
                &Token::SmallP,
                &Token::Whitespace,
                &Token::NoteC,
                &Token::SmallP,
                &Token::Newline,
                &Token::VoiceContinue,
                &Token::Whitespace,
                &Token::NoteG,
                &Token::Slash,
                &Token::Whitespace,
                &Token::NoteG,
                &Token::Slash,
                &Token::Whitespace,
                &Token::NoteG,
                &Token::Slash,
                &Token::Whitespace,
                &Token::NoteG,
                &Token::Slash,
            ]
        );
    }

    #[test]
    fn test_invalid_single_ampersand() {
        let mut lexer = Lexer::new("& C D");
        let result = lexer.tokenize();
        assert!(result.is_err());
        let err = result.unwrap_err();
        match err {
            GenError::ParseError { message, .. } => {
                assert!(message.contains("Single '&' is not valid"));
            }
            _ => panic!("Expected ParseError"),
        }
    }

    #[test]
    fn test_tempo_annotation() {
        // @tempo: annotations should be skipped by lexer (parsed by parser)
        let mut lexer = Lexer::new("@tempo:140 C D E");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        // @tempo:140 is skipped, only whitespace and notes remain
        assert_eq!(
            token_types,
            vec![
                &Token::Whitespace,
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::NoteE,
            ]
        );
    }

    #[test]
    fn test_time_annotation() {
        // @time: annotations should be skipped by lexer (parsed by parser)
        let mut lexer = Lexer::new("@time:3/4 C D E");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        // @time:3/4 is skipped, only whitespace and notes remain
        assert_eq!(
            token_types,
            vec![
                &Token::Whitespace,
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::NoteE,
            ]
        );
    }

    #[test]
    fn test_invalid_empty_tempo() {
        let mut lexer = Lexer::new("@tempo: C D");
        let result = lexer.tokenize();
        assert!(result.is_err());
        let err = result.unwrap_err();
        match err {
            GenError::ParseError { message, .. } => {
                assert!(message.contains("requires a tempo value"));
            }
            _ => panic!("Expected ParseError"),
        }
    }

    #[test]
    fn test_invalid_empty_time() {
        let mut lexer = Lexer::new("@time: C D");
        let result = lexer.tokenize();
        assert!(result.is_err());
        let err = result.unwrap_err();
        match err {
            GenError::ParseError { message, .. } => {
                assert!(message.contains("requires a time signature"));
            }
            _ => panic!("Expected ParseError"),
        }
    }

    #[test]
    fn test_dynamic_marking() {
        // Dynamics come BEFORE the note with backslash prefix (prefix notation)
        let mut lexer = Lexer::new("\\mf C \\pp D \\ff E");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::Dynamic("mf".to_string()),
                &Token::Whitespace,
                &Token::NoteC,
                &Token::Whitespace,
                &Token::Dynamic("pp".to_string()),
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::Dynamic("ff".to_string()),
                &Token::Whitespace,
                &Token::NoteE,
            ]
        );
    }

    #[test]
    fn test_dynamic_with_rhythm() {
        // Dynamics before notes with rhythm modifiers
        let mut lexer = Lexer::new("\\mf Cp \\ff G/");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::Dynamic("mf".to_string()),
                &Token::Whitespace,
                &Token::NoteC,
                &Token::SmallP,
                &Token::Whitespace,
                &Token::Dynamic("ff".to_string()),
                &Token::Whitespace,
                &Token::NoteG,
                &Token::Slash,
            ]
        );
    }

    #[test]
    fn test_invalid_dynamic() {
        let mut lexer = Lexer::new("\\ffff C");
        let result = lexer.tokenize();
        assert!(result.is_err());
        let err = result.unwrap_err();
        match err {
            GenError::ParseError { message, .. } => {
                assert!(message.contains("Invalid dynamic marking"));
            }
            _ => panic!("Expected ParseError"),
        }
    }

    #[test]
    fn test_invalid_empty_dynamic() {
        // Single backslash without dynamic letters
        let mut lexer = Lexer::new("\\ C");
        let result = lexer.tokenize();
        assert!(result.is_err());
        let err = result.unwrap_err();
        match err {
            GenError::ParseError { message, .. } => {
                assert!(message.contains("Single backslash"));
            }
            _ => panic!("Expected ParseError"),
        }
    }

    #[test]
    fn test_articulation_staccato() {
        let mut lexer = Lexer::new("C.");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(token_types, vec![&Token::NoteC, &Token::Dot]);
    }

    #[test]
    fn test_articulation_accent() {
        let mut lexer = Lexer::new("C!");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(token_types, vec![&Token::NoteC, &Token::Exclamation]);
    }

    #[test]
    fn test_articulation_tenuto() {
        let mut lexer = Lexer::new("C-");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(token_types, vec![&Token::NoteC, &Token::Hyphen]);
    }

    #[test]
    fn test_articulation_marcato() {
        let mut lexer = Lexer::new("C`");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(token_types, vec![&Token::NoteC, &Token::Backtick]);
    }

    #[test]
    fn test_articulation_stacked() {
        let mut lexer = Lexer::new("C!.");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![&Token::NoteC, &Token::Exclamation, &Token::Dot]
        );
    }

    #[test]
    fn test_articulation_with_rhythm() {
        let mut lexer = Lexer::new("C/.");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![&Token::NoteC, &Token::Slash, &Token::Dot]
        );
    }

    #[test]
    fn test_tie_new_syntax() {
        let mut lexer = Lexer::new("C+D");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![&Token::NoteC, &Token::Plus, &Token::NoteD]
        );
    }

    #[test]
    fn test_attack_dynamic() {
        // Attack dynamics use backslash + colon syntax (e.g., \sfz:C)
        let mut lexer = Lexer::new("\\sfz:C");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::AttackDynamic("sfz".to_string()),
                &Token::NoteC,
            ]
        );
    }

    #[test]
    fn test_attack_dynamic_fp() {
        let mut lexer = Lexer::new("\\fp:E D C");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::AttackDynamic("fp".to_string()),
                &Token::NoteE,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::NoteC,
            ]
        );
    }

    #[test]
    fn test_attack_dynamic_multiple() {
        let mut lexer = Lexer::new("\\sfz:C D \\fp:E F");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::AttackDynamic("sfz".to_string()),
                &Token::NoteC,
                &Token::Whitespace,
                &Token::NoteD,
                &Token::Whitespace,
                &Token::AttackDynamic("fp".to_string()),
                &Token::NoteE,
                &Token::Whitespace,
                &Token::NoteF,
            ]
        );
    }

    #[test]
    fn test_regular_vs_attack_dynamic() {
        // \mf without colon = regular (persistent) dynamic
        // \sfz: with colon = attack (single-note) dynamic
        let mut lexer = Lexer::new("\\mf C \\sfz:D");
        let tokens = lexer.tokenize().unwrap();
        let token_types: Vec<_> = tokens.iter().map(|t| &t.token).collect();
        assert_eq!(
            token_types,
            vec![
                &Token::Dynamic("mf".to_string()),
                &Token::Whitespace,
                &Token::NoteC,
                &Token::Whitespace,
                &Token::AttackDynamic("sfz".to_string()),
                &Token::NoteD,
            ]
        );
    }
}
