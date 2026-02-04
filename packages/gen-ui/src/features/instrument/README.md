# Instrument Feature

Manages instrument presets, transposition, octave shift, and clef settings.

## Files

- `store.ts` - Zustand store for instrument state
- `constants.ts` - Instrument presets, transpose options, key mappings
- `utils.ts` - Key signature calculations, mod point parsing
- `InstrumentToolbar.tsx` - UI for instrument selection and settings
- `types.ts` - Clef, InstrumentPreset types
- `index.ts` - Public exports

## State

- `instrumentIndex` - Index into INSTRUMENT_PRESETS (or CUSTOM_PRESET_INDEX)
- `transposeIndex` - Index into TRANSPOSE_OPTIONS (C, Bb, Eb, F)
- `octaveShift` - Octave shift (-2 to +2)
- `clef` - Current clef (treble, bass, alto, tenor, tab)
- `additionalTranspose` - Extra semitones (-12 to +12)
- `zoom` - Sheet music zoom level

## Derived Selectors

- `useCurrentInstrumentGroup()` - Get 'eb' | 'bb' | undefined
- `useCurrentPreset()` - Get full preset object or null
- `useTransposeKey()` - Get 'C' | 'Bb' | 'Eb' | 'F'
- `useIsCustomPreset()` - Check if using custom settings

## Dependencies

- **Uses**: None (standalone)
- **Used by**: sheet-music, playback, editor features
