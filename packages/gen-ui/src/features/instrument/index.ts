// Instrument feature public API
// Manages instrument presets, transposition, and clef settings

export {
  useInstrumentStore,
  useInstruments,
  useInstrumentsLoaded,
  useCurrentInstrumentGroup,
  useCurrentPreset,
  useTransposeKey,
  useIsCustomPreset,
  useCustomPresetIndex,
} from './store';
export type { InstrumentStore } from './store';

export { InstrumentToolbar, ZoomPlaybackControls } from './InstrumentToolbar';

export type { Clef, InstrumentPreset } from './types';

export {
  TRANSPOSE_OPTIONS,
  OCTAVE_OPTIONS,
  CLEF_OPTIONS,
  ADDITIONAL_TRANSPOSE_OPTIONS,
} from './constants';

export {
  parseKeySignatureFromSource,
  getTransposedKeyInfo,
  parseModPointsFromSource,
  updateSourceWithModPoint,
  getModPointsForGroup,
} from './utils';
export type { ModPoint, ModPoints } from './utils';
