// AppMenubar - Application menubar with File, Edit, View, Help menus

import {
  Menubar,
  MenubarContent,
  MenubarItem,
  MenubarMenu,
  MenubarSeparator,
  MenubarShortcut,
  MenubarTrigger,
  MenubarCheckboxItem,
} from '@/components/ui/menubar';
import {
  FileText,
  Upload,
  FileMusic,
  Save,
  Download,
  Eye,
  BookOpen,
} from 'lucide-react';

export interface AppMenubarProps {
  // File menu
  onNew: () => void;
  onOpen: () => void;
  onImportMidi?: () => void;
  onImportMusicXml?: () => void;
  onSave: () => void;
  onExportPdf: () => void;
  hasMidiImport: boolean;
  hasMusicXmlImport: boolean;

  // View menu
  isEditorVisible: boolean;
  onToggleEditor: () => void;
  showIndividualParts: boolean;
  onToggleIndividualParts: () => void;

  // Help menu
  onOpenDocs?: () => void;

  // Right side content (toolbar controls)
  children?: React.ReactNode;
}

export function AppMenubar({
  onNew,
  onOpen,
  onImportMidi,
  onImportMusicXml,
  onSave,
  onExportPdf,
  hasMidiImport,
  hasMusicXmlImport,
  isEditorVisible,
  onToggleEditor,
  showIndividualParts,
  onToggleIndividualParts,
  onOpenDocs,
  children,
}: AppMenubarProps) {
  return (
    <div className="flex items-center border-b border-border shrink-0">
      <Menubar className="rounded-none border-0 px-2">
      {/* File Menu */}
      <MenubarMenu>
        <MenubarTrigger className="font-medium">File</MenubarTrigger>
        <MenubarContent>
          <MenubarItem onSelect={onNew}>
            <FileText className="mr-2 h-4 w-4" />
            New
            <MenubarShortcut>⌘N</MenubarShortcut>
          </MenubarItem>
          <MenubarItem onSelect={onOpen}>
            <Upload className="mr-2 h-4 w-4" />
            Open...
            <MenubarShortcut>⌘O</MenubarShortcut>
          </MenubarItem>
          {hasMidiImport && onImportMidi && (
            <MenubarItem onSelect={onImportMidi}>
              <FileMusic className="mr-2 h-4 w-4" />
              Import MIDI...
            </MenubarItem>
          )}
          {hasMusicXmlImport && onImportMusicXml && (
            <MenubarItem onSelect={onImportMusicXml}>
              <FileMusic className="mr-2 h-4 w-4" />
              Import MusicXML...
            </MenubarItem>
          )}
          <MenubarSeparator />
          <MenubarItem onSelect={onSave}>
            <Save className="mr-2 h-4 w-4" />
            Save
            <MenubarShortcut>⌘S</MenubarShortcut>
          </MenubarItem>
          <MenubarItem onSelect={onExportPdf}>
            <Download className="mr-2 h-4 w-4" />
            Export as PDF...
          </MenubarItem>
        </MenubarContent>
      </MenubarMenu>

      {/* Edit Menu (placeholder for future) */}
      <MenubarMenu>
        <MenubarTrigger className="font-medium">Edit</MenubarTrigger>
        <MenubarContent>
          <MenubarItem disabled>
            Undo
            <MenubarShortcut>⌘Z</MenubarShortcut>
          </MenubarItem>
          <MenubarItem disabled>
            Redo
            <MenubarShortcut>⇧⌘Z</MenubarShortcut>
          </MenubarItem>
        </MenubarContent>
      </MenubarMenu>

      {/* View Menu */}
      <MenubarMenu>
        <MenubarTrigger className="font-medium">View</MenubarTrigger>
        <MenubarContent>
          <MenubarCheckboxItem
            checked={isEditorVisible}
            onCheckedChange={onToggleEditor}
          >
            <Eye className="mr-2 h-4 w-4" />
            Show Editor
          </MenubarCheckboxItem>
          <MenubarCheckboxItem
            checked={showIndividualParts}
            onCheckedChange={onToggleIndividualParts}
          >
            <Eye className="mr-2 h-4 w-4" />
            Individual Parts
          </MenubarCheckboxItem>
        </MenubarContent>
      </MenubarMenu>

      {/* Help Menu */}
      <MenubarMenu>
        <MenubarTrigger className="font-medium">Help</MenubarTrigger>
        <MenubarContent>
          {onOpenDocs ? (
            <MenubarItem onSelect={onOpenDocs}>
              <BookOpen className="mr-2 h-4 w-4" />
              Documentation
            </MenubarItem>
          ) : (
            <MenubarItem asChild>
              <a
                href="https://docs.gen.band"
                target="_blank"
                rel="noopener noreferrer"
                className="flex items-center"
              >
                <BookOpen className="mr-2 h-4 w-4" />
                Documentation
              </a>
            </MenubarItem>
          )}
        </MenubarContent>
      </MenubarMenu>
    </Menubar>

      {/* Right side controls */}
      {children && (
        <div className="flex-1 flex items-center justify-end gap-4 px-4">
          {children}
        </div>
      )}
    </div>
  );
}
