// Sync controller types

/** Which component is currently driving sync updates */
export type SyncDriver = 'none' | 'editor' | 'playback' | 'sheet';

/** Lock state to prevent feedback loops */
export interface SyncLock {
  driver: SyncDriver;
  timestamp: number;
}

/** Current synced position across all components */
export interface SyncPosition {
  measure: number; // 0-indexed measure index
  line: number | null; // 1-indexed source line, null if no mapping
  beat: number; // Playback position in beats
}

/** Configuration for sync behavior */
export interface SyncConfig {
  editorFollowsPlayback: boolean;
  sheetFollowsEditor: boolean;
  sheetFollowsPlayback: boolean;
  playbackFollowsEditor: boolean;
  editorDebounceMs: number;
  playbackThrottleMs: number;
  lockTimeoutMs: number;
  /** Delay visual highlighting to compensate for audio latency (in beats) */
  highlightDelayBeats: number;
}

export const DEFAULT_SYNC_CONFIG: SyncConfig = {
  editorFollowsPlayback: true,
  sheetFollowsEditor: true,
  sheetFollowsPlayback: true,
  playbackFollowsEditor: true,
  editorDebounceMs: 150,
  playbackThrottleMs: 50,
  lockTimeoutMs: 100,
  highlightDelayBeats: 0.15, // ~90ms at 100 BPM, adjusts automatically with tempo
};
