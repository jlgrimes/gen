// Part utilities for extracting individual parts from multi-part scores

export interface PartInfo {
  index: number;      // 0-based part index
  instrument: string; // e.g., "trumpet", "trombone"
  label: string;      // e.g., "Trumpet 1", "Trumpet 2", "Trombone"
}

/**
 * Parse @part: lines from source to get part info.
 * Returns empty array for single-part scores.
 */
export function getPartsFromSource(source: string): PartInfo[] {
  const lines = source.split('\n');
  const partLines: string[] = [];

  // Find all @part: lines (they're in the first measure, before the first blank line)
  for (const line of lines) {
    const trimmed = line.trim();
    if (trimmed === '') break; // End of first measure
    if (trimmed.startsWith('---')) break; // Hit metadata
    if (trimmed.startsWith('@part:')) {
      partLines.push(trimmed);
    }
  }

  if (partLines.length === 0) return [];

  // Count instrument occurrences for numbering
  const instrumentCounts = new Map<string, number>();
  for (const line of partLines) {
    const instrument = parseInstrumentFromPartLine(line);
    instrumentCounts.set(instrument, (instrumentCounts.get(instrument) || 0) + 1);
  }

  // Generate part info with labels
  const instrumentSeen = new Map<string, number>();
  const parts: PartInfo[] = [];

  for (let i = 0; i < partLines.length; i++) {
    const instrument = parseInstrumentFromPartLine(partLines[i]);
    const total = instrumentCounts.get(instrument) || 1;
    const seen = (instrumentSeen.get(instrument) || 0) + 1;
    instrumentSeen.set(instrument, seen);

    const label = total > 1
      ? `${capitalize(instrument)} ${seen}`
      : capitalize(instrument);

    parts.push({ index: i, instrument, label });
  }

  return parts;
}

/**
 * Extract a single part's source from a multi-part score.
 * Preserves YAML metadata at the end.
 */
export function extractPartSource(source: string, partIndex: number): string {
  // Split off YAML metadata (at the end, between --- delimiters)
  const metadataMatch = source.match(/\n---\n[\s\S]*?---\s*$/);
  const metadata = metadataMatch ? metadataMatch[0] : '';
  const musicSection = metadataMatch
    ? source.slice(0, source.length - metadata.length)
    : source;

  // Split music into measures (separated by blank lines)
  const measures = musicSection.split(/\n\s*\n/).filter(m => m.trim());

  if (measures.length === 0) return metadata.trim();

  const resultMeasures: string[] = [];

  for (let measureIdx = 0; measureIdx < measures.length; measureIdx++) {
    const measure = measures[measureIdx];
    const lines = measure.split('\n').filter(l => l.trim());

    if (measureIdx === 0) {
      // First measure has @part: prefixes - extract the note content after @part:instrument
      const partLine = lines[partIndex];
      if (partLine) {
        // Extract content after @part:instrument (there may be a space or the notes directly follow)
        const match = partLine.match(/^@part:\S+\s*(.*)/);
        if (match) {
          resultMeasures.push(match[1].trim());
        }
      }
    } else {
      // Subsequent measures - just take the line at partIndex
      const partLine = lines[partIndex];
      if (partLine) {
        resultMeasures.push(partLine.trim());
      }
    }
  }

  // Join measures with blank lines and append metadata
  const result = resultMeasures.join('\n\n');
  return metadata ? `${result}${metadata}` : result;
}

/**
 * Parse instrument name from a @part: line.
 * Handles formats like "@part:trumpet", "@part:piano:treble"
 */
function parseInstrumentFromPartLine(line: string): string {
  // Remove @part: prefix and get the instrument part
  const afterPrefix = line.replace(/^@part:/, '');
  // Take first word (instrument name, before any space or colon for stave specifier)
  const match = afterPrefix.match(/^(\S+)/);
  if (match) {
    // Remove :treble/:bass suffix if present
    return match[1].replace(/:(treble|bass)$/, '');
  }
  return 'unknown';
}

function capitalize(str: string): string {
  return str.charAt(0).toUpperCase() + str.slice(1).toLowerCase();
}
