# Wydawanie wersji

[English](RELEASING.md) · **Polski**

Wydania buduje GitHub Actions (`.github/workflows/release.yml`) po wypchnięciu tagu `vX.Y.Z`:

1. sprawdza, czy tag zgadza się z wersją w `package.json` i `src-tauri/Cargo.toml`, uruchamia testy;
2. tworzy szkic wydania na GitHubie; notatki powstają z commitów od poprzedniego tagu (`scripts/release-notes.sh`);
3. buduje uniwersalny (Apple Silicon + Intel) `.dmg` dla macOS, podpisany Developer ID i notaryzowany;
4. publikuje wydanie;
5. aktualizuje cask w [`thom-ek/homebrew-tap`](https://github.com/thom-ek/homebrew-tap).

Budowanie dla Windows i zgłoszenia do winget są przygotowane, ale wyłączone (etap 2, patrz niżej).
Tagi z sufiksem (`v1.2.0-beta.1`) stają się pre-release i pomijają Homebrew/winget.

Żadne materiały do podpisywania nie trafiają do repozytorium. Lokalnie tożsamość do podpisu jest
w `.env.local` (ignorowany przez git, patrz `.env.example`); w CI wszystko pochodzi z sekretów
środowiska `release`.

## Wydanie wersji

```sh
scripts/release.sh 0.2.0      # podbija package.json + Cargo.toml (+ pliki lock), commit, tag v0.2.0
git push --follow-tags
```

Notatki wydania to lista commitów od poprzedniego tagu (wydanie stabilne porównywane jest
z poprzednim stabilnym), pogrupowana według typu z [Conventional Commits](https://www.conventionalcommits.org):

| Tytuł | Sekcja |
| --- | --- |
| `feat!: …`, `fix(x)!: …` albo stopka `BREAKING CHANGE:` | ⚠️ Breaking changes |
| `feat: …` / `fix: …` / `perf: …` / `docs: …` | Features / Fixes / Performance / Documentation |
| `chore(deps): …`, `deps: …`, wszystko od Dependabota | Dependencies |
| `refactor` `test` `ci` `build` `chore` `style` `revert` | Maintenance |
| bez typu | Other changes |

Zakres (`fix(table): …`) jest pogrubiony. Commity podbijające wersję i merge są pomijane.
Tytuły commitów pisz więc tak, jak mają wyglądać w changelogu. Tytuły PR-ów sprawdza
`.github/workflows/pr-title.yml` (przy squash merge stają się tytułem commita), a Dependabot
używa `chore(deps):`.
`release.sh` pokazuje podgląd; `scripts/release-notes.sh vX.Y.Z` generuje go dla dowolnego tagu.
Notatki opublikowanego wydania można poprawić na GitHubie.

Próba na sucho (build, podpis, notaryzacja, artefakty workflow — bez wydania): *Actions → Release → Run workflow*.

## Jednorazowa konfiguracja

### 1. Certyfikat Developer ID

W Xcode (*Settings → Accounts → Manage Certificates*) lub na developer.apple.com utwórz certyfikat
**Developer ID Application**. Wyeksportuj go z Pęku kluczy jako `.p12` z hasłem, a potem:

```sh
base64 -i DeveloperID.p12 | pbcopy          # → sekret APPLE_CERTIFICATE
security find-identity -v -p codesigning    # → sekret APPLE_SIGNING_IDENTITY, np. "Developer ID Application: Imię (TEAMID)"
```

Usuń potem plik `.p12` (albo trzymaj go poza repozytorium — `*.p12` i tak jest w `.gitignore`).

### 2. Klucz App Store Connect API (notaryzacja)

App Store Connect → *Users and Access → Integrations → App Store Connect API* → wygeneruj klucz z rolą
**Developer**. Zapisz **Issuer ID** i **Key ID**, pobierz `AuthKey_<KEYID>.p8` (można go pobrać tylko raz).
Ten sam klucz posłuży później do wysyłania buildów do Mac App Store.

### 3. Środowisko GitHub `release`

*Settings → Environments → New environment* `release`. W *Deployment branches and tags* zezwól na tagi `v*`
i gałąź `main` (dla prób na sucho). Dodaj sekrety środowiska:

| Sekret | Wartość |
|---|---|
| `APPLE_CERTIFICATE` | `.p12` w base64 |
| `APPLE_CERTIFICATE_PASSWORD` | hasło eksportu `.p12` |
| `APPLE_SIGNING_IDENTITY` | `Developer ID Application: Imię (TEAMID)` |
| `APPLE_API_ISSUER` | Issuer ID |
| `APPLE_API_KEY` | Key ID |
| `APPLE_API_PRIVATE_KEY` | cała zawartość `AuthKey_<KEYID>.p8` |
| `HOMEBREW_TAP_TOKEN` | patrz niżej |
| `WINGET_TOKEN` | etap 2, patrz [`packaging/winget/README.md`](../packaging/winget/README.md) |

### 4. Tap Homebrew

Utwórz publiczne repozytorium `thom-ek/homebrew-tap` (z dowolnym pierwszym commitem, np. README).
Utwórz fine-grained personal access token ograniczony do tego repozytorium z uprawnieniem
*Contents: Read and write* i zapisz go jako `HOMEBREW_TAP_TOKEN`. Workflow generuje tam `Casks/lokilog.rb`
z szablonu [`packaging/homebrew/lokilog.rb`](../packaging/homebrew/lokilog.rb). Instalacja:

```sh
brew install --cask thom-ek/tap/lokilog
```

### 5. Ustawienia bezpieczeństwa repozytorium

*Settings → Code security*: włącz **Secret scanning** i **Push protection** (darmowe dla publicznych
repozytoriów) oraz alerty Dependabota. CI dodatkowo uruchamia `gitleaks` przy każdym pushu i pull requeście.

## Etap 2

### Windows + winget

1. Ustaw zmienną repozytorium `ENABLE_WINDOWS_RELEASE` na `true` i przetestuj instalatory z próby na sucho.
2. Pierwsze (ręczne) zgłoszenie do winget: [`packaging/winget/README.md`](../packaging/winget/README.md).
3. Dodaj podpisywanie kodu (np. Azure Trusted Signing przez `bundle.windows.signCommand` w `tauri.conf.json`).

### Mac App Store

- Zostaw identyfikator `com.unionnet.lokilog` — od niego zależą katalog danych aplikacji i nazwa usługi
  w pęku kluczy; zarejestruj go jako App ID na koncie deweloperskim.
- Potrzebne są certyfikaty **Apple Distribution** i **Mac Installer Distribution** oraz profil
  provisioningowy Mac App Store.
- Aplikacja musi działać w sandboksie: plik entitlements z `com.apple.security.app-sandbox`
  i `com.apple.security.network.client`. Katalog danych i pęk kluczy działają w sandboksie.
- Bez własnego mechanizmu aktualizacji (nie jest używany — aktualizacje dają Homebrew/winget/sklepy).
- Dodaj osobną konfigurację (np. `src-tauri/tauri.appstore.conf.json`, łączoną przez `--config`)
  z entitlements i profilem, zbuduj `.app`, spakuj przez `productbuild --sign "3rd Party Mac Developer
  Installer: …"` i wyślij `xcrun altool --upload-app` (lub Transporterem) z kluczem API.

### Microsoft Store

Sklep przyjmuje instalatory MSI/EXE, więc build Windows z tego pipeline'u można zgłosić przez Partner Center,
gdy będzie podpisany.
