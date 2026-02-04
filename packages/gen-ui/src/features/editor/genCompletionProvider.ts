import * as monaco from 'monaco-editor';

export function registerGenCompletionProvider(monacoInstance: typeof monaco) {
  monacoInstance.languages.registerCompletionItemProvider('gen', {
    triggerCharacters: ['\\', '@'],

    provideCompletionItems(model, position) {
      const lineContent = model.getLineContent(position.lineNumber);
      const charBefore = lineContent[position.column - 2];

      const range = {
        startLineNumber: position.lineNumber,
        endLineNumber: position.lineNumber,
        startColumn: position.column,
        endColumn: position.column,
      };

      if (charBefore === '\\') {
        return { suggestions: getDynamicsSuggestions(range) };
      } else if (charBefore === '@') {
        return { suggestions: getAnnotationSuggestions(range) };
      }

      return { suggestions: [] };
    },
  });
}

function getDynamicsSuggestions(range: monaco.IRange): monaco.languages.CompletionItem[] {
  const dynamics = [
    { label: 'ppp', detail: 'pianississimo' },
    { label: 'pp', detail: 'pianissimo' },
    { label: 'p', detail: 'piano' },
    { label: 'mp', detail: 'mezzo-piano' },
    { label: 'mf', detail: 'mezzo-forte' },
    { label: 'f', detail: 'forte' },
    { label: 'ff', detail: 'fortissimo' },
    { label: 'fff', detail: 'fortississimo' },
  ];

  return dynamics.map((d) => ({
    label: d.label,
    kind: monaco.languages.CompletionItemKind.Keyword,
    insertText: d.label,
    detail: d.detail,
    range,
  }));
}

function getAnnotationSuggestions(range: monaco.IRange): monaco.languages.CompletionItem[] {
  const annotations = [
    { label: 'key:', detail: 'Change key signature (e.g., @key:G)' },
    { label: 'tempo:', detail: 'Change tempo (e.g., @tempo:120)' },
    { label: 'time:', detail: 'Change time signature (e.g., @time:3/4)' },
    { label: 'part:', detail: 'Define instrument part (e.g., @part:trumpet)' },
  ];

  return annotations.map((a) => ({
    label: a.label,
    kind: monaco.languages.CompletionItemKind.Keyword,
    insertText: a.label,
    detail: a.detail,
    range,
  }));
}
