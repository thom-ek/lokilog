# Releasing

**English** · [Polski](RELEASING.pl.md)

Releases are built by GitHub Actions (`.github/workflows/release.yml`) when a `vX.Y.Z` tag is pushed:

1. checks that the tag matches the version in `package.json` and `src-tauri/Cargo.toml`, runs the tests;
2. creates a draft GitHub release; the notes are built from the commits since the previous tag (`scripts/release-notes.sh`);
3. builds a universal (Apple Silicon + Intel) macOS `.dmg`, signed with Developer ID and notarized;
4. publishes the release;
5. updates the cask in [`thom-ek/homebrew-tap`](https://github.com/thom-ek/homebrew-tap).

Windows builds and winget submissions are prepared but disabled (stage 2, see below).
Tags with a suffix (`v1.2.0-beta.1`) become pre-releases and skip Homebrew/winget.

No signing material is ever stored in the repository. Locally the signing identity lives in
`.env.local` (git-ignored, see `.env.example`); in CI everything comes from secrets of the `release`
environment.

## Making a release

```sh
scripts/release.sh 0.2.0      # bumps package.json + Cargo.toml (+ lock files), commits, tags v0.2.0
git push --follow-tags
```

The release notes list the commits since the previous tag (a stable release is compared with the
previous stable one), grouped by their [Conventional Commits](https://www.conventionalcommits.org) type:

| Subject | Section |
| --- | --- |
| `feat!: …`, `fix(x)!: …` or a `BREAKING CHANGE:` footer | ⚠️ Breaking changes |
| `feat: …` / `fix: …` / `perf: …` / `docs: …` | Features / Fixes / Performance / Documentation |
| `chore(deps): …`, `deps: …`, anything from Dependabot | Dependencies |
| `refactor` `test` `ci` `build` `chore` `style` `revert` | Maintenance |
| no type | Other changes |

A scope (`fix(table): …`) is shown in bold. Version-bump and merge commits are left out.
So write commit subjects as you want them to read in the changelog. PR titles are checked by
`.github/workflows/pr-title.yml` (they become the commit subject on squash merge), and Dependabot
uses `chore(deps):`.
`release.sh` prints a preview; `scripts/release-notes.sh vX.Y.Z` regenerates it for any tag.
To change the notes of a published release, edit it on GitHub.

Dry run (build, sign, notarize, upload as workflow artifacts — no release): *Actions → Release → Run workflow*.

## One-time setup

### 1. Developer ID certificate

In Xcode (*Settings → Accounts → Manage Certificates*) or on developer.apple.com create a
**Developer ID Application** certificate. Export it from Keychain Access as `.p12` with a password, then:

```sh
base64 -i DeveloperID.p12 | pbcopy          # → secret APPLE_CERTIFICATE
security find-identity -v -p codesigning    # → secret APPLE_SIGNING_IDENTITY, e.g. "Developer ID Application: Name (TEAMID)"
```

Delete the `.p12` file afterwards (or keep it outside the repository — `*.p12` is git-ignored anyway).

### 2. App Store Connect API key (notarization)

App Store Connect → *Users and Access → Integrations → App Store Connect API* → generate a key with the
**Developer** role. Note the **Issuer ID** and **Key ID**, and download `AuthKey_<KEYID>.p8` (downloadable only once).
The same key will later be used to upload Mac App Store builds.

### 3. GitHub environment `release`

Repository *Settings → Environments → New environment* `release`. Under *Deployment branches and tags*
allow tags `v*` and the branch `main` (for dry runs). Add these environment secrets:

| Secret | Value |
|---|---|
| `APPLE_CERTIFICATE` | base64 of the `.p12` |
| `APPLE_CERTIFICATE_PASSWORD` | the `.p12` export password |
| `APPLE_SIGNING_IDENTITY` | `Developer ID Application: Name (TEAMID)` |
| `APPLE_API_ISSUER` | Issuer ID |
| `APPLE_API_KEY` | Key ID |
| `APPLE_API_PRIVATE_KEY` | full contents of `AuthKey_<KEYID>.p8` |
| `HOMEBREW_TAP_TOKEN` | see below |
| `WINGET_TOKEN` | stage 2, see [`packaging/winget/README.md`](../packaging/winget/README.md) |

### 4. Homebrew tap

Create a public repository `thom-ek/homebrew-tap` (with any initial commit, e.g. a README). Create a
fine-grained personal access token limited to that repository with *Contents: Read and write* and store it
as `HOMEBREW_TAP_TOKEN`. The workflow renders [`packaging/homebrew/lokilog.rb`](../packaging/homebrew/lokilog.rb)
into `Casks/lokilog.rb` there. Users install with:

```sh
brew install --cask thom-ek/tap/lokilog
```

### 5. Repository security settings

*Settings → Code security*: enable **Secret scanning** and **Push protection** (free for public repositories),
and Dependabot alerts. CI additionally runs `gitleaks` on every push and pull request.

## Stage 2

### Windows + winget

1. Set the repository variable `ENABLE_WINDOWS_RELEASE` to `true` and test the installers from a dry run.
2. Follow [`packaging/winget/README.md`](../packaging/winget/README.md) for the first (manual) winget submission.
3. Add code signing (e.g. Azure Trusted Signing through `bundle.windows.signCommand` in `tauri.conf.json`).

### Mac App Store

- Keep the bundle identifier `com.unionnet.lokilog` — the app data directory and the keychain service
  name are derived from it; register it as an App ID in the developer account.
- Needs an **Apple Distribution** certificate, a **Mac Installer Distribution** certificate and a Mac App Store
  provisioning profile.
- The app must be sandboxed: an entitlements file with `com.apple.security.app-sandbox` and
  `com.apple.security.network.client`. The app data directory and the keychain work inside the sandbox.
- No self-updater (none is used — updates come from Homebrew/winget/the stores).
- Add a separate config (e.g. `src-tauri/tauri.appstore.conf.json`, merged with `--config`) with the
  entitlements and provisioning profile, build the `.app`, wrap it with `productbuild --sign "3rd Party Mac
  Developer Installer: …"` and upload with `xcrun altool --upload-app` (or Transporter) using the API key.

### Microsoft Store

The Store accepts MSI/EXE installers, so the Windows build from this pipeline can be submitted through
Partner Center once it is signed.
