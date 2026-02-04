// PlaybackControls - play/pause/stop/seek UI

import { Play, Pause, Square } from 'lucide-react';
import { usePlaybackStore } from './store';

interface PlaybackControlsProps {
  onPlay: () => void;
  onPause: () => void;
  onStop: () => void;
  onSeek: (beat: number) => void;
  isReady: boolean;
  compact?: boolean; // For mobile header
}

export function PlaybackControls({
  onPlay,
  onPause,
  onStop,
  onSeek,
  isReady,
  compact = false,
}: PlaybackControlsProps) {
  const { isPlaying, currentBeat, totalBeats, currentPlaybackData, isLoadingPlayback } =
    usePlaybackStore();

  if (!isReady && !currentPlaybackData) {
    return null;
  }

  // Format time display
  const formatTime = () => {
    if (!currentPlaybackData) return '0:00';
    const seconds = currentBeat / (currentPlaybackData.tempo / 60);
    const mins = Math.floor(seconds / 60);
    const secs = Math.floor(seconds % 60);
    return `${mins}:${secs.toString().padStart(2, '0')}`;
  };

  if (compact) {
    // Compact version for mobile header
    return (
      <div className="flex items-center gap-1.5">
        {!isPlaying ? (
          <button
            onClick={onPlay}
            disabled={isLoadingPlayback || !isReady}
            className="flex items-center gap-1 px-2 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 disabled:opacity-50 disabled:cursor-not-allowed rounded-md transition-colors"
            title="Play"
          >
            <Play size={14} />
          </button>
        ) : (
          <button
            onClick={onPause}
            className="flex items-center gap-1 px-2 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 rounded-md transition-colors"
            title="Pause"
          >
            <Pause size={14} />
          </button>
        )}
        <button
          onClick={onStop}
          disabled={!isPlaying && currentBeat === 0}
          className="flex items-center gap-1 px-2 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 disabled:opacity-50 disabled:cursor-not-allowed rounded-md transition-colors"
          title="Stop"
        >
          <Square size={14} />
        </button>
      </div>
    );
  }

  // Full version for desktop header
  return (
    <div className="flex items-center gap-1.5 mr-2">
      {!isPlaying ? (
        <button
          onClick={onPlay}
          disabled={isLoadingPlayback || !isReady}
          className="flex items-center gap-1 px-2 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 disabled:opacity-50 disabled:cursor-not-allowed rounded-md transition-colors"
          title="Play"
        >
          <Play size={14} />
        </button>
      ) : (
        <button
          onClick={onPause}
          className="flex items-center gap-1 px-2 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 rounded-md transition-colors"
          title="Pause"
        >
          <Pause size={14} />
        </button>
      )}
      <button
        onClick={onStop}
        disabled={!isPlaying && currentBeat === 0}
        className="flex items-center gap-1 px-2 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 disabled:opacity-50 disabled:cursor-not-allowed rounded-md transition-colors"
        title="Stop"
      >
        <Square size={14} />
      </button>
      <input
        type="range"
        min={0}
        max={totalBeats}
        step={0.01}
        value={currentBeat}
        onChange={e => onSeek(Number(e.target.value))}
        className="w-32 h-1.5 bg-gray-200 rounded-lg appearance-none cursor-pointer"
        title="Seek"
      />
      <span className="text-xs text-gray-500 min-w-12 text-right">
        {formatTime()}
      </span>
    </div>
  );
}
