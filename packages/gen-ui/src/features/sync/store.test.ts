import { describe, it, expect, beforeEach, vi, afterEach } from 'vitest';
import { useSyncStore } from './store';

// Helper to reset the store between tests
function resetStore() {
  useSyncStore.setState({
    activeDriver: 'none',
    lock: null,
    currentMeasure: 0,
    currentLine: null,
    currentBeat: 0,
    editorFollowsPlayback: true,
    sheetFollowsEditor: true,
    sheetFollowsPlayback: true,
    playbackFollowsEditor: true,
  });
}

describe('useSyncStore', () => {
  beforeEach(() => {
    resetStore();
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  describe('acquireLock', () => {
    it('should acquire lock when no lock exists', () => {
      const result = useSyncStore.getState().acquireLock('editor');

      expect(result).toBe(true);
      expect(useSyncStore.getState().lock?.driver).toBe('editor');
      expect(useSyncStore.getState().activeDriver).toBe('editor');
    });

    it('should allow same driver to re-acquire lock', () => {
      useSyncStore.getState().acquireLock('editor');
      const result = useSyncStore.getState().acquireLock('editor');

      expect(result).toBe(true);
      expect(useSyncStore.getState().lock?.driver).toBe('editor');
    });

    it('should reject different driver when lock is held', () => {
      useSyncStore.getState().acquireLock('editor');
      const result = useSyncStore.getState().acquireLock('playback');

      expect(result).toBe(false);
      expect(useSyncStore.getState().lock?.driver).toBe('editor');
    });

    it('should allow different driver after lock timeout (100ms)', () => {
      useSyncStore.getState().acquireLock('editor');

      // Advance time past the lock timeout
      vi.advanceTimersByTime(101);

      const result = useSyncStore.getState().acquireLock('playback');

      expect(result).toBe(true);
      expect(useSyncStore.getState().lock?.driver).toBe('playback');
    });

    it('should reject different driver before lock timeout', () => {
      useSyncStore.getState().acquireLock('editor');

      // Advance time but not past the timeout
      vi.advanceTimersByTime(50);

      const result = useSyncStore.getState().acquireLock('playback');

      expect(result).toBe(false);
    });
  });

  describe('releaseLock', () => {
    it('should release lock and reset activeDriver', () => {
      useSyncStore.getState().acquireLock('editor');
      useSyncStore.getState().releaseLock();

      expect(useSyncStore.getState().lock).toBeNull();
      expect(useSyncStore.getState().activeDriver).toBe('none');
    });

    it('should allow immediate acquisition by different driver after release', () => {
      useSyncStore.getState().acquireLock('editor');
      useSyncStore.getState().releaseLock();

      const result = useSyncStore.getState().acquireLock('playback');

      expect(result).toBe(true);
      expect(useSyncStore.getState().lock?.driver).toBe('playback');
    });
  });

  describe('isLocked', () => {
    it('should return false when no lock exists', () => {
      expect(useSyncStore.getState().isLocked()).toBe(false);
    });

    it('should return true when lock exists and not expired', () => {
      useSyncStore.getState().acquireLock('editor');

      expect(useSyncStore.getState().isLocked()).toBe(true);
    });

    it('should return false when lock has expired', () => {
      useSyncStore.getState().acquireLock('editor');
      vi.advanceTimersByTime(101);

      expect(useSyncStore.getState().isLocked()).toBe(false);
    });

    it('should check if locked by other driver', () => {
      useSyncStore.getState().acquireLock('editor');

      // Locked by other (playback checking if editor has lock)
      expect(useSyncStore.getState().isLocked('playback')).toBe(true);

      // Not locked by self
      expect(useSyncStore.getState().isLocked('editor')).toBe(false);
    });
  });

  describe('position setters', () => {
    it('setCurrentMeasure should update currentMeasure', () => {
      useSyncStore.getState().setCurrentMeasure(5);
      expect(useSyncStore.getState().currentMeasure).toBe(5);
    });

    it('setCurrentLine should update currentLine', () => {
      useSyncStore.getState().setCurrentLine(10);
      expect(useSyncStore.getState().currentLine).toBe(10);

      useSyncStore.getState().setCurrentLine(null);
      expect(useSyncStore.getState().currentLine).toBeNull();
    });

    it('setCurrentBeat should update currentBeat', () => {
      useSyncStore.getState().setCurrentBeat(3.5);
      expect(useSyncStore.getState().currentBeat).toBe(3.5);
    });
  });

  describe('feature flag setters', () => {
    it('setEditorFollowsPlayback should update flag', () => {
      useSyncStore.getState().setEditorFollowsPlayback(false);
      expect(useSyncStore.getState().editorFollowsPlayback).toBe(false);

      useSyncStore.getState().setEditorFollowsPlayback(true);
      expect(useSyncStore.getState().editorFollowsPlayback).toBe(true);
    });

    it('setSheetFollowsEditor should update flag', () => {
      useSyncStore.getState().setSheetFollowsEditor(false);
      expect(useSyncStore.getState().sheetFollowsEditor).toBe(false);
    });

    it('setSheetFollowsPlayback should update flag', () => {
      useSyncStore.getState().setSheetFollowsPlayback(false);
      expect(useSyncStore.getState().sheetFollowsPlayback).toBe(false);
    });

    it('setPlaybackFollowsEditor should update flag', () => {
      useSyncStore.getState().setPlaybackFollowsEditor(false);
      expect(useSyncStore.getState().playbackFollowsEditor).toBe(false);
    });
  });

  describe('reset', () => {
    it('should reset position and lock state but preserve feature flags', () => {
      // Set up some state
      useSyncStore.getState().acquireLock('playback');
      useSyncStore.getState().setCurrentMeasure(5);
      useSyncStore.getState().setCurrentLine(10);
      useSyncStore.getState().setCurrentBeat(8.5);
      useSyncStore.getState().setEditorFollowsPlayback(false);

      useSyncStore.getState().reset();

      // Position and lock should be reset
      expect(useSyncStore.getState().activeDriver).toBe('none');
      expect(useSyncStore.getState().lock).toBeNull();
      expect(useSyncStore.getState().currentMeasure).toBe(0);
      expect(useSyncStore.getState().currentLine).toBeNull();
      expect(useSyncStore.getState().currentBeat).toBe(0);

      // Feature flags should be preserved (not reset)
      expect(useSyncStore.getState().editorFollowsPlayback).toBe(false);
    });
  });
});

describe('Sync lock prevents feedback loops', () => {
  beforeEach(() => {
    resetStore();
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('should prevent editor from syncing when playback is driving', () => {
    // Playback acquires lock
    const playbackAcquired = useSyncStore.getState().acquireLock('playback');
    expect(playbackAcquired).toBe(true);

    // Editor tries to sync (should be blocked)
    const editorAcquired = useSyncStore.getState().acquireLock('editor');
    expect(editorAcquired).toBe(false);

    // Playback releases lock
    useSyncStore.getState().releaseLock();

    // Now editor can sync
    const editorAcquiredAfter = useSyncStore.getState().acquireLock('editor');
    expect(editorAcquiredAfter).toBe(true);
  });

  it('should prevent playback from syncing when editor is driving', () => {
    // Editor acquires lock
    const editorAcquired = useSyncStore.getState().acquireLock('editor');
    expect(editorAcquired).toBe(true);

    // Playback tries to sync (should be blocked)
    const playbackAcquired = useSyncStore.getState().acquireLock('playback');
    expect(playbackAcquired).toBe(false);
  });

  it('should auto-expire lock to prevent deadlocks', () => {
    // Editor acquires lock but forgets to release
    useSyncStore.getState().acquireLock('editor');

    // Playback blocked initially
    expect(useSyncStore.getState().acquireLock('playback')).toBe(false);

    // After timeout, lock expires
    vi.advanceTimersByTime(101);

    // Playback can now acquire
    expect(useSyncStore.getState().acquireLock('playback')).toBe(true);
  });
});
