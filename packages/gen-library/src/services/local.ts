import { readdir, readFile } from 'fs/promises';
import { join } from 'path';
import { parse as parseYaml } from 'yaml';
import type { SearchService, ScoreDocument, SearchOptions, SearchResult } from './types';

export class LocalSearchService implements SearchService {
  private documents: ScoreDocument[] = [];
  private initialized = false;

  constructor(private scoresDir: string) {}

  private async initialize() {
    if (this.initialized) return;
    this.documents = await this.loadAllScores(this.scoresDir);
    this.initialized = true;
  }

  private async loadAllScores(dir: string, basePath = ''): Promise<ScoreDocument[]> {
    const docs: ScoreDocument[] = [];
    const entries = await readdir(dir, { withFileTypes: true });

    for (const entry of entries) {
      const fullPath = join(dir, entry.name);
      const relativePath = basePath ? `${basePath}/${entry.name}` : entry.name;

      if (entry.isDirectory()) {
        docs.push(...await this.loadAllScores(fullPath, relativePath));
      } else if (entry.name.endsWith('.gen')) {
        const content = await readFile(fullPath, 'utf-8');
        const metadata = this.parseMetadata(content);
        const category = basePath.split('/')[0] || 'uncategorized';

        docs.push({
          id: relativePath.replace(/\.gen$/, '').replace(/\//g, '-'),
          title: metadata.title || entry.name.replace(/\.gen$/, ''),
          composer: metadata.composer || 'Unknown',
          category,
          tags: metadata.tags || [],
          path: relativePath,
          createdAt: Date.now(),
          updatedAt: Date.now(),
        });
      }
    }
    return docs;
  }

  private parseMetadata(content: string): Record<string, unknown> {
    const startMatch = content.match(/^---\n([\s\S]*?)\n---/);
    if (startMatch) return (parseYaml(startMatch[1]) as Record<string, unknown>) || {};

    const endMatch = content.match(/\n---\n([\s\S]*?)\n---\s*$/);
    if (endMatch) return (parseYaml(endMatch[1]) as Record<string, unknown>) || {};

    return {};
  }

  async search(options: SearchOptions): Promise<SearchResult> {
    await this.initialize();
    const start = performance.now();
    let results = [...this.documents];

    if (options.query) {
      const q = options.query.toLowerCase();
      results = results.filter(doc =>
        doc.title.toLowerCase().includes(q) ||
        doc.composer.toLowerCase().includes(q) ||
        doc.tags.some(t => t.toLowerCase().includes(q))
      );
    }

    if (options.category) {
      results = results.filter(doc => doc.category === options.category);
    }

    if (options.composer) {
      results = results.filter(doc => doc.composer === options.composer);
    }

    const totalHits = results.length;
    const limit = options.limit || 20;
    const offset = options.offset || 0;
    results = results.slice(offset, offset + limit);

    return {
      hits: results,
      totalHits,
      limit,
      offset,
      processingTimeMs: Math.round(performance.now() - start),
    };
  }

  async getDocument(id: string): Promise<ScoreDocument | null> {
    await this.initialize();
    return this.documents.find(d => d.id === id) || null;
  }

  async getCategories(): Promise<Array<{ name: string; count: number }>> {
    await this.initialize();
    const counts = new Map<string, number>();
    for (const doc of this.documents) {
      counts.set(doc.category, (counts.get(doc.category) || 0) + 1);
    }
    return Array.from(counts.entries())
      .map(([name, count]) => ({ name, count }))
      .sort((a, b) => b.count - a.count);
  }

  async getComposers(): Promise<string[]> {
    await this.initialize();
    return Array.from(new Set(this.documents.map(d => d.composer))).sort();
  }
}
