// GenApp - main application shell that composes all features
// This is a thin layout component that wires features together

import { useState, useRef, useEffect, useCallback, useMemo } from 'react';
import { jsPDF } from 'jspdf';
import 'svg2pdf.js';
import { Download, Eye, EyeOff, Menu, Code } from 'lucide-react';

// Features
import { useDocumentStore, Sidebar } from '@/features/document';
import {
  useInstrumentStore,
  useCurrentInstrumentGroup,
  InstrumentToolbar,
  parseModPointsFromSource,
  getModPointsForGroup,
  updateSourceWithModPoint,
} from '@/features/instrument';
import {
  usePlaybackStore,
  usePlaybackEngine,
  PlaybackControls,
} from '@/features/playback';
import { useOSMD } from '@/features/sheet-music';
import { GenMonacoEditor } from '@/features/editor';

// Shared components and hooks
import { SideDrawer } from '@/components/ui/side-drawer';
import { EditorOverlay } from '@/components/ui/editor-overlay';
import { AppMenubar } from '@/components/AppMenubar';
import { MidiImportDialog, type MidiImportMode } from '@/components/MidiImportDialog';
import { useBreakpoint } from '@/hooks/useBreakpoint';
import { useContainerWidth } from '@/hooks/useContainerWidth';

// Adapter types
import type {
  CompilerAdapter,
  FileAdapter,
  PlaybackAdapter,
  UrlAdapter,
  StorageAdapter,
} from '@/adapters/types';
import type { ScoreInfo } from '@/features/document';

// Letter size in mm for PDF export
const LETTER_WIDTH_MM = 215.9;
const LETTER_HEIGHT_MM = 279.4;

export interface GenAppProps {
  compiler: CompilerAdapter;
  files: FileAdapter;
  playback?: PlaybackAdapter;
  url?: UrlAdapter;
  examples: ScoreInfo[];
  storage?: StorageAdapter;
}

export function GenApp({
  compiler,
  files,
  playback,
  url,
  examples,
  storage,
}: GenAppProps) {
  const { isTablet, isMobileOrTablet } = useBreakpoint();

  // Refs
  const sheetMusicRef = useRef<HTMLDivElement>(null);

  // Local UI state (not in stores)
  const [isDrawerOpen, setIsDrawerOpen] = useState(false);
  const [isEditorVisible, setIsEditorVisible] = useState(true);
  const [isEditorOverlayOpen, setIsEditorOverlayOpen] = useState(false);
  const [midiDialogOpen, setMidiDialogOpen] = useState(false);

  // Container width for OSMD re-render (triggers re-render on resize)
  useContainerWidth(sheetMusicRef);

  // Initialize stores with adapters
  const initDocument = useDocumentStore(s => s.init);
  const initPlayback = usePlaybackStore(s => s.init);
  const initInstrument = useInstrumentStore(s => s.initFromUrl);

  useEffect(() => {
    initDocument(storage ?? null, examples);
  }, [storage, examples, initDocument]);

  useEffect(() => {
    initPlayback(playback ?? null);
  }, [playback, initPlayback]);

  useEffect(() => {
    // Get instrument from URL if present
    const hash = window.location.hash.slice(1);
    const [, search] = hash.split('?');
    const params = new URLSearchParams(search);
    initInstrument(params.get('instrument'));
  }, [initInstrument]);

  // Get state from stores
  const {
    genSource,
    currentDocument,
    selectedExample,
    isDirty,
    setGenSource,
    saveDocument,
    newDocument: handleNewDocument,
    importDocument,
    importMidiFromFile,
  } = useDocumentStore();

  // Check if MIDI import is available
  const hasMidiImport = !!storage?.convertMidiData;

  // Handle MIDI import from dialog
  const handleMidiImport = useCallback(
    async (file: File, mode: MidiImportMode) => {
      await importMidiFromFile(file, { mode });
      setMidiDialogOpen(false);
    },
    [importMidiFromFile],
  );

  const currentInstrumentGroup = useCurrentInstrumentGroup();

  // OSMD rendering
  const { osmd, isCompiling, error, renderCount } = useOSMD({
    containerRef: sheetMusicRef,
    compiler,
  });

  // Playback
  const loadPlaybackData = usePlaybackStore(s => s.loadPlaybackData);
  const currentPlaybackData = usePlaybackStore(s => s.currentPlaybackData);
  const { clef, octaveShift, additionalTranspose, transposeIndex } =
    useInstrumentStore();

  // Load playback data when source or settings change
  useEffect(() => {
    if (!playback || !genSource.trim()) return;

    const TRANSPOSE_OPTIONS = [
      { label: 'C' },
      { label: 'Bb' },
      { label: 'Eb' },
      { label: 'F' },
    ];
    const transposeKey = TRANSPOSE_OPTIONS[transposeIndex]?.label as
      | 'C'
      | 'Bb'
      | 'Eb'
      | 'F'
      | undefined;

    loadPlaybackData(genSource, {
      clef,
      octaveShift,
      instrumentGroup: currentInstrumentGroup,
      transposeKey,
      additionalTranspose:
        additionalTranspose !== 0 ? additionalTranspose : undefined,
    });
  }, [
    playback,
    genSource,
    clef,
    octaveShift,
    currentInstrumentGroup,
    transposeIndex,
    additionalTranspose,
    loadPlaybackData,
  ]);

  // Playback engine hook
  const { play, pause, stop, seek, isReady } = usePlaybackEngine({
    osmd,
    osmdRenderCount: renderCount,
  });

  // Multi-part = more than one unique instrument (hide instrument dropdown)
  // Single-part scores still show the dropdown even if they have @part: syntax
  const isMultiPart = useMemo(() => {
    if (!currentPlaybackData) return false;
    const instruments = new Set(
      currentPlaybackData.notes
        .filter(n => n.instrument)
        .map(n => n.instrument),
    );
    return instruments.size > 1;
  }, [currentPlaybackData]);

  // Mod points for editor
  const modPoints = useMemo(
    () => parseModPointsFromSource(genSource),
    [genSource],
  );
  const modPointsForGroup = useMemo(
    () => getModPointsForGroup(modPoints, currentInstrumentGroup),
    [modPoints, currentInstrumentGroup],
  );

  const handleModPointToggle = useCallback(
    (line: number, currentShift: number | null) => {
      if (!currentInstrumentGroup) return;

      let newShift: number | null;
      if (currentShift === null) {
        newShift = 1;
      } else if (currentShift === 1) {
        newShift = -1;
      } else {
        newShift = null;
      }

      const updatedSource = updateSourceWithModPoint(
        genSource,
        line,
        currentInstrumentGroup,
        newShift,
      );
      setGenSource(updatedSource);
    },
    [genSource, currentInstrumentGroup, setGenSource],
  );

  // Close drawer on desktop
  useEffect(() => {
    if (!isMobileOrTablet) {
      setIsDrawerOpen(false);
    }
  }, [isMobileOrTablet]);

  // Keyboard shortcuts
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key === 's') {
        e.preventDefault();
        saveDocument();
      }
      if ((e.metaKey || e.ctrlKey) && e.key === 'n') {
        e.preventDefault();
        handleNewDocument();
      }
      if ((e.metaKey || e.ctrlKey) && e.key === 'o') {
        e.preventDefault();
        importDocument();
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [saveDocument, handleNewDocument, importDocument]);

  // PDF export
  const exportToPdf = useCallback(async () => {
    const svgs = sheetMusicRef.current?.querySelectorAll('svg');
    if (!svgs || svgs.length === 0) return;

    const baseName =
      currentDocument?.name ||
      selectedExample?.replace(/\.gen$/, '') ||
      'score';

    const pdf = new jsPDF({
      orientation: 'portrait',
      unit: 'mm',
      format: 'letter',
    });

    for (let i = 0; i < svgs.length; i++) {
      if (i > 0) {
        pdf.addPage('letter', 'portrait');
      }
      await pdf.svg(svgs[i], {
        x: 0,
        y: 0,
        width: LETTER_WIDTH_MM,
        height: LETTER_HEIGHT_MM,
      });
    }

    const pdfData = pdf.output('arraybuffer');
    await files.savePdf(new Uint8Array(pdfData), `${baseName}.pdf`);
  }, [currentDocument, selectedExample, files]);

  // URL handler
  const handleOpenDocs = useCallback(() => {
    url?.openExternal('https://docs.gen.band');
  }, [url]);

  // Derived state
  const shouldAutoFocus = !currentDocument && !selectedExample;

  // Render
  return (
    <div className="flex flex-col h-screen w-screen">
      {/* Menubar - desktop only */}
      {!isMobileOrTablet && (
        <AppMenubar
          onNew={handleNewDocument}
          onOpen={importDocument}
          onImportMidi={() => setMidiDialogOpen(true)}
          onSave={saveDocument}
          onExportPdf={exportToPdf}
          hasMidiImport={hasMidiImport}
          isEditorVisible={isEditorVisible}
          onToggleEditor={() => setIsEditorVisible(!isEditorVisible)}
          onOpenDocs={url ? handleOpenDocs : undefined}
        />
      )}

      {/* MIDI Import Dialog */}
      <MidiImportDialog
        open={midiDialogOpen}
        onOpenChange={setMidiDialogOpen}
        onImport={handleMidiImport}
      />

      {/* Main content area */}
      <div className="flex flex-1 min-h-0">
        {/* Side Drawer for mobile/tablet */}
      {isMobileOrTablet && (
        <SideDrawer
          isOpen={isDrawerOpen}
          onClose={() => setIsDrawerOpen(false)}
          title="Scores"
          width={isTablet ? 'wide' : 'default'}
        >
          <Sidebar
            variant="drawer"
            onClose={() => setIsDrawerOpen(false)}
            onOpenDocs={url ? handleOpenDocs : undefined}
          />
        </SideDrawer>
      )}

      {/* Editor Overlay for mobile/tablet */}
      {isMobileOrTablet && (
        <EditorOverlay
          isOpen={isEditorOverlayOpen}
          onClose={() => setIsEditorOverlayOpen(false)}
          title="Editor"
          isCompiling={isCompiling}
        >
          <GenMonacoEditor
            value={genSource}
            onChange={setGenSource}
            error={error}
            instrumentGroup={currentInstrumentGroup}
            modPointsForGroup={modPointsForGroup}
            onModPointToggle={handleModPointToggle}
            autoFocus={shouldAutoFocus}
          />
        </EditorOverlay>
      )}

      {/* Desktop Sidebar */}
      {!isMobileOrTablet && (
        <Sidebar
          variant="fixed"
          onOpenDocs={url ? handleOpenDocs : undefined}
          onOpenMidiDialog={() => setMidiDialogOpen(true)}
        />
      )}

      {/* Main content */}
      <div className="flex-1 h-full flex flex-col min-w-0">
        {/* Header */}
        {isMobileOrTablet ? (
          <div className="flex border-b border-border bg-white shrink-0">
            <div className="flex items-center">
              <button
                onClick={() => setIsDrawerOpen(true)}
                className="p-3 hover:bg-gray-100 text-gray-700"
                aria-label="Open menu"
              >
                <Menu size={20} />
              </button>
              <h2 className="font-semibold text-sm">
                {currentDocument?.name ||
                  selectedExample?.split('/').pop()?.replace('.gen', '') ||
                  'Untitled'}
                {isDirty && ' *'}
              </h2>
            </div>

            <div className="flex-1 flex items-center justify-end gap-2 pr-3">
              {playback && currentPlaybackData && (
                <PlaybackControls
                  onPlay={play}
                  onPause={pause}
                  onStop={stop}
                  onSeek={seek}
                  isReady={isReady}
                  compact
                />
              )}
              <button
                onClick={() => setIsEditorOverlayOpen(true)}
                className="p-2 rounded-md hover:bg-gray-100 text-gray-700"
                title="Open editor"
              >
                <Code size={18} />
              </button>
              <button
                onClick={exportToPdf}
                className="flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 rounded-md transition-colors"
                title="Export to PDF"
              >
                <Download size={14} />
                {isTablet && 'Export PDF'}
              </button>
            </div>
          </div>
        ) : (
          <div className="flex shrink-0">
            {/* Editor header */}
            <div className="w-[40%] p-3 border-b border-r border-border flex items-center justify-between bg-white">
              <h2 className="font-semibold text-sm">
                Editor
                {isCompiling && (
                  <span className="ml-2 text-xs text-muted-foreground">
                    compiling...
                  </span>
                )}
              </h2>
              <button
                onClick={() => setIsEditorVisible(!isEditorVisible)}
                className="p-1.5 text-gray-500 hover:text-gray-700 hover:bg-gray-100 rounded transition-colors"
                title={isEditorVisible ? 'Hide editor' : 'Show editor'}
              >
                {isEditorVisible ? <Eye size={16} /> : <EyeOff size={16} />}
              </button>
            </div>

            {/* Sheet music header */}
            <div className="flex-1 p-3 border-b border-border flex items-center justify-between bg-white">
              <h2 className="font-semibold text-sm">Sheet Music</h2>
              <div className="flex items-center gap-2">
                {playback && currentPlaybackData && (
                  <PlaybackControls
                    onPlay={play}
                    onPause={pause}
                    onStop={stop}
                    onSeek={seek}
                    isReady={isReady}
                  />
                )}
                <button
                  onClick={exportToPdf}
                  className="flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 rounded-md transition-colors"
                  title="Export to PDF"
                >
                  <Download size={14} />
                  Export PDF
                </button>
              </div>
            </div>
          </div>
        )}

        {/* Body */}
        <div className="flex-1 flex min-h-0">
          {/* Desktop editor */}
          {!isMobileOrTablet && isEditorVisible && (
            <div className="w-[40%] h-full border-r border-border bg-white overflow-hidden">
              <GenMonacoEditor
                value={genSource}
                onChange={setGenSource}
                error={error}
                instrumentGroup={currentInstrumentGroup}
                modPointsForGroup={modPointsForGroup}
                onModPointToggle={handleModPointToggle}
                autoFocus={shouldAutoFocus}
              />
            </div>
          )}

          {/* Sheet music */}
          <div
            className={
              !isMobileOrTablet && isEditorVisible
                ? 'w-[60%] h-full'
                : 'w-full h-full'
            }
          >
            <div className="h-full flex flex-col">
              <InstrumentToolbar source={genSource} isMultiPart={isMultiPart} />
              <div className="flex-1 overflow-auto p-4">
                <div ref={sheetMusicRef} className="w-full" />
              </div>
            </div>
          </div>
        </div>
      </div>
      </div>
    </div>
  );
}
