// Document sidebar - uses documentStore directly, minimal props

import { useState, useEffect } from 'react';
import { cn } from '@/lib/utils';
import {
  File,
  Music,
  Folder,
  ChevronRight,
  PanelLeftClose,
  PanelLeft,
  BookOpen,
  Plus,
  Upload,
  Trash2,
  FileMusic,
} from 'lucide-react';
import { useDocumentStore } from './store';
import { MidiImportDialog, type MidiImportMode } from '@/components/MidiImportDialog';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import type { ScoreInfo, UserDocument } from './types';

// Type for pending actions that require confirmation
type PendingAction =
  | { type: 'selectDocument'; doc: UserDocument }
  | { type: 'selectExample'; example: ScoreInfo }
  | { type: 'newDocument' };

// Props reduced from 17 to 4 - only layout/callback props remain
interface SidebarProps {
  variant?: 'fixed' | 'drawer';
  onClose?: () => void;
  onOpenDocs?: () => void;
  onOpenMidiDialog?: () => void; // If provided, use external MIDI dialog
}

// Internal types
interface FolderNode {
  name: string;
  files: ScoreInfo[];
  folders: Map<string, FolderNode>;
}

function buildFolderTree(scores: ScoreInfo[]): FolderNode {
  const root: FolderNode = { name: '', files: [], folders: new Map() };

  for (const score of scores) {
    const parts = score.name.split('/');
    let current = root;

    for (let i = 0; i < parts.length - 1; i++) {
      const folderName = parts[i];
      if (!current.folders.has(folderName)) {
        current.folders.set(folderName, {
          name: folderName,
          files: [],
          folders: new Map(),
        });
      }
      current = current.folders.get(folderName)!;
    }

    current.files.push(score);
  }

  return root;
}

function FolderItem({
  node,
  depth,
  onScoreSelect,
  selectedScore,
  expandedFolders,
  toggleFolder,
}: {
  node: FolderNode;
  depth: number;
  onScoreSelect: (score: ScoreInfo) => void;
  selectedScore: string | null;
  expandedFolders: Set<string>;
  toggleFolder: (path: string) => void;
}) {
  const isExpanded = expandedFolders.has(node.name);
  const sortedFolders = [...node.folders.entries()].sort((a, b) =>
    a[0].localeCompare(b[0]),
  );
  const sortedFiles = [...node.files].sort((a, b) =>
    a.name.localeCompare(b.name),
  );

  return (
    <li>
      <button
        onClick={() => toggleFolder(node.name)}
        className="w-full flex items-center gap-1 px-2 py-1.5 text-sm rounded-md text-sidebar-foreground hover:bg-sidebar-accent"
        style={{ paddingLeft: `${depth * 12 + 8}px` }}
      >
        <ChevronRight
          className={cn(
            'h-3.5 w-3.5 shrink-0 text-muted-foreground transition-transform',
            isExpanded && 'rotate-90',
          )}
        />
        <Folder className="h-4 w-4 shrink-0 text-muted-foreground" />
        <span className="truncate">{node.name}</span>
      </button>
      {isExpanded && (
        <ul className="space-y-0.5">
          {sortedFolders.map(([name, folder]) => (
            <FolderItem
              key={name}
              node={folder}
              depth={depth + 1}
              onScoreSelect={onScoreSelect}
              selectedScore={selectedScore}
              expandedFolders={expandedFolders}
              toggleFolder={toggleFolder}
            />
          ))}
          {sortedFiles.map(score => (
            <li key={score.name}>
              <button
                onClick={() => onScoreSelect(score)}
                className={cn(
                  'w-full flex items-center gap-2 py-1.5 text-sm rounded-md text-sidebar-foreground',
                  selectedScore === score.name
                    ? 'bg-sidebar-accent font-medium'
                    : 'hover:bg-sidebar-accent',
                )}
                style={{ paddingLeft: `${(depth + 1) * 12 + 20}px` }}
              >
                <File className="h-4 w-4 shrink-0 text-muted-foreground" />
                <span className="truncate">{score.name.split('/').pop()}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

function DocumentItem({
  document,
  isSelected,
  onSelect,
  onDelete,
}: {
  document: UserDocument;
  isSelected: boolean;
  onSelect: () => void;
  onDelete: () => void;
}) {
  return (
    <li className="group">
      <button
        onClick={onSelect}
        className={cn(
          'w-full flex items-center gap-2 px-3 py-1.5 text-sm rounded-md text-sidebar-foreground',
          isSelected
            ? 'bg-sidebar-accent font-medium'
            : 'hover:bg-sidebar-accent',
        )}
      >
        <File className="h-4 w-4 shrink-0 text-muted-foreground" />
        <span className="truncate flex-1 text-left">{document.name}</span>
        <button
          onClick={e => {
            e.stopPropagation();
            onDelete();
          }}
          className="opacity-0 group-hover:opacity-100 p-1 hover:bg-sidebar-border rounded transition-opacity"
          title="Delete document"
        >
          <Trash2 className="h-3 w-3 text-muted-foreground" />
        </button>
      </button>
    </li>
  );
}

function ExamplesSection({
  examples,
  selectedExample,
  onExampleSelect,
  expandedFolders,
  toggleFolder,
  variant,
}: {
  examples: ScoreInfo[];
  selectedExample: string | null;
  onExampleSelect: (score: ScoreInfo) => void;
  expandedFolders: Set<string>;
  toggleFolder: (path: string) => void;
  variant: 'fixed' | 'drawer';
}) {
  const tree = buildFolderTree(examples);
  const sortedFolders = [...tree.folders.entries()].sort((a, b) =>
    a[0].localeCompare(b[0]),
  );
  const sortedRootFiles = [...tree.files].sort((a, b) =>
    a.name.localeCompare(b.name),
  );

  return (
    <ul className="space-y-0.5">
      {sortedFolders.map(([name, folder]) => (
        <FolderItem
          key={name}
          node={folder}
          depth={0}
          onScoreSelect={onExampleSelect}
          selectedScore={selectedExample}
          expandedFolders={expandedFolders}
          toggleFolder={toggleFolder}
        />
      ))}
      {sortedRootFiles.map(score => (
        <li key={score.name}>
          <button
            onClick={() => onExampleSelect(score)}
            className={cn(
              'w-full flex items-center gap-2 py-1.5 text-sm rounded-md text-sidebar-foreground',
              selectedExample === score.name
                ? 'bg-sidebar-accent font-medium'
                : 'hover:bg-sidebar-accent',
              variant === 'drawer' ? 'px-3 py-2.5' : 'px-3',
            )}
          >
            <File className="h-4 w-4 shrink-0 text-muted-foreground" />
            <span className="truncate">{score.name}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}

export function Sidebar({
  variant = 'fixed',
  onClose,
  onOpenDocs,
  onOpenMidiDialog,
}: SidebarProps) {
  // Get state and actions from store
  const {
    currentDocument,
    userDocuments,
    selectedExample,
    isDirty,
    examples,
    newDocument,
    selectDocument,
    deleteDocument,
    importDocument,
    importMidiFromFile,
    selectExample,
    storage,
  } = useDocumentStore();

  // Local UI state
  const [isCollapsed, setIsCollapsed] = useState(false);
  const [expandedFolders, setExpandedFolders] = useState<Set<string>>(
    () => new Set(),
  );
  const [midiDialogOpen, setMidiDialogOpen] = useState(false);
  const [pendingAction, setPendingAction] = useState<PendingAction | null>(null);

  // Derived state
  const hasUnsavedNewDocument = !currentDocument && !selectedExample && isDirty;
  const isUnsavedNewDocumentActive = !currentDocument && !selectedExample;
  const hasMidiImport = !!storage?.convertMidiData;

  // Execute a pending action (called when user confirms)
  const executePendingAction = (action: PendingAction) => {
    switch (action.type) {
      case 'selectDocument':
        selectDocument(action.doc, true); // skip confirmation, already confirmed
        onClose?.();
        break;
      case 'selectExample':
        selectExample(action.example, true); // skip confirmation, already confirmed
        onClose?.();
        break;
      case 'newDocument':
        newDocument(true); // skip confirmation, already confirmed
        onClose?.();
        break;
    }
  };

  // Handle confirmation dialog result
  const handleConfirmDiscard = () => {
    if (pendingAction) {
      executePendingAction(pendingAction);
    }
    setPendingAction(null);
  };

  const handleCancelDiscard = () => {
    setPendingAction(null);
  };

  // Handle MIDI import from dialog
  const handleMidiImport = async (file: File, mode: MidiImportMode) => {
    await importMidiFromFile(file, { mode });
    onClose?.();
  };

  // Auto-expand folders containing the selected example
  useEffect(() => {
    if (selectedExample && selectedExample.includes('/')) {
      const parts = selectedExample.split('/');
      const foldersToExpand = parts.slice(0, -1);
      setExpandedFolders(prev => {
        const next = new Set(prev);
        for (const folder of foldersToExpand) {
          next.add(folder);
        }
        return next;
      });
    }
  }, [selectedExample]);

  const toggleFolder = (path: string) => {
    setExpandedFolders(prev => {
      const next = new Set(prev);
      if (next.has(path)) {
        next.delete(path);
      } else {
        next.add(path);
      }
      return next;
    });
  };

  // Handlers that check for unsaved changes and show confirmation dialog
  const handleDocumentSelectWithClose = (doc: UserDocument) => {
    if (isDirty) {
      setPendingAction({ type: 'selectDocument', doc });
    } else {
      selectDocument(doc, true);
      onClose?.();
    }
  };

  const handleDocumentSelectNoClose = (doc: UserDocument) => {
    if (isDirty) {
      setPendingAction({ type: 'selectDocument', doc });
    } else {
      selectDocument(doc, true);
    }
  };

  const handleExampleSelectWithClose = (score: ScoreInfo) => {
    if (isDirty) {
      setPendingAction({ type: 'selectExample', example: score });
    } else {
      selectExample(score, true);
      onClose?.();
    }
  };

  const handleExampleSelectNoClose = (score: ScoreInfo) => {
    if (isDirty) {
      setPendingAction({ type: 'selectExample', example: score });
    } else {
      selectExample(score, true);
    }
  };

  const handleNewDocumentWithClose = () => {
    if (isDirty) {
      setPendingAction({ type: 'newDocument' });
    } else {
      newDocument(true);
      onClose?.();
    }
  };

  const handleNewDocumentNoClose = () => {
    if (isDirty) {
      setPendingAction({ type: 'newDocument' });
    } else {
      newDocument(true);
    }
  };

  // Confirmation dialog for unsaved changes
  const confirmationDialog = (
    <Dialog open={pendingAction !== null} onOpenChange={(open) => !open && handleCancelDiscard()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Unsaved Changes</DialogTitle>
          <DialogDescription>
            You have unsaved changes. Are you sure you want to discard them?
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <button
            onClick={handleCancelDiscard}
            className="px-4 py-2 text-sm font-medium text-gray-700 bg-white border border-gray-300 rounded-md hover:bg-gray-50"
          >
            Cancel
          </button>
          <button
            onClick={handleConfirmDiscard}
            className="px-4 py-2 text-sm font-medium text-white bg-red-600 rounded-md hover:bg-red-700"
          >
            Discard Changes
          </button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );

  // Drawer variant: no collapse, used inside SideDrawer
  if (variant === 'drawer') {
    return (
      <>
        {confirmationDialog}
        <MidiImportDialog
          open={midiDialogOpen}
          onOpenChange={setMidiDialogOpen}
          onImport={handleMidiImport}
        />
        <div className="h-full flex flex-col">
          {/* Header with New/Import buttons */}
          <div className="p-3 border-b border-sidebar-border flex items-center gap-2">
            <button
              onClick={handleNewDocumentWithClose}
              className="flex-1 flex items-center justify-center gap-1.5 px-3 py-2 text-sm rounded-md bg-sidebar-accent hover:bg-sidebar-border text-sidebar-foreground transition-colors"
            >
              <Plus className="h-4 w-4" />
              <span>New</span>
            </button>
            <button
              onClick={importDocument}
              className="flex items-center justify-center gap-1.5 px-3 py-2 text-sm rounded-md hover:bg-sidebar-accent text-sidebar-foreground transition-colors"
              title="Import .gen file"
            >
              <Upload className="h-4 w-4" />
            </button>
            {hasMidiImport && (
              <button
                onClick={() => onOpenMidiDialog ? onOpenMidiDialog() : setMidiDialogOpen(true)}
                className="flex items-center justify-center gap-1.5 px-3 py-2 text-sm rounded-md hover:bg-sidebar-accent text-sidebar-foreground transition-colors"
                title="Import MIDI file"
              >
                <FileMusic className="h-4 w-4" />
              </button>
            )}
          </div>

        <div className="flex-1 overflow-auto">
          {/* My Documents section */}
          <div className="p-2">
            <h3 className="text-xs font-medium text-muted-foreground mb-2 px-2 uppercase tracking-wide">
              My Documents
            </h3>
            <ul className="space-y-0.5">
              {/* Unsaved new document */}
              {hasUnsavedNewDocument && (
                <li>
                  <button
                    onClick={() => onClose?.()}
                    className={cn(
                      'w-full flex items-center gap-2 px-3 py-2.5 text-sm rounded-md text-sidebar-foreground',
                      isUnsavedNewDocumentActive
                        ? 'bg-sidebar-accent font-medium'
                        : 'hover:bg-sidebar-accent',
                    )}
                  >
                    <File className="h-4 w-4 shrink-0 text-muted-foreground" />
                    <span className="truncate flex-1 text-left italic">
                      Untitled
                    </span>
                    <span
                      className="w-2 h-2 rounded-full bg-blue-500"
                      title="Unsaved"
                    />
                  </button>
                </li>
              )}
              {userDocuments.map(doc => (
                <DocumentItem
                  key={doc.id}
                  document={doc}
                  isSelected={doc.id === currentDocument?.id}
                  onSelect={() => handleDocumentSelectWithClose(doc)}
                  onDelete={() => deleteDocument(doc.id)}
                />
              ))}
            </ul>
            {userDocuments.length === 0 && !hasUnsavedNewDocument && (
              <p className="text-sm text-muted-foreground px-3 py-2">
                No saved documents
              </p>
            )}
          </div>

          {/* Examples section */}
          <div className="p-2 border-t border-sidebar-border">
            <h3 className="text-xs font-medium text-muted-foreground mb-2 px-2 uppercase tracking-wide">
              Examples
            </h3>
            <ExamplesSection
              examples={examples}
              selectedExample={selectedExample}
              onExampleSelect={handleExampleSelectWithClose}
              expandedFolders={expandedFolders}
              toggleFolder={toggleFolder}
              variant={variant}
            />
            {examples.length === 0 && (
              <p className="text-sm text-muted-foreground px-3 py-2">
                No examples found
              </p>
            )}
          </div>
        </div>

        {/* Footer with docs link */}
        <div className="p-2 border-t border-sidebar-border">
          {onOpenDocs ? (
            <button
              onClick={onOpenDocs}
              className="w-full flex items-center gap-2 px-3 py-2.5 text-sm rounded-md text-muted-foreground hover:text-sidebar-foreground hover:bg-sidebar-accent transition-colors"
            >
              <BookOpen className="h-4 w-4 shrink-0" />
              <span>Documentation</span>
            </button>
          ) : (
            <a
              href="https://docs.gen.band"
              target="_blank"
              rel="noopener noreferrer"
              className="w-full flex items-center gap-2 px-3 py-2.5 text-sm rounded-md text-muted-foreground hover:text-sidebar-foreground hover:bg-sidebar-accent transition-colors"
            >
              <BookOpen className="h-4 w-4 shrink-0" />
              <span>Documentation</span>
            </a>
          )}
        </div>
      </div>
      </>
    );
  }

  // Fixed variant: collapsed state
  if (isCollapsed) {
    return (
      <div className="h-full bg-sidebar border-r border-sidebar-border flex flex-col items-center py-3 px-1">
        <button
          onClick={() => setIsCollapsed(false)}
          className="p-2 rounded-md hover:bg-sidebar-accent text-sidebar-foreground"
          title="Expand sidebar"
        >
          <PanelLeft className="h-4 w-4" />
        </button>
      </div>
    );
  }

  // Fixed variant: expanded state
  return (
    <>
      {confirmationDialog}
      <MidiImportDialog
        open={midiDialogOpen}
        onOpenChange={setMidiDialogOpen}
        onImport={handleMidiImport}
      />
      <div className="w-64 h-full bg-sidebar border-r border-sidebar-border flex flex-col">
        {/* Header */}
        <div className="p-3 border-b border-sidebar-border flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Music className="h-4 w-4" />
            <h2 className="font-semibold text-sm text-sidebar-foreground">
              Scores
            </h2>
          </div>
          <div className="flex items-center gap-1">
            <button
              onClick={handleNewDocumentNoClose}
              className="p-1.5 rounded-md hover:bg-sidebar-accent text-sidebar-foreground"
              title="New document"
            >
              <Plus className="h-4 w-4" />
            </button>
            <button
              onClick={importDocument}
              className="p-1.5 rounded-md hover:bg-sidebar-accent text-sidebar-foreground"
              title="Import .gen file"
            >
              <Upload className="h-4 w-4" />
            </button>
            {hasMidiImport && (
              <button
                onClick={() => onOpenMidiDialog ? onOpenMidiDialog() : setMidiDialogOpen(true)}
                className="p-1.5 rounded-md hover:bg-sidebar-accent text-sidebar-foreground"
                title="Import MIDI file"
              >
                <FileMusic className="h-4 w-4" />
              </button>
            )}
            <button
              onClick={() => setIsCollapsed(true)}
              className="p-1 rounded-md hover:bg-sidebar-accent text-sidebar-foreground"
              title="Collapse sidebar"
            >
              <PanelLeftClose className="h-4 w-4" />
            </button>
          </div>
        </div>

      <div className="flex-1 overflow-auto">
        {/* My Documents section */}
        <div className="p-2">
          <h3 className="text-xs font-medium text-muted-foreground mb-2 px-2 uppercase tracking-wide">
            My Documents
          </h3>
          <ul className="space-y-0.5">
            {/* Unsaved new document */}
            {hasUnsavedNewDocument && (
              <li>
                <button
                  className={cn(
                    'w-full flex items-center gap-2 px-3 py-1.5 text-sm rounded-md text-sidebar-foreground',
                    isUnsavedNewDocumentActive
                      ? 'bg-sidebar-accent font-medium'
                      : 'hover:bg-sidebar-accent',
                  )}
                >
                  <File className="h-4 w-4 shrink-0 text-muted-foreground" />
                  <span className="truncate flex-1 text-left italic">
                    Untitled
                  </span>
                  <span
                    className="w-2 h-2 rounded-full bg-blue-500"
                    title="Unsaved"
                  />
                </button>
              </li>
            )}
            {userDocuments.map(doc => (
              <DocumentItem
                key={doc.id}
                document={doc}
                isSelected={doc.id === currentDocument?.id}
                onSelect={() => handleDocumentSelectNoClose(doc)}
                onDelete={() => deleteDocument(doc.id)}
              />
            ))}
          </ul>
          {userDocuments.length === 0 && !hasUnsavedNewDocument && (
            <p className="text-sm text-muted-foreground px-3 py-2">
              No saved documents
            </p>
          )}
        </div>

        {/* Examples section */}
        <div className="p-2 border-t border-sidebar-border">
          <h3 className="text-xs font-medium text-muted-foreground mb-2 px-2 uppercase tracking-wide">
            Examples
          </h3>
          <ExamplesSection
            examples={examples}
            selectedExample={selectedExample}
            onExampleSelect={handleExampleSelectNoClose}
            expandedFolders={expandedFolders}
            toggleFolder={toggleFolder}
            variant={variant}
          />
          {examples.length === 0 && (
            <p className="text-sm text-muted-foreground px-3 py-2">
              No examples found
            </p>
          )}
        </div>
      </div>

      {/* Footer with docs link */}
      <div className="p-2 border-t border-sidebar-border">
        {onOpenDocs ? (
          <button
            onClick={onOpenDocs}
            className="w-full flex items-center gap-2 px-3 py-1.5 text-sm rounded-md text-muted-foreground hover:text-sidebar-foreground hover:bg-sidebar-accent transition-colors"
          >
            <BookOpen className="h-4 w-4 shrink-0" />
            <span>Documentation</span>
          </button>
        ) : (
          <a
            href="https://docs.gen.band"
            target="_blank"
            rel="noopener noreferrer"
            className="w-full flex items-center gap-2 px-3 py-1.5 text-sm rounded-md text-muted-foreground hover:text-sidebar-foreground hover:bg-sidebar-accent transition-colors"
          >
            <BookOpen className="h-4 w-4 shrink-0" />
            <span>Documentation</span>
          </a>
        )}
      </div>
    </div>
    </>
  );
}
