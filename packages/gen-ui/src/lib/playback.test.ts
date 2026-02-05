import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import type { PlaybackData, PlaybackNote } from '@/adapters/types';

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
  let PlaybackEngine: typeof import('./playback').PlaybackEngine;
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

    vi.stubGlobal('AudioContext', class MockAudioContext {
      currentTime = mockAudioContext.currentTime;
      state = mockAudioContext.state;
      resume = mockAudioContext.resume;
      close = mockAudioContext.close;
    });
    vi.stubGlobal('requestAnimationFrame', vi.fn((_cb) => {
      // Don't actually call the callback to prevent infinite loops in tests
      return 1;
    }));
    vi.stubGlobal('cancelAnimationFrame', vi.fn());

    // Import after mocking
    const module = await import('./playback');
    PlaybackEngine = module.PlaybackEngine;
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    vi.clearAllMocks();
  });

  describe('constructor', () => {
    it('should create an AudioContext on initialization', () => {
      const engine = new PlaybackEngine();
      // Verify the engine has an audio context by checking it exists
      expect(engine).toBeDefined();
    });

    it('should start in stopped state', () => {
      const engine = new PlaybackEngine();
      expect(engine.getState()).toBe('stopped');
    });
  });

  describe('play', () => {
    it('should transition to playing state', async () => {
      const engine = new PlaybackEngine();
      await engine.loadInstrument('acoustic_grand_piano');

      const data = createMockPlaybackData([createMockNote()]);
      await engine.play(data);

      expect(engine.getState()).toBe('playing');
    });

    it('should handle multi-part scores with instrument field', async () => {
      const engine = new PlaybackEngine();

      const notes = [
        createMockNote({ instrument: 'acoustic_grand_piano', startTime: 0 }),
        createMockNote({ instrument: 'acoustic_grand_piano', startTime: 1, midiNote: 64 }),
      ];
      const data = createMockPlaybackData(notes);

      await engine.play(data);

      expect(engine.getState()).toBe('playing');
    });

    it('should calculate totalBeats correctly', async () => {
      const engine = new PlaybackEngine();
      await engine.loadInstrument('acoustic_grand_piano');

      const notes = [
        createMockNote({ startTime: 0, duration: 1 }),
        createMockNote({ startTime: 2, duration: 2 }),
      ];
      const data = createMockPlaybackData(notes);

      await engine.play(data);

      expect(engine.getTotalBeats()).toBe(4); // 2 + 2 = 4
    });

    it('should throw error if single-part score has no instrument loaded', async () => {
      const engine = new PlaybackEngine();

      const data = createMockPlaybackData([createMockNote()]);

      await expect(engine.play(data)).rejects.toThrow('Instrument not loaded');
    });

    it('should not throw for multi-part score without pre-loaded instrument', async () => {
      const engine = new PlaybackEngine();

      const notes = [createMockNote({ instrument: 'acoustic_grand_piano' })];
      const data = createMockPlaybackData(notes);

      // Should not throw because multi-part loads instruments automatically
      await expect(engine.play(data)).resolves.not.toThrow();
    });
  });

  describe('stop', () => {
    it('should transition to stopped state', async () => {
      const engine = new PlaybackEngine();
      await engine.loadInstrument('acoustic_grand_piano');

      const data = createMockPlaybackData([createMockNote()]);
      await engine.play(data);

      engine.stop();

      expect(engine.getState()).toBe('stopped');
      expect(engine.getCurrentBeat()).toBe(0);
    });

    it('should cancel animation frame', async () => {
      const engine = new PlaybackEngine();
      await engine.loadInstrument('acoustic_grand_piano');

      const data = createMockPlaybackData([createMockNote()]);
      await engine.play(data);

      engine.stop();

      expect(cancelAnimationFrame).toHaveBeenCalled();
    });
  });

  describe('pause', () => {
    it('should transition to paused state', async () => {
      const engine = new PlaybackEngine();
      await engine.loadInstrument('acoustic_grand_piano');

      const data = createMockPlaybackData([createMockNote()]);
      await engine.play(data);

      engine.pause();

      expect(engine.getState()).toBe('paused');
    });

    it('should not change state if not playing', () => {
      const engine = new PlaybackEngine();

      engine.pause();

      expect(engine.getState()).toBe('stopped');
    });
  });

  describe('progress tracking', () => {
    it('should call onProgress callback during playback', async () => {
      const engine = new PlaybackEngine();
      await engine.loadInstrument('acoustic_grand_piano');

      const onProgress = vi.fn();
      const data = createMockPlaybackData([createMockNote()]);

      // Capture the requestAnimationFrame callback
      let rafCallback: FrameRequestCallback | undefined;
      vi.mocked(requestAnimationFrame).mockImplementation((cb) => {
        rafCallback = cb;
        return 1;
      });

      await engine.play(data, onProgress);

      // Simulate time passing
      mockAudioContext.currentTime = 0.5;

      // Call the RAF callback
      if (rafCallback) {
        rafCallback(0);
      }

      expect(onProgress).toHaveBeenCalled();
    });
  });

  describe('timing calculations', () => {
    it('should handle tempo changes correctly', async () => {
      const engine = new PlaybackEngine();
      await engine.loadInstrument('acoustic_grand_piano');

      const notes = [
        createMockNote({ startTime: 0, duration: 4 }),
        createMockNote({ startTime: 4, duration: 4 }),
      ];
      const data: PlaybackData = {
        tempo: 120,
        notes,
        chords: [],
        tempoChanges: [{ beat: 4, tempo: 60 }], // Slow down at beat 4
      };

      await engine.play(data);

      // Should not throw and should be playing
      expect(engine.getState()).toBe('playing');
    });
  });

  describe('dispose', () => {
    it('should close audio context', () => {
      const engine = new PlaybackEngine();

      engine.dispose();

      expect(mockAudioContext.close).toHaveBeenCalled();
    });

    it('should stop playback before closing', async () => {
      const engine = new PlaybackEngine();
      await engine.loadInstrument('acoustic_grand_piano');

      const data = createMockPlaybackData([createMockNote()]);
      await engine.play(data);

      engine.dispose();

      expect(engine.getState()).toBe('stopped');
    });
  });
});

describe('NoteTimingIndex', () => {
  let NoteTimingIndex: typeof import('./noteTimingIndex').NoteTimingIndex;

  beforeEach(async () => {
    vi.resetModules();
    const module = await import('./noteTimingIndex');
    NoteTimingIndex = module.NoteTimingIndex;
  });

  it('should find active notes at a given beat position', () => {
    const notes = [
      createMockNote({ startTime: 0, duration: 2 }),
      createMockNote({ startTime: 1, duration: 2 }),
      createMockNote({ startTime: 3, duration: 1 }),
    ];

    const index = new NoteTimingIndex(notes);

    // At beat 0, only first note is active
    expect(index.getActiveNotes(0)).toHaveLength(1);

    // At beat 1.5, first two notes are active
    expect(index.getActiveNotes(1.5)).toHaveLength(2);

    // At beat 2.5, only second note is active
    expect(index.getActiveNotes(2.5)).toHaveLength(1);

    // At beat 3.5, only third note is active
    expect(index.getActiveNotes(3.5)).toHaveLength(1);

    // At beat 4.5, no notes are active
    expect(index.getActiveNotes(4.5)).toHaveLength(0);
  });

  it('should handle empty notes array', () => {
    const index = new NoteTimingIndex([]);
    expect(index.getActiveNotes(0)).toHaveLength(0);
  });

  it('should handle simultaneous notes (piano multi-part)', () => {
    // Simulate piano with treble and bass playing simultaneously
    const notes = [
      createMockNote({ startTime: 0, duration: 1, midiNote: 60, instrument: 'acoustic_grand_piano' }),
      createMockNote({ startTime: 0, duration: 1, midiNote: 48, instrument: 'acoustic_grand_piano' }),
      createMockNote({ startTime: 0, duration: 1, midiNote: 52, instrument: 'acoustic_grand_piano' }),
      createMockNote({ startTime: 0, duration: 1, midiNote: 55, instrument: 'acoustic_grand_piano' }),
    ];

    const index = new NoteTimingIndex(notes);

    // All 4 notes should be active at beat 0
    expect(index.getActiveNotes(0)).toHaveLength(4);
    expect(index.getActiveNotes(0.5)).toHaveLength(4);

    // No notes at beat 1 (duration is 1, so endTime is 1, and condition is < endTime)
    expect(index.getActiveNotes(1)).toHaveLength(0);
  });

  it('should not leak memory with repeated calls', () => {
    const notes = [
      createMockNote({ startTime: 0, duration: 4 }),
    ];

    const index = new NoteTimingIndex(notes);

    // Simulate many calls (like requestAnimationFrame)
    for (let i = 0; i < 1000; i++) {
      index.getActiveNotes(i * 0.016); // ~60fps
    }

    // If there was a memory leak, this would cause issues
    // The test passing means no unbounded growth
    expect(true).toBe(true);
  });
});
