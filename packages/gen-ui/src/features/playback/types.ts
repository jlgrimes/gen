// Playback feature types

export type PlaybackState = 'stopped' | 'playing' | 'paused';

// Re-export from adapters for convenience
export type {
  PlaybackData,
  PlaybackNote,
  PlaybackChord,
  PlaybackAdapter,
  PlaybackResult,
  TempoChange,
  SwingType,
  CompileOptions,
} from '@/adapters/types';
