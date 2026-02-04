//! MIDI to Gen converter module
//!
//! Converts Standard MIDI Files (.mid, .midi) to Gen notation.
//!
//! ## Features
//! - Multi-track MIDI → Gen `@part:instrument` syntax
//! - Auto-detect instruments from MIDI program change events
//! - Pitch range analysis fallback for unknown instruments
//! - Polyphonic content with Gen's `&&` voice syntax and `()` chord syntax

mod parser;
mod quantizer;
mod voice_separator;
mod gen_generator;

pub use gen_generator::convert_midi_to_gen;
pub use parser::MidiError;
