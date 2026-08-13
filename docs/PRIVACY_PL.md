# Prywatność prywatnej alphy

Afterbattle działa lokalnie. Nie ma telemetrii, konta użytkownika, chmurowej analizy ani własnego backendu.

Tracker odczytuje wyłącznie zatwierdzony katalog instalacji WoT, folder `replays` i ograniczone rekordy opcjonalnego `python.log`. Surowe replaye i logi nie są zapisywane w bazie ani przesyłane do frontendu. Baza, konfiguracja i cache expected values pozostają w `%APPDATA%\app.afterbattle.desktop`.

Jedynym domyślnym ruchem sieciowym związanym z WN8 jest istniejący updater do stałego endpointu XVM, z walidacją i cache offline. Tomato.gg oraz własny Wargaming `application_id` pozostają opcjonalne.

Raport diagnostyczny celowo wyklucza nick, account ID, arenaUniqueID, ścieżki, nazwy replayów, wyniki bitew, mapy, pojazdy, surowe błędy, bazę i dataset XVM. Zawiera tylko wersje, bezpieczne statusy, hashe snapshotu, liczności oraz wyniki kontroli integralności.
