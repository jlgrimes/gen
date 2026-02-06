// Part selector for switching between individual parts in multi-part scores

import { NativeSelect } from '@/components/ui/native-select';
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

  // Convert index to string for select (null = "full")
  const value = selectedPartIndex === null ? 'full' : String(selectedPartIndex);

  return (
    <div className="px-4 py-2 border-b border-border bg-muted/30 shrink-0">
      <NativeSelect
        value={value}
        onChange={(e) => onSelectPart(e.target.value === 'full' ? null : Number(e.target.value))}
      >
        <option value="full">Full Score</option>
        {parts.map((part) => (
          <option key={part.index} value={String(part.index)}>
            {part.label}
          </option>
        ))}
      </NativeSelect>
    </div>
  );
}
