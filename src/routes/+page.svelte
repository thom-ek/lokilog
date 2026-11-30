<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorMessage, type Direction, type HistoryItem, type Profile, type SavedQuery } from "#lib/api.ts";
  import { fieldStats, toRows, type LogRow } from "#lib/fields.ts";
  import { addFilter, emptyModel, parseLogQL, quote, toLogQL, type BuilderModel } from "#lib/logql/builder.ts";
  import { LIVE_INTERVAL_MS, mergeLive, newestMs } from "#lib/live.ts";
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
  const orderLabel = $derived(`${t("app.order")}: ${t(direction === "backward" ? "app.newestFirst" : "app.oldestFirst")}`);

  // Results (raw: large arrays must not be deeply proxied)
  let rows = $state.raw<LogRow[]>([]);
  let truncated = $state(false);
  let running = $state(false);
  let error = $state<string | null>(null);
  let elapsedMs = $state<number | null>(null);
  let volume = $state.raw<{ points: [number, number][]; step: number; from: number; to: number } | null>(null);
  let runCounter = 0;
  let nextRowId = 0;
  // Parameters of the shown rows; live polls reuse them, not edits that haven't been run yet.
  let shown: { profileId: number; query: string; limit: number; direction: Direction } | null = null;

  // Live update: polls for new entries while the range ends at "now".
  let live = $state(false);
  const liveAvailable = $derived(range.type === "relative" && range.value !== "yesterday");
  const liveLabel = $derived(liveAvailable ? t(live ? "app.liveOn" : "app.liveOff") : t("app.liveUnavailable"));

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
    document.addEventListener("contextmenu", onContextMenu);
    return () => {
      unlisten.then((f) => f());
      document.removeEventListener("contextmenu", onContextMenu);
    };
  });

  /**
   * Hides the webview's context menu (Reload, Inspect Element…) so the app doesn't feel like a web page.
   * Text fields and selected text keep it for Cut/Copy/Paste; dev builds keep it for Inspect Element.
   */
  function onContextMenu(e: MouseEvent) {
    if (import.meta.env.DEV) return;
    const editable = e.target instanceof Element && e.target.closest("input, textarea, [contenteditable='true']");
    if (editable || !window.getSelection()?.isCollapsed) return;
    e.preventDefault();
  }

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
      rows = toRows(r, nextRowId);
      nextRowId += rows.length;
      shown = { profileId, query, limit, direction };
      truncated = r.truncated;
      selected = null;
    } catch (e) {
      if (id !== runCounter) return;
      rows = [];
      truncated = false;
      shown = null;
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

  $effect(() => {
    if (!live) return;
    let timer: ReturnType<typeof setTimeout>;
    let stopped = false;
    const loop = async () => {
      // Skip while hidden or while a regular query runs; the next tick catches up.
      if (!document.hidden && !running) await pollLive();
      if (!stopped) timer = setTimeout(loop, LIVE_INTERVAL_MS);
    };
    timer = setTimeout(loop, LIVE_INTERVAL_MS);
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  });

  // A fixed range has no "new" entries; live update only applies to ranges ending now.
  $effect(() => {
    if (!liveAvailable) live = false;
  });

  function toggleLive() {
    live = !live;
    if (live) run();
  }

  async function pollLive() {
    if (!shown || error) return;
    const { profileId, query, limit, direction } = shown;
    const id = runCounter;
    const { from, to } = resolveRange(range);
    const step = histogramStep(from, to);
    const start = Math.max(from, newestMs(rows, direction) ?? from);
    const volumeReq = api.queryVolume(profileId, query, from, to, step).catch(() => null);
    try {
      const r = await api.queryLogs(profileId, query, start, to, limit, direction, false);
      if (id !== runCounter) return;
      if (r.truncated) {
        // More new entries than the limit: start over with the latest page.
        await run();
        return;
      }
      const fresh = toRows(r, nextRowId);
      nextRowId += fresh.length;
      const merged = mergeLive(rows, fresh, direction, from, limit);
      if (merged.rows !== rows) rows = merged.rows;
      truncated ||= merged.capped;
    } catch (e) {
      if (id !== runCounter) return;
      error = errorMessage(e);
      live = false;
      return;
    }
    const points = await volumeReq;
    if (id === runCounter && points) volume = { points, step, from, to };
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
    <button
      class="order"
      title={orderLabel}
      aria-label={orderLabel}
      onclick={() => (direction = direction === "backward" ? "forward" : "backward")}
    >
      <svg class:asc={direction === "forward"} viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
        <path d="M4 2v11.5M1.5 11 4 13.5 6.5 11M9 3.5h6M9 8h4.5M9 12.5h3" />
      </svg>
    </button>
    <button
      class="live"
      class:active={live}
      title={liveLabel}
      aria-label={liveLabel}
      aria-pressed={live}
      disabled={!liveAvailable}
      onclick={toggleLive}
    >
      <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
        <circle class="dot" cx="8" cy="8" r="2" />
        <path d="M5.2 5.2a4 4 0 0 0 0 5.6M10.8 5.2a4 4 0 0 1 0 5.6M3.1 3.1a7 7 0 0 0 0 9.8M12.9 3.1a7 7 0 0 1 0 9.8" />
      </svg>
    </button>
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
  .order,
  .live {
    display: inline-flex;
    align-items: center;
    padding: 3px 6px;
  }
  .live.active {
    color: var(--accent);
    border-color: var(--accent);
  }
  .live .dot {
    fill: currentColor;
    stroke: none;
  }
  .live.active .dot {
    animation: live-pulse 1.6s ease-in-out infinite;
  }
  @keyframes live-pulse {
    50% {
      opacity: 0.3;
    }
  }
  .order svg,
  .live svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .order svg.asc {
    transform: scaleY(-1);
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
