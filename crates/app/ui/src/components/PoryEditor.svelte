<script>
  import { onMount } from 'svelte';
  import { EditorView, basicSetup } from 'codemirror';
  let { source, disabled, update, select, label } = $props();
  let mount;
  let editor = $state.raw(null);

  const theme = EditorView.theme({
    '&': { background: 'var(--surface)', color: 'var(--text)', minHeight: '240px' },
    '.cm-scroller': { maxHeight: 'min(55vh, 640px)', overflow: 'auto', fontFamily: 'var(--mono)' },
    '.cm-content': { caretColor: 'var(--text)' },
    '.cm-cursor': { borderLeftColor: 'var(--text)' },
    '.cm-gutters': { background: 'var(--surface-2)', color: 'var(--muted)', borderColor: 'var(--border)' },
    '&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection': {
      background: 'var(--surface-3)',
    },
    '.cm-searchMatch, .cm-searchMatch.cm-searchMatch-selected': { background: 'var(--warn-soft)', color: 'var(--warn)' },
    '.cm-activeLine, .cm-activeLineGutter': { background: 'var(--accent-soft)' },
    '&.cm-focused': { outline: '2px solid var(--focus)' },
  });

  onMount(() => {
    const view = new EditorView({
      doc: source,
      parent: mount,
      extensions: [
        basicSetup, theme,
        EditorView.contentAttributes.of({ 'aria-label': label, spellcheck: 'false' }),
        EditorView.updateListener.of(({ docChanged, selectionSet, state }) => {
          if (docChanged) {
            const text = state.doc.toString();
            update(source.includes('\r\n') ? text.replaceAll('\n', '\r\n') : text);
          }
          if (selectionSet || docChanged) {
            const { from, to } = state.selection.main;
            const word = state.wordAt(from);
            select(from === to && word ? state.sliceDoc(word.from, word.to) : state.sliceDoc(from, to));
          }
        }),
      ],
    });
    editor = view;
    return () => view.destroy();
  });

  $effect(() => {
    if (editor) editor.contentDOM.inert = disabled;
  });
</script>

<div class="code-editor" bind:this={mount}></div>

<style>
  .code-editor { border: 1px solid var(--border-strong); border-radius: var(--radius-sm); min-width: 0; }
</style>
