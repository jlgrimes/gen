// PlaybackEngine - handles audio playback via Web Audio API and Soundfont

import Soundfont from 'soundfont-player';
import type { PlaybackData, TempoChange } from './types';

export type PlaybackState = 'stopped' | 'playing' | 'paused';

// Helper to convert MIDI note number to note name (e.g., 60 -> "C4")
function midiToNoteName(midi: number): string {
  const noteNames = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
  const octave = Math.floor(midi / 12) - 1;
  const noteName = noteNames[midi % 12];
  return `${noteName}${octave}`;
}

/**
 * Convert a beat position to seconds, accounting for tempo changes.
 *
 * @param beat - The beat position to convert
 * @param initialTempo - The starting tempo in BPM
 * @param tempoChanges - Array of tempo changes sorted by beat position
 * @returns Time in seconds
 */
function beatToSeconds(beat: number, initialTempo: number, tempoChanges: TempoChange[]): number {
  let seconds = 0;
  let currentBeat = 0;
  let currentTempo = initialTempo;

  for (const change of tempoChanges) {
    if (change.beat >= beat) {
      // Target beat is before this tempo change
      break;
    }
    // Add time from currentBeat to this tempo change at currentTempo
    const beatsAtThisTempo = change.beat - currentBeat;
    seconds += beatsAtThisTempo / (currentTempo / 60);
    currentBeat = change.beat;
    currentTempo = change.tempo;
  }

  // Add remaining beats at the current tempo
  const remainingBeats = beat - currentBeat;
  seconds += remainingBeats / (currentTempo / 60);

  return seconds;
}

/**
 * Convert seconds to beat position, accounting for tempo changes.
 *
 * @param seconds - The time in seconds to convert
 * @param initialTempo - The starting tempo in BPM
 * @param tempoChanges - Array of tempo changes sorted by beat position
 * @returns Beat position
 */
function secondsToBeat(seconds: number, initialTempo: number, tempoChanges: TempoChange[]): number {
  let currentSeconds = 0;
  let currentBeat = 0;
  let currentTempo = initialTempo;

  for (const change of tempoChanges) {
    // Calculate time from currentBeat to this tempo change
    const beatsAtThisTempo = change.beat - currentBeat;
    const secondsAtThisTempo = beatsAtThisTempo / (currentTempo / 60);

    if (currentSeconds + secondsAtThisTempo >= seconds) {
      // Target seconds is within this tempo section
      const remainingSeconds = seconds - currentSeconds;
      return currentBeat + remainingSeconds * (currentTempo / 60);
    }

    currentSeconds += secondsAtThisTempo;
    currentBeat = change.beat;
    currentTempo = change.tempo;
  }

  // Target is after all tempo changes
  const remainingSeconds = seconds - currentSeconds;
  return currentBeat + remainingSeconds * (currentTempo / 60);
}

export class PlaybackEngine {
  private audioContext: AudioContext;
  private instruments: Map<string, any> = new Map(); // Map of soundfont name -> Soundfont.Player
  private defaultInstrument: any; // Default instrument for single-part scores
  private defaultInstrumentName: string | null = null;
  private startTime: number = 0;
  private pausedAt: number = 0;
  private currentBeat: number = 0;
  private state: PlaybackState = 'stopped';
  private animationFrame?: number;
  private onProgressCallback?: (beat: number) => void;
  private onEndCallback?: () => void;
  private totalBeats: number = 0;
  private currentData: PlaybackData | null = null;

  // Progressive scheduling state
  private nextNoteIndex: number = 0;
  private nextChordIndex: number = 0;
  private scheduledUpToSeconds: number = 0;

  // How far ahead to schedule (in seconds)
  private static readonly SCHEDULE_AHEAD_TIME = 2.0;
  // How often to check if we need to schedule more (in seconds)
  private static readonly SCHEDULE_CHECK_INTERVAL = 0.5;

  constructor() {
    this.audioContext = new AudioContext();
  }

  /**
   * Load a single instrument (for single-part scores using the UI dropdown)
   */
  async loadInstrument(instrumentName: string): Promise<void> {
    // Only load if different instrument
    if (this.defaultInstrumentName === instrumentName && this.defaultInstrument) {
      return;
    }

    this.defaultInstrumentName = instrumentName;
    try {
      // Load default instrument (for single-part or as fallback)
      this.defaultInstrument = await this.getOrLoadInstrument(instrumentName);

      // Always ensure piano is loaded for chords
      if (instrumentName !== 'acoustic_grand_piano') {
        await this.getOrLoadInstrument('acoustic_grand_piano');
      }
    } catch (err) {
      console.error('Failed to load instrument:', err);
      throw err;
    }
  }

  /**
   * Get an instrument from cache or load it
   */
  private async getOrLoadInstrument(instrumentName: string): Promise<any> {
    if (this.instruments.has(instrumentName)) {
      return this.instruments.get(instrumentName);
    }

    console.log('[Playback] Loading instrument:', instrumentName);
    const instrument = await Soundfont.instrument(
      this.audioContext,
      instrumentName as any,
      { soundfont: 'MusyngKite' } // High-quality soundfont from CDN
    );
    this.instruments.set(instrumentName, instrument);
    return instrument;
  }

  /**
   * Load all unique instruments needed for multi-part playback
   */
  private async loadInstrumentsForPlayback(data: PlaybackData): Promise<void> {
    // Collect unique instrument names from notes
    const instrumentNames = new Set<string>();
    for (const note of data.notes) {
      if (note.instrument) {
        instrumentNames.add(note.instrument);
      }
    }

    // Always need piano for chords
    instrumentNames.add('acoustic_grand_piano');

    // Load all instruments in parallel
    const loadPromises = Array.from(instrumentNames).map(name =>
      this.getOrLoadInstrument(name)
    );
    await Promise.all(loadPromises);
    console.log('[Playback] Loaded instruments:', Array.from(instrumentNames));
  }

  async play(
    data: PlaybackData,
    onProgress?: (beat: number) => void,
    onEnd?: () => void
  ): Promise<void> {
    // Recreate audio context if it was closed
    if (this.audioContext.state === 'closed') {
      this.audioContext = new AudioContext();
      this.instruments.clear(); // Need to reload all instruments with new context
      this.defaultInstrument = null;
      this.defaultInstrumentName = null;
    }

    // Check if this is a multi-part score (notes have instrument field)
    const isMultiPart = data.notes.some(n => n.instrument);

    if (isMultiPart) {
      // Load all instruments needed for multi-part playback
      await this.loadInstrumentsForPlayback(data);
    } else {
      // Single-part: use default instrument
      if (!this.defaultInstrument) {
        throw new Error('Instrument not loaded');
      }
    }

    // Always ensure piano is available for chords
    const pianoInstrument = await this.getOrLoadInstrument('acoustic_grand_piano');

    // Resume audio context if suspended (browser autoplay policy)
    if (this.audioContext.state === 'suspended') {
      await this.audioContext.resume();
    }

    // Verify audio context is running
    if (this.audioContext.state !== 'running') {
      throw new Error('Audio context failed to start');
    }

    this.state = 'playing';
    this.currentData = data;
    this.onProgressCallback = onProgress;
    this.onEndCallback = onEnd;
    this.startTime = this.audioContext.currentTime - this.pausedAt;
    console.log('[Playback] Initial tempo from backend:', data.tempo, 'BPM');
    if (data.tempoChanges && data.tempoChanges.length > 0) {
      console.log('[Playback] Tempo changes:', data.tempoChanges);
    }

    // Get tempo changes (empty array if none)
    const tempoChanges = data.tempoChanges || [];

    // Calculate total duration
    const maxNoteEnd = data.notes.length > 0
      ? Math.max(...data.notes.map(n => n.startTime + n.duration))
      : 0;
    const maxChordEnd = data.chords.length > 0
      ? Math.max(...data.chords.map(c => c.startTime + c.duration))
      : 0;
    this.totalBeats = Math.max(maxNoteEnd, maxChordEnd, 0);

    // Small buffer to ensure first note plays
    const startBuffer = 0.05;
    if (data.swing) {
      console.log('[Playback] Swing enabled:', data.swing);
    }

    // Sort notes and chords by start time for progressive scheduling
    const sortedNotes = [...data.notes].sort((a, b) => {
      const aStart = data.swing ? a.swungStartTime : a.startTime;
      const bStart = data.swing ? b.swungStartTime : b.startTime;
      return aStart - bStart;
    });
    const sortedChords = [...(data.chords || [])].sort((a, b) => a.startTime - b.startTime);

    // Initialize progressive scheduling state
    // Find the starting index based on pausedAt position
    const startingSeconds = this.pausedAt;
    this.nextNoteIndex = sortedNotes.findIndex(note => {
      const startBeat = data.swing ? note.swungStartTime : note.startTime;
      const startSeconds = beatToSeconds(startBeat, data.tempo, tempoChanges);
      return startSeconds >= startingSeconds;
    });
    if (this.nextNoteIndex === -1) this.nextNoteIndex = sortedNotes.length;

    this.nextChordIndex = sortedChords.findIndex(chord => {
      const startSeconds = beatToSeconds(chord.startTime, data.tempo, tempoChanges);
      return startSeconds >= startingSeconds;
    });
    if (this.nextChordIndex === -1) this.nextChordIndex = sortedChords.length;

    this.scheduledUpToSeconds = startingSeconds;

    // Function to schedule notes up to a certain time
    const scheduleUpTo = (targetSeconds: number) => {
      const currentTime = this.audioContext.currentTime;

      // Schedule notes
      while (this.nextNoteIndex < sortedNotes.length) {
        const note = sortedNotes[this.nextNoteIndex];
        const startBeat = data.swing ? note.swungStartTime : note.startTime;
        const startSeconds = beatToSeconds(startBeat, data.tempo, tempoChanges);

        if (startSeconds > targetSeconds) break;

        // Skip tied continuation notes (audioDuration === 0) - they're for visual highlighting only
        if (note.audioDuration > 0) {
          const endBeat = startBeat + note.audioDuration;
          const endSeconds = beatToSeconds(endBeat, data.tempo, tempoChanges);
          const durationInSeconds = endSeconds - startSeconds;

          const absoluteTime = this.startTime + startBuffer + startSeconds;

          // Only schedule if not already passed
          if (absoluteTime > currentTime) {
            const noteName = midiToNoteName(note.midiNote);

            let instrument: any;
            if (note.instrument) {
              instrument = this.instruments.get(note.instrument);
              if (!instrument) {
                instrument = this.defaultInstrument || pianoInstrument;
              }
            } else {
              instrument = this.defaultInstrument || pianoInstrument;
            }

            const velocity = note.velocity ?? 80;
            const gain = Math.pow(velocity / 127, 0.7);

            instrument.play(noteName, absoluteTime, { duration: durationInSeconds, gain });
          }
        }

        this.nextNoteIndex++;
      }

      // Schedule chords
      while (this.nextChordIndex < sortedChords.length) {
        const chord = sortedChords[this.nextChordIndex];
        const startSeconds = beatToSeconds(chord.startTime, data.tempo, tempoChanges);

        if (startSeconds > targetSeconds) break;

        const endBeat = chord.startTime + chord.duration;
        const endSeconds = beatToSeconds(endBeat, data.tempo, tempoChanges);
        const durationInSeconds = endSeconds - startSeconds;

        const absoluteTime = this.startTime + startBuffer + startSeconds;

        if (absoluteTime > currentTime) {
          for (const midiNote of chord.midiNotes) {
            const noteName = midiToNoteName(midiNote);
            pianoInstrument.play(noteName, absoluteTime, { duration: durationInSeconds, gain: 0.6 });
          }
        }

        this.nextChordIndex++;
      }

      this.scheduledUpToSeconds = targetSeconds;
    };

    // Schedule initial chunk
    scheduleUpTo(startingSeconds + PlaybackEngine.SCHEDULE_AHEAD_TIME);

    // Progress tracking with progressive scheduling
    const HIGHLIGHT_THROTTLE_MS = 50;
    let lastHighlightUpdate = 0;
    let lastScheduleCheck = 0;

    const updateProgress = () => {
      if (this.state !== 'playing') return;

      const elapsed = this.audioContext.currentTime - this.startTime;
      const adjustedElapsed = Math.max(0, elapsed - startBuffer);

      // Convert elapsed seconds to beats accounting for tempo changes
      this.currentBeat = secondsToBeat(adjustedElapsed, data.tempo, tempoChanges);

      // Progressive scheduling: check if we need to schedule more notes
      const now = performance.now();
      if (now - lastScheduleCheck >= PlaybackEngine.SCHEDULE_CHECK_INTERVAL * 1000) {
        const currentSeconds = adjustedElapsed;
        const targetSeconds = currentSeconds + PlaybackEngine.SCHEDULE_AHEAD_TIME;
        if (targetSeconds > this.scheduledUpToSeconds) {
          scheduleUpTo(targetSeconds);
        }
        lastScheduleCheck = now;
      }

      // Throttle the highlight callback to reduce DOM updates
      if (this.onProgressCallback && (now - lastHighlightUpdate >= HIGHLIGHT_THROTTLE_MS)) {
        this.onProgressCallback(this.currentBeat);
        lastHighlightUpdate = now;
      }

      if (this.currentBeat < this.totalBeats) {
        this.animationFrame = requestAnimationFrame(updateProgress);
      } else {
        this.stop();
        if (this.onEndCallback) {
          this.onEndCallback();
        }
      }
    };
    updateProgress();
  }

  pause(): void {
    if (this.state !== 'playing') return;

    this.state = 'paused';
    this.pausedAt = this.audioContext.currentTime - this.startTime;

    if (this.animationFrame) {
      cancelAnimationFrame(this.animationFrame);
      this.animationFrame = undefined;
    }

    // Stop all scheduled notes on all instruments
    this.stopAllInstruments();
  }

  stop(): void {
    this.state = 'stopped';
    this.pausedAt = 0;
    this.currentBeat = 0;

    if (this.animationFrame) {
      cancelAnimationFrame(this.animationFrame);
      this.animationFrame = undefined;
    }

    // Stop all scheduled notes on all instruments
    this.stopAllInstruments();
  }

  private stopAllInstruments(): void {
    // Stop default instrument
    this.defaultInstrument?.stop();

    // Stop all loaded instruments
    for (const instrument of this.instruments.values()) {
      instrument?.stop();
    }
  }

  async seek(beat: number, playbackData?: PlaybackData): Promise<void> {
    const wasPlaying = this.state === 'playing';

    // Stop animation and notes without resetting pausedAt (which stop() does)
    this.state = 'stopped';
    if (this.animationFrame) {
      cancelAnimationFrame(this.animationFrame);
      this.animationFrame = undefined;
    }
    this.stopAllInstruments();

    // Use provided data or fall back to current data
    const data = playbackData ?? this.currentData;
    if (!data) return;

    // Update current data if new data provided
    if (playbackData) {
      this.currentData = playbackData;
    }

    // Set position - convert beat to seconds accounting for tempo changes
    const tempoChanges = data.tempoChanges || [];
    this.pausedAt = beatToSeconds(beat, data.tempo, tempoChanges);
    this.currentBeat = beat;

    // Resume if was playing
    if (wasPlaying) {
      await this.play(data, this.onProgressCallback, this.onEndCallback);
    }
  }

  getState(): PlaybackState {
    return this.state;
  }

  getCurrentBeat(): number {
    return this.currentBeat;
  }

  getTotalBeats(): number {
    return this.totalBeats;
  }

  dispose(): void {
    this.stop();
    if (this.audioContext.state !== 'closed') {
      this.audioContext.close();
    }
  }
}
