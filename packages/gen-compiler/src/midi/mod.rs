//! MIDI to Gen converter module
//!
//! Converts Standard MIDI Files (.mid, .midi) to Gen notation.
//!
//! ## Features
//! - Multi-track MIDI → Gen `@part:instrument` syntax
//! - Auto-detect instruments from MIDI program change events
//! - Pitch range analysis fallback for unknown instruments
//! - Polyphonic content with Gen's `&&` voice syntax and `()` chord syntax
//! - Piano mode: all tracks on single piano with treble/bass clef split

mod parser;
mod quantizer;
mod voice_separator;
mod gen_generator;

pub use gen_generator::{convert_midi_to_gen, convert_midi_to_gen_with_options, MidiConvertOptions};
pub use parser::MidiError;
