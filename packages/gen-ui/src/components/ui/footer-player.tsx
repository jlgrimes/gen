import { Play, Pause } from 'lucide-react';
import { usePlaybackStore, useAudioStore } from '@/features/playback';

interface FooterPlayerProps {
  onPlay: () => void;
  onPause: () => void;
  onSeek: (beat: number) => void;
  isReady: boolean;
}

export function FooterPlayer({
  onPlay,
  onPause,
  onSeek,
  isReady,
}: FooterPlayerProps) {
  const { isPlaying, currentBeat, totalBeats, currentPlaybackData, isLoadingPlayback } =
    usePlaybackStore();
  const { isLoadingInstruments, instrumentsToLoad, instrumentsLoaded } = useAudioStore();

  const isDisabled = !isReady && !currentPlaybackData;

  // Format time from beats to mm:ss
  const formatTime = (beats: number) => {
    if (!currentPlaybackData) return '0:00';
    const seconds = beats / (currentPlaybackData.tempo / 60);
    const mins = Math.floor(seconds / 60);
    const secs = Math.floor(seconds % 60);
    return `${mins}:${secs.toString().padStart(2, '0')}`;
  };

  // Calculate progress percentage
  const progress = totalBeats > 0 ? (currentBeat / totalBeats) * 100 : 0;

  // Handle click on progress bar
  const handleProgressClick = (e: React.MouseEvent<HTMLDivElement>) => {
    if (isDisabled) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const percentage = x / rect.width;
    const beat = percentage * totalBeats;
    onSeek(beat);
  };

  return (
    <div className="border-t border-border bg-white shrink-0 pb-safe">
      {/* Instrument loading progress bar */}
      {isLoadingInstruments && instrumentsToLoad.length > 0 && (
        <div className="px-4 py-2 border-b border-border">
          <div className="flex items-center gap-3">
            <div className="flex-1 h-1.5 bg-muted rounded-full overflow-hidden">
              <div
                className="h-full bg-zinc-600 transition-all duration-200"
                style={{ width: `${(instrumentsLoaded / instrumentsToLoad.length) * 100}%` }}
              />
            </div>
            <span className="text-xs text-gray-500 whitespace-nowrap">
              Loading instruments {instrumentsLoaded}/{instrumentsToLoad.length}
            </span>
          </div>
        </div>
      )}
      <div className="flex items-center gap-4 px-4 py-3">
        {/* Play/Pause button */}
        <button
          onClick={isPlaying ? onPause : onPlay}
          disabled={isDisabled || isLoadingPlayback || (!isPlaying && !isReady)}
          className="flex items-center justify-center w-10 h-10 rounded-full bg-muted text-foreground hover:bg-accent disabled:opacity-50 disabled:cursor-not-allowed transition-colors shrink-0"
          aria-label={isPlaying ? 'Pause' : 'Play'}
        >
          {isPlaying ? <Pause size={20} /> : <Play size={20} className="ml-0.5" />}
        </button>

        {/* Progress bar */}
        <div
          className="flex-1 h-2 bg-muted rounded-full cursor-pointer relative overflow-hidden"
          onClick={handleProgressClick}
        >
          <div
            className="absolute inset-y-0 left-0 bg-zinc-600 rounded-full transition-all duration-100"
            style={{ width: `${progress}%` }}
          />
        </div>

        {/* Time display */}
        <span className="text-sm text-muted-foreground tabular-nums min-w-[5rem] text-right">
          {formatTime(currentBeat)} / {formatTime(totalBeats)}
        </span>
      </div>
    </div>
  );
}
