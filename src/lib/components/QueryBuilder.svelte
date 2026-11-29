<script lang="ts">
  import {
    FIELD_OPS,
    LINE_FILTER_OPS,
    MATCHER_OPS,
    toLogQL,
    type BuilderModel,
    type ParserKind,
  } from "#lib/logql/builder.ts";
  import { t, type MessageKey } from "#lib/i18n/index.svelte.ts";

  interface Props {
    model: BuilderModel;
    labels: string[];
    fields: string[];
    loadValues: (label: string) => Promise<string[]>;
    onRun: () => void;
  }
  let { model = $bindable(), labels, fields, loadValues, onRun }: Props = $props();

  let values = $state<Record<string, string[]>>({});

  async function ensureValues(label: string) {
    if (!label || values[label]) return;
    try {
      values[label] = await loadValues(label);
    } catch {
      values[label] = [];
    }
  }

  const PARSERS: { value: ParserKind; label: () => string }[] = [
    { value: "none", label: () => t("builder.parserNone") },
    { value: "json", label: () => "JSON" },
    { value: "logfmt", label: () => "logfmt" },
  ];

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && (e.target as HTMLElement).tagName === "INPUT") onRun();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="builder" onkeydown={onKey}>
  <datalist id="qb-labels">
    {#each labels as l}<option value={l}></option>{/each}
  </datalist>
  <datalist id="qb-fields">
    {#each fields as f}<option value={f}></option>{/each}
  </datalist>

  <div class="row">
    <span class="title" title={t("builder.sourceTitle")}>{t("builder.source")}</span>
    <div class="items">
      {#each model.selectors as m, i}
        <div class="chip">
          <input class="label" list="qb-labels" placeholder={t("builder.label")} bind:value={m.label} onchange={() => ensureValues(m.label)} />
          <select bind:value={m.op}>
            {#each MATCHER_OPS as op}<option value={op}>{op}</option>{/each}
          </select>
          <input
            class="value"
            list={`qb-values-${i}`}
            placeholder={t("builder.value")}
            bind:value={m.value}
            onfocus={() => ensureValues(m.label)}
          />
          <datalist id={`qb-values-${i}`}>
            {#each values[m.label] ?? [] as v}<option value={v}></option>{/each}
          </datalist>
          <button class="icon" title={t("builder.remove")} onclick={() => model.selectors.splice(i, 1)}>×</button>
        </div>
      {/each}
      <button class="add" onclick={() => model.selectors.push({ label: "", op: "=", value: "" })}>{t("builder.addLabel")}</button>
    </div>
  </div>

  <div class="row">
    <span class="title" title={t("builder.textTitle")}>{t("builder.text")}</span>
    <div class="items">
      {#each model.lineFilters as f, i}
        <div class="chip">
          <select bind:value={f.op}>
            {#each LINE_FILTER_OPS as op}<option value={op}>{t(`builder.op.${op}` as MessageKey)}</option>{/each}
          </select>
          <input class="value wide" placeholder={t("builder.searchText")} bind:value={f.value} />
          <button class="icon" title={t("builder.remove")} onclick={() => model.lineFilters.splice(i, 1)}>×</button>
        </div>
      {/each}
      <button class="add" onclick={() => model.lineFilters.push({ op: "|=", value: "" })}>{t("builder.addText")}</button>
    </div>
  </div>

  <div class="row">
    <span class="title" title={t("builder.parserTitle")}>{t("builder.parser")}</span>
    <div class="items">
      <div class="segmented">
        {#each PARSERS as p}
          <button class:active={model.parser === p.value} onclick={() => (model.parser = p.value)}>{p.label()}</button>
        {/each}
      </div>
      {#each model.fieldFilters as f, i}
        <div class="chip">
          <input class="label" list="qb-fields" placeholder={t("builder.field")} bind:value={f.field} />
          <select bind:value={f.op}>
            {#each FIELD_OPS as op}<option value={op}>{op}</option>{/each}
          </select>
          <input class="value" placeholder={t("builder.value")} bind:value={f.value} />
          <button class="icon" title={t("builder.remove")} onclick={() => model.fieldFilters.splice(i, 1)}>×</button>
        </div>
      {/each}
      <button class="add" onclick={() => model.fieldFilters.push({ field: "", op: "=", value: "" })}>{t("builder.addField")}</button>
    </div>
  </div>

  <code class="preview" title={t("builder.preview")}>{toLogQL(model)}</code>
</div>

<style>
  .builder {
    display: flex;
    flex-direction: column;
    gap: 6px;
    flex: 1;
    min-width: 0;
  }
  .row {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .title {
    width: 52px;
    flex-shrink: 0;
    padding-top: 5px;
    color: var(--text-dim);
    font-size: 12px;
    cursor: help;
  }
  .items {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .chip {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 2px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-input);
  }
  .chip input,
  .chip select {
    border: none;
    background: transparent;
    padding: 3px 4px;
  }
  .chip input:focus,
  .chip select:focus {
    outline: 1px solid var(--accent);
    border-radius: 4px;
  }
  input.label {
    width: 110px;
    font-family: var(--mono);
  }
  input.value {
    width: 150px;
    font-family: var(--mono);
  }
  input.value.wide {
    width: 220px;
  }
  .add {
    font-size: 12px;
    color: var(--accent);
    background: none;
    border: 1px dashed var(--border);
  }
  .preview {
    color: var(--text-dim);
    font-size: 12px;
    padding-left: 60px;
    white-space: pre-wrap;
    word-break: break-all;
  }
</style>
