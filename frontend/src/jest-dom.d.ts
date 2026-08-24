// Registers jest-dom matcher types for the whole `src` compilation.
// The runtime setup lives in src/test/setup.tsx, which is excluded from
// tsconfig, so the module augmentation must be imported from here.
import '@testing-library/jest-dom/vitest';
