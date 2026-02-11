import { invoke } from '@tauri-apps/api/core';
import { appDataDir, join } from '@tauri-apps/api/path';
import { open, save } from '@tauri-apps/plugin-dialog';
import {
  exists,
  mkdir,
  readDir,
  readTextFile,
  writeTextFile,
  writeFile,
  readFile,
  remove,
} from '@tauri-apps/plugin-fs';
import type {
  CompilerAdapter,
  FileAdapter,
  CompileResult,
  CompileOptions,
  PlaybackAdapter,
  PlaybackResult,
  UrlAdapter,
  StorageAdapter,
  UserDocument,
  MidiConvertResult,
  MidiImportOptions,
  MusicXmlConvertResult,
  MusicXmlImportOptions,
  ImageConvertResult,
  ImageImportOptions,
  InstrumentAdapter,
  InstrumentInfo,
} from 'gen-ui';

export const tauriCompiler: CompilerAdapter = {
  async compile(source: string, options: CompileOptions): Promise<CompileResult> {
    return invoke<CompileResult>('compile_gen_with_mod_points', {
      source,
      clef: options.clef,
      octaveShift: options.octaveShift,
      instrumentGroup: options.instrumentGroup ?? null,
      transposeKey: options.transposeKey ?? null,
      additionalTranspose: options.additionalTranspose ?? null,
    });
  },
};

export const tauriFiles: FileAdapter = {
  async savePdf(data: Uint8Array, suggestedName: string): Promise<void> {
    const filePath = await save({
      defaultPath: suggestedName,
      filters: [{ name: 'PDF', extensions: ['pdf'] }],
    });
    if (filePath) {
      await writeFile(filePath, data);
    }
  },
};

export const tauriPlayback: PlaybackAdapter = {
  async generatePlaybackData(source: string, options: CompileOptions): Promise<PlaybackResult> {
    return invoke<PlaybackResult>('generate_playback_data', {
      source,
      clef: options.clef,
      octaveShift: options.octaveShift,
      instrumentGroup: options.instrumentGroup ?? null,
      transposeKey: options.transposeKey ?? null,
      additionalTranspose: options.additionalTranspose ?? null,
    });
  },
};

export const tauriUrl: UrlAdapter = {
  async openExternal(url: string): Promise<void> {
    await invoke('open_external_url', { url });
  },
};

// Helper to get the documents directory path
async function getDocumentsDir(): Promise<string> {
  const dataDir = await appDataDir();
  return await join(dataDir, 'documents');
}

// Helper to ensure documents directory exists
async function ensureDocumentsDir(): Promise<string> {
  const docsDir = await getDocumentsDir();
  if (!(await exists(docsDir))) {
    await mkdir(docsDir, { recursive: true });
  }
  return docsDir;
}

export const tauriStorage: StorageAdapter = {
  async listDocuments(): Promise<UserDocument[]> {
    const docsDir = await getDocumentsDir();

    if (!(await exists(docsDir))) {
      return [];
    }

    const entries = await readDir(docsDir);
    const documents: UserDocument[] = [];

    for (const entry of entries) {
      if (entry.name?.endsWith('.json')) {
        try {
          const filePath = await join(docsDir, entry.name);
          const content = await readTextFile(filePath);
          documents.push(JSON.parse(content));
        } catch {
          // Skip invalid files
        }
      }
    }

    return documents.sort((a, b) => b.updatedAt - a.updatedAt);
  },

  async getDocument(id: string): Promise<UserDocument | null> {
    const docsDir = await getDocumentsDir();
    const filePath = await join(docsDir, `${id}.json`);

    if (!(await exists(filePath))) {
      return null;
    }

    const content = await readTextFile(filePath);
    return JSON.parse(content);
  },

  async saveDocument(doc: UserDocument): Promise<void> {
    const docsDir = await ensureDocumentsDir();
    const filePath = await join(docsDir, `${doc.id}.json`);
    await writeTextFile(filePath, JSON.stringify(doc, null, 2));
  },

  async deleteDocument(id: string): Promise<void> {
    const docsDir = await getDocumentsDir();
    const filePath = await join(docsDir, `${id}.json`);
    if (await exists(filePath)) {
      await remove(filePath);
    }
  },

  async exportToFile(doc: UserDocument): Promise<void> {
    const filePath = await save({
      defaultPath: `${doc.name}.gen`,
      filters: [{ name: 'Gen Score', extensions: ['gen'] }],
    });
    if (filePath) {
      await writeTextFile(filePath, doc.content);
    }
  },

  async importFromFile(): Promise<UserDocument | null> {
    const filePath = await open({
      filters: [{ name: 'Gen Score', extensions: ['gen'] }],
      multiple: false,
    });

    if (filePath && typeof filePath === 'string') {
      const content = await readTextFile(filePath);
      const name = filePath.split('/').pop()?.replace('.gen', '') || 'Imported Score';
      return {
        id: crypto.randomUUID(),
        name,
        content,
        createdAt: Date.now(),
        updatedAt: Date.now(),
      };
    }
    return null;
  },

  // Legacy method - uses file picker with default options
  async importFromMidiWithPicker(): Promise<string | null> {
    const filePath = await open({
      filters: [{ name: 'MIDI Files', extensions: ['mid', 'midi'] }],
      multiple: false,
    });

    if (filePath && typeof filePath === 'string') {
      // Read MIDI file as binary
      const midiData = await readFile(filePath);

      // Convert to Gen using the Rust command
      const result = await invoke<MidiConvertResult>('convert_midi_to_gen', {
        midiData: Array.from(midiData),
        pianoMode: false,
      });

      if (result.status === 'success' && result.gen_source) {
        return result.gen_source;
      } else {
        // Could show error to user here
        console.error('MIDI conversion failed:', result.error?.message);
        return null;
      }
    }
    return null;
  },

  // Convert MIDI data directly with options
  async convertMidiData(data: Uint8Array, options: MidiImportOptions): Promise<string | null> {
    const result = await invoke<MidiConvertResult>('convert_midi_to_gen', {
      midiData: Array.from(data),
      pianoMode: options.mode === 'piano',
      filename: options.filename ?? null,
    });

    if (result.status === 'success' && result.gen_source) {
      return result.gen_source;
    } else {
      console.error('MIDI conversion failed:', result.error?.message);
      return null;
    }
  },

  // Convert MusicXML data directly with options
  async convertMusicXmlData(data: Uint8Array, options: MusicXmlImportOptions): Promise<string | null> {
    const result = await invoke<MusicXmlConvertResult>('convert_musicxml_to_gen', {
      musicxmlData: Array.from(data),
      instrument: options.instrument ?? null,
      filename: options.filename ?? null,
    });

    if (result.status === 'success' && result.gen_source) {
      return result.gen_source;
    } else {
      console.error('MusicXML conversion failed:', result.error?.message);
      return null;
    }
  },

  // Convert image/PDF data to Gen via Claude Vision API
  async convertImageData(imagePages: Uint8Array[], options: ImageImportOptions): Promise<string | null> {
    const result = await invoke<ImageConvertResult>('convert_image_to_gen', {
      imagePages: imagePages.map(page => Array.from(page)),
      apiKey: options.apiKey,
      filename: options.filename ?? null,
    });

    if (result.status === 'success' && result.gen_source) {
      return result.gen_source;
    } else {
      console.error('Image conversion failed:', result.error?.message);
      return null;
    }
  },
};

export const tauriInstruments: InstrumentAdapter = {
  async listInstruments(): Promise<InstrumentInfo[]> {
    return invoke<InstrumentInfo[]>('list_instruments');
  },
};
