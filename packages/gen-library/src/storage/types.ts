export interface StorageService {
  getContent(path: string): Promise<string | null>;
}
