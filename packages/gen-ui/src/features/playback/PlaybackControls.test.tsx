import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen } from '@testing-library/react';
import { PlaybackControls } from './PlaybackControls';
import { usePlaybackStore } from './store';

// Helper to reset the store between tests
function resetStore() {
  usePlaybackStore.setState({
    cache: new Map(),
    currentPlaybackData: null,
    isLoadingPlayback: false,
    loadError: null,
    isPlaying: false,
    currentBeat: 0,
    totalBeats: 0,
    adapter: null,
  });
}

// Mock playback data
const mockPlaybackData = {
  tempo: 120,
  notes: [
    {
      midiNote: 60,
      displayMidiNote: 60,
      startTime: 0,
      swungStartTime: 0,
      duration: 4,
      audioDuration: 4,
      velocity: 80,
      noteIndex: 0,
      measureNumber: 1,
      beatInMeasure: 0,
      osmdTimestamp: 0,
      osmdMatchKey: '0_60_0.000',
    },
  ],
  chords: [],
  tempoChanges: [],
};

describe('PlaybackControls', () => {
  const defaultProps = {
    onPlay: vi.fn(),
    onPause: vi.fn(),
    onStop: vi.fn(),
    onSeek: vi.fn(),
    isReady: true,
  };

  beforeEach(() => {
    resetStore();
    vi.clearAllMocks();
  });

  describe('when no playback data is available', () => {
    it('should render controls in disabled state', () => {
      render(<PlaybackControls {...defaultProps} isReady={false} />);

      const playButton = screen.getByTitle('Play');
      const stopButton = screen.getByTitle('Stop');
      const seekSlider = screen.getByTitle('Seek');

      expect(playButton).toBeDisabled();
      expect(stopButton).toBeDisabled();
      expect(seekSlider).toBeDisabled();
    });

    it('should show disabled styling', () => {
      render(<PlaybackControls {...defaultProps} isReady={false} />);

      const playButton = screen.getByTitle('Play');
      expect(playButton).toHaveClass('disabled:opacity-50');
      expect(playButton).toHaveClass('disabled:cursor-not-allowed');
    });
  });

  describe('when playback data is available', () => {
    beforeEach(() => {
      usePlaybackStore.setState({
        currentPlaybackData: mockPlaybackData,
        totalBeats: 4,
      });
    });

    it('should enable play button when ready', () => {
      render(<PlaybackControls {...defaultProps} />);

      const playButton = screen.getByTitle('Play');
      expect(playButton).not.toBeDisabled();
    });

    it('should enable seek slider', () => {
      render(<PlaybackControls {...defaultProps} />);

      const seekSlider = screen.getByTitle('Seek');
      expect(seekSlider).not.toBeDisabled();
    });

    it('should show time display', () => {
      render(<PlaybackControls {...defaultProps} />);

      // Should show 0:00 initially
      expect(screen.getByText('0:00')).toBeInTheDocument();
    });
  });

  describe('when playing', () => {
    beforeEach(() => {
      usePlaybackStore.setState({
        currentPlaybackData: mockPlaybackData,
        totalBeats: 4,
        isPlaying: true,
        currentBeat: 2,
      });
    });

    it('should show pause button instead of play', () => {
      render(<PlaybackControls {...defaultProps} />);

      expect(screen.getByTitle('Pause')).toBeInTheDocument();
      expect(screen.queryByTitle('Play')).not.toBeInTheDocument();
    });

    it('should enable stop button', () => {
      render(<PlaybackControls {...defaultProps} />);

      const stopButton = screen.getByTitle('Stop');
      expect(stopButton).not.toBeDisabled();
    });

    it('should update time display based on current beat', () => {
      render(<PlaybackControls {...defaultProps} />);

      // At beat 2, tempo 120 BPM = 2 beats per second
      // 2 beats / 2 bps = 1 second = 0:01
      expect(screen.getByText('0:01')).toBeInTheDocument();
    });
  });

  describe('compact mode', () => {
    it('should render without seek slider in compact mode', () => {
      usePlaybackStore.setState({
        currentPlaybackData: mockPlaybackData,
        totalBeats: 4,
      });

      render(<PlaybackControls {...defaultProps} compact />);

      expect(screen.getByTitle('Play')).toBeInTheDocument();
      expect(screen.getByTitle('Stop')).toBeInTheDocument();
      expect(screen.queryByTitle('Seek')).not.toBeInTheDocument();
    });
  });

  describe('loading state', () => {
    it('should disable play button when loading', () => {
      usePlaybackStore.setState({
        currentPlaybackData: mockPlaybackData,
        isLoadingPlayback: true,
      });

      render(<PlaybackControls {...defaultProps} />);

      const playButton = screen.getByTitle('Play');
      expect(playButton).toBeDisabled();
    });
  });
});
