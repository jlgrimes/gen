// Instrument store - manages instrument/transposition settings

import { create } from 'zustand';
import type { Clef } from './types';
import type { InstrumentGroup } from '@/adapters/types';
import {
  INSTRUMENT_PRESETS,
  TRANSPOSE_OPTIONS,
  CUSTOM_PRESET_INDEX,
} from './constants';

interface InstrumentState {
  instrumentIndex: number;
  transposeIndex: number;
  octaveShift: number;
  clef: Clef;
  additionalTranspose: number;
  zoom: number;
  hasRenderedContent: boolean;
}

interface InstrumentActions {
  // Set instrument preset (also updates transpose, octave, clef)
  setInstrument: (index: number) => void;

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

// Helper to get instrument index from URL id
function getInstrumentIndexById(id: string | null): number {
  if (!id) return 0;
  const index = INSTRUMENT_PRESETS.findIndex(p => p.id === id);
  return index >= 0 ? index : 0;
}

export const useInstrumentStore = create<InstrumentStore>((set, _get) => ({
  // Initial state
  instrumentIndex: 0,
  transposeIndex: 0,
  octaveShift: 0,
  clef: 'treble',
  additionalTranspose: 0,
  zoom: 0.75,
  hasRenderedContent: false,

  // Initialize from URL
  initFromUrl: (instrumentId) => {
    const idx = getInstrumentIndexById(instrumentId);
    if (idx < INSTRUMENT_PRESETS.length) {
      const preset = INSTRUMENT_PRESETS[idx];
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
    if (index < INSTRUMENT_PRESETS.length) {
      const preset = INSTRUMENT_PRESETS[index];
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
export function useCurrentInstrumentGroup(): InstrumentGroup | undefined {
  const instrumentIndex = useInstrumentStore(s => s.instrumentIndex);
  if (instrumentIndex >= INSTRUMENT_PRESETS.length) return undefined;
  return INSTRUMENT_PRESETS[instrumentIndex].instrumentGroup;
}

export function useCurrentPreset() {
  const instrumentIndex = useInstrumentStore(s => s.instrumentIndex);
  if (instrumentIndex >= INSTRUMENT_PRESETS.length) return null;
  return INSTRUMENT_PRESETS[instrumentIndex];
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
  return instrumentIndex === CUSTOM_PRESET_INDEX;
}
