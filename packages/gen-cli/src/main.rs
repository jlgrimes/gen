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
use std::io::{self, BufReader, Read, Write};
use std::path::PathBuf;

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
    Import {
        /// Input MusicXML file (use - for stdin)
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
    // Read input
    let reader: Box<dyn io::BufRead> = if input.to_string_lossy() == "-" {
        Box::new(BufReader::new(io::stdin()))
    } else {
        let file = File::open(input)
            .with_context(|| format!("Failed to open input file: {}", input.display()))?;
        Box::new(BufReader::new(file))
    };

    // Parse MusicXML
    let mut score = musicxml_parser::parse_musicxml(reader)
        .with_context(|| "Failed to parse MusicXML")?;

    // Reverse transpose if instrument specified
    if let Some(inst_name) = instrument {
        let semitones = get_reverse_transposition(inst_name)?;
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

/// Get the reverse transposition semitones for an instrument
/// This converts FROM written pitch TO concert pitch
fn get_reverse_transposition(instrument: &str) -> Result<i8> {
    // These are the REVERSE of the instrument transposition
    // i.e., what we need to ADD to written pitch to get concert pitch
    match instrument.to_lowercase().replace('-', "_").as_str() {
        // Bb instruments: written C sounds Bb, so add +2 to get concert
        "trumpet" | "clarinet" | "soprano_sax" | "sopranosax" => Ok(2),
        "tenor_sax" | "tenorsax" => Ok(14), // Bb + octave

        // Eb instruments: written C sounds Eb, so add -3 to get concert
        "alto_sax" | "altosax" => Ok(-3),
        "bari_sax" | "barisax" | "baritone_sax" => Ok(-3 - 12), // Eb + octave down

        // F instruments: written C sounds F, so add -7 to get concert
        "french_horn" | "frenchhorn" | "horn" => Ok(-7),

        // Concert pitch instruments
        "concert" | "piano" | "flute" | "violin" => Ok(0),

        _ => Err(anyhow::anyhow!(
            "Unknown instrument: {}. Options: alto-sax, tenor-sax, soprano-sax, bari-sax, trumpet, clarinet, french-horn, concert",
            instrument
        )),
    }
}

/// Transpose all notes in a score by the given number of semitones
fn transpose_score(score: &mut gen::Score, semitones: i8) {
    // Transpose single-part measures
    for measure in &mut score.measures {
        transpose_measure(measure, semitones);
    }

    // Transpose multi-part measures
    for part in &mut score.parts {
        for measure in &mut part.measures {
            transpose_measure(measure, semitones);
        }
    }
}

fn transpose_measure(measure: &mut gen::Measure, semitones: i8) {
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
