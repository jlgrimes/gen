import { Hono } from 'hono';
import type { SearchService } from '../services/types';

export function createMetaRoutes(search: SearchService) {
  const app = new Hono();
  app.get('/categories', async (c) => c.json(await search.getCategories()));
  app.get('/composers', async (c) => c.json(await search.getComposers()));
  return app;
}
