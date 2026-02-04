import type { OpenSheetMusicDisplay, GraphicalNote } from 'opensheetmusicdisplay';
import type { PlaybackNote } from '../types';

/**
 * Extracts display MIDI note number from OSMD's GraphicalNote.
 * This is the transposed note that matches what's shown on the sheet music.
 */
function extractMidiNote(graphicalNote: GraphicalNote): number {
  // OSMD's halfTone is 1 octave lower than standard MIDI numbering
  // Add 12 semitones to match our MIDI calculation
  return graphicalNote.sourceNote.halfTone + 12;
}

/**
 * Checks if two timestamps match within tolerance.
 */
function matchesTimestamp(playbackTime: number, graphicalTime: number, tolerance: number = 0.01): boolean {
  return Math.abs(playbackTime - graphicalTime) < tolerance;
}

/**
 * Maps PlaybackNotes to OSMD's GraphicalNotes.
 * Builds an index of the rendered score for efficient lookups.
 */
export class OSMDNoteMapper {
  private noteMap: Map<string, GraphicalNote[]> = new Map();
  private isIndexed: boolean = false;

  constructor(private osmd: OpenSheetMusicDisplay) {}

  /**
   * Build the index by traversing OSMD's data structure.
   * Call this after the score is rendered.
   */
  buildIndex(): void {
    this.noteMap.clear();

    const graphicSheet = this.osmd.GraphicSheet;
    if (!graphicSheet || !graphicSheet.MeasureList) {
      console.warn('OSMDNoteMapper: No graphic data available');
      return;
    }

    // Build a mapping from global staff index to (partIdx, staffIdxWithinPart)
    // OSMD's MeasureList[measure][staffIdx] uses a global staff index across all parts
    // We need to map this to our backend's (partIdx, staffIdx) format
    const staffToPartMap: Array<{ partIdx: number; staffIdx: number }> = [];
    const sheet = this.osmd.Sheet;
    if (sheet && sheet.Instruments) {
      let globalStaffIdx = 0;
      for (let partIdx = 0; partIdx < sheet.Instruments.length; partIdx++) {
        const instrument = sheet.Instruments[partIdx];
        const numStaves = instrument.Staves?.length || 1;
        for (let staffIdx = 0; staffIdx < numStaves; staffIdx++) {
          staffToPartMap[globalStaffIdx] = { partIdx, staffIdx };
          globalStaffIdx++;
        }
      }
    }

    // Traverse: MeasureList → GraphicalMeasure → staffEntries → voiceEntries → notes
    // Each note's sourceNote has its own absolute timestamp, which handles all rhythm cases.
    for (const measureList of graphicSheet.MeasureList) {
      for (let globalStaffIdx = 0; globalStaffIdx < measureList.length; globalStaffIdx++) {
        const measure = measureList[globalStaffIdx];
        if (!measure) continue;

        // Get partIdx and staffIdx within part from our mapping
        const mapping = staffToPartMap[globalStaffIdx] || { partIdx: 0, staffIdx: 0 };

        for (const staffEntry of measure.staffEntries) {
          for (const voiceEntry of staffEntry.graphicalVoiceEntries) {
            for (const note of voiceEntry.notes) {
              // Skip rests
              if (!note.sourceNote || note.sourceNote.isRest()) {
                continue;
              }

              try {
                const midiNote = extractMidiNote(note);
                // Get timestamp directly from the sourceNote - this handles all rhythm cases
                // including 32nd notes, triplets, etc.
                const noteTimestamp = note.sourceNote.getAbsoluteTimestamp();
                const timestamp = noteTimestamp.RealValue * 4; // Convert to quarter note beats
                // Key format: partIdx_staffIdx_midiNote_timestamp
                const key = this.makeKey(mapping.partIdx, mapping.staffIdx, midiNote, timestamp);

                // Store in map (handle potential collisions with array)
                if (!this.noteMap.has(key)) {
                  this.noteMap.set(key, []);
                }
                this.noteMap.get(key)!.push(note);

              } catch (err) {
                console.warn('OSMDNoteMapper: Failed to extract MIDI note', err);
              }
            }
          }
        }
      }
    }

    this.isIndexed = true;

    // Log indexed keys for debugging
    console.log('[OSMDNoteMapper] Indexed keys:', Array.from(this.noteMap.keys()).sort());
  }

  /**
   * Find the GraphicalNote corresponding to a PlaybackNote.
   * Returns null if no match is found.
   */
  findGraphicalNote(playbackNote: PlaybackNote): GraphicalNote | null {
    if (!this.isIndexed) {
      console.warn('OSMDNoteMapper: Index not built. Call buildIndex() first.');
      return null;
    }

    // Use Rust's pre-computed osmdMatchKey if available (preferred approach)
    if (playbackNote.osmdMatchKey) {
      return this.findGraphicalNoteByKey(playbackNote.osmdMatchKey);
    }

    // Fallback: try fuzzy match with tolerance (key format: partIdx_staffIdx_midi_timestamp)
    const displayMidi = playbackNote.midiNote;

    for (const [key, graphicalNotes] of this.noteMap.entries()) {
      const parts = key.split('_');
      if (parts.length !== 4) continue;
      const midi = parseInt(parts[2], 10);
      const timestamp = parseFloat(parts[3]);

      if (
        midi === displayMidi &&
        matchesTimestamp(playbackNote.startTime, timestamp)
      ) {
        return graphicalNotes[0];
      }
    }

    return null;
  }

  /**
   * Find GraphicalNotes for multiple PlaybackNotes.
   * Filters out notes that couldn't be found.
   */
  findGraphicalNotes(playbackNotes: PlaybackNote[]): GraphicalNote[] {
    const result: GraphicalNote[] = [];

    for (const playbackNote of playbackNotes) {
      const graphicalNote = this.findGraphicalNote(playbackNote);
      if (graphicalNote) {
        result.push(graphicalNote);
      }
    }

    return result;
  }

  /**
   * Creates a composite key for the note map.
   * Format: "{partIdx}_{staffIdx}_{midiNote}_{timestamp}"
   */
  private makeKey(partIdx: number, staffIdx: number, midiNote: number, timestamp: number): string {
    return `${partIdx}_${staffIdx}_${midiNote}_${timestamp.toFixed(3)}`;
  }

  /**
   * Check if the index has been built.
   */
  get indexed(): boolean {
    return this.isIndexed;
  }

  /**
   * Get the number of indexed note positions.
   */
  get size(): number {
    return this.noteMap.size;
  }

  /**
   * Find a GraphicalNote using Rust's pre-computed osmdMatchKey.
   * This is simpler and more reliable than recalculating timestamps.
   */
  findGraphicalNoteByKey(osmdMatchKey: string): GraphicalNote | null {
    const matches = this.noteMap.get(osmdMatchKey);
    return matches?.[0] || null;
  }
}
