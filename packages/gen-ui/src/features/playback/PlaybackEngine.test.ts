import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import type { PlaybackData, PlaybackNote } from './types';

// Mock soundfont-player
vi.mock('soundfont-player', () => ({
  default: {
    instrument: vi.fn().mockResolvedValue({
      play: vi.fn(),
      stop: vi.fn(),
    }),
  },
}));

// Helper to create a mock PlaybackNote
function createMockNote(overrides: Partial<PlaybackNote> = {}): PlaybackNote {
  return {
    midiNote: 60,
    displayMidiNote: 60,
    startTime: 0,
    swungStartTime: 0,
    duration: 1,
    audioDuration: 1,
    velocity: 80,
    noteIndex: 0,
    measureNumber: 1,
    beatInMeasure: 0,
    osmdTimestamp: 0,
    osmdMatchKey: '0_60_0.000',
    ...overrides,
  };
}

// Helper to create mock PlaybackData
function createMockPlaybackData(notes: PlaybackNote[], tempo = 120): PlaybackData {
  return {
    tempo,
    notes,
    chords: [],
    tempoChanges: [],
  };
}

describe('PlaybackEngine', () => {
  let PlaybackEngine: typeof import('./PlaybackEngine').PlaybackEngine;
  let mockAudioContext: {
    currentTime: number;
    state: string;
    resume: ReturnType<typeof vi.fn>;
    close: ReturnType<typeof vi.fn>;
  };

  beforeEach(async () => {
    // Reset modules to get fresh instance
    vi.resetModules();

    // Mock AudioContext
    mockAudioContext = {
      currentTime: 0,
      state: 'running',
      resume: vi.fn().mockResolvedValue(undefined),
      close: vi.fn().mockResolvedValue(undefined),
    };

    vi.stubGlobal(
      'AudioContext',
      class MockAudioContext {
        currentTime = mockAudioContext.currentTime;
        state = mockAudioContext.state;
        resume = mockAudioContext.resume;
        close = mockAudioContext.close;
      }
    );
    vi.stubGlobal('requestAnimationFrame', vi.fn((_cb) => {
      // Don't actually call the callback to prevent infinite loops in tests
      return 1;
    }));
    vi.stubGlobal('cancelAnimationFrame', vi.fn());

    // Import after mocking
    const module = await import('./PlaybackEngine');
    PlaybackEngine = module.PlaybackEngine;
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    vi.clearAllMocks();
  });

  describe('seek', () => {
    it('should preserve seek position when playing after seek', async () => {
      const engine = new PlaybackEngine();
      await engine.loadInstrument('acoustic_grand_piano');

      // Create a long score (100 beats at 120 BPM = 50 seconds)
      const notes = Array.from({ length: 100 }, (_, i) =>
        createMockNote({ startTime: i, duration: 1, noteIndex: i })
      );
      const data = createMockPlaybackData(notes);

      // First play to set currentData
      await engine.play(data);
      engine.stop();

      // Seek to beat 50 (25 seconds into the piece)
      await engine.seek(50, data);

      // Verify seek position is set correctly
      expect(engine.getCurrentBeat()).toBe(50);

      // Now play - the engine should start from beat 50, not beat 0
      await engine.play(data);

      // Check that we're playing
      expect(engine.getState()).toBe('playing');

      // The current beat should still be around 50 (accounting for the startTime calculation)
      // Since we mocked audioContext.currentTime = 0, and pausedAt was set to 25 seconds,
      // startTime = 0 - 25 = -25
      // elapsed = 0 - (-25) = 25 seconds
      // At 120 BPM, 25 seconds = 50 beats (minus small startBuffer adjustment)
      expect(engine.getCurrentBeat()).toBeCloseTo(50, 0);
    });

    it('should not reset pausedAt to 0 during seek', async () => {
      const engine = new PlaybackEngine();
      await engine.loadInstrument('acoustic_grand_piano');

      const notes = [
        createMockNote({ startTime: 0, duration: 4 }),
        createMockNote({ startTime: 4, duration: 4 }),
        createMockNote({ startTime: 8, duration: 4 }),
      ];
      const data = createMockPlaybackData(notes);

      // Play and stop to initialize
      await engine.play(data);
      engine.stop();

      // Seek to beat 8
      await engine.seek(8, data);

      // currentBeat should be 8, not 0
      expect(engine.getCurrentBeat()).toBe(8);

      // Verify state is stopped (not playing since wasPlaying was false)
      expect(engine.getState()).toBe('stopped');
    });

    it('should resume playback from seek position if was playing', async () => {
      const engine = new PlaybackEngine();
      await engine.loadInstrument('acoustic_grand_piano');

      const notes = Array.from({ length: 20 }, (_, i) =>
        createMockNote({ startTime: i, duration: 1, noteIndex: i })
      );
      const data = createMockPlaybackData(notes);

      // Start playing
      await engine.play(data);
      expect(engine.getState()).toBe('playing');

      // Seek while playing - should auto-resume
      await engine.seek(10, data);

      // Should still be playing
      expect(engine.getState()).toBe('playing');
      // Should be at the seek position (allowing for small startBuffer adjustment)
      expect(engine.getCurrentBeat()).toBeCloseTo(10, 0);
    });

    it('should handle seek with tempo changes correctly', async () => {
      const engine = new PlaybackEngine();
      await engine.loadInstrument('acoustic_grand_piano');

      const notes = Array.from({ length: 20 }, (_, i) =>
        createMockNote({ startTime: i, duration: 1, noteIndex: i })
      );
      const data: PlaybackData = {
        tempo: 120,
        notes,
        chords: [],
        tempoChanges: [{ beat: 10, tempo: 60 }], // Slow down at beat 10
      };

      await engine.play(data);
      engine.stop();

      // Seek to beat 15 (after the tempo change)
      await engine.seek(15, data);

      expect(engine.getCurrentBeat()).toBe(15);
    });

    it('should stop all instruments during seek', async () => {
      const engine = new PlaybackEngine();
      await engine.loadInstrument('acoustic_grand_piano');

      const notes = [createMockNote({ startTime: 0, duration: 10 })];
      const data = createMockPlaybackData(notes);

      await engine.play(data);

      // Get the mock instrument to verify stop was called
      const Soundfont = await import('soundfont-player');
      const mockInstrument = await Soundfont.default.instrument(null as any, 'acoustic_grand_piano' as any);

      // Seek should stop all instruments
      await engine.seek(5, data);

      expect(mockInstrument.stop).toHaveBeenCalled();
    });
  });
});
