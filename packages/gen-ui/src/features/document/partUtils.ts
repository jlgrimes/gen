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
 * Parse a measure into part blocks, where each block contains
 * the main line plus any && voice continuation lines.
 */
function parseMeasureIntoPartBlocks(measure: string): string[][] {
  const lines = measure.split('\n');
  const blocks: string[][] = [];
  let currentBlock: string[] = [];

  for (const line of lines) {
    const trimmed = line.trim();
    if (trimmed === '') continue;

    if (trimmed.startsWith('&&')) {
      // Voice continuation - add to current block
      currentBlock.push(trimmed);
    } else {
      // New part line - save previous block and start new one
      if (currentBlock.length > 0) {
        blocks.push(currentBlock);
      }
      currentBlock = [trimmed];
    }
  }

  // Don't forget the last block
  if (currentBlock.length > 0) {
    blocks.push(currentBlock);
  }

  return blocks;
}

/**
 * Extract a single part's source from a multi-part score.
 * Preserves YAML metadata at the end.
 * Handles && voice continuation lines - they stay with their parent part.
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
    const partBlocks = parseMeasureIntoPartBlocks(measure);

    if (partIndex >= partBlocks.length) continue;

    const partBlock = partBlocks[partIndex];

    if (measureIdx === 0) {
      // First measure has @part: prefixes - extract the note content after @part:instrument
      const mainLine = partBlock[0];
      const match = mainLine.match(/^@part:\S+\s*(.*)/);
      if (match) {
        const extractedLines = [match[1].trim()];
        // Add any && voice continuation lines
        for (let i = 1; i < partBlock.length; i++) {
          extractedLines.push(partBlock[i]);
        }
        resultMeasures.push(extractedLines.join('\n'));
      }
    } else {
      // Subsequent measures - include main line and all && lines
      resultMeasures.push(partBlock.join('\n'));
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
  const match = afterPrefix.match(/^([a-zA-Z-]+)/);
  if (match) {
    // Remove :treble/:bass suffix if present
    return match[1].replace(/:(treble|bass)$/, '');
  }
  return 'unknown';
}

function capitalize(str: string): string {
  return str.charAt(0).toUpperCase() + str.slice(1).toLowerCase();
}
