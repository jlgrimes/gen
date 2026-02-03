import type { ScoreInfo, ScoresAdapter } from '../types';

interface GraphQLScore {
  path: string;
  content: string;
}

interface GraphQLResponse {
  data?: {
    scores: GraphQLScore[];
  };
  errors?: Array<{ message: string }>;
}

/**
 * Fetches all scores from a GraphQL API endpoint.
 * The API should support a `scores` query returning `{ path, content }`.
 */
export async function fetchRemoteScores(apiUrl: string): Promise<ScoreInfo[]> {
  const query = `
    query {
      scores {
        path
        content
      }
    }
  `;

  const response = await fetch(apiUrl, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify({ query }),
  });

  if (!response.ok) {
    throw new Error(`Failed to fetch scores: ${response.status} ${response.statusText}`);
  }

  const json: GraphQLResponse = await response.json();

  if (json.errors && json.errors.length > 0) {
    throw new Error(`GraphQL errors: ${json.errors.map(e => e.message).join(', ')}`);
  }

  if (!json.data?.scores) {
    throw new Error('No scores data in response');
  }

  // Transform GraphQL response to ScoreInfo format
  // The API returns `path` (e.g., "ensemble/star-wars.gen") which maps to `name`
  return json.data.scores.map(score => ({
    name: score.path,
    content: score.content,
  }));
}

/**
 * Creates a ScoresAdapter that fetches from a remote GraphQL API.
 */
export function createRemoteScoresAdapter(apiUrl: string): ScoresAdapter {
  return {
    fetchScores: () => fetchRemoteScores(apiUrl),
  };
}

/**
 * Creates a ScoresAdapter that returns static/local scores.
 */
export function createLocalScoresAdapter(scores: ScoreInfo[]): ScoresAdapter {
  return {
    fetchScores: () => Promise.resolve(scores),
  };
}
