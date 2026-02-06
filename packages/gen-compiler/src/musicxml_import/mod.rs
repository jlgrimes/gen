//! MusicXML to Gen converter module
//!
//! Converts MusicXML files (.xml, .musicxml, .mxl) to Gen notation.
//!
//! ## Features
//! - Single-part and multi-part scores
//! - Notes, rests, chords
//! - Ties and slurs
//! - Key signatures and time signatures
//! - Tempo markings
//! - Repeats and endings
//! - Tuplets
//! - Dynamics
//! - Multiple voices

mod parser;
mod gen_generator;

pub use parser::parse_musicxml;
pub use gen_generator::generate_gen;

use crate::{Score, Instrument, Transposition};
use std::io::{Cursor, Read, Seek};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MusicXmlError {
    #[error("XML parsing error: {0}")]
    XmlParseError(String),
    #[error("No MusicXML file found in .mxl archive")]
    NoMusicXmlInArchive,
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
    #[error("ZIP error: {0}")]
    ZipError(String),
}

/// Options for converting MusicXML to Gen
#[derive(Default, Clone)]
pub struct MusicXmlConvertOptions {
    /// Instrument the MusicXML is written for (to reverse transpose to concert pitch)
    /// Options: alto-sax, tenor-sax, soprano-sax, bari-sax, trumpet, clarinet, french-horn
    pub instrument: Option<String>,
    /// Default title to use if none found in the MusicXML
    pub default_title: Option<String>,
}

/// Convert MusicXML data to Gen source code
pub fn convert_musicxml_to_gen(data: &[u8]) -> Result<String, MusicXmlError> {
    convert_musicxml_to_gen_with_options(data, &MusicXmlConvertOptions::default())
}

/// Convert MusicXML data to Gen source code with options
pub fn convert_musicxml_to_gen_with_options(
    data: &[u8],
    options: &MusicXmlConvertOptions,
) -> Result<String, MusicXmlError> {
    // Try to detect if this is a compressed MXL file (ZIP format)
    let is_mxl = data.len() >= 4 && &data[0..4] == b"PK\x03\x04";

    let mut score = if is_mxl {
        // Handle compressed MusicXML (.mxl)
        let xml_content = extract_musicxml_from_mxl(data)?;
        let cursor = Cursor::new(xml_content);
        parse_musicxml(cursor).map_err(|e| MusicXmlError::XmlParseError(e.to_string()))?
    } else {
        // Handle uncompressed MusicXML
        let cursor = Cursor::new(data);
        parse_musicxml(cursor).map_err(|e| MusicXmlError::XmlParseError(e.to_string()))?
    };

    // Set default title if none found and one was provided
    if score.metadata.title.is_none() {
        score.metadata.title = options.default_title.clone();
    }

    // Transpose from written pitch to concert pitch if instrument specified
    if let Some(ref inst_name) = options.instrument {
        if let Some(semitones) = get_transposition_to_concert(inst_name) {
            if semitones != 0 {
                transpose_score(&mut score, semitones);
            }
        }
    }

    // Generate Gen syntax
    let gen_source = generate_gen(&score);

    Ok(gen_source)
}

/// Extract MusicXML content from a compressed .mxl file (ZIP format)
fn extract_musicxml_from_mxl(data: &[u8]) -> Result<Vec<u8>, MusicXmlError> {
    let cursor = Cursor::new(data);
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|e| MusicXmlError::ZipError(e.to_string()))?;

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
        let mut file = archive.by_index(i)
            .map_err(|e| MusicXmlError::ZipError(e.to_string()))?;
        let name = file.name().to_string();

        // Skip META-INF files and look for .xml files
        if !name.starts_with("META-INF") && name.ends_with(".xml") {
            let mut content = Vec::new();
            file.read_to_end(&mut content)?;
            return Ok(content);
        }
    }

    Err(MusicXmlError::NoMusicXmlInArchive)
}

/// Parse container.xml to find the rootfile path
fn find_rootfile_from_container<R: Read + Seek>(archive: &mut zip::ZipArchive<R>) -> Result<String, MusicXmlError> {
    let mut container = archive.by_name("META-INF/container.xml")
        .map_err(|e| MusicXmlError::ZipError(e.to_string()))?;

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

    Err(MusicXmlError::ZipError("Could not find rootfile path in container.xml".to_string()))
}

/// Get the transposition semitones for converting FROM written pitch TO concert pitch
fn get_transposition_to_concert(instrument: &str) -> Option<i8> {
    // Handle "concert" as a special case (not a real instrument)
    if instrument.to_lowercase() == "concert" {
        return Some(0);
    }

    Instrument::from_str(instrument)
        .map(|inst| inst.transposition())
}

/// Transpose all notes in a score by the given number of semitones
fn transpose_score(score: &mut Score, semitones: i8) {
    let trans = Transposition::from_semitones(semitones);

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

fn transpose_measure(measure: &mut crate::Measure, semitones: i8, fifths_change: i8) {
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

fn transpose_element(element: &mut crate::Element, semitones: i8) {
    match element {
        crate::Element::Note(note) => {
            *note = note.transpose(semitones);
        }
        crate::Element::Chord { notes, .. } => {
            for note in notes {
                *note = note.transpose(semitones);
            }
        }
        crate::Element::Rest { .. } => {}
    }
}
