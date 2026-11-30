<script lang="ts">
  import { t } from "#lib/i18n/index.svelte.ts";
  import { PRESETS, describeRange, fromLocalInput, presetLabel, resolveRange, toLocalInput, type TimeRange } from "#lib/time.ts";

  interface Props {
    range: TimeRange;
    onChange: (r: TimeRange) => void;
  }
  let { range, onChange }: Props = $props();

  let open = $state(false);
  let from = $state("");
  let to = $state("");
  let root: HTMLDivElement;

  function toggle() {
    open = !open;
    if (open) {
      const r = resolveRange(range);
      from = toLocalInput(r.from);
      to = toLocalInput(r.to);
    }
  }

  function pick(r: TimeRange) {
    open = false;
    onChange(r);
  }

  function applyAbsolute() {
    const f = fromLocalInput(from);
    const t = fromLocalInput(to);
    if (Number.isFinite(f) && Number.isFinite(t) && f < t) pick({ type: "absolute", from: f, to: t });
  }

  function onWindowClick(e: MouseEvent) {
    if (open && !root.contains(e.target as Node)) open = false;
  }
</script>

<svelte:window onclick={onWindowClick} onkeydown={(e) => e.key === "Escape" && (open = false)} />

<div class="picker" bind:this={root}>
  <button class="trigger" onclick={toggle} title={t("time.title")}>
    <span class="clock">🕑</span>
    {describeRange(range)}
  </button>
  {#if open}
    <div class="popover">
      <div class="presets">
        {#each PRESETS as p}
          <button class:active={range.type === "relative" && range.value === p} onclick={() => pick({ type: "relative", value: p })}
            >{presetLabel(p)}</button
          >
        {/each}
      </div>
      <div class="absolute">
        <strong>{t("time.absolute")}</strong>
        <label>{t("time.from")} <input type="datetime-local" step="1" bind:value={from} /></label>
        <label>{t("time.to")} <input type="datetime-local" step="1" bind:value={to} /></label>
        <button class="primary" onclick={applyAbsolute}>{t("time.apply")}</button>
        <p class="hint">{t("time.hint")}</p>
      </div>
    </div>
  {/if}
</div>

<style>
  .picker {
    position: relative;
  }
  .trigger {
    white-space: nowrap;
  }
  .clock {
    margin-right: 4px;
  }
  .popover {
    position: absolute;
    top: calc(100% + 4px);
    right: 0;
    z-index: 50;
    display: flex;
    gap: 12px;
    padding: 10px;
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: var(--shadow);
  }
  .presets {
    display: flex;
    flex-direction: column;
    min-width: 170px;
  }
  .presets button {
    text-align: left;
    border: none;
    background: none;
    padding: 4px 8px;
  }
  .presets button:hover {
    background: var(--bg-hover);
  }
  .presets button.active {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .absolute {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-left: 12px;
    border-left: 1px solid var(--border);
    min-width: 230px;
  }
  .absolute label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 12px;
    color: var(--text-dim);
  }
  .hint {
    margin: 0;
    font-size: 11px;
    color: var(--text-dim);
  }
</style>
