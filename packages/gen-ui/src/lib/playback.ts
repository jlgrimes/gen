import Soundfont from 'soundfont-player';
import type { PlaybackData, SwingType } from '../types';

export type PlaybackState = 'stopped' | 'playing' | 'paused';

// Helper to convert MIDI note number to note name (e.g., 60 -> "C4")
function midiToNoteName(midi: number): string {
  const noteNames = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
  const octave = Math.floor(midi / 12) - 1;
  const noteName = noteNames[midi % 12];
  return `${noteName}${octave}`;
}

/**
 * Apply swing timing adjustment to a note's start time.
 *
 * Swing delays the "off-beat" notes (upbeats) to create a triplet feel.
 * Standard jazz swing uses a 2:1 ratio where:
 * - Downbeat eighth notes stay at their position
 * - Upbeat eighth notes are delayed to 2/3 of the beat (triplet feel)
 *
 * @param startTime - Original start time in beats
 * @param duration - Note duration in beats
 * @param swingType - Type of swing ('eighth' or 'sixteenth')
 * @returns Adjusted start time with swing applied
 */
function applySwing(startTime: number, _duration: number, swingType: SwingType): number {
  // Swing ratio: 2:1 triplet feel (downbeat gets 2/3, upbeat gets 1/3)
  const swingRatio = 2 / 3;

  // Determine the swing grid based on swing type
  // For eighth note swing: grid is 0.5 beats (eighth notes)
  // For sixteenth note swing: grid is 0.25 beats (sixteenth notes)
  const swingGrid = swingType === 'eighth' ? 0.5 : 0.25;

  // Find position within the swing pair (0 to swingGrid*2)
  const pairLength = swingGrid * 2; // One beat for eighths, half beat for sixteenths
  const positionInPair = startTime % pairLength;

  // If this note is on the upbeat (second half of the pair), apply swing
  // Small epsilon for floating point comparison
  const epsilon = 0.001;
  if (positionInPair >= swingGrid - epsilon && positionInPair < pairLength - epsilon) {
    // This is an upbeat - delay it
    // Calculate how far into the upbeat position we are
    const pairStart = Math.floor(startTime / pairLength) * pairLength;
    // Upbeat should be at 2/3 of the pair instead of 1/2
    return pairStart + (pairLength * swingRatio);
  }

  // Downbeat - no adjustment needed
  return startTime;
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
    console.log('[Playback] Tempo from backend:', data.tempo, 'BPM');
    const beatsPerSecond = data.tempo / 60;
    console.log('[Playback] Beats per second:', beatsPerSecond);

    // Calculate total duration
    const maxNoteEnd = data.notes.length > 0
      ? Math.max(...data.notes.map(n => n.startTime + n.duration))
      : 0;
    const maxChordEnd = data.chords.length > 0
      ? Math.max(...data.chords.map(c => c.startTime + c.duration))
      : 0;
    this.totalBeats = Math.max(maxNoteEnd, maxChordEnd, 0);

    // Schedule all melody notes
    // Add small buffer (50ms) to ensure first note plays
    const startBuffer = 0.05;
    const swing = data.swing;
    if (swing) {
      console.log('[Playback] Swing enabled:', swing);
    }

    for (const note of data.notes) {
      // Apply swing timing if enabled
      const swungStartTime = swing
        ? applySwing(note.startTime, note.duration, swing)
        : note.startTime;

      const timeInSeconds = swungStartTime / beatsPerSecond;
      const durationInSeconds = note.duration / beatsPerSecond;
      const absoluteTime = this.audioContext.currentTime + startBuffer + timeInSeconds - this.pausedAt;

      // Only schedule notes that haven't passed yet
      if (absoluteTime > this.audioContext.currentTime) {
        const noteName = midiToNoteName(note.midiNote);

        // Get the correct instrument for this note
        let instrument: any;
        if (note.instrument) {
          // Multi-part: use the note's specific instrument
          instrument = this.instruments.get(note.instrument);
          if (!instrument) {
            console.warn(`[Playback] Instrument not found: ${note.instrument}, using default`);
            instrument = this.defaultInstrument || pianoInstrument;
          }
        } else {
          // Single-part: use default instrument
          instrument = this.defaultInstrument || pianoInstrument;
        }

        instrument.play(
          noteName,
          absoluteTime,
          {
            duration: durationInSeconds,
            gain: 1.0
          }
        );
      }
    }

    // Schedule all chord notes (always on piano)
    for (const chord of data.chords) {
      const timeInSeconds = chord.startTime / beatsPerSecond;
      const durationInSeconds = chord.duration / beatsPerSecond;
      const absoluteTime = this.audioContext.currentTime + startBuffer + timeInSeconds - this.pausedAt;

      // Only schedule chords that haven't passed yet
      if (absoluteTime > this.audioContext.currentTime) {
        // Play each note in the chord
        for (const midiNote of chord.midiNotes) {
          const noteName = midiToNoteName(midiNote);
          pianoInstrument.play(
            noteName,
            absoluteTime,
            {
              duration: durationInSeconds,
              gain: 0.6  // Slightly softer for accompaniment
            }
          );
        }
      }
    }

    // Progress tracking
    const updateProgress = () => {
      if (this.state !== 'playing') return;

      const elapsed = this.audioContext.currentTime - this.startTime;
      // Subtract the start buffer to sync with audio scheduling
      const adjustedElapsed = Math.max(0, elapsed - startBuffer);
      this.currentBeat = adjustedElapsed * beatsPerSecond;

      if (this.onProgressCallback) {
        this.onProgressCallback(this.currentBeat);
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

  async seek(beat: number): Promise<void> {
    const wasPlaying = this.state === 'playing';

    // Stop current playback
    this.stop();

    if (!this.currentData) return;

    // Set position
    this.pausedAt = beat / (this.currentData.tempo / 60);
    this.currentBeat = beat;

    // Resume if was playing
    if (wasPlaying) {
      await this.play(this.currentData, this.onProgressCallback, this.onEndCallback);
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
