export type InstrumentGroup = 'eb' | 'bb';

export interface ModPoint {
  line: number;
  octaveShift: number;  // +1 or -1
}

export interface ModPoints {
  eb: ModPoint[];
  bb: ModPoint[];
}

export interface CompileOptions {
  clef: 'treble' | 'bass' | 'alto' | 'tenor' | 'tab';
  octaveShift: number;
  instrumentGroup?: InstrumentGroup;
  transposeKey?: 'C' | 'Bb' | 'Eb' | 'F';  // Which key to transpose to (C = concert pitch)
  additionalTranspose?: number;  // Additional chromatic transposition in semitones (-12 to +12), stacks on top of transposeKey
}

export interface CompileResult {
  status: 'success' | 'error';
  xml?: string;
  error?: CompileError;
}

export interface CompileError {
  message: string;
  line: number | null;
  column: number | null;
}

export interface ScoreInfo {
  name: string;
  content: string;
}

export interface CompilerAdapter {
  compile(source: string, options: CompileOptions): Promise<CompileResult>;
}

export interface FileAdapter {
  savePdf(data: Uint8Array, suggestedName: string): Promise<void>;
}

// Source position for editor highlighting during playback
export interface SourceSpan {
  line: number;    // 1-indexed line number
  column: number;  // 1-indexed column number
  length: number;  // Length in characters
}

export interface PlaybackNote {
  midiNote: number;         // Concert pitch (for audio playback)
  displayMidiNote: number;  // Display pitch (transposed, for matching with sheet music)
  startTime: number;        // Actual playback start time in beats (with triplet calculations)
  swungStartTime: number;   // Start time with swing applied (same as startTime for non-swung notes)
  duration: number;         // Visual duration in beats (for highlighting)
  audioDuration: number;    // Audio duration in beats (extended for tie starts, 0 for continuations)
  velocity: number;         // MIDI velocity (0-127) from dynamics, persists until next dynamic marking
  noteIndex: number;        // Sequential index (0, 1, 2, ...) for matching with OSMD note order
  measureNumber: number;    // Which measure this note is in (1-indexed)
  beatInMeasure: number;    // Beat position within the measure (for OSMD timestamp matching)
  osmdTimestamp: number;    // OSMD's display timestamp (different from startTime for triplets)
  osmdMatchKey: string;     // Pre-computed key for matching with OSMD: "{osmd_midi}_{osmdTimestamp}"
  instrument?: string;      // Soundfont instrument ID for multi-part scores (e.g., "trumpet", "trombone")
  sourceSpan?: SourceSpan;  // Source position in Gen code for editor highlighting during playback
}

export interface PlaybackChord {
  midiNotes: number[];  // multiple MIDI notes played simultaneously
  startTime: number;    // in beats (for audio playback)
  duration: number;     // in beats
  osmdTimestamp: number; // OSMD's display timestamp (for visual highlighting)
}

export type SwingType = 'eighth' | 'sixteenth';

export interface TempoChange {
  beat: number;   // beat position when tempo changes
  tempo: number;  // new tempo in BPM
}

export interface PlaybackData {
  tempo: number;      // Initial BPM
  notes: PlaybackNote[];
  chords: PlaybackChord[];  // chord accompaniment (always piano)
  swing?: SwingType;  // optional swing feel
  tempoChanges?: TempoChange[];  // mid-score tempo changes
}

export interface PlaybackResult {
  status: 'success' | 'error';
  data?: PlaybackData;
  error?: CompileError;
}

export interface PlaybackAdapter {
  generatePlaybackData(source: string, options: CompileOptions): Promise<PlaybackResult>;
}

export interface UrlAdapter {
  openExternal(url: string): Promise<void>;
}

export interface ScoresAdapter {
  fetchScores(): Promise<ScoreInfo[]>;
}

// User document types for document-centric interface
export interface UserDocument {
  id: string;           // UUID
  name: string;         // Display name (e.g., "My First Song")
  content: string;      // Gen source code
  createdAt: number;    // Unix timestamp
  updatedAt: number;    // Unix timestamp
}

export interface MidiConvertResult {
  status: 'success' | 'error';
  gen_source?: string;
  error?: CompileError;
}

// MIDI import options
export type MidiImportMode = 'multi-track' | 'piano';

export interface MidiImportOptions {
  mode: MidiImportMode;
  filename?: string;
}

// MusicXML import options
export interface MusicXmlImportOptions {
  instrument?: string;
  filename?: string;
}

// MusicXML conversion
export interface MusicXmlConvertResult {
  status: 'success' | 'error';
  gen_source?: string;
  error?: CompileError;
}

// Image/PDF import options
export interface ImageImportOptions {
  apiKey: string;
  filename?: string;
}

// Image/PDF conversion result
export interface ImageConvertResult {
  status: 'success' | 'error';
  gen_source?: string;
  error?: CompileError;
}

export interface StorageAdapter {
  // Document CRUD operations
  listDocuments(): Promise<UserDocument[]>;
  getDocument(id: string): Promise<UserDocument | null>;
  saveDocument(doc: UserDocument): Promise<void>;
  deleteDocument(id: string): Promise<void>;

  // File system operations (import/export)
  exportToFile(doc: UserDocument): Promise<void>;
  importFromFile(): Promise<UserDocument | null>;

  // MIDI import (optional - not available on web)
  importFromMidiWithPicker?(): Promise<string | null>;
  // Convert MIDI data directly (for web/file upload in dialog)
  convertMidiData?(data: Uint8Array, options: MidiImportOptions): Promise<string | null>;
  // Convert MusicXML data directly (for web/file upload)
  convertMusicXmlData?(data: Uint8Array, options: MusicXmlImportOptions): Promise<string | null>;
  // Convert image/PDF data to Gen via Claude Vision API
  convertImageData?(imagePages: Uint8Array[], options: ImageImportOptions): Promise<string | null>;
}

// Instrument information from Rust
export type Clef = 'treble' | 'bass' | 'alto' | 'tenor' | 'tab';

export interface InstrumentInfo {
  id: string;
  name: string;
  category: string;
  clef: Clef;
  instrumentGroup: InstrumentGroup | null;
  transposeIndex: number;
  octaveShift: number;
  soundfontId: string;
  alternateClefs: Clef[];
}

export interface InstrumentAdapter {
  listInstruments(): Promise<InstrumentInfo[]>;
}
