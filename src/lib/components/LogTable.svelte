<script lang="ts">
  import { tick } from "svelte";
  import { detectLevel, rowValue, type LogRow } from "#lib/fields.ts";
  import { formatNs } from "#lib/time.ts";
  import { t } from "#lib/i18n/index.svelte.ts";

  interface Props {
    rows: LogRow[];
    columns: string[];
    selectedId: number | null;
    highlight: string;
    /** Column widths in px, keyed by column name (`TIME_KEY` for the timestamp). */
    widths: Record<string, number>;
    onSelect: (row: LogRow) => void;
    onRemoveColumn: (name: string) => void;
    onResize: (name: string, width: number) => void;
  }
  let { rows, columns, selectedId, highlight, widths, onSelect, onRemoveColumn, onResize }: Props = $props();

  const ROW_H = 24;
  const OVERSCAN = 20;
  const TIME_KEY = "__time";
  const DEFAULT_W = 160;
  const MIN_W = 50;
  const MAX_FIT_W = 600;
  const MIN_LINE_W = 200;
  const GAP = 12;
  const PADDING = 20;

  let scroller: HTMLDivElement;
  let header: HTMLDivElement;
  let scrollTop = $state(0);
  let height = $state(600);
  let resizing = $state(false);

  const start = $derived(Math.max(0, Math.floor(scrollTop / ROW_H) - OVERSCAN));
  const end = $derived(Math.min(rows.length, Math.ceil((scrollTop + height) / ROW_H) + OVERSCAN));
  const visible = $derived(rows.slice(start, end));

  const width = (key: string) => widths[key] ?? (key === TIME_KEY ? 190 : DEFAULT_W);
  const keys = $derived([TIME_KEY, ...columns]);
  const template = $derived(`${keys.map((k) => `${width(k)}px`).join(" ")} minmax(${MIN_LINE_W}px, 1fr)`);
  // Rows are absolutely positioned, so the spacer must be wide enough for horizontal scrolling.
  const minWidth = $derived(keys.reduce((s, k) => s + width(k) + GAP, PADDING + MIN_LINE_W));

  function startResize(e: PointerEvent, key: string) {
    e.preventDefault();
    const handle = e.currentTarget as HTMLElement;
    const startX = e.clientX;
    const startW = width(key);
    handle.setPointerCapture(e.pointerId);
    resizing = true;
    const move = (ev: PointerEvent) => onResize(key, Math.max(MIN_W, Math.round(startW + ev.clientX - startX)));
    const up = () => {
      resizing = false;
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
      handle.removeEventListener("pointercancel", up);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
    handle.addEventListener("pointercancel", up);
  }

  let measureCtx: CanvasRenderingContext2D | null = null;

  /** Fits a column to its widest value among the first 1000 rows (or its header). */
  function autoFit(key: string) {
    measureCtx ??= document.createElement("canvas").getContext("2d");
    if (!measureCtx) return;
    const style = getComputedStyle(scroller);
    measureCtx.font = `${style.fontSize} ${style.fontFamily}`;
    const texts = key === TIME_KEY ? [formatNs(rows[0]?.ns ?? "0")] : rows.slice(0, 1000).map((r) => rowValue(r, key));
    // Header uses the sans font and a remove button; approximate with mono + slack.
    let max = measureCtx.measureText(key).width + 24;
    for (const t of texts) max = Math.max(max, measureCtx.measureText(t).width);
    onResize(key, Math.min(MAX_FIT_W, Math.max(MIN_W, Math.ceil(max) + 6)));
  }

  function onScroll() {
    scrollTop = scroller.scrollTop;
    header.scrollLeft = scroller.scrollLeft;
  }

  /** Splits text into plain/highlighted parts for the client-side search. */
  function parts(text: string): { t: string; hit: boolean }[] {
    if (!highlight) return [{ t: text, hit: false }];
    const out: { t: string; hit: boolean }[] = [];
    const lower = text.toLowerCase();
    const needle = highlight.toLowerCase();
    let i = 0;
    for (let j = lower.indexOf(needle); j >= 0; j = lower.indexOf(needle, i)) {
      if (j > i) out.push({ t: text.slice(i, j), hit: false });
      out.push({ t: text.slice(j, j + needle.length), hit: true });
      i = j + needle.length;
    }
    if (i < text.length) out.push({ t: text.slice(i), hit: false });
    return out;
  }

  // Keep the selected row in view when navigating with the keyboard.
  function onKey(e: KeyboardEvent) {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const idx = rows.findIndex((r) => r.id === selectedId);
    const next = rows[Math.min(rows.length - 1, Math.max(0, idx + (e.key === "ArrowDown" ? 1 : -1)))];
    if (!next) return;
    onSelect(next);
    const pos = rows.indexOf(next) * ROW_H;
    if (pos < scroller.scrollTop) scroller.scrollTop = pos;
    else if (pos + ROW_H > scroller.scrollTop + height) scroller.scrollTop = pos + ROW_H - height;
  }

  // Live update adds rows at one edge and drops them at the other. Keep the rows in view where they
  // are, unless the view sits at an edge: then it stays there and shows the new rows.
  // Only applies when the old rows reappear (same objects); a new query starts at the top as before.
  let prevRows: LogRow[] = [];
  $effect.pre(() => {
    const next = rows;
    const old = prevRows;
    prevRows = next;
    if (!scroller || !old.length || next === old) return;
    const top = scroller.scrollTop;
    const atBottom = top > 0 && top + scroller.clientHeight >= scroller.scrollHeight - 2;
    let target: number | null = null;
    if (atBottom && next.includes(old[old.length - 1])) target = next.length * ROW_H;
    else if (top > 0) {
      const anchor = old[Math.floor(top / ROW_H)];
      const idx = anchor ? next.indexOf(anchor) : -1;
      if (idx >= 0) target = idx * ROW_H + (top % ROW_H);
    }
    if (target != null) {
      const y = target;
      tick().then(() => {
        scroller.scrollTop = y;
        scrollTop = scroller.scrollTop;
      });
    }
  });

  export function scrollToTop() {
    if (scroller) scroller.scrollTop = 0;
  }
</script>

{#snippet handle(key: string)}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="resize"
    title={t("table.resize")}
    onpointerdown={(e) => startResize(e, key)}
    ondblclick={() => autoFit(key)}
  ></div>
{/snippet}

<div class="table" class:resizing>
  <div class="header-wrap" bind:this={header}>
    <div class="header" style:grid-template-columns={template} style:min-width="{minWidth}px">
      <div class="col">
        <span>{t("table.time")}</span>
        {@render handle(TIME_KEY)}
      </div>
      {#each columns as c (c)}
        <div class="col">
          <span title={c}>{c}</span>
          <button class="icon" title={t("table.removeColumn")} onclick={() => onRemoveColumn(c)}>×</button>
          {@render handle(c)}
        </div>
      {/each}
      <div>{t("table.line")}</div>
    </div>
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div
    class="scroller"
    tabindex="0"
    role="grid"
    bind:this={scroller}
    bind:clientHeight={height}
    onscroll={onScroll}
    onkeydown={onKey}
  >
    <div class="spacer" style:height="{rows.length * ROW_H}px" style:min-width="{minWidth}px">
      {#each visible as row, i (row.id)}
        {@const level = detectLevel(row)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
          class="row lvl-{level ?? 'none'}"
          class:selected={row.id === selectedId}
          class:odd={(start + i) % 2 === 1}
          style:top="{(start + i) * ROW_H}px"
          style:grid-template-columns={template}
          role="row"
          tabindex="-1"
          onclick={() => onSelect(row)}
        >
          <div class="ts">{formatNs(row.ns)}</div>
          {#each columns as c}
            {@const v = rowValue(row, c)}
            <div class="cell" title={v}>
              {#each parts(v) as p}{#if p.hit}<mark>{p.t}</mark>{:else}{p.t}{/if}{/each}
            </div>
          {/each}
          <div class="cell line">
            {#each parts(row.line.length > 2000 ? row.line.slice(0, 2000) : row.line) as p}{#if p.hit}<mark>{p.t}</mark>{:else}{p.t}{/if}{/each}
          </div>
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .table {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    font-family: var(--mono);
    font-size: 12px;
  }
  .table.resizing {
    cursor: col-resize;
    user-select: none;
  }
  .header-wrap {
    overflow: hidden;
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }
  .header {
    display: grid;
    gap: 0 12px;
    padding: 4px 8px 4px 12px;
    font-family: var(--sans);
    font-weight: 600;
    color: var(--text-dim);
    font-size: 12px;
  }
  .header .col {
    position: relative;
    display: flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
  }
  .resize {
    position: absolute;
    top: -4px;
    bottom: -4px;
    right: -9px;
    width: 6px;
    cursor: col-resize;
    border-radius: 2px;
    touch-action: none;
  }
  .resize:hover,
  .resizing .resize:active {
    background: var(--accent);
  }
  .header .col span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .scroller {
    flex: 1;
    overflow: auto;
    outline: none;
  }
  .spacer {
    position: relative;
  }
  .row {
    position: absolute;
    left: 0;
    right: 0;
    height: 24px;
    display: grid;
    gap: 0 12px;
    align-items: center;
    padding: 0 8px 0 9px;
    border-left: 3px solid transparent;
    cursor: default;
    white-space: nowrap;
  }
  .row.odd {
    background: var(--bg-stripe);
  }
  .row:hover {
    background: var(--bg-hover);
  }
  .row.selected {
    background: var(--accent-soft);
  }
  .row.lvl-error {
    border-left-color: var(--lvl-error);
  }
  .row.lvl-warn {
    border-left-color: var(--lvl-warn);
  }
  .row.lvl-info {
    border-left-color: var(--lvl-info);
  }
  .row.lvl-debug,
  .row.lvl-trace {
    border-left-color: var(--lvl-debug);
  }
  .ts {
    color: var(--text-dim);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cell {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  mark {
    background: var(--mark);
    color: inherit;
    border-radius: 2px;
  }
</style>
