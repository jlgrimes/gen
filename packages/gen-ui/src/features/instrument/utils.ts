// Instrument utilities - key signature calculations, mod points parsing

import type { InstrumentGroup } from '@/adapters/types';
import { KEY_TO_FIFTHS, FIFTHS_TO_KEY } from './constants';

export interface ModPoint {
  line: number;
  octaveShift: number;
}

export interface ModPoints {
  eb: ModPoint[];
  bb: ModPoint[];
}

// Convert chromatic semitones to fifths position change
export function chromaticToFifths(semitones: number): number {
  const normalized = ((semitones % 12) + 12) % 12;
  const mapping: Record<number, number> = {
    0: 0, // C -> 0 fifths
    1: -5, // C#/Db -> Db (-5 fifths)
    2: 2, // D -> 2 fifths
    3: -3, // Eb -> -3 fifths
    4: 4, // E -> 4 fifths
    5: -1, // F -> -1 fifth
    6: 6, // F#/Gb -> F# (6 fifths)
    7: 1, // G -> 1 fifth
    8: -4, // Ab -> -4 fifths
    9: 3, // A -> 3 fifths
    10: -2, // Bb -> -2 fifths
    11: 5, // B -> 5 fifths
  };
  return mapping[normalized] ?? 0;
}

// Parse key signature from Gen source (from YAML metadata)
export function parseKeySignatureFromSource(source: string): string {
  const keyMatch = source.match(
    /key-signature:\s*"?(#+|b+|[A-Ga-g][#b]?m?)"?/,
  );
  if (keyMatch) {
    const value = keyMatch[1];
    if (/^#+$/.test(value)) {
      const sharpCount = value.length;
      const sharpKeys = ['C', 'G', 'D', 'A', 'E', 'B', 'F#', 'C#'];
      return sharpKeys[Math.min(sharpCount, 7)] || 'C';
    }
    if (/^b+$/.test(value)) {
      const flatCount = value.length;
      const flatKeys = ['C', 'F', 'Bb', 'Eb', 'Ab', 'Db', 'Gb', 'Cb'];
      return flatKeys[Math.min(flatCount, 7)] || 'C';
    }
    return value;
  }
  return 'C';
}

// Get the transposed key name and accidentals display
export function getTransposedKeyInfo(
  baseKey: string,
  semitones: number,
): { key: string; display: string } {
  const baseFifths = KEY_TO_FIFTHS[baseKey] ?? 0;
  const transposeFifths = chromaticToFifths(semitones);
  let newFifths = baseFifths + transposeFifths;

  if (newFifths > 7) newFifths -= 12;
  if (newFifths < -7) newFifths += 12;

  const newKey = FIFTHS_TO_KEY[newFifths.toString()] ?? 'C';

  let accidentals = '';
  if (newFifths > 0) {
    accidentals = '#'.repeat(newFifths);
  } else if (newFifths < 0) {
    accidentals = 'b'.repeat(-newFifths);
  }

  return { key: newKey, display: accidentals || '(no accidentals)' };
}

// Parse mod points from source text
export function parseModPointsFromSource(source: string): ModPoints {
  const result: ModPoints = { eb: [], bb: [] };
  const lines = source.split('\n');

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const lineNum = i + 1;

    const modPointRegex = /@(eb|bb):(\^|_)/gi;
    let match;
    while ((match = modPointRegex.exec(line)) !== null) {
      const group = match[1].toLowerCase() as 'eb' | 'bb';
      const shift = match[2] === '^' ? 1 : -1;
      result[group].push({ line: lineNum, octaveShift: shift });
    }
  }

  return result;
}

// Update source with a mod point change
export function updateSourceWithModPoint(
  source: string,
  lineNum: number,
  group: InstrumentGroup,
  newShift: number | null,
): string {
  const lines = source.split('\n');
  const lineIndex = lineNum - 1;

  if (lineIndex < 0 || lineIndex >= lines.length) return source;

  let line = lines[lineIndex];

  // Remove existing mod point for this group
  const groupRegex = new RegExp(`\\s*@${group}:[\\^_]`, 'gi');
  line = line.replace(groupRegex, '');

  // Add new mod point if shift is not null
  if (newShift !== null) {
    const modifier = newShift > 0 ? '^' : '_';
    const groupLabel = group.charAt(0).toUpperCase() + group.slice(1);
    line = `${line.trimEnd()} @${groupLabel}:${modifier}`;
  }

  lines[lineIndex] = line;
  return lines.join('\n');
}

// Get mod points for a specific instrument group as a Map
export function getModPointsForGroup(
  modPoints: ModPoints,
  group: InstrumentGroup | undefined,
): Map<number, number> {
  if (!group) return new Map();
  const points = modPoints[group];
  return new Map(points.map(p => [p.line, p.octaveShift]));
}
