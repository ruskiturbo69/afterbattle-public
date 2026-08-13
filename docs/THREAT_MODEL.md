# Threat model

Last reviewed: 2026-07-10.

## Security objectives and assets

Protect the approved filesystem boundary, normalized battle history, coaching integrity, Credential Manager entries, optional API credentials, database deletion guarantees, binaries, and release signing identities. Collect no economy, garage, chat, or unrelated filesystem data.

## Main threats and controls

### Malicious, partial, or changing game files

Replay/log input is untrusted. Risks include oversized or never-ending writes, malformed JSON/Python-like records, traversal/reparse targets, timestamp manipulation, event storms, format drift, and misleading numeric values.

Controls: canonical containment, regular-file checks, strict extension and known random-mode allowlist, two-observation replay stabilization, hard file/block/tail/record limits, boundary checks before allocation, bounded retries/cursor/caches/queues, numeric/time caps, `arenaUniqueID` deduplication with transactional provisional upsert, SHA-256 change detection, rotation priming, and nullable fields. The backend never exposes raw contents to the WebView.

Residual risk: TOCTOU between path validation and open cannot be eliminated completely with portable Rust filesystem APIs. A hostile same-user process that can continuously replace files inside the approved WoT directory may cause missed/partial records. It must not gain access outside the canonical allowlist.

### Incorrect correlation and harmful feedback

Controls: consume each log record once; queue deltas until stable replay arrival; match vehicle/order/time/count; mark multiple candidates ambiguous; require complete baseline samples; never convert missing data to zero; estimated WN8 is excluded from coaching.

Residual risk: upstream format changes or missing snapshots can reduce coverage. The alpha acceptance target (90% correlation where sessionStats exists) requires real Win10/Win11 playtest measurement after every supported WoT update.

### WebView compromise

Controls: bundled assets, restrictive CSP, frozen prototypes, no external frontend networking, no remote HTML/scripts, minimal Tauri capability, typed commands, no raw-file or secret-return command.

### Network and response attacks

Controls: network off by default; two compiled-in HTTPS origins; no redirects; connect/total timeouts; streamed hard byte limits; schema validation; no player identifiers sent to XVM; daily XVM attempt limit and single-flight.

### Secret or identifier disclosure

Controls: full path, optional profile/account config, and keys live in Windows Credential Manager. SQLite contains normalized pseudonymous battles only. No request logging, telemetry, environment secrets, crash upload, or secret-return IPC. Exports omit credentials, identifiers, fingerprints, UUIDs, paths, and exact times.

Residual risk: ordered tank/map data in an export may be recognizable. The UI and privacy notice require review before publication.

### Database, migration, or deletion failure

Controls: exact required-column validation, staged v1→v3 migration, constraints, transactions, evaluated `foreign_key_check`/`integrity_check` results, explicit idempotent legacy cleanup, rollback injection tests, secure deletion, WAL truncation, VACUUM, operation lock before deletion, and regression tests proving raw payload removal.

### Supply chain and updates

Controls: lockfiles, minimal dependencies, CI tests/Clippy/format, planned audits/SBOM/checksums, and required Authenticode plus Tauri updater signatures for public beta. Alpha has no updater and remains unsigned.

## Out of scope

- a compromised Windows account, administrator, or kernel;
- confidentiality of files already readable by same-user malware;
- Tomato.gg/Wargaming/XVM privacy outside requests made by Afterbattle;
- tactical positioning inference in MVP;
- a user intentionally publishing their own export.

Re-review before adding a custom WoT mod, updater, telemetry, crash reporting, arbitrary URL, new filesystem scope, authentication flow, or public release.
