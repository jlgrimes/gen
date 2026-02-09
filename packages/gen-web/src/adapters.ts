import init, { compile_with_mod_points, generate_playback_data, list_instruments, convert_midi_to_gen, convert_musicxml_to_gen } from 'gen-wasm';
import { openDB, type IDBPDatabase } from 'idb';
import type { CompilerAdapter, FileAdapter, PlaybackAdapter, StorageAdapter, UserDocument, InstrumentAdapter, MidiImportOptions, MusicXmlImportOptions } from 'gen-ui';

let initialized = false;

async function ensureInit() {
  if (!initialized) {
    await init();
    initialized = true;
  }
}

export const wasmCompiler: CompilerAdapter = {
  async compile(source, options) {
    await ensureInit();
    try {
      const xml = compile_with_mod_points(
        source,
        options.clef,
        options.octaveShift,
        options.instrumentGroup ?? undefined,
        options.transposeKey ?? undefined,
        options.additionalTranspose ?? undefined
      );
      return { status: 'success', xml };
    } catch (e: unknown) {
      // WASM throws error message as JSON string
      const errorStr = e instanceof Error ? e.message : String(e);
      try {
        return { status: 'error', error: JSON.parse(errorStr) };
      } catch {
        return { status: 'error', error: { message: errorStr, line: null, column: null } };
      }
    }
  },
};

export const browserFiles: FileAdapter = {
  async savePdf(data, suggestedName) {
    const blob = new Blob([new Uint8Array(data)], { type: 'application/pdf' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = suggestedName;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
  },
};

export const wasmPlayback: PlaybackAdapter = {
  async generatePlaybackData(source, options) {
    await ensureInit();
    try {
      const json = generate_playback_data(
        source,
        options.clef,
        options.octaveShift,
        options.instrumentGroup ?? undefined,
        options.transposeKey ?? undefined,
        options.additionalTranspose ?? undefined
      );
      return { status: 'success', data: JSON.parse(json) };
    } catch (e: unknown) {
      const errorStr = e instanceof Error ? e.message : String(e);
      try {
        return { status: 'error', error: JSON.parse(errorStr) };
      } catch {
        return { status: 'error', error: { message: errorStr, line: null, column: null } };
      }
    }
  },
};

// IndexedDB storage for browser
const DB_NAME = 'gen-documents';
const STORE_NAME = 'documents';
const DB_VERSION = 1;

interface GenDocumentsDB {
  documents: {
    key: string;
    value: UserDocument;
  };
}

let dbInstance: IDBPDatabase<GenDocumentsDB> | null = null;

async function getDB(): Promise<IDBPDatabase<GenDocumentsDB>> {
  if (dbInstance) return dbInstance;

  dbInstance = await openDB<GenDocumentsDB>(DB_NAME, DB_VERSION, {
    upgrade(db) {
      if (!db.objectStoreNames.contains(STORE_NAME)) {
        db.createObjectStore(STORE_NAME, { keyPath: 'id' });
      }
    },
  });

  return dbInstance;
}

export const browserStorage: StorageAdapter = {
  async listDocuments(): Promise<UserDocument[]> {
    const db = await getDB();
    const docs = await db.getAll(STORE_NAME);
    return docs.sort((a: UserDocument, b: UserDocument) => b.updatedAt - a.updatedAt);
  },

  async getDocument(id: string): Promise<UserDocument | null> {
    const db = await getDB();
    return (await db.get(STORE_NAME, id)) || null;
  },

  async saveDocument(doc: UserDocument): Promise<void> {
    const db = await getDB();
    await db.put(STORE_NAME, doc);
  },

  async deleteDocument(id: string): Promise<void> {
    const db = await getDB();
    await db.delete(STORE_NAME, id);
  },

  async exportToFile(doc: UserDocument): Promise<void> {
    const blob = new Blob([doc.content], { type: 'text/plain' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${doc.name}.gen`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
  },

  async importFromFile(): Promise<UserDocument | null> {
    return new Promise((resolve) => {
      const input = document.createElement('input');
      input.type = 'file';
      input.accept = '.gen';
      input.onchange = async (e) => {
        const file = (e.target as HTMLInputElement).files?.[0];
        if (file) {
          const content = await file.text();
          const name = file.name.replace('.gen', '');
          resolve({
            id: crypto.randomUUID(),
            name,
            content,
            createdAt: Date.now(),
            updatedAt: Date.now(),
          });
        } else {
          resolve(null);
        }
      };
      input.oncancel = () => resolve(null);
      input.click();
    });
  },

  async convertMidiData(data: Uint8Array, options: MidiImportOptions): Promise<string | null> {
    await ensureInit();
    try {
      const pianoMode = options.mode === 'piano';
      const defaultTitle = options.filename?.replace(/\.(mid|midi)$/i, '') ?? undefined;
      const genSource = convert_midi_to_gen(data, pianoMode, defaultTitle);
      return genSource;
    } catch (e) {
      console.error('MIDI conversion error:', e);
      return null;
    }
  },

  async convertMusicXmlData(data: Uint8Array, options: MusicXmlImportOptions): Promise<string | null> {
    await ensureInit();
    try {
      const defaultTitle = options.filename?.replace(/\.(xml|musicxml|mxl)$/i, '') ?? undefined;
      const genSource = convert_musicxml_to_gen(data, options.instrument ?? undefined, defaultTitle);
      return genSource;
    } catch (e) {
      console.error('MusicXML conversion error:', e);
      return null;
    }
  },
};

export const wasmInstruments: InstrumentAdapter = {
  async listInstruments() {
    await ensureInit();
    const json = list_instruments();
    return JSON.parse(json);
  },
};
