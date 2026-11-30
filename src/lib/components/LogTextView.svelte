<script lang="ts">
  import { onMount } from "svelte";
  import { Compartment, EditorState, RangeSetBuilder, type ChangeSpec, type StateEffect } from "@codemirror/state";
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

  /** One entry's text; multi-line entries (stack traces) span several doc lines. */
  function rowText(row: LogRow, columns: string[]): string {
    const prefix = columns.map((c) => `${c}=${rowValue(row, c)}`).join(" ");
    return row.line
      .split("\n")
      .map((p, i) => (i === 0 ? `${formatNs(row.ns)} ${prefix ? prefix + " " : ""}${p}` : `    ${p}`))
      .join("\n");
  }

  /** Builds the document from per-entry texts, with per-line levels for the decorations. */
  function buildDoc(rows: LogRow[], texts: string[]) {
    const levels: number[] = [];
    // Continuation lines are marked so only an entry's first line gets the dimmed timestamp.
    const firsts: boolean[] = [];
    rows.forEach((row, r) => {
      const level = LEVELS.indexOf(detectLevel(row));
      const n = texts[r].split("\n").length;
      for (let i = 0; i < n; i++) {
        levels.push(level);
        firsts.push(i === 0);
      }
    });
    return { text: texts.join("\n"), levels, firsts };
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

  const levelsConf = new Compartment();

  function createState(rows: LogRow[], texts: string[], wrap: boolean) {
    const { text, levels, firsts } = buildDoc(rows, texts);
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
        levelsConf.of(levelPlugin(levels, firsts)),
        wrap ? EditorView.lineWrapping : [],
      ],
    });
  }

  // What the document was built from, so live updates can patch it instead of rebuilding.
  let built: { rows: LogRow[]; texts: string[]; columns: string[]; wrap: boolean; locale: string } | null = null;

  /**
   * Live update keeps the old row objects and only adds/drops rows at the edges. Replacing just
   * those parts keeps the search panel, the selection and (via CodeMirror's scroll anchoring) the
   * scroll position. Returns false when a full rebuild is needed.
   */
  function patch(view: EditorView, rows: LogRow[], texts: string[]): boolean {
    if (!built || built.columns.join("\0") !== columns.join("\0") || built.wrap !== wrap || built.locale !== i18n.locale)
      return false;
    const old = built.rows;
    const index = new Map(rows.map((r, i) => [r, i]));
    let oldStart = old.findIndex((r) => index.has(r));
    if (oldStart < 0) return false;
    const newStart = index.get(old[oldStart])!;
    let len = 0;
    while (oldStart + len < old.length && old[oldStart + len] === rows[newStart + len]) len++;

    // Character offset of each old entry; entries are separated by "\n".
    const offsets: number[] = [];
    let pos = 0;
    for (const t of built.texts) {
      offsets.push(pos);
      pos += t.length + 1;
    }
    const last = oldStart + len - 1;
    const overlapEnd = offsets[last] + built.texts[last].length;
    const front = texts.slice(0, newStart).map((t) => t + "\n").join("");
    const back = texts.slice(newStart + len).map((t) => "\n" + t).join("");
    const changes: ChangeSpec[] = [
      { from: 0, to: offsets[oldStart], insert: front },
      { from: overlapEnd, to: view.state.doc.length, insert: back },
    ];

    const scroller = view.scrollDOM;
    const atTop = scroller.scrollTop <= 0;
    const atBottom = !atTop && scroller.scrollTop + scroller.clientHeight >= scroller.scrollHeight - 2;
    const { levels, firsts } = buildDoc(rows, texts);
    const docLength = front.length + (overlapEnd - offsets[oldStart]) + back.length;
    const effects: StateEffect<unknown>[] = [levelsConf.reconfigure(levelPlugin(levels, firsts))];
    // At an edge, stay there and show what arrived; otherwise CodeMirror keeps the view anchored.
    if (atTop && newStart > 0) effects.push(EditorView.scrollIntoView(0, { y: "start" }));
    if (atBottom) effects.push(EditorView.scrollIntoView(docLength, { y: "end" }));
    view.dispatch({ changes, effects });
    return true;
  }

  function update(view: EditorView) {
    const same = built && built.columns.join("\0") === columns.join("\0");
    if (same && built!.rows === rows && built!.wrap === wrap && built!.locale === i18n.locale) return;
    // Entry texts only depend on the row and the columns; reuse them for rows still shown.
    const known = same ? new Map(built!.rows.map((r, i) => [r, built!.texts[i]])) : null;
    const texts = rows.map((r) => known?.get(r) ?? rowText(r, columns));
    if (!patch(view, rows, texts)) view.setState(createState(rows, texts, wrap));
    built = { rows, texts, columns: [...columns], wrap, locale: i18n.locale };
  }

  onMount(() => {
    const texts = rows.map((r) => rowText(r, columns));
    view = new EditorView({ parent: host, state: createState(rows, texts, wrap) });
    built = { rows, texts, columns: [...columns], wrap, locale: i18n.locale };
    return () => view?.destroy();
  });

  $effect(() => {
    void [rows, wrap, i18n.locale, ...columns];
    if (view) update(view);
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
