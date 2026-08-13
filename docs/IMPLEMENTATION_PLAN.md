# MVP implementation plan

## Agreed scope

- Windows 10 1803+ and Windows 11 x64;
- Polish and English;
- random battles only;
- Tomato.gg mod and documented API when an account-issued `tmgg_` key is available;
- local replay ingestion as the privacy-preserving fallback, with narrowly scoped session-stat deltas from `python.log` only when needed;
- local analysis and storage;
- one-hour inactivity timeout or manual session end;
- anonymous export;
- Apache-2.0 open source;
- security as a release gate.

## Milestones

- [x] Verify Tomato.gg/Wargaming data boundaries.
- [x] Define product scope, privacy model, and feedback philosophy.
- [x] Create Tauri/Rust/React foundation.
- [x] Add Credential Manager, strict API client, SQLite, and session lifecycle.
- [x] Add deterministic feedback engine and PL/EN interface.
- [x] Add anonymous export and complete local deletion.
- [x] Confirm that local `.wotreplay` headers expose battle time, vehicle, map, mode, client version, and roster metadata.
- [x] Confirm that the WoT session-stat stream contains cumulative damage, assistance, blocked damage, frags, result, survival, XP, and economy fields.
- [x] Implement a read-only replay directory watcher with explicit path selection and file-size/time stability checks.
- [x] Parse bounded replay metadata/result blocks and transactionally upgrade Partial records to Full using `arenaUniqueID` deduplication.
- [x] Add explicit integrity reporting and transactional, idempotent cleanup for certain legacy duplicates and empty ended sessions.
- [x] Implement a bounded session-stat delta parser without persisting unrelated `python.log` contents.
- [x] Correlate replay metadata and session-stat deltas into the existing normalized battle model.
- [ ] Validate normalization against captured test-profile rows.
- [ ] Complete interactive Windows alpha test.
- [ ] Review feedback after several real sessions.
- [ ] Confirm public API use expectations with Tomato.gg.
- [ ] Configure protected CI, SBOM, updater signing, and Authenticode.
- [ ] Publish community beta only after the security release gate passes.
