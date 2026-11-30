<script lang="ts">
  import { rowFields, type LogRow } from "#lib/fields.ts";
  import { formatNs } from "#lib/time.ts";
  import { t } from "#lib/i18n/index.svelte.ts";

  interface Props {
    row: LogRow;
    columns: string[];
    onFilter: (name: string, value: string, negate: boolean, isStreamLabel: boolean) => void;
    onToggleColumn: (name: string) => void;
    onClose: () => void;
  }
  let { row, columns, onFilter, onToggleColumn, onClose }: Props = $props();

  const fields = $derived(Object.entries(rowFields(row)).filter(([k]) => !(k in row.labels)));
  const pretty = $derived.by(() => {
    const s = row.line.trimStart();
    if (!s.startsWith("{")) return null;
    try {
      return JSON.stringify(JSON.parse(s), null, 2);
    } catch {
      return null;
    }
  });

  let copied = $state(false);
  async function copy() {
    await navigator.clipboard.writeText(row.line);
    copied = true;
    setTimeout(() => (copied = false), 1200);
  }
</script>

{#snippet kv(name: string, value: string, isLabel: boolean)}
  <tr>
    <td class="actions">
      <button class="icon" title={t("filter.include")} onclick={() => onFilter(name, value, false, isLabel)}>⊕</button>
      <button class="icon" title={t("filter.exclude")} onclick={() => onFilter(name, value, true, isLabel)}>⊖</button>
      <button class="icon" class:on={columns.includes(name)} title={t("filter.toggleColumn")} onclick={() => onToggleColumn(name)}>▦</button>
    </td>
    <td class="k">{name}</td>
    <td class="v">{value}</td>
  </tr>
{/snippet}

<aside class="detail">
  <header>
    <strong>{formatNs(row.ns)}</strong>
    <span class="ns" title={t("detail.nanoseconds")}>{row.ns}</span>
    <button class="icon close" title={t("detail.close")} onclick={onClose}>×</button>
  </header>
  <div class="body">
    <section>
      <h4>{t("detail.line")} <button class="link" onclick={copy}>{copied ? t("detail.copied") : t("detail.copy")}</button></h4>
      <pre class="line">{pretty ?? row.line}</pre>
    </section>
    <section>
      <h4>{t("detail.labels")}</h4>
      <table>
        <tbody>
          {#each Object.entries(row.labels) as [k, v]}{@render kv(k, v, true)}{/each}
        </tbody>
      </table>
    </section>
    {#if fields.length}
      <section>
        <h4>{t("detail.fields")}</h4>
        <table>
          <tbody>
            {#each fields as [k, v]}{@render kv(k, v, false)}{/each}
          </tbody>
        </table>
      </section>
    {/if}
  </div>
</aside>

<style>
  .detail {
    width: 420px;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    border-left: 1px solid var(--border);
    background: var(--bg-panel);
    min-height: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--border);
  }
  .ns {
    color: var(--text-dim);
    font-family: var(--mono);
    font-size: 11px;
  }
  .close {
    margin-left: auto;
    font-size: 16px;
  }
  .body {
    overflow: auto;
    padding: 0 10px 10px;
  }
  h4 {
    margin: 12px 0 6px;
    font-size: 12px;
    color: var(--text-dim);
    display: flex;
    justify-content: space-between;
  }
  .line {
    margin: 0;
    padding: 8px;
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: 6px;
    font-family: var(--mono);
    font-size: 12px;
    white-space: pre-wrap;
    word-break: break-all;
    user-select: text;
    max-height: 360px;
    overflow: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }
  td {
    padding: 2px 4px;
    vertical-align: top;
    border-bottom: 1px solid var(--border);
  }
  td.actions {
    white-space: nowrap;
    width: 1%;
  }
  td.actions .icon {
    opacity: 0.5;
  }
  tr:hover td.actions .icon,
  td.actions .icon.on {
    opacity: 1;
  }
  .icon.on {
    color: var(--accent);
  }
  td.k {
    font-family: var(--mono);
    color: var(--text-dim);
    width: 30%;
    word-break: break-all;
  }
  td.v {
    font-family: var(--mono);
    word-break: break-all;
    user-select: text;
  }
</style>
