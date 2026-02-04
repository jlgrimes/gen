# Editor Feature

Monaco-based code editor with Gen syntax highlighting.

## Files

- `GenMonacoEditor.tsx` - Monaco editor component with TextMate grammar
- `genCompletionProvider.ts` - IntelliSense completion provider
- `index.ts` - Public exports

## Props

- `value` - Current editor content
- `onChange` - Called when content changes
- `error` - Compile error to show as squiggly underline
- `autoFocus` - Focus editor on mount

## Key Features

- **TextMate grammar**: Full Gen syntax highlighting via onigasm
- **IntelliSense**: Autocomplete for notes, dynamics, metadata
- **Error markers**: Shows compile errors with squiggly underlines
- **Auto-layout**: Resizes with container

## Dependencies

- **Uses**: Monaco Editor, onigasm (TextMate WASM)
- **Used by**: GenApp
