# Afterbattle 0.1.0-alpha.1 — instrukcja prywatnego testu

## Zakres

Afterbattle jest lokalnym, nieoficjalnym trackerem losowych bitew World of Tanks dla Windows 10/11 x64. To niepodpisana prywatna alpha. Aplikacja nie ma telemetrii, konta, chmury ani automatycznych aktualizacji i nie jest powiązana z Wargaming ani XVM.

## Instalacja i SmartScreen

1. Sprawdź SHA-256 instalatora z `SHA256SUMS.txt`.
2. Uruchom instalator NSIS. Nie wymaga on Node.js, pnpm ani Rust.
3. Jeżeli SmartScreen ostrzeże o nierozpoznanej aplikacji, wybierz **Więcej informacji**, sprawdź nazwę `Afterbattle`, a następnie **Uruchom mimo to** tylko wtedy, gdy hash jest zgodny.
4. Instalator działa w trybie bieżącego użytkownika i tworzy wpis w menu Start.

## Pierwsze uruchomienie

- Przewodnik wyjaśnia granice prywatności, tray, status trackera i dane WN8.
- Zatwierdź wykryty główny folder WoT albo wskaż go ręcznie. Folder musi zawierać `WorldOfTanks.exe` i `replays`.
- Brak danych WN8 nie blokuje trackera. Połączenie jest potrzebne wyłącznie do kontrolowanej aktualizacji expected values XVM.
- Przewodnik można zamknąć bez konfiguracji i ponownie otworzyć w **Ustawienia → O aplikacji**.

## Pierwsza bitwa i sesja

1. Włącz zapisywanie replayów w WoT.
2. Pozostaw Afterbattle uruchomione i rozegraj bitwę losową.
3. Pierwszy replay automatycznie rozpocznie sesję.
4. `Partial` oznacza metadane bez kompletnych wyników. `Full` oznacza poprawny blok wyników.
5. `WN8 N/A` oznacza brak kwalifikujących się danych albo expected values; nie jest zerem.
6. Sesję zakończ przyciskiem lub pozostaw do timeoutu bezczynności.

Dashboard pokazuje tylko bieżącą sesję. Zakończone sesje i ich bitwy są dostępne w **Historia → Zobacz raport**.

## Tray i prawidłowe zamknięcie

Zamknięcie okna ukrywa aplikację w trayu. Aby całkowicie zatrzymać tracker, użyj **Quit/Wyjdź** w menu traya. Druga instancja nie uruchamia drugiego trackera — aktywuje istniejące okno.

## Offline

Tracker replayów i historia działają bez internetu. Jeżeli istnieje poprawny cache XVM, WN8 korzysta z niego offline. Bez cache WN8 pozostaje N/A, a replaye nadal są importowane.

## Diagnostyka i zgłoszenie błędu

W **Ustawienia → O aplikacji** wybierz **Kopiuj diagnostykę**, zapisz tekst jako `.json` i dołącz go wraz ze screenshotem oraz krótkim opisem kroków. Diagnostyka zawiera wyłącznie wersje, statusy, liczności i wyniki kontroli bazy.

Możesz wysłać:

- skopiowaną diagnostykę JSON;
- screenshot bez prywatnych danych;
- opis kroków, oczekiwany i rzeczywisty rezultat.

Nie wysyłaj bez osobnej prośby i świadomej zgody:

- `.wotreplay`, `python.log`, SQLite/WAL/SHM;
- całego katalogu AppData lub cache XVM;
- nicku, account ID, arenaUniqueID;
- tokenów, kluczy API ani danych Credential Managera.

## Kopia danych i aktualizacja

Przed testem aktualizacji zamknij Afterbattle również w trayu i skopiuj cały katalog:

```text
%APPDATA%\app.afterbattle.desktop
```

Zwykła instalacja nowszej wersji nad starszą powinna zachować bazę, ustawienia i cache, ponieważ identifier oraz app data dir pozostają stabilne. Odinstalowanie programu i ręczne usunięcie AppData to dwie różne operacje. Nie usuwaj AppData, jeżeli chcesz zachować historię.

## Odinstalowanie

Zamknij aplikację przez tray, a następnie odinstaluj ją w Windows. Dane lokalne mogą pozostać w AppData, aby umożliwić ponowną instalację. Usuń je ręcznie wyłącznie po wykonaniu kopii i tylko jeżeli naprawdę chcesz utracić historię.

Znane ograniczenia opisuje [KNOWN_ISSUES.md](KNOWN_ISSUES.md).
