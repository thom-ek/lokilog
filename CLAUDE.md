# LokiLog

Desktop log viewer for Grafana Loki (macOS + Windows): Tauri 2 + Rust backend, SvelteKit (SPA, Svelte 5 runes) frontend, CodeMirror 6, uPlot. User-facing docs: README.md (English) and README.pl.md (Polish) — keep both in sync.

## Commands

Rust from Homebrew `rustup` is keg-only — prefix commands with `export PATH=/opt/homebrew/opt/rustup/bin:$PATH` if `cargo` is not found.

```sh
npm run tauri dev            # run the app (dev)
npm run tauri build          # release bundle → src-tauri/target/release/bundle/
npm run build:mac            # signed .app + .dmg; identity from .env.local (git-ignored, see .env.example); CI=true skips the flaky Finder DMG layout step
scripts/release.sh X.Y.Z     # bump version (package.json + Cargo.toml), commit, tag; then git push --follow-tags
npm test                     # vitest (src/lib/**/*.test.ts)
npm run check                # svelte-check — keep at 0 errors, 0 warnings
cd src-tauri && cargo test   # unit tests (wiremock)
cd src-tauri && cargo test -- --ignored   # integration test, needs the dev stack below
cd src-tauri && cargo clippy --all-targets
cd src-tauri && cargo audit  # RustSec advisories (brew install cargo-audit); CI: .github/workflows/audit.yml, also daily
docker compose -f dev/docker-compose.yml up -d   # Loki :3100, Grafana :3000 (admin/admin, datasource uid "loki"), log generator
```

## Architecture

- All HTTP goes through Rust (`src-tauri/src/loki.rs`); the frontend calls Tauri commands (`commands.rs`) via typed wrappers in `src/lib/api.ts`. Keep these two in sync when adding/changing a command (argument names are camelCase in JS, snake_case in Rust).
- Connection kinds: direct Loki (`{url}/loki/api/v1/...`) or Grafana datasource proxy (`{url}/api/datasources/proxy/uid/{uid}/loki/api/v1/...`). Auth: none / basic / bearer; optional `X-Scope-OrgID`.
- `query_logs` pages through Loki's 5000-entry limit by moving `end`/`start` to the boundary timestamp and deduping on (ts, stream, line hash). Requests `limit+1` to detect truncation. Covered by tests — run them after touching it.
- Entries are returned as `{streams: Labels[], entries: {t: ns-string, s: streamIdx, l: line}[]}`; timestamps stay strings (ns exceeds JS number precision).
- Storage: SQLite in the app data dir (`store.rs`: profiles, saved_queries, history). Secrets are never in SQLite or JS state after save — OS keychain via `keyring` v3 (`secrets.rs`), cached in `AppState`. In Rust keep them as `secrets::Secret` (`Zeroizing<String>`, wiped on drop); wrap secrets arriving from commands right away.
- Frontend: `src/routes/+page.svelte` owns app state and wires components in `src/lib/components/`. UI prefs persist in `localStorage` (`lokilog.*` keys).
- Query builder (`src/lib/logql/builder.ts`) supports a LogQL subset; `parseLogQL` must return `null` for anything it can't round-trip exactly, so switching to the builder never silently changes a query.
- Field names parsed from lines (`src/lib/fields.ts`) mimic Loki's `| json` / `| logfmt` naming (nested keys joined with `_`, invalid chars → `_`) so clicking a field produces a valid filter.

## Conventions and gotchas

- Commits and PR titles use [Conventional Commits](https://www.conventionalcommits.org): `type(scope)!: description` in English, imperative, lowercase after the colon. Types: `feat`, `fix`, `perf`, `docs`, `refactor`, `test`, `ci`, `build`, `chore`, `style`, `revert`; dependency updates `chore(deps):`; `!` or a `BREAKING CHANGE:` footer for breaking changes. Split unrelated changes into separate commits (one type each). Subjects become the release notes (`scripts/release-notes.sh` groups them by type; `pr-title.yml` checks PR titles), so write them as changelog entries, e.g. `feat: add live update`, `fix(table): keep scroll position`.
- UI is bilingual: English is the default and source language (`src/lib/i18n/en.ts`), Polish is a translation (`pl.ts`, typed against `en`). Never hard-code user-facing text — add a key to both files and use `t()` / `tn()` (plurals). Code, identifiers and comments are in English.
- Locale: preference "system" (default) or explicit; the OS language comes from Rust (`system_locale`, `sys-locale` crate) because `navigator.language` in WKWebView reflects the bundle, not the OS. The macOS app menu (`menu.rs`) is rebuilt with translated labels via `set_menu_labels` whenever the locale changes; menu items emit a `menu` event (`settings` / `connections`) handled in `+page.svelte`.
- Security: the webview runs under a strict CSP (`tauri.conf.json`; `style-src` keeps `'unsafe-inline'` for CodeMirror/Svelte, hence `dangerousDisableAssetCspModification`). The webview has no network access — new external resources or `fetch` calls will be blocked; go through Rust. A stored secret is bound to the origin of its profile URL (`save_profile`, `grafana_datasources` return `secret_reentry` when the origin changes). Profile URLs must be http(s) without userinfo (`loki::parse_base_url`). TLS: a profile may add its own CA (`ca_cert`, PEM in SQLite) on top of the system roots (`tls_certs_merge`), or turn verification off (`tls_insecure`, takes precedence); see `AppState::http`. SQLite runs with `secure_delete`; clearing history also `VACUUM`s.
- Third-party GitHub Actions are pinned to commit SHAs (Dependabot updates them); don't switch back to tags.
- Backend errors are typed variants in `error.rs`, serialized as `{code, message, status, detail}`; add an `error.<code>` key to both locales when adding a variant.
- Large result arrays use `$state.raw` — deep proxies on 100k rows are slow.
- Don't use `window.prompt/confirm/alert` (unreliable in WKWebView/WebView2); use inline UI (see save/delete confirmations).
- Global shortcuts in `+page.svelte` skip events with `defaultPrevented`, so CodeMirror keymaps (Enter, ⌘F) win when an editor is focused.
- Crate versions: `reqwest` 0.13 (feature `rustls`, not `rustls-tls`), `keyring` 3 (v4 has a different API).
- Releases: a `vX.Y.Z` tag runs `.github/workflows/release.yml` (universal signed + notarized dmg, GitHub release, Homebrew cask in `thom-ek/homebrew-tap`; Windows/winget behind repo variable `ENABLE_WINDOWS_RELEASE`). The app version lives in `package.json` (`tauri.conf.json` points to it) and must match `Cargo.toml`. Setup and store plans: `docs/RELEASING.md`.
- `src-tauri/tauri.windows.conf.json` overrides `copyright` with ASCII "Muszynski": WiX 3 (MSI) uses code page 1252, which has no `ń`, and fails with `LGHT0311`. Keep Windows bundle strings (including `publisher`, currently "UnionNet") within cp1252.
- Never commit signing material or personal identities (certs, `.p8`, Team ID) — locally in `.env.local`, in CI as secrets of the `release` environment.
- App icons are generated from `src-tauri/icons/app-icon.svg`: `npx tauri icon src-tauri/icons/app-icon.svg`, then delete the generated `android/` and `ios/` dirs (desktop only).
- Use `#lib/...` imports (subpath imports in `package.json`; SvelteKit 3 removed `$lib`) with explicit extensions (`#lib/api.ts`, `#lib/i18n/index.svelte.ts`); TypeScript does not probe extensions for them. SvelteKit config lives in `vite.config.js` (`sveltekit({...})`), there is no `svelte.config.js`. CSS variables for colors live in `src/app.css` (light + dark).
