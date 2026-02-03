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
