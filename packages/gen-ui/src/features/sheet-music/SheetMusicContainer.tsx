// SheetMusicContainer - wrapper component with loading overlay for sheet music rendering

import { forwardRef } from 'react';
import { Loader2 } from 'lucide-react';

interface SheetMusicContainerProps {
  isLoading: boolean;
  scrollRef: React.RefObject<HTMLDivElement>;
}

export const SheetMusicContainer = forwardRef<
  HTMLDivElement,
  SheetMusicContainerProps
>(({ isLoading, scrollRef }, ref) => {
  return (
    <div ref={scrollRef} className='flex-1 overflow-auto p-4 relative'>
      {/* Loading overlay */}
      {isLoading && (
        <div className='absolute inset-0 bg-white/80 flex items-center justify-center z-10'>
          <div className='flex flex-col items-center gap-3'>
            <Loader2 className='h-8 w-8 animate-spin text-gray-500' />
          </div>
        </div>
      )}
      {/* Sheet music container */}
      <div ref={ref} className='w-full' />
    </div>
  );
});

SheetMusicContainer.displayName = 'SheetMusicContainer';
