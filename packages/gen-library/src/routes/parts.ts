import { Hono } from 'hono';
import type { SearchService } from '../services/types';
import type { StorageService } from '../storage/types';
import { extractPart, extractMetadata, getInstruments } from '../utils/extractPart';

export function createPartsRoutes(search: SearchService, storage: StorageService) {
  const app = new Hono();

  app.get('/', async (c) => {
    const { song, instrument } = c.req.query();

    if (!song || !instrument) {
      return c.json({ error: 'Both song and instrument are required' }, 400);
    }

    const result = await search.search({ query: song, limit: 1 });
    if (result.hits.length === 0) {
      return c.json({ error: `Song not found: ${song}` }, 404);
    }

    const doc = result.hits[0];
    const fullContent = await storage.getContent(doc.path);
    if (!fullContent) {
      return c.json({ error: 'Content not found' }, 404);
    }

    const partContent = extractPart(fullContent, instrument);
    if (partContent === null) {
      const available = getInstruments(fullContent);
      if (available.length === 0) {
        // Single-instrument score
        return c.json({
          song: { id: doc.id, title: doc.title, composer: doc.composer },
          instrument: 'all',
          content: fullContent
            .replace(/\n---\n[\s\S]*?\n---\s*$/, '')
            .replace(/^---\n[\s\S]*?\n---\n/, '')
            .trim(),
          metadata: extractMetadata(fullContent),
        });
      }
      return c.json({ error: `Instrument '${instrument}' not found`, available }, 404);
    }

    return c.json({
      song: { id: doc.id, title: doc.title, composer: doc.composer },
      instrument,
      content: partContent,
      metadata: extractMetadata(fullContent),
    });
  });

  return app;
}
