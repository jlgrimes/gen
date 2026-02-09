import type { PartResponse, PartErrorResponse } from '../types';

const GEN_LIBRARY_URL = process.env.GEN_LIBRARY_URL || 'http://localhost:3001';

export async function getPart(song: string, instrument: string): Promise<PartResponse | PartErrorResponse> {
  const url = new URL('/api/parts', GEN_LIBRARY_URL);
  url.searchParams.set('song', song);
  url.searchParams.set('instrument', instrument);

  const response = await fetch(url.toString());
  return response.json();
}

export const getPartTool = {
  name: 'get_part',
  description: 'Search for a song and get a specific instrument part. Use this when the user wants to play a specific piece on their instrument.',
  input_schema: {
    type: 'object',
    properties: {
      song: {
        type: 'string',
        description: 'The name of the song to search for (e.g., "Clair de Lune", "Symphony No. 5", "Fly Me to the Moon")',
      },
      instrument: {
        type: 'string',
        description: 'The instrument to get the part for (e.g., "trumpet", "cello", "piano", "clarinet", "flute")',
      },
    },
    required: ['song', 'instrument'],
  },
} as const;
