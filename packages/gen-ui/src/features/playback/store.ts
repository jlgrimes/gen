// Playback store - manages playback data caching and playback state

import { create } from 'zustand';
import type { PlaybackData, PlaybackAdapter, CompileOptions } from './types';

// Cache key generation
function getCacheKey(source: string, options: CompileOptions): string {
  // Simple hash of source + options for cache lookup
  const optionsStr = JSON.stringify({
    clef: options.clef,
    octaveShift: options.octaveShift,
    instrumentGroup: options.instrumentGroup,
    transposeKey: options.transposeKey,
    additionalTranspose: options.additionalTranspose,
  });
  return `${source.length}_${source.slice(0, 100)}_${optionsStr}`;
}

interface PlaybackStoreState {
  // Cached playback data
  cache: Map<string, PlaybackData>;

  // Current state
  currentPlaybackData: PlaybackData | null;
  isLoadingPlayback: boolean;
  loadError: string | null;

  // Playback position state
  isPlaying: boolean;
  currentBeat: number;
  totalBeats: number;

  // Adapter (set once on init)
  adapter: PlaybackAdapter | null;
}

interface PlaybackStoreActions {
  // Initialization
  init: (adapter: PlaybackAdapter | null) => void;

  // Data loading
  loadPlaybackData: (
    source: string,
    options: CompileOptions,
  ) => Promise<PlaybackData | null>;
  preloadPlaybackData: (source: string, options: CompileOptions) => void;
  invalidateCache: () => void;

  // Playback state (set by PlaybackEngine via hook)
  setIsPlaying: (playing: boolean) => void;
  setCurrentBeat: (beat: number) => void;
  setTotalBeats: (beats: number) => void;
  resetPlaybackState: () => void;
}

export type PlaybackStore = PlaybackStoreState & PlaybackStoreActions;

export const usePlaybackStore = create<PlaybackStore>((set, get) => ({
  // Initial state
  cache: new Map(),
  currentPlaybackData: null,
  isLoadingPlayback: false,
  loadError: null,
  isPlaying: false,
  currentBeat: 0,
  totalBeats: 0,
  adapter: null,

  // Initialize with adapter
  init: adapter => {
    set({ adapter });
  },

  // Load playback data (with caching)
  loadPlaybackData: async (source, options) => {
    const { adapter, cache } = get();
    if (!adapter || !source.trim()) {
      set({ currentPlaybackData: null, totalBeats: 0 });
      return null;
    }

    const cacheKey = getCacheKey(source, options);

    // Check cache first
    if (cache.has(cacheKey)) {
      const cached = cache.get(cacheKey)!;
      const maxBeat = Math.max(
        ...cached.notes.map(n => n.startTime + n.duration),
        0,
      );
      set({
        currentPlaybackData: cached,
        totalBeats: maxBeat,
        loadError: null,
      });
      return cached;
    }

    // Load from adapter
    set({ isLoadingPlayback: true, loadError: null });
    try {
      const result = await adapter.generatePlaybackData(source, options);

      if (result.status === 'success' && result.data) {
        const data = result.data;
        const maxBeat = Math.max(
          ...data.notes.map(n => n.startTime + n.duration),
          0,
        );

        // Update cache
        const newCache = new Map(get().cache);
        newCache.set(cacheKey, data);

        // Limit cache size (keep last 10 entries)
        if (newCache.size > 10) {
          const firstKey = newCache.keys().next().value;
          if (firstKey) newCache.delete(firstKey);
        }

        set({
          cache: newCache,
          currentPlaybackData: data,
          totalBeats: maxBeat,
          isLoadingPlayback: false,
        });
        return data;
      } else {
        console.error('Playback data generation failed:', result);
        set({
          currentPlaybackData: null,
          isLoadingPlayback: false,
          loadError: result.error?.message || 'Failed to generate playback data',
        });
        return null;
      }
    } catch (err) {
      console.error('Failed to generate playback data:', err);
      set({
        currentPlaybackData: null,
        isLoadingPlayback: false,
        loadError: String(err),
      });
      return null;
    }
  },

  // Preload playback data in background (fire and forget)
  preloadPlaybackData: (source, options) => {
    const { adapter, cache } = get();
    if (!adapter || !source.trim()) return;

    const cacheKey = getCacheKey(source, options);

    // Already cached or loading
    if (cache.has(cacheKey) || get().isLoadingPlayback) return;

    // Load in background
    get().loadPlaybackData(source, options);
  },

  // Clear cache (call when source changes significantly)
  invalidateCache: () => {
    set({
      cache: new Map(),
      currentPlaybackData: null,
      totalBeats: 0,
    });
  },

  // Playback state setters (called by usePlaybackEngine hook)
  setIsPlaying: playing => set({ isPlaying: playing }),
  setCurrentBeat: beat => set({ currentBeat: beat }),
  setTotalBeats: beats => set({ totalBeats: beats }),
  resetPlaybackState: () =>
    set({
      isPlaying: false,
      currentBeat: 0,
    }),
}));
