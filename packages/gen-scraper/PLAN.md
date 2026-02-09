# Gen-Scraper Implementation Plan

## Overview

Create `gen-scraper`, a TypeScript + Bun package for scraping MIDI and MusicXML files from music sites, converting them to Gen format, and indexing them in Meilisearch.

## Package Structure

```
packages/gen-scraper/
├── package.json
├── tsconfig.json
├── src/
│   ├── index.ts                    # CLI entry point
│   ├── types.ts                    # Core interfaces
│   │
│   ├── core/
│   │   ├── crawler.ts              # Main crawl orchestrator
│   │   ├── queue.ts                # Job queue management
│   │   ├── politeness.ts           # Rate limiting, robots.txt
│   │   └── converter.ts            # MIDI/MusicXML -> Gen pipeline
│   │
│   ├── sites/
│   │   ├── base.ts                 # Abstract SiteScraper interface
│   │   ├── imslp.ts                # IMSLP-specific scraper
│   │   ├── musescore.ts            # MuseScore-specific scraper
│   │   └── index.ts                # Site registry
│   │
│   ├── storage/
│   │   ├── meilisearch.ts          # Meilisearch client wrapper
│   │   └── types.ts                # Index schema definitions
│   │
│   ├── agent/                      # Optional Claude agent integration
│   │   ├── tools.ts                # Agent tools (fetchPage, extractMetadata)
│   │   └── scrapeAgent.ts          # Agent for complex scraping tasks
│   │
│   └── utils/
│       ├── http.ts                 # HTTP client with retry/backoff
│       └── logger.ts               # Logging utilities
```

## Implementation Steps

### Step 1: Package Setup
- Create `packages/gen-scraper/package.json` following gen-ai pattern
- Create `tsconfig.json`
- Dependencies: `meilisearch`, `@anthropic-ai/sdk`, `robots-parser`, `cheerio`, `gen-wasm`

### Step 2: Core Types (`src/types.ts`)
```typescript
export interface ScrapedScore {
  id: string;
  title: string;
  composer: string;
  sourceUrl: string;
  sourceSite: 'imslp' | 'musescore' | string;
  genContent: string;
  instruments?: string[];
  key?: string;
  timeSignature?: string;
  tempo?: number;
  genre?: string;
  period?: string;
  scrapedAt: number;
  conversionStatus: 'success' | 'partial' | 'failed';
}

export interface SiteConfig {
  name: string;
  baseUrl: string;
  rateLimit: { requestsPerMinute: number; minDelayMs: number };
}
```

### Step 3: Politeness Module (`src/core/politeness.ts`)
- Fetch and parse robots.txt for each site
- Enforce rate limits (default: 6s between requests)
- Block disallowed URLs
- Identify with `gen-scraper/1.0` user agent

### Step 4: Meilisearch Integration (`src/storage/meilisearch.ts`)
- Initialize index with schema
- Searchable: title, composer, instruments, genre, period
- Filterable: sourceSite, conversionStatus, instruments
- Batch insert for efficiency

### Step 5: Converter (`src/core/converter.ts`)
- Use gen-wasm for in-process MIDI/MusicXML to Gen conversion
- Track conversion status and warnings
- Handle MXL (compressed MusicXML) files

### Step 6: Site Scraper Base Class (`src/sites/base.ts`)
```typescript
export abstract class SiteScraper {
  abstract readonly config: SiteConfig;
  abstract initialize(): Promise<void>;
  abstract discoverScores(options: DiscoverOptions): AsyncGenerator<string>;
  abstract extractDownloadLinks(pageUrl: string): Promise<DownloadLink[]>;
  abstract downloadFile(link: DownloadLink): Promise<Buffer>;
  abstract extractMetadata(pageUrl: string): Promise<Partial<ScrapedScore>>;
}
```

### Step 7: IMSLP Scraper (`src/sites/imslp.ts`)
- Use MediaWiki API for work discovery
- Handle `imslpdisclaimeraccepted` cookie
- Extract MIDI/MusicXML links from work pages
- Rate limit: 10 requests/minute

### Step 8: MuseScore Scraper (`src/sites/musescore.ts`)
- Focus on public domain content
- Handle API authentication
- Skip Pro-only content gracefully

### Step 9: Crawler Orchestrator (`src/core/crawler.ts`)
- Coordinate site scrapers
- Manage job queue
- Handle errors and retries
- Progress reporting

### Step 10: CLI Interface (`src/index.ts`)
```
Usage: bun run src/index.ts <command> [options]

Commands:
  scrape --site=<imslp|musescore> --limit=<n> --composer=<name>
  search <query>
```

### Step 11: Claude Agent (Optional) (`src/agent/`)
- Tools for complex page parsing
- Metadata extraction from unstructured text
- Follow gen-ai agentic loop pattern

## Key Files to Reference
- `packages/gen-ai/src/agent.ts` - Agentic loop pattern
- `packages/gen-ai/package.json` - Package structure
- `packages/gen-library/package.json` - Bun build pattern

## Verification
1. Run `bun run src/index.ts scrape --site=imslp --limit=5` and verify scores indexed
2. Run `bun run src/index.ts search "beethoven sonata"` and verify search works
3. Check Meilisearch dashboard for indexed documents
4. Verify robots.txt compliance by checking logs