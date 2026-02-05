// Controlled scrolling types

/** Source of a scroll request */
export type ScrollSource = 'editor' | 'playback' | 'user';

/** Configuration for scroll behavior */
export interface ScrollConfig {
  /** Enable/disable auto-scrolling */
  enabled: boolean;
  /** Smooth vs instant scroll */
  behavior: 'smooth' | 'instant';
  /** Debounce time in ms (for editor cursor changes) */
  debounceMs: number;
  /** Pause auto-scroll when user manually scrolls (cooldown period) */
  userScrollCooldownMs: number;
  /** Vertical offset from top when scrolling to measure (percentage of viewport) */
  scrollMarginTop: number;
}

/** Position information for a measure in the rendered sheet music */
export interface MeasurePosition {
  measureIndex: number;
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Default scroll configuration */
export const DEFAULT_SCROLL_CONFIG: ScrollConfig = {
  enabled: true,
  behavior: 'smooth',
  debounceMs: 150,
  userScrollCooldownMs: 2000,
  scrollMarginTop: 0.15, // 15% from top
};
