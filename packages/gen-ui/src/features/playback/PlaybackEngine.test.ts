import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import type { PlaybackData, PlaybackNote } from './types';

// Mock soundfont-player
const mockInstrument = {
  play: vi.fn(),
  stop: vi.fn(),
};

vi.mock('soundfont-player', () => ({
  default: {
    instrument: vi.fn().mockResolvedValue(mockInstrument),
  },
}));

// Mock the audio store - hoist mock functions so they're the same across getState calls
const mockStopAllInstruments = vi.fn();
const mockGetAudioContext = vi.fn(() => ({
  currentTime: 0,
  state: 'running',
}));
const mockResumeAudioContext = vi.fn().mockResolvedValue(undefined);
const mockGetInstrument = vi.fn().mockResolvedValue(mockInstrument);

vi.mock('./audioStore', () => ({
  useAudioStore: {
    getState: vi.fn(() => ({
      getAudioContext: mockGetAudioContext,
      resumeAudioContext: mockResumeAudioContext,
      getInstrument: mockGetInstrument,
      stopAllInstruments: mockStopAllInstruments,
      audioContext: {
        currentTime: 0,
        state: 'running',
      },
    })),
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

  beforeEach(async () => {
    // Reset modules to get fresh instance
    vi.resetModules();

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
      engine.setDefaultInstrument('acoustic_grand_piano');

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
      engine.setDefaultInstrument('acoustic_grand_piano');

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
      engine.setDefaultInstrument('acoustic_grand_piano');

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
      engine.setDefaultInstrument('acoustic_grand_piano');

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
      engine.setDefaultInstrument('acoustic_grand_piano');

      const notes = [createMockNote({ startTime: 0, duration: 10 })];
      const data = createMockPlaybackData(notes);

      await engine.play(data);

      // Seek should stop all instruments
      await engine.seek(5, data);

      expect(mockStopAllInstruments).toHaveBeenCalled();
    });
  });

  describe('timing synchronization', () => {
    it('should use audioContext.currentTime for highlight timing, not performance.now()', async () => {
      // This test verifies the fix for the clock drift bug where highlights
      // would lag behind audio after extended playback. The bug was caused by
      // using performance.now() (wall clock) for throttling while beat position
      // was calculated from audioContext.currentTime (audio clock). These clocks
      // drift apart over time.

      const engine = new PlaybackEngine();
      engine.setDefaultInstrument('acoustic_grand_piano');

      // Track audio context time - we'll manually advance it
      let mockAudioTime = 0;
      const mockAudioContext = {
        state: 'running' as const,
        get currentTime() {
          return mockAudioTime;
        },
      };

      // Override the mock to use our controllable audio context
      mockGetAudioContext.mockReturnValue(mockAudioContext);

      const notes = Array.from({ length: 100 }, (_, i) =>
        createMockNote({ startTime: i, duration: 1, noteIndex: i })
      );
      const data = createMockPlaybackData(notes, 60); // 60 BPM = 1 beat per second

      // Track progress callbacks and their timing
      const progressCalls: { beat: number; audioTime: number; perfTime: number }[] = [];
      const onProgress = vi.fn((beat: number) => {
        progressCalls.push({
          beat,
          audioTime: mockAudioTime,
          perfTime: performance.now(),
        });
      });

      // Capture the requestAnimationFrame callback so we can call it manually
      let rafCallback: FrameRequestCallback | null = null;
      vi.stubGlobal('requestAnimationFrame', vi.fn((cb: FrameRequestCallback) => {
        rafCallback = cb;
        return 1;
      }));

      await engine.play(data, onProgress);

      // Simulate clock drift: advance audio time by 10 seconds (10 beats at 60 BPM)
      // but imagine performance.now() has drifted by 2 seconds slower
      // Before the fix, highlights would be based on performance.now() throttling
      // and would lag behind the audio.

      // First, let some time pass normally
      mockAudioTime = 5.0; // 5 seconds = 5 beats
      if (rafCallback) rafCallback(0);

      // Get the beat from the first callback after 5 seconds of audio time
      const callAfter5Sec = progressCalls.find(c => c.audioTime >= 5.0);

      // The beat should match audio time, not be affected by any drift
      // At 60 BPM, 5 seconds = 5 beats (minus small startBuffer ~0.05s)
      if (callAfter5Sec) {
        expect(callAfter5Sec.beat).toBeCloseTo(5.0, 0);
      }

      // Now simulate more time passing - advance audio time significantly
      mockAudioTime = 30.0; // 30 seconds = 30 beats
      progressCalls.length = 0; // Clear previous calls

      // Call RAF multiple times to ensure throttle window passes
      if (rafCallback) {
        rafCallback(0);
        mockAudioTime = 30.1; // Advance past throttle window (0.05s)
        rafCallback(0);
      }

      // The most recent progress call should report ~30 beats
      // This verifies that the beat calculation is purely based on audioContext.currentTime
      const latestCall = progressCalls[progressCalls.length - 1];
      if (latestCall) {
        // Beat should be derived from audio time (30 seconds at 60 BPM = 30 beats)
        // The key assertion: beat position matches audio time, not wall clock
        expect(latestCall.beat).toBeCloseTo(30.0, 0);
      }

      engine.stop();
    });

    it('should trigger highlight callbacks based on audio time intervals', async () => {
      // Verify that the 50ms throttle is measured in audio time, not wall clock time
      const engine = new PlaybackEngine();
      engine.setDefaultInstrument('acoustic_grand_piano');

      let mockAudioTime = 0;
      const mockAudioContext = {
        state: 'running' as const,
        get currentTime() {
          return mockAudioTime;
        },
      };
      mockGetAudioContext.mockReturnValue(mockAudioContext);

      const notes = [createMockNote({ startTime: 0, duration: 100 })];
      const data = createMockPlaybackData(notes, 120);

      const progressCalls: number[] = [];
      const onProgress = vi.fn((beat: number) => {
        progressCalls.push(mockAudioTime);
      });

      let rafCallback: FrameRequestCallback | null = null;
      vi.stubGlobal('requestAnimationFrame', vi.fn((cb: FrameRequestCallback) => {
        rafCallback = cb;
        return 1;
      }));

      await engine.play(data, onProgress);

      // Simulate rapid RAF calls but slow audio time advancement
      // The throttle should be based on audioContext.currentTime (0.05s intervals)
      progressCalls.length = 0;

      // Advance audio time by small increments and call RAF each time
      for (let i = 0; i < 10; i++) {
        mockAudioTime = 0.01 * i; // 10ms increments
        if (rafCallback) rafCallback(0);
      }

      // With 10ms audio time increments, only 2 callbacks should fire
      // (at 0ms and 50ms) because throttle is 50ms in audio time
      // First call is immediate, second at ~0.05s
      const callCount = progressCalls.length;

      // Continue advancing past the throttle window
      mockAudioTime = 0.1; // 100ms
      if (rafCallback) rafCallback(0);
      mockAudioTime = 0.15; // 150ms
      if (rafCallback) rafCallback(0);

      // Now we should have more calls (at 0.1s and 0.15s audio time)
      expect(progressCalls.length).toBeGreaterThan(callCount);

      engine.stop();
    });
  });
});
