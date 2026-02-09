import type { SearchResponse } from '../types';

const GEN_LIBRARY_URL = process.env.GEN_LIBRARY_URL || 'http://localhost:3001';

export async function searchScores(
  query: string,
  category?: string,
  limit: number = 10
): Promise<SearchResponse> {
  const url = new URL('/api/scores', GEN_LIBRARY_URL);
  url.searchParams.set('q', query);
  if (category) url.searchParams.set('category', category);
  url.searchParams.set('limit', limit.toString());

  const response = await fetch(url.toString());
  return response.json();
}

export const searchScoresTool = {
  name: 'search_scores',
  description: 'Search the music library to find available scores. Use this when the user wants to browse or explore options, or when they ask what music is available.',
  input_schema: {
    type: 'object',
    properties: {
      query: {
        type: 'string',
        description: 'Search text (e.g., "beethoven", "jazz", "movie themes", "easy piano")',
      },
      category: {
        type: 'string',
        description: 'Optional category filter (e.g., "classical", "jazz", "movies", "video-games")',
      },
      limit: {
        type: 'number',
        description: 'Maximum number of results to return (default 10)',
      },
    },
    required: ['query'],
  },
} as const;
