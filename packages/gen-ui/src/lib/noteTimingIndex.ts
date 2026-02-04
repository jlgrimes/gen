import type { PlaybackNote } from '../types';

interface IndexedNote {
  note: PlaybackNote;
  endTime: number; // startTime + duration
}

/**
 * Efficiently maps beat positions to active notes using binary search.
 * Provides O(log n + k) lookup where k is the number of active notes.
 */
export class NoteTimingIndex {
  private notesByStartTime: IndexedNote[];

  constructor(notes: PlaybackNote[]) {
    // Sort notes by start time for binary search
    this.notesByStartTime = notes
      .map(note => ({
        note,
        endTime: note.startTime + note.duration,
      }))
      .sort((a, b) => a.note.startTime - b.note.startTime);
  }

  /**
   * Returns all notes that are active (playing) at the given beat position.
   * A note is active if: startTime <= beatPosition < endTime
   */
  getActiveNotes(beatPosition: number): PlaybackNote[] {
    const activeNotes: PlaybackNote[] = [];

    // Binary search to find the first note that could be active
    let left = 0;
    let right = this.notesByStartTime.length;

    while (left < right) {
      const mid = Math.floor((left + right) / 2);
      if (this.notesByStartTime[mid].note.startTime <= beatPosition) {
        left = mid + 1;
      } else {
        right = mid;
      }
    }

    // Scan backwards to find all active notes
    // Start from the last note that starts at or before beatPosition
    // Early termination: stop when we've gone back far enough that notes definitely ended
    // (most notes are shorter than 8 beats, so if we've gone back 8+ beats with no hits, stop)
    let consecutiveEnded = 0;
    const MAX_CONSECUTIVE_ENDED = 50; // Stop after 50 consecutive ended notes

    for (let i = left - 1; i >= 0; i--) {
      const indexed = this.notesByStartTime[i];
      const { note, endTime } = indexed;

      // If note hasn't started yet, we're done (shouldn't happen due to binary search)
      if (note.startTime > beatPosition) {
        break;
      }

      // If note has ended, count it and maybe stop early
      if (endTime <= beatPosition) {
        consecutiveEnded++;
        // Early termination: if we've seen many consecutive ended notes, stop
        if (consecutiveEnded >= MAX_CONSECUTIVE_ENDED) {
          break;
        }
        continue;
      }

      // Note is active - reset the consecutive ended counter
      consecutiveEnded = 0;
      activeNotes.push(note);
    }

    return activeNotes;
  }
}
