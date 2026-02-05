// Hook to resolve measure indices to visual positions in OSMD

import { useCallback } from 'react';
import type { OpenSheetMusicDisplay } from 'opensheetmusicdisplay';
import type { MeasurePosition } from './types';

/**
 * Hook to resolve measure indices to visual positions in OSMD.
 * OSMD uses abstract units (roughly 10px per unit at zoom=1).
 */
export function useMeasurePosition(osmd: OpenSheetMusicDisplay | null) {
  /**
   * Get the position information for a specific measure.
   * Returns null if OSMD is not ready or measure doesn't exist.
   *
   * For multi-page layouts, we need to calculate which page the measure is on
   * and add the cumulative page height to get the correct scroll position.
   */
  const getMeasurePosition = useCallback(
    (measureIndex: number): MeasurePosition | null => {
      if (!osmd?.GraphicSheet?.MeasureList) return null;

      const measureList = osmd.GraphicSheet.MeasureList[measureIndex];
      if (!measureList || measureList.length === 0) return null;

      // Get the first staff's measure (determines the Y position for the system)
      const graphicalMeasure = measureList[0];
      if (!graphicalMeasure?.PositionAndShape) return null;

      const pos = graphicalMeasure.PositionAndShape;
      // OSMD uses abstract units; convert to pixels using zoom
      // At zoom=1, roughly 10px per unit
      const zoom = osmd.Zoom;
      const unitToPx = 10 * zoom;

      // For multi-page layouts, positions are relative to the page.
      // We need to find which page this measure is on and add cumulative page heights.
      let pageOffsetY = 0;
      const musicPages = osmd.GraphicSheet?.MusicPages;
      if (musicPages && musicPages.length > 1) {
        // Find which page this measure belongs to by checking the parent system's page
        const parentSystem = graphicalMeasure.ParentStaffLine?.ParentMusicSystem;
        const measurePageNumber = parentSystem?.Parent?.PageNumber;

        if (measurePageNumber !== undefined && measurePageNumber > 1) {
          // Add heights of all previous pages
          for (let i = 0; i < measurePageNumber - 1 && i < musicPages.length; i++) {
            const page = musicPages[i];
            if (page?.PositionAndShape?.Size?.height) {
              pageOffsetY += page.PositionAndShape.Size.height * unitToPx;
            }
          }
        }
      }

      return {
        measureIndex,
        x: pos.AbsolutePosition.x * unitToPx,
        y: pos.AbsolutePosition.y * unitToPx + pageOffsetY,
        width: pos.Size.width * unitToPx,
        height: pos.Size.height * unitToPx,
      };
    },
    [osmd]
  );

  /**
   * Check if a measure is currently visible in the scroll container.
   * @param marginFraction - Optional margin (0-0.5) to consider measure "visible" only if it's
   *                         within the middle portion of the viewport. Default 0 = any visibility counts.
   */
  const isMeasureVisible = useCallback(
    (measureIndex: number, container: HTMLElement, marginFraction = 0): boolean => {
      const pos = getMeasurePosition(measureIndex);
      if (!pos) return false;

      const { scrollTop, clientHeight } = container;
      const measureTop = pos.y;
      const measureBottom = pos.y + pos.height;

      // Apply margin to create a "comfort zone" in the middle of the viewport
      const margin = clientHeight * marginFraction;
      const viewportTop = scrollTop + margin;
      const viewportBottom = scrollTop + clientHeight - margin;

      // Measure is visible if it's within the comfort zone
      return measureBottom >= viewportTop && measureTop <= viewportBottom;
    },
    [getMeasurePosition]
  );

  /**
   * Get the total number of measures in the rendered sheet.
   */
  const getMeasureCount = useCallback((): number => {
    return osmd?.GraphicSheet?.MeasureList?.length ?? 0;
  }, [osmd]);

  /**
   * Get the measure index at a given position (relative to scroll container).
   * Used for click-to-seek functionality.
   *
   * @param x - X position in pixels relative to the scroll container
   * @param y - Y position in pixels relative to the scroll container (including scroll offset)
   * @returns Measure index if found, null otherwise
   */
  const getMeasureAtPosition = useCallback(
    (x: number, y: number): number | null => {
      if (!osmd?.GraphicSheet?.MeasureList) return null;

      const measureCount = osmd.GraphicSheet.MeasureList.length;

      // Search through all measures to find one containing the click point
      for (let i = 0; i < measureCount; i++) {
        const pos = getMeasurePosition(i);
        if (!pos) continue;

        // Check if the click is within this measure's bounding box
        // Use a generous vertical hit area (entire system height)
        if (x >= pos.x && x <= pos.x + pos.width && y >= pos.y && y <= pos.y + pos.height) {
          return i;
        }
      }

      // If no exact match, find the closest measure on the same line (y position)
      // This helps when clicking between measures
      let closestMeasure: number | null = null;
      let closestDistance = Infinity;

      for (let i = 0; i < measureCount; i++) {
        const pos = getMeasurePosition(i);
        if (!pos) continue;

        // Check if click is on the same vertical level (system)
        if (y >= pos.y && y <= pos.y + pos.height) {
          const distance = Math.abs(pos.x + pos.width / 2 - x);
          if (distance < closestDistance) {
            closestDistance = distance;
            closestMeasure = i;
          }
        }
      }

      return closestMeasure;
    },
    [osmd, getMeasurePosition]
  );

  return { getMeasurePosition, isMeasureVisible, getMeasureCount, getMeasureAtPosition };
}
