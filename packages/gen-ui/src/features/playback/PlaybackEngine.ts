// PlaybackEngine - handles audio playback via Web Audio API and Soundfont

import type { PlaybackData, TempoChange } from './types';
import { useAudioStore } from './audioStore';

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
  private startTime: number = 0;
  private pausedAt: number = 0;
  private currentBeat: number = 0;
  private state: PlaybackState = 'stopped';
  private animationFrame?: number;
  private onProgressCallback?: (beat: number) => void;
  private onEndCallback?: () => void;
  private totalBeats: number = 0;
  private currentData: PlaybackData | null = null;

  // Track current default instrument name for single-part scores
  private defaultInstrumentName: string | null = null;

  // Progressive scheduling state
  private nextNoteIndex: number = 0;
  private nextChordIndex: number = 0;
  private scheduledUpToSeconds: number = 0;

  // How far ahead to schedule (in seconds)
  private static readonly SCHEDULE_AHEAD_TIME = 2.0;
  // How often to check if we need to schedule more (in seconds)
  private static readonly SCHEDULE_CHECK_INTERVAL = 0.5;

  /**
   * Set the default instrument name for single-part scores.
   * The actual loading is handled by the audio store.
   */
  setDefaultInstrument(instrumentName: string): void {
    this.defaultInstrumentName = instrumentName;
  }

  async play(
    data: PlaybackData,
    onProgress?: (beat: number) => void,
    onEnd?: () => void
  ): Promise<void> {
    const audioStore = useAudioStore.getState();

    // Get or create the shared audio context
    const audioContext = audioStore.getAudioContext();

    // Resume audio context if suspended (browser autoplay policy)
    await audioStore.resumeAudioContext();

    // Verify audio context is running
    if (audioContext.state !== 'running') {
      throw new Error('Audio context failed to start');
    }

    // Always ensure piano is available for chords
    const pianoInstrument = await audioStore.getInstrument('acoustic_grand_piano');

    this.state = 'playing';
    this.currentData = data;
    this.onProgressCallback = onProgress;
    this.onEndCallback = onEnd;
    this.startTime = audioContext.currentTime - this.pausedAt;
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

    // Pre-resolve instruments for all unique instrument names in the score
    const uniqueInstruments = new Set<string>();
    for (const note of sortedNotes) {
      uniqueInstruments.add(note.instrument || this.defaultInstrumentName || 'acoustic_grand_piano');
    }
    const instrumentMap = new Map<string, Awaited<ReturnType<typeof audioStore.getInstrument>>>();
    for (const name of uniqueInstruments) {
      instrumentMap.set(name, await audioStore.getInstrument(name));
    }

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
      const currentTime = audioContext.currentTime;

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

            const instrumentName = note.instrument || this.defaultInstrumentName || 'acoustic_grand_piano';
            const instrument = instrumentMap.get(instrumentName) || pianoInstrument;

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
    // IMPORTANT: Use audioContext.currentTime for ALL timing to prevent drift
    // between audio playback and visual highlighting. performance.now() uses
    // the system clock which drifts from the audio clock over time.
    const HIGHLIGHT_THROTTLE_SECONDS = 0.05; // 50ms in seconds
    let lastHighlightTime = audioContext.currentTime;
    let lastScheduleTime = audioContext.currentTime;

    const updateProgress = () => {
      if (this.state !== 'playing') return;

      const currentTime = audioContext.currentTime;
      const elapsed = currentTime - this.startTime;
      const adjustedElapsed = Math.max(0, elapsed - startBuffer);

      // Convert elapsed seconds to beats accounting for tempo changes
      this.currentBeat = secondsToBeat(adjustedElapsed, data.tempo, tempoChanges);

      // Progressive scheduling: check if we need to schedule more notes
      if (currentTime - lastScheduleTime >= PlaybackEngine.SCHEDULE_CHECK_INTERVAL) {
        const currentSeconds = adjustedElapsed;
        const targetSeconds = currentSeconds + PlaybackEngine.SCHEDULE_AHEAD_TIME;
        if (targetSeconds > this.scheduledUpToSeconds) {
          scheduleUpTo(targetSeconds);
        }
        lastScheduleTime = currentTime;
      }

      // Throttle the highlight callback to reduce DOM updates
      if (this.onProgressCallback && (currentTime - lastHighlightTime >= HIGHLIGHT_THROTTLE_SECONDS)) {
        this.onProgressCallback(this.currentBeat);
        lastHighlightTime = currentTime;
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

    const audioStore = useAudioStore.getState();
    const audioContext = audioStore.audioContext;

    this.state = 'paused';
    this.pausedAt = audioContext ? audioContext.currentTime - this.startTime : 0;

    if (this.animationFrame) {
      cancelAnimationFrame(this.animationFrame);
      this.animationFrame = undefined;
    }

    // Stop all scheduled notes
    audioStore.stopAllInstruments();
  }

  stop(): void {
    this.state = 'stopped';
    this.pausedAt = 0;
    this.currentBeat = 0;

    if (this.animationFrame) {
      cancelAnimationFrame(this.animationFrame);
      this.animationFrame = undefined;
    }

    // Stop all scheduled notes
    useAudioStore.getState().stopAllInstruments();
  }

  async seek(beat: number, playbackData?: PlaybackData): Promise<void> {
    const wasPlaying = this.state === 'playing';

    // Stop animation and notes without resetting pausedAt (which stop() does)
    this.state = 'stopped';
    if (this.animationFrame) {
      cancelAnimationFrame(this.animationFrame);
      this.animationFrame = undefined;
    }
    useAudioStore.getState().stopAllInstruments();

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
    // Don't close the audio context - it's shared via the store
  }
}
