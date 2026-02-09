import { useState, useRef, useCallback } from 'react';
import { FileMusic, FileUp, Piano, Music2 } from 'lucide-react';
import { cn } from '@/lib/utils';
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
  DialogFooter,
} from '@/components/ui/dialog';

export type MidiImportMode = 'multi-track' | 'piano';

interface MidiImportDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onImport: (file: File, mode: MidiImportMode) => Promise<void>;
}

export function MidiImportDialog({
  open,
  onOpenChange,
  onImport,
}: MidiImportDialogProps) {
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [mode, setMode] = useState<MidiImportMode>('multi-track');
  const [isImporting, setIsImporting] = useState(false);
  const [isDragging, setIsDragging] = useState(false);
  const fileInputRef = useRef<HTMLInputElement>(null);

  const handleFileSelect = useCallback((file: File) => {
    if (file.name.endsWith('.mid') || file.name.endsWith('.midi')) {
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
      await onImport(selectedFile, mode);
      onOpenChange(false);
      // Reset state after close
      setSelectedFile(null);
      setMode('multi-track');
    } catch (error) {
      console.error('MIDI import failed:', error);
    } finally {
      setIsImporting(false);
    }
  };

  const handleOpenChange = (newOpen: boolean) => {
    if (!newOpen) {
      // Reset state when closing
      setSelectedFile(null);
      setMode('multi-track');
    }
    onOpenChange(newOpen);
  };

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <FileMusic className="h-5 w-5" />
            Import MIDI
          </DialogTitle>
          <DialogDescription>
            Upload a MIDI file and choose how to interpret the tracks.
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
            accept=".mid,.midi"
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
              <FileUp className="h-8 w-8 text-muted-foreground" />
              <p className="text-sm text-muted-foreground">
                Drop a MIDI file here or click to browse
              </p>
              <p className="text-xs text-muted-foreground">.mid, .midi</p>
            </div>
          )}
        </div>

        {/* Mode Selection */}
        <div className="space-y-3">
          <label className="text-sm font-medium">Import Mode</label>
          <div className="grid grid-cols-2 gap-3">
            <button
              type="button"
              onClick={() => setMode('multi-track')}
              className={cn(
                'flex flex-col items-center gap-2 p-4 rounded-lg border-2 transition-colors',
                mode === 'multi-track'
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
              onClick={() => setMode('piano')}
              className={cn(
                'flex flex-col items-center gap-2 p-4 rounded-lg border-2 transition-colors',
                mode === 'piano'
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
