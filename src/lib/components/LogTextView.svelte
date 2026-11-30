<script lang="ts">
  import { onMount } from "svelte";
  import { EditorState, RangeSetBuilder } from "@codemirror/state";
  import {
    Decoration,
    EditorView,
    ViewPlugin,
    keymap,
    lineNumbers,
    drawSelection,
    highlightActiveLine,
    type DecorationSet,
    type ViewUpdate,
  } from "@codemirror/view";
  import { defaultKeymap } from "@codemirror/commands";
  import { highlightSelectionMatches, openSearchPanel, search, searchKeymap } from "@codemirror/search";
  import { detectLevel, rowValue, type Level, type LogRow } from "#lib/fields.ts";
  import { formatNs } from "#lib/time.ts";
  import { i18n } from "#lib/i18n/index.svelte.ts";

  interface Props {
    rows: LogRow[];
    columns: string[];
    wrap: boolean;
  }
  let { rows, columns, wrap }: Props = $props();

  let host: HTMLDivElement;
  let view: EditorView | undefined;

  // CodeMirror defaults are English; only other locales need phrases.
  const PL_PHRASES = {
    Find: "Szukaj",
    next: "następny",
    previous: "poprzedni",
    all: "wszystkie",
    "match case": "wielkość liter",
    regexp: "regex",
    "by word": "całe słowa",
    close: "zamknij",
    "Go to line": "Przejdź do linii",
    go: "idź",
    "current match": "bieżące dopasowanie",
    "on line": "w linii",
  };

  const TS_LEN = formatNs("0").length;
  const LEVELS: (Level | null)[] = [null, "error", "warn", "info", "debug", "trace"];

  /** Builds the document; multi-line entries (stack traces) span several doc lines. */
  function buildDoc(rows: LogRow[], columns: string[]) {
    const lines: string[] = [];
    const levels: number[] = [];
    // Continuation lines are marked so only an entry's first line gets the dimmed timestamp.
    const firsts: boolean[] = [];
    for (const row of rows) {
      const prefix = columns.map((c) => `${c}=${rowValue(row, c)}`).join(" ");
      const level = LEVELS.indexOf(detectLevel(row));
      const parts = row.line.split("\n");
      parts.forEach((p, i) => {
        lines.push(i === 0 ? `${formatNs(row.ns)} ${prefix ? prefix + " " : ""}${p}` : `    ${p}`);
        levels.push(level);
        firsts.push(i === 0);
      });
    }
    return { text: lines.join("\n"), levels, firsts };
  }

  const tsMark = Decoration.mark({ class: "cm-ts" });
  const lineDeco = LEVELS.map((l) => (l ? Decoration.line({ class: `cm-lvl-${l}` }) : null));

  function levelPlugin(levels: number[], firsts: boolean[]) {
    const decorate = (view: EditorView): DecorationSet => {
      const b = new RangeSetBuilder<Decoration>();
      for (const { from, to } of view.visibleRanges) {
        for (let pos = from; pos <= to; ) {
          const line = view.state.doc.lineAt(pos);
          const idx = line.number - 1;
          const deco = lineDeco[levels[idx]];
          if (deco) b.add(line.from, line.from, deco);
          if (firsts[idx] && line.length >= TS_LEN) b.add(line.from, line.from + TS_LEN, tsMark);
          pos = line.to + 1;
        }
      }
      return b.finish();
    };
    return ViewPlugin.fromClass(
      class {
        decorations: DecorationSet;
        constructor(view: EditorView) {
          this.decorations = decorate(view);
        }
        update(u: ViewUpdate) {
          if (u.docChanged || u.viewportChanged) this.decorations = decorate(u.view);
        }
      },
      { decorations: (v) => v.decorations },
    );
  }

  function createState(rows: LogRow[], columns: string[], wrap: boolean) {
    const { text, levels, firsts } = buildDoc(rows, columns);
    return EditorState.create({
      doc: text,
      extensions: [
        EditorState.readOnly.of(true),
        i18n.locale === "pl" ? EditorState.phrases.of(PL_PHRASES) : [],
        EditorView.editable.of(true), // keeps the caret and keyboard navigation in a read-only doc
        lineNumbers(),
        drawSelection(),
        highlightActiveLine(),
        highlightSelectionMatches(),
        search({ top: true }),
        keymap.of([...searchKeymap, ...defaultKeymap]),
        levelPlugin(levels, firsts),
        wrap ? EditorView.lineWrapping : [],
      ],
    });
  }

  onMount(() => {
    view = new EditorView({ parent: host, state: createState(rows, columns, wrap) });
    return () => view?.destroy();
  });

  $effect(() => {
    const state = createState(rows, columns, wrap);
    view?.setState(state);
  });

  export function openSearch() {
    if (!view) return;
    view.focus();
    openSearchPanel(view);
  }
</script>

<div class="text-view" bind:this={host}></div>

<style>
  .text-view {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .text-view :global(.cm-editor) {
    flex: 1;
    min-width: 0;
    font-size: 12px;
  }
  .text-view :global(.cm-editor.cm-focused) {
    outline: none;
  }
  .text-view :global(.cm-scroller) {
    font-family: var(--mono);
    line-height: 1.5;
  }
  .text-view :global(.cm-gutters) {
    background: var(--bg-panel);
    border-right: 1px solid var(--border);
    color: var(--text-dim);
  }
  .text-view :global(.cm-ts) {
    color: var(--text-dim);
  }
  .text-view :global(.cm-lvl-error) {
    background: var(--lvl-error-bg);
    box-shadow: inset 3px 0 var(--lvl-error);
  }
  .text-view :global(.cm-lvl-warn) {
    background: var(--lvl-warn-bg);
    box-shadow: inset 3px 0 var(--lvl-warn);
  }
  .text-view :global(.cm-lvl-debug),
  .text-view :global(.cm-lvl-trace) {
    color: var(--text-dim);
  }
  .text-view :global(.cm-activeLine) {
    background: var(--bg-hover);
  }
  .text-view :global(.cm-searchMatch) {
    background: var(--mark);
  }
  .text-view :global(.cm-searchMatch-selected) {
    background: var(--mark-strong);
  }
  .text-view :global(.cm-panels) {
    background: var(--bg-panel);
    color: var(--text);
    border-color: var(--border);
  }
  .text-view :global(.cm-panel.cm-search) {
    font-family: var(--sans);
    font-size: 12px;
  }
  .text-view :global(.cm-panel.cm-search input),
  .text-view :global(.cm-panel.cm-search button) {
    font-size: 12px;
  }
</style>
