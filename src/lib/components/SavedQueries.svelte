<script lang="ts">
  import type { HistoryItem, Profile, SavedQuery } from "#lib/api.ts";
  import { describeRange } from "#lib/time.ts";
  import { intlLocale, t } from "#lib/i18n/index.svelte.ts";

  interface Props {
    saved: SavedQuery[];
    history: HistoryItem[];
    profiles: Profile[];
    onLoad: (q: SavedQuery) => void;
    onLoadHistory: (h: HistoryItem) => void;
    onDelete: (q: SavedQuery) => void;
    onClearHistory: () => void;
  }
  let { saved, history, profiles, onLoad, onLoadHistory, onDelete, onClearHistory }: Props = $props();

  let confirmId = $state<number | null>(null);
  let confirmClear = $state(false);
  let filter = $state("");

  const profileName = (id: number | null) => profiles.find((p) => p.id === id)?.name;
  const matches = (s: string) => s.toLowerCase().includes(filter.toLowerCase());
  const shownSaved = $derived(saved.filter((q) => matches(q.name) || matches(q.query)));
  const shownHistory = $derived(history.filter((h) => matches(h.query)).slice(0, 50));
</script>

<div class="saved">
  <input placeholder={t("saved.search")} bind:value={filter} />
  <h4>{t("saved.saved")}</h4>
  {#if !saved.length}
    <p class="empty">{t("saved.none")}</p>
  {/if}
  {#each shownSaved as q (q.id)}
    <div class="item">
      <button class="main" onclick={() => onLoad(q)} title={q.query}>
        <span class="name">{q.name}</span>
        <span class="meta">
          {describeRange(q.time_range)}{#if profileName(q.profile_id)} · {profileName(q.profile_id)}{/if}
        </span>
      </button>
      {#if confirmId === q.id}
        <button class="danger small" onclick={() => (onDelete(q), (confirmId = null))}>{t("saved.delete")}</button>
        <button class="small" onclick={() => (confirmId = null)}>{t("app.cancel")}</button>
      {:else}
        <button class="icon" title={t("saved.delete")} onclick={() => (confirmId = q.id)}>×</button>
      {/if}
    </div>
  {/each}

  <div class="heading">
    <h4>{t("saved.history")}</h4>
    {#if history.length}
      {#if confirmClear}
        <button class="danger small" onclick={() => (onClearHistory(), (confirmClear = false))}>{t("saved.clearHistory")}</button>
        <button class="small" onclick={() => (confirmClear = false)}>{t("app.cancel")}</button>
      {:else}
        <button class="small" title={t("saved.clearHistoryHint")} onclick={() => (confirmClear = true)}>{t("saved.clear")}</button>
      {/if}
    {/if}
  </div>
  {#each shownHistory as h}
    <button class="history" onclick={() => onLoadHistory(h)} title={h.query}>
      <code>{h.query}</code>
      <span class="meta">{new Date(h.executed_at * 1000).toLocaleString(intlLocale())}{#if profileName(h.profile_id)} · {profileName(h.profile_id)}{/if}</span>
    </button>
  {/each}
</div>

<style>
  .saved {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .heading {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .heading h4 {
    flex: 1;
  }
  h4 {
    margin: 10px 0 4px;
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-dim);
  }
  .empty {
    font-size: 11px;
    color: var(--text-dim);
    margin: 0;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .main,
  .history {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    border: none;
    background: none;
    padding: 4px 6px;
    text-align: left;
    border-radius: 4px;
  }
  .main:hover,
  .history:hover {
    background: var(--bg-hover);
  }
  .name {
    font-weight: 500;
  }
  .meta {
    font-size: 11px;
    color: var(--text-dim);
  }
  code {
    font-family: var(--mono);
    font-size: 11px;
    width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .small {
    font-size: 11px;
    padding: 2px 6px;
  }
</style>
