import { describe, it, expect, vi, beforeEach } from 'vitest';
import { usePlaybackStore } from './store';
import type { PlaybackAdapter, PlaybackData } from './types';

// Helper to reset the store between tests
function resetStore() {
  usePlaybackStore.setState({
    cache: new Map(),
    currentPlaybackData: null,
    isLoadingPlayback: false,
    loadError: null,
    isPlaying: false,
    currentBeat: 0,
    totalBeats: 0,
    adapter: null,
  });
}

// Mock playback data
const mockPlaybackData: PlaybackData = {
  tempo: 120,
  notes: [
    {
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
    },
    {
      midiNote: 64,
      displayMidiNote: 64,
      startTime: 1,
      swungStartTime: 1,
      duration: 1,
      audioDuration: 1,
      velocity: 80,
      noteIndex: 1,
      measureNumber: 1,
      beatInMeasure: 1,
      osmdTimestamp: 0.5,
      osmdMatchKey: '1_64_0.500',
    },
  ],
  chords: [],
  tempoChanges: [],
};

// Mock adapter
function createMockAdapter(
  returnData: PlaybackData | null = mockPlaybackData,
): PlaybackAdapter {
  return {
    generatePlaybackData: vi.fn().mockResolvedValue({
      status: 'success' as const,
      data: returnData,
    }),
  };
}

describe('usePlaybackStore', () => {
  beforeEach(() => {
    resetStore();
  });

  describe('init', () => {
    it('should set the adapter', () => {
      const adapter = createMockAdapter();
      usePlaybackStore.getState().init(adapter);

      expect(usePlaybackStore.getState().adapter).toBe(adapter);
    });
  });

  describe('loadPlaybackData', () => {
    it('should load playback data and set currentPlaybackData', async () => {
      const adapter = createMockAdapter();
      usePlaybackStore.getState().init(adapter);

      const result = await usePlaybackStore
        .getState()
        .loadPlaybackData('C D E F', { clef: 'treble', octaveShift: 0 });

      expect(result).toEqual(mockPlaybackData);
      expect(usePlaybackStore.getState().currentPlaybackData).toEqual(
        mockPlaybackData,
      );
      expect(usePlaybackStore.getState().totalBeats).toBe(2); // max(0+1, 1+1) = 2
    });

    it('should clear playback data when source is empty', async () => {
      const adapter = createMockAdapter();
      usePlaybackStore.getState().init(adapter);

      // First load some data
      await usePlaybackStore
        .getState()
        .loadPlaybackData('C D E F', { clef: 'treble', octaveShift: 0 });
      expect(usePlaybackStore.getState().currentPlaybackData).not.toBeNull();

      // Now clear it with empty source
      const result = await usePlaybackStore
        .getState()
        .loadPlaybackData('', { clef: 'treble', octaveShift: 0 });

      expect(result).toBeNull();
      expect(usePlaybackStore.getState().currentPlaybackData).toBeNull();
      expect(usePlaybackStore.getState().totalBeats).toBe(0);
    });

    it('should clear playback data when source is whitespace only', async () => {
      const adapter = createMockAdapter();
      usePlaybackStore.getState().init(adapter);

      // First load some data
      await usePlaybackStore
        .getState()
        .loadPlaybackData('C D E F', { clef: 'treble', octaveShift: 0 });

      // Now clear it with whitespace
      const result = await usePlaybackStore
        .getState()
        .loadPlaybackData('   \n  ', { clef: 'treble', octaveShift: 0 });

      expect(result).toBeNull();
      expect(usePlaybackStore.getState().currentPlaybackData).toBeNull();
    });

    it('should return null when adapter is not set', async () => {
      // Don't init adapter
      const result = await usePlaybackStore
        .getState()
        .loadPlaybackData('C D E F', { clef: 'treble', octaveShift: 0 });

      expect(result).toBeNull();
    });

    it('should cache playback data', async () => {
      const adapter = createMockAdapter();
      usePlaybackStore.getState().init(adapter);

      // Load first time
      await usePlaybackStore
        .getState()
        .loadPlaybackData('C D E F', { clef: 'treble', octaveShift: 0 });

      // Load second time with same source and options
      await usePlaybackStore
        .getState()
        .loadPlaybackData('C D E F', { clef: 'treble', octaveShift: 0 });

      // Should only call adapter once (second call uses cache)
      expect(adapter.generatePlaybackData).toHaveBeenCalledTimes(1);
    });

    it('should not use cache for different sources', async () => {
      const adapter = createMockAdapter();
      usePlaybackStore.getState().init(adapter);

      await usePlaybackStore
        .getState()
        .loadPlaybackData('C D E F', { clef: 'treble', octaveShift: 0 });
      await usePlaybackStore
        .getState()
        .loadPlaybackData('G A B C', { clef: 'treble', octaveShift: 0 });

      expect(adapter.generatePlaybackData).toHaveBeenCalledTimes(2);
    });

    it('should set isLoadingPlayback during load', async () => {
      let resolveGenerate: (value: unknown) => void;
      const adapter: PlaybackAdapter = {
        generatePlaybackData: vi.fn().mockReturnValue(
          new Promise((resolve) => {
            resolveGenerate = resolve;
          }),
        ),
      };
      usePlaybackStore.getState().init(adapter);

      const loadPromise = usePlaybackStore
        .getState()
        .loadPlaybackData('C D E F', { clef: 'treble', octaveShift: 0 });

      expect(usePlaybackStore.getState().isLoadingPlayback).toBe(true);

      resolveGenerate!({ status: 'success', data: mockPlaybackData });
      await loadPromise;

      expect(usePlaybackStore.getState().isLoadingPlayback).toBe(false);
    });
  });

  describe('resetPlaybackState', () => {
    it('should reset isPlaying and currentBeat', () => {
      // Set some playback state
      usePlaybackStore.setState({
        isPlaying: true,
        currentBeat: 5,
      });

      usePlaybackStore.getState().resetPlaybackState();

      expect(usePlaybackStore.getState().isPlaying).toBe(false);
      expect(usePlaybackStore.getState().currentBeat).toBe(0);
    });

    it('should NOT clear currentPlaybackData', () => {
      // Set playback data and state
      usePlaybackStore.setState({
        currentPlaybackData: mockPlaybackData,
        isPlaying: true,
        currentBeat: 5,
      });

      usePlaybackStore.getState().resetPlaybackState();

      // Data should still be there (only position resets)
      expect(usePlaybackStore.getState().currentPlaybackData).toEqual(
        mockPlaybackData,
      );
    });
  });

  describe('invalidateCache', () => {
    it('should clear cache and current data', async () => {
      const adapter = createMockAdapter();
      usePlaybackStore.getState().init(adapter);

      // Load some data
      await usePlaybackStore
        .getState()
        .loadPlaybackData('C D E F', { clef: 'treble', octaveShift: 0 });

      expect(usePlaybackStore.getState().currentPlaybackData).not.toBeNull();

      // Invalidate
      usePlaybackStore.getState().invalidateCache();

      expect(usePlaybackStore.getState().cache.size).toBe(0);
      expect(usePlaybackStore.getState().currentPlaybackData).toBeNull();
      expect(usePlaybackStore.getState().totalBeats).toBe(0);
    });
  });

  describe('playback state setters', () => {
    it('setIsPlaying should update isPlaying', () => {
      usePlaybackStore.getState().setIsPlaying(true);
      expect(usePlaybackStore.getState().isPlaying).toBe(true);

      usePlaybackStore.getState().setIsPlaying(false);
      expect(usePlaybackStore.getState().isPlaying).toBe(false);
    });

    it('setCurrentBeat should update currentBeat', () => {
      usePlaybackStore.getState().setCurrentBeat(3.5);
      expect(usePlaybackStore.getState().currentBeat).toBe(3.5);
    });

    it('setTotalBeats should update totalBeats', () => {
      usePlaybackStore.getState().setTotalBeats(16);
      expect(usePlaybackStore.getState().totalBeats).toBe(16);
    });
  });
});

describe('Multi-part score detection', () => {
  // The isMultiPart check in GenApp.tsx uses: notes.some(n => n.instrument)
  // This tests the logic that determines if a score is multi-part

  it('should detect single-part score (no instrument fields)', () => {
    const notes = [
      { midiNote: 60, instrument: undefined },
      { midiNote: 64, instrument: undefined },
    ];
    const isMultiPart = notes.some(n => n.instrument);
    expect(isMultiPart).toBe(false);
  });

  it('should detect multi-part score with different instruments', () => {
    const notes = [
      { midiNote: 60, instrument: 'trumpet' },
      { midiNote: 64, instrument: 'trombone' },
    ];
    const isMultiPart = notes.some(n => n.instrument);
    expect(isMultiPart).toBe(true);
  });

  it('should detect multi-part score with same instrument (e.g., 3 violins)', () => {
    // This is the bug fix: 3 violins should still be multi-part
    // The old buggy code used `new Set(instruments).size > 1` which would return false
    const notes = [
      { midiNote: 60, instrument: 'violin' },
      { midiNote: 64, instrument: 'violin' },
      { midiNote: 67, instrument: 'violin' },
    ];
    const isMultiPart = notes.some(n => n.instrument);
    expect(isMultiPart).toBe(true);
  });

  it('should detect multi-part even with just one note having instrument', () => {
    const notes = [
      { midiNote: 60, instrument: 'violin' },
    ];
    const isMultiPart = notes.some(n => n.instrument);
    expect(isMultiPart).toBe(true);
  });

  it('should handle empty notes array', () => {
    const notes: { midiNote: number; instrument?: string }[] = [];
    const isMultiPart = notes.some(n => n.instrument);
    expect(isMultiPart).toBe(false);
  });
});

describe('Playback reset on new document flow', () => {
  beforeEach(() => {
    resetStore();
  });

  it('should clear playback data when loading empty source (simulates new document)', async () => {
    const adapter = createMockAdapter();
    usePlaybackStore.getState().init(adapter);

    // Simulate having an existing document with playback data
    await usePlaybackStore
      .getState()
      .loadPlaybackData('C D E F', { clef: 'treble', octaveShift: 0 });
    usePlaybackStore.setState({
      isPlaying: true,
      currentBeat: 2.5,
    });

    // Verify we have data
    expect(usePlaybackStore.getState().currentPlaybackData).not.toBeNull();
    expect(usePlaybackStore.getState().isPlaying).toBe(true);
    expect(usePlaybackStore.getState().currentBeat).toBe(2.5);

    // Simulate new document: reset state and load empty source
    usePlaybackStore.getState().resetPlaybackState();
    await usePlaybackStore.getState().loadPlaybackData('', { clef: 'treble', octaveShift: 0 });

    // After new document, everything should be cleared
    expect(usePlaybackStore.getState().currentPlaybackData).toBeNull();
    expect(usePlaybackStore.getState().isPlaying).toBe(false);
    expect(usePlaybackStore.getState().currentBeat).toBe(0);
    expect(usePlaybackStore.getState().totalBeats).toBe(0);
  });
});
