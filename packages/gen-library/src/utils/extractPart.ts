/**
 * Extracts a specific instrument's part from a multi-part .gen file.
 * Lines with @part:instrument are instrument-specific.
 * Lines without @part: are shared (rests, tutti sections).
 */
export function extractPart(content: string, instrument: string): string | null {
  const lines = content.split('\n');
  const partLines: string[] = [];
  const normalizedInstrument = instrument.toLowerCase();
  let hasAnyParts = false;
  let foundRequestedPart = false;

  for (const line of lines) {
    const partMatch = line.match(/^@part:(\S+)\s*(.*)/);

    if (partMatch) {
      hasAnyParts = true;
      if (partMatch[1].toLowerCase() === normalizedInstrument) {
        foundRequestedPart = true;
        partLines.push(partMatch[2]);
      }
    } else if (!line.startsWith('---') && !line.match(/^[a-z-]+:/)) {
      partLines.push(line);
    }
  }

  if (!hasAnyParts) return null;
  if (!foundRequestedPart) return null;
  return partLines.join('\n').trim();
}

export function getInstruments(content: string): string[] {
  const instruments = new Set<string>();
  for (const line of content.split('\n')) {
    const match = line.match(/^@part:(\S+)/);
    if (match) instruments.add(match[1].toLowerCase());
  }
  return Array.from(instruments).sort();
}

export function extractMetadata(content: string): string {
  const endMatch = content.match(/\n(---\n[\s\S]*?\n---)\s*$/);
  if (endMatch) return endMatch[1];
  const startMatch = content.match(/^(---\n[\s\S]*?\n---)/);
  if (startMatch) return startMatch[1];
  return '';
}
