// GenMonacoEditor - Monaco-based code editor with Gen syntax highlighting

import { useEffect, useRef } from 'react';
import * as monaco from 'monaco-editor';
import { Registry } from 'monaco-textmate';
import { wireTmGrammars } from 'monaco-editor-textmate';
import { loadWASM } from 'onigasm';
import type { CompileError, InstrumentGroup, SourceSpan } from '@/adapters/types';

// Import grammar as raw JSON
import genGrammar from '../../../../../grammar/gen.tmLanguage.json';
import { registerGenCompletionProvider } from './genCompletionProvider';

// Track if WASM is already loaded (onigasm throws if loaded twice)
let wasmLoaded = false;
let stylesInjected = false;

// Inject custom styles for Monaco decorations
function injectMonacoStyles() {
  if (stylesInjected) return;
  const style = document.createElement('style');
  style.textContent = `
    .playback-highlight-line {
      background-color: rgba(59, 130, 246, 0.2) !important;
    }
    .playback-highlight-gutter {
      background-color: rgba(59, 130, 246, 0.5);
      width: 3px !important;
      margin-left: 3px;
    }
    /* Per-note highlighting during playback */
    .playback-note-highlight {
      background-color: rgba(59, 130, 246, 0.45) !important;
      border-radius: 2px;
    }
  `;
  document.head.appendChild(style);
  stylesInjected = true;
}

// Initialize TextMate grammar at module load time
const initPromise: Promise<void> = (async () => {
  try {
    // Inject custom styles for decorations
    injectMonacoStyles();

    // Load onigasm WASM (only once)
    if (!wasmLoaded) {
      const wasmUrl = new URL('onigasm/lib/onigasm.wasm', import.meta.url).href;
      await loadWASM(wasmUrl);
      wasmLoaded = true;
      console.log('[Gen] WASM loaded');
    }

    // Register the Gen language
    monaco.languages.register({
      id: 'gen',
      extensions: ['.gen'],
      aliases: ['Gen', 'gen'],
    });
    console.log('[Gen] Language registered');

    // Register completion provider for IntelliSense
    registerGenCompletionProvider(monaco);
    console.log('[Gen] Completion provider registered');

    // Create a registry for TextMate grammars
    const registry = new Registry({
      getGrammarDefinition: async (scopeName: string) => {
        if (scopeName === 'source.gen') {
          return {
            format: 'json' as const,
            content: genGrammar as unknown as object,
          };
        }
        return {
          format: 'json' as const,
          content: {},
        };
      },
    });

    // Wire up the grammar to Monaco
    const grammars = new Map<string, string>();
    grammars.set('gen', 'source.gen');

    await wireTmGrammars(monaco, registry, grammars);
    console.log('[Gen] TextMate grammars wired up successfully');
  } catch (err) {
    console.error('[Gen] Failed to initialize TextMate grammar:', err);
  }
})();

interface GenMonacoEditorProps {
  value: string;
  onChange: (value: string) => void;
  error?: CompileError | null;
  placeholder?: string;
  instrumentGroup?: InstrumentGroup;
  modPointsForGroup?: Map<number, number>;
  onModPointToggle?: (line: number, currentShift: number | null) => void;
  autoFocus?: boolean;
  /** Called when cursor line changes (for scroll sync) */
  onCursorLineChange?: (line: number) => void;
  /** Ref to expose the Monaco editor instance for external cursor control */
  editorInstanceRef?: React.MutableRefObject<monaco.editor.IStandaloneCodeEditor | null>;
  /** Lines to highlight during playback (doesn't move cursor) - can be multiple for multi-line measures */
  playbackHighlightLines?: number[];
  /** Source spans of notes to highlight during playback */
  playbackHighlightNotes?: SourceSpan[];
}

export function GenMonacoEditor({
  value,
  onChange,
  error,
  placeholder: _placeholder,
  instrumentGroup: _instrumentGroup,
  modPointsForGroup: _modPointsForGroup,
  onModPointToggle: _onModPointToggle,
  autoFocus = false,
  onCursorLineChange,
  editorInstanceRef,
  playbackHighlightLines,
  playbackHighlightNotes,
}: GenMonacoEditorProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const editorRef = useRef<monaco.editor.IStandaloneCodeEditor | null>(null);
  const valueRef = useRef(value);
  const isInternalChange = useRef(false);
  const onCursorLineChangeRef = useRef(onCursorLineChange);
  const noteHighlightDecorationsRef = useRef<string[]>([]);
  const playbackHighlightDecorationsRef = useRef<string[]>([]);

  // Keep callback ref updated
  useEffect(() => {
    onCursorLineChangeRef.current = onCursorLineChange;
  }, [onCursorLineChange]);

  // Initialize editor
  useEffect(() => {
    if (!containerRef.current) return;

    let disposed = false;

    (async () => {
      await initPromise;

      if (disposed || !containerRef.current) return;

      const editor = monaco.editor.create(containerRef.current, {
        value,
        language: 'gen',
        theme: 'vs',
        fontSize: 14,
        fontFamily: "ui-monospace, SFMono-Regular, 'SF Mono', Menlo, Monaco, Consolas, monospace",
        lineNumbers: 'on',
        minimap: { enabled: false },
        scrollBeyondLastLine: false,
        automaticLayout: true,
        wordWrap: 'off',
        lineHeight: 20,
        padding: { top: 12, bottom: 12 },
        renderLineHighlight: 'line',
        selectionHighlight: true,
        occurrencesHighlight: 'off',
        folding: false,
        glyphMargin: false,
        lineDecorationsWidth: 12,
        lineNumbersMinChars: 3,
        overviewRulerBorder: false,
        scrollbar: {
          verticalScrollbarSize: 10,
          horizontalScrollbarSize: 10,
        },
        contextmenu: false, // Use native browser context menu for paste
      });

      editorRef.current = editor;

      // Expose editor instance to parent via ref
      if (editorInstanceRef) {
        editorInstanceRef.current = editor;
      }

      // Force re-tokenization now that TextMate is wired up
      const model = editor.getModel();
      if (model) {
        // Trigger re-tokenization by briefly changing and restoring the language
        monaco.editor.setModelLanguage(model, 'plaintext');
        monaco.editor.setModelLanguage(model, 'gen');
      }

      // Listen for changes
      editor.onDidChangeModelContent(() => {
        if (isInternalChange.current) return;
        const newValue = editor.getValue();
        valueRef.current = newValue;
        onChange(newValue);
      });

      // Listen for cursor position changes (for scroll sync)
      editor.onDidChangeCursorPosition((e) => {
        if (onCursorLineChangeRef.current) {
          onCursorLineChangeRef.current(e.position.lineNumber);
        }
      });

      // Auto-focus if requested
      if (autoFocus) {
        editor.focus();
      }
    })();

    return () => {
      disposed = true;
      if (editorRef.current) {
        editorRef.current.dispose();
        editorRef.current = null;
      }
      if (editorInstanceRef) {
        editorInstanceRef.current = null;
      }
    };
  }, []);

  // Sync external value changes
  useEffect(() => {
    const editor = editorRef.current;
    if (!editor) return;

    if (value !== valueRef.current) {
      valueRef.current = value;
      isInternalChange.current = true;
      editor.setValue(value);
      isInternalChange.current = false;
    }
  }, [value]);

  // Update error markers (squiggly underlines)
  useEffect(() => {
    const editor = editorRef.current;
    if (!editor) return;

    const model = editor.getModel();
    if (!model) return;

    if (error && error.line !== null) {
      const line = error.line;
      const col = error.column ?? 1;
      const lineCount = model.getLineCount();

      if (line >= 1 && line <= lineCount) {
        const lineLength = model.getLineLength(line);
        const startCol = Math.min(col, lineLength + 1);
        const endCol = lineLength + 1;

        // Set error marker - this shows as squiggly underline
        monaco.editor.setModelMarkers(model, 'gen', [{
          severity: monaco.MarkerSeverity.Error,
          message: error.message,
          startLineNumber: line,
          startColumn: startCol,
          endLineNumber: line,
          endColumn: endCol,
        }]);
      }
    } else {
      // Clear markers
      monaco.editor.setModelMarkers(model, 'gen', []);
    }
  }, [error]);

  // Update playback line highlight decorations (can be multiple lines)
  useEffect(() => {
    const editor = editorRef.current;
    if (!editor) return;

    const newDecorations: monaco.editor.IModelDeltaDecoration[] = [];

    if (playbackHighlightLines && playbackHighlightLines.length > 0) {
      for (const line of playbackHighlightLines) {
        if (line >= 1) {
          newDecorations.push({
            range: new monaco.Range(line, 1, line, 1),
            options: {
              isWholeLine: true,
              linesDecorationsClassName: 'playback-highlight-gutter',
              className: 'playback-highlight-line',
            },
          });
        }
      }
    }

    playbackHighlightDecorationsRef.current = editor.deltaDecorations(
      playbackHighlightDecorationsRef.current,
      newDecorations
    );
  }, [playbackHighlightLines]);

  // Update per-note highlight decorations
  useEffect(() => {
    const editor = editorRef.current;
    if (!editor) return;

    const newDecorations: monaco.editor.IModelDeltaDecoration[] = [];

    if (playbackHighlightNotes && playbackHighlightNotes.length > 0) {
      for (const span of playbackHighlightNotes) {
        newDecorations.push({
          range: new monaco.Range(
            span.line,
            span.column,
            span.line,
            span.column + span.length
          ),
          options: {
            inlineClassName: 'playback-note-highlight',
          },
        });
      }
    }

    noteHighlightDecorationsRef.current = editor.deltaDecorations(
      noteHighlightDecorationsRef.current,
      newDecorations
    );
  }, [playbackHighlightNotes]);

  return (
    <div
      ref={containerRef}
      className="h-full w-full"
    />
  );
}
