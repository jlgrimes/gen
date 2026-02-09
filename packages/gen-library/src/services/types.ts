export interface ScoreDocument {
  id: string;
  title: string;
  composer: string;
  category: string;
  tags: string[];
  path: string;
  createdAt: number;
  updatedAt: number;
}

export interface SearchOptions {
  query?: string;
  category?: string;
  composer?: string;
  limit?: number;
  offset?: number;
}

export interface SearchResult {
  hits: ScoreDocument[];
  totalHits: number;
  limit: number;
  offset: number;
  processingTimeMs: number;
}

export interface SearchService {
  search(options: SearchOptions): Promise<SearchResult>;
  getDocument(id: string): Promise<ScoreDocument | null>;
  getCategories(): Promise<Array<{ name: string; count: number }>>;
  getComposers(): Promise<string[]>;
}
