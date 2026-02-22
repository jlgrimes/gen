# GEN-LIVE-1: Live Transcription Architecture for Gen ("Shazam for Sheet Music")

## 1. Goal and Scope

Build a real-time audio-to-Gen pipeline that writes `.gen` notation directly (not MusicXML-first), compiles through existing Gen compiler APIs, and renders in existing Gen UI on Tauri desktop and Tauri mobile (iOS path).

Primary MVP target:
- Monophonic transcription from microphone input.
- Near-real-time note stream to editable Gen source.
- Tight integration with existing `gen` compiler + `gen-ui` compile/render loop.

Out of scope for GEN-LIVE-1 MVP:
- Full polyphonic piano-grade transcription.
- Expressive notation (ornaments/tuplets/slurs) inferred automatically.
- Cloud model dependency (must run offline-first).

## 2. Grounded Constraints from Existing Gen Stack

From current docs/source:
- Measure boundary is line-based in Gen source; each line is one measure.
- Core note token shape is `[octave prefix][note][accidental][rhythm suffix][optional *]`.
- Octave prefixes in current parser: `__`, `_`, `` (middle), `^`, `^^`.
- Accidentals accepted by parser: `#`, `##`, `b`, `bb`, `%` (force natural).
- Durations accepted by parser rhythm suffix:
  - `o` whole
  - `p` half
  - `` quarter
  - `/` eighth
  - `//` sixteenth
  - `///` thirty-second
  - `*` dotted modifier on any of the above
- Rest token is `$` with same rhythm suffix and optional `*`.
- Existing compile path is Rust in `packages/gen-compiler`, with `parse`, `compile_unchecked`, `compile_with_options`, and rich error reporting.
- Existing desktop/mobile shell is Tauri v2 in `packages/gen-app/src-tauri` and TypeScript adapters in `packages/gen-app/src/adapters.ts`.

Design implication: live transcribe should emit valid Gen text incrementally and rely on `compile_unchecked` for low-friction real-time updates, then `compile` for finalized validation.

## 3. End-to-End Pipeline

```text
Mic Capture (48k/44.1k mono)
  -> Frame Buffer + VAD/Onset
  -> AMT Engine (pitch + onset/offset + confidence)
  -> Event Stream (NoteEvent/SegmentEvent)
  -> Quantizer (tempo/grid/key-aware spelling)
  -> Gen Writer (token + measure construction)
  -> Gen source buffer (.gen text)
  -> Existing compiler (compile_unchecked during capture, compile on stop)
  -> Existing renderer/playback in Gen UI
```

Runtime split:
- Rust backend (Tauri command/event): audio capture, AMT, quantization, writer.
- TS UI: session controls, confidence overlays, correction UX, compile/render feedback.

## 4. Latency Budgets and Buffering Strategy

### 4.1 Real-time Targets

Targets from mic input to visible Gen token:
- P50 <= 120 ms
- P95 <= 220 ms
- P99 <= 300 ms

Stage budgets (target, not hard limit):
- Audio callback/frame accumulation: 10-20 ms
- Feature extraction + AMT inference: 35-80 ms
- Event aggregation + quantization: 15-40 ms
- Gen writer + IPC to UI + compile_unchecked + paint: 30-80 ms

### 4.2 Buffering

Use dual-buffer strategy:
- `capture_ring`: lock-free ring buffer for raw PCM (`~2.0 s` capacity).
- `analysis_window`: sliding window for AMT (e.g. 2048-4096 samples hop-dependent).

Control knobs:
- Frame size: 512 or 1024 samples.
- Hop: 10 ms (preferred) or 20 ms fallback on slower devices.
- Commit hysteresis:
  - provisional note after stable pitch for >= 40 ms
  - finalized onset/offset when confidence decay confirms offset for >= 30 ms

Backpressure policy:
- Never block audio callback.
- Drop oldest unprocessed analysis chunks if inference lags > 500 ms, emit `degraded_mode=true` telemetry.

## 5. Proposed Rust Crate and Module Layout

Add new crate:
- `packages/gen-live-transcribe/`

Workspace updates:
- Add to root `Cargo.toml` workspace members.
- Add path dependency in `packages/gen-app/src-tauri/Cargo.toml`.

Suggested module layout:

```text
packages/gen-live-transcribe/src/
  lib.rs
  api.rs                 # public session API
  config.rs              # tunables and presets
  error.rs

  audio/
    mod.rs
    capture.rs           # cpal/AVAudio wrappers
    ring_buffer.rs

  amt/
    mod.rs
    engine.rs            # trait + runtime selection
    basic_pitch.rs       # optional backend
    crepe.rs             # optional backend
    heuristics.rs        # monophonic fallback

  events/
    mod.rs
    schema.rs            # NoteEvent, SegmentEvent, Confidence
    bus.rs               # stream channel + subscribers

  quantize/
    mod.rs
    tempo.rs
    grid.rs
    key_spelling.rs

  gen_writer/
    mod.rs
    token_map.rs
    measure_builder.rs
    document_state.rs

  eval/
    mod.rs
    harness.rs
    metrics.rs

  telemetry/
    mod.rs
    timing.rs
```

Backend integration point:
- `packages/gen-app/src-tauri/src/lib.rs` gets new `#[command]` set for session lifecycle and correction actions.

## 6. Event Schema and Exact Mapping to Gen Tokens

## 6.1 Canonical Event Schema

```rust
pub struct NoteEvent {
    pub id: u64,
    pub t_on_ms: u64,
    pub t_off_ms: Option<u64>,          // None while provisional
    pub midi_pitch: f32,                // fractional MIDI before quantization
    pub velocity: f32,                  // 0.0..1.0
    pub onset_conf: f32,                // 0.0..1.0
    pub pitch_conf: f32,                // 0.0..1.0
    pub offset_conf: f32,               // 0.0..1.0
    pub is_provisional: bool,
    pub source: NoteSource,             // AMT, Heuristic, UserCorrected
}

pub struct QuantizedNote {
    pub id: u64,
    pub midi_pitch_i: i16,              // snapped semitone
    pub start_beat: f32,
    pub duration_beats: f32,
    pub duration_symbol: GenDuration,   // Whole/Half/Quarter/Eighth/Sixteenth/ThirtySecond
    pub dotted: bool,
    pub measure_idx: u32,
    pub beat_in_measure: f32,
    pub confidence: f32,
}
```

## 6.2 Mapping Rules to Gen Pitch Tokens

Pitch token format:
- `token = octave_prefix + note_letter + accidental_suffix + duration_suffix + dot_suffix`

Octave mapping (aligned to existing parser semantics):
- MIDI 60 (C4) base => no octave prefix for C.
- Prefix rule from snapped MIDI pitch `p`:
  - `octave_from_middle = floor((p - 60) / 12)`
  - `<= -2 -> "__"`
  - `-1 -> "_"`
  - `0 -> ""`
  - `1 -> "^"`
  - `>= 2 -> "^^"`

Note letter + accidental:
- Compute pitch class from snapped semitone.
- Prefer key-signature-aware spelling using same strategy as `gen_syntax::midi_pitch_to_gen`.
- Emit accidental only when it differs from key-signature implied accidental.
- Use `%` when explicitly forcing natural in non-C key contexts.
- Allow `##` and `bb` only when spelling algorithm requires; avoid in MVP unless user-selected spelling mode is `strict_theory=true`.

Duration suffix mapping:
- `Whole -> o`
- `Half -> p`
- `Quarter -> ""`
- `Eighth -> /`
- `Sixteenth -> //`
- `ThirtySecond -> ///`
- `dotted=true` => append `*`

Rest insertion:
- If quantized timeline gap >= smallest active grid unit, insert `$` with mapped duration.
- Split long gaps across measure boundary using multiple `$...` tokens.

Measure boundary rule:
- Writer accumulates beats per current time signature.
- When measure is full, flush line and start a new line.
- Any overflow note is split with tie semantics in future phase; MVP clamps/splits into nearest representable values and marks low confidence.

## 6.3 Examples

- Quantized note: MIDI 73 (C#5), eighth => `^C#/`
- Quantized rest: half => `$p`
- Dotted quarter G4 => `G*`
- F natural in key G major (where F# implied) => `F%`

## 7. Quantization Strategy Compatible with Gen Grammar

Quantization goal: convert noisy onset/offset times to valid Gen duration symbols while minimizing rhythmic distortion and semantic errors.

Two-pass quantization:
1. Online pass (live): low-latency snapping for immediate display.
2. Finalize pass (on stop/commit): re-fit tempo/grid globally and rewrite durations.

### 7.1 Tempo and Grid

MVP default:
- Start with fixed tempo from document metadata or `120` if absent.
- Derive beat period from tempo and update using exponential smoothing from inter-onset intervals.

Grid candidates:
- Base grid: quarter/eighth/sixteenth.
- Enable thirty-second only when IOI variance low and confidence high.
- Dotted detection allowed for 1.5x neighbor ratio within tolerance.

Tolerance bands (initial):
- duration snap tolerance: +-18%
- dotted ratio tolerance: +-12%
- bar completion tolerance before forced fill: +-8%

### 7.2 Duration Decision Table

Given raw duration in beats `d`:
- Compute nearest from set: `{4, 3, 2, 1.5, 1, 0.75, 0.5, 0.375, 0.25, 0.1875, 0.125}` scaled by beat unit.
- Map nearest to `(GenDuration, dotted)` only if within tolerance.
- Else split into sum of supported durations (greedy longest-first with lookahead to minimize token count).

### 7.3 Pickup and Trailing Incomplete Measures

During live capture:
- Use `compile_unchecked` to tolerate partial measures.

On finalize:
- If first bar appears anacrusis (pickup), set pickup metadata only in later phase; MVP leaves as incomplete first line with warning badge.
- Pad trailing remainder with rests only if user chooses "auto-complete measure".

## 8. Monophonic MVP, then Polyphony/Chord Expansion

## 8.1 Monophonic MVP (GEN-LIVE-2..4)

Rules:
- Single active pitch at a time.
- When overlapping note candidates occur, keep highest confidence candidate and close previous note.
- No simultaneous chord tokens in MVP output.

## 8.2 Polyphony Phase 1 (GEN-LIVE-5)

- Allow `max_polyphony=2`.
- If onsets within chord window (<= 35 ms) and sustained overlap >= 60 ms, emit chord token `(C E G)` with shared duration.
- Chord duration from common overlap segment; per-note remnants become tied continuation (phase 2) or separate notes.

## 8.3 Polyphony Phase 2 (GEN-LIVE-6)

- Voice separation heuristic (register + continuity + onset alignment).
- Emit multi-part/voice syntax only after explicit UI toggle; default remains single-staff chordal representation to avoid parser complexity in first rollout.

## 9. Confidence Scoring and Correction Workflow

Per-note confidence:

```text
conf = 0.35*onset_conf + 0.35*pitch_conf + 0.20*offset_conf + 0.10*quant_fit_score
```

Status bands:
- `>= 0.85`: high (no badge)
- `0.65..0.84`: medium (subtle underline)
- `< 0.65`: low (warning chip)

Correction UX flow:
1. User taps low-confidence token in editor/overlay.
2. UI opens quick actions: `Raise/Lower semitone`, `Change duration`, `Split`, `Merge with next`, `Convert to rest`.
3. UI sends correction command to backend with `event_id` and desired mutation.
4. Backend rewrites affected token span and re-emits updated source diff.
5. UI recompiles through existing adapter and refreshes render.

Audit trail:
- Each correction stored as `source=UserCorrected` event for metrics.

## 10. Tauri Desktop + Tauri Mobile/iOS Integration

## 10.1 Tauri Command Surface

Add commands in `packages/gen-app/src-tauri/src/lib.rs`:
- `start_live_transcription(session_config) -> { session_id }`
- `stop_live_transcription(session_id) -> { final_gen, metrics }`
- `pause_live_transcription(session_id)`
- `resume_live_transcription(session_id)`
- `apply_live_correction(session_id, correction)`
- `get_live_transcription_state(session_id)`

Streaming updates:
- Emit Tauri events (e.g. `gen-live://delta`, `gen-live://metrics`) with incremental token patches and confidences.

## 10.2 Desktop Audio

- Prefer `cpal` input stream with device selection and sample-rate normalization.
- Add settings for input device + gain calibration.
- Handle hot-swaps (USB mic disconnected) by auto-fallback + UI alert.

## 10.3 iOS (Tauri Mobile)

Required platform work:
- Add `NSMicrophoneUsageDescription` in iOS app plist.
- Configure `AVAudioSession` category:
  - capture-only flow: `.record`
  - capture + monitoring/metronome: `.playAndRecord` with `defaultToSpeaker` as needed
- Respect interruption handling (`AVAudioSessionInterruptionNotification`) and route change events.
- Avoid background capture in MVP; foreground session only.

Battery/thermal constraints:
- Downshift AMT frame rate when thermal state elevated.
- Expose `quality_mode: realtime | balanced | battery` preset.

## 11. Evaluation Harness and Quality Metrics

Add evaluation tooling under `packages/gen-live-transcribe/src/eval` plus fixture data in `internal-docs/live-eval-fixtures/`.

Harness flow:
1. Load annotated audio fixtures (wav + reference note events + expected Gen tokens).
2. Run full transcription pipeline offline.
3. Compare predicted vs reference at event, rhythm, and token levels.
4. Output JSON + markdown summary for CI artifacts.

Primary metrics:
- Pitch correctness:
  - Note-level precision/recall/F1 (onset +/-50 ms)
  - Raw pitch accuracy (RPA)
- Rhythm correctness:
  - onset MAE
  - duration symbol accuracy
  - bar-fit accuracy (measure sum correctness)
- Token correctness:
  - exact token match rate
  - normalized edit distance on `.gen` output
- Latency:
  - P50/P95/P99 from capture timestamp to UI token commit timestamp

Release gates:
- MVP gate (monophonic):
  - Pitch F1 >= 0.85 on clean single-instrument set
  - Duration symbol accuracy >= 0.78
  - Token exact match >= 0.70
  - P95 latency <= 220 ms on reference laptop + iPhone target

## 12. Risk Register

1. AMT model accuracy on noisy mobile mic input.
- Mitigation: VAD gate, denoise prefilter, confidence-driven correction loop.

2. Rhythm instability without metronomic context.
- Mitigation: tempo smoothing + finalize pass + user tempo lock toggle.

3. Grammar mismatches causing parser errors during live edits.
- Mitigation: writer emits only parser-supported tokens; live path uses `compile_unchecked`.

4. iOS audio interruptions/routes causing stalled sessions.
- Mitigation: explicit interruption state machine + auto resume prompt.

5. CPU/thermal overload on older phones.
- Mitigation: model tier fallback and quality presets.

6. Polyphonic explosion in token complexity.
- Mitigation: staged rollout, monophonic default, gated chord mode.

## 13. Phased Rollout Plan

### Phase MVP (GEN-LIVE-2..4)
- Monophonic live capture.
- Basic pitch + duration quantization.
- Gen writer + compile/render integration.
- Confidence highlights and manual correction actions.

### Phase Beta (GEN-LIVE-5..6)
- Chord detection for tightly aligned onsets.
- Better tempo tracking and finalize re-quantization.
- iOS mobile hardening and battery presets.

### Phase Robust (GEN-LIVE-7+)
- Voice separation and richer notation inference.
- Adaptive model selection by instrument/noise profile.
- Expanded benchmark set and regression CI gates.

## 14. API Contracts: Transcriber <-> Compiler/UI

## 14.1 Rust (backend internal)

```rust
pub struct LiveSessionConfig {
    pub sample_rate: u32,
    pub channels: u16,
    pub time_signature_num: u8,
    pub time_signature_den: u8,
    pub tempo_bpm: f32,
    pub key_signature: String,
    pub monophonic: bool,
    pub quality_mode: QualityMode,
}

pub struct SourceDelta {
    pub session_id: String,
    pub revision: u64,
    pub gen_source: String,
    pub changed_span: Option<SourceSpan>,
    pub note_confidences: Vec<NoteConfidence>,
}

pub trait LiveTranscriber {
    fn start(config: LiveSessionConfig) -> Result<String, LiveError>;
    fn pause(session_id: &str) -> Result<(), LiveError>;
    fn resume(session_id: &str) -> Result<(), LiveError>;
    fn stop(session_id: &str) -> Result<FinalSessionResult, LiveError>;
    fn apply_correction(session_id: &str, correction: Correction) -> Result<SourceDelta, LiveError>;
}
```

Compiler coupling:
- Live loop: call `gen::compile_unchecked(&gen_source)` for responsiveness.
- Finalize/Export: call strict `gen::compile(&gen_source)` and surface semantic errors if any.

## 14.2 Tauri IPC (frontend/backend)

Command request/response contracts (JSON-serializable):
- `start_live_transcription(config)` -> `{ status: "success", sessionId } | { status: "error", error }`
- `stop_live_transcription(sessionId)` -> `{ status: "success", finalGen, metrics } | error`
- `apply_live_correction(sessionId, correction)` -> `{ status: "success", delta } | error`

Event payload contracts:
- `gen-live://delta` -> `SourceDelta`
- `gen-live://state` -> `{ sessionId, state, droppedFrames, degradedMode }`
- `gen-live://latency` -> `{ p50, p95, p99, windowMs }`

## 14.3 TypeScript Adapter Extensions

Extend adapter types in `packages/gen-ui/src/adapters/types.ts`:

```ts
export interface LiveTranscribeAdapter {
  start(config: LiveSessionConfig): Promise<LiveSessionStartResult>;
  pause(sessionId: string): Promise<void>;
  resume(sessionId: string): Promise<void>;
  stop(sessionId: string): Promise<LiveStopResult>;
  applyCorrection(sessionId: string, correction: Correction): Promise<LiveCorrectionResult>;
  onDelta(cb: (delta: SourceDelta) => void): () => void;
}
```

UI integration point:
- Add optional `liveTranscribe?: LiveTranscribeAdapter` on `GenApp` injection path so web build can omit it.

## 15. Execution Checklist (Plane Tasks GEN-LIVE-2..7)

- [ ] `GEN-LIVE-2` Create `packages/gen-live-transcribe` crate scaffold, config, error types, and session API skeleton.
- [ ] `GEN-LIVE-3` Implement monophonic capture + AMT + event stream with telemetry and latency instrumentation.
- [ ] `GEN-LIVE-4` Implement quantizer + Gen writer + Tauri command/event wiring; compile through `compile_unchecked` live and `compile` on stop.
- [ ] `GEN-LIVE-5` Add confidence overlays and correction workflow end-to-end (backend mutation + UI actions).
- [ ] `GEN-LIVE-6` Add chord/polyphony v1 (aligned-onset chord grouping) and iOS audio-session hardening.
- [ ] `GEN-LIVE-7` Build evaluation harness + CI quality gates + phased rollout flags for beta/robust modes.

## 16. Immediate Implementation Notes

- Reuse existing Gen pitch spelling helper behavior (`gen_syntax` logic) to avoid divergent accidental output.
- Keep writer deterministic: same input event sequence must produce same `.gen` output.
- Start with monophonic default in UI and require explicit toggle for polyphonic modes.
- Instrument latency from audio callback timestamp through UI commit timestamp from day one.
