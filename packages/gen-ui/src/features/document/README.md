# Document Feature

Manages user documents, examples, and the sidebar browser.

## Files

- `store.ts` - Zustand store for document state (currentDocument, userDocuments, genSource, etc.)
- `Sidebar.tsx` - Document browser UI component
- `types.ts` - UserDocument, ScoreInfo types
- `index.ts` - Public exports

## State

- `currentDocument` - Currently open user document (or null)
- `userDocuments` - List of saved user documents
- `genSource` - Current editor content
- `selectedExample` - Currently selected example (or null)
- `isDirty` - Whether there are unsaved changes
- `examples` - List of example scores

## Actions

- `setGenSource(source)` - Update editor content
- `newDocument()` - Create new empty document
- `saveDocument()` - Save current document
- `selectDocument(doc)` - Load a user document
- `deleteDocument(id)` - Delete a document
- `importDocument()` - Import from .gen file
- `importMidi()` - Import from MIDI file
- `selectExample(example)` - Load an example

## Dependencies

- **Uses**: `StorageAdapter` (injected via `init()`)
- **Used by**: editor, sheet-music features (via `genSource`)
