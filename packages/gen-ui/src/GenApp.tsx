// GenApp - main application shell that composes all features
// This is a thin layout component that wires features together

import { useState, useRef, useEffect, useCallback, useMemo } from 'react';
import { jsPDF } from 'jspdf';
import 'svg2pdf.js';
import { Download, Menu, Code } from 'lucide-react';

// Features
import {
  useDocumentStore,
  Sidebar,
  getPartsFromSource,
  extractPartSource,
} from '@/features/document';
import {
  useInstrumentStore,
  useCurrentInstrumentGroup,
  InstrumentToolbar,
  ZoomPlaybackControls,
  parseModPointsFromSource,
  getModPointsForGroup,
  updateSourceWithModPoint,
} from '@/features/instrument';
import {
  usePlaybackStore,
  usePlaybackEngine,
  PlaybackControls,
} from '@/features/playback';
import { useOSMD, PartTabs, SheetMusicContainer } from '@/features/sheet-music';
import { GenMonacoEditor } from '@/features/editor';
import { useMeasureClick } from '@/features/scroll';
import { useSyncController } from '@/features/sync';
import type * as monaco from 'monaco-editor';

// Shared components and hooks
import { EditorOverlay } from '@/components/ui/editor-overlay';
import { AppMenubar } from '@/components/AppMenubar';
import {
  MidiImportDialog,
  type MidiImportMode,
} from '@/components/MidiImportDialog';
import {
  MusicXmlImportDialog,
  type MusicXmlImportOptions,
} from '@/components/MusicXmlImportDialog';
import {
  SidebarProvider,
  SidebarInset,
  useSidebar,
} from '@/components/ui/sidebar';
import { useBreakpoint } from '@/hooks/useBreakpoint';
import { useContainerWidth } from '@/hooks/useContainerWidth';

// Adapter types
import type {
  CompilerAdapter,
  FileAdapter,
  PlaybackAdapter,
  UrlAdapter,
  StorageAdapter,
  InstrumentAdapter,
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
  instruments?: InstrumentAdapter;
}

// Mobile header component - needs sidebar context
function MobileHeader({
  playback,
  hasPlaybackData,
  play,
  pause,
  stop,
  seek,
  isReady,
  onEditorOpen,
  onExportPdf,
  isTablet,
}: {
  playback?: PlaybackAdapter;
  hasPlaybackData: boolean;
  play: () => void;
  pause: () => void;
  stop: () => void;
  seek: (time: number) => void;
  isReady: boolean;
  onEditorOpen: () => void;
  onExportPdf: () => void;
  isTablet: boolean;
}) {
  const { setOpenMobile } = useSidebar();
  const currentDocument = useDocumentStore(s => s.currentDocument);
  const selectedExample = useDocumentStore(s => s.selectedExample);
  const isDirty = useDocumentStore(s => s.isDirty);

  return (
    <div className='flex border-b border-border bg-white shrink-0'>
      <div className='flex items-center'>
        <button
          onClick={() => setOpenMobile(true)}
          className='p-3 hover:bg-gray-100 text-gray-700'
          aria-label='Open menu'
        >
          <Menu size={20} />
        </button>
        <h2 className='font-semibold text-sm'>
          {currentDocument?.name ||
            selectedExample?.split('/').pop()?.replace('.gen', '') ||
            'Untitled'}
          {isDirty && ' *'}
        </h2>
      </div>

      <div className='flex-1 flex items-center justify-end gap-2 pr-3'>
        {playback && hasPlaybackData && (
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
          onClick={onEditorOpen}
          className='p-2 rounded-md hover:bg-gray-100 text-gray-700'
          title='Open editor'
        >
          <Code size={18} />
        </button>
        <button
          onClick={onExportPdf}
          className='flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 rounded-md transition-colors'
          title='Export to PDF'
        >
          <Download size={14} />
          {isTablet && 'Export PDF'}
        </button>
      </div>
    </div>
  );
}

export function GenApp({
  compiler,
  files,
  playback,
  url,
  examples,
  storage,
  instruments,
}: GenAppProps) {
  const { isTablet, isMobileOrTablet } = useBreakpoint();

  // Refs
  const sheetMusicRef = useRef<HTMLDivElement>(null);
  const sheetMusicScrollRef = useRef<HTMLDivElement>(null);
  const editorInstanceRef = useRef<monaco.editor.IStandaloneCodeEditor | null>(null);

  // Local UI state (not in stores)
  const [isEditorVisible, setIsEditorVisible] = useState(true);
  const [isEditorOverlayOpen, setIsEditorOverlayOpen] = useState(false);
  const [midiDialogOpen, setMidiDialogOpen] = useState(false);
  const [musicXmlDialogOpen, setMusicXmlDialogOpen] = useState(false);
  const [selectedPartIndex, setSelectedPartIndex] = useState<number | null>(null);

  // Container width for OSMD re-render (triggers re-render on resize)
  useContainerWidth(sheetMusicRef);

  // Initialize stores with adapters
  const initDocument = useDocumentStore(s => s.init);
  const initPlayback = usePlaybackStore(s => s.init);
  const initInstrument = useInstrumentStore(s => s.initFromUrl);
  const setInstruments = useInstrumentStore(s => s.setInstruments);

  useEffect(() => {
    initDocument(storage ?? null, examples);
  }, [storage, examples, initDocument]);

  useEffect(() => {
    initPlayback(playback ?? null);
  }, [playback, initPlayback]);

  // Load instruments from Rust
  useEffect(() => {
    if (instruments) {
      instruments.listInstruments().then(setInstruments);
    }
  }, [instruments, setInstruments]);

  useEffect(() => {
    // Get instrument from URL if present
    const hash = window.location.hash.slice(1);
    const [, search] = hash.split('?');
    const params = new URLSearchParams(search);
    initInstrument(params.get('instrument'));
  }, [initInstrument]);

  // Get state from stores (use individual selectors to prevent unnecessary re-renders)
  const genSource = useDocumentStore(s => s.genSource);
  const currentDocument = useDocumentStore(s => s.currentDocument);
  const selectedExample = useDocumentStore(s => s.selectedExample);
  const setGenSource = useDocumentStore(s => s.setGenSource);
  const saveDocument = useDocumentStore(s => s.saveDocument);
  const handleNewDocument = useDocumentStore(s => s.newDocument);
  const importDocument = useDocumentStore(s => s.importDocument);
  const importMidiFromFile = useDocumentStore(s => s.importMidiFromFile);
  const importMusicXmlFromFile = useDocumentStore(s => s.importMusicXmlFromFile);

  // Check if MIDI import is available
  const hasMidiImport = !!storage?.convertMidiData;
  // Check if MusicXML import is available
  const hasMusicXmlImport = !!storage?.convertMusicXmlData;

  // Handle MIDI import from dialog
  const handleMidiImport = useCallback(
    async (file: File, mode: MidiImportMode) => {
      await importMidiFromFile(file, { mode });
      setMidiDialogOpen(false);
    },
    [importMidiFromFile],
  );

  // Handle MusicXML import from dialog
  const handleMusicXmlImport = useCallback(
    async (file: File, options: MusicXmlImportOptions) => {
      await importMusicXmlFromFile(file, options);
      setMusicXmlDialogOpen(false);
    },
    [importMusicXmlFromFile],
  );

  const currentInstrumentGroup = useCurrentInstrumentGroup();
  const setInstrumentById = useInstrumentStore(s => s.setInstrumentById);

  // Part extraction for multi-part scores
  const parts = useMemo(() => getPartsFromSource(genSource), [genSource]);

  const displaySource = useMemo(() => {
    if (selectedPartIndex === null) return genSource;
    return extractPartSource(genSource, selectedPartIndex);
  }, [genSource, selectedPartIndex]);

  // Reset part selection when switching scores
  useEffect(() => {
    setSelectedPartIndex(null);
  }, [currentDocument, selectedExample]);

  // Handle part selection - also syncs instrument dropdown
  const handleSelectPart = useCallback((index: number | null) => {
    setSelectedPartIndex(index);
    if (index !== null && parts[index]) {
      setInstrumentById(parts[index].instrument);
    }
  }, [parts, setInstrumentById]);

  // OSMD rendering (uses displaySource which may be filtered to a single part)
  const { osmd, isCompiling, isRendering, error, renderCount } = useOSMD({
    containerRef: sheetMusicRef,
    compiler,
    source: displaySource,
  });

  // Playback
  const loadPlaybackData = usePlaybackStore(s => s.loadPlaybackData);
  const currentPlaybackData = usePlaybackStore(s => s.currentPlaybackData);
  const clef = useInstrumentStore(s => s.clef);
  const octaveShift = useInstrumentStore(s => s.octaveShift);
  const additionalTranspose = useInstrumentStore(s => s.additionalTranspose);
  const transposeIndex = useInstrumentStore(s => s.transposeIndex);

  // Get playback reset function
  const resetPlaybackState = usePlaybackStore(s => s.resetPlaybackState);

  // Load playback data when source or settings change
  useEffect(() => {
    if (!playback) return;

    // Reset playback state when source changes (stop playback, reset position)
    resetPlaybackState();

    // If source is empty, loadPlaybackData will clear the data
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

    loadPlaybackData(displaySource, {
      clef,
      octaveShift,
      instrumentGroup: currentInstrumentGroup,
      transposeKey,
      additionalTranspose:
        additionalTranspose !== 0 ? additionalTranspose : undefined,
    });
  }, [
    playback,
    displaySource,
    clef,
    octaveShift,
    currentInstrumentGroup,
    transposeIndex,
    additionalTranspose,
    loadPlaybackData,
    resetPlaybackState,
  ]);

  // Ref to store seek function for sync controller (avoid circular dependency)
  const seekRef = useRef<((beat: number) => Promise<void>) | null>(null);

  // Sync controller for bidirectional syncing between editor, sheet music, and playback
  const {
    handleEditorCursorChange,
    handlePlaybackProgress,
    handleSheetClick,
    playbackHighlightLines,
    playbackHighlightNotes,
  } = useSyncController({
    osmd,
    containerRef: sheetMusicScrollRef,
    editorRef: editorInstanceRef,
    seekPlayback: async (beat: number) => {
      // Seek will be available after playback engine is initialized
      if (seekRef.current) {
        await seekRef.current(beat);
      }
    },
  });

  // Playback engine hook
  const { play, pause, stop, seek, isReady } = usePlaybackEngine({
    osmd,
    osmdRenderCount: renderCount,
    onProgress: handlePlaybackProgress,
  });

  // Store seek function in ref for sync controller
  useEffect(() => {
    seekRef.current = seek;
  }, [seek]);

  // Click-to-seek on sheet music (also syncs editor cursor via handleSheetClick)
  useMeasureClick({
    osmd,
    containerRef: sheetMusicRef,
    scrollRef: sheetMusicScrollRef,
    playbackData: currentPlaybackData,
    onSeek: seek,
    onMeasureClick: handleSheetClick,
  });

  // Multi-part = any note has an instrument field (hide instrument dropdown)
  // This means the score has @part: syntax and instruments are defined in the score itself
  // Single-part scores don't have instrument fields, so the dropdown is shown
  const isMultiPart = useMemo(() => {
    if (!currentPlaybackData) return false;
    return currentPlaybackData.notes.some(n => n.instrument);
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
    <div className='flex flex-col h-screen w-screen'>
      {/* Main content area with sidebar */}
      <SidebarProvider className='flex-1 min-h-0 flex flex-col'>
        {/* Menubar - spans full width at the top */}
        <AppMenubar
          onNew={handleNewDocument}
          onOpen={importDocument}
          onImportMidi={() => setMidiDialogOpen(true)}
          onImportMusicXml={() => setMusicXmlDialogOpen(true)}
          onSave={saveDocument}
          onExportPdf={exportToPdf}
          hasMidiImport={hasMidiImport}
          hasMusicXmlImport={hasMusicXmlImport}
          isEditorVisible={isEditorVisible}
          onToggleEditor={() => setIsEditorVisible(!isEditorVisible)}
          onOpenDocs={url ? handleOpenDocs : undefined}
        >
          <div className='flex items-center gap-2'>
            {!isMobileOrTablet && (
              <ZoomPlaybackControls
                onPlay={play}
                onPause={pause}
                onStop={stop}
                onSeek={seek}
                isPlaybackReady={isReady}
              />
            )}
          </div>
        </AppMenubar>

        {/* MIDI Import Dialog */}
        <MidiImportDialog
          open={midiDialogOpen}
          onOpenChange={setMidiDialogOpen}
          onImport={handleMidiImport}
        />

        {/* MusicXML Import Dialog */}
        <MusicXmlImportDialog
          open={musicXmlDialogOpen}
          onOpenChange={setMusicXmlDialogOpen}
          onImport={handleMusicXmlImport}
        />

        {/* Editor Overlay for mobile/tablet */}
        {isMobileOrTablet && (
          <EditorOverlay
            isOpen={isEditorOverlayOpen}
            onClose={() => setIsEditorOverlayOpen(false)}
            title='Editor'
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
              onCursorLineChange={handleEditorCursorChange}
              editorInstanceRef={editorInstanceRef}
              playbackHighlightLines={playbackHighlightLines}
              playbackHighlightNotes={playbackHighlightNotes}
            />
          </EditorOverlay>
        )}

        {/* Sidebar + Content area */}
        <div className='flex flex-1 min-h-0 relative'>
          {/* Sidebar */}
          <Sidebar onOpenDocs={url ? handleOpenDocs : undefined} />

          {/* Main content */}
          <SidebarInset className='flex flex-col min-h-0 flex-1'>
            {/* Header for mobile */}
            {isMobileOrTablet && (
              <MobileHeader
                playback={playback}
                hasPlaybackData={!!currentPlaybackData}
                play={play}
                pause={pause}
                stop={stop}
                seek={seek}
                isReady={isReady}
                onEditorOpen={() => setIsEditorOverlayOpen(true)}
                onExportPdf={exportToPdf}
                isTablet={isTablet}
              />
            )}

            {/* Body */}
            <div className='flex-1 flex min-h-0'>
              {/* Desktop editor */}
              {!isMobileOrTablet && isEditorVisible && (
                <div className='w-[40%] h-full border-r border-border bg-white overflow-hidden'>
                  <GenMonacoEditor
                    value={genSource}
                    onChange={setGenSource}
                    error={error}
                    instrumentGroup={currentInstrumentGroup}
                    modPointsForGroup={modPointsForGroup}
                    onModPointToggle={handleModPointToggle}
                    autoFocus={shouldAutoFocus}
                    onCursorLineChange={handleEditorCursorChange}
                    editorInstanceRef={editorInstanceRef}
                    playbackHighlightLines={playbackHighlightLines}
                    playbackHighlightNotes={playbackHighlightNotes}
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
                <div className='h-full flex flex-col'>
                  {/* Part selector for multi-part scores (above instrument toolbar) */}
                  <PartTabs
                    parts={parts}
                    selectedPartIndex={selectedPartIndex}
                    onSelectPart={handleSelectPart}
                  />
                  {/* Instrument transposition toolbar */}
                  <InstrumentToolbar
                    source={genSource}
                    isMultiPart={isMultiPart}
                  />
                  <SheetMusicContainer
                    ref={sheetMusicRef}
                    scrollRef={sheetMusicScrollRef}
                    isLoading={isCompiling || isRendering}
                  />
                </div>
              </div>
            </div>
          </SidebarInset>
        </div>
      </SidebarProvider>
    </div>
  );
}
