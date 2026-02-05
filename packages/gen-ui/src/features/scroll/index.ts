// Controlled scrolling feature - scroll sheet music based on editor cursor or playback position

export { useScrollController } from './useScrollController';
export { useMeasurePosition } from './useMeasurePosition';
export { useMeasureClick } from './useMeasureClick';
export type {
  ScrollSource,
  ScrollConfig,
  MeasurePosition,
} from './types';
export { DEFAULT_SCROLL_CONFIG } from './types';
