// usePlaybackEngine - hook that manages PlaybackEngine instance and highlight sync

import { useRef, useEffect, useCallback } from 'react';
import type { OpenSheetMusicDisplay } from 'opensheetmusicdisplay';
import { PlaybackEngine } from './PlaybackEngine';
import { usePlaybackStore } from './store';
import { useInstrumentStore, INSTRUMENT_TO_SOUNDFONT, INSTRUMENT_PRESETS } from '@/features/instrument';
import { PlaybackHighlightController } from './PlaybackHighlightController';
import { NoteheadColorStrategy } from './highlightStrategy';

interface UsePlaybackEngineOptions {
  osmd: OpenSheetMusicDisplay | null;
  osmdRenderCount: number; // Re-initialize highlight when OSMD re-renders
  /** Optional callback for external sync (e.g., scroll sync, editor cursor sync) */
  onProgress?: (beat: number) => void;
}

interface UsePlaybackEngineReturn {
  play: () => Promise<void>;
  pause: () => void;
  stop: () => void;
  seek: (beat: number) => Promise<void>;
  isReady: boolean;
}

export function usePlaybackEngine({
  osmd,
  osmdRenderCount,
  onProgress,
}: UsePlaybackEngineOptions): UsePlaybackEngineReturn {
  const playbackEngineRef = useRef<PlaybackEngine | null>(null);
  const highlightControllerRef = useRef<PlaybackHighlightController | null>(null);

  // Get state from stores
  const instrumentIndex = useInstrumentStore(s => s.instrumentIndex);
  const {
    currentPlaybackData,
    isLoadingPlayback,
    setIsPlaying,
    setCurrentBeat,
    resetPlaybackState,
  } = usePlaybackStore();

  // Initialize PlaybackEngine
  useEffect(() => {
    if (!playbackEngineRef.current) {
      playbackEngineRef.current = new PlaybackEngine();
    }

    return () => {
      // Don't dispose on every re-render - only on unmount
    };
  }, []);

  // Load instrument when preset changes
  useEffect(() => {
    if (!playbackEngineRef.current) return;

    const currentPreset = INSTRUMENT_PRESETS[instrumentIndex];
    if (currentPreset) {
      const soundfont =
        INSTRUMENT_TO_SOUNDFONT[currentPreset.id] || 'acoustic_grand_piano';
      playbackEngineRef.current.loadInstrument(soundfont).catch((err: unknown) => {
        console.error('Failed to load instrument:', err);
      });
    }
  }, [instrumentIndex]);

  // Initialize highlight controller when OSMD and playback data are ready
  useEffect(() => {
    if (!currentPlaybackData || !osmd || osmdRenderCount === 0) {
      highlightControllerRef.current = null;
      return;
    }

    try {
      const strategy = new NoteheadColorStrategy('#007bff');
      highlightControllerRef.current = new PlaybackHighlightController(
        currentPlaybackData,
        osmd,
        strategy,
      );
    } catch (err) {
      console.error('Failed to initialize highlight controller:', err);
      highlightControllerRef.current = null;
    }

    return () => {
      highlightControllerRef.current?.reset();
    };
  }, [currentPlaybackData, osmd, osmdRenderCount]);

  // Play handler
  const play = useCallback(async () => {
    if (!playbackEngineRef.current || !currentPlaybackData) {
      return;
    }

    try {
      // Ensure instrument is loaded
      const currentPreset = INSTRUMENT_PRESETS[instrumentIndex];
      if (currentPreset) {
        const soundfont =
          INSTRUMENT_TO_SOUNDFONT[currentPreset.id] || 'acoustic_grand_piano';
        await playbackEngineRef.current.loadInstrument(soundfont);
      }

      await playbackEngineRef.current.play(
        currentPlaybackData,
        (beat: number) => {
          setCurrentBeat(beat);
          highlightControllerRef.current?.updateHighlight(beat);
          onProgress?.(beat);
        },
        () => {
          setIsPlaying(false);
          highlightControllerRef.current?.reset();
        },
      );
      setIsPlaying(true);
    } catch (err: unknown) {
      console.error('Playback error:', err);
    }
  }, [currentPlaybackData, instrumentIndex, setCurrentBeat, setIsPlaying, onProgress]);

  // Pause handler
  const pause = useCallback(() => {
    playbackEngineRef.current?.pause();
    highlightControllerRef.current?.reset();
    setIsPlaying(false);
  }, [setIsPlaying]);

  // Stop handler
  const stop = useCallback(() => {
    playbackEngineRef.current?.stop();
    highlightControllerRef.current?.reset();
    resetPlaybackState();
  }, [resetPlaybackState]);

  // Seek handler
  const seek = useCallback(async (beat: number) => {
    if (!playbackEngineRef.current || !currentPlaybackData) return;
    await playbackEngineRef.current.seek(beat, currentPlaybackData);
    setCurrentBeat(beat);
    // Only update OSMD highlights if playback is active - otherwise we're just
    // syncing position from editor cursor changes, which don't need OSMD updates
    // (the editor has its own Monaco-based highlighting)
    const isCurrentlyPlaying = playbackEngineRef.current.getState() === 'playing';
    if (isCurrentlyPlaying) {
      highlightControllerRef.current?.updateHighlight(beat);
    }
  }, [setCurrentBeat, currentPlaybackData]);

  const isReady = !!currentPlaybackData && !isLoadingPlayback;

  return {
    play,
    pause,
    stop,
    seek,
    isReady,
  };
}
