// Hook to handle click-to-seek on sheet music
// Maps click position to measure, then measure to playback beat

import { useCallback, useEffect, type RefObject } from 'react';
import type { OpenSheetMusicDisplay } from 'opensheetmusicdisplay';
import { useMeasurePosition } from './useMeasurePosition';
import type { PlaybackData } from '@/adapters/types';

interface UseMeasureClickOptions {
  osmd: OpenSheetMusicDisplay | null;
  containerRef: RefObject<HTMLDivElement | null>;
  scrollRef: RefObject<HTMLDivElement | null>;
  playbackData: PlaybackData | null;
  onSeek: (beat: number) => void;
  /** Optional callback when a measure is clicked (for editor cursor sync) */
  onMeasureClick?: (measureIndex: number) => void;
}

/**
 * Hook to enable click-to-seek on sheet music.
 * When user clicks on a measure, playback seeks to the start of that measure.
 */
export function useMeasureClick({
  osmd,
  containerRef,
  scrollRef,
  playbackData,
  onSeek,
  onMeasureClick,
}: UseMeasureClickOptions) {
  const { getMeasureAtPosition } = useMeasurePosition(osmd);

  /**
   * Convert a measure index to the beat at the start of that measure.
   * Uses playback data to find the first note in that measure.
   */
  const measureToBeat = useCallback(
    (measureIndex: number): number => {
      if (!playbackData?.notes.length) return 0;

      // Find the first note in the target measure
      // measureNumber in PlaybackNote is 1-indexed
      const measureNumber = measureIndex + 1;
      const firstNote = playbackData.notes.find(n => n.measureNumber === measureNumber);

      if (firstNote) {
        return firstNote.startTime;
      }

      // If no note found in that measure (e.g., rest measure), estimate based on time signature
      // Look for a note in a later measure and work backwards
      for (let i = measureNumber + 1; i <= measureNumber + 10; i++) {
        const laterNote = playbackData.notes.find(n => n.measureNumber === i);
        if (laterNote) {
          // Estimate: assume 4 beats per measure (common time)
          // This is approximate but better than nothing
          const beatsPerMeasure = 4;
          return laterNote.startTime - (i - measureNumber) * beatsPerMeasure;
        }
      }

      // Fallback: if we have notes, estimate based on first note's position
      if (playbackData.notes.length > 0) {
        const firstNote = playbackData.notes[0];
        const beatsPerMeasure = 4;
        return (measureNumber - firstNote.measureNumber) * beatsPerMeasure + firstNote.startTime;
      }

      return 0;
    },
    [playbackData]
  );

  const handleClick = useCallback(
    (event: MouseEvent) => {
      if (!osmd || !containerRef.current || !scrollRef.current) return;

      // Get click position relative to the sheet music container
      const containerRect = containerRef.current.getBoundingClientRect();
      const scrollContainer = scrollRef.current;

      // Position relative to container, accounting for scroll
      const x = event.clientX - containerRect.left;
      const y = event.clientY - containerRect.top + scrollContainer.scrollTop;

      // Find measure at this position
      const measureIndex = getMeasureAtPosition(x, y);
      if (measureIndex === null) return;

      // Convert measure to beat
      const beat = measureToBeat(measureIndex);

      // Seek playback
      onSeek(beat);

      // Notify sync controller for editor cursor sync
      onMeasureClick?.(measureIndex);
    },
    [osmd, containerRef, scrollRef, getMeasureAtPosition, measureToBeat, onSeek, onMeasureClick]
  );

  // Attach click listener to container
  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    container.addEventListener('click', handleClick);
    return () => container.removeEventListener('click', handleClick);
  }, [containerRef, handleClick]);
}
