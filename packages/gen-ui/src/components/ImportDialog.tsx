import { useState, useRef, useCallback } from 'react';
import { FileMusic, Import, Piano, Music2, FileUp, ImageIcon, Eye, EyeOff } from 'lucide-react';
import { cn } from '@/lib/utils';
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
  DialogFooter,
} from '@/components/ui/dialog';
import type { MidiImportMode } from './MidiImportDialog';
import type { MusicXmlImportOptions } from './MusicXmlImportDialog';

type FileType = 'midi' | 'musicxml' | 'image' | null;

interface ImportDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onImportMidi: (file: File, mode: MidiImportMode) => Promise<void>;
  onImportMusicXml: (file: File, options: MusicXmlImportOptions) => Promise<void>;
  onImportImage?: (file: File, apiKey: string) => Promise<void>;
}

// Transposing instrument options for reverse transposition
const INSTRUMENT_OPTIONS = [
  { value: '', label: 'Concert Pitch (no transposition)' },
  { value: 'alto-sax', label: 'Alto Saxophone (Eb)' },
  { value: 'tenor-sax', label: 'Tenor Saxophone (Bb)' },
  { value: 'soprano-sax', label: 'Soprano Saxophone (Bb)' },
  { value: 'bari-sax', label: 'Baritone Saxophone (Eb)' },
  { value: 'trumpet', label: 'Trumpet (Bb)' },
  { value: 'clarinet', label: 'Clarinet (Bb)' },
  { value: 'french-horn', label: 'French Horn (F)' },
];

const API_KEY_STORAGE_KEY = 'gen-claude-api-key';

function detectFileType(filename: string): FileType {
  const name = filename.toLowerCase();
  if (name.endsWith('.mid') || name.endsWith('.midi')) {
    return 'midi';
  }
  if (name.endsWith('.xml') || name.endsWith('.musicxml') || name.endsWith('.mxl')) {
    return 'musicxml';
  }
  if (name.endsWith('.pdf') || name.endsWith('.png') || name.endsWith('.jpg') || name.endsWith('.jpeg')) {
    return 'image';
  }
  return null;
}

export function ImportDialog({
  open,
  onOpenChange,
  onImportMidi,
  onImportMusicXml,
  onImportImage,
}: ImportDialogProps) {
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [fileType, setFileType] = useState<FileType>(null);
  const [midiMode, setMidiMode] = useState<MidiImportMode>('multi-track');
  const [instrument, setInstrument] = useState<string>('');
  const [apiKey, setApiKey] = useState<string>(() => localStorage.getItem(API_KEY_STORAGE_KEY) || '');
  const [showApiKey, setShowApiKey] = useState(false);
  const [isImporting, setIsImporting] = useState(false);
  const [isDragging, setIsDragging] = useState(false);
  const fileInputRef = useRef<HTMLInputElement>(null);

  const handleFileSelect = useCallback((file: File) => {
    const type = detectFileType(file.name);
    if (type) {
      setSelectedFile(file);
      setFileType(type);
    }
  }, []);

  const handleDrop = useCallback(
    (e: React.DragEvent) => {
      e.preventDefault();
      setIsDragging(false);
      const file = e.dataTransfer.files[0];
      if (file) {
        handleFileSelect(file);
      }
    },
    [handleFileSelect],
  );

  const handleDragOver = useCallback((e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(true);
  }, []);

  const handleDragLeave = useCallback((e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(false);
  }, []);

  const handleImport = async () => {
    if (!selectedFile || !fileType) return;
    setIsImporting(true);
    try {
      if (fileType === 'midi') {
        await onImportMidi(selectedFile, midiMode);
      } else if (fileType === 'musicxml') {
        await onImportMusicXml(selectedFile, {
          instrument: instrument || undefined,
          filename: selectedFile.name,
        });
      } else if (fileType === 'image' && onImportImage) {
        // Save API key to localStorage
        localStorage.setItem(API_KEY_STORAGE_KEY, apiKey);
        await onImportImage(selectedFile, apiKey);
      }
      onOpenChange(false);
      resetState();
    } catch (error) {
      console.error('Import failed:', error);
    } finally {
      setIsImporting(false);
    }
  };

  const resetState = () => {
    setSelectedFile(null);
    setFileType(null);
    setMidiMode('multi-track');
    setInstrument('');
    setShowApiKey(false);
  };

  const handleOpenChange = (newOpen: boolean) => {
    if (!newOpen) {
      resetState();
    }
    onOpenChange(newOpen);
  };

  const canImport = selectedFile && !isImporting && (fileType !== 'image' || apiKey.trim().length > 0);

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Import className="h-5 w-5" />
            Import
          </DialogTitle>
          <DialogDescription>
            Upload a MIDI, MusicXML, PDF, or image file to convert it to Gen format.
          </DialogDescription>
        </DialogHeader>

        {/* File Drop Zone */}
        <div
          className={cn(
            'border-2 border-dashed rounded-lg p-6 text-center transition-colors cursor-pointer',
            isDragging
              ? 'border-blue-500 bg-blue-500/10'
              : selectedFile
                ? 'border-green-500 bg-green-500/10'
                : 'border-sidebar-border hover:border-muted-foreground',
          )}
          onDrop={handleDrop}
          onDragOver={handleDragOver}
          onDragLeave={handleDragLeave}
          onClick={() => fileInputRef.current?.click()}
        >
          <input
            ref={fileInputRef}
            type="file"
            accept=".mid,.midi,.xml,.musicxml,.mxl,.pdf,.png,.jpg,.jpeg"
            className="hidden"
            onChange={(e) => {
              const file = e.target.files?.[0];
              if (file) handleFileSelect(file);
            }}
          />
          {selectedFile ? (
            <div className="flex flex-col items-center gap-2">
              {fileType === 'image' ? (
                <ImageIcon className="h-8 w-8 text-green-500" />
              ) : (
                <FileMusic className="h-8 w-8 text-green-500" />
              )}
              <p className="text-sm font-medium">{selectedFile.name}</p>
              <p className="text-xs text-muted-foreground">
                Click to change file
              </p>
            </div>
          ) : (
            <div className="flex flex-col items-center gap-2">
              <FileUp className="h-8 w-8 text-muted-foreground" />
              <p className="text-sm text-muted-foreground">
                Drop a file here or click to browse
              </p>
              <p className="text-xs text-muted-foreground">.mid, .midi, .xml, .musicxml, .mxl, .pdf, .png, .jpg</p>
            </div>
          )}
        </div>

        {/* MIDI Options */}
        {fileType === 'midi' && (
          <div className="space-y-3">
            <label className="text-sm font-medium">Import Mode</label>
            <div className="grid grid-cols-2 gap-3">
              <button
                type="button"
                onClick={() => setMidiMode('multi-track')}
                className={cn(
                  'flex flex-col items-center gap-2 p-4 rounded-lg border-2 transition-colors',
                  midiMode === 'multi-track'
                    ? 'border-blue-500 bg-blue-500/10'
                    : 'border-sidebar-border hover:border-muted-foreground',
                )}
              >
                <Music2 className="h-6 w-6" />
                <span className="text-sm font-medium">Multi-Track</span>
                <span className="text-xs text-muted-foreground text-center">
                  Each MIDI track becomes a separate instrument part
                </span>
              </button>
              <button
                type="button"
                onClick={() => setMidiMode('piano')}
                className={cn(
                  'flex flex-col items-center gap-2 p-4 rounded-lg border-2 transition-colors',
                  midiMode === 'piano'
                    ? 'border-blue-500 bg-blue-500/10'
                    : 'border-sidebar-border hover:border-muted-foreground',
                )}
              >
                <Piano className="h-6 w-6" />
                <span className="text-sm font-medium">Piano</span>
                <span className="text-xs text-muted-foreground text-center">
                  All tracks on piano with treble/bass clef split
                </span>
              </button>
            </div>
          </div>
        )}

        {/* MusicXML Options */}
        {fileType === 'musicxml' && (
          <div className="space-y-3">
            <label className="text-sm font-medium">Source Instrument (for transposing parts)</label>
            <select
              value={instrument}
              onChange={(e) => setInstrument(e.target.value)}
              className="w-full px-3 py-2 rounded-md border border-sidebar-border bg-background text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
            >
              {INSTRUMENT_OPTIONS.map((opt) => (
                <option key={opt.value} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </select>
            <p className="text-xs text-muted-foreground">
              If the MusicXML is written for a transposing instrument, select it here to convert to concert pitch.
            </p>
          </div>
        )}

        {/* Image/PDF Options */}
        {fileType === 'image' && (
          <div className="space-y-3">
            <label className="text-sm font-medium">Claude API Key</label>
            <div className="relative">
              <input
                type={showApiKey ? 'text' : 'password'}
                value={apiKey}
                onChange={(e) => setApiKey(e.target.value)}
                placeholder="sk-ant-..."
                className="w-full px-3 py-2 pr-10 rounded-md border border-sidebar-border bg-background text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
              />
              <button
                type="button"
                onClick={() => setShowApiKey(!showApiKey)}
                className="absolute right-2 top-1/2 -translate-y-1/2 p-1 text-muted-foreground hover:text-foreground"
              >
                {showApiKey ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
              </button>
            </div>
            <p className="text-xs text-muted-foreground">
              Sheet music will be sent to Claude's Vision API for transcription. Your API key is stored locally.
            </p>
          </div>
        )}

        <DialogFooter>
          <button
            type="button"
            onClick={() => handleOpenChange(false)}
            className="px-4 py-2 text-sm rounded-md hover:bg-sidebar-accent transition-colors"
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={handleImport}
            disabled={!canImport}
            className={cn(
              'px-4 py-2 text-sm rounded-md transition-colors',
              canImport
                ? 'bg-blue-600 text-white hover:bg-blue-700'
                : 'bg-muted text-muted-foreground cursor-not-allowed',
            )}
          >
            {isImporting
              ? fileType === 'image'
                ? 'Transcribing...'
                : 'Importing...'
              : 'Import'}
          </button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
