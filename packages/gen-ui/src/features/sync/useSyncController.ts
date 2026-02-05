// Sync controller hook - coordinates bidirectional syncing between editor, sheet music, and playback

import { useCallback, useEffect, useRef, useMemo, useState } from 'react';
import type { OpenSheetMusicDisplay } from 'opensheetmusicdisplay';
import type * as monaco from 'monaco-editor';
import { useSyncStore } from './store';
import { useDocumentStore } from '@/features/document';
import { usePlaybackStore } from '@/features/playback';
import { useMeasurePosition } from '@/features/scroll';
import { DEFAULT_SYNC_CONFIG } from './types';

interface UseSyncControllerOptions {
  osmd: OpenSheetMusicDisplay | null;
  containerRef: React.RefObject<HTMLElement | null>;
  editorRef: React.RefObject<monaco.editor.IStandaloneCodeEditor | null>;
  /** Function to seek playback - passed in to avoid circular hook dependency */
  seekPlayback?: (beat: number) => Promise<void>;
}

interface UseSyncControllerReturn {
  // Editor callbacks
  handleEditorCursorChange: (line: number) => void;

  // Sheet music callbacks
  handleSheetClick: (measureIndex: number) => void;

  // Playback integration
  handlePlaybackProgress: (beat: number) => void;

  // Manual controls
  syncToMeasure: (measureIndex: number) => void;
  syncToBeat: (beat: number) => void;

  // Playback highlight - shows current playing line without moving cursor
  playbackHighlightLine: number | null;
}

export function useSyncController({
  osmd,
  containerRef,
  editorRef,
  seekPlayback,
}: UseSyncControllerOptions): UseSyncControllerReturn {
  // Store state - consume playbackData from store directly
  const lineToMeasure = useDocumentStore(s => s.lineToMeasure);
  const playbackData = usePlaybackStore(s => s.currentPlaybackData);
  const isPlaying = usePlaybackStore(s => s.isPlaying);
  const {
    acquireLock,
    releaseLock,
    editorFollowsPlayback,
    sheetFollowsEditor,
    sheetFollowsPlayback,
    playbackFollowsEditor,
  } = useSyncStore();

  // Measure position utilities
  const { getMeasurePosition, isMeasureVisible } = useMeasurePosition(osmd);

  // Refs for debouncing/throttling
  const editorDebounceRef = useRef<NodeJS.Timeout | null>(null);
  const lastPlaybackUpdateRef = useRef<number>(0);
  const lastSyncedMeasureRef = useRef<number>(-1);
  const lastUserScrollRef = useRef<number>(0);

  // Playback highlight line - shows current playing line without moving cursor
  const [playbackHighlightLine, setPlaybackHighlightLine] = useState<number | null>(null);

  // Build reverse mapping: measure (0-indexed) → line (1-indexed)
  const measureToLine = useMemo(() => {
    const map = new Map<number, number>();
    if (lineToMeasure) {
      for (const [lineStr, measure] of Object.entries(lineToMeasure)) {
        const line = parseInt(lineStr, 10);
        // Keep the first (lowest) line number for each measure
        if (!map.has(measure)) {
          map.set(measure, line);
        }
      }
    }
    return map;
  }, [lineToMeasure]);

  // Convert beat to measure index using playback data
  const beatToMeasure = useCallback(
    (beat: number): number => {
      if (!playbackData?.notes.length) return 0;

      // Sort notes by start time for binary search
      const sortedNotes = [...playbackData.notes].sort(
        (a, b) => a.startTime - b.startTime
      );

      // Find the note that contains this beat or the last note before it
      let result = sortedNotes[0];
      for (const note of sortedNotes) {
        if (note.startTime <= beat) {
          result = note;
        } else {
          break;
        }
      }

      return result.measureNumber - 1; // Convert 1-indexed to 0-indexed
    },
    [playbackData]
  );

  // Convert measure to beat using playback data
  const measureToBeat = useCallback(
    (measureIndex: number): number => {
      if (!playbackData?.notes.length) return 0;

      const measureNumber = measureIndex + 1; // Convert to 1-indexed
      const firstNote = playbackData.notes.find(
        n => n.measureNumber === measureNumber
      );

      if (firstNote) {
        return firstNote.startTime;
      }

      // Estimate if no note in that measure - look for notes before/after
      const sortedNotes = [...playbackData.notes].sort(
        (a, b) => a.startTime - b.startTime
      );

      // Find the last note before this measure
      let lastBefore = sortedNotes[0];
      for (const note of sortedNotes) {
        if (note.measureNumber < measureNumber) {
          lastBefore = note;
        } else {
          break;
        }
      }

      // Estimate 4 beats per measure from the last known note
      const beatDiff = (measureNumber - lastBefore.measureNumber) * 4;
      return lastBefore.startTime + beatDiff;
    },
    [playbackData]
  );

  // Scroll sheet music to a measure
  const scrollToMeasure = useCallback(
    (measureIndex: number, behavior: 'smooth' | 'instant') => {
      const container = containerRef.current;
      if (!container) return;

      // Check if user recently scrolled manually
      const now = Date.now();
      if (now - lastUserScrollRef.current < DEFAULT_SYNC_CONFIG.lockTimeoutMs * 20) {
        return;
      }

      // Skip if we already scrolled to this measure (for instant scrolls during playback)
      if (behavior === 'instant' && measureIndex === lastSyncedMeasureRef.current) {
        return;
      }

      const pos = getMeasurePosition(measureIndex);
      if (!pos) return;

      // Skip if already visible (for smooth scrolling)
      if (behavior === 'smooth' && isMeasureVisible(measureIndex, container, 0.15)) {
        lastSyncedMeasureRef.current = measureIndex;
        return;
      }

      // Calculate target scroll position with margin
      const marginPx = container.clientHeight * 0.15;
      const targetTop = Math.max(0, pos.y - marginPx);

      container.scrollTo({
        top: targetTop,
        behavior: behavior === 'smooth' ? 'smooth' : 'auto',
      });

      lastSyncedMeasureRef.current = measureIndex;
    },
    [containerRef, getMeasurePosition, isMeasureVisible]
  );

  // Move editor cursor to a line
  const moveEditorCursor = useCallback(
    (line: number) => {
      const editor = editorRef.current;
      if (!editor) return;

      const currentLine = editor.getPosition()?.lineNumber;
      if (currentLine === line) return;

      const position = { lineNumber: line, column: 1 };
      editor.setPosition(position);
      editor.revealLineInCenter(line);
    },
    [editorRef]
  );

  // Handle editor cursor change - syncs sheet + playback
  const handleEditorCursorChange = useCallback(
    (line: number) => {
      // Don't sync from editor if playback is driving
      if (isPlaying) return;

      // Clear previous debounce
      if (editorDebounceRef.current) {
        clearTimeout(editorDebounceRef.current);
      }

      editorDebounceRef.current = setTimeout(() => {
        if (!lineToMeasure) return;

        const measureIndex = lineToMeasure[line];
        if (measureIndex === undefined) return;

        // Acquire lock to prevent feedback
        if (!acquireLock('editor')) return;

        // Sync sheet music
        if (sheetFollowsEditor) {
          scrollToMeasure(measureIndex, 'smooth');
        }

        // Sync playback position (seek to measure start)
        if (playbackFollowsEditor && seekPlayback) {
          const beat = measureToBeat(measureIndex);
          seekPlayback(beat);
        }

        // Release lock after a short delay
        setTimeout(releaseLock, 50);
      }, DEFAULT_SYNC_CONFIG.editorDebounceMs);
    },
    [
      isPlaying,
      lineToMeasure,
      acquireLock,
      releaseLock,
      sheetFollowsEditor,
      playbackFollowsEditor,
      scrollToMeasure,
      measureToBeat,
      seekPlayback,
    ]
  );

  // Handle playback progress - syncs sheet + editor
  const handlePlaybackProgress = useCallback(
    (beat: number) => {
      const now = performance.now();

      // Throttle updates
      if (now - lastPlaybackUpdateRef.current < DEFAULT_SYNC_CONFIG.playbackThrottleMs) {
        return;
      }
      lastPlaybackUpdateRef.current = now;

      // Calculate current measure
      const measureIndex = beatToMeasure(beat);

      // Skip if same measure (optimization)
      if (measureIndex === lastSyncedMeasureRef.current) return;

      // Sync sheet music
      if (sheetFollowsPlayback) {
        scrollToMeasure(measureIndex, 'instant');
      }

      // Update playback highlight line (instead of moving cursor)
      if (editorFollowsPlayback) {
        const line = measureToLine.get(measureIndex);
        if (line !== undefined) {
          setPlaybackHighlightLine(line);
        }
      }

      lastSyncedMeasureRef.current = measureIndex;
    },
    [
      beatToMeasure,
      acquireLock,
      releaseLock,
      sheetFollowsPlayback,
      editorFollowsPlayback,
      scrollToMeasure,
      moveEditorCursor,
      measureToLine,
    ]
  );

  // Handle sheet click - syncs editor cursor (playback seek handled by useMeasureClick)
  const handleSheetClick = useCallback(
    (measureIndex: number) => {
      // Don't sync editor cursor during playback - it could trigger playback seeks
      if (isPlaying) return;

      if (!acquireLock('sheet')) return;

      // Update editor cursor
      const line = measureToLine.get(measureIndex);
      if (line !== undefined) {
        moveEditorCursor(line);
      }

      setTimeout(releaseLock, 50);
    },
    [isPlaying, acquireLock, releaseLock, measureToLine, moveEditorCursor]
  );

  // Manual sync to measure
  const syncToMeasure = useCallback(
    (measureIndex: number) => {
      // Don't allow manual sync during playback
      if (isPlaying) return;

      scrollToMeasure(measureIndex, 'smooth');

      const line = measureToLine.get(measureIndex);
      if (line !== undefined) {
        moveEditorCursor(line);
      }
    },
    [isPlaying, scrollToMeasure, measureToLine, moveEditorCursor]
  );

  // Manual sync to beat
  const syncToBeat = useCallback(
    (beat: number) => {
      // Don't allow manual sync during playback
      if (isPlaying) return;

      const measureIndex = beatToMeasure(beat);
      scrollToMeasure(measureIndex, 'instant');

      const line = measureToLine.get(measureIndex);
      if (line !== undefined) {
        moveEditorCursor(line);
      }
    },
    [isPlaying, beatToMeasure, scrollToMeasure, measureToLine, moveEditorCursor]
  );

  // Track user manual scrolls
  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    const handleUserScroll = () => {
      lastUserScrollRef.current = Date.now();
    };

    container.addEventListener('wheel', handleUserScroll, { passive: true });
    container.addEventListener('touchmove', handleUserScroll, { passive: true });

    return () => {
      container.removeEventListener('wheel', handleUserScroll);
      container.removeEventListener('touchmove', handleUserScroll);
    };
  }, [containerRef]);

  // Cleanup debounce timer
  useEffect(() => {
    return () => {
      if (editorDebounceRef.current) {
        clearTimeout(editorDebounceRef.current);
      }
    };
  }, []);

  // Reset sync state when playback starts or stops
  useEffect(() => {
    // Reset on start so first progress update scrolls to current position
    // Reset on stop to clear state
    lastSyncedMeasureRef.current = -1;
    if (isPlaying) {
      // Clear user scroll tracking so playback can scroll immediately
      lastUserScrollRef.current = 0;
    } else {
      setPlaybackHighlightLine(null);
    }
  }, [isPlaying]);

  return {
    handleEditorCursorChange,
    handleSheetClick,
    handlePlaybackProgress,
    syncToMeasure,
    syncToBeat,
    playbackHighlightLine,
  };
}
