// Instrument store - manages instrument/transposition settings

import { create } from 'zustand';
import type { Clef } from './types';
import type { InstrumentGroup, InstrumentInfo } from '@/adapters/types';
import { TRANSPOSE_OPTIONS } from './constants';

interface InstrumentState {
  // Instruments loaded from Rust
  instruments: InstrumentInfo[];
  instrumentsLoaded: boolean;

  // Current selection
  instrumentIndex: number;
  transposeIndex: number;
  octaveShift: number;
  clef: Clef;
  additionalTranspose: number;
  zoom: number;
  hasRenderedContent: boolean;
}

interface InstrumentActions {
  // Load instruments from Rust
  setInstruments: (instruments: InstrumentInfo[]) => void;

  // Set instrument preset (also updates transpose, octave, clef)
  setInstrument: (index: number) => void;

  // Set instrument by ID (e.g., "trumpet", "violin")
  setInstrumentById: (id: string) => void;

  // Individual setting changes (switches to Custom if needed)
  setTransposeIndex: (index: number) => void;
  setOctaveShift: (shift: number) => void;
  setClef: (clef: Clef) => void;
  setAdditionalTranspose: (semitones: number) => void;
  setZoom: (zoom: number) => void;
  setHasRenderedContent: (hasContent: boolean) => void;

  // Initialize from URL params
  initFromUrl: (instrumentId: string | null) => void;
}

export type InstrumentStore = InstrumentState & InstrumentActions;

export const useInstrumentStore = create<InstrumentStore>((set, get) => ({
  // Initial state
  instruments: [],
  instrumentsLoaded: false,
  instrumentIndex: 0,
  transposeIndex: 0,
  octaveShift: 0,
  clef: 'treble',
  additionalTranspose: 0,
  zoom: 0.75,
  hasRenderedContent: false,

  // Load instruments from Rust
  setInstruments: (instruments) => {
    set({ instruments, instrumentsLoaded: true });
  },

  // Initialize from URL
  initFromUrl: (instrumentId) => {
    const { instruments } = get();
    if (!instrumentId || instruments.length === 0) return;
    const idx = instruments.findIndex(p => p.id === instrumentId);
    if (idx >= 0) {
      const preset = instruments[idx];
      set({
        instrumentIndex: idx,
        transposeIndex: preset.transposeIndex,
        octaveShift: preset.octaveShift,
        clef: preset.clef,
      });
    }
  },

  // Set instrument preset
  setInstrument: (index) => {
    const { instruments } = get();
    if (index < instruments.length) {
      const preset = instruments[index];
      set({
        instrumentIndex: index,
        transposeIndex: preset.transposeIndex,
        octaveShift: preset.octaveShift,
        clef: preset.clef,
      });
    } else {
      // Custom preset - just set the index, keep current settings
      set({ instrumentIndex: index });
    }
  },

  // Set instrument by ID (e.g., "trumpet", "violin")
  setInstrumentById: (id) => {
    const { instruments, setInstrument } = get();
    const idx = instruments.findIndex(p => p.id.toLowerCase() === id.toLowerCase());
    if (idx >= 0) {
      setInstrument(idx);
    }
  },

  // Individual setters (these don't auto-switch to Custom anymore
  // since the UI handles that logic)
  setTransposeIndex: (index) => set({ transposeIndex: index }),
  setOctaveShift: (shift) => set({ octaveShift: shift }),
  setClef: (clef) => set({ clef }),
  setAdditionalTranspose: (semitones) =>
    set({ additionalTranspose: semitones }),
  setZoom: (zoom) => set({ zoom }),
  setHasRenderedContent: (hasContent) => set({ hasRenderedContent: hasContent }),
}));

// Derived state selectors
export function useInstruments(): InstrumentInfo[] {
  return useInstrumentStore(s => s.instruments);
}

export function useInstrumentsLoaded(): boolean {
  return useInstrumentStore(s => s.instrumentsLoaded);
}

export function useCurrentInstrumentGroup(): InstrumentGroup | undefined {
  const instrumentIndex = useInstrumentStore(s => s.instrumentIndex);
  const instruments = useInstrumentStore(s => s.instruments);
  if (instrumentIndex >= instruments.length) return undefined;
  return instruments[instrumentIndex]?.instrumentGroup ?? undefined;
}

export function useCurrentPreset(): InstrumentInfo | null {
  const instrumentIndex = useInstrumentStore(s => s.instrumentIndex);
  const instruments = useInstrumentStore(s => s.instruments);
  if (instrumentIndex >= instruments.length) return null;
  return instruments[instrumentIndex];
}

export function useTransposeKey(): 'C' | 'Bb' | 'Eb' | 'F' | undefined {
  const transposeIndex = useInstrumentStore(s => s.transposeIndex);
  return TRANSPOSE_OPTIONS[transposeIndex]?.label as
    | 'C'
    | 'Bb'
    | 'Eb'
    | 'F'
    | undefined;
}

export function useIsCustomPreset(): boolean {
  const instrumentIndex = useInstrumentStore(s => s.instrumentIndex);
  const instruments = useInstrumentStore(s => s.instruments);
  return instrumentIndex >= instruments.length;
}

// Custom preset index is dynamic now (after all loaded instruments)
export function useCustomPresetIndex(): number {
  const instruments = useInstrumentStore(s => s.instruments);
  return instruments.length;
}
