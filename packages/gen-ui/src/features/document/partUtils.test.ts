import { describe, it, expect } from 'vitest';
import { getPartsFromSource, extractPartSource } from './partUtils';

describe('getPartsFromSource', () => {
  it('should return empty array for single-part scores', () => {
    const source = `C D E F
G A B ^C
---
title: Test
---`;
    expect(getPartsFromSource(source)).toEqual([]);
  });

  it('should parse parts from multi-part score', () => {
    const source = `@part:trumpet C D E F
@part:trumpet G A B ^C
@part:trombone _C _D _E _F

^C D E F
^G A B ^C
_G _A _B _C
---
title: Test
---`;
    const parts = getPartsFromSource(source);
    expect(parts).toEqual([
      { index: 0, instrument: 'trumpet', label: 'Trumpet 1' },
      { index: 1, instrument: 'trumpet', label: 'Trumpet 2' },
      { index: 2, instrument: 'trombone', label: 'Trombone' },
    ]);
  });

  it('should handle single instance of instrument without number', () => {
    const source = `@part:trumpet C D E F
@part:trombone G A B ^C
@part:tuba _C _D _E _F`;
    const parts = getPartsFromSource(source);
    expect(parts).toEqual([
      { index: 0, instrument: 'trumpet', label: 'Trumpet' },
      { index: 1, instrument: 'trombone', label: 'Trombone' },
      { index: 2, instrument: 'tuba', label: 'Tuba' },
    ]);
  });

  it('should handle hyphenated instrument names', () => {
    const source = `@part:bass-clarinet C D E F
@part:french-horn G A B ^C`;
    const parts = getPartsFromSource(source);
    expect(parts).toEqual([
      { index: 0, instrument: 'bass-clarinet', label: 'Bass-clarinet' },
      { index: 1, instrument: 'french-horn', label: 'French-horn' },
    ]);
  });
});

describe('extractPartSource', () => {
  it('should extract first part from simple multi-part score', () => {
    const source = `@part:trumpet Fo
@part:trombone _Fo

^Co
_Go
---
title: Test
---`;
    const result = extractPartSource(source, 0);
    expect(result).toBe(`Fo

^Co
---
title: Test
---`);
  });

  it('should extract second part from simple multi-part score', () => {
    const source = `@part:trumpet Fo
@part:trombone _Fo

^Co
_Go
---
title: Test
---`;
    const result = extractPartSource(source, 1);
    expect(result).toBe(`_Fo

_Go
---
title: Test
---`);
  });

  it('should handle && voice continuation lines', () => {
    const source = `@part:horn Cp Cp
@part:horn Ep Ep

G/ G/ G/ G/ G/ G/ G/ G/
&& A/ A/ A/ A/ A/ A/ A/ A/
B/ B/ B/ B/ B/ B/ B/ B/
&& C/ C/ C/ C/ C/ C/ C/ C/
---
title: Test
---`;
    // Extract horn 1 (index 0) - should get the G line + its && continuation
    const result0 = extractPartSource(source, 0);
    expect(result0).toBe(`Cp Cp

G/ G/ G/ G/ G/ G/ G/ G/
&& A/ A/ A/ A/ A/ A/ A/ A/
---
title: Test
---`);

    // Extract horn 2 (index 1) - should get the B line + its && continuation
    const result1 = extractPartSource(source, 1);
    expect(result1).toBe(`Ep Ep

B/ B/ B/ B/ B/ B/ B/ B/
&& C/ C/ C/ C/ C/ C/ C/ C/
---
title: Test
---`);
  });

  it('should handle multiple && lines for same part', () => {
    const source = `@part:piano:treble Co
@part:piano:bass _Co

Ep Ep
&& Gp Gp
&& ^Cp ^Cp
_Gp _Gp
&& __Cp __Cp
---
title: Test
---`;
    // Extract treble (index 0) - should get main line + both && continuations
    const result = extractPartSource(source, 0);
    expect(result).toBe(`Co

Ep Ep
&& Gp Gp
&& ^Cp ^Cp
---
title: Test
---`);
  });

  it('should handle measures without && lines mixed with measures that have them', () => {
    const source = `@part:trumpet Fo
@part:trombone _Fo

^Co
_Go

Ep Ep
&& Gp Gp
_Bp _Bp

Do
_Ao
---
title: Test
---`;
    const result = extractPartSource(source, 0);
    expect(result).toBe(`Fo

^Co

Ep Ep
&& Gp Gp

Do
---
title: Test
---`);
  });

  it('should preserve metadata at end', () => {
    const source = `@part:trumpet Fo
@part:trombone _Fo

^Co
_Go
---
title: My Song
composer: Test
time-signature: 4/4
key-signature: G
---`;
    const result = extractPartSource(source, 0);
    expect(result).toContain('title: My Song');
    expect(result).toContain('composer: Test');
    expect(result).toContain('time-signature: 4/4');
    expect(result).toContain('key-signature: G');
  });

  it('should handle score without metadata', () => {
    const source = `@part:trumpet Fo
@part:trombone _Fo

^Co
_Go`;
    const result = extractPartSource(source, 0);
    expect(result).toBe(`Fo

^Co`);
  });
});
