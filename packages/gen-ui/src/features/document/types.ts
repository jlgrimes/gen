// Document feature types

export interface UserDocument {
  id: string;           // UUID
  name: string;         // Display name (e.g., "My First Song")
  content: string;      // Gen source code
  createdAt: number;    // Unix timestamp
  updatedAt: number;    // Unix timestamp
}

export interface ScoreInfo {
  name: string;
  content: string;
}
