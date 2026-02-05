// Instrument feature public API
// Manages instrument presets, transposition, and clef settings

export {
  useInstrumentStore,
  useCurrentInstrumentGroup,
  useCurrentPreset,
  useTransposeKey,
  useIsCustomPreset,
} from './store';
export type { InstrumentStore } from './store';

export { InstrumentToolbar, ZoomPlaybackControls } from './InstrumentToolbar';

export type { Clef, InstrumentPreset } from './types';

export {
  INSTRUMENT_PRESETS,
  TRANSPOSE_OPTIONS,
  OCTAVE_OPTIONS,
  CLEF_OPTIONS,
  ADDITIONAL_TRANSPOSE_OPTIONS,
  INSTRUMENT_TO_SOUNDFONT,
  CUSTOM_PRESET_INDEX,
} from './constants';

export {
  parseKeySignatureFromSource,
  getTransposedKeyInfo,
  parseModPointsFromSource,
  updateSourceWithModPoint,
  getModPointsForGroup,
} from './utils';
export type { ModPoint, ModPoints } from './utils';
