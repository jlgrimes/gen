export interface PartResponse {
  song: {
    id: string;
    title: string;
    composer: string;
  };
  instrument: string;
  content: string;
  metadata: {
    title?: string;
    composer?: string;
    key?: string;
    time?: string;
    tempo?: number;
  };
}

export interface PartErrorResponse {
  error: string;
  available?: string[];
}

export interface ScoreDocument {
  id: string;
  title: string;
  composer: string;
  category: string;
  tags: string[];
  path: string;
}

export interface SearchResponse {
  hits: ScoreDocument[];
  totalHits: number;
  limit: number;
  offset: number;
  processingTimeMs: number;
}

export interface AgentResponse {
  message: string;
  score?: {
    title: string;
    composer: string;
    instrument: string;
    content: string;
  };
  options?: ScoreDocument[];
}
