use base64::Engine;
use serde::{Deserialize, Serialize};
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

#[derive(Deserialize)]
struct ClaudeContentBlock {
    #[serde(rename = "type")]
    _type: String,
    text: Option<String>,
}

#[derive(Deserialize)]
struct ClaudeResponse {
    content: Vec<ClaudeContentBlock>,
}

fn build_gen_syntax_prompt(filename: Option<&str>) -> String {
    let title_hint = match filename {
        Some(f) => {
            let clean = f
                .trim_end_matches(".pdf")
                .trim_end_matches(".png")
                .trim_end_matches(".jpg")
                .trim_end_matches(".jpeg")
                .trim_end_matches(".PDF")
                .trim_end_matches(".PNG")
                .trim_end_matches(".JPG")
                .trim_end_matches(".JPEG");
            format!("\nThe filename is \"{}\". Use this as the title if no title is visible in the score.\n", clean)
        }
        None => String::new(),
    };

    format!(
        r#"You are a music notation expert. Convert the sheet music in the image(s) to Gen notation format.
{}
## Gen Syntax Reference

### Document Structure
Music comes first, metadata at the END between `---` delimiters:
```
C D E F
G A B ^C
---
title: Song Title
composer: Composer Name
time-signature: 4/4
key-signature: G
tempo: 120
---
```

### Note Format
`[octave]NOTE[accidental][rhythm][dot][articulation]`

**Octave:** `^` = up, `^^` = two up, `_` = down, `__` = two down
**Notes:** A B C D E F G, `$` = rest
**Accidentals:** `#` = sharp, `b` = flat, `%` = natural
**Rhythm:** (none)=quarter, `/`=eighth, `//`=sixteenth, `///`=32nd, `p`=half, `o`=whole
**Dot:** `*` at end for dotted
**Articulations:** `.`=staccato, `!`=accent, `-`=tenuto, `` ` ``=marcato

### Ties
`C+D` ties C to D. `C/+D/` ties eighth notes. Works across barlines.

### Dynamics
Backslash prefix: `\ppp \pp \p \mp \mf \f \ff \fff`
Dynamics persist until changed.

### Bracket Groups
`[C D E F]//` = all sixteenth notes
`[C D E]3` = quarter note triplet
`^[A B C]` = all up one octave

### Chords
`(C E G)` = simultaneous notes. `(C E G)p` = half note chord.

### Slurs
`<~> C D E </~>` for legato/slur markings

### Key/Time Changes
`@key:G`, `@time:3/4`, `@tempo:140` at start of measures

### Multiple Voices
```
Cp Cp
&& G/ G/ G/ G/ G/ G/ G/ G/
```

### Multi-Part Scores
For scores with multiple instrument parts, use @part syntax:
```
@part: Trumpet in Bb
C D E F
G A B ^C

@part: Alto Sax
E F G A
B ^C ^D ^E
---
title: Duet
time-signature: 4/4
---
```

### Octave Rules
- Base octave (no modifier): middle C through B
- `^` = one octave up, `_` = one octave down
- Octave ALWAYS resets at C (B to ^C is going up through the break)

## Instructions
1. Transcribe ALL notes, rhythms, dynamics, articulations, ties, and slurs visible in the sheet music
2. Use correct octave modifiers - pay attention to clef and ledger lines
3. Include time signature, key signature, tempo, title, and composer in metadata
4. If there are multiple staves/instruments, use @part: syntax
5. Each measure should fill the correct duration for the time signature
6. Output ONLY the Gen source code, no explanations or markdown code fences
7. Be precise with rhythms - count beats carefully"#,
        title_hint
    )
}

fn extract_gen_source(text: &str) -> String {
    let trimmed = text.trim();

    // If wrapped in markdown code block, extract content
    if trimmed.starts_with("```") {
        let lines: Vec<&str> = trimmed.lines().collect();
        if lines.len() >= 2 {
            let start = 1; // skip opening ```
            let end = if lines.last().map_or(false, |l| l.trim().starts_with("```")) {
                lines.len() - 1
            } else {
                lines.len()
            };
            return lines[start..end].join("\n");
        }
    }

    trimmed.to_string()
}

#[command]
async fn convert_image_to_gen(
    image_pages: Vec<Vec<u8>>,
    api_key: String,
    filename: Option<String>,
) -> ImageConvertResult {
    let prompt = build_gen_syntax_prompt(filename.as_deref());

    // Build content array with all images + text prompt
    let mut content = Vec::new();

    for page_data in &image_pages {
        let b64 = base64::engine::general_purpose::STANDARD.encode(page_data);

        // Detect media type from magic bytes
        let media_type = if page_data.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
            "image/png"
        } else if page_data.starts_with(&[0xFF, 0xD8]) {
            "image/jpeg"
        } else {
            "image/png" // default to PNG
        };

        content.push(serde_json::json!({
            "type": "image",
            "source": {
                "type": "base64",
                "media_type": media_type,
                "data": b64,
            }
        }));
    }

    content.push(serde_json::json!({
        "type": "text",
        "text": prompt,
    }));

    let body = serde_json::json!({
        "model": "claude-sonnet-4-5-20250929",
        "max_tokens": 8192,
        "messages": [{
            "role": "user",
            "content": content,
        }],
    });

    let client = reqwest::Client::new();
    let response = match client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", &api_key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .json(&body)
        .send()
        .await
    {
        Ok(resp) => resp,
        Err(e) => {
            return ImageConvertResult::Error {
                error: CompileError {
                    message: format!("Failed to connect to Claude API: {}", e),
                    line: None,
                    column: None,
                },
            };
        }
    };

    let status = response.status();
    let response_text = match response.text().await {
        Ok(text) => text,
        Err(e) => {
            return ImageConvertResult::Error {
                error: CompileError {
                    message: format!("Failed to read API response: {}", e),
                    line: None,
                    column: None,
                },
            };
        }
    };

    if !status.is_success() {
        return ImageConvertResult::Error {
            error: CompileError {
                message: format!("Claude API error ({}): {}", status, response_text),
                line: None,
                column: None,
            },
        };
    }

    let claude_response: ClaudeResponse = match serde_json::from_str(&response_text) {
        Ok(r) => r,
        Err(e) => {
            return ImageConvertResult::Error {
                error: CompileError {
                    message: format!("Failed to parse API response: {}", e),
                    line: None,
                    column: None,
                },
            };
        }
    };

    // Extract text from response
    let gen_source = claude_response
        .content
        .iter()
        .filter_map(|block| block.text.as_deref())
        .collect::<Vec<_>>()
        .join("\n");

    if gen_source.is_empty() {
        return ImageConvertResult::Error {
            error: CompileError {
                message: "Claude API returned empty response".to_string(),
                line: None,
                column: None,
            },
        };
    }

    let gen_source = extract_gen_source(&gen_source);

    ImageConvertResult::Success { gen_source }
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
            list_instruments,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
