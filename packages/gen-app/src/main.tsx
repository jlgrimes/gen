import React, { useState, useEffect, useRef } from 'react';
import ReactDOM from 'react-dom/client';
import { GenApp, fetchRemoteScores, type ScoreInfo } from 'gen-ui';
import { tauriCompiler, tauriFiles, tauriPlayback, tauriUrl, tauriStorage, tauriInstruments } from './adapters';
import { scores as localScores } from 'gen-scores';
import './app.css';

// Feature flag: Use remote scores API if VITE_SCORES_API_URL is set
const SCORES_API_URL = import.meta.env.VITE_SCORES_API_URL as string | undefined;

function App() {
  const [examples, setExamples] = useState<ScoreInfo[]>(localScores);
  const [isLoading, setIsLoading] = useState(!!SCORES_API_URL);
  const [error, setError] = useState<string | null>(null);
  const hasFetched = useRef(false);

  useEffect(() => {
    if (!SCORES_API_URL || hasFetched.current) {
      return;
    }

    hasFetched.current = true;

    // Fetch remote scores as examples
    fetchRemoteScores(SCORES_API_URL)
      .then(remoteScores => {
        setExamples(remoteScores);
        setError(null);
      })
      .catch(err => {
        console.error('Failed to fetch remote scores, falling back to local:', err);
        setError(`Failed to load remote scores: ${err.message}. Using local scores.`);
      })
      .finally(() => {
        setIsLoading(false);
      });
  }, []);

  if (isLoading) {
    return (
      <div className="flex h-screen w-screen items-center justify-center bg-gray-50">
        <div className="text-center">
          <div className="animate-spin rounded-full h-8 w-8 border-b-2 border-gray-900 mx-auto mb-4"></div>
          <p className="text-gray-600">Loading scores...</p>
        </div>
      </div>
    );
  }

  return (
    <>
      {error && (
        <div className="fixed top-0 left-0 right-0 bg-yellow-100 border-b border-yellow-300 px-4 py-2 text-sm text-yellow-800 z-50">
          {error}
        </div>
      )}
      <GenApp
        compiler={tauriCompiler}
        files={tauriFiles}
        playback={tauriPlayback}
        url={tauriUrl}
        examples={examples}
        storage={tauriStorage}
        instruments={tauriInstruments}
      />
    </>
  );
}

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);
