// Instrument constants - presets, transpose options, etc.

import type {
  InstrumentPreset,
  TransposeOption,
  OctaveOption,
  ClefOption,
  AdditionalTransposeOption,
} from './types';

export const CLEF_OPTIONS: ClefOption[] = [
  { label: 'Treble', value: 'treble' },
  { label: 'Alto', value: 'alto' },
  { label: 'Tenor', value: 'tenor' },
  { label: 'Bass', value: 'bass' },
  { label: 'TAB', value: 'tab' },
];

export const TRANSPOSE_OPTIONS: TransposeOption[] = [
  { label: 'C', halftones: 0 },
  { label: 'Bb', halftones: 2 },
  { label: 'Eb', halftones: 9 },
  { label: 'F', halftones: 7 },
];

export const OCTAVE_OPTIONS: OctaveOption[] = [
  { label: '-2', value: -2 },
  { label: '-1', value: -1 },
  { label: '0', value: 0 },
  { label: '+1', value: 1 },
  { label: '+2', value: 2 },
];

export const ADDITIONAL_TRANSPOSE_OPTIONS: AdditionalTransposeOption[] = [
  { label: '-12', value: -12 },
  { label: '-11', value: -11 },
  { label: '-10', value: -10 },
  { label: '-9', value: -9 },
  { label: '-8', value: -8 },
  { label: '-7', value: -7 },
  { label: '-6', value: -6 },
  { label: '-5', value: -5 },
  { label: '-4', value: -4 },
  { label: '-3', value: -3 },
  { label: '-2', value: -2 },
  { label: '-1', value: -1 },
  { label: '0', value: 0 },
  { label: '+1', value: 1 },
  { label: '+2', value: 2 },
  { label: '+3', value: 3 },
  { label: '+4', value: 4 },
  { label: '+5', value: 5 },
  { label: '+6', value: 6 },
  { label: '+7', value: 7 },
  { label: '+8', value: 8 },
  { label: '+9', value: 9 },
  { label: '+10', value: 10 },
  { label: '+11', value: 11 },
  { label: '+12', value: 12 },
];

export const INSTRUMENT_PRESETS: InstrumentPreset[] = [
  {
    id: 'concert',
    label: 'Treble Clef (Concert)',
    transposeIndex: 0,
    octaveShift: 0,
    clef: 'treble',
  },
  {
    id: 'bass',
    label: 'Bass Clef (Concert)',
    transposeIndex: 0,
    octaveShift: -1,
    clef: 'bass',
  },
  // String instruments
  {
    id: 'violin',
    label: 'Violin',
    transposeIndex: 0,
    octaveShift: 0,
    clef: 'treble',
  },
  {
    id: 'viola',
    label: 'Viola',
    transposeIndex: 0,
    octaveShift: 0,
    clef: 'alto',
  },
  {
    id: 'cello',
    label: 'Cello',
    transposeIndex: 0,
    octaveShift: -1,
    clef: 'bass',
  },
  {
    id: 'double-bass',
    label: 'Double Bass',
    transposeIndex: 0,
    octaveShift: -1,
    clef: 'bass',
  },
  // Wind instruments
  {
    id: 'flute',
    label: 'C Flute/Piccolo',
    transposeIndex: 1,
    octaveShift: 1,
    clef: 'treble',
  },
  {
    id: 'bb',
    label: 'Bb Trumpet/Clarinet/Tenor Sax',
    transposeIndex: 1,
    octaveShift: 0,
    clef: 'treble',
    instrumentGroup: 'bb',
  },
  {
    id: 'eb',
    label: 'Eb Alto/Baritone Sax',
    transposeIndex: 2,
    octaveShift: 0,
    clef: 'treble',
    instrumentGroup: 'eb',
  },
  {
    id: 'f-horn',
    label: 'F French Horn',
    transposeIndex: 3,
    octaveShift: 0,
    clef: 'treble',
  },
  {
    id: 'guitar-tab',
    label: 'Guitar TAB',
    transposeIndex: 0,
    octaveShift: 0,
    clef: 'tab',
  },
];

// Map instrument presets to soundfont instrument names
export const INSTRUMENT_TO_SOUNDFONT: Record<string, string> = {
  concert: 'acoustic_grand_piano',
  bass: 'acoustic_grand_piano',
  violin: 'violin',
  viola: 'viola',
  cello: 'cello',
  'double-bass': 'contrabass',
  flute: 'flute',
  bb: 'trumpet',
  eb: 'alto_sax',
  'f-horn': 'french_horn',
  'guitar-tab': 'acoustic_guitar_nylon',
};

// Index for "Custom" option (after all presets)
export const CUSTOM_PRESET_INDEX = INSTRUMENT_PRESETS.length;

// Key signature utilities for transpose labels
export const KEY_TO_FIFTHS: Record<string, number> = {
  C: 0,
  G: 1,
  D: 2,
  A: 3,
  E: 4,
  B: 5,
  'F#': 6,
  Gb: -6,
  Db: -5,
  Ab: -4,
  Eb: -3,
  Bb: -2,
  F: -1,
  Am: 0,
  Em: 1,
  Bm: 2,
  'F#m': 3,
  'C#m': 4,
  'G#m': 5,
  Dm: -1,
  Gm: -2,
  Cm: -3,
  Fm: -4,
  Bbm: -5,
  Ebm: -6,
};

export const FIFTHS_TO_KEY: Record<string, string> = {
  '-7': 'Cb',
  '-6': 'Gb',
  '-5': 'Db',
  '-4': 'Ab',
  '-3': 'Eb',
  '-2': 'Bb',
  '-1': 'F',
  '0': 'C',
  '1': 'G',
  '2': 'D',
  '3': 'A',
  '4': 'E',
  '5': 'B',
  '6': 'F#',
  '7': 'C#',
};
