// Audio store - manages shared AudioContext and instrument cache

import { create } from 'zustand';
import Soundfont from 'soundfont-player';

type InstrumentPlayer = Awaited<ReturnType<typeof Soundfont.instrument>>;

interface AudioStoreState {
  audioContext: AudioContext | null;
  // Map of instrument name -> loading promise (deduplicates concurrent requests)
  instrumentCache: Map<string, Promise<InstrumentPlayer>>;
  // Track which instruments are fully loaded (for UI state)
  loadedInstruments: Set<string>;
  // Track loading state for UI
  isLoadingInstruments: boolean;
  // Track loading progress for UI (instruments currently being loaded for the current song)
  instrumentsToLoad: string[];
  instrumentsLoaded: number;
}

interface AudioStoreActions {
  // Get or create the shared AudioContext
  getAudioContext: () => AudioContext;
  // Get an instrument (loads if not cached)
  getInstrument: (name: string) => Promise<InstrumentPlayer>;
  // Preload multiple instruments in parallel (fire and forget)
  preloadInstruments: (names: string[]) => void;
  // Check if an instrument is loaded
  isInstrumentLoaded: (name: string) => boolean;
  // Resume audio context (needed for browser autoplay policy)
  resumeAudioContext: () => Promise<void>;
  // Stop all instruments (for pause/stop)
  stopAllInstruments: () => void;
}

export type AudioStore = AudioStoreState & AudioStoreActions;

export const useAudioStore = create<AudioStore>((set, get) => ({
  audioContext: null,
  instrumentCache: new Map(),
  loadedInstruments: new Set(),
  isLoadingInstruments: false,
  instrumentsToLoad: [],
  instrumentsLoaded: 0,

  getAudioContext: () => {
    const { audioContext } = get();
    if (audioContext && audioContext.state !== 'closed') {
      return audioContext;
    }
    // Create new context
    const newContext = new AudioContext();
    set({ audioContext: newContext });
    // If we had to create a new context, clear the instrument cache
    // (instruments are tied to their context)
    if (audioContext) {
      set({
        instrumentCache: new Map(),
        loadedInstruments: new Set(),
      });
    }
    return newContext;
  },

  getInstrument: async (name: string) => {
    const { instrumentCache, getAudioContext } = get();

    // Return cached promise if exists (deduplicates concurrent requests)
    if (instrumentCache.has(name)) {
      return instrumentCache.get(name)!;
    }

    // Start loading
    const context = getAudioContext();
    const loadPromise = Soundfont.instrument(context, name as Parameters<typeof Soundfont.instrument>[1], {
      soundfont: 'MusyngKite',
    }).then(instrument => {
      // Mark as loaded when done
      set(state => ({
        loadedInstruments: new Set([...state.loadedInstruments, name]),
      }));
      return instrument;
    });

    // Cache the promise immediately
    set(state => ({
      instrumentCache: new Map(state.instrumentCache).set(name, loadPromise),
    }));

    return loadPromise;
  },

  preloadInstruments: (names: string[]) => {
    const { getInstrument, loadedInstruments } = get();

    // Filter to only unloaded instruments
    const toLoad = names.filter(name => !loadedInstruments.has(name));
    if (toLoad.length === 0) {
      // All already loaded
      set({ isLoadingInstruments: false, instrumentsToLoad: [], instrumentsLoaded: 0 });
      return;
    }

    set({
      isLoadingInstruments: true,
      instrumentsToLoad: toLoad,
      instrumentsLoaded: 0,
    });

    // Load all in parallel, tracking progress
    let loaded = 0;
    const loadPromises = toLoad.map(name =>
      getInstrument(name).then(instrument => {
        loaded++;
        set({ instrumentsLoaded: loaded });
        return instrument;
      })
    );

    Promise.all(loadPromises)
      .then(() => {
        set({ isLoadingInstruments: false, instrumentsToLoad: [], instrumentsLoaded: 0 });
      })
      .catch(err => {
        console.error('Failed to preload instruments:', err);
        set({ isLoadingInstruments: false, instrumentsToLoad: [], instrumentsLoaded: 0 });
      });
  },

  isInstrumentLoaded: (name: string) => {
    return get().loadedInstruments.has(name);
  },

  resumeAudioContext: async () => {
    const context = get().getAudioContext();
    if (context.state === 'suspended') {
      await context.resume();
    }
  },

  stopAllInstruments: () => {
    const { instrumentCache } = get();
    // Stop all loaded instruments
    for (const promise of instrumentCache.values()) {
      promise.then(instrument => instrument.stop()).catch(() => {});
    }
  },
}));
