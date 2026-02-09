// Playback feature public API
// Manages audio playback, highlighting, and playback data caching

export { usePlaybackStore } from './store';
export type { PlaybackStore } from './store';

export { useAudioStore } from './audioStore';
export type { AudioStore } from './audioStore';

export { usePlaybackEngine } from './usePlaybackEngine';

export { PlaybackControls } from './PlaybackControls';
export { PlaybackEngine } from './PlaybackEngine';
export { PlaybackHighlightController } from './PlaybackHighlightController';
export { HighlightStrategy, NoteheadColorStrategy } from './highlightStrategy';

export type {
  PlaybackState,
  PlaybackData,
  PlaybackNote,
  PlaybackChord,
  PlaybackAdapter,
  PlaybackResult,
} from './types';
