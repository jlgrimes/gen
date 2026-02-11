// Document sidebar - uses shadcn sidebar primitives with collapsible sections

import { useState, useEffect } from 'react';
import {
  Folder,
  ChevronRight,
  BookOpen,
  Trash2,
  ChevronDown,
  Plus,
  Import,
  MoreVertical,
  Download,
  FileMusic,
} from 'lucide-react';
import { useDocumentStore } from './store';
import { ImportDialog } from '@/components/ImportDialog';
import type { MidiImportMode } from '@/components/MidiImportDialog';
import type { MusicXmlImportOptions } from '@/components/MusicXmlImportDialog';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import {
  Sidebar as ShadcnSidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSub,
  SidebarMenuSubButton,
  SidebarMenuSubItem,
  SidebarRail,
  useSidebar,
} from '@/components/ui/sidebar';
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from '@/components/ui/collapsible';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import type { ScoreInfo, UserDocument } from './types';

// Type for pending actions that require confirmation
type PendingAction =
  | { type: 'selectDocument'; doc: UserDocument }
  | { type: 'selectExample'; example: ScoreInfo }
  | { type: 'newDocument' };

interface SidebarProps {
  onOpenDocs?: () => void;
  onExportPdf?: () => void;
  onImportImage?: (file: File, apiKey: string) => Promise<void>;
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
  onScoreSelect,
  selectedScore,
  expandedFolders,
  toggleFolder,
  onExportPdf,
}: {
  node: FolderNode;
  onScoreSelect: (score: ScoreInfo) => void;
  selectedScore: string | null;
  expandedFolders: Set<string>;
  toggleFolder: (path: string) => void;
  onExportPdf?: () => void;
}) {
  const isExpanded = expandedFolders.has(node.name);
  const sortedFolders = [...node.folders.entries()].sort((a, b) =>
    a[0].localeCompare(b[0]),
  );
  const sortedFiles = [...node.files].sort((a, b) =>
    a.name.localeCompare(b.name),
  );

  return (
    <Collapsible open={isExpanded} onOpenChange={() => toggleFolder(node.name)}>
      <SidebarMenuItem>
        <CollapsibleTrigger asChild>
          <SidebarMenuButton>
            <Folder className='h-4 w-4' />
            <span>{node.name}</span>
            <ChevronRight
              className={`ml-auto h-4 w-4 transition-transform ${isExpanded ? 'rotate-90' : ''}`}
            />
          </SidebarMenuButton>
        </CollapsibleTrigger>
        <CollapsibleContent>
          <SidebarMenuSub>
            {sortedFolders.map(([name, folder]) => (
              <FolderItem
                key={name}
                node={folder}
                onScoreSelect={onScoreSelect}
                selectedScore={selectedScore}
                expandedFolders={expandedFolders}
                toggleFolder={toggleFolder}
                onExportPdf={onExportPdf}
              />
            ))}
            {sortedFiles.map(score => (
              <SidebarMenuSubItem key={score.name}>
                <SidebarMenuSubButton
                  asChild
                  isActive={selectedScore === score.name}
                >
                  <button
                    className='w-full flex items-center gap-2'
                    onClick={() => onScoreSelect(score)}
                  >
                    <FileMusic className='h-4 w-4 shrink-0' />
                    <span className='flex-1 truncate text-left'>
                      {score.name.split('/').pop()}
                    </span>
                    {selectedScore === score.name && onExportPdf && (
                      <DropdownMenu>
                        <DropdownMenuTrigger asChild>
                          <span
                            onClick={e => e.stopPropagation()}
                            className='p-1 hover:bg-sidebar-border rounded transition-opacity'
                            title='More options'
                          >
                            <MoreVertical className='h-3 w-3' />
                          </span>
                        </DropdownMenuTrigger>
                        <DropdownMenuContent align='end'>
                          <DropdownMenuItem onClick={onExportPdf}>
                            <Download className='h-4 w-4' />
                            <span>Download as PDF</span>
                          </DropdownMenuItem>
                        </DropdownMenuContent>
                      </DropdownMenu>
                    )}
                  </button>
                </SidebarMenuSubButton>
              </SidebarMenuSubItem>
            ))}
          </SidebarMenuSub>
        </CollapsibleContent>
      </SidebarMenuItem>
    </Collapsible>
  );
}

function DocumentItem({
  document,
  isSelected,
  onSelect,
  onDelete,
  onExportPdf,
}: {
  document: UserDocument;
  isSelected: boolean;
  onSelect: () => void;
  onDelete: () => void;
  onExportPdf?: () => void;
}) {
  return (
    <SidebarMenuItem className='group'>
      <SidebarMenuButton isActive={isSelected} onClick={onSelect}>
        <FileMusic className='h-4 w-4' />
        <span className='flex-1 truncate'>{document.name}</span>
        {isSelected && onExportPdf ? (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <button
                onClick={e => e.stopPropagation()}
                className='p-1 hover:bg-sidebar-border rounded transition-opacity'
                title='More options'
              >
                <MoreVertical className='h-3 w-3' />
              </button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align='end'>
              <DropdownMenuItem onClick={onExportPdf}>
                <Download className='h-4 w-4' />
                <span>Download as PDF</span>
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        ) : (
          <button
            onClick={e => {
              e.stopPropagation();
              onDelete();
            }}
            className='opacity-0 group-hover:opacity-100 p-1 hover:bg-sidebar-border rounded transition-opacity'
            title='Delete document'
          >
            <Trash2 className='h-3 w-3' />
          </button>
        )}
      </SidebarMenuButton>
    </SidebarMenuItem>
  );
}

export function Sidebar({ onOpenDocs, onExportPdf, onImportImage }: SidebarProps) {
  const { isMobile, setOpenMobile } = useSidebar();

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
    importMidiFromFile,
    importMusicXmlFromFile,
    selectExample,
  } = useDocumentStore();

  // Local UI state
  const [expandedFolders, setExpandedFolders] = useState<Set<string>>(
    () => new Set(),
  );
  const [importDialogOpen, setImportDialogOpen] = useState(false);
  const [pendingAction, setPendingAction] = useState<PendingAction | null>(
    null,
  );
  const [documentsOpen, setDocumentsOpen] = useState(true);
  const [examplesOpen, setExamplesOpen] = useState(true);

  // Derived state
  const isNewDocument = !currentDocument && !selectedExample;
  const hasUnsavedNewDocument = isNewDocument && isDirty;

  // Execute a pending action (called when user confirms)
  const executePendingAction = (action: PendingAction) => {
    switch (action.type) {
      case 'selectDocument':
        selectDocument(action.doc, true);
        if (isMobile) setOpenMobile(false);
        break;
      case 'selectExample':
        selectExample(action.example, true);
        if (isMobile) setOpenMobile(false);
        break;
      case 'newDocument':
        newDocument(true);
        if (isMobile) setOpenMobile(false);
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
    if (isMobile) setOpenMobile(false);
  };

  // Handle MusicXML import from dialog
  const handleMusicXmlImport = async (
    file: File,
    options: MusicXmlImportOptions,
  ) => {
    await importMusicXmlFromFile(file, options);
    if (isMobile) setOpenMobile(false);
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

  // Handlers that check for unsaved changes
  const handleDocumentSelect = (doc: UserDocument) => {
    if (isDirty) {
      setPendingAction({ type: 'selectDocument', doc });
    } else {
      selectDocument(doc, true);
      if (isMobile) setOpenMobile(false);
    }
  };

  const handleExampleSelect = (score: ScoreInfo) => {
    if (isDirty) {
      setPendingAction({ type: 'selectExample', example: score });
    } else {
      selectExample(score, true);
      if (isMobile) setOpenMobile(false);
    }
  };

  const handleUnsavedClick = () => {
    if (isMobile) setOpenMobile(false);
  };

  // Build folder tree for examples
  const tree = buildFolderTree(examples);
  const sortedFolders = [...tree.folders.entries()].sort((a, b) =>
    a[0].localeCompare(b[0]),
  );
  const sortedRootFiles = [...tree.files].sort((a, b) =>
    a.name.localeCompare(b.name),
  );

  return (
    <>
      {/* Confirmation dialog for unsaved changes */}
      <Dialog
        open={pendingAction !== null}
        onOpenChange={open => !open && handleCancelDiscard()}
      >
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
              className='px-4 py-2 text-sm font-medium text-gray-700 bg-white border border-gray-300 rounded-md hover:bg-gray-50'
            >
              Cancel
            </button>
            <button
              onClick={handleConfirmDiscard}
              className='px-4 py-2 text-sm font-medium text-white bg-red-600 rounded-md hover:bg-red-700'
            >
              Discard Changes
            </button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <ImportDialog
        open={importDialogOpen}
        onOpenChange={setImportDialogOpen}
        onImportMidi={handleMidiImport}
        onImportMusicXml={handleMusicXmlImport}
        onImportImage={onImportImage}
      />

      <ShadcnSidebar collapsible='icon'>
        <SidebarContent>
          {/* My Documents section - collapsible */}
          <Collapsible open={documentsOpen} onOpenChange={setDocumentsOpen}>
            <SidebarGroup>
              <CollapsibleTrigger asChild>
                <SidebarGroupLabel className='cursor-pointer hover:bg-sidebar-accent rounded-md'>
                  My Documents
                  <ChevronDown
                    className={`ml-auto h-4 w-4 transition-transform ${documentsOpen ? '' : '-rotate-90'}`}
                  />
                </SidebarGroupLabel>
              </CollapsibleTrigger>
              <CollapsibleContent>
                <SidebarGroupContent>
                  <SidebarMenu>
                    {/* Unsaved new document */}
                    {isNewDocument && (
                      <SidebarMenuItem>
                        <SidebarMenuButton
                          isActive={isNewDocument}
                          onClick={handleUnsavedClick}
                        >
                          <FileMusic className='h-4 w-4' />
                          <span className='flex-1 truncate italic'>
                            Untitled
                          </span>
                          {hasUnsavedNewDocument && (
                            <span
                              className='w-2 h-2 rounded-full bg-blue-500'
                              title='Unsaved'
                            />
                          )}
                          {onExportPdf && (
                            <DropdownMenu>
                              <DropdownMenuTrigger asChild>
                                <button
                                  onClick={e => e.stopPropagation()}
                                  className='p-1 hover:bg-sidebar-border rounded transition-opacity'
                                  title='More options'
                                >
                                  <MoreVertical className='h-3 w-3' />
                                </button>
                              </DropdownMenuTrigger>
                              <DropdownMenuContent align='end'>
                                <DropdownMenuItem onClick={onExportPdf}>
                                  <Download className='h-4 w-4' />
                                  <span>Download as PDF</span>
                                </DropdownMenuItem>
                              </DropdownMenuContent>
                            </DropdownMenu>
                          )}
                        </SidebarMenuButton>
                      </SidebarMenuItem>
                    )}
                    {userDocuments.map(doc => (
                      <DocumentItem
                        key={doc.id}
                        document={doc}
                        isSelected={doc.id === currentDocument?.id}
                        onSelect={() => handleDocumentSelect(doc)}
                        onDelete={() => deleteDocument(doc.id)}
                        onExportPdf={onExportPdf}
                      />
                    ))}
                    {userDocuments.length === 0 && !isNewDocument && (
                      <SidebarMenuItem>
                        <SidebarMenuButton onClick={() => newDocument()}>
                          <Plus className='h-4 w-4' />
                          <span>New Document</span>
                        </SidebarMenuButton>
                      </SidebarMenuItem>
                    )}
                    <SidebarMenuItem>
                      <SidebarMenuButton
                        onClick={() => setImportDialogOpen(true)}
                      >
                        <Import className='h-4 w-4' />
                        <span>Import</span>
                      </SidebarMenuButton>
                    </SidebarMenuItem>
                  </SidebarMenu>
                </SidebarGroupContent>
              </CollapsibleContent>
            </SidebarGroup>
          </Collapsible>

          {/* Examples section - collapsible */}
          <Collapsible open={examplesOpen} onOpenChange={setExamplesOpen}>
            <SidebarGroup>
              <CollapsibleTrigger asChild>
                <SidebarGroupLabel className='cursor-pointer hover:bg-sidebar-accent rounded-md'>
                  Examples
                  <ChevronDown
                    className={`ml-auto h-4 w-4 transition-transform ${examplesOpen ? '' : '-rotate-90'}`}
                  />
                </SidebarGroupLabel>
              </CollapsibleTrigger>
              <CollapsibleContent>
                <SidebarGroupContent>
                  <SidebarMenu>
                    {sortedFolders.map(([name, folder]) => (
                      <FolderItem
                        key={name}
                        node={folder}
                        onScoreSelect={handleExampleSelect}
                        selectedScore={selectedExample}
                        expandedFolders={expandedFolders}
                        toggleFolder={toggleFolder}
                        onExportPdf={onExportPdf}
                      />
                    ))}
                    {sortedRootFiles.map(score => (
                      <SidebarMenuItem key={score.name}>
                        <SidebarMenuButton
                          isActive={selectedExample === score.name}
                          onClick={() => handleExampleSelect(score)}
                        >
                          <FileMusic className='h-4 w-4' />
                          <span className='flex-1 truncate'>{score.name}</span>
                          {selectedExample === score.name && onExportPdf && (
                            <DropdownMenu>
                              <DropdownMenuTrigger asChild>
                                <button
                                  onClick={e => e.stopPropagation()}
                                  className='p-1 hover:bg-sidebar-border rounded transition-opacity'
                                  title='More options'
                                >
                                  <MoreVertical className='h-3 w-3' />
                                </button>
                              </DropdownMenuTrigger>
                              <DropdownMenuContent align='end'>
                                <DropdownMenuItem onClick={onExportPdf}>
                                  <Download className='h-4 w-4' />
                                  <span>Download as PDF</span>
                                </DropdownMenuItem>
                              </DropdownMenuContent>
                            </DropdownMenu>
                          )}
                        </SidebarMenuButton>
                      </SidebarMenuItem>
                    ))}
                    {examples.length === 0 && (
                      <p className='text-sm text-muted-foreground px-2 py-2'>
                        No examples found
                      </p>
                    )}
                  </SidebarMenu>
                </SidebarGroupContent>
              </CollapsibleContent>
            </SidebarGroup>
          </Collapsible>
        </SidebarContent>

        {/* Footer with docs link */}
        <SidebarFooter>
          <SidebarMenu>
            <SidebarMenuItem>
              {onOpenDocs ? (
                <SidebarMenuButton onClick={onOpenDocs}>
                  <BookOpen className='h-4 w-4' />
                  <span>Documentation</span>
                </SidebarMenuButton>
              ) : (
                <SidebarMenuButton asChild>
                  <a
                    href='https://docs.gen.band'
                    target='_blank'
                    rel='noopener noreferrer'
                  >
                    <BookOpen className='h-4 w-4' />
                    <span>Documentation</span>
                  </a>
                </SidebarMenuButton>
              )}
            </SidebarMenuItem>
          </SidebarMenu>
        </SidebarFooter>
        <SidebarRail />
      </ShadcnSidebar>
    </>
  );
}
