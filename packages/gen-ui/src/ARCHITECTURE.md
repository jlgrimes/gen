# Gen UI Architecture

## Overview

Gen UI uses a **feature-based architecture** where each feature is a self-contained module with its own components, hooks, stores, and types.

## Directory Structure

```
src/
├── features/           # Feature modules
│   ├── document/       # Document management
│   ├── instrument/     # Instrument settings
│   ├── playback/       # Audio playback
│   ├── sheet-music/    # OSMD rendering
│   └── editor/         # Code editor
├── adapters/           # External integration types
├── components/ui/      # Shared UI primitives
├── hooks/              # Shared hooks
├── lib/                # Shared utilities
└── GenApp.tsx          # Main app shell
```

## Features

### document
Manages user documents, examples, and the sidebar browser.
- **Store**: `useDocumentStore` - documents, source text, dirty state
- **Component**: `Sidebar` - document browser UI

### instrument
Manages instrument presets, transposition, and clef settings.
- **Store**: `useInstrumentStore` - instrument index, transpose, clef, zoom
- **Component**: `InstrumentToolbar` - instrument selector UI
- **Utilities**: Key signature calculations, mod point parsing

### playback
Manages audio playback and note highlighting.
- **Store**: `usePlaybackStore` - playback data caching, playback state
- **Hook**: `usePlaybackEngine` - AudioContext and highlight sync
- **Component**: `PlaybackControls` - play/pause/stop UI

### sheet-music
Manages OSMD rendering and compilation.
- **Hook**: `useOSMD` - OSMD instance, compile/render

### editor
Monaco-based code editor with Gen syntax highlighting.
- **Component**: `GenMonacoEditor` - editor with TextMate grammar

## State Management

Uses **Zustand** for global state with **direct store imports** for inter-feature communication:

```typescript
// In playback feature
import { useInstrumentStore } from '@/features/instrument';
const instrumentIndex = useInstrumentStore(s => s.instrumentIndex);
```

## Adapters

External integrations (compiler, storage, playback) are injected as props to GenApp, then passed to feature stores via `init()`:

```typescript
useEffect(() => {
  initDocument(storage ?? null, examples);
}, [storage, examples]);
```

## Quick Navigation

| Looking for... | Go to... |
|----------------|----------|
| Document state | `features/document/store.ts` |
| Sidebar component | `features/document/Sidebar.tsx` |
| Instrument settings | `features/instrument/store.ts` |
| Instrument presets | `features/instrument/constants.ts` |
| Playback data cache | `features/playback/store.ts` |
| Audio engine | `features/playback/PlaybackEngine.ts` |
| OSMD rendering | `features/sheet-music/useOSMD.ts` |
| Code editor | `features/editor/GenMonacoEditor.tsx` |
| Adapter types | `adapters/types.ts` |
