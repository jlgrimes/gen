import { useState, useRef, useCallback } from 'react';
import { FileMusic, Upload } from 'lucide-react';
import { cn } from '@/lib/utils';
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
  DialogFooter,
} from '@/components/ui/dialog';

export interface MusicXmlImportOptions {
  instrument?: string;
  filename?: string;
}

interface MusicXmlImportDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onImport: (file: File, options: MusicXmlImportOptions) => Promise<void>;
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

export function MusicXmlImportDialog({
  open,
  onOpenChange,
  onImport,
}: MusicXmlImportDialogProps) {
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [instrument, setInstrument] = useState<string>('');
  const [isImporting, setIsImporting] = useState(false);
  const [isDragging, setIsDragging] = useState(false);
  const fileInputRef = useRef<HTMLInputElement>(null);

  const handleFileSelect = useCallback((file: File) => {
    const name = file.name.toLowerCase();
    if (name.endsWith('.xml') || name.endsWith('.musicxml') || name.endsWith('.mxl')) {
      setSelectedFile(file);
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
    if (!selectedFile) return;
    setIsImporting(true);
    try {
      await onImport(selectedFile, {
        instrument: instrument || undefined,
        filename: selectedFile.name,
      });
      onOpenChange(false);
      // Reset state after close
      setSelectedFile(null);
      setInstrument('');
    } catch (error) {
      console.error('MusicXML import failed:', error);
    } finally {
      setIsImporting(false);
    }
  };

  const handleOpenChange = (newOpen: boolean) => {
    if (!newOpen) {
      // Reset state when closing
      setSelectedFile(null);
      setInstrument('');
    }
    onOpenChange(newOpen);
  };

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <FileMusic className="h-5 w-5" />
            Import MusicXML
          </DialogTitle>
          <DialogDescription>
            Upload a MusicXML file to convert it to Gen format.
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
            accept=".xml,.musicxml,.mxl"
            className="hidden"
            onChange={(e) => {
              const file = e.target.files?.[0];
              if (file) handleFileSelect(file);
            }}
          />
          {selectedFile ? (
            <div className="flex flex-col items-center gap-2">
              <FileMusic className="h-8 w-8 text-green-500" />
              <p className="text-sm font-medium">{selectedFile.name}</p>
              <p className="text-xs text-muted-foreground">
                Click to change file
              </p>
            </div>
          ) : (
            <div className="flex flex-col items-center gap-2">
              <Upload className="h-8 w-8 text-muted-foreground" />
              <p className="text-sm text-muted-foreground">
                Drop a MusicXML file here or click to browse
              </p>
              <p className="text-xs text-muted-foreground">.xml, .musicxml, .mxl</p>
            </div>
          )}
        </div>

        {/* Instrument Selection for Transposition */}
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
            disabled={!selectedFile || isImporting}
            className={cn(
              'px-4 py-2 text-sm rounded-md transition-colors',
              selectedFile && !isImporting
                ? 'bg-blue-600 text-white hover:bg-blue-700'
                : 'bg-muted text-muted-foreground cursor-not-allowed',
            )}
          >
            {isImporting ? 'Importing...' : 'Import'}
          </button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
