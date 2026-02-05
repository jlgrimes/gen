// Instrument toolbar - instrument preset and transposition controls

import { useMemo } from 'react';
import {
  useInstrumentStore,
  useIsCustomPreset,
} from './store';
import {
  INSTRUMENT_PRESETS,
  TRANSPOSE_OPTIONS,
  OCTAVE_OPTIONS,
  ADDITIONAL_TRANSPOSE_OPTIONS,
  CLEF_OPTIONS,
  CUSTOM_PRESET_INDEX,
} from './constants';
import { parseKeySignatureFromSource, getTransposedKeyInfo } from './utils';
import type { Clef } from './types';
import { PlaybackControls } from '@/features/playback/PlaybackControls';
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select';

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
          className="w-20 md:w-24 h-1.5 bg-gray-200 rounded-lg appearance-none cursor-pointer"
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
    setInstrument,
    setTransposeIndex,
    setOctaveShift,
    setClef,
    setAdditionalTranspose,
  } = useInstrumentStore();

  const isCustom = useIsCustomPreset();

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

  // Don't render if multi-part (no transposition controls needed)
  if (isMultiPart) {
    return null;
  }

  return (
    <div className="px-4 py-2 border-b border-border bg-gray-50 flex items-center gap-4 md:gap-6 flex-wrap">
      {/* Instrument preset dropdown */}
      <div className="flex items-center gap-2">
        <label className="text-xs font-medium text-gray-600">
          Instrument:
        </label>
        <select
          value={instrumentIndex}
          onChange={e => setInstrument(Number(e.target.value))}
          className="px-2 py-1 text-xs border border-gray-300 rounded-md bg-white focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
        >
          {INSTRUMENT_PRESETS.map((preset, index) => (
            <option key={preset.id} value={index}>
              {preset.label}
            </option>
          ))}
          <option value={CUSTOM_PRESET_INDEX}>Custom</option>
        </select>
      </div>

      {/* Octave control */}
      <div className="flex items-center gap-2">
        <label className="text-xs font-medium text-gray-600">Octave:</label>
        <select
          value={octaveShift}
          onChange={e => setOctaveShift(Number(e.target.value))}
          className="px-2 py-1 text-xs border border-gray-300 rounded-md bg-white focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
        >
          {OCTAVE_OPTIONS.map(option => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </select>
      </div>

      {/* Additional transpose control */}
      <div className="flex items-center gap-2">
        <label className="text-xs font-medium text-gray-600">
          Transpose:
        </label>
        <select
          value={additionalTranspose}
          onChange={e => setAdditionalTranspose(Number(e.target.value))}
          className="px-2 py-1 text-xs border border-gray-300 rounded-md bg-white focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
        >
          {transposeOptionsWithKeys.map(option => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </select>
      </div>

      {/* Custom controls - only shown when Custom is selected */}
      {isCustom && (
        <>
          <div className="flex items-center gap-2">
            <label className="text-xs font-medium text-gray-600">
              Transpose:
            </label>
            <select
              value={transposeIndex}
              onChange={e => setTransposeIndex(Number(e.target.value))}
              className="px-2 py-1 text-xs border border-gray-300 rounded-md bg-white focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
            >
              {TRANSPOSE_OPTIONS.map((option, index) => (
                <option key={option.label} value={index}>
                  {option.label}
                </option>
              ))}
            </select>
          </div>
          <div className="flex items-center gap-2">
            <label className="text-xs font-medium text-gray-600">
              Clef:
            </label>
            <select
              value={clef}
              onChange={e => setClef(e.target.value as Clef)}
              className="px-2 py-1 text-xs border border-gray-300 rounded-md bg-white focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
            >
              {CLEF_OPTIONS.map(option => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </select>
          </div>
        </>
      )}
    </div>
  );
}
