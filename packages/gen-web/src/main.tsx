import React from 'react';
import ReactDOM from 'react-dom/client';
import { Analytics } from '@vercel/analytics/react';
import { GenApp } from 'gen-ui';
import { wasmCompiler, browserFiles, wasmPlayback, browserStorage, wasmInstruments } from './adapters';
import { scores as examples } from 'gen-scores';
import './app.css';

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <GenApp
      compiler={wasmCompiler}
      files={browserFiles}
      playback={wasmPlayback}
      examples={examples}
      storage={browserStorage}
      instruments={wasmInstruments}
    />
    <Analytics />
  </React.StrictMode>
);
