// Part selector for switching between individual parts in multi-part scores

import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select';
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

  // Convert index to string for Select (null = "full")
  const value = selectedPartIndex === null ? 'full' : String(selectedPartIndex);

  return (
    <div className="px-4 py-2 border-b border-border bg-muted/30 shrink-0">
      <Select
        value={value}
        onValueChange={(v) => onSelectPart(v === 'full' ? null : Number(v))}
      >
        <SelectTrigger className="w-[200px]">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="full">Full Score</SelectItem>
          {parts.map((part) => (
            <SelectItem key={part.index} value={String(part.index)}>
              {part.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
}
