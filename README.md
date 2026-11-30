# LokiLog

**English** · [Polski](README.pl.md)

A desktop log viewer for Grafana Loki on macOS and Windows (Tauri 2 + Rust + Svelte 5).

- **Kibana-style table view**: columns from labels and parsed fields, an entry detail panel, one-click filtering (⊕/⊖), resizable columns.
- **Text view** (CodeMirror): every line as plain text, `⌘F`/`Ctrl+F` with regex search, log-level coloring.
- **Query builder** for people who don't know LogQL, plus a LogQL editor with label and value completion. You can switch between them in both directions.
- **Histogram** of log volume; drag across it to narrow the time range.
- **Time ranges**: presets (5 min … 7 days, today, yesterday) and absolute ranges.
- **Live update**: the toolbar button polls for new entries every 5 seconds while the time range ends now; when you scroll into the list, the entries you are reading stay in place.
- **Saved filters** (query + time range + connection) and query history (can be cleared).
- **Connections**: directly to Loki (no auth / Basic / Bearer, `X-Scope-OrgID`) or through Grafana (datasource proxy, service account token or login). Passwords and tokens are kept in the macOS Keychain / Windows Credential Manager. For servers signed by an internal CA, add that CA's certificate (PEM) to the connection instead of turning off TLS verification.
- **Interface languages**: English and Polish. By default the app follows the operating system language (English for anything other than Polish); you can override it in Settings.

## Installation

**macOS** (Homebrew):

```sh
brew install --cask thom-ek/tap/lokilog
```

Or download the `.dmg` from [GitHub Releases](https://github.com/thom-ek/lokilog/releases) — it is a universal build (Apple Silicon + Intel), signed and notarized.

**Windows**: coming soon (installers on GitHub Releases and `winget install UnionNet.LokiLog`).

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `⌘↵` / `Enter` in the editor | Run the query (`Shift+Enter` inserts a new line) |
| `⌘F` | Search (table: filter results; text: search panel) |
| `⌘S` | Save filter |
| `⌘,` | Settings (also in the LokiLog app menu on macOS) |
| `⌘K` | Connections (also in the LokiLog app menu on macOS) |
| `⌘N` | New connection (also in the File menu on macOS) |
| `⌘1` / `⌘2` | Table / Text |
| `↑` / `↓` | Previous / next entry in the table |
| `Esc` | Close the detail panel |

On Windows, use `Ctrl` instead of `⌘`.

Drag a column header edge or the sidebar edge to resize; double-click a column edge to fit its content, or the sidebar edge to restore the default width.

## Development

Requirements: Node 20+, Rust (stable), [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```sh
npm install
npm run tauri dev
```

Local Loki and Grafana with a sample log generator (JSON, logfmt, plain text):

```sh
docker compose -f dev/docker-compose.yml up -d
```

- direct: `http://localhost:3100`, no authentication
- through Grafana: `http://localhost:3000`, Basic `admin` / `admin`, datasource `loki`

Tests:

```sh
npm test                                   # LogQL builder/parser, field parsing
npm run check                              # svelte-check (also checks translations are complete)
cd src-tauri && cargo test                 # Loki client (mocked), storage
cd src-tauri && cargo test -- --ignored    # integration test against dev/docker-compose.yml
cd src-tauri && cargo audit                # RustSec advisories (brew install cargo-audit)
```

## Building

```sh
npm run tauri build
```

This produces a `.app` / `.dmg` on macOS and an `.msi` / NSIS installer on Windows (in `src-tauri/target/release/bundle/`). Each platform must be built on that platform (or in CI, e.g. `tauri-apps/tauri-action`). Distributing on macOS beyond your own machine requires signing and notarization (Apple Developer ID).

Signed macOS build (`.app` + `.dmg`):

```sh
cp .env.example .env.local   # once; set APPLE_SIGNING_IDENTITY (never committed)
npm run build:mac
```

It signs with the identity from `.env.local` (list them with `security find-identity -v -p codesigning`); notarization runs only if the optional `APPLE_API_*` variables are set. `CI=true` skips the DMG window-layout step (AppleScript in Finder), which often fails with "couldn't unmount … resource busy". Open the `.dmg` from `src-tauri/target/release/bundle/dmg/` and drag LokiLog to Applications. A stable signature also means the keychain doesn't ask for access again after each update.

Official releases are built by GitHub Actions — see [docs/RELEASING.md](docs/RELEASING.md).

## Translations

UI strings live in `src/lib/i18n/`. `en.ts` is the source of truth; other locales (`pl.ts`) are typed against it, so a missing key fails `npm run check`. To add a language, create a new file following `pl.ts` and register it in `index.svelte.ts`.

## Project layout

```
src-tauri/src/
  loki.rs       Loki/Grafana HTTP client, query_range paging, histogram
  store.rs      SQLite: connections, saved queries, history
  secrets.rs    passwords/tokens in the OS credential store
  commands.rs   Tauri commands called from the UI
  error.rs      errors sent to the UI as codes (translated in the frontend)
src/lib/
  i18n/         translations (en, pl)
  logql/        builder model ⇄ LogQL, highlighting and completion
  fields.ts     field parsing (JSON/logfmt), log levels, field stats
  components/   views (table, text, histogram, builder, …)
src/routes/+page.svelte   main screen
```

## License

[MIT](LICENSE) © UnionNet Tomasz Muszyński
