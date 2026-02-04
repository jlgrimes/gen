# Sheet Music Feature

Manages OSMD (OpenSheetMusicDisplay) rendering and compilation.

## Files

- `useOSMD.ts` - Hook that manages OSMD instance, compilation, and rendering
- `types.ts` - CompileResult, CompileError types
- `index.ts` - Public exports

## Hook: useOSMD

Returns:
- `osmd` - OSMD instance (or null)
- `isCompiling` - Compilation in progress
- `error` - Compile error (or null)
- `renderCount` - Increments on each render (for highlight sync)

## Key Features

- **Debounced compilation**: 150ms debounce on source/settings changes
- **Auto-zoom**: Separate effect for zoom changes (no recompile)
- **Error tracking**: Captures compile errors with line/column info

## Dependencies

- **Uses**: `useDocumentStore` (for genSource)
- **Uses**: `useInstrumentStore` (for transposition settings)
- **Uses**: `CompilerAdapter` (passed as parameter)
- **Used by**: GenApp (for rendering), playback feature (for highlight sync)
