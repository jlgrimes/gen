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
type CacheEntry = { xml: string } | { error: CompileError };
const compilationCache = new Map<string, CacheEntry>();
const MAX_CACHE_SIZE = 15;

function getCacheKey(source: string, options: object): string {
  return `${source}__${JSON.stringify(options)}`;
}

interface UseOSMDOptions {
  containerRef: React.RefObject<HTMLDivElement>;
  compiler: CompilerAdapter;
}

// Calculate default zoom based on number of parts
// Single part: 75%, then scale down as parts increase
function getDefaultZoomForParts(partCount: number): number {
  if (partCount <= 1) return 0.75;
  if (partCount === 2) return 0.65;
  if (partCount === 3) return 0.55;
  if (partCount === 4) return 0.45;
  // 5+ parts: continue scaling down, minimum 0.3
  return Math.max(0.3, 0.75 - (partCount - 1) * 0.1);
}

interface UseOSMDReturn {
  osmd: OpenSheetMusicDisplay | null;
  isCompiling: boolean;
  error: CompileError | null;
  renderCount: number;
}

export function useOSMD({ containerRef, compiler }: UseOSMDOptions): UseOSMDReturn {
  const osmdRef = useRef<OpenSheetMusicDisplay | null>(null);
  const debounceRef = useRef<NodeJS.Timeout | null>(null);

  const [isCompiling, setIsCompiling] = useState(false);
  const [error, setError] = useState<CompileError | null>(null);
  const [renderCount, setRenderCount] = useState(0);

  // Get state from stores
  const genSource = useDocumentStore(s => s.genSource);
  const { octaveShift, clef, additionalTranspose, zoom, setZoom } =
    useInstrumentStore();
  const currentInstrumentGroup = useCurrentInstrumentGroup();
  const transposeKey = useTransposeKey();

  // Track the last part count to detect when we need to adjust zoom
  const lastPartCountRef = useRef<number>(0);

  // Compile and render function
  const compileAndRender = useCallback(async () => {
    if (!containerRef.current) return;

    // If source is empty, clear the display
    if (!genSource.trim()) {
      if (osmdRef.current) {
        osmdRef.current.clear();
      }
      setError(null);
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
      const cached = compilationCache.get(cacheKey);
      if (cached) {
        if ('error' in cached) {
          setError(cached.error);
          return;
        }
        xml = cached.xml;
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
          return;
        }

        setError(null);
        xml = result.xml;

        // Cache successful result
        if (xml) {
          compilationCache.set(cacheKey, { xml });
          if (compilationCache.size > MAX_CACHE_SIZE) {
            const firstKey = compilationCache.keys().next().value;
            if (firstKey) compilationCache.delete(firstKey);
          }
        }
      }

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

        await osmdRef.current.load(xml);

        // Adjust default zoom based on number of parts
        const partCount = osmdRef.current.Sheet?.Parts?.length ?? 1;
        if (partCount !== lastPartCountRef.current) {
          lastPartCountRef.current = partCount;
          const defaultZoom = getDefaultZoomForParts(partCount);
          setZoom(defaultZoom);
          osmdRef.current.Zoom = defaultZoom;
        } else {
          osmdRef.current.Zoom = zoom;
        }

        osmdRef.current.render();
        setRenderCount(prev => prev + 1);
      }
    } catch (e) {
      setError({ message: String(e), line: null, column: null });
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
    error,
    renderCount,
  };
}
