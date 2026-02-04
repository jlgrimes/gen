# Playback Feature

Manages audio playback, note highlighting, and playback data caching.

## Files

- `store.ts` - Zustand store for playback data caching and state
- `usePlaybackEngine.ts` - Hook managing PlaybackEngine and highlight sync
- `PlaybackEngine.ts` - Web Audio API + Soundfont playback
- `PlaybackHighlightController.ts` - Coordinates note highlighting with OSMD
- `highlightStrategy.ts` - Pluggable visual effects (color change, etc.)
- `PlaybackControls.tsx` - Play/pause/stop/seek UI
- `types.ts` - PlaybackData, PlaybackNote, etc.
- `index.ts` - Public exports

## State (in store)

- `cache` - Map of cached PlaybackData by source+settings hash
- `currentPlaybackData` - Currently loaded playback data
- `isLoadingPlayback` - Loading state
- `isPlaying` - Playback running
- `currentBeat` - Current playback position
- `totalBeats` - Total duration in beats

## Key Features

- **Caching**: Playback data is cached by source + instrument settings
- **Preloading**: Call `preloadPlaybackData()` to generate data in background
- **Highlight Sync**: Visual note highlighting synced with audio playback

## Dependencies

- **Uses**: `useInstrumentStore` (for soundfont selection)
- **Uses**: OSMD instance (for highlight sync, passed via hook)
- **Uses**: `PlaybackAdapter` (injected via `init()`)
- **Uses**: Shared lib utilities (NoteTimingIndex, OSMDNoteMapper, etc.)
