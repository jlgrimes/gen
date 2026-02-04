import { expect, afterEach, beforeAll } from 'vitest';
import { cleanup } from '@testing-library/react';
import * as matchers from '@testing-library/jest-dom/matchers';

expect.extend(matchers);

// Mock canvas for OSMD - use basic mock
beforeAll(() => {
  global.HTMLCanvasElement.prototype.getContext = function() {
    return {} as any;
  };
});

afterEach(() => {
  cleanup();
});
