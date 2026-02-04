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

interface UseOSMDOptions {
  containerRef: React.RefObject<HTMLDivElement>;
  compiler: CompilerAdapter;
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
  const { octaveShift, clef, additionalTranspose, zoom } =
    useInstrumentStore();
  const currentInstrumentGroup = useCurrentInstrumentGroup();
  const transposeKey = useTransposeKey();

  // Compile and render function
  const compileAndRender = useCallback(async () => {
    if (!genSource.trim() || !containerRef.current) return;

    setIsCompiling(true);
    try {
      const result = await compiler.compile(genSource, {
        clef,
        octaveShift,
        instrumentGroup: currentInstrumentGroup,
        transposeKey,
        additionalTranspose: additionalTranspose !== 0 ? additionalTranspose : undefined,
      });

      if (result.status === 'error' && result.error) {
        setError(result.error);
        return;
      }

      setError(null);

      if (result.xml && containerRef.current) {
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

        await osmdRef.current.load(result.xml);
        osmdRef.current.Zoom = zoom;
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
