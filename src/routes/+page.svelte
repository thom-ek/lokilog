<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorMessage, type Direction, type HistoryItem, type Profile, type SavedQuery } from "#lib/api.ts";
  import { fieldStats, toRows, type LogRow } from "#lib/fields.ts";
  import { addFilter, emptyModel, parseLogQL, quote, toLogQL, type BuilderModel } from "#lib/logql/builder.ts";
  import { histogramStep, resolveRange, type TimeRange } from "#lib/time.ts";
  import { formatNumber, i18n, initLocale, t, tn } from "#lib/i18n/index.svelte.ts";
  import { listen } from "@tauri-apps/api/event";
  import ConnectionDialog from "#lib/components/ConnectionDialog.svelte";
  import EntryDetail from "#lib/components/EntryDetail.svelte";
  import FieldsSidebar from "#lib/components/FieldsSidebar.svelte";
  import Histogram from "#lib/components/Histogram.svelte";
  import LogQLEditor from "#lib/components/LogQLEditor.svelte";
  import LogTable from "#lib/components/LogTable.svelte";
  import LogTextView from "#lib/components/LogTextView.svelte";
  import QueryBuilder from "#lib/components/QueryBuilder.svelte";
  import SavedQueries from "#lib/components/SavedQueries.svelte";
  import SettingsDialog from "#lib/components/SettingsDialog.svelte";
  import Splitter from "#lib/components/Splitter.svelte";
  import TimeRangePicker from "#lib/components/TimeRangePicker.svelte";

  type Mode = "builder" | "code";
  type View = "table" | "text";

  function stored<T>(key: string, fallback: T): T {
    try {
      const v = localStorage.getItem(`lokilog.${key}`);
      return v ? (JSON.parse(v) as T) : fallback;
    } catch {
      return fallback;
    }
  }
  function persist(key: string, value: unknown) {
    localStorage.setItem(`lokilog.${key}`, JSON.stringify(value));
  }

  const LIMITS = [500, 1000, 5000, 20000, 50000, 100000];

  // Connection
  let profiles = $state<Profile[]>([]);
  let profileId = $state<number | null>(stored("profile", null));
  let showConnections = $state(false);
  let newConnection = $state(false);
  let showSettings = $state(false);

  // Query
  let mode = $state<Mode>(stored("mode", "builder"));
  let model = $state<BuilderModel>(stored("model", emptyModel()));
  let code = $state<string>(stored("code", ""));
  let modeError = $state<string | null>(null);
  let range = $state<TimeRange>(stored("range", { type: "relative", value: "1h" }));
  let limit = $state<number>(stored("limit", 5000));
  let direction = $state<Direction>("backward");

  // Results (raw: large arrays must not be deeply proxied)
  let rows = $state.raw<LogRow[]>([]);
  let truncated = $state(false);
  let running = $state(false);
  let error = $state<string | null>(null);
  let elapsedMs = $state<number | null>(null);
  let volume = $state.raw<{ points: [number, number][]; step: number; from: number; to: number } | null>(null);
  let runCounter = 0;

  // Presentation
  let view = $state<View>(stored("view", "table"));
  let columns = $state<string[]>(stored("columns", []));
  let widths = $state<Record<string, number>>(stored("widths", {}));
  let wrap = $state<boolean>(stored("wrap", false));
  let selected = $state.raw<LogRow | null>(null);
  let search = $state("");
  let sidebarTab = $state<"fields" | "saved">("fields");
  const SIDEBAR_DEFAULT_W = 260;
  let sidebarWidth = $state<number>(stored("sidebarWidth", SIDEBAR_DEFAULT_W));

  // Saved queries
  let saved = $state<SavedQuery[]>([]);
  let history = $state<HistoryItem[]>([]);
  let saving = $state(false);
  let saveName = $state("");

  let textView: LogTextView | undefined = $state();
  let searchInput: HTMLInputElement | undefined = $state();
  let saveInput: HTMLInputElement | undefined = $state();

  $effect(() => persist("profile", profileId));
  $effect(() => persist("mode", mode));
  $effect(() => persist("model", $state.snapshot(model)));
  $effect(() => persist("code", code));
  $effect(() => persist("range", $state.snapshot(range)));
  $effect(() => persist("limit", limit));
  $effect(() => persist("view", view));
  $effect(() => persist("columns", $state.snapshot(columns)));
  $effect(() => persist("widths", $state.snapshot(widths)));
  $effect(() => persist("wrap", wrap));
  $effect(() => persist("sidebarWidth", sidebarWidth));

  const activeProfile = $derived(profiles.find((p) => p.id === profileId) ?? null);
  const currentQuery = $derived(mode === "builder" ? toLogQL(model) : code);
  const stats = $derived(fieldStats(rows));
  const parsedFieldNames = $derived(stats.stats.filter((s) => s.source === "field").map((s) => s.name));
  const shownRows = $derived.by(() => {
    const s = search.trim().toLowerCase();
    if (!s) return rows;
    return rows.filter((r) => r.line.toLowerCase().includes(s) || Object.values(r.labels).some((v) => v.toLowerCase().includes(s)));
  });

  // Label names/values for completion and the builder, cached per profile.
  let labels = $state<string[]>([]);
  const valueCache = new Map<string, Promise<string[]>>();

  function labelWindow() {
    const { from, to } = resolveRange(range);
    // Label APIs are index lookups; look back at least 6h so sparse streams still show up.
    return { from: Math.min(from, to - 6 * 3_600_000), to };
  }

  async function loadLabels() {
    labels = [];
    valueCache.clear();
    if (profileId == null) return;
    const { from, to } = labelWindow();
    try {
      labels = await api.listLabels(profileId, from, to);
    } catch {
      labels = [];
    }
  }

  function loadValues(label: string): Promise<string[]> {
    if (profileId == null) return Promise.resolve([]);
    let p = valueCache.get(label);
    if (!p) {
      const { from, to } = labelWindow();
      p = api.labelValues(profileId, label, null, from, to).catch(() => []);
      valueCache.set(label, p);
    }
    return p;
  }

  const completionSources = {
    labels: async () => labels,
    values: loadValues,
    fields: () => parsedFieldNames,
  };

  $effect(() => {
    void profileId;
    loadLabels();
  });

  onMount(() => {
    initLocale();
    // macOS app menu items (menu.rs).
    const unlisten = listen<string>("menu", (e) =>
      openDialog(e.payload === "settings" ? "settings" : e.payload === "new-connection" ? "new-connection" : "connections"),
    );
    load();
    return () => {
      unlisten.then((f) => f());
    };
  });

  function openDialog(which: "settings" | "connections" | "new-connection") {
    showSettings = which === "settings";
    showConnections = which !== "settings";
    newConnection = which === "new-connection";
  }

  async function load() {
    try {
      [profiles, saved, history] = await Promise.all([api.listProfiles(), api.listSavedQueries(), api.listHistory()]);
    } catch (e) {
      error = errorMessage(e);
    }
    if (!profiles.some((p) => p.id === profileId)) profileId = profiles[0]?.id ?? null;
    if (!profiles.length) showConnections = true;
    else if (currentQuery.trim() && currentQuery !== "{}") run();
  }

  async function run() {
    if (profileId == null) {
      showConnections = true;
      return;
    }
    const query = currentQuery.trim();
    if (!query || query === "{}") {
      error = t("app.needSelector");
      return;
    }
    const { from, to } = resolveRange(range);
    const id = ++runCounter;
    const step = histogramStep(from, to);
    running = true;
    error = null;
    const started = performance.now();

    const volumeReq = api.queryVolume(profileId, query, from, to, step).catch(() => null);
    try {
      const r = await api.queryLogs(profileId, query, from, to, limit, direction);
      if (id !== runCounter) return;
      rows = toRows(r);
      truncated = r.truncated;
      selected = null;
    } catch (e) {
      if (id !== runCounter) return;
      rows = [];
      truncated = false;
      error = errorMessage(e);
    } finally {
      if (id === runCounter) {
        running = false;
        elapsedMs = performance.now() - started;
      }
    }
    const points = await volumeReq;
    if (id === runCounter) volume = points ? { points, step, from, to } : null;
    api.listHistory().then((h) => (history = h));
  }

  function setMode(next: Mode) {
    modeError = null;
    if (next === mode) return;
    if (next === "code") {
      code = toLogQL(model);
    } else if (code.trim()) {
      const parsed = parseLogQL(code);
      if (!parsed) {
        modeError = t("app.builderUnsupported");
        return;
      }
      model = parsed;
    } else {
      model = emptyModel();
    }
    mode = next;
  }

  function guessParser(): "json" | "logfmt" {
    const sample = rows.slice(0, 50);
    const json = sample.filter((r) => r.line.trimStart().startsWith("{")).length;
    return json >= sample.length / 2 ? "json" : "logfmt";
  }

  function applyFilter(name: string, value: string, negate: boolean, isStreamLabel: boolean) {
    const withFilter = (m: BuilderModel) => {
      const next = addFilter(m, name, value, negate, isStreamLabel);
      if (!isStreamLabel && next.parser === "none") next.parser = guessParser();
      return next;
    };
    if (mode === "builder") {
      model = withFilter(model);
    } else {
      const parsed = parseLogQL(code);
      code = parsed
        ? toLogQL(withFilter(parsed))
        : `${code.trim()} | ${name}${negate ? "!=" : "="}${quote(value)}`;
    }
    run();
  }

  function toggleColumn(name: string) {
    columns = columns.includes(name) ? columns.filter((c) => c !== name) : [...columns, name];
  }

  function setRange(r: TimeRange) {
    range = r;
    run();
  }

  function openSave() {
    saving = true;
    saveName = saved.find((q) => q.query === currentQuery)?.name ?? "";
    setTimeout(() => saveInput?.focus());
  }

  async function saveQuery() {
    const name = saveName.trim();
    if (!name) return;
    const existing = saved.find((q) => q.name === name);
    await api.saveQuery({
      id: existing?.id ?? null,
      name,
      query: currentQuery,
      builder: mode === "builder" ? $state.snapshot(model) : null,
      time_range: $state.snapshot(range),
      profile_id: profileId,
    });
    saved = await api.listSavedQueries();
    saving = false;
  }

  function loadSaved(q: SavedQuery) {
    if (q.profile_id != null && profiles.some((p) => p.id === q.profile_id)) profileId = q.profile_id;
    range = q.time_range;
    if (q.builder) {
      model = q.builder;
      mode = "builder";
    } else {
      code = q.query;
      mode = "code";
    }
    modeError = null;
    run();
  }

  function loadHistory(h: HistoryItem) {
    if (h.profile_id != null && profiles.some((p) => p.id === h.profile_id)) profileId = h.profile_id;
    const parsed = parseLogQL(h.query);
    if (mode === "builder" && parsed) model = parsed;
    else {
      code = h.query;
      mode = "code";
    }
    run();
  }

  async function deleteSaved(q: SavedQuery) {
    if (q.id != null) await api.deleteQuery(q.id);
    saved = await api.listSavedQueries();
  }

  async function clearHistory() {
    try {
      await api.clearHistory();
    } catch (e) {
      error = errorMessage(e);
    }
    history = await api.listHistory();
  }

  async function onProfileSaved(id: number) {
    profiles = await api.listProfiles();
    profileId = id;
    loadLabels();
  }

  async function onProfileDeleted(id: number) {
    profiles = await api.listProfiles();
    if (profileId === id) profileId = profiles[0]?.id ?? null;
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    const mod = e.metaKey || e.ctrlKey;
    // On macOS these also come from the app menu; opening twice is harmless.
    if (mod && e.key === ",") {
      e.preventDefault();
      openDialog("settings");
      return;
    }
    if (mod && e.key.toLowerCase() === "n" && !e.shiftKey) {
      e.preventDefault();
      openDialog("new-connection");
      return;
    }
    if (mod && e.key.toLowerCase() === "k" && !e.shiftKey) {
      e.preventDefault();
      openDialog("connections");
      return;
    }
    if (showConnections || showSettings) return;
    if (mod && e.key === "Enter") {
      e.preventDefault();
      run();
    } else if (mod && e.key.toLowerCase() === "f") {
      e.preventDefault();
      if (view === "text") textView?.openSearch();
      else searchInput?.focus();
    } else if (mod && e.key.toLowerCase() === "s") {
      e.preventDefault();
      openSave();
    } else if (mod && (e.key === "1" || e.key === "2")) {
      e.preventDefault();
      view = e.key === "1" ? "table" : "text";
    } else if (e.key === "Escape") {
      if (saving) saving = false;
      else selected = null;
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="app">
  <header class="toolbar">
    <div class="brand">LokiLog</div>
    <select
      class="profile"
      value={profileId}
      onchange={(e) => (profileId = Number((e.target as HTMLSelectElement).value))}
      title={t("app.connection")}
    >
      {#if !profiles.length}<option value={null}>{t("app.noConnections")}</option>{/if}
      {#each profiles as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
    </select>
    <button class="icon conn" title={t("app.manageConnections")} onclick={() => openDialog("connections")}>✎</button>
    <span class="spacer"></span>
    <TimeRangePicker {range} onChange={setRange} />
    <select bind:value={limit} title={t("app.maxLines")}>
      {#each LIMITS as l}<option value={l}>{tn("lines", l)}</option>{/each}
    </select>
    <select bind:value={direction} title={t("app.order")}>
      <option value="backward">{t("app.newestFirst")}</option>
      <option value="forward">{t("app.oldestFirst")}</option>
    </select>
    <button class="primary run" onclick={run} disabled={running} title={t("app.runTitle")}>{running ? t("app.running") : t("app.run")}</button>
    <button class="icon gear" title={t("app.settings")} onclick={() => openDialog("settings")}>⚙︎</button>
  </header>

  <section class="query">
    <div class="query-head">
      <div class="segmented">
        <button class:active={mode === "builder"} onclick={() => setMode("builder")}>{t("app.builder")}</button>
        <button class:active={mode === "code"} onclick={() => setMode("code")}>LogQL</button>
      </div>
      {#if modeError}<span class="mode-error">{modeError}</span>{/if}
      <span class="spacer"></span>
      {#if saving}
        <form class="save-form" onsubmit={(e) => (e.preventDefault(), saveQuery())}>
          <input bind:this={saveInput} bind:value={saveName} placeholder={t("app.filterName")} />
          <button type="submit" class="primary">{t("app.save")}</button>
          <button type="button" onclick={() => (saving = false)}>{t("app.cancel")}</button>
        </form>
      {:else}
        <button onclick={openSave} title={t("app.saveFilterTitle")}>{t("app.saveFilter")}</button>
      {/if}
    </div>
    {#if mode === "builder"}
      <QueryBuilder bind:model {labels} fields={parsedFieldNames} {loadValues} onRun={run} />
    {:else}
      {#key i18n.locale}
        <LogQLEditor bind:value={code} sources={completionSources} onRun={run} />
      {/key}
    {/if}
  </section>

  <div class="body">
    <aside class="sidebar" style:width="{sidebarWidth}px">
      <div class="segmented tabs">
        <button class:active={sidebarTab === "fields"} onclick={() => (sidebarTab = "fields")}>{t("app.tabFields")}</button>
        <button class:active={sidebarTab === "saved"} onclick={() => (sidebarTab = "saved")}>{t("app.tabSaved")}</button>
      </div>
      <div class="sidebar-content">
        {#if sidebarTab === "fields"}
          <FieldsSidebar stats={stats.stats} sampled={stats.sampled} {columns} onFilter={applyFilter} onToggleColumn={toggleColumn} />
        {:else}
          <SavedQueries
            {saved}
            {history}
            {profiles}
            onLoad={loadSaved}
            onLoadHistory={loadHistory}
            onDelete={deleteSaved}
            onClearHistory={clearHistory}
          />
        {/if}
      </div>
    </aside>
    <Splitter
      width={sidebarWidth}
      min={180}
      max={600}
      onResize={(w) => (sidebarWidth = w)}
      onReset={() => (sidebarWidth = SIDEBAR_DEFAULT_W)}
    />

    <main class="results">
      {#if volume}
        <Histogram
          points={volume.points}
          stepS={volume.step}
          from={volume.from}
          to={volume.to}
          onSelect={(from, to) => setRange({ type: "absolute", from, to })}
        />
      {/if}
      <div class="results-bar">
        <div class="segmented">
          <button class:active={view === "table"} onclick={() => (view = "table")} title="⌘1">{t("app.viewTable")}</button>
          <button class:active={view === "text"} onclick={() => (view = "text")} title="⌘2">{t("app.viewText")}</button>
        </div>
        {#if view === "table"}
          <input class="search" bind:this={searchInput} bind:value={search} placeholder={t("app.searchResults")} />
        {:else}
          <label class="wrap"><input type="checkbox" bind:checked={wrap} /> {t("app.wrap")}</label>
          <span class="hint">{t("app.textSearchHint")}</span>
        {/if}
        <span class="spacer"></span>
        <span class="summary">
          {#if running}
            {t("app.loading")}
          {:else if elapsedMs != null && !error}
            {#if search && view === "table"}
              {t("app.shownOf", { shown: formatNumber(shownRows.length), total: tn("lines", rows.length) })}
            {:else}
              {tn("lines", rows.length)}
            {/if}
            · {(elapsedMs / 1000).toFixed(2)} s
            {#if truncated}<span class="warn" title={t("app.truncatedTitle")}>{t("app.truncated")}</span>{/if}
          {/if}
        </span>
      </div>

      {#if error}
        <div class="error">{error}</div>
      {:else if !rows.length && !running}
        <div class="empty">
          {#if elapsedMs == null}
            {#if activeProfile}
              {t("app.emptyHint")} <kbd>⌘</kbd><kbd>↵</kbd>.
            {:else}
              <button class="primary" onclick={() => openDialog("new-connection")}>{t("app.addConnection")}</button>
            {/if}
          {:else}
            {t("app.noLogs")}
          {/if}
        </div>
      {:else}
        <div class="views">
          {#if view === "table"}
            <LogTable
              rows={shownRows}
              {columns}
              selectedId={selected?.id ?? null}
              highlight={search.trim()}
              {widths}
              onSelect={(r) => (selected = r)}
              onRemoveColumn={toggleColumn}
              onResize={(name, w) => (widths[name] = w)}
            />
            {#if selected}
              <EntryDetail
                row={selected}
                {columns}
                onFilter={applyFilter}
                onToggleColumn={toggleColumn}
                onClose={() => (selected = null)}
              />
            {/if}
          {:else}
            <LogTextView bind:this={textView} {rows} {columns} {wrap} />
          {/if}
        </div>
      {/if}
    </main>
  </div>
</div>

{#if showSettings}
  <SettingsDialog onOpenConnections={() => openDialog("connections")} onClose={() => (showSettings = false)} />
{/if}

{#if showConnections}
  <ConnectionDialog
    {profiles}
    activeId={profileId}
    startNew={newConnection}
    onSaved={onProfileSaved}
    onDeleted={onProfileDeleted}
    onClose={() => (showConnections = false)}
  />
{/if}

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-panel);
  }
  .brand {
    font-weight: 700;
    letter-spacing: 0.02em;
    margin-right: 6px;
  }
  .profile {
    min-width: 160px;
  }
  .gear,
  .conn {
    font-size: 16px;
  }
  .spacer {
    flex: 1;
  }
  .run {
    min-width: 90px;
  }
  .query {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px 12px 10px;
    border-bottom: 1px solid var(--border);
  }
  .query-head {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .mode-error {
    color: var(--lvl-warn);
    font-size: 12px;
  }
  .save-form {
    display: flex;
    gap: 6px;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .sidebar {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--border);
    background: var(--bg-panel);
  }
  .tabs {
    margin: 8px;
  }
  .tabs button {
    flex: 1;
    font-size: 12px;
  }
  .sidebar-content {
    flex: 1;
    overflow: auto;
    padding: 0 8px 8px;
  }
  .sidebar-content :global(input) {
    width: 100%;
  }
  .results {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .results-bar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 10px;
    border-bottom: 1px solid var(--border);
  }
  .search {
    width: 280px;
  }
  .wrap {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
  }
  .hint,
  .summary {
    font-size: 12px;
    color: var(--text-dim);
  }
  .warn {
    color: var(--lvl-warn);
  }
  .views {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .error {
    margin: 16px;
    padding: 12px;
    border-radius: 8px;
    background: var(--lvl-error-bg);
    color: var(--lvl-error);
    font-family: var(--mono);
    font-size: 12px;
    white-space: pre-wrap;
    user-select: text;
  }
  .empty {
    margin: auto;
    color: var(--text-dim);
  }
  kbd {
    font-family: var(--sans);
    padding: 1px 5px;
    margin: 0 1px;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: var(--bg-panel);
  }
</style>
