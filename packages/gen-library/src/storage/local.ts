import { readFile } from 'fs/promises';
import { join } from 'path';
import type { StorageService } from './types';

export class LocalStorageService implements StorageService {
  constructor(private baseDir: string) {}

  async getContent(path: string): Promise<string | null> {
    try {
      return await readFile(join(this.baseDir, path), 'utf-8');
    } catch {
      return null;
    }
  }
}
