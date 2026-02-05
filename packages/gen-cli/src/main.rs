//! Gen CLI - Command line tools for Gen music notation
//!
//! This CLI provides utilities for working with Gen files:
//! - `import`: Convert MusicXML files to Gen format
//! - `compile`: Compile Gen files to MusicXML (forwards to gen-compiler)
//!
//! # Examples
//!
//! Import a MusicXML file:
//! ```bash
//! gen-cli import score.musicxml -o score.gen
//! gen-cli import score.xml  # outputs to stdout
//! ```
//!
//! Compile a Gen file:
//! ```bash
//! gen-cli compile score.gen -o score.musicxml
//! ```

mod gen_generator;
mod musicxml_parser;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::fs::File;
use std::io::{self, BufReader, Cursor, Read, Write};
use std::path::PathBuf;
use zip::ZipArchive;

#[derive(Parser)]
#[command(name = "gen-cli")]
#[command(author, version, about = "CLI tools for Gen music notation", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Import a MusicXML file and convert it to Gen format
    ///
    /// Supports both uncompressed (.xml, .musicxml) and compressed (.mxl) formats
    Import {
        /// Input MusicXML file - supports .xml, .musicxml, or .mxl (use - for stdin)
        input: PathBuf,

        /// Output Gen file (defaults to stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Instrument the MusicXML is written for (to reverse transpose to concert pitch)
        /// Options: alto-sax, tenor-sax, soprano-sax, bari-sax, trumpet, clarinet, french-horn
        #[arg(short, long)]
        instrument: Option<String>,
    },

    /// Compile a Gen file to MusicXML
    Compile {
        /// Input Gen file (use - for stdin)
        input: PathBuf,

        /// Output MusicXML file (defaults to stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Skip semantic validation
        #[arg(long)]
        no_validate: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Import { input, output, instrument } => {
            import_musicxml(&input, output.as_deref(), instrument.as_deref())?;
        }
        Commands::Compile {
            input,
            output,
            no_validate,
        } => {
            compile_gen(&input, output.as_deref(), no_validate)?;
        }
    }

    Ok(())
}

/// Import a MusicXML file and convert to Gen format
fn import_musicxml(input: &PathBuf, output: Option<&std::path::Path>, instrument: Option<&str>) -> Result<()> {
    // Check if this is a compressed MusicXML file (.mxl)
    let is_compressed = input
        .extension()
        .map(|ext| ext.eq_ignore_ascii_case("mxl"))
        .unwrap_or(false);

    // Parse MusicXML (handling compressed vs uncompressed)
    let mut score = if is_compressed && input.to_string_lossy() != "-" {
        // Handle compressed MusicXML (.mxl)
        let xml_content = extract_musicxml_from_mxl(input)
            .with_context(|| format!("Failed to extract MusicXML from {}", input.display()))?;
        let cursor = Cursor::new(xml_content);
        musicxml_parser::parse_musicxml(cursor)
            .with_context(|| "Failed to parse MusicXML from compressed archive")?
    } else {
        // Handle uncompressed MusicXML or stdin
        let reader: Box<dyn io::BufRead> = if input.to_string_lossy() == "-" {
            Box::new(BufReader::new(io::stdin()))
        } else {
            let file = File::open(input)
                .with_context(|| format!("Failed to open input file: {}", input.display()))?;
            Box::new(BufReader::new(file))
        };
        musicxml_parser::parse_musicxml(reader)
            .with_context(|| "Failed to parse MusicXML")?
    };

    // Transpose from written pitch to concert pitch if instrument specified
    if let Some(inst_name) = instrument {
        let semitones = get_transposition_to_concert(inst_name)?;
        if semitones != 0 {
            transpose_score(&mut score, semitones);
        }
    }

    // Generate Gen syntax
    let gen_source = gen_generator::generate_gen(&score);

    // Write output
    match output {
        Some(path) => {
            let mut file = File::create(path)
                .with_context(|| format!("Failed to create output file: {}", path.display()))?;
            file.write_all(gen_source.as_bytes())?;
            eprintln!("Wrote Gen output to {}", path.display());
        }
        None => {
            print!("{}", gen_source);
        }
    }

    Ok(())
}

/// Extract MusicXML content from a compressed .mxl file
///
/// .mxl files are ZIP archives containing:
/// - META-INF/container.xml (points to the main MusicXML file)
/// - One or more .xml files (the actual MusicXML content)
///
/// This function tries multiple strategies:
/// 1. Look for META-INF/container.xml and follow the rootfile reference
/// 2. Look for any .xml file that's not in META-INF
fn extract_musicxml_from_mxl(path: &PathBuf) -> Result<Vec<u8>> {
    let file = File::open(path)
        .with_context(|| format!("Failed to open .mxl file: {}", path.display()))?;
    let mut archive = ZipArchive::new(file)
        .with_context(|| "Failed to read .mxl as ZIP archive")?;

    // Strategy 1: Try to find and parse container.xml
    if let Ok(rootfile_path) = find_rootfile_from_container(&mut archive) {
        if let Ok(mut xml_file) = archive.by_name(&rootfile_path) {
            let mut content = Vec::new();
            xml_file.read_to_end(&mut content)?;
            return Ok(content);
        }
    }

    // Strategy 2: Find any .xml file not in META-INF
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let name = file.name().to_string();

        // Skip META-INF files and look for .xml files
        if !name.starts_with("META-INF") && name.ends_with(".xml") {
            let mut content = Vec::new();
            file.read_to_end(&mut content)?;
            return Ok(content);
        }
    }

    anyhow::bail!("No MusicXML file found in .mxl archive")
}

/// Parse container.xml to find the rootfile path
fn find_rootfile_from_container<R: Read + std::io::Seek>(archive: &mut ZipArchive<R>) -> Result<String> {
    let mut container = archive.by_name("META-INF/container.xml")
        .with_context(|| "No META-INF/container.xml found")?;

    let mut content = String::new();
    container.read_to_string(&mut content)?;

    // Simple parsing: look for rootfile full-path attribute
    // Format: <rootfile full-path="score.xml" .../>
    for line in content.lines() {
        if line.contains("rootfile") && line.contains("full-path") {
            // Extract the full-path value
            if let Some(start) = line.find("full-path=\"") {
                let rest = &line[start + 11..];
                if let Some(end) = rest.find('"') {
                    return Ok(rest[..end].to_string());
                }
            }
            // Also try single quotes
            if let Some(start) = line.find("full-path='") {
                let rest = &line[start + 11..];
                if let Some(end) = rest.find('\'') {
                    return Ok(rest[..end].to_string());
                }
            }
        }
    }

    anyhow::bail!("Could not find rootfile path in container.xml")
}

/// Compile a Gen file to MusicXML
fn compile_gen(input: &PathBuf, output: Option<&std::path::Path>, no_validate: bool) -> Result<()> {
    // Read input
    let source = if input.to_string_lossy() == "-" {
        let mut buffer = String::new();
        io::stdin().read_to_string(&mut buffer)?;
        buffer
    } else {
        std::fs::read_to_string(input)
            .with_context(|| format!("Failed to read input file: {}", input.display()))?
    };

    // Compile
    let result = if no_validate {
        gen::compile_unchecked(&source)
    } else {
        gen::compile(&source)
    };

    let musicxml = result.with_context(|| "Failed to compile Gen source")?;

    // Write output
    match output {
        Some(path) => {
            let mut file = File::create(path)
                .with_context(|| format!("Failed to create output file: {}", path.display()))?;
            file.write_all(musicxml.as_bytes())?;
            eprintln!("Wrote MusicXML output to {}", path.display());
        }
        None => {
            print!("{}", musicxml);
        }
    }

    Ok(())
}

/// Get the transposition semitones for converting FROM written pitch TO concert pitch
/// Uses Instrument::transposition() which returns the offset to apply to written pitch
fn get_transposition_to_concert(instrument: &str) -> Result<i8> {
    // Handle "concert" as a special case (not a real instrument)
    if instrument.to_lowercase() == "concert" {
        return Ok(0);
    }

    gen::Instrument::from_str(instrument)
        .map(|inst| inst.transposition())
        .ok_or_else(|| anyhow::anyhow!(
            "Unknown instrument: {}. Options: alto-sax, tenor-sax, soprano-sax, bari-sax, trumpet, clarinet, french-horn, concert, flute, piano, violin, etc.",
            instrument
        ))
}

/// Transpose all notes in a score by the given number of semitones
fn transpose_score(score: &mut gen::Score, semitones: i8) {
    // Use Transposition from gen-compiler for proper fifths calculation
    let trans = gen::Transposition::from_semitones(semitones);

    // Transpose key signature in metadata
    score.metadata.key_signature.fifths = wrap_fifths(score.metadata.key_signature.fifths + trans.fifths);

    // Transpose single-part measures
    for measure in &mut score.measures {
        transpose_measure(measure, semitones, trans.fifths);
    }

    // Transpose multi-part measures
    for part in &mut score.parts {
        for measure in &mut part.measures {
            transpose_measure(measure, semitones, trans.fifths);
        }
    }
}

/// Wrap fifths value to stay within -7 to +7 range
fn wrap_fifths(fifths: i8) -> i8 {
    if fifths > 7 {
        fifths - 12
    } else if fifths < -7 {
        fifths + 12
    } else {
        fifths
    }
}

fn transpose_measure(measure: &mut gen::Measure, semitones: i8, fifths_change: i8) {
    // Transpose any key change annotation in this measure
    if let Some(ref mut key_change) = measure.key_change {
        key_change.fifths = wrap_fifths(key_change.fifths + fifths_change);
    }

    for element in &mut measure.elements {
        transpose_element(element, semitones);
    }
    for voice in &mut measure.voices {
        for element in voice {
            transpose_element(element, semitones);
        }
    }
}

fn transpose_element(element: &mut gen::Element, semitones: i8) {
    match element {
        gen::Element::Note(note) => {
            *note = note.transpose(semitones);
        }
        gen::Element::Chord { notes, .. } => {
            for note in notes {
                *note = note.transpose(semitones);
            }
        }
        gen::Element::Rest { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wrap_fifths_positive_overflow() {
        // 8 should wrap to -4 (8 - 12 = -4)
        assert_eq!(wrap_fifths(8), -4);
        // 9 should wrap to -3
        assert_eq!(wrap_fifths(9), -3);
        // 12 should wrap to 0
        assert_eq!(wrap_fifths(12), 0);
    }

    #[test]
    fn test_wrap_fifths_negative_overflow() {
        // -8 should wrap to 4 (-8 + 12 = 4)
        assert_eq!(wrap_fifths(-8), 4);
        // -9 should wrap to 3
        assert_eq!(wrap_fifths(-9), 3);
        // -12 should wrap to 0
        assert_eq!(wrap_fifths(-12), 0);
    }

    #[test]
    fn test_wrap_fifths_no_change() {
        // Values in range should not change
        assert_eq!(wrap_fifths(0), 0);
        assert_eq!(wrap_fifths(7), 7);
        assert_eq!(wrap_fifths(-7), -7);
        assert_eq!(wrap_fifths(3), 3);
        assert_eq!(wrap_fifths(-3), -3);
    }

    #[test]
    fn test_get_transposition_concert() {
        // Concert pitch should return 0 (no transposition)
        assert_eq!(get_transposition_to_concert("concert").unwrap(), 0);
        assert_eq!(get_transposition_to_concert("Concert").unwrap(), 0);
    }

    #[test]
    fn test_get_transposition_alto_sax() {
        // Alto sax is in Eb, transposition should be +9 semitones (major 6th up)
        // Written C sounds as Eb, so to get concert pitch we add 9
        let result = get_transposition_to_concert("alto-sax");
        assert!(result.is_ok());
    }

    #[test]
    fn test_get_transposition_trumpet() {
        // Trumpet is in Bb, transposition should be +2 semitones (major 2nd up)
        let result = get_transposition_to_concert("trumpet");
        assert!(result.is_ok());
    }

    #[test]
    fn test_get_transposition_clarinet() {
        // Clarinet is in Bb
        let result = get_transposition_to_concert("clarinet");
        assert!(result.is_ok());
    }

    #[test]
    fn test_get_transposition_unknown() {
        // Unknown instrument should error
        let result = get_transposition_to_concert("kazoo");
        assert!(result.is_err());
    }

    #[test]
    fn test_get_transposition_flute() {
        // Flute is concert pitch (no transposition)
        let result = get_transposition_to_concert("flute");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 0);
    }

    #[test]
    fn test_get_transposition_piano() {
        // Piano is concert pitch
        let result = get_transposition_to_concert("piano");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 0);
    }

    #[test]
    fn test_transpose_element_note() {
        let mut element = gen::Element::Note(gen::Note {
            name: gen::NoteName::C,
            accidental: gen::Accidental::Natural,
            octave: gen::Octave::Middle,
            duration: gen::Duration::Quarter,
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
            dynamic: gen::DynamicMarking::None,
            attack_dynamic: gen::DynamicMarking::None,
            articulations: Vec::new(),
            ornaments: Vec::new(),
            source_span: None,
        });

        transpose_element(&mut element, 2); // Up a whole step

        if let gen::Element::Note(note) = element {
            assert_eq!(note.name, gen::NoteName::D);
        } else {
            panic!("Expected a note");
        }
    }

    #[test]
    fn test_transpose_element_chord() {
        let mut element = gen::Element::Chord {
            notes: vec![
                gen::Note {
                    name: gen::NoteName::C,
                    accidental: gen::Accidental::Natural,
                    octave: gen::Octave::Middle,
                    duration: gen::Duration::Quarter,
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
                    dynamic: gen::DynamicMarking::None,
                    attack_dynamic: gen::DynamicMarking::None,
                    articulations: Vec::new(),
                    ornaments: Vec::new(),
                    source_span: None,
                },
                gen::Note {
                    name: gen::NoteName::E,
                    accidental: gen::Accidental::Natural,
                    octave: gen::Octave::Middle,
                    duration: gen::Duration::Quarter,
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
                    dynamic: gen::DynamicMarking::None,
                    attack_dynamic: gen::DynamicMarking::None,
                    articulations: Vec::new(),
                    ornaments: Vec::new(),
                    source_span: None,
                },
            ],
            duration: gen::Duration::Quarter,
            dotted: false,
            tuplet: None,
            chord_annotation: None,
            slur_start: false,
            slur_stop: false,
            pedal_start: false,
            pedal_stop: false,
            ottava_start: None,
            ottava_stop: false,
            dynamic: gen::DynamicMarking::None,
            attack_dynamic: gen::DynamicMarking::None,
            articulations: Vec::new(),
            ornaments: Vec::new(),
            source_span: None,
        };

        transpose_element(&mut element, 2); // Up a whole step

        if let gen::Element::Chord { notes, .. } = element {
            assert_eq!(notes[0].name, gen::NoteName::D);
            assert_eq!(notes[1].name, gen::NoteName::F);
        } else {
            panic!("Expected a chord");
        }
    }

    #[test]
    fn test_transpose_element_rest() {
        let mut element = gen::Element::Rest {
            duration: gen::Duration::Quarter,
            dotted: false,
            tuplet: None,
            chord: None,
            dynamic: gen::DynamicMarking::None,
            attack_dynamic: gen::DynamicMarking::None,
            source_span: None,
        };

        // Transposing a rest should do nothing
        transpose_element(&mut element, 2);

        if let gen::Element::Rest { duration, .. } = element {
            assert_eq!(duration, gen::Duration::Quarter);
        } else {
            panic!("Expected a rest");
        }
    }
}
