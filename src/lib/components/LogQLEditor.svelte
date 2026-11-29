<script lang="ts">
  import { onMount } from "svelte";
  import { EditorState } from "@codemirror/state";
  import { EditorView, keymap, placeholder } from "@codemirror/view";
  import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
  import { closeBrackets, closeBracketsKeymap } from "@codemirror/autocomplete";
  import { t } from "#lib/i18n/index.svelte.ts";
  import { logqlAutocomplete, logqlHighlight, logqlLanguage, type CompletionSources } from "#lib/logql/language.ts";

  interface Props {
    value: string;
    sources: CompletionSources;
    onRun: () => void;
  }
  let { value = $bindable(), sources, onRun }: Props = $props();

  let host: HTMLDivElement;
  let view: EditorView;

  onMount(() => {
    view = new EditorView({
      parent: host,
      state: EditorState.create({
        doc: value,
        extensions: [
          history(),
          closeBrackets(),
          logqlLanguage,
          logqlHighlight,
          logqlAutocomplete(sources),
          placeholder(t("builder.placeholder")),
          EditorView.lineWrapping,
          keymap.of([
            // Enter runs the query; Shift+Enter inserts a newline. Autocomplete's keymap takes precedence.
            { key: "Enter", run: () => (onRun(), true), shift: (v) => (v.dispatch(v.state.replaceSelection("\n")), true) },
            { key: "Mod-Enter", run: () => (onRun(), true) },
            ...closeBracketsKeymap,
            ...historyKeymap,
            ...defaultKeymap,
          ]),
          EditorView.updateListener.of((u) => {
            if (u.docChanged) value = u.state.doc.toString();
          }),
        ],
      }),
    });
    return () => view.destroy();
  });

  // External changes (builder → code, saved query load).
  $effect(() => {
    if (view && value !== view.state.doc.toString()) {
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: value } });
    }
  });

  export function focus() {
    view?.focus();
  }
</script>

<div class="logql-editor" bind:this={host}></div>

<style>
  .logql-editor {
    flex: 1;
    min-width: 0;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-input);
    font-family: var(--mono);
    font-size: 13px;
  }
  .logql-editor :global(.cm-editor) {
    border-radius: 6px;
  }
  .logql-editor :global(.cm-editor.cm-focused) {
    outline: 2px solid var(--accent);
    outline-offset: -1px;
  }
  .logql-editor :global(.cm-content) {
    padding: 6px 4px;
    font-family: var(--mono);
  }
</style>
