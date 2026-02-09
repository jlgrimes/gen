import { Hono } from 'hono';
import { cors } from 'hono/cors';
import { dirname, join } from 'path';
import { LocalSearchService } from './services/local';
import { LocalStorageService } from './storage/local';
import { createPartsRoutes } from './routes/parts';
import { createScoresRoutes } from './routes/scores';
import { createMetaRoutes } from './routes/meta';

// Resolve scores directory from gen-scores package
const genScoresPath = dirname(require.resolve('gen-scores/package.json'));
const SCORES_DIR = join(genScoresPath, 'scores');

// Dependency injection - swap these for production
const searchService = new LocalSearchService(SCORES_DIR);
const storageService = new LocalStorageService(SCORES_DIR);

const app = new Hono();

app.use('/*', cors({ origin: '*' }));
app.get('/health', (c) => c.json({ status: 'ok' }));

// Primary endpoint - search by song + instrument
app.route('/api/parts', createPartsRoutes(searchService, storageService));

// Secondary endpoints
app.route('/api/scores', createScoresRoutes(searchService, storageService));
app.route('/api', createMetaRoutes(searchService));

const port = process.env.PORT || 3001;
console.log(`Gen Library API running on http://localhost:${port}`);

export default {
  port,
  fetch: app.fetch,
};
