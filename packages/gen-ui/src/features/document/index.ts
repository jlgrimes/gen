// Document feature public API
// Manages user documents, examples, and the sidebar browser

export { useDocumentStore } from './store';
export type { DocumentStore } from './store';
export { Sidebar } from './Sidebar';
export type { UserDocument, ScoreInfo } from './types';
export { getPartsFromSource, extractPartSource } from './partUtils';
export type { PartInfo } from './partUtils';
