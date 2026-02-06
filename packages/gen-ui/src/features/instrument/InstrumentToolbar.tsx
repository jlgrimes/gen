// Instrument toolbar - instrument preset and transposition controls

import { useMemo, useCallback } from 'react';
import {
  useInstrumentStore,
  useInstruments,
  useInstrumentsLoaded,
  useIsCustomPreset,
  useCustomPresetIndex,
  useCurrentPreset,
} from './store';
import {
  TRANSPOSE_OPTIONS,
  OCTAVE_OPTIONS,
  ADDITIONAL_TRANSPOSE_OPTIONS,
  CLEF_OPTIONS,
} from './constants';
import { parseKeySignatureFromSource, getTransposedKeyInfo } from './utils';
import type { Clef } from './types';
import { PlaybackControls } from '@/features/playback/PlaybackControls';
import { NativeSelect } from '@/components/ui/native-select';

// Category order for grouping
const CATEGORY_ORDER = ['Strings', 'Woodwinds', 'Brass', 'Keyboards'];

// Zoom and playback controls for the menubar
interface ZoomPlaybackControlsProps {
  onPlay?: () => void;
  onPause?: () => void;
  onStop?: () => void;
  onSeek?: (beat: number) => void;
  isPlaybackReady?: boolean;
}

export function ZoomPlaybackControls({
  onPlay,
  onPause,
  onStop,
  onSeek,
  isPlaybackReady = false,
}: ZoomPlaybackControlsProps) {
  const { zoom, setZoom } = useInstrumentStore();

  return (
    <div className="flex items-center gap-4">
      {/* Zoom control */}
      <div className="flex items-center gap-2">
        <label className="text-xs font-medium text-gray-600">Zoom:</label>
        <input
          type="range"
          min="0.3"
          max="1.5"
          step="0.05"
          value={zoom}
          onChange={e => setZoom(Number(e.target.value))}
          disabled={!isPlaybackReady}
          className="w-20 md:w-24 h-1.5 bg-gray-200 rounded-lg appearance-none cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
        />
        <span className="text-xs text-gray-500 w-10">
          {Math.round(zoom * 100)}%
        </span>
      </div>

      {/* Playback controls - always shown, disabled when no data */}
      {onPlay && onPause && onStop && onSeek && (
        <PlaybackControls
          onPlay={onPlay}
          onPause={onPause}
          onStop={onStop}
          onSeek={onSeek}
          isReady={isPlaybackReady}
        />
      )}
    </div>
  );
}

interface InstrumentToolbarProps {
  source: string; // For key signature detection
  isMultiPart?: boolean; // Hide instrument controls for multi-part scores
}

export function InstrumentToolbar({
  source,
  isMultiPart = false,
}: InstrumentToolbarProps) {
  const {
    instrumentIndex,
    transposeIndex,
    octaveShift,
    clef,
    additionalTranspose,
    hasRenderedContent,
    setInstrument,
    setTransposeIndex,
    setOctaveShift,
    setClef,
    setAdditionalTranspose,
  } = useInstrumentStore();

  const instruments = useInstruments();
  const instrumentsLoaded = useInstrumentsLoaded();
  const isCustom = useIsCustomPreset();
  const customPresetIndex = useCustomPresetIndex();
  const currentPreset = useCurrentPreset();

  // Group instruments by category
  const groupedInstruments = useMemo(() => {
    const groups: Record<string, { id: string; name: string; index: number }[]> = {};

    instruments.forEach((instrument, index) => {
      const category = instrument.category;
      if (!groups[category]) {
        groups[category] = [];
      }
      groups[category].push({
        id: instrument.id,
        name: instrument.name,
        index,
      });
    });

    // Sort by category order
    return CATEGORY_ORDER
      .filter(cat => groups[cat]?.length > 0)
      .map(category => ({
        category,
        instruments: groups[category],
      }));
  }, [instruments]);

  // Parse current key signature from source for transpose labels
  const currentKeySignature = useMemo(
    () => parseKeySignatureFromSource(source),
    [source],
  );

  // Generate transpose options with resulting key names
  const transposeOptionsWithKeys = useMemo(() => {
    const instrumentHalftones = TRANSPOSE_OPTIONS[transposeIndex]?.halftones ?? 0;

    return ADDITIONAL_TRANSPOSE_OPTIONS.map(option => {
      const totalSemitones = instrumentHalftones + option.value;
      const { key, display } = getTransposedKeyInfo(
        currentKeySignature,
        totalSemitones,
      );
      const sign = option.value > 0 ? '+' : '';
      return {
        value: option.value,
        label: `${sign}${option.value} (${key} ${display})`,
      };
    });
  }, [currentKeySignature, transposeIndex]);

  // Check if current instrument has alternate clefs (for TAB toggle)
  const hasAlternateClefs = currentPreset?.alternateClefs && currentPreset.alternateClefs.length > 0;
  const isTabMode = clef === 'tab';

  // Toggle between default clef and alternate clef
  const toggleClef = useCallback(() => {
    if (!currentPreset) return;

    if (isTabMode) {
      // Switch back to default clef
      setClef(currentPreset.clef);
    } else if (currentPreset.alternateClefs?.includes('tab')) {
      // Switch to TAB
      setClef('tab');
    }
  }, [currentPreset, isTabMode, setClef]);

  // Don't render if multi-part (no transposition controls needed)
  if (isMultiPart) {
    return null;
  }

  // Show loading state while instruments are being fetched
  if (!instrumentsLoaded) {
    return (
      <div className="px-4 py-2 border-b border-border bg-gray-50 flex items-center gap-4">
        <span className="text-xs text-gray-500">Loading instruments...</span>
      </div>
    );
  }

  return (
    <div className="px-4 py-2 border-b border-border bg-gray-50 flex items-center gap-4 md:gap-6 flex-wrap">
      {/* Instrument preset dropdown with optgroups */}
      <div className="flex items-center gap-2">
        <label className="text-xs font-medium text-gray-600">
          Instrument:
        </label>
        <NativeSelect
          value={instrumentIndex}
          onChange={e => setInstrument(Number(e.target.value))}
          disabled={!hasRenderedContent}
          selectSize="sm"
        >
          {groupedInstruments.map(group => (
            <optgroup key={group.category} label={group.category}>
              {group.instruments.map(inst => (
                <option key={inst.id} value={inst.index}>
                  {inst.name}
                </option>
              ))}
            </optgroup>
          ))}
          <optgroup label="Other">
            <option value={customPresetIndex}>Custom</option>
          </optgroup>
        </NativeSelect>

        {/* TAB toggle button for guitar */}
        {hasAlternateClefs && (
          <button
            onClick={toggleClef}
            disabled={!hasRenderedContent}
            className={`px-2 py-1 text-xs font-medium rounded border transition-colors ${
              isTabMode
                ? 'bg-blue-100 border-blue-300 text-blue-700'
                : 'bg-gray-100 border-gray-300 text-gray-600 hover:bg-gray-200'
            } disabled:opacity-50 disabled:cursor-not-allowed`}
          >
            {isTabMode ? 'TAB' : 'Notation'}
          </button>
        )}
      </div>

      {/* Additional transpose control */}
      <div className="flex items-center gap-2">
        <label className="text-xs font-medium text-gray-600">
          Transpose:
        </label>
        <NativeSelect
          value={additionalTranspose}
          onChange={e => setAdditionalTranspose(Number(e.target.value))}
          disabled={!hasRenderedContent}
          selectSize="sm"
        >
          {transposeOptionsWithKeys.map(option => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </NativeSelect>
      </div>

      {/* Octave control */}
      <div className="flex items-center gap-2">
        <label className="text-xs font-medium text-gray-600">Octave:</label>
        <NativeSelect
          value={octaveShift}
          onChange={e => setOctaveShift(Number(e.target.value))}
          disabled={!hasRenderedContent}
          selectSize="sm"
        >
          {OCTAVE_OPTIONS.map(option => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </NativeSelect>
      </div>

      {/* Custom controls - only shown when Custom is selected */}
      {isCustom && (
        <>
          <div className="flex items-center gap-2">
            <label className="text-xs font-medium text-gray-600">
              Transpose:
            </label>
            <NativeSelect
              value={transposeIndex}
              onChange={e => setTransposeIndex(Number(e.target.value))}
              disabled={!hasRenderedContent}
              selectSize="sm"
            >
              {TRANSPOSE_OPTIONS.map((option, index) => (
                <option key={option.label} value={index}>
                  {option.label}
                </option>
              ))}
            </NativeSelect>
          </div>
          <div className="flex items-center gap-2">
            <label className="text-xs font-medium text-gray-600">
              Clef:
            </label>
            <NativeSelect
              value={clef}
              onChange={e => setClef(e.target.value as Clef)}
              disabled={!hasRenderedContent}
              selectSize="sm"
            >
              {CLEF_OPTIONS.map(option => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </NativeSelect>
          </div>
        </>
      )}
    </div>
  );
}
