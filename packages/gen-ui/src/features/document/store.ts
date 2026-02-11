// Document store - manages user documents, examples, and source text

import { create } from 'zustand';
import type { UserDocument, ScoreInfo } from './types';
import type { StorageAdapter, MidiImportOptions, MusicXmlImportOptions, ImageImportOptions } from '@/adapters/types';

interface DocumentState {
  // State
  currentDocument: UserDocument | null;
  userDocuments: UserDocument[];
  genSource: string;
  selectedExample: string | null;
  isDirty: boolean;
  examples: ScoreInfo[];
  /** Maps source line number (1-indexed) to measure index (0-indexed) */
  lineToMeasure: Record<number, number> | null;

  // Adapter (set once on init)
  storage: StorageAdapter | null;
}

interface DocumentActions {
  // Initialization
  init: (storage: StorageAdapter | null, examples: ScoreInfo[]) => Promise<void>;

  // Source editing
  setGenSource: (source: string) => void;
  setLineToMeasure: (mapping: Record<number, number> | null) => void;

  // Document operations
  newDocument: (skipConfirmation?: boolean) => boolean;
  saveDocument: () => Promise<void>;
  selectDocument: (doc: UserDocument, skipConfirmation?: boolean) => boolean;
  deleteDocument: (id: string) => Promise<void>;
  importDocument: () => Promise<void>;
  importMidi: () => Promise<void>;
  importMidiFromFile: (file: File, options: MidiImportOptions) => Promise<void>;
  importMusicXmlFromFile: (file: File, options: MusicXmlImportOptions) => Promise<void>;
  importImageFromFile: (imagePages: Uint8Array[], options: ImageImportOptions) => Promise<void>;

  // Example operations
  selectExample: (example: ScoreInfo, skipConfirmation?: boolean) => boolean;

  // Internal helpers
  confirmUnsavedChanges: (action: string) => boolean;
}

export type DocumentStore = DocumentState & DocumentActions;

export const useDocumentStore = create<DocumentStore>((set, get) => ({
  // Initial state
  currentDocument: null,
  userDocuments: [],
  genSource: '',
  selectedExample: null,
  isDirty: false,
  examples: [],
  lineToMeasure: null,
  storage: null,

  // Initialize with adapter and examples
  init: async (storage, examples) => {
    set({ storage, examples });
    if (storage) {
      const docs = await storage.listDocuments();
      set({ userDocuments: docs });
    }
    // Default to star-wars.gen on startup
    const defaultExample = examples.find(e => e.name === 'ensemble/star-wars.gen');
    if (defaultExample) {
      set({
        genSource: defaultExample.content,
        selectedExample: defaultExample.name,
      });
    }
  },

  // Set source text and track dirty state
  setGenSource: (source) => {
    const { currentDocument } = get();
    const isDirty = currentDocument
      ? source !== currentDocument.content
      : source.trim() !== '';
    set({ genSource: source, isDirty });
  },

  // Set line-to-measure mapping (from compilation result)
  setLineToMeasure: (mapping) => {
    set({ lineToMeasure: mapping });
  },

  // Helper to confirm before losing unsaved changes
  confirmUnsavedChanges: (action) => {
    const { isDirty } = get();
    if (isDirty) {
      return confirm(`You have unsaved changes. ${action} anyway?`);
    }
    return true;
  },

  // Create new empty document
  newDocument: (skipConfirmation = false) => {
    if (!skipConfirmation && !get().confirmUnsavedChanges('Create new document')) {
      return false;
    }
    set({
      currentDocument: null,
      genSource: '',
      selectedExample: null,
      isDirty: false,
    });
    return true;
  },

  // Save current document (prompts for name if new)
  saveDocument: async () => {
    const { storage, currentDocument, genSource } = get();
    if (!storage) return;

    let doc: UserDocument;
    if (currentDocument) {
      doc = { ...currentDocument, content: genSource, updatedAt: Date.now() };
    } else {
      const name = prompt('Enter score name:', 'Untitled Score');
      if (!name) return;
      doc = {
        id: crypto.randomUUID(),
        name,
        content: genSource,
        createdAt: Date.now(),
        updatedAt: Date.now(),
      };
    }

    await storage.saveDocument(doc);
    const docs = await storage.listDocuments();
    set({
      currentDocument: doc,
      userDocuments: docs,
      isDirty: false,
      selectedExample: null,
    });
  },

  // Select and load a user document
  selectDocument: (doc, skipConfirmation = false) => {
    if (!skipConfirmation && !get().confirmUnsavedChanges('Load document')) {
      return false;
    }
    set({
      currentDocument: doc,
      genSource: doc.content,
      selectedExample: null,
      isDirty: false,
    });
    return true;
  },

  // Delete a document
  deleteDocument: async (id) => {
    const { storage, currentDocument } = get();
    if (!storage) return;
    if (!confirm('Are you sure you want to delete this document?')) return;

    await storage.deleteDocument(id);

    // If deleting current document, clear editor
    if (currentDocument?.id === id) {
      set({
        currentDocument: null,
        genSource: '',
        isDirty: false,
      });
    }

    const docs = await storage.listDocuments();
    set({ userDocuments: docs });
  },

  // Import document from file
  importDocument: async () => {
    const { storage } = get();
    if (!storage) return;

    const imported = await storage.importFromFile();
    if (imported) {
      await storage.saveDocument(imported);
      const docs = await storage.listDocuments();
      set({
        currentDocument: imported,
        genSource: imported.content,
        userDocuments: docs,
        selectedExample: null,
        isDirty: false,
      });
    }
  },

  // Import from MIDI file (legacy - uses file picker)
  importMidi: async () => {
    const { storage } = get();
    if (!storage?.importFromMidiWithPicker) return;

    const genSource = await storage.importFromMidiWithPicker();
    if (genSource) {
      set({
        currentDocument: null,
        genSource,
        selectedExample: null,
        isDirty: true,
      });
    }
  },

  // Import from MIDI file with options (new - uses dialog)
  importMidiFromFile: async (file: File, options: MidiImportOptions) => {
    const { storage } = get();
    if (!storage?.convertMidiData) return;

    const arrayBuffer = await file.arrayBuffer();
    const data = new Uint8Array(arrayBuffer);
    // Pass filename so it can be used as default title
    const genSource = await storage.convertMidiData(data, { ...options, filename: file.name });
    if (genSource) {
      set({
        currentDocument: null,
        genSource,
        selectedExample: null,
        isDirty: true,
      });
    }
  },

  // Import from MusicXML file with options
  importMusicXmlFromFile: async (file: File, options: MusicXmlImportOptions) => {
    const { storage } = get();
    if (!storage?.convertMusicXmlData) return;

    const arrayBuffer = await file.arrayBuffer();
    const data = new Uint8Array(arrayBuffer);
    // Pass filename so it can be used as default title
    const genSource = await storage.convertMusicXmlData(data, { ...options, filename: file.name });
    if (genSource) {
      set({
        currentDocument: null,
        genSource,
        selectedExample: null,
        isDirty: true,
      });
    }
  },

  // Import from image/PDF via Claude Vision API
  importImageFromFile: async (imagePages: Uint8Array[], options: ImageImportOptions) => {
    const { storage } = get();
    if (!storage?.convertImageData) return;

    const genSource = await storage.convertImageData(imagePages, options);
    if (genSource) {
      set({
        currentDocument: null,
        genSource,
        selectedExample: null,
        isDirty: true,
      });
    }
  },

  // Select and load an example
  selectExample: (example, skipConfirmation = false) => {
    if (!skipConfirmation && !get().confirmUnsavedChanges('Load example')) {
      return false;
    }
    set({
      currentDocument: null,
      genSource: example.content,
      selectedExample: example.name,
      isDirty: false,
    });
    return true;
  },
}));
