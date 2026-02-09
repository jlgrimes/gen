// useOSMD - hook that manages OSMD instance and rendering

import { useRef, useEffect, useCallback, useState } from 'react';
import {
  OpenSheetMusicDisplay,
  TransposeCalculator,
  MusicSheetCalculator,
} from 'opensheetmusicdisplay';
import { useDocumentStore } from '@/features/document';
import {
  useInstrumentStore,
  useCurrentInstrumentGroup,
  useTransposeKey,
} from '@/features/instrument';
import type { CompilerAdapter, CompileError } from './types';

// Initialize OSMD's transpose calculator (done once)
MusicSheetCalculator.transposeCalculator = new TransposeCalculator();

// Compilation cache to avoid redundant IPC calls
type CacheEntry = { xml: string; lineToMeasure?: Record<number, number> } | { error: CompileError };
const compilationCache = new Map<string, CacheEntry>();
const MAX_CACHE_SIZE = 15;

function getCacheKey(source: string, options: object): string {
  return `${source}__${JSON.stringify(options)}`;
}

interface UseOSMDOptions {
  containerRef: React.RefObject<HTMLDivElement>;
  compiler: CompilerAdapter;
  /** Optional source override - if provided, uses this instead of store's genSource */
  source?: string;
}

// Calculate average notes per measure across all parts
function getAverageNotesPerMeasure(sheet: OpenSheetMusicDisplay['Sheet']): number {
  if (!sheet?.SourceMeasures?.length) return 0;

  let totalNotes = 0;
  for (const measure of sheet.SourceMeasures) {
    // VerticalSourceStaffEntryContainers contains all entries at each beat position
    for (const container of measure.VerticalSourceStaffEntryContainers) {
      if (!container?.StaffEntries) continue;
      for (const staffEntry of container.StaffEntries) {
        if (!staffEntry?.VoiceEntries) continue;
        for (const voiceEntry of staffEntry.VoiceEntries) {
          // Count non-rest notes
          totalNotes += voiceEntry.Notes?.filter(n => !n.isRest()).length ?? 0;
        }
      }
    }
  }

  return totalNotes / sheet.SourceMeasures.length;
}

// Calculate default zoom based on number of parts and note density
function getDefaultZoom(sheet: OpenSheetMusicDisplay['Sheet']): number {
  const partCount = sheet?.Parts?.length ?? 1;
  const avgNotesPerMeasure = getAverageNotesPerMeasure(sheet);

  // Base zoom from part count
  let baseZoom: number;
  if (partCount <= 1) baseZoom = 0.75;
  else if (partCount === 2) baseZoom = 0.65;
  else if (partCount === 3) baseZoom = 0.55;
  else if (partCount === 4) baseZoom = 0.45;
  else baseZoom = Math.max(0.3, 0.75 - (partCount - 1) * 0.1);

  // Adjust for note density
  // ~4-8 notes/measure is sparse (simple melodies) - no adjustment
  // ~12-20 notes/measure is moderate - slight reduction
  // ~24+ notes/measure is dense (fast passages, tuplets) - more reduction
  let densityFactor = 1.0;
  if (avgNotesPerMeasure > 24) {
    // Dense: reduce by up to 25%
    densityFactor = 0.75;
  } else if (avgNotesPerMeasure > 16) {
    // Moderately dense: reduce by up to 15%
    densityFactor = 0.85;
  } else if (avgNotesPerMeasure > 10) {
    // Slightly dense: reduce by up to 8%
    densityFactor = 0.92;
  }

  return Math.max(0.3, baseZoom * densityFactor);
}

interface UseOSMDReturn {
  osmd: OpenSheetMusicDisplay | null;
  isCompiling: boolean;
  isRendering: boolean;
  error: CompileError | null;
  renderCount: number;
}

export function useOSMD({ containerRef, compiler, source }: UseOSMDOptions): UseOSMDReturn {
  const osmdRef = useRef<OpenSheetMusicDisplay | null>(null);
  const debounceRef = useRef<NodeJS.Timeout | null>(null);

  const [isCompiling, setIsCompiling] = useState(false);
  const [isRendering, setIsRendering] = useState(false);
  const [error, setError] = useState<CompileError | null>(null);
  const [renderCount, setRenderCount] = useState(0);

  // Get state from stores (source prop overrides store if provided)
  const storeSource = useDocumentStore(s => s.genSource);
  const genSource = source ?? storeSource;
  const setLineToMeasure = useDocumentStore(s => s.setLineToMeasure);
  const { octaveShift, clef, additionalTranspose, zoom, setZoom, setHasRenderedContent } =
    useInstrumentStore();
  const currentInstrumentGroup = useCurrentInstrumentGroup();
  const transposeKey = useTransposeKey();

  // Track the last computed default zoom to detect when we need to adjust
  const lastDefaultZoomRef = useRef<number>(0);

  // Compile and render function
  const compileAndRender = useCallback(async () => {
    if (!containerRef.current) return;

    // If source is empty, clear the display
    if (!genSource.trim()) {
      if (osmdRef.current) {
        osmdRef.current.clear();
      }
      setError(null);
      setHasRenderedContent(false);
      return;
    }

    setIsCompiling(true);
    try {
      const compileOptions = {
        clef,
        octaveShift,
        instrumentGroup: currentInstrumentGroup,
        transposeKey,
        additionalTranspose: additionalTranspose !== 0 ? additionalTranspose : undefined,
      };
      const cacheKey = getCacheKey(genSource, compileOptions);

      // Check cache first
      let xml: string | undefined;
      let lineToMeasureMapping: Record<number, number> | undefined;
      const cached = compilationCache.get(cacheKey);
      if (cached) {
        if ('error' in cached) {
          setError(cached.error);
          setHasRenderedContent(false);
          return;
        }
        xml = cached.xml;
        lineToMeasureMapping = cached.lineToMeasure;
        setError(null);
      } else {
        // Cache miss - compile
        const result = await compiler.compile(genSource, compileOptions);

        if (result.status === 'error' && result.error) {
          // Cache the error too
          compilationCache.set(cacheKey, { error: result.error });
          if (compilationCache.size > MAX_CACHE_SIZE) {
            const firstKey = compilationCache.keys().next().value;
            if (firstKey) compilationCache.delete(firstKey);
          }
          setError(result.error);
          setHasRenderedContent(false);
          return;
        }

        setError(null);
        xml = result.xml;
        lineToMeasureMapping = result.lineToMeasure;

        // Cache successful result
        if (xml) {
          compilationCache.set(cacheKey, { xml, lineToMeasure: lineToMeasureMapping });
          if (compilationCache.size > MAX_CACHE_SIZE) {
            const firstKey = compilationCache.keys().next().value;
            if (firstKey) compilationCache.delete(firstKey);
          }
        }
      }

      // Update line-to-measure mapping in store
      setLineToMeasure(lineToMeasureMapping ?? null);

      if (xml && containerRef.current) {
        if (!osmdRef.current) {
          osmdRef.current = new OpenSheetMusicDisplay(containerRef.current, {
            autoResize: false,
            backend: 'svg',
            pageFormat: 'Letter P',
            pageBackgroundColor: '#FFFFFF',
            drawingParameters: 'default',
          });
          // Enable chord symbol and pedal rendering
          if (osmdRef.current.EngravingRules) {
            osmdRef.current.EngravingRules.RenderChordSymbols = true;
            osmdRef.current.EngravingRules.RenderPedals = true;
          }
        }

        // Set rendering state and allow UI to paint before blocking OSMD operations
        setIsRendering(true);
        await new Promise<void>(resolve => {
          requestAnimationFrame(() => {
            requestAnimationFrame(() => resolve());
          });
        });

        await osmdRef.current.load(xml);

        // Adjust default zoom based on number of parts and note density
        const defaultZoom = getDefaultZoom(osmdRef.current.Sheet);
        if (defaultZoom !== lastDefaultZoomRef.current) {
          lastDefaultZoomRef.current = defaultZoom;
          setZoom(defaultZoom);
          osmdRef.current.Zoom = defaultZoom;
        } else {
          osmdRef.current.Zoom = zoom;
        }

        osmdRef.current.render();
        setIsRendering(false);
        setRenderCount(prev => prev + 1);
        setHasRenderedContent(true);
      }
    } catch (e) {
      setError({ message: String(e), line: null, column: null });
      setHasRenderedContent(false);
      setIsRendering(false);
    } finally {
      setIsCompiling(false);
    }
  }, [
    genSource,
    clef,
    octaveShift,
    currentInstrumentGroup,
    transposeKey,
    additionalTranspose,
    zoom,
    compiler,
    containerRef,
  ]);

  // Debounced compile on source/settings change
  useEffect(() => {
    if (debounceRef.current) {
      clearTimeout(debounceRef.current);
    }
    debounceRef.current = setTimeout(() => {
      compileAndRender();
    }, 150);

    return () => {
      if (debounceRef.current) {
        clearTimeout(debounceRef.current);
      }
    };
  }, [compileAndRender]);

  // Update zoom without recompiling
  useEffect(() => {
    if (osmdRef.current) {
      osmdRef.current.Zoom = zoom;
      osmdRef.current.render();
      setRenderCount(prev => prev + 1);
    }
  }, [zoom]);

  return {
    osmd: osmdRef.current,
    isCompiling,
    isRendering,
    error,
    renderCount,
  };
}
