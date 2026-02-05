// Main scroll controller hook for controlled sheet music scrolling

import { useRef, useCallback, useEffect } from 'react';
import type { OpenSheetMusicDisplay } from 'opensheetmusicdisplay';
import type { ScrollConfig } from './types';
import { DEFAULT_SCROLL_CONFIG } from './types';
import { useMeasurePosition } from './useMeasurePosition';
import { useDocumentStore } from '@/features/document';

interface UseScrollControllerOptions {
  osmd: OpenSheetMusicDisplay | null;
  containerRef: React.RefObject<HTMLElement | null>;
  config?: Partial<ScrollConfig>;
}

export function useScrollController({
  osmd,
  containerRef,
  config: configOverrides,
}: UseScrollControllerOptions) {
  const config = { ...DEFAULT_SCROLL_CONFIG, ...configOverrides };

  // Get lineToMeasure from document store
  const lineToMeasure = useDocumentStore(s => s.lineToMeasure);

  const { getMeasurePosition, isMeasureVisible } = useMeasurePosition(osmd);

  // Track user scroll to temporarily disable auto-scroll
  const lastUserScrollRef = useRef<number>(0);
  const debounceTimerRef = useRef<NodeJS.Timeout | null>(null);
  // Track the last scrolled measure to avoid redundant scrolls
  const lastScrolledMeasureRef = useRef<number>(-1);

  /**
   * Execute scroll to a measure.
   * @param measureIndex - The measure to scroll to
   * @param behavior - Override the default scroll behavior
   */
  const scrollToMeasure = useCallback(
    (measureIndex: number, behavior?: 'smooth' | 'instant') => {
      const container = containerRef.current;
      if (!container || !config.enabled) return;

      // Check if user recently scrolled manually
      const now = Date.now();
      if (now - lastUserScrollRef.current < config.userScrollCooldownMs) {
        return; // Respect user's manual scroll
      }

      // Skip if we already scrolled to this measure
      if (measureIndex === lastScrolledMeasureRef.current) {
        return;
      }

      const pos = getMeasurePosition(measureIndex);
      if (!pos) return;

      const scrollBehavior = behavior ?? config.behavior;

      // Skip if already visible in the middle portion of the viewport (for smooth scrolling to avoid jitter)
      // Use scrollMarginTop as the visibility margin - measure must be within the "comfort zone"
      if (scrollBehavior === 'smooth' && isMeasureVisible(measureIndex, container, config.scrollMarginTop)) {
        lastScrolledMeasureRef.current = measureIndex;
        return;
      }

      // Calculate target scroll position with margin
      const marginPx = container.clientHeight * config.scrollMarginTop;
      const targetTop = Math.max(0, pos.y - marginPx);

      container.scrollTo({
        top: targetTop,
        behavior: scrollBehavior === 'smooth' ? 'smooth' : 'auto',
      });

      lastScrolledMeasureRef.current = measureIndex;
    },
    [osmd, config, containerRef, getMeasurePosition, isMeasureVisible]
  );

  /**
   * Handle scroll target from editor cursor.
   * Debounced to avoid jittery scrolling while typing.
   */
  const scrollToLine = useCallback(
    (lineNumber: number) => {
      if (!lineToMeasure) return;

      const measureIndex = lineToMeasure[lineNumber];
      if (measureIndex === undefined) return;

      // Debounce for editor cursor changes
      if (debounceTimerRef.current) {
        clearTimeout(debounceTimerRef.current);
      }

      debounceTimerRef.current = setTimeout(() => {
        scrollToMeasure(measureIndex, 'smooth');
      }, config.debounceMs);
    },
    [lineToMeasure, scrollToMeasure, config.debounceMs]
  );

  /**
   * Handle scroll target from playback (no debounce, instant scroll).
   * Used during audio playback for real-time following.
   */
  const scrollToPlaybackPosition = useCallback(
    (measureIndex: number) => {
      scrollToMeasure(measureIndex, 'instant');
    },
    [scrollToMeasure]
  );

  /**
   * Reset the scroll tracking state.
   * Call this when the score changes to allow re-scrolling to the same measure.
   */
  const resetScrollState = useCallback(() => {
    lastScrolledMeasureRef.current = -1;
    if (debounceTimerRef.current) {
      clearTimeout(debounceTimerRef.current);
      debounceTimerRef.current = null;
    }
  }, []);

  // Track user manual scrolls (wheel and touch events)
  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    const handleUserScroll = () => {
      lastUserScrollRef.current = Date.now();
    };

    // Only track user-initiated scrolls (not programmatic ones)
    container.addEventListener('wheel', handleUserScroll, { passive: true });
    container.addEventListener('touchmove', handleUserScroll, { passive: true });

    return () => {
      container.removeEventListener('wheel', handleUserScroll);
      container.removeEventListener('touchmove', handleUserScroll);
    };
  }, [containerRef]);

  // Cleanup debounce timer on unmount
  useEffect(() => {
    return () => {
      if (debounceTimerRef.current) {
        clearTimeout(debounceTimerRef.current);
      }
    };
  }, []);

  return {
    scrollToLine,
    scrollToMeasure,
    scrollToPlaybackPosition,
    resetScrollState,
    getMeasurePosition,
    isMeasureVisible,
  };
}
