# Attempts and Conversion v1 end-to-end audit

## 1. Audit status

**Status: STOPPED — BLOCKER FOUND.**

This is a research/audit artifact, not a production contract. The audit was
performed on branch `feature/replay-analytics-alpha-0.2` at base HEAD
`11ba50a9d5baf11439ed9a9284c4039d532e6a5b`. Production code, production
SQLite, replay files, cache, and application settings were not modified.

The baseline validation passed before source inspection:

- frontend: 155 tests passed;
- frontend production build: passed;
- Rust formatting: passed;
- Rust Clippy with warnings denied: passed;
- backend: 320 tests passed;
- the two pre-existing destructive cleanup tests remained the only ignored
  tests.

The audit then found one contract-level coverage error. Per the R0.2g stop
rule, real-copy migration, full replay corpus execution, native visual checks,
and performance measurements were not started.

## 2. Checkpoint scope

The expected checkpoints are present in history:

| Checkpoint | Commit |
|---|---|
| R0.2c raw data pipeline | `fbc5a1bd541a4f474bf313d15ec4155bd823090c` |
| R0.2d read-only engine | `612b3e7a1f673e092f4321214e8ae7c8e10321f0` |
| R0.2e backend API | `f5559ad3ca935dc49dfd70d01b54569d4077f8df` |
| R0.2f frontend/UI | `11ba50a9d5baf11439ed9a9284c4039d532e6a5b` |

The inspected chain is:

```text
.wotreplay
  -> replay parser 6
  -> feature schema 2
  -> SQLite user_version 8
  -> legacy-replay-reconciliation-v1
  -> narrow storage projection
  -> attempts-conversion-v1 engine
  -> backend DTO
  -> local Tauri commands
  -> TypeScript runtime validation
  -> Session UI
```

## 3. Version and provenance chain

| Contract | Inspected version | Result |
|---|---|---|
| Replay parser | 6 | confirmed |
| Feature schema | 2 | confirmed for newly parsed Full results |
| SQLite schema | 8 | confirmed in migration and fresh-database test |
| WN8 | `wn8-standard-v1` | regression tests passed |
| Battle Pace | `battle-pace-context-v1` | regression tests passed |
| Challenges | `vehicle-challenge-v1` | regression tests passed |
| Attempts and Conversion | `attempts-conversion-v1` | confirmed |

Parser 6 retains `final-frags-v1`, reads the four new counters only from the
canonical personal results object, preserves valid zero, and maps missing,
wrong-type, negative, overflowed, or over-limit values to `None`. It does not
fall back from `directEnemyHits` to broad `directHits`, or from
`piercingEnemyHits` to broad `piercings`.

Feature schema 2 is additive. Core WN8, Battle Pace, and challenge consumers
explicitly accept schema 1 or 2. Attempts and Conversion requires exactly
schema 2. Unknown schemas fail closed.

SQLite v8 adds four nullable integer columns with no default and no SQL
backfill. The v7-to-v8 change is transactional and runs integrity and foreign
key checks before commit. Parser bounds are enforced by parsing and engine
eligibility; the SQLite checks enforce non-negativity.

Legacy reconciliation explicitly selects parser versions 2, 3, 4, and 5.
Null, negative, 0, 1, 6, and future versions are excluded. Reprocessing needs
an existing replay-file association and a readable source. Successful
reprocessing updates one logical row; missing, corrupt, or conflicting input
preserves prior data. Existing tests confirm exactly-once behavior and a
second-run no-op.

## 4. Raw-field lineage

All raw values below are final server-reported scalar facts from the own-player
object in the second replay JSON block.

| Raw path | Parser/domain | Range and null/zero semantics | SQLite | Engine/DTO/UI |
|---|---|---|---|---|
| `P.shots` | bounded integer -> `Battle.shots: Option<i64>` | 0..=2000; missing/malformed -> null; zero valid | `shots` | denominator; `rawSums.shots`; “Shots” / “Strzały” |
| `P.directEnemyHits` | strict integer -> `Battle.direct_enemy_hits` | 0..=2000; missing/malformed -> null; zero valid | `direct_enemy_hits` | enemy-hit numerator; `directEnemyHits`; “Enemy hits” / “Trafienia przeciwników” |
| `P.directTeamHits` | strict integer -> `Battle.direct_team_hits` | 0..=2000; missing/malformed -> null; zero valid | `direct_team_hits` | diagnostic sum only; `directTeamHits`; team-hit label |
| `P.piercingEnemyHits` | strict integer -> `Battle.piercing_enemy_hits` | 0..=2000; missing/malformed -> null; zero valid | `piercing_enemy_hits` | penetration numerator; `piercingEnemyHits`; “Penetrations” |
| `P.explosionHits` | strict integer -> `Battle.explosion_hits` | 0..=2000; missing/malformed -> null; zero valid | `explosion_hits` | separate diagnostic sum; never part of a rate |
| `P.damageDealt` | bounded integer -> `Battle.damage` | 0..=200000; missing/malformed -> null; zero valid | `damage` | adjacent optional sum; never a funnel stage |

Broad `P.directHits` remains `Battle.hits` and is used only to check
`directHits == directEnemyHits + directTeamHits`. Broad `P.piercings` remains
`Battle.penetrations` and is used only to check equality with
`piercingEnemyHits`. Team hits never enter the enemy-hit numerator. Explosion
hits never enter either ratio. Damage is rendered as a separate fact, outside
the ordered funnel.

## 5. Eligibility audit

The inspected precedence is deterministic:

1. `partial_replay`
2. `results_provenance_missing`
3. `parser_too_old`
4. `unsupported_schema`
5. `unsupported_mode`
6. `invalid_team_structure`
7. `vehicle_class_catalog_unavailable`
8. `vehicle_class_unknown`
9. `vehicle_class_conflict`
10. `unsupported_vehicle_mechanics`
11. `missing_counters`
12. `counter_out_of_range`
13. `counter_conflict`

Mode qualification requires Full replay results, parser at least 6, feature
schema exactly 2, `battleType=1`, `bonusType=1`, `gameplayID=ctf`, and 15
members in each of teams 1 and 2. Metadata extraction rejects missing or
non-1/2 team assignments. Vehicle identity must be positive and resolve from
one immutable catalog snapshot. Catalog unavailable, unknown, conflict, and
SPG each fail closed.

Each globally rejected row receives one first reason. Engine and DTO tests
confirm that the reason-count sum equals globally ineligible battles. The DTO,
TypeScript union, runtime validator, and translations contain the same ordered
13-code catalog. UI details filter out zero counts.

### BLOCKER AC-001 — metric-specific eligibility is collapsed

Severity: **BLOCKER** — incorrect coverage and avoidable data exclusion.

The frozen research contract defines metric-specific requirements:

- enemy hit rate needs shots, broad direct hits, direct enemy hits, and direct
  team hits;
- penetration rate additionally needs broad piercings and piercing enemy
  hits;
- explosion hits are a separate raw fact and are not required by either rate;
- damage has its own optional coverage.

The production engine instead evaluates one shared eligibility gate before
either rate. In `evaluate_with`, a row is rejected as `missing_counters` when
**any** of shots, direct enemy hits, direct team hits, piercing enemy hits, or
explosion hits is absent. A missing `piercingEnemyHits` therefore removes an
otherwise valid row from hit-rate coverage. A missing `explosionHits` removes
an otherwise valid row from both rates even though explosion hits are not a
rate input.

`analyze_with_resolver` then increments `hit_rate.eligible_battles` and
`penetration_rate.eligible_battles` together from that shared gate. Both rate
objects also receive the same global rejection map. Only zero-denominator
counts are independent.

Concrete counterexample:

```text
shots=10
directHits=6
directEnemyHits=6
directTeamHits=0
piercings=null
piercingEnemyHits=null
explosionHits=null
```

The enemy hit rate has complete, internally consistent inputs and should
contribute `6/10`. The current engine rejects the entire row as
`missing_counters`; hit-rate coverage and sums are therefore understated.

This is not a UI-only issue and cannot be accepted as a wording limitation.
It violates the per-metric coverage contract and the feature-freeze criterion
that coverage be correct.

## 6. Formula audit

For rows surviving the shared eligibility gate, the arithmetic itself is
correct:

```text
hit rate = sum(direct_enemy_hits) / sum(shots)
penetration rate = sum(piercing_enemy_hits) / sum(direct_enemy_hits)
```

The engine uses checked `i64` addition, aggregates integer sums before
division, rejects overflow, verifies finite results in `0.0..=1.0`, and returns
`None` for a zero aggregate denominator. It does not compute a mean of battle
ratios. Team hits, explosion hits, and damage remain outside the ratios.

Tests cover a sum-of-totals result different from a mean of ratios, zero shots,
zero direct enemy hits, zero penetrations, team hits, explosion hits greater
than shots, damage independent of the direct-hit funnel, controlled overflow,
and null damage without an invented zero.

The blocker is the set of rows admitted to each formula, not the formula after
admission.

## 7. Coverage audit

The response exposes selected, eligible, contributing, zero-denominator,
numerator, denominator, and value fields. Zero-shot and zero-direct-hit states
are separated correctly after global eligibility. Null and zero are preserved.

However, `eligibleBattles` is effectively global rather than metric-specific.
The two rate objects cannot express that a row is eligible for hit rate but
not penetration rate. This is the same AC-001 blocker, not a separate finding.

The backend DTO and TypeScript validator reject non-finite and out-of-range
values, selected/eligible mismatches, numerator above denominator, invalid
contract versions, invalid reason catalogs, and invalid null/denominator
pairing. Reports are not repaired by clamping.

## 8. Session and recent selection

Source inspection and tests confirm:

- session reports select every battle assigned to an existing session;
- a missing session returns `session_not_found`;
- an empty session returns an empty report with null rates;
- reporting uses read-only SQLite connections and does not change membership;
- recent 10/30/100 select the last N total rows ordered by
  `battle_time DESC, arena_id DESC`;
- eligibility is evaluated after selecting the window;
- older eligible rows do not backfill rejected rows;
- unsupported windows are rejected before storage access.

With a valid session ID, the UI exposes Session/10/30/100, defaults to Session,
and makes the session request first. Without a session ID, it exposes only
10/30/100, defaults to 10, and makes no session request. Request generations
prevent stale scope or stale session responses from replacing current data.

## 9. DTO, JSON, Tauri, and TypeScript boundary

The public shape is camelCase and contains only:

- `contractVersion`;
- `scope`;
- selected/eligible/ineligible counts;
- raw sums;
- hit-rate coverage;
- penetration-rate coverage;
- the complete ordered rejection catalog.

Rust `None` serializes to JSON null and numeric zero remains zero. Ratios are
unformatted fractions. No `N/A`, localized prose, percentages, player data,
replay path, arena identity, roster, or raw payload crosses the boundary.

The two Tauri commands are local and read-only:

- `get_attempts_conversion_session_report`;
- `get_attempts_conversion_recent_report`.

They take one catalog snapshot, execute one narrow query, invoke the engine,
and map the result. They do not persist the report, reprocess files, use
network access, or add Tauri capabilities.

The TypeScript boundary validates contract version, scope, supported windows,
safe non-negative integers, null/zero semantics, finite ratios, ordered reason
codes, and reason totals. Invalid reports become a sanitized
`report_invariant_violation`.

## 10. Error and privacy audit

Public errors are sanitized to:

- `session_not_found`;
- `invalid_window`;
- `database_error`;
- `report_invariant_violation`.

UI maps them to neutral localized messages and does not display the caught
backend message. The feature adds no network endpoint, telemetry, localStorage,
filesystem export, raw report logging, or write command. SQL arguments are
parameterized; recent windows are allow-listed before query execution.

No replay, database, cache, log, screenshot, dump, account ID, arena ID,
nickname, roster, token, secret, or private path was added or printed by this
audit.

## 11. UI semantics

The DOM presents an ordered three-stage factual funnel:

```text
Shots -> Enemy hits -> Penetrations
```

Damage is not a fourth stage. Team hits, explosion hits, and damage are
secondary facts. Rates use locale-aware formatting with one decimal place;
numeric zero renders as 0.0%/0,0%, and null renders as N/A. There is no
good/bad scoring or causal coaching.

Partial coverage, all-ineligible state, SPG-only N/A, loading, empty session,
empty recent, error, retry, scope changes, session changes, and stale responses
have automated component coverage. Rejection details show only nonzero counts.

Polish zero-denominator messages correctly cover singular, paucal, and plural
forms, including 1, 2, 5, 12, and 22. English correctly uses “1 battle … was”
and “N battles … were”.

### MINOR AC-002 — contributing-count sentence is not inflected

The rate card uses the static strings `Calculated from {count} battles` and
`Policzono z {count} bitew`. The existing test explicitly accepts
`Calculated from 1 battles`. This is a limited language defect and does not
change data or arithmetic, but it should be resolved or explicitly accepted
before release polish.

## 12. Accessibility and responsive review

Static inspection confirms native buttons, keyboard-operable segmented
controls, `aria-pressed` active state, a labelled control group, visible
focus styles, logical DOM order, semantic ordered-list funnel, status/alert
roles, and details/summary disclosure. N/A is text, not color-only information.
No flashing animation was introduced.

The specific native-window checks at 1366×768 with Windows scaling at 125%
were **not executed in this audit** because AC-001 triggered the mandatory
stop rule. They remain release-checklist items:

- no horizontal scrolling or clipping;
- Session/10/30/100 fits inside the card;
- headings do not overlap values;
- expanded reasons remain readable;
- the card does not dominate the Session page.

## 13. Fresh database path

Not rerun after AC-001 triggered STOP.

Existing automated evidence confirms a fresh database initializes at
`user_version=8`, the four columns are nullable without defaults, an empty
session returns an empty DTO, a missing session is controlled, and recent
queries are read-only. Frontend tests confirm empty recent behavior without an
active session. This evidence does not replace the requested full fresh-path
manual execution and is recorded as incomplete audit coverage.

## 14. Upgrade real-copy path

**Not executed.** The production database was not opened or copied, and its
hash was not requested or recorded. No migration or reconciliation was run on
user data. First-run reconciliation and second-run real-copy idempotence
therefore remain unverified in R0.2g.

Automated migration/reconciliation tests pass, including v7-to-v8 preservation,
transaction rollback, explicit parser cohort, source-required behavior,
exactly-once refresh, challenge/session preservation, and duplicate second
processing. These tests are supporting evidence only.

## 15. Full replay corpus audit

**Not rerun.** No local replay was opened during R0.2g.

The earlier frozen research artifact reported 1,239 files, 1,135 Full result
payloads, 103 Partial containers, one invalid container, 1,076 exact supported
Random 15v15 Full battles, 19 supported SPG battles, and 1,057 supported
non-SPG battles. Those historical anonymous figures establish field
provenance, but they do not count as a parser-6 end-to-end rerun.

## 16. Golden fixtures

Layer tests cover valid non-SPG, zero shots, zero direct hits, zero
penetrations, team hits, explosion hits, SPG, Partial, unsupported modes,
missing counters, conflicts, all-ineligible reports, and mixed eligibility.

No single checked-in fixture currently crosses the language boundary from one
raw replay structure through storage, engine, Rust DTO/JSON, TypeScript
validation, and final UI. Backend and frontend construct separate fixtures at
their respective boundaries. The requested cross-language golden-chain
execution was not added because production/test code changes are forbidden in
this audit and AC-001 triggered STOP.

This is an **OBSERVATION / test-evidence gap**, subordinate to AC-001.

## 17. Regression audit

The full automated suite passed. Dedicated tests confirm feature schema 1 and
2 remain equivalent for core WN8, Battle Pace, and challenge eligibility.
Existing outcome, draw/unknown, challenge progress, baseline cutoff, session
insight, trends, membership, history, and read-only digest tests passed.

No formula, expected-value data, outcome contract, Battle Pace threshold,
challenge rule, baseline window, or trend selection was modified by the
feature checkpoints inspected.

## 18. Performance observations

No timing benchmark was run after STOP. Static inspection shows:

- one parameterized SQLite query per report;
- one immutable vehicle-class snapshot per command;
- at most 100 recent rows, or all rows in one selected session;
- one in-memory linear aggregation pass;
- no N+1 query;
- no roster or raw JSON read;
- one request on initial render;
- one request per scope change;
- no simultaneous prefetch of all ranges;
- no automatic retry loop;
- component state retains only one report.

These are complexity observations, not device performance guarantees.

## 19. Findings

### BLOCKER

- **AC-001:** shared eligibility wrongly excludes otherwise valid hit-rate or
  penetration-rate observations when an unrelated counter is missing. This
  produces incorrect per-metric coverage and sums.

### MAJOR

- None independently established before mandatory STOP.

### MINOR

- **AC-002:** contributing-count sentence renders grammatically incorrect
  singular forms (`1 battles`, `1 bitew`).

### OBSERVATION

- SPG remains intentionally unsupported and shows N/A.
- No baseline or coaching is part of this factual report.
- A true raw-to-UI cross-language golden fixture is not checked in.
- Native 1366×768 at 125%, fresh-path execution, real-copy upgrade,
  reconciliation rerun, full parser-6 corpus scan, and timing measurements were
  not performed after the blocker triggered STOP.

## 20. Known limitations and release checklist

Before feature freeze:

1. Restore metric-specific eligibility and coverage without changing frozen
   formulas or raw provenance.
2. Add a regression where hit-rate inputs are complete but penetration or
   explosion inputs are missing; hit rate must still contribute.
3. Verify independent reason/coverage semantics across engine, DTO, runtime
   validation, and UI.
4. Decide whether to fix or explicitly accept AC-002.
5. Rerun this audit from fresh database through real-copy upgrade, second-run
   idempotence, parser-6 corpus, cross-layer fixtures, native responsive checks,
   and local timings.

## 21. Final verdict

**C. NO-GO — attempts-conversion-v1 is not ready for feature freeze.**

The raw parser, storage lineage, arithmetic, DTO shape, command safety, and UI
states are broadly coherent, but the current shared eligibility gate violates
the accepted per-metric coverage contract. No production fix was attempted in
this audit.
