import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';

export default defineConfig({
  plugins: [react()],
  test: {
    globals: true,
    environment: 'jsdom',
    setupFiles: ['./src/test/setup.ts'],
    environmentOptions: {
      jsdom: {
        resources: 'usable',
      },
    },
    coverage: {
      provider: 'v8',
      reporter: ['text', 'text-summary', 'html', 'lcov'],
      reportsDirectory: '../../coverage/typescript',
      exclude: [
        '**/node_modules/**',
        '**/test/**',
        '**/*.test.{ts,tsx}',
        '**/types/**',
        '**/*.d.ts',
        // UI component wrappers (thin shadcn/radix wrappers with no custom logic)
        '**/components/ui/**',
        // Entry points and app shells
        '**/index.ts',
        '**/index.tsx',
        '**/GenApp.tsx',
        // Barrel exports (re-exports only)
        '**/features/*/index.ts',
        // Browser-specific hooks that require real DOM/resize observers
        '**/hooks/useBreakpoint.ts',
        '**/hooks/useContainerWidth.ts',
        '**/hooks/useIsMobile.ts',
        '**/hooks/use-mobile.ts',
      ],
    },
  },
});
