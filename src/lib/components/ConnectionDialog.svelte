<script lang="ts">
  import { api, errorMessage, type Datasource, type Profile } from "#lib/api.ts";
  import { t } from "#lib/i18n/index.svelte.ts";

  interface Props {
    profiles: Profile[];
    activeId: number | null;
    /** Open with an empty form for a new connection instead of the active one. */
    startNew?: boolean;
    onSaved: (id: number) => void;
    onDeleted: (id: number) => void;
    onClose: () => void;
  }
  let { profiles, activeId, startNew = false, onSaved, onDeleted, onClose }: Props = $props();

  const blank = (): Profile => ({
    id: null,
    name: "",
    kind: "direct",
    url: "http://localhost:3100",
    datasource_uid: null,
    auth: "none",
    username: null,
    tenant_id: null,
    tls_insecure: false,
    ca_cert: null,
  });

  // The form edits a copy; the dialog opens on the active profile.
  const initial = () => (startNew ? blank() : (profiles.find((p) => p.id === activeId) ?? profiles[0] ?? blank()));
  let draft = $state<Profile>(structuredClone($state.snapshot(initial())));
  /** Empty means "keep the stored secret" for existing profiles. */
  let secret = $state("");
  let datasources = $state<Datasource[]>([]);
  let status = $state<{ ok: boolean; text: string } | null>(null);
  let busy = $state(false);
  let confirmDelete = $state(false);
  let caOpen = $state(!!initial().ca_cert);
  let caFileInput: HTMLInputElement;

  function select(p: Profile | null) {
    draft = p ? structuredClone($state.snapshot(p)) : blank();
    secret = "";
    datasources = [];
    status = null;
    confirmDelete = false;
    caOpen = !!draft.ca_cert;
  }

  /** Reads a PEM bundle, or a single DER certificate (common for .cer/.crt), as PEM text. */
  async function loadCaFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    const bytes = new Uint8Array(await file.arrayBuffer());
    const text = new TextDecoder().decode(bytes);
    if (text.includes("-----BEGIN")) {
      draft.ca_cert = text.trim();
    } else {
      const b64 = btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join(""));
      draft.ca_cert = `-----BEGIN CERTIFICATE-----\n${b64.match(/.{1,64}/g)?.join("\n") ?? ""}\n-----END CERTIFICATE-----`;
    }
  }

  /** Credentials would travel over unencrypted HTTP to a non-local host. */
  const plaintextAuth = $derived.by(() => {
    if (draft.auth === "none") return false;
    try {
      const u = new URL(draft.url);
      return u.protocol === "http:" && !["localhost", "127.0.0.1", "[::1]"].includes(u.hostname);
    } catch {
      return false;
    }
  });

  async function loadDatasources() {
    busy = true;
    status = null;
    try {
      datasources = await api.grafanaDatasources({
        url: draft.url,
        auth: draft.auth,
        username: draft.username,
        secret: secret || null,
        tlsInsecure: draft.tls_insecure,
        caCert: draft.ca_cert,
        profileId: draft.id,
      });
      if (!datasources.length) status = { ok: false, text: t("conn.noDatasources") };
      else if (!draft.datasource_uid) draft.datasource_uid = datasources[0].uid;
    } catch (e) {
      status = { ok: false, text: errorMessage(e) };
    } finally {
      busy = false;
    }
  }

  async function saveAndTest() {
    busy = true;
    status = null;
    try {
      if (!draft.name.trim()) draft.name = new URL(draft.url).host || "Loki";
      const id = await api.saveProfile($state.snapshot(draft), secret || null);
      draft.id = id;
      secret = "";
      onSaved(id);
      const now = Date.now();
      const labels = await api.listLabels(id, now - 3_600_000, now);
      status = { ok: true, text: t("conn.connected", { count: labels.length }) };
    } catch (e) {
      status = { ok: false, text: errorMessage(e) };
    } finally {
      busy = false;
    }
  }

  async function remove() {
    if (draft.id == null) return;
    await api.deleteProfile(draft.id);
    onDeleted(draft.id);
    select(null);
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onClose()} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="backdrop" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div class="dialog" role="dialog" aria-label={t("conn.title")}>
    <aside>
      <h3>{t("conn.title")}</h3>
      {#each profiles as p (p.id)}
        <button class="profile" class:active={p.id === draft.id} onclick={() => select(p)}>
          <span>{p.name}</span>
          <small>{p.kind === "grafana" ? "Grafana" : "Loki"}</small>
        </button>
      {/each}
      <button class="add" onclick={() => select(null)}>{t("conn.new")}</button>
    </aside>

    <form onsubmit={(e) => (e.preventDefault(), saveAndTest())}>
      <label>{t("conn.name")} <input bind:value={draft.name} placeholder={t("conn.namePlaceholder")} /></label>

      <div class="kind">
        <label class="radio"><input type="radio" bind:group={draft.kind} value="direct" /> {t("conn.direct")}</label>
        <label class="radio"><input type="radio" bind:group={draft.kind} value="grafana" /> {t("conn.grafana")}</label>
      </div>

      <label>
        {draft.kind === "grafana" ? t("conn.grafanaUrl") : t("conn.lokiUrl")}
        <input bind:value={draft.url} placeholder={draft.kind === "grafana" ? "https://grafana.firma.pl" : "http://loki:3100"} />
      </label>

      <label>
        {t("conn.auth")}
        <select bind:value={draft.auth}>
          <option value="none">{t("conn.authNone")}</option>
          <option value="basic">{t("conn.authBasic")}</option>
          <option value="bearer">{draft.kind === "grafana" ? t("conn.authServiceAccount") : t("conn.authBearer")}</option>
        </select>
      </label>
      {#if draft.auth === "basic"}
        <label>{t("conn.username")} <input bind:value={draft.username} autocomplete="off" /></label>
      {/if}
      {#if draft.auth !== "none"}
        <label>
          {draft.auth === "basic" ? t("conn.password") : t("conn.token")}
          <input
            type="password"
            bind:value={secret}
            autocomplete="off"
            placeholder={draft.id != null ? t("conn.unchanged") : ""}
          />
          <small>{navigator.userAgent.includes("Windows") ? t("conn.storedWindows") : t("conn.storedMac")}</small>
        </label>
        {#if plaintextAuth}<p class="warn">{t("conn.plaintextWarning")}</p>{/if}
      {/if}

      {#if draft.kind === "grafana"}
        <label>
          {t("conn.datasource")}
          <div class="inline">
            <select bind:value={draft.datasource_uid}>
              {#if draft.datasource_uid && !datasources.some((d) => d.uid === draft.datasource_uid)}
                <option value={draft.datasource_uid}>{draft.datasource_uid}</option>
              {/if}
              {#each datasources as d}<option value={d.uid}>{d.name} ({d.uid})</option>{/each}
            </select>
            <button type="button" onclick={loadDatasources} disabled={busy}>{t("conn.fetchDatasources")}</button>
          </div>
        </label>
      {:else}
        <label>
          {t("conn.tenant")}
          <input bind:value={draft.tenant_id} placeholder={t("conn.tenantPlaceholder")} />
        </label>
      {/if}

      <details bind:open={caOpen}>
        <summary>{t("conn.caCert")}{#if draft.ca_cert?.trim()} ✓{/if}</summary>
        <label>
          <textarea
            bind:value={draft.ca_cert}
            rows="4"
            spellcheck="false"
            aria-label={t("conn.caCert")}
            placeholder={"-----BEGIN CERTIFICATE-----\n…\n-----END CERTIFICATE-----"}
          ></textarea>
          <small>{t("conn.caCertHint")}</small>
        </label>
        <div class="inline">
          <button type="button" onclick={() => caFileInput.click()}>{t("conn.caCertLoad")}</button>
          {#if draft.ca_cert}
            <button type="button" onclick={() => (draft.ca_cert = null)}>{t("conn.caCertClear")}</button>
          {/if}
        </div>
        <input type="file" hidden accept=".pem,.crt,.cer,.der" bind:this={caFileInput} onchange={loadCaFile} />
      </details>

      <label class="radio">
        <input type="checkbox" bind:checked={draft.tls_insecure} /> {t("conn.insecure")}
      </label>
      {#if draft.tls_insecure}<p class="warn">{t("conn.insecureWarning")}</p>{/if}

      {#if status}
        <p class="status" class:ok={status.ok}>{status.text}</p>
      {/if}

      <div class="buttons">
        {#if draft.id != null}
          {#if confirmDelete}
            <button type="button" class="danger" onclick={remove}>{t("conn.confirmDelete")}</button>
          {:else}
            <button type="button" onclick={() => (confirmDelete = true)}>{t("conn.delete")}</button>
          {/if}
        {/if}
        <span class="spacer"></span>
        <button type="button" onclick={onClose}>{t("conn.close")}</button>
        <button type="submit" class="primary" disabled={busy}>{busy ? t("conn.connecting") : t("conn.saveAndTest")}</button>
      </div>
    </form>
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
    display: flex;
    width: 760px;
    max-height: 90vh;
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: 10px;
    box-shadow: var(--shadow);
    overflow: hidden;
  }
  aside {
    width: 210px;
    padding: 12px;
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow: auto;
  }
  h3 {
    margin: 0 0 8px;
    font-size: 14px;
  }
  .profile {
    display: flex;
    justify-content: space-between;
    border: none;
    background: none;
    text-align: left;
    padding: 6px 8px;
  }
  .profile.active {
    background: var(--accent-soft);
  }
  .profile small {
    color: var(--text-dim);
  }
  .add {
    margin-top: 6px;
    border: 1px dashed var(--border);
    background: none;
    color: var(--accent);
  }
  form {
    flex: 1;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    overflow: auto;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 12px;
    color: var(--text-dim);
  }
  label input:not([type="radio"]):not([type="checkbox"]),
  label select {
    color: var(--text);
    font-size: 13px;
  }
  label small {
    font-size: 11px;
  }
  details {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 13px;
  }
  details[open] summary {
    margin-bottom: 6px;
  }
  summary {
    cursor: pointer;
  }
  textarea {
    font-family: var(--mono);
    font-size: 11px;
    resize: vertical;
  }
  details .inline {
    margin-top: 6px;
  }
  .kind {
    display: flex;
    gap: 16px;
  }
  .radio {
    flex-direction: row;
    align-items: center;
    gap: 6px;
    color: var(--text);
    font-size: 13px;
  }
  .inline {
    display: flex;
    gap: 6px;
  }
  .inline select {
    flex: 1;
  }
  .warn {
    margin: 0;
    padding: 6px 8px;
    border-radius: 6px;
    font-size: 12px;
    color: var(--lvl-warn);
    background: var(--lvl-warn-bg);
  }
  .status {
    margin: 0;
    padding: 8px;
    border-radius: 6px;
    font-size: 12px;
    background: var(--lvl-error-bg);
    color: var(--lvl-error);
    word-break: break-word;
  }
  .status.ok {
    background: var(--ok-bg);
    color: var(--ok);
  }
  .buttons {
    display: flex;
    gap: 8px;
    margin-top: 6px;
  }
  .spacer {
    flex: 1;
  }
</style>
