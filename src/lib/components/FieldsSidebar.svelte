<script lang="ts">
  import type { FieldStat } from "#lib/fields.ts";
  import { t, tn, formatNumber } from "#lib/i18n/index.svelte.ts";

  interface Props {
    stats: FieldStat[];
    sampled: number;
    columns: string[];
    onFilter: (name: string, value: string, negate: boolean, isStreamLabel: boolean) => void;
    onToggleColumn: (name: string) => void;
  }
  let { stats, sampled, columns, onFilter, onToggleColumn }: Props = $props();

  let expanded = $state<string | null>(null);
  let filter = $state("");

  const shown = $derived(stats.filter((s) => s.name.toLowerCase().includes(filter.toLowerCase())));
</script>

<div class="fields">
  <input class="search" placeholder={t("fields.search")} bind:value={filter} />
  {#if !stats.length}
    <p class="empty">{t("fields.empty")}</p>
  {/if}
  {#each shown as s (s.name)}
    <div class="field">
      <div class="name-row">
        <button class="name" onclick={() => (expanded = expanded === s.name ? null : s.name)}>
          <span class="kind" title={s.source === "label" ? t("fields.label") : t("fields.field")}
            >{s.source === "label" ? "L" : "f"}</span
          >
          <span class="n" title={s.name}>{s.name}</span>
          <span class="count">{s.distinct}</span>
        </button>
        <button class="icon" class:on={columns.includes(s.name)} title={t("filter.toggleColumn")} onclick={() => onToggleColumn(s.name)}
          >▦</button
        >
      </div>
      {#if expanded === s.name}
        <ul class="values">
          {#each s.top as [v, n]}
            <li>
              <div class="bar" style:width="{(n / sampled) * 100}%"></div>
              <span class="v" title={v}>{v === "" ? t("fields.emptyValue") : v}</span>
              <span class="pct">{Math.round((n / sampled) * 100)}%</span>
              <button class="icon" title={t("filter.include")} onclick={() => onFilter(s.name, v, false, s.source === "label")}>⊕</button>
              <button class="icon" title={t("filter.exclude")} onclick={() => onFilter(s.name, v, true, s.source === "label")}>⊖</button>
            </li>
          {/each}
        </ul>
        <p class="note">{t("fields.sample", { lines: tn("lines", sampled), count: formatNumber(s.count) })}</p>
      {/if}
    </div>
  {/each}
</div>

<style>
  .fields {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .search {
    margin-bottom: 6px;
  }
  .empty,
  .note {
    color: var(--text-dim);
    font-size: 11px;
    margin: 4px 0;
  }
  .name-row {
    display: flex;
    align-items: center;
  }
  .name {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    border: none;
    background: none;
    padding: 3px 4px;
    text-align: left;
  }
  .name:hover {
    background: var(--bg-hover);
  }
  .kind {
    font-size: 10px;
    width: 14px;
    height: 14px;
    line-height: 14px;
    text-align: center;
    border-radius: 3px;
    background: var(--bg-hover);
    color: var(--text-dim);
    flex-shrink: 0;
  }
  .n {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--mono);
    font-size: 12px;
  }
  .count {
    font-size: 11px;
    color: var(--text-dim);
  }
  .icon.on {
    color: var(--accent);
  }
  .values {
    list-style: none;
    margin: 2px 0 0 20px;
    padding: 0;
  }
  .values li {
    position: relative;
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    padding: 1px 2px;
  }
  .bar {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    background: var(--accent-soft);
    z-index: -1;
    border-radius: 2px;
  }
  .v {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--mono);
  }
  .pct {
    color: var(--text-dim);
    font-size: 11px;
  }
</style>
