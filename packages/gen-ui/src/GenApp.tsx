import { useState, useRef, useEffect, useCallback, useMemo } from 'react';
import {
  OpenSheetMusicDisplay,
  TransposeCalculator,
  MusicSheetCalculator,
} from 'opensheetmusicdisplay';
import { jsPDF } from 'jspdf';
import 'svg2pdf.js';
import { Download, Eye, EyeOff, Menu, Code } from 'lucide-react';
import { Sidebar } from '@/components/ui/sidebar';
import { GenMonacoEditor } from '@/editor/GenMonacoEditor';
import { useBreakpoint } from '@/hooks/useBreakpoint';
import { useContainerWidth } from '@/hooks/useContainerWidth';
import { SideDrawer } from '@/components/ui/side-drawer';
import { EditorOverlay } from '@/components/ui/editor-overlay';
import type {
  CompilerAdapter,
  FileAdapter,
  PlaybackAdapter,
  PlaybackData,
  ScoreInfo,
  CompileError,
  InstrumentGroup,
  ModPoints,
  UrlAdapter,
  StorageAdapter,
  UserDocument,
} from './types';
import { PlaybackEngine } from './lib/playback';
import { PlaybackHighlightController } from './lib/playbackHighlightController';
import { NoteheadColorStrategy } from './lib/highlightStrategy';
import { Play, Pause, Square } from 'lucide-react';

// URL parameter helpers (hash-based routing)
function getUrlParams() {
  const hash = window.location.hash.slice(1); // Remove leading #
  const [path, search] = hash.split('?');
  const params = new URLSearchParams(search);
  return {
    score: path || params.get('score') || null,
    instrument: params.get('instrument') || null,
  };
}

function getInstrumentIndexById(id: string | null): number {
  if (!id) return 0;
  const index = INSTRUMENT_PRESETS.findIndex(p => p.id === id);
  return index >= 0 ? index : 0;
}

function updateUrl(score: string | null, instrumentId: string | null) {
  const path = score || '';
  const params = new URLSearchParams();
  if (instrumentId && instrumentId !== 'concert') {
    params.set('instrument', instrumentId);
  }
  const search = params.toString();
  const hash = '#' + path + (search ? `?${search}` : '');
  window.history.replaceState({}, '', hash);
}

// Editor overlay state for mobile/tablet
// (removed MobileTab type - using overlay instead)

// Clef options
type Clef = 'treble' | 'bass' | 'alto' | 'tenor' | 'tab';

const CLEF_OPTIONS: { label: string; value: Clef }[] = [
  { label: 'Treble', value: 'treble' },
  { label: 'Alto', value: 'alto' },
  { label: 'Tenor', value: 'tenor' },
  { label: 'Bass', value: 'bass' },
  { label: 'TAB', value: 'tab' },
];

// Transpose key options with halftone values for OSMD
const TRANSPOSE_OPTIONS = [
  { label: 'C', halftones: 0 },
  { label: 'Bb', halftones: 2 },
  { label: 'Eb', halftones: 9 },
  { label: 'F', halftones: 7 },
] as const;

// Octave shift options
const OCTAVE_OPTIONS = [
  { label: '-2', value: -2 },
  { label: '-1', value: -1 },
  { label: '0', value: 0 },
  { label: '+1', value: 1 },
  { label: '+2', value: 2 },
] as const;

// Additional transpose options (chromatic semitones, stacks on instrument transposition)
const ADDITIONAL_TRANSPOSE_OPTIONS = [
  { label: '-12', value: -12 },
  { label: '-11', value: -11 },
  { label: '-10', value: -10 },
  { label: '-9', value: -9 },
  { label: '-8', value: -8 },
  { label: '-7', value: -7 },
  { label: '-6', value: -6 },
  { label: '-5', value: -5 },
  { label: '-4', value: -4 },
  { label: '-3', value: -3 },
  { label: '-2', value: -2 },
  { label: '-1', value: -1 },
  { label: '0', value: 0 },
  { label: '+1', value: 1 },
  { label: '+2', value: 2 },
  { label: '+3', value: 3 },
  { label: '+4', value: 4 },
  { label: '+5', value: 5 },
  { label: '+6', value: 6 },
  { label: '+7', value: 7 },
  { label: '+8', value: 8 },
  { label: '+9', value: 9 },
  { label: '+10', value: 10 },
  { label: '+11', value: 11 },
  { label: '+12', value: 12 },
] as const;

// Instrument presets that set transpose, octave, and clef together
interface InstrumentPreset {
  id: string; // URL-friendly identifier
  label: string;
  transposeIndex: number; // Index into TRANSPOSE_OPTIONS
  octaveShift: number;
  clef: Clef;
  instrumentGroup?: InstrumentGroup; // For mod points support
}

const INSTRUMENT_PRESETS: InstrumentPreset[] = [
  {
    id: 'concert',
    label: 'Treble Clef (Concert)',
    transposeIndex: 0,
    octaveShift: 0,
    clef: 'treble',
  },
  {
    id: 'bass',
    label: 'Bass Clef (Concert)',
    transposeIndex: 0,
    octaveShift: -1,
    clef: 'bass',
  },
  // String instruments
  {
    id: 'violin',
    label: 'Violin',
    transposeIndex: 0,
    octaveShift: 0,
    clef: 'treble',
  },
  {
    id: 'viola',
    label: 'Viola',
    transposeIndex: 0,
    octaveShift: 0,
    clef: 'alto',
  },
  {
    id: 'cello',
    label: 'Cello',
    transposeIndex: 0,
    octaveShift: -1,
    clef: 'bass',
  },
  {
    id: 'double-bass',
    label: 'Double Bass',
    transposeIndex: 0,
    octaveShift: -1,
    clef: 'bass',
  },
  // Wind instruments
  {
    id: 'flute',
    label: 'C Flute/Piccolo',
    transposeIndex: 1,
    octaveShift: 1,
    clef: 'treble',
  },
  {
    id: 'bb',
    label: 'Bb Trumpet/Clarinet/Tenor Sax',
    transposeIndex: 1,
    octaveShift: 0,
    clef: 'treble',
    instrumentGroup: 'bb',
  },
  {
    id: 'eb',
    label: 'Eb Alto/Baritone Sax',
    transposeIndex: 2,
    octaveShift: 0,
    clef: 'treble',
    instrumentGroup: 'eb',
  },
  {
    id: 'f-horn',
    label: 'F French Horn',
    transposeIndex: 3,
    octaveShift: 0,
    clef: 'treble',
  },
  {
    id: 'guitar-tab',
    label: 'Guitar TAB',
    transposeIndex: 0,
    octaveShift: 0,
    clef: 'tab',
  },
];

// Map instrument presets to soundfont instrument names
const INSTRUMENT_TO_SOUNDFONT: Record<string, string> = {
  concert: 'acoustic_grand_piano',
  bass: 'acoustic_grand_piano',
  violin: 'violin',
  viola: 'viola',
  cello: 'cello',
  'double-bass': 'contrabass',
  flute: 'flute',
  bb: 'trumpet', // For Bb Trumpet/Clarinet/Tenor Sax, default to trumpet
  eb: 'alto_sax', // For Eb Alto/Baritone Sax
  'f-horn': 'french_horn',
  'guitar-tab': 'acoustic_guitar_nylon',
};

// Parse mod points from source text
function parseModPointsFromSource(source: string): ModPoints {
  const result: ModPoints = { eb: [], bb: [] };
  const lines = source.split('\n');

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const lineNum = i + 1; // 1-indexed

    // Look for @Group:modifier patterns (e.g., @Eb:^ or @Bb:_)
    const modPointRegex = /@(eb|bb):(\^|_)/gi;
    let match;
    while ((match = modPointRegex.exec(line)) !== null) {
      const group = match[1].toLowerCase() as 'eb' | 'bb';
      const shift = match[2] === '^' ? 1 : -1;
      result[group].push({ line: lineNum, octaveShift: shift });
    }
  }

  return result;
}

// Update source with a mod point change
function updateSourceWithModPoint(
  source: string,
  lineNum: number,
  group: InstrumentGroup,
  newShift: number | null,
): string {
  const lines = source.split('\n');
  const lineIndex = lineNum - 1;

  if (lineIndex < 0 || lineIndex >= lines.length) return source;

  let line = lines[lineIndex];

  // Remove existing mod point for this group (e.g., @Eb:^ or @Bb:_)
  const groupRegex = new RegExp(`\\s*@${group}:[\\^_]`, 'gi');
  line = line.replace(groupRegex, '');

  // Add new mod point if shift is not null
  if (newShift !== null) {
    const modifier = newShift > 0 ? '^' : '_';
    const groupLabel = group.charAt(0).toUpperCase() + group.slice(1);
    line = `${line.trimEnd()} @${groupLabel}:${modifier}`;
  }

  lines[lineIndex] = line;
  return lines.join('\n');
}

// Index for "Custom" option (after all presets)
const CUSTOM_PRESET_INDEX = INSTRUMENT_PRESETS.length;

// Key signature utilities for transpose labels
// Maps key names to their position on the circle of fifths
const KEY_TO_FIFTHS: Record<string, number> = {
  'C': 0, 'G': 1, 'D': 2, 'A': 3, 'E': 4, 'B': 5, 'F#': 6, 'Gb': -6,
  'Db': -5, 'Ab': -4, 'Eb': -3, 'Bb': -2, 'F': -1,
  'Am': 0, 'Em': 1, 'Bm': 2, 'F#m': 3, 'C#m': 4, 'G#m': 5,
  'Dm': -1, 'Gm': -2, 'Cm': -3, 'Fm': -4, 'Bbm': -5, 'Ebm': -6,
};

// Maps fifths position to key name (major keys, preferring simpler spellings)
const FIFTHS_TO_KEY: Record<string, string> = {
  '-7': 'Cb', '-6': 'Gb', '-5': 'Db', '-4': 'Ab', '-3': 'Eb', '-2': 'Bb', '-1': 'F',
  '0': 'C', '1': 'G', '2': 'D', '3': 'A', '4': 'E', '5': 'B', '6': 'F#', '7': 'C#',
};

// Convert chromatic semitones to fifths position change
function chromaticToFifths(semitones: number): number {
  const normalized = ((semitones % 12) + 12) % 12;
  const mapping: Record<number, number> = {
    0: 0,    // C -> 0 fifths
    1: -5,   // C#/Db -> Db (-5 fifths)
    2: 2,    // D -> 2 fifths
    3: -3,   // Eb -> -3 fifths
    4: 4,    // E -> 4 fifths
    5: -1,   // F -> -1 fifth
    6: 6,    // F#/Gb -> F# (6 fifths)
    7: 1,    // G -> 1 fifth
    8: -4,   // Ab -> -4 fifths
    9: 3,    // A -> 3 fifths
    10: -2,  // Bb -> -2 fifths
    11: 5,   // B -> 5 fifths
  };
  return mapping[normalized] ?? 0;
}

// Parse key signature from Gen source (from YAML metadata)
function parseKeySignatureFromSource(source: string): string {
  // Look for key-signature in YAML metadata block
  // Supports: letter keys (C, G, Bb, F#m) or sharp/flat count (##, bbb, quoted "##")
  const keyMatch = source.match(/key-signature:\s*"?(#+|b+|[A-Ga-g][#b]?m?)"?/);
  if (keyMatch) {
    const value = keyMatch[1];
    // Convert sharp/flat count to key name
    if (/^#+$/.test(value)) {
      const sharpCount = value.length;
      const sharpKeys = ['C', 'G', 'D', 'A', 'E', 'B', 'F#', 'C#'];
      return sharpKeys[Math.min(sharpCount, 7)] || 'C';
    }
    if (/^b+$/.test(value)) {
      const flatCount = value.length;
      const flatKeys = ['C', 'F', 'Bb', 'Eb', 'Ab', 'Db', 'Gb', 'Cb'];
      return flatKeys[Math.min(flatCount, 7)] || 'C';
    }
    return value;
  }
  return 'C'; // Default to C major
}

// Get the transposed key name and accidentals display
function getTransposedKeyInfo(baseKey: string, semitones: number): { key: string; display: string } {
  const baseFifths = KEY_TO_FIFTHS[baseKey] ?? 0;
  const transposeFifths = chromaticToFifths(semitones);
  let newFifths = baseFifths + transposeFifths;

  // Wrap around circle of fifths (-7 to +7)
  if (newFifths > 7) newFifths -= 12;
  if (newFifths < -7) newFifths += 12;

  const newKey = FIFTHS_TO_KEY[newFifths.toString()] ?? 'C';

  // Create display string with sharps/flats
  let accidentals = '';
  if (newFifths > 0) {
    accidentals = '#'.repeat(newFifths);
  } else if (newFifths < 0) {
    accidentals = 'b'.repeat(-newFifths);
  }

  return { key: newKey, display: accidentals || '(no accidentals)' };
}

// Letter size in millimeters
const LETTER_WIDTH_MM = 215.9; // 8.5 inches
const LETTER_HEIGHT_MM = 279.4; // 11 inches

// Initialize OSMD's transpose calculator
MusicSheetCalculator.transposeCalculator = new TransposeCalculator();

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

  // Get initial values from URL
  const initialParams = useMemo(() => getUrlParams(), []);

  // Document state management
  const [currentDocument, setCurrentDocument] = useState<UserDocument | null>(null);
  const [userDocuments, setUserDocuments] = useState<UserDocument[]>([]);
  const [isDirty, setIsDirty] = useState(false);
  const autoSaveTimeoutRef = useRef<NodeJS.Timeout | null>(null);

  const [genSource, setGenSource] = useState('');
  const [selectedExample, setSelectedExample] = useState<string | null>(
    initialParams.score,
  );
  const [error, setError] = useState<CompileError | null>(null);
  const [isCompiling, setIsCompiling] = useState(false);
  const [isSidebarCollapsed, setIsSidebarCollapsed] = useState(true); // Start collapsed, managed by drawer on mobile/tablet
  const [isDrawerOpen, setIsDrawerOpen] = useState(false); // Drawer state for mobile/tablet
  const [isEditorVisible, setIsEditorVisible] = useState(true); // Toggle editor visibility
  const [isEditorOverlayOpen, setIsEditorOverlayOpen] = useState(false); // Editor overlay for mobile/tablet
  const [instrumentIndex, setInstrumentIndex] = useState(() =>
    getInstrumentIndexById(initialParams.instrument),
  ); // Index into INSTRUMENT_PRESETS, or CUSTOM_PRESET_INDEX for custom
  const [transposeIndex, setTransposeIndex] = useState(() => {
    // Initialize from preset if instrument was in URL
    const idx = getInstrumentIndexById(initialParams.instrument);
    if (idx < INSTRUMENT_PRESETS.length) {
      return INSTRUMENT_PRESETS[idx].transposeIndex;
    }
    return 0;
  });
  const [octaveShift, setOctaveShift] = useState(() => {
    const idx = getInstrumentIndexById(initialParams.instrument);
    if (idx < INSTRUMENT_PRESETS.length) {
      return INSTRUMENT_PRESETS[idx].octaveShift;
    }
    return 0;
  });
  const [clef, setClef] = useState<Clef>(() => {
    const idx = getInstrumentIndexById(initialParams.instrument);
    if (idx < INSTRUMENT_PRESETS.length) {
      return INSTRUMENT_PRESETS[idx].clef;
    }
    return 'treble';
  });
  const [additionalTranspose, setAdditionalTranspose] = useState(0); // Additional chromatic transposition in semitones
  const [zoom, setZoom] = useState(0.75); // Zoom level for sheet music
  const sheetMusicRef = useRef<HTMLDivElement>(null);
  const osmdRef = useRef<OpenSheetMusicDisplay | null>(null);
  const debounceRef = useRef<NodeJS.Timeout | null>(null);

  // Track container width to re-render OSMD when it changes
  const containerWidth = useContainerWidth(sheetMusicRef);

  // Playback state
  const playbackEngineRef = useRef<PlaybackEngine | null>(null);
  const [isPlaying, setIsPlaying] = useState(false);
  const [currentBeat, setCurrentBeat] = useState(0);
  const [totalBeats, setTotalBeats] = useState(0);
  const [playbackData, setPlaybackData] = useState<PlaybackData | null>(null);
  const [isLoadingPlayback, setIsLoadingPlayback] = useState(false);

  // Highlight controller for visual feedback during playback
  const highlightControllerRef = useRef<PlaybackHighlightController | null>(
    null,
  );
  const [osmdRenderCount, setOsmdRenderCount] = useState(0);

  // Get current instrument group from preset
  const currentInstrumentGroup = useMemo((): InstrumentGroup | undefined => {
    if (instrumentIndex >= INSTRUMENT_PRESETS.length) return undefined;
    return INSTRUMENT_PRESETS[instrumentIndex].instrumentGroup;
  }, [instrumentIndex]);

  // Parse mod points from source
  const modPoints = useMemo(
    () => parseModPointsFromSource(genSource),
    [genSource],
  );

  // Get mod points for current instrument group as a Map (for the editor)
  const modPointsForGroup = useMemo((): Map<number, number> => {
    if (!currentInstrumentGroup) return new Map();
    const points = modPoints[currentInstrumentGroup];
    return new Map(points.map(p => [p.line, p.octaveShift]));
  }, [modPoints, currentInstrumentGroup]);

  // Parse current key signature from source for transpose labels
  const currentKeySignature = useMemo(
    () => parseKeySignatureFromSource(genSource),
    [genSource],
  );

  // Generate transpose options with resulting key names
  // The key shown should be what the player sees on their part (after instrument transposition)
  const transposeOptionsWithKeys = useMemo(() => {
    // Get the instrument's transposition in semitones
    const instrumentHalftones = TRANSPOSE_OPTIONS[transposeIndex]?.halftones ?? 0;

    return ADDITIONAL_TRANSPOSE_OPTIONS.map(option => {
      // Total transposition = instrument + additional
      const totalSemitones = instrumentHalftones + option.value;
      const { key, display } = getTransposedKeyInfo(currentKeySignature, totalSemitones);
      const sign = option.value > 0 ? '+' : '';
      return {
        value: option.value,
        label: `${sign}${option.value} (${key} ${display})`,
      };
    });
  }, [currentKeySignature, transposeIndex]);

  // Detect if the current score is multi-part (has instrument assignments)
  const isMultiPart = useMemo(() => {
    if (!playbackData) return false;
    return playbackData.notes.some(n => n.instrument);
  }, [playbackData]);

  // Handle mod point toggle from editor gutter
  const handleModPointToggle = useCallback(
    (line: number, currentShift: number | null) => {
      if (!currentInstrumentGroup) return;

      // Toggle: null -> +1 -> -1 -> null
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
    [genSource, currentInstrumentGroup],
  );

  const toggleSidebar = useCallback(() => {
    setIsSidebarCollapsed(prev => !prev);
  }, []);

  const handleOpenDocs = useCallback(() => {
    url?.openExternal('https://docs.gen.band');
  }, [url]);

  // Close drawer when switching to desktop
  useEffect(() => {
    if (!isMobileOrTablet) {
      setIsDrawerOpen(false);
    }
  }, [isMobileOrTablet]);

  // Load user documents from storage on mount
  useEffect(() => {
    if (storage) {
      storage.listDocuments().then(setUserDocuments);
    }
  }, [storage]);

  // Load example from URL on initial mount
  useEffect(() => {
    if (examples.length === 0) return;

    // Try to find example from URL
    if (selectedExample) {
      const example = examples.find(s => s.name === selectedExample);
      if (example) {
        setGenSource(example.content);
        setCurrentDocument(null); // Viewing example, not a document
        return;
      }
    }

    // Default: start with empty document (Word-like behavior)
    setGenSource('');
    setCurrentDocument(null);
    setSelectedExample(null);
  }, []);  // Only run once on mount

  // Track dirty state when source changes
  const handleSourceChange = useCallback((newSource: string) => {
    setGenSource(newSource);
    if (currentDocument && newSource !== currentDocument.content) {
      setIsDirty(true);
    } else if (!currentDocument && newSource.trim() !== '') {
      setIsDirty(true);
    }
  }, [currentDocument]);

  // Auto-save for existing documents
  useEffect(() => {
    if (!storage || !currentDocument || !isDirty) return;

    // Clear existing timeout
    if (autoSaveTimeoutRef.current) {
      clearTimeout(autoSaveTimeoutRef.current);
    }

    // Set new auto-save timeout (2 seconds after last edit)
    autoSaveTimeoutRef.current = setTimeout(async () => {
      const updated = { ...currentDocument, content: genSource, updatedAt: Date.now() };
      await storage.saveDocument(updated);
      setCurrentDocument(updated);
      setIsDirty(false);
      // Refresh document list
      const docs = await storage.listDocuments();
      setUserDocuments(docs);
    }, 2000);

    return () => {
      if (autoSaveTimeoutRef.current) {
        clearTimeout(autoSaveTimeoutRef.current);
      }
    };
  }, [storage, currentDocument, genSource, isDirty]);

  // New document handler
  const handleNewDocument = useCallback(() => {
    if (isDirty && !confirm('You have unsaved changes. Create new document anyway?')) {
      return;
    }
    setCurrentDocument(null);
    setGenSource('');
    setSelectedExample(null);
    setIsDirty(false);
    // Reset playback
    playbackEngineRef.current?.stop();
    highlightControllerRef.current?.reset();
    setIsPlaying(false);
    setCurrentBeat(0);
  }, [isDirty]);

  // Save document handler
  const handleSave = useCallback(async () => {
    if (!storage) return;

    let doc: UserDocument;
    if (currentDocument) {
      doc = { ...currentDocument, content: genSource, updatedAt: Date.now() };
    } else {
      // New document - prompt for name
      const name = prompt('Enter score name:', 'Untitled Score');
      if (!name) return;
      doc = {
        id: crypto.randomUUID(),
        name,
        content: genSource,
        createdAt: Date.now(),
        updatedAt: Date.now(),
      };
    }

    await storage.saveDocument(doc);
    setCurrentDocument(doc);
    setIsDirty(false);
    setSelectedExample(null); // No longer viewing an example

    // Refresh document list
    const docs = await storage.listDocuments();
    setUserDocuments(docs);
  }, [storage, currentDocument, genSource]);

  // Load user document handler
  const handleDocumentSelect = useCallback((doc: UserDocument) => {
    if (isDirty && !confirm('You have unsaved changes. Load document anyway?')) {
      return;
    }
    setCurrentDocument(doc);
    setGenSource(doc.content);
    setSelectedExample(null);
    setIsDirty(false);
    // Reset playback
    playbackEngineRef.current?.stop();
    highlightControllerRef.current?.reset();
    setIsPlaying(false);
    setCurrentBeat(0);
  }, [isDirty]);

  // Delete document handler
  const handleDocumentDelete = useCallback(async (id: string) => {
    if (!storage) return;
    if (!confirm('Are you sure you want to delete this document?')) return;

    await storage.deleteDocument(id);

    // If deleting current document, clear editor
    if (currentDocument?.id === id) {
      setCurrentDocument(null);
      setGenSource('');
      setIsDirty(false);
    }

    // Refresh document list
    const docs = await storage.listDocuments();
    setUserDocuments(docs);
  }, [storage, currentDocument]);

  // Import document handler
  const handleImportDocument = useCallback(async () => {
    if (!storage) return;
    const imported = await storage.importFromFile();
    if (imported) {
      await storage.saveDocument(imported);
      setCurrentDocument(imported);
      setGenSource(imported.content);
      setSelectedExample(null);
      setIsDirty(false);
      // Refresh document list
      const docs = await storage.listDocuments();
      setUserDocuments(docs);
    }
  }, [storage]);

  // Import MIDI handler
  const handleImportMidi = useCallback(async () => {
    if (!storage?.importFromMidi) return;
    const genSource = await storage.importFromMidi();
    if (genSource) {
      setCurrentDocument(null); // Not saved yet
      setGenSource(genSource);
      setSelectedExample(null);
      setIsDirty(true); // Mark as dirty since it's not saved
    }
  }, [storage]);

  // Load example handler (from sidebar)
  const handleExampleSelect = useCallback((example: ScoreInfo) => {
    if (isDirty && !confirm('You have unsaved changes. Load example anyway?')) {
      return;
    }
    setCurrentDocument(null); // Not a user document
    setGenSource(example.content);
    setSelectedExample(example.name);
    setIsDirty(false);
    // Reset playback
    playbackEngineRef.current?.stop();
    highlightControllerRef.current?.reset();
    setIsPlaying(false);
    setCurrentBeat(0);
  }, [isDirty]);

  // Keyboard shortcuts
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key === 's') {
        e.preventDefault();
        handleSave();
      }
      if ((e.metaKey || e.ctrlKey) && e.key === 'n') {
        e.preventDefault();
        handleNewDocument();
      }
      if ((e.metaKey || e.ctrlKey) && e.key === 'o') {
        e.preventDefault();
        handleImportDocument();
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [handleSave, handleNewDocument, handleImportDocument]);

  // Sync URL when example or instrument changes (for examples only)
  useEffect(() => {
    const instrumentId =
      instrumentIndex < INSTRUMENT_PRESETS.length
        ? INSTRUMENT_PRESETS[instrumentIndex].id
        : null;
    updateUrl(selectedExample, instrumentId);
  }, [selectedExample, instrumentIndex]);

  // Initialize playback engine
  useEffect(() => {
    if (!playback) return; // Playback is optional

    if (!playbackEngineRef.current) {
      playbackEngineRef.current = new PlaybackEngine();
    }

    // Only dispose on final unmount, not on re-renders
    return () => {
      // Don't dispose here - it closes the AudioContext permanently
      // We'll dispose on window unload or when the component truly unmounts
    };
  }, [playback]);

  // Load instrument when instrument preset changes
  useEffect(() => {
    if (!playback || !playbackEngineRef.current) return;

    const currentPreset = INSTRUMENT_PRESETS[instrumentIndex];
    if (currentPreset) {
      const soundfont =
        INSTRUMENT_TO_SOUNDFONT[currentPreset.id] || 'acoustic_grand_piano';
      playbackEngineRef.current
        .loadInstrument(soundfont)
        .catch((err: unknown) => {
          console.error('Failed to load instrument:', err);
        });
    }
  }, [playback, instrumentIndex]);

  // Generate playback data when source or settings change
  useEffect(() => {
    // Stop playback when source or settings change
    if (playbackEngineRef.current) {
      playbackEngineRef.current.stop();
      setIsPlaying(false);
      setCurrentBeat(0);
    }

    if (!playback || !genSource.trim()) {
      setPlaybackData(null);
      setTotalBeats(0);
      return;
    }

    const generateData = async () => {
      setIsLoadingPlayback(true);
      try {
        const transposeKey = TRANSPOSE_OPTIONS[transposeIndex]?.label as
          | 'C'
          | 'Bb'
          | 'Eb'
          | 'F'
          | undefined;

        const result = await playback.generatePlaybackData(genSource, {
          clef,
          octaveShift,
          instrumentGroup: currentInstrumentGroup,
          transposeKey,
          additionalTranspose: additionalTranspose !== 0 ? additionalTranspose : undefined,
        });

        if (result.status === 'success' && result.data) {
          setPlaybackData(result.data);
          const maxBeat = Math.max(
            ...result.data.notes.map(n => n.startTime + n.duration),
            0,
          );
          setTotalBeats(maxBeat);
        } else {
          console.error('Playback data generation failed:', result);
        }
      } catch (err) {
        console.error('Failed to generate playback data:', err);
      } finally {
        setIsLoadingPlayback(false);
      }
    };

    generateData();
  }, [
    playback,
    genSource,
    clef,
    octaveShift,
    currentInstrumentGroup,
    transposeIndex,
    additionalTranspose,
  ]);

  // Playback handlers
  const handlePlay = useCallback(async () => {
    if (!playbackEngineRef.current || !playbackData) {
      return;
    }

    try {
      // Ensure instrument is loaded
      const currentPreset = INSTRUMENT_PRESETS[instrumentIndex];
      if (currentPreset) {
        const soundfont =
          INSTRUMENT_TO_SOUNDFONT[currentPreset.id] || 'acoustic_grand_piano';
        await playbackEngineRef.current.loadInstrument(soundfont);
      }

      await playbackEngineRef.current.play(
        playbackData,
        (beat: number) => {
          setCurrentBeat(beat);
          highlightControllerRef.current?.updateHighlight(beat);
        },
        () => setIsPlaying(false),
      );
      setIsPlaying(true);
    } catch (err: unknown) {
      console.error('Playback error:', err);
    }
  }, [playbackData, instrumentIndex]);

  const handlePause = useCallback(() => {
    playbackEngineRef.current?.pause();
    highlightControllerRef.current?.reset();
    setIsPlaying(false);
  }, []);

  const handleStop = useCallback(() => {
    playbackEngineRef.current?.stop();
    highlightControllerRef.current?.reset();
    setIsPlaying(false);
    setCurrentBeat(0);
  }, []);

  const handleSeek = useCallback(async (beat: number) => {
    if (!playbackEngineRef.current) return;
    await playbackEngineRef.current.seek(beat);
    setCurrentBeat(beat);
  }, []);

  const compileAndRender = useCallback(
    async (
      source: string,
      octave: number,
      selectedClef: Clef,
      instrumentGroup: InstrumentGroup | undefined,
      currentTransposeIndex: number,
      extraTranspose: number,
    ) => {
      if (!source.trim()) return;

      setIsCompiling(true);
      try {
        // Compile with clef and instrument group parameters
        const transposeKey = TRANSPOSE_OPTIONS[currentTransposeIndex]?.label as
          | 'C'
          | 'Bb'
          | 'Eb'
          | 'F'
          | undefined;
        const result = await compiler.compile(source, {
          clef: selectedClef,
          octaveShift: octave,
          instrumentGroup,
          transposeKey,
          additionalTranspose: extraTranspose !== 0 ? extraTranspose : undefined,
        });

        if (result.status === 'error' && result.error) {
          setError(result.error);
          return;
        }

        setError(null);

        if (result.xml && sheetMusicRef.current) {
          if (!osmdRef.current) {
            osmdRef.current = new OpenSheetMusicDisplay(sheetMusicRef.current, {
              autoResize: false,
              backend: 'svg',
              pageFormat: 'Letter P',
              pageBackgroundColor: '#FFFFFF',
              drawingParameters: 'default',
            });
            // Enable chord symbol rendering
            if (osmdRef.current.EngravingRules) {
              osmdRef.current.EngravingRules.RenderChordSymbols = true;
            }
          }
          await osmdRef.current.load(result.xml);

          // Transposition is handled server-side in Rust
          // Do NOT set Sheet.Transpose here

          // Scale down the notation to fit more measures per page
          osmdRef.current.Zoom = zoom;
          osmdRef.current.render();
          setOsmdRenderCount(prev => prev + 1);
        }
      } catch (e) {
        setError({ message: String(e), line: null, column: null });
      } finally {
        setIsCompiling(false);
      }
    },
    [compiler, zoom],
  );

  // Debounced compile on source change or settings change
  useEffect(() => {
    if (debounceRef.current) {
      clearTimeout(debounceRef.current);
    }
    debounceRef.current = setTimeout(() => {
      compileAndRender(
        genSource,
        octaveShift,
        clef,
        currentInstrumentGroup,
        transposeIndex,
        additionalTranspose,
      );
    }, 150);

    return () => {
      if (debounceRef.current) {
        clearTimeout(debounceRef.current);
      }
    };
  }, [
    genSource,
    transposeIndex,
    octaveShift,
    clef,
    currentInstrumentGroup,
    additionalTranspose,
    compileAndRender,
  ]);

  // Update zoom without recompiling
  useEffect(() => {
    if (osmdRef.current) {
      osmdRef.current.Zoom = zoom;
      osmdRef.current.render();
      setOsmdRenderCount(prev => prev + 1);
    }
  }, [zoom]);

  // Re-render when editor visibility changes (layout change)
  useEffect(() => {
    if (osmdRef.current) {
      // Use requestAnimationFrame to wait for layout to settle
      const timeout = setTimeout(() => {
        requestAnimationFrame(() => {
          osmdRef.current?.render();
          setOsmdRenderCount(prev => prev + 1);
        });
      }, 50);
      return () => clearTimeout(timeout);
    }
  }, [isEditorVisible]);

  // Re-render when container width changes (responsive layout)
  useEffect(() => {
    if (osmdRef.current && containerWidth !== null) {
      // Debounce slightly to avoid excessive re-renders during resize
      const timeout = setTimeout(() => {
        osmdRef.current?.render();
        setOsmdRenderCount(prev => prev + 1);
      }, 100);
      return () => clearTimeout(timeout);
    }
  }, [containerWidth]);

  // Initialize highlight controller when playback data and OSMD are ready
  useEffect(() => {
    if (!playbackData || !osmdRef.current || osmdRenderCount === 0) {
      highlightControllerRef.current = null;
      return;
    }

    try {
      console.log('Initializing PlaybackHighlightController...');
      const strategy = new NoteheadColorStrategy('#007bff');
      highlightControllerRef.current = new PlaybackHighlightController(
        playbackData,
        osmdRef.current,
        strategy,
      );
      console.log('PlaybackHighlightController initialized successfully');
    } catch (err) {
      console.error('Failed to initialize highlight controller:', err);
      highlightControllerRef.current = null;
    }

    return () => {
      highlightControllerRef.current?.reset();
    };
  }, [playbackData, osmdRenderCount]);

  const exportToPdf = useCallback(async () => {
    const svgs = sheetMusicRef.current?.querySelectorAll('svg');
    if (!svgs || svgs.length === 0) return;

    const baseName = currentDocument?.name || selectedExample?.replace(/\.gen$/, '') || 'score';

    // Create PDF with letter size in mm (like OSMD demo does)
    const pdf = new jsPDF({
      orientation: 'portrait',
      unit: 'mm',
      format: 'letter',
    });

    // Add each SVG as a page, scaling to fit letter size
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

    // Get PDF as array buffer and save via adapter
    const pdfData = pdf.output('arraybuffer');
    await files.savePdf(new Uint8Array(pdfData), `${baseName}.pdf`);
  }, [selectedExample, files]);

  // Editor header (always 30% width)
  const editorHeader = (
    <div className='w-[40%] p-3 border-b border-r border-border flex items-center justify-between bg-white'>
      <h2 className='font-semibold text-sm'>
        Editor
        {isCompiling && (
          <span className='ml-2 text-xs text-muted-foreground'>
            compiling...
          </span>
        )}
      </h2>
      <button
        onClick={() => setIsEditorVisible(!isEditorVisible)}
        className='p-1.5 text-gray-500 hover:text-gray-700 hover:bg-gray-100 rounded transition-colors'
        title={isEditorVisible ? 'Hide editor' : 'Show editor'}
      >
        {isEditorVisible ? <Eye size={16} /> : <EyeOff size={16} />}
      </button>
    </div>
  );

  // Auto-focus editor when it's a new/blank document
  const shouldAutoFocus = !currentDocument && !selectedExample;

  // Determine if we have an unsaved new document (not a saved doc, not an example)
  const hasUnsavedNewDocument = !currentDocument && !selectedExample;
  const isUnsavedNewDocumentActive = hasUnsavedNewDocument;

  // Handler for clicking the unsaved document in sidebar (no-op since already there)
  const handleUnsavedNewDocumentSelect = useCallback(() => {
    // Already on the unsaved document, nothing to do
  }, []);

  // Editor body (only when visible)
  const editorBody = (
    <div className='w-[40%] h-full border-r border-border bg-white overflow-hidden'>
      <GenMonacoEditor
        value={genSource}
        onChange={handleSourceChange}
        error={error}
        placeholder='Select a score or start typing...'
        instrumentGroup={currentInstrumentGroup}
        modPointsForGroup={modPointsForGroup}
        onModPointToggle={handleModPointToggle}
        autoFocus={shouldAutoFocus}
      />
    </div>
  );

  // Sheet music header (takes remaining width - 70% on desktop)
  const sheetMusicHeader = (
    <div className='flex-1 p-3 border-b border-border flex items-center justify-between bg-white'>
      <h2 className='font-semibold text-sm'>Sheet Music</h2>
      <div className='flex items-center gap-2'>
        {/* Playback controls - only show if playback adapter is available */}
        {playback && playbackData && (
          <div className='flex items-center gap-1.5 mr-2'>
            {!isPlaying ? (
              <button
                onClick={handlePlay}
                disabled={isLoadingPlayback}
                className='flex items-center gap-1 px-2 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 disabled:opacity-50 disabled:cursor-not-allowed rounded-md transition-colors'
                title='Play'
              >
                <Play size={14} />
              </button>
            ) : (
              <button
                onClick={handlePause}
                className='flex items-center gap-1 px-2 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 rounded-md transition-colors'
                title='Pause'
              >
                <Pause size={14} />
              </button>
            )}
            <button
              onClick={handleStop}
              disabled={!isPlaying && currentBeat === 0}
              className='flex items-center gap-1 px-2 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 disabled:opacity-50 disabled:cursor-not-allowed rounded-md transition-colors'
              title='Stop'
            >
              <Square size={14} />
            </button>
            <input
              type='range'
              min={0}
              max={totalBeats}
              step={0.01}
              value={currentBeat}
              onChange={e => handleSeek(Number(e.target.value))}
              className='w-32 h-1.5 bg-gray-200 rounded-lg appearance-none cursor-pointer'
              title='Seek'
            />
            <span className='text-xs text-gray-500 min-w-12 text-right'>
              {(() => {
                if (!playbackData) return '0:00';
                const seconds = currentBeat / (playbackData.tempo / 60);
                const mins = Math.floor(seconds / 60);
                const secs = Math.floor(seconds % 60);
                return `${mins}:${secs.toString().padStart(2, '0')}`;
              })()}
            </span>
          </div>
        )}
        <button
          onClick={exportToPdf}
          className='flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 rounded-md transition-colors'
          title='Export to PDF'
        >
          <Download size={14} />
          Export PDF
        </button>
      </div>
    </div>
  );

  // Toolbar component (shared across all layouts)
  const sheetMusicToolbar = (
    <div className='px-4 py-2 border-b border-border bg-gray-50 flex items-center gap-4 md:gap-6 flex-wrap'>
      {/* Lead Toggles - only show for single-part scores */}
      {!isMultiPart && (
        <>
          {/* Instrument preset dropdown */}
          <div className='flex items-center gap-2'>
            <label className='text-xs font-medium text-gray-600'>Instrument:</label>
            <select
              value={instrumentIndex}
              onChange={e => {
                const idx = Number(e.target.value);
                setInstrumentIndex(idx);
                if (idx < INSTRUMENT_PRESETS.length) {
                  const preset = INSTRUMENT_PRESETS[idx];
                  setTransposeIndex(preset.transposeIndex);
                  setOctaveShift(preset.octaveShift);
                  setClef(preset.clef);
                }
              }}
              className='px-2 py-1 text-xs border border-gray-300 rounded-md bg-white focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent'
            >
              {INSTRUMENT_PRESETS.map((preset, index) => (
                <option key={preset.label} value={index}>
                  {preset.label}
                </option>
              ))}
              <option value={CUSTOM_PRESET_INDEX}>Custom</option>
            </select>
          </div>

          {/* Octave control */}
          <div className='flex items-center gap-2'>
            <label className='text-xs font-medium text-gray-600'>Octave:</label>
            <select
              value={octaveShift}
              onChange={e => setOctaveShift(Number(e.target.value))}
              className='px-2 py-1 text-xs border border-gray-300 rounded-md bg-white focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent'
            >
              {OCTAVE_OPTIONS.map(option => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </select>
          </div>

          {/* Additional transpose control - chromatic semitones, stacks on instrument */}
          <div className='flex items-center gap-2'>
            <label className='text-xs font-medium text-gray-600'>Transpose:</label>
            <select
              value={additionalTranspose}
              onChange={e => setAdditionalTranspose(Number(e.target.value))}
              className='px-2 py-1 text-xs border border-gray-300 rounded-md bg-white focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent'
            >
              {transposeOptionsWithKeys.map(option => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </select>
          </div>

          {/* Custom controls - only shown when Custom is selected */}
          {instrumentIndex === CUSTOM_PRESET_INDEX && (
            <>
              <div className='flex items-center gap-2'>
                <label className='text-xs font-medium text-gray-600'>
                  Transpose:
                </label>
                <select
                  value={transposeIndex}
                  onChange={e => setTransposeIndex(Number(e.target.value))}
                  className='px-2 py-1 text-xs border border-gray-300 rounded-md bg-white focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent'
                >
                  {TRANSPOSE_OPTIONS.map((option, index) => (
                    <option key={option.label} value={index}>
                      {option.label}
                    </option>
                  ))}
                </select>
              </div>
              <div className='flex items-center gap-2'>
                <label className='text-xs font-medium text-gray-600'>Clef:</label>
                <select
                  value={clef}
                  onChange={e => setClef(e.target.value as Clef)}
                  className='px-2 py-1 text-xs border border-gray-300 rounded-md bg-white focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent'
                >
                  {CLEF_OPTIONS.map(option => (
                    <option key={option.value} value={option.value}>
                      {option.label}
                    </option>
                  ))}
                </select>
              </div>
            </>
          )}
        </>
      )}

      {/* Zoom control - always visible */}
      <div className='flex items-center gap-2'>
        <label className='text-xs font-medium text-gray-600'>Zoom:</label>
        <input
          type='range'
          min='0.3'
          max='1.5'
          step='0.05'
          value={zoom}
          onChange={e => setZoom(Number(e.target.value))}
          className='w-20 md:w-24 h-1.5 bg-gray-200 rounded-lg appearance-none cursor-pointer'
        />
        <span className='text-xs text-gray-500 w-10'>
          {Math.round(zoom * 100)}%
        </span>
      </div>
    </div>
  );

  // UNIFIED LAYOUT - single return to keep sheetMusicRef stable across breakpoint changes
  // The sheet music div with ref must ALWAYS be in the same position in the React tree
  return (
    <div className='flex h-screen w-screen'>
      {/* Side Drawer for mobile/tablet score selection */}
      {isMobileOrTablet && (
        <SideDrawer
          isOpen={isDrawerOpen}
          onClose={() => setIsDrawerOpen(false)}
          title='Scores'
          width={isTablet ? 'wide' : 'default'}
        >
          <Sidebar
            userDocuments={userDocuments}
            currentDocumentId={currentDocument?.id ?? null}
            onDocumentSelect={handleDocumentSelect}
            onDocumentDelete={handleDocumentDelete}
            onNewDocument={handleNewDocument}
            onImportDocument={handleImportDocument}
            onImportMidi={storage?.importFromMidi ? handleImportMidi : undefined}
            hasUnsavedNewDocument={hasUnsavedNewDocument}
            isUnsavedNewDocumentActive={isUnsavedNewDocumentActive}
            onUnsavedNewDocumentSelect={handleUnsavedNewDocumentSelect}
            examples={examples}
            selectedExample={selectedExample}
            onExampleSelect={handleExampleSelect}
            onOpenDocs={url ? handleOpenDocs : undefined}
            variant='drawer'
            onClose={() => setIsDrawerOpen(false)}
          />
        </SideDrawer>
      )}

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
            onChange={handleSourceChange}
            error={error}
            placeholder='Select a score or start typing...'
            instrumentGroup={currentInstrumentGroup}
            modPointsForGroup={modPointsForGroup}
            onModPointToggle={handleModPointToggle}
            autoFocus={shouldAutoFocus}
          />
        </EditorOverlay>
      )}

      {/* Desktop Sidebar - fixed on left */}
      {!isMobileOrTablet && (
        <Sidebar
          userDocuments={userDocuments}
          currentDocumentId={currentDocument?.id ?? null}
          onDocumentSelect={handleDocumentSelect}
          onDocumentDelete={handleDocumentDelete}
          onNewDocument={handleNewDocument}
          onImportDocument={handleImportDocument}
          onImportMidi={storage?.importFromMidi ? handleImportMidi : undefined}
          hasUnsavedNewDocument={hasUnsavedNewDocument}
          isUnsavedNewDocumentActive={isUnsavedNewDocumentActive}
          onUnsavedNewDocumentSelect={handleUnsavedNewDocumentSelect}
          examples={examples}
          selectedExample={selectedExample}
          onExampleSelect={handleExampleSelect}
          isCollapsed={isSidebarCollapsed}
          onToggleCollapse={toggleSidebar}
          onOpenDocs={url ? handleOpenDocs : undefined}
          variant='fixed'
        />
      )}

      {/* Main content area */}
      <div className='flex-1 h-full flex flex-col min-w-0'>
        {/* Header - different for mobile/tablet vs desktop */}
        {isMobileOrTablet ? (
          <div className='flex border-b border-border bg-white shrink-0'>
            {/* Hamburger + title */}
            <div className='flex items-center'>
              <button
                onClick={() => setIsDrawerOpen(true)}
                className='p-3 hover:bg-gray-100 text-gray-700'
                aria-label='Open menu'
              >
                <Menu size={20} />
              </button>
              <h2 className='font-semibold text-sm'>
                {currentDocument?.name || selectedExample?.split('/').pop()?.replace('.gen', '') || 'Untitled'}
                {isDirty && ' *'}
              </h2>
            </div>

            {/* Right side controls */}
            <div className='flex-1 flex items-center justify-end gap-2 pr-3'>
              {/* Playback controls */}
              {playback && playbackData && (
                <div className='flex items-center gap-1.5 mr-2'>
                  {!isPlaying ? (
                    <button
                      onClick={handlePlay}
                      disabled={isLoadingPlayback}
                      className='flex items-center gap-1 px-2 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 disabled:opacity-50 disabled:cursor-not-allowed rounded-md transition-colors'
                      title='Play'
                    >
                      <Play size={14} />
                    </button>
                  ) : (
                    <button
                      onClick={handlePause}
                      className='flex items-center gap-1 px-2 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 rounded-md transition-colors'
                      title='Pause'
                    >
                      <Pause size={14} />
                    </button>
                  )}
                  <button
                    onClick={handleStop}
                    disabled={!isPlaying && currentBeat === 0}
                    className='flex items-center gap-1 px-2 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 disabled:opacity-50 disabled:cursor-not-allowed rounded-md transition-colors'
                    title='Stop'
                  >
                    <Square size={14} />
                  </button>
                </div>
              )}
              <button
                onClick={() => setIsEditorOverlayOpen(true)}
                className='p-2 rounded-md hover:bg-gray-100 text-gray-700'
                title='Open editor'
              >
                <Code size={18} />
              </button>
              <button
                onClick={exportToPdf}
                className='flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-medium text-gray-700 bg-gray-100 hover:bg-gray-200 rounded-md transition-colors'
                title='Export to PDF'
              >
                <Download size={14} />
                {isTablet && 'Export PDF'}
              </button>
            </div>
          </div>
        ) : (
          /* Desktop header row - editor header (40%) + sheet music header (60%) */
          <div className='flex shrink-0'>
            {editorHeader}
            {sheetMusicHeader}
          </div>
        )}

        {/* Body - editor + sheet music */}
        <div className='flex-1 flex min-h-0'>
          {/* Desktop editor (inline, not overlay) */}
          {!isMobileOrTablet && isEditorVisible && editorBody}

          {/* Sheet music - ALWAYS rendered in the same position */}
          <div
            className={
              !isMobileOrTablet && isEditorVisible
                ? 'w-[60%] h-full'
                : 'w-full h-full'
            }
          >
            <div className='h-full flex flex-col'>
              {sheetMusicToolbar}
              <div className='flex-1 overflow-auto p-4'>
                <div ref={sheetMusicRef} className='w-full' />
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
