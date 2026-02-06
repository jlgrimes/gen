// Part tabs for switching between individual parts in multi-part scores

import { cn } from '@/lib/utils';
import type { PartInfo } from '@/features/document/partUtils';

interface PartTabsProps {
  parts: PartInfo[];
  selectedPartIndex: number | null; // null = full score
  onSelectPart: (index: number | null) => void;
}

export function PartTabs({
  parts,
  selectedPartIndex,
  onSelectPart,
}: PartTabsProps) {
  // Don't render for single-part scores
  if (parts.length === 0) return null;

  return (
    <div className="flex gap-1 px-4 py-2 border-b border-border bg-muted/30 overflow-x-auto">
      <button
        className={cn(
          'px-3 py-1 text-sm rounded whitespace-nowrap transition-colors',
          selectedPartIndex === null
            ? 'bg-background shadow-sm'
            : 'hover:bg-background/50',
        )}
        onClick={() => onSelectPart(null)}
      >
        Full Score
      </button>
      {parts.map(part => (
        <button
          key={part.index}
          className={cn(
            'px-3 py-1 text-sm rounded whitespace-nowrap transition-colors',
            selectedPartIndex === part.index
              ? 'bg-background shadow-sm'
              : 'hover:bg-background/50',
          )}
          onClick={() => onSelectPart(part.index)}
        >
          {part.label}
        </button>
      ))}
    </div>
  );
}
