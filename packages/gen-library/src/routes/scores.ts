import { Hono } from 'hono';
import type { SearchService } from '../services/types';
import type { StorageService } from '../storage/types';
import { getInstruments } from '../utils/extractPart';

export function createScoresRoutes(search: SearchService, storage: StorageService) {
  const app = new Hono();

  app.get('/', async (c) => {
    const { q, category, composer, limit, offset } = c.req.query();
    return c.json(
      await search.search({
        query: q,
        category,
        composer,
        limit: limit ? parseInt(limit) : undefined,
        offset: offset ? parseInt(offset) : undefined,
      })
    );
  });

  app.get('/:id', async (c) => {
    const doc = await search.getDocument(c.req.param('id'));
    if (!doc) return c.json({ error: 'Not found' }, 404);
    const content = await storage.getContent(doc.path);
    return c.json({ metadata: doc, content });
  });

  app.get('/:id/content', async (c) => {
    const doc = await search.getDocument(c.req.param('id'));
    if (!doc) return c.text('Not found', 404);
    const content = await storage.getContent(doc.path);
    return content ? c.text(content) : c.text('Not found', 404);
  });

  app.get('/:id/instruments', async (c) => {
    const doc = await search.getDocument(c.req.param('id'));
    if (!doc) return c.json({ error: 'Not found' }, 404);
    const content = await storage.getContent(doc.path);
    return content ? c.json(getInstruments(content)) : c.json({ error: 'Not found' }, 404);
  });

  return app;
}
