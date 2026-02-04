// Instrument feature types

import type { InstrumentGroup } from '@/adapters/types';

export type Clef = 'treble' | 'bass' | 'alto' | 'tenor' | 'tab';

export interface InstrumentPreset {
  id: string;
  label: string;
  transposeIndex: number;
  octaveShift: number;
  clef: Clef;
  instrumentGroup?: InstrumentGroup;
}

export interface TransposeOption {
  label: string;
  halftones: number;
}

export interface OctaveOption {
  label: string;
  value: number;
}

export interface ClefOption {
  label: string;
  value: Clef;
}

export interface AdditionalTransposeOption {
  label: string;
  value: number;
}
