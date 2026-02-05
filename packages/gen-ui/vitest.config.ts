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
        // shadcn/radix UI wrappers (no custom logic)
        '**/components/ui/**',
        // Barrel exports (re-exports only)
        '**/features/*/index.ts',
      ],
    },
  },
});
