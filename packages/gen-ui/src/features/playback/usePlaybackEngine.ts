// usePlaybackEngine - hook that manages PlaybackEngine instance and highlight sync

import { useRef, useEffect, useCallback } from 'react';
import type { OpenSheetMusicDisplay } from 'opensheetmusicdisplay';
import { PlaybackEngine } from './PlaybackEngine';
import { usePlaybackStore } from './store';
import { useAudioStore } from './audioStore';
import { useCurrentPreset } from '@/features/instrument';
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
  const currentPreset = useCurrentPreset();
  const {
    currentPlaybackData,
    isLoadingPlayback,
    setIsPlaying,
    setCurrentBeat,
    resetPlaybackState,
  } = usePlaybackStore();

  const { preloadInstruments, isLoadingInstruments } = useAudioStore();

  // Initialize PlaybackEngine
  useEffect(() => {
    if (!playbackEngineRef.current) {
      playbackEngineRef.current = new PlaybackEngine();
    }

    return () => {
      // Don't dispose on every re-render - only on unmount
    };
  }, []);

  // Set default instrument and preload when preset changes
  useEffect(() => {
    if (!playbackEngineRef.current) return;

    const soundfont = currentPreset?.soundfontId || 'acoustic_grand_piano';
    playbackEngineRef.current.setDefaultInstrument(soundfont);

    // Preload the default instrument
    preloadInstruments([soundfont, 'acoustic_grand_piano']);
  }, [currentPreset, preloadInstruments]);

  // Preload all instruments when playback data changes
  useEffect(() => {
    if (!currentPlaybackData) return;

    // Collect all unique instruments from the playback data
    const instruments = new Set<string>();
    for (const note of currentPlaybackData.notes) {
      if (note.instrument) {
        instruments.add(note.instrument);
      }
    }
    // Always include piano for chords
    instruments.add('acoustic_grand_piano');

    // Also include the current preset instrument
    if (currentPreset?.soundfontId) {
      instruments.add(currentPreset.soundfontId);
    }

    // Preload all instruments in the background
    preloadInstruments(Array.from(instruments));
  }, [currentPlaybackData, currentPreset, preloadInstruments]);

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

  // Play handler - instruments should already be preloaded, so this should be instant
  const play = useCallback(async () => {
    if (!playbackEngineRef.current || !currentPlaybackData) {
      return;
    }

    try {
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
  }, [currentPlaybackData, setCurrentBeat, setIsPlaying, onProgress]);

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

  // Ready when playback data is loaded AND instruments are loaded
  const isReady = !!currentPlaybackData && !isLoadingPlayback && !isLoadingInstruments;

  return {
    play,
    pause,
    stop,
    seek,
    isReady,
  };
}
