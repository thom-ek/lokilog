<script lang="ts">
  import { LOCALES, i18n, setLocalePreference, t, type LocalePreference } from "#lib/i18n/index.svelte.ts";

  interface Props {
    onOpenConnections: () => void;
    onClose: () => void;
  }
  let { onOpenConnections, onClose }: Props = $props();

  const systemName = $derived(LOCALES.find((l) => l.value === i18n.systemLocale)?.label ?? "");
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onClose()} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="backdrop" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div class="dialog" role="dialog" aria-label={t("settings.title")}>
    <h3>{t("settings.title")}</h3>

    <section>
      <h4>{t("settings.language")}</h4>
      <label class="radio">
        <input
          type="radio"
          name="locale"
          checked={i18n.preference === "system"}
          onchange={() => setLocalePreference("system")}
        />
        {t("settings.languageSystem", { name: systemName })}
      </label>
      {#each LOCALES as l}
        <label class="radio">
          <input
            type="radio"
            name="locale"
            checked={i18n.preference === l.value}
            onchange={() => setLocalePreference(l.value as LocalePreference)}
          />
          {l.label}
        </label>
      {/each}
    </section>

    <section>
      <h4>{t("settings.connections")}</h4>
      <button onclick={onOpenConnections}>{t("settings.manageConnections")}</button>
    </section>

    <div class="buttons">
      <button class="primary" onclick={onClose}>{t("settings.close")}</button>
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 100;
    background: rgba(0, 0, 0, 0.35);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .dialog {
    width: 380px;
    padding: 16px 18px;
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: var(--shadow);
  }
  h3 {
    margin: 0 0 8px;
    font-size: 15px;
  }
  h4 {
    margin: 14px 0 6px;
    font-size: 12px;
    color: var(--text-dim);
  }
  .radio {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 3px 0;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    margin-top: 18px;
  }
</style>
