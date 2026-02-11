// Adapter interfaces for external integrations
// These are injected into GenApp and passed to features that need them

import type { UserDocument, ScoreInfo } from '@/features/document/types';

// Compilation types
export type InstrumentGroup = 'eb' | 'bb';

export interface CompileOptions {
  clef: 'treble' | 'bass' | 'alto' | 'tenor' | 'tab';
  octaveShift: number;
  instrumentGroup?: InstrumentGroup;
  transposeKey?: 'C' | 'Bb' | 'Eb' | 'F';
  additionalTranspose?: number;
}

export interface CompileError {
  message: string;
  line: number | null;
  column: number | null;
}

export interface CompileResult {
  status: 'success' | 'error';
  xml?: string;
  error?: CompileError;
  /** Maps source line number (1-indexed) to measure index (0-indexed) */
  lineToMeasure?: Record<number, number>;
}

export interface CompilerAdapter {
  compile(source: string, options: CompileOptions): Promise<CompileResult>;
}

// File operations
export interface FileAdapter {
  savePdf(data: Uint8Array, suggestedName: string): Promise<void>;
}

// Source position for editor highlighting during playback
export interface SourceSpan {
  line: number;    // 1-indexed line number
  column: number;  // 1-indexed column number
  length: number;  // Length in characters
}

// Playback types
export interface PlaybackNote {
  midiNote: number;
  displayMidiNote: number;
  startTime: number;
  swungStartTime: number;
  duration: number;
  /** Duration for audio playback. For tied notes, first note has combined duration, continuations have 0. */
  audioDuration: number;
  velocity: number;
  noteIndex: number;
  measureNumber: number;
  beatInMeasure: number;
  osmdTimestamp: number;
  osmdMatchKey: string;
  instrument?: string;
  /** Source position in the Gen source code for editor highlighting during playback */
  sourceSpan?: SourceSpan;
}

export interface PlaybackChord {
  midiNotes: number[];
  startTime: number;
  duration: number;
  osmdTimestamp: number;
}

export type SwingType = 'eighth' | 'sixteenth';

export interface TempoChange {
  beat: number;
  tempo: number;
}

export interface PlaybackData {
  tempo: number;
  notes: PlaybackNote[];
  chords: PlaybackChord[];
  swing?: SwingType;
  tempoChanges?: TempoChange[];
}

export interface PlaybackResult {
  status: 'success' | 'error';
  data?: PlaybackData;
  error?: CompileError;
}

export interface PlaybackAdapter {
  generatePlaybackData(source: string, options: CompileOptions): Promise<PlaybackResult>;
}

// URL operations
export interface UrlAdapter {
  openExternal(url: string): Promise<void>;
}

// Remote scores
export interface ScoresAdapter {
  fetchScores(): Promise<ScoreInfo[]>;
}

// MIDI import options
export type MidiImportMode = 'multi-track' | 'piano';

export interface MidiImportOptions {
  mode: MidiImportMode;
  filename?: string;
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

// Storage operations
export interface StorageAdapter {
  listDocuments(): Promise<UserDocument[]>;
  getDocument(id: string): Promise<UserDocument | null>;
  saveDocument(doc: UserDocument): Promise<void>;
  deleteDocument(id: string): Promise<void>;
  exportToFile(doc: UserDocument): Promise<void>;
  importFromFile(): Promise<UserDocument | null>;
  importFromMidi?(options: MidiImportOptions): Promise<string | null>;
  // Legacy support - file picking handled by Tauri adapter
  importFromMidiWithPicker?(): Promise<string | null>;
  // Convert MIDI data directly (for web/file upload)
  convertMidiData?(data: Uint8Array, options: MidiImportOptions): Promise<string | null>;
  // Convert MusicXML data directly (for web/file upload)
  convertMusicXmlData?(data: Uint8Array, options: MusicXmlImportOptions): Promise<string | null>;
  // Convert image/PDF data to Gen via Claude Vision API
  convertImageData?(imagePages: Uint8Array[], options: ImageImportOptions): Promise<string | null>;
}

// MIDI conversion
export interface MidiConvertResult {
  status: 'success' | 'error';
  gen_source?: string;
  error?: CompileError;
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
