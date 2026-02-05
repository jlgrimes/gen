// Sync store - manages sync state and lock mechanism to prevent feedback loops

import { create } from 'zustand';
import type { SyncDriver, SyncLock } from './types';

// Lock timeout in milliseconds
const LOCK_TIMEOUT = 100;

interface SyncStoreState {
  // Current active driver
  activeDriver: SyncDriver;

  // Lock to prevent feedback loops (expires after timeout)
  lock: SyncLock | null;

  // Current synced position
  currentMeasure: number; // 0-indexed
  currentLine: number | null; // 1-indexed, null if no mapping
  currentBeat: number;

  // Feature flags for what should sync
  editorFollowsPlayback: boolean;
  sheetFollowsEditor: boolean;
  sheetFollowsPlayback: boolean;
  playbackFollowsEditor: boolean;
}

interface SyncStoreActions {
  // Acquire lock for a driver (returns false if locked by another)
  acquireLock: (driver: SyncDriver) => boolean;
  releaseLock: () => void;
  isLocked: (byOther?: SyncDriver) => boolean;

  // Update position tracking
  setCurrentMeasure: (measure: number) => void;
  setCurrentLine: (line: number | null) => void;
  setCurrentBeat: (beat: number) => void;

  // Toggle feature flags
  setEditorFollowsPlayback: (enabled: boolean) => void;
  setSheetFollowsEditor: (enabled: boolean) => void;
  setSheetFollowsPlayback: (enabled: boolean) => void;
  setPlaybackFollowsEditor: (enabled: boolean) => void;

  // Reset state
  reset: () => void;
}

export type SyncStore = SyncStoreState & SyncStoreActions;

export const useSyncStore = create<SyncStore>((set, get) => ({
  // Initial state
  activeDriver: 'none',
  lock: null,
  currentMeasure: 0,
  currentLine: null,
  currentBeat: 0,
  editorFollowsPlayback: true,
  sheetFollowsEditor: true,
  sheetFollowsPlayback: true,
  playbackFollowsEditor: true,

  acquireLock: driver => {
    const { lock } = get();
    const now = Date.now();

    // Check if lock is still valid and held by a different driver
    if (lock && lock.driver !== driver && now - lock.timestamp < LOCK_TIMEOUT) {
      return false;
    }

    set({
      lock: { driver, timestamp: now },
      activeDriver: driver,
    });
    return true;
  },

  releaseLock: () => {
    set({ lock: null, activeDriver: 'none' });
  },

  isLocked: byOther => {
    const { lock } = get();
    const now = Date.now();

    if (!lock || now - lock.timestamp >= LOCK_TIMEOUT) {
      return false;
    }

    if (byOther) {
      return lock.driver !== byOther;
    }

    return true;
  },

  setCurrentMeasure: measure => set({ currentMeasure: measure }),
  setCurrentLine: line => set({ currentLine: line }),
  setCurrentBeat: beat => set({ currentBeat: beat }),

  setEditorFollowsPlayback: enabled => set({ editorFollowsPlayback: enabled }),
  setSheetFollowsEditor: enabled => set({ sheetFollowsEditor: enabled }),
  setSheetFollowsPlayback: enabled => set({ sheetFollowsPlayback: enabled }),
  setPlaybackFollowsEditor: enabled => set({ playbackFollowsEditor: enabled }),

  reset: () =>
    set({
      activeDriver: 'none',
      lock: null,
      currentMeasure: 0,
      currentLine: null,
      currentBeat: 0,
    }),
}));
