# Privacy notice

Afterbattle has no developer-operated backend, telemetry, advertising, analytics, account registration, cloud AI, or automatic crash upload. Core tracking works offline.

## Local files read

After explicit approval of a World of Tanks installation, the Rust backend may read:

- stable `.wotreplay` files inside the canonical `replays` directory, reading only bounded declared metadata/result JSON blocks with a 64 MiB per-file limit;
- bounded appended portions of the canonical `python.log`, looking only for supported `sessionStats` records.

The frontend never receives raw file contents. Afterbattle does not read garage data, credits, gold, bonds, chat, screenshots, or unrelated files. A native watcher is combined with a periodic recovery scan. Unsupported or ambiguous data becomes partial/N/A and is not guessed.

## Local storage

SQLite stores normalized battle metadata, optional combat metrics, sessions, feedback inputs, language, timeout, and non-sensitive replay processing state. The processing state contains a one-way source-path key, size, mtime, block count, and content fingerprint. It does **not** store raw replay bytes, raw log records, raw API responses, the full WoT path, filenames, or account identifiers.

Windows Credential Manager stores the approved WoT path and, only when individually configured, the Tomato.gg profile/key and Wargaming standalone `application_id`. Secret or identifying credential values are never returned to the frontend; it receives status booleans and the game folder display name only.

## Optional network requests

All network features are off by default:

- Tomato.gg: a user-provided `tmgg_` key is sent only to `https://api.tomato.gg` over HTTPS.
- XVM: after separate opt-in, a static expected-values file is requested only from `https://static.modxvm.com/wn8-data-exp/json/wg/wn8exp.json`, at most once per day. No player or battle identifier is sent.
- A Wargaming standalone `application_id` can be stored for future public aggregate lookups; the current local tracker does not require it and never accepts an OAuth access token.

Redirects are disabled, response sizes and timeouts are bounded, and the WebView itself has no internet permission.

## Export

The session export excludes nickname, account ID, credentials, full paths, local fingerprints/arena IDs, session UUIDs, exact timestamps, vehicle IDs/names, and map names. It includes duration, performance statistics, quality labels, and feedback. Review it before publishing because a rare statistical sequence may still be recognizable to someone who already knows the session.

## Deletion

**Delete all local data** first stops access to the configured source, then removes the WoT path, Tomato.gg profile/key, and Wargaming `application_id` from Credential Manager. It transactionally deletes replay processing state, battles, sessions, and profile/history settings, then truncates the WAL and vacuums the database. Language and inactivity preferences remain. Files owned by World of Tanks are never modified or deleted.

Same-user malware or a fully compromised Windows account can still access process memory, local files, or OS credentials; that is outside the protection a same-user desktop app can provide.
