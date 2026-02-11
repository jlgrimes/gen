use serde::Serialize;
use std::collections::HashMap;
use tauri::command;

#[derive(Serialize)]
struct CompileError {
    message: String,
    line: Option<usize>,
    column: Option<usize>,
}

#[derive(Serialize)]
#[serde(tag = "status")]
enum CompileResult {
    #[serde(rename = "success")]
    Success {
        xml: String,
        #[serde(rename = "lineToMeasure")]
        line_to_measure: HashMap<usize, usize>,
    },
    #[serde(rename = "error")]
    Error { error: CompileError },
}

#[command]
fn compile_gen(source: &str, display_pitch: Option<&str>) -> CompileResult {
    let dp = display_pitch.unwrap_or("concert");
    // Parse first to get line_to_measure mapping
    match gen::parse(source) {
        Ok(score) => {
            let line_to_measure = score.line_to_measure.clone();
            match gen::compile_with_display_pitch(source, dp) {
                Ok(xml) => CompileResult::Success { xml, line_to_measure },
                Err(e) => CompileResult::Error {
                    error: error_to_compile_error(e),
                },
            }
        }
        Err(e) => CompileResult::Error {
            error: error_to_compile_error(e),
        },
    }
}

#[command]
fn compile_gen_unchecked(source: &str) -> CompileResult {
    // Parse first to get line_to_measure mapping
    match gen::parse(source) {
        Ok(score) => {
            let line_to_measure = score.line_to_measure.clone();
            match gen::compile_unchecked(source) {
                Ok(xml) => CompileResult::Success { xml, line_to_measure },
                Err(e) => CompileResult::Error {
                    error: error_to_compile_error(e),
                },
            }
        }
        Err(e) => CompileResult::Error {
            error: error_to_compile_error(e),
        },
    }
}

#[command]
fn compile_gen_with_options(source: &str, clef: &str, octave_shift: i8, transpose_key: Option<&str>) -> CompileResult {
    let transposition = transpose_key.and_then(gen::Transposition::for_key);
    // Parse first to get line_to_measure mapping
    match gen::parse(source) {
        Ok(score) => {
            let line_to_measure = score.line_to_measure.clone();
            match gen::compile_with_options(source, clef, octave_shift, transposition) {
                Ok(xml) => CompileResult::Success { xml, line_to_measure },
                Err(e) => CompileResult::Error {
                    error: error_to_compile_error(e),
                },
            }
        }
        Err(e) => CompileResult::Error {
            error: error_to_compile_error(e),
        },
    }
}

#[command]
fn compile_gen_with_mod_points(
    source: &str,
    clef: &str,
    octave_shift: i8,
    instrument_group: Option<&str>,
    transpose_key: Option<&str>,
    additional_transpose: Option<i8>,
) -> CompileResult {
    // Parse first to get line_to_measure mapping
    match gen::parse(source) {
        Ok(score) => {
            let line_to_measure = score.line_to_measure.clone();
            match gen::compile_with_mod_points(source, clef, octave_shift, instrument_group, transpose_key, additional_transpose) {
                Ok(xml) => CompileResult::Success { xml, line_to_measure },
                Err(e) => CompileResult::Error {
                    error: error_to_compile_error(e),
                },
            }
        }
        Err(e) => CompileResult::Error {
            error: error_to_compile_error(e),
        },
    }
}

#[derive(Serialize)]
#[serde(tag = "status")]
enum PlaybackResult {
    #[serde(rename = "success")]
    Success { data: gen::PlaybackData },
    #[serde(rename = "error")]
    Error { error: CompileError },
}

#[command]
fn generate_playback_data(
    source: &str,
    clef: &str,
    octave_shift: i8,
    instrument_group: Option<&str>,
    transpose_key: Option<&str>,
    additional_transpose: Option<i8>,
) -> PlaybackResult {
    match gen::generate_playback_data(source, clef, octave_shift, instrument_group, transpose_key, additional_transpose) {
        Ok(data) => PlaybackResult::Success { data },
        Err(e) => PlaybackResult::Error {
            error: error_to_compile_error(e),
        },
    }
}

fn error_to_compile_error(e: gen::GenError) -> CompileError {
    match e {
        gen::GenError::ParseError { line, column, message } => CompileError {
            message,
            line: Some(line),
            column: Some(column),
        },
        gen::GenError::MetadataError(msg) => CompileError {
            message: msg,
            line: None,
            column: None,
        },
        gen::GenError::SemanticError { measure, message } => CompileError {
            message: format!("Measure {}: {}", measure, message),
            line: None,
            column: None,
        },
    }
}

#[command]
fn open_external_url(url: &str) -> Result<(), String> {
    open::that(url).map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(tag = "status")]
enum MidiConvertResult {
    #[serde(rename = "success")]
    Success { gen_source: String },
    #[serde(rename = "error")]
    Error { error: CompileError },
}

#[command]
fn convert_midi_to_gen(midi_data: Vec<u8>, piano_mode: Option<bool>, filename: Option<String>) -> MidiConvertResult {
    let options = gen::MidiConvertOptions {
        piano_mode: piano_mode.unwrap_or(false),
        default_title: filename.map(|f| {
            // Strip .mid/.midi extension to get clean title
            f.trim_end_matches(".mid")
                .trim_end_matches(".midi")
                .trim_end_matches(".MID")
                .trim_end_matches(".MIDI")
                .to_string()
        }),
    };
    match gen::convert_midi_to_gen_with_options(&midi_data, &options) {
        Ok(gen_source) => MidiConvertResult::Success { gen_source },
        Err(e) => MidiConvertResult::Error {
            error: CompileError {
                message: e.to_string(),
                line: None,
                column: None,
            },
        },
    }
}

#[derive(Serialize)]
#[serde(tag = "status")]
enum MusicXmlConvertResult {
    #[serde(rename = "success")]
    Success { gen_source: String },
    #[serde(rename = "error")]
    Error { error: CompileError },
}

#[command]
fn convert_musicxml_to_gen(musicxml_data: Vec<u8>, instrument: Option<String>, filename: Option<String>) -> MusicXmlConvertResult {
    let options = gen::MusicXmlConvertOptions {
        instrument,
        default_title: filename.map(|f| {
            // Strip .xml/.musicxml/.mxl extension to get clean title
            f.trim_end_matches(".xml")
                .trim_end_matches(".musicxml")
                .trim_end_matches(".mxl")
                .trim_end_matches(".XML")
                .trim_end_matches(".MUSICXML")
                .trim_end_matches(".MXL")
                .to_string()
        }),
    };
    match gen::convert_musicxml_to_gen_with_options(&musicxml_data, &options) {
        Ok(gen_source) => MusicXmlConvertResult::Success { gen_source },
        Err(e) => MusicXmlConvertResult::Error {
            error: CompileError {
                message: e.to_string(),
                line: None,
                column: None,
            },
        },
    }
}

#[derive(Serialize)]
#[serde(tag = "status")]
enum ImageConvertResult {
    #[serde(rename = "success")]
    Success { gen_source: String },
    #[serde(rename = "error")]
    Error { error: CompileError },
}

#[command]
fn convert_image_to_gen(
    image_pages: Vec<Vec<u8>>,
    filename: Option<String>,
) -> ImageConvertResult {
    // Use the first page for OMR recognition
    let image_data = if let Some(first_page) = image_pages.first() {
        first_page
    } else {
        return ImageConvertResult::Error {
            error: CompileError {
                message: "No image data provided".to_string(),
                line: None,
                column: None,
            },
        };
    };

    let options = gen_omr::OmrOptions {
        default_title: filename.map(|f| {
            f.trim_end_matches(".pdf")
                .trim_end_matches(".png")
                .trim_end_matches(".jpg")
                .trim_end_matches(".jpeg")
                .trim_end_matches(".PDF")
                .trim_end_matches(".PNG")
                .trim_end_matches(".JPG")
                .trim_end_matches(".JPEG")
                .to_string()
        }),
    };

    match gen_omr::recognize_with_options(image_data, &options) {
        Ok(gen_source) => ImageConvertResult::Success { gen_source },
        Err(e) => ImageConvertResult::Error {
            error: CompileError {
                message: e.to_string(),
                line: None,
                column: None,
            },
        },
    }
}

#[command]
fn debug_image_omr(image_pages: Vec<Vec<u8>>) -> Result<Vec<u8>, String> {
    let image_data = image_pages
        .first()
        .ok_or_else(|| "No image data provided".to_string())?;
    gen_omr::debug_image(image_data).map_err(|e| e.to_string())
}

#[command]
fn list_instruments() -> Vec<gen::InstrumentInfo> {
    gen::Instrument::all().iter().map(|i| i.to_info()).collect()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            compile_gen,
            compile_gen_unchecked,
            compile_gen_with_options,
            compile_gen_with_mod_points,
            generate_playback_data,
            open_external_url,
            convert_midi_to_gen,
            convert_musicxml_to_gen,
            convert_image_to_gen,
            debug_image_omr,
            list_instruments,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
