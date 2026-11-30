# LokiLog

[English](README.md) · **Polski**

Desktopowa przeglądarka logów z Grafana Loki dla macOS i Windows (Tauri 2 + Rust + Svelte 5).

- **Widok tabeli** w stylu Kibany: kolumny z etykiet i pól, panel szczegółów, filtrowanie jednym kliknięciem (⊕/⊖), zmiana szerokości kolumn.
- **Widok tekstowy** (CodeMirror): wszystkie linie jako tekst, `⌘F`/`Ctrl+F` z regexem, kolorowanie poziomów logów.
- **Kreator zapytań** dla osób, które nie znają LogQL, oraz edytor LogQL z podpowiedziami etykiet i wartości. Przełączanie między nimi w obie strony.
- **Histogram** liczby logów; zaznaczenie myszą zawęża zakres czasu.
- **Zakresy czasu**: presety (5 min … 7 dni, dzisiaj, wczoraj) i zakres bezwzględny.
- **Aktualizacja na żywo**: przycisk na pasku narzędzi co 5 sekund pobiera nowe wpisy, gdy zakres czasu kończy się teraz; gdy przewiniesz listę, czytane wpisy zostają na miejscu.
- **Zapisane filtry** (zapytanie + zakres + połączenie) i historia zapytań (z możliwością wyczyszczenia).
- **Połączenia**: bezpośrednio do Loki (bez auth / Basic / Bearer, `X-Scope-OrgID`) albo przez Grafanę (proxy źródła danych, token konta serwisowego lub login). Hasła i tokeny są w pęku kluczy macOS / Menedżerze poświadczeń Windows. Dla serwerów podpisanych wewnętrznym CA dodaj do połączenia certyfikat tego CA (PEM) zamiast wyłączać weryfikację TLS.
- **Języki interfejsu**: angielski i polski. Domyślnie aplikacja używa języka systemu operacyjnego (dla innego niż polski — angielskiego); można to zmienić w Ustawieniach.

## Instalacja

**macOS** (Homebrew):

```sh
brew install --cask thom-ek/tap/lokilog
```

Albo pobierz `.dmg` z [GitHub Releases](https://github.com/thom-ek/lokilog/releases) — to build uniwersalny (Apple Silicon + Intel), podpisany i notaryzowany.

**Windows**: wkrótce (instalatory w GitHub Releases i `winget install UnionNet.LokiLog`).

## Skróty

| Skrót | Akcja |
|---|---|
| `⌘↵` / `Enter` w edytorze | Uruchom zapytanie (`Shift+Enter` — nowa linia) |
| `⌘F` | Szukaj (w tabeli: filtr wyników; w tekście: panel wyszukiwania) |
| `⌘S` | Zapisz filtr |
| `⌘,` | Ustawienia (na macOS także w menu aplikacji LokiLog) |
| `⌘K` | Połączenia (na macOS także w menu aplikacji LokiLog) |
| `⌘N` | Nowe połączenie (na macOS także w menu Plik) |
| `⌘1` / `⌘2` | Tabela / Tekst |
| `↑` / `↓` | Poprzedni / następny wpis w tabeli |
| `Esc` | Zamknij panel szczegółów |

Na Windows zamiast `⌘` używaj `Ctrl`.

Szerokość kolumn i lewego panelu zmienia się, przeciągając ich krawędź. Dwuklik na krawędzi kolumny dopasowuje ją do zawartości, a na krawędzi panelu przywraca domyślną szerokość.

## Rozwój

Wymagania: Node 20+, Rust (stable), [zależności Tauri](https://tauri.app/start/prerequisites/).

```sh
npm install
npm run tauri dev
```

Lokalne Loki i Grafana z generatorem przykładowych logów (JSON, logfmt, tekst):

```sh
docker compose -f dev/docker-compose.yml up -d
```

- bezpośrednio: `http://localhost:3100`, bez uwierzytelniania
- przez Grafanę: `http://localhost:3000`, Basic `admin` / `admin`, źródło danych `loki`

Testy:

```sh
npm test                                   # builder/parser LogQL, parsowanie pól
npm run check                              # svelte-check (sprawdza też kompletność tłumaczeń)
cd src-tauri && cargo test                 # klient Loki (mock), magazyn
cd src-tauri && cargo test -- --ignored    # test integracyjny z dev/docker-compose.yml
cd src-tauri && cargo audit                # zgłoszenia RustSec (brew install cargo-audit)
```

## Budowanie

```sh
npm run tauri build
```

Na macOS powstaje `.app` / `.dmg`, na Windows `.msi` / instalator NSIS (`src-tauri/target/release/bundle/`). Każdą platformę trzeba budować na niej samej (albo w CI, np. `tauri-apps/tauri-action`). Dystrybucja na macOS poza swoim komputerem wymaga podpisu i notaryzacji (Apple Developer ID).

Podpisany build macOS (`.app` + `.dmg`):

```sh
cp .env.example .env.local   # raz; ustaw APPLE_SIGNING_IDENTITY (nigdy nie trafia do repo)
npm run build:mac
```

Podpisuje tożsamością z `.env.local` (lista: `security find-identity -v -p codesigning`); notaryzacja tylko wtedy, gdy ustawione są opcjonalne zmienne `APPLE_API_*`. `CI=true` pomija ustawianie układu okna DMG (AppleScript w Finderze), które często kończy się błędem „couldn't unmount … zasoby są używane”. Otwórz `.dmg` z `src-tauri/target/release/bundle/dmg/` i przeciągnij LokiLog do Aplikacji. Stały podpis sprawia też, że pęk kluczy nie pyta ponownie o dostęp po każdej aktualizacji.

Oficjalne wydania buduje GitHub Actions — patrz [docs/RELEASING.pl.md](docs/RELEASING.pl.md).

## Tłumaczenia

Teksty interfejsu są w `src/lib/i18n/`. Źródłem jest `en.ts`; pozostałe języki (`pl.ts`) są typowane względem niego, więc brakujący klucz kończy się błędem `npm run check`. Nowy język: dodaj plik na wzór `pl.ts` i zarejestruj go w `index.svelte.ts`.

## Struktura

```
src-tauri/src/
  loki.rs       klient HTTP Loki/Grafana, paginacja query_range, histogram
  store.rs      SQLite: profile, zapisane zapytania, historia
  secrets.rs    hasła/tokeny w systemowym magazynie poświadczeń
  commands.rs   komendy Tauri wywoływane z UI
  error.rs      błędy przekazywane do UI jako kody (tłumaczone we frontendzie)
src/lib/
  i18n/         tłumaczenia (en, pl)
  logql/        model kreatora ⇄ LogQL, podświetlanie i podpowiedzi
  fields.ts     parsowanie pól (JSON/logfmt), poziomy logów, statystyki pól
  components/   widoki (tabela, tekst, histogram, kreator, …)
src/routes/+page.svelte   główny ekran
```

## Licencja

[MIT](LICENSE) © UnionNet Tomasz Muszyński
