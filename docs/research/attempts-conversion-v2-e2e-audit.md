# Attempts and Conversion v2 — final end-to-end audit

Research artifact. This document records a read-only audit of the frozen
`attempts-conversion-v2` contract. It is not a new product contract and does not
change runtime behavior.

## 1. Status

Status: **GO with one explicitly accepted MINOR finding**.

The audited implementation has zero BLOCKER findings and zero unresolved MAJOR
findings. AC-001, AC-002, exact reason invariants, a fresh database, a current
real-database copy, the available replay corpus, cross-layer serialization, and
the React presentation all passed. The feature is recommended for Alpha 0.2
feature freeze.

## 2. Branch and HEAD

- Branch: `feature/replay-analytics-alpha-0.2`
- Audited HEAD: `09eb95b8a89583edcaa9b23c1ec082df02b5cecc`
- Initial working tree: clean
- Production code changes made by this audit: none
- Final intended tracked change: this document only

## 3. Checkpoint history

All required checkpoints are ancestors of the audited HEAD:

| Checkpoint | Role |
| --- | --- |
| `fbc5a1bd541a4f474bf313d15ec4155bd823090c` | raw counters, parser 6, feature schema 2, SQLite 8 |
| `612b3e7a1f673e092f4321214e8ae7c8e10321f0` | v1 read-only engine |
| `f5559ad3ca935dc49dfd70d01b54569d4077f8df` | v1 backend API |
| `11ba50a9d5baf11439ed9a9284c4039d532e6a5b` | v1 UI |
| `c7ecac4e97173cd50c903659025f567d430b0187` | v1 NO-GO audit and frozen v2 contract |
| `0776229efffde1d1bba147954643b60be1a85173` | metric-specific v2 implementation |
| `09eb95b8a89583edcaa9b23c1ec082df02b5cecc` | exact missing/invalid reason invariants |

## 4. Historical v1 NO-GO

`attempts-conversion-v1-e2e-audit.md` remains unchanged. Its NO-GO verdict was
caused by a shared cohort/coverage model that could not honestly represent
independent availability of hit rate, penetration rate, and secondary facts.
The v2 implementation replaces that public contract rather than editing the
historical result.

## 5. Frozen v2 contract

The source of truth is
`docs/research/attempts-conversion-v2-contract.md`, unchanged by this audit.
The active contract is `attempts-conversion-v2`. It separates:

- common-context eligibility;
- hit-rate eligibility;
- penetration-rate eligibility;
- eligibility of each secondary fact.

One wording conflict exists in the audit request: it says an independently
out-of-range optional `shots` value rejects penetration. Section 6 of the
frozen contract explicitly says the opposite: optional `shots` is used only
when present and valid. The implementation follows the frozen source of truth.
This is recorded as an observation, not an implementation defect.

## 6. AC-001

The complete AC-001 matrix was generated in Rust, serialized as JSON, validated
by the production TypeScript parser, and asserted in a temporary React audit
harness. All twelve cases passed:

- missing piercing affects only penetration;
- missing explosion affects only the explosion fact;
- missing team hits affects only the team-hit fact;
- missing damage affects only the damage fact;
- missing shots rejects hit rate but not an otherwise valid penetration rate;
- missing direct enemy hits rejects both rates;
- zero shots is eligible with a zero denominator;
- zero direct hits with positive shots produces a true 0% hit rate and N/A
  penetration rate;
- piercing above direct enemy hits rejects only penetration;
- direct enemy hits above valid shots rejects both rate relations;
- invalid explosion affects only the explosion fact;
- mixed availability produces independent coverage without a false global
  cohort.

## 7. AC-002

The production rendering and tests preserve:

- PL: no text for 0, then `1 bitwy`, `2 bitew`, `5 bitew`, `12 bitew`,
  `22 bitew`;
- EN: no text for 0, then `1 battle`, `2 battles`.

Negative forms such as `2 bitwy`, `22 bitwy`, and `1 battles` are rejected by
tests. All ten common reasons and all three metric/fact reasons have PL and EN
presentation strings. Raw reason codes are not shown.

## 8. Exact reason-invariant blocker and correction

The previously identified blocker was acceptance of reports whose summary
`missingBattles` or `invalidBattles` did not exactly match the reason catalog.
HEAD `09eb95b8...` closes it at both Rust DTO construction and TypeScript runtime
validation.

The following reproductions were rejected:

1. `missing_counters=1`, `missingBattles=0`;
2. `missing_counters=0`, `missingBattles=1`;
3. `counter_conflict=1`, `invalidBattles=0`;
4. `counter_out_of_range=1`, `invalidBattles=0`;
5. no invalid reason, `invalidBattles=1`.

A valid combination was accepted. This was repeated for rate and fact shapes;
the catalogs also require exact length, order, uniqueness, and known codes.

## 9. Versions

| Component | Audited version |
| --- | --- |
| Replay parser | `6` |
| Feature schema | `2` |
| SQLite | `user_version=8` |
| Vehicle resolver | `vehicle-class-resolver-v1` |
| WN8 | `wn8-standard-v1` |
| Battle Pace | `battle-pace-context-v1` |
| Challenges | `vehicle-challenge-v1` |
| Attempts and Conversion | `attempts-conversion-v2` |

`final-frags-v1` remains active and continues to use `P.kills`, with exact
confirmation by `R[2].frags` when present and fail-closed conflict handling.

## 10. Data lineage

All raw values use `Option<i64>` in Rust and nullable SQLite `INTEGER`. The
storage read model retains `Option<i64>`. Public DTOs expose only checked
aggregates, not replay rows.

| Raw source | Domain/SQLite/read model | Engine limit | DTO/JSON/TS | UI label |
| --- | --- | --- | --- | --- |
| `P.shots` | `shots` / `shots` / `shots` | `0..=2000` | hit denominator sum | Shots / Strzały |
| `P.directEnemyHits` | `direct_enemy_hits` / same / same | `0..=2000` | hit numerator and penetration denominator | Enemy hits / Trafienia przeciwników |
| `P.directTeamHits` | `direct_team_hits` / same / same | `0..=2000` | independent fact sum | Team hits / Trafienia sojuszników |
| `P.piercingEnemyHits` | `piercing_enemy_hits` / same / same | `0..=2000` | penetration numerator sum | Penetrations / Penetracje |
| `P.explosionHits` | `explosion_hits` / same / same | `0..=2000` | independent fact sum | Explosion hits / Trafienia eksplozją |
| `P.damageDealt` | existing `damage` / `damage` / `damage_dealt` | `0..=200000` | independent fact sum | Damage / Obrażenia |

The parser performs checked numeric extraction. Missing, malformed, or
out-of-range replay values become null; a valid raw zero remains `Some(0)`.
Partial replay metadata does not acquire false zero values. Engine validation
also fails closed against corrupt or legacy database values.

Broad `directHits` and `piercings` remain separate legacy fields and never
replace their enemy-only counterparts. Team hits never enter hit rate.
Explosion hits enter no rate and may exceed shots. Damage is a fact, never a
conversion stage. No boundary coerces null to zero.

## 11. Common context

The engine checks, in order:

1. Full data quality;
2. results provenance;
3. parser version at least 6;
4. feature schema exactly 2;
5. `battleType=1`;
6. `bonusType=1`;
7. `gameplayID=ctf`;
8. exactly the supported two-team structure;
9. team identifiers 1 and 2;
10. initial sizes 15 and 15;
11. positive vehicle identifier;
12. catalog availability;
13. resolved class;
14. absence of class conflict;
15. non-SPG mechanics.

No attempts/conversion counter is consulted here. Team structure is derived
from team identifiers; unexpected additional identifiers fail closed.

The exact ordered common catalog is:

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

For every report, eligible plus ineligible equals selected, each rejected
battle receives its first single reason, and reason counts sum to ineligible.

## 12. Hit eligibility

Only `shots` and `direct_enemy_hits` participate. Missing either produces
`missing_counters`; values outside `0..=2000` produce
`counter_out_of_range`; enemy hits above shots produce `counter_conflict`.
Piercing, team, explosion, and damage fields cannot affect hit eligibility.

`shots=0` remains eligible, increments `zeroDenominatorBattles`, contributes
neither numerator nor denominator, and has no rejection reason. Positive
denominators contribute checked sums.

## 13. Penetration eligibility

Required inputs are `direct_enemy_hits` and `piercing_enemy_hits`. Missing
required data produces `missing_counters`; invalid required ranges produce
`counter_out_of_range`; piercing above direct enemy hits produces
`counter_conflict`.

`shots` is optional. A valid present value enables the cross-check
`direct_enemy_hits <= shots`; missing or independently invalid shots do not
remove penetration coverage, per the frozen contract. Direct enemy hits of zero
remain eligible and increment the penetration zero-denominator count.

## 14. Fact coverage

Each fact has its own selected/common/eligible/ineligible/contributing,
missing/invalid, sum, and reason catalog:

- `direct_team_hits`: `0..=2000`;
- `explosion_hits`: `0..=2000`, with no relation to shots;
- `damage_dealt`: `0..=200000`.

Null is missing, invalid range is invalid, and zero is a valid contribution.
When fact eligibility is zero, `valueSum` is null. When at least one valid
contribution sums to zero, `valueSum` is the numeric zero.

## 15. Reason catalogs

Every rate and fact exposes exactly thirteen ordered codes: the ten common
codes followed by:

11. `missing_counters`
12. `counter_out_of_range`
13. `counter_conflict`

There are no missing, duplicated, reordered, or unknown codes. Each ineligible
row has exactly one reason. Rust constructs the fixed catalog and TypeScript
requires the same exact shape.

## 16. Exact missing/invalid invariants

For hit rate, penetration rate, team hits, explosion hits, and damage:

```text
missingBattles = count(missing_counters)
invalidBattles = count(counter_out_of_range) + count(counter_conflict)
```

Rust uses checked addition and returns an invariant error on overflow.
TypeScript requires non-negative safe integers and exact equality. Neither
layer clamps, saturates, repairs, or interprets null/string/undefined as zero.

## 17. Formulas

The aggregate formulas are ratios of sums:

```text
hit rate = sum(direct_enemy_hits) / sum(shots)
penetration rate = sum(piercing_enemy_hits) / sum(direct_enemy_hits)
```

Only contributing rows enter sums. There is no mean of per-battle ratios, broad
counter fallback, inferred counter, performance grade, or coaching output.
Checked sums and finite `[0,1]` ratios fail closed.

## 18. Zero denominator

An eligible row with denominator zero increments
`zeroDenominatorBattles` but not `contributingBattles` and adds no sums. If the
aggregate denominator remains zero, the value is null and the UI displays N/A.
A positive denominator with zero numerator remains the true numeric 0% and is
rendered as `0.0%`/`0,0%`.

## 19. Session and recent scopes

Session queries return all battles for an existing session in stable
`battle_time DESC, arena_id DESC` order. A missing session returns the sanitized
`session_not_found`; an empty session returns a valid empty v2 report. The
public scope is `{ "type": "session", "sessionId": "..." }`; snake-case
`session_id` is rejected.

Recent queries validate the window before SQLite access and accept only
10/30/100. They first select exactly N newest records in stable order and then
evaluate eligibility, with no eligible-row backfill. The public scope is
`{ "type": "recent", "window": N }`.

All report storage access uses one read-only, `query_only=ON` connection and one
query. Repeated calls did not change session membership or any database digest.

## 20. DTO and JSON

The public shape contains only:

- `contractVersion`;
- `scope`;
- `selectedBattles`;
- `commonContext`;
- `hitRate`;
- `penetrationRate`;
- `facts`.

Serde produces camelCase. Null and valid zero remain distinct. There is no v1
`rawSums`, global v1 cohort, global reason catalog, backend N/A string, backend
percentage formatting, NaN, or infinity. Internal arena/vehicle keys used by
the engine are not exposed by the report DTO.

## 21. TypeScript validation

The production parser accepted Rust-generated valid v2 JSON and rejected:

- v1;
- snake-case session scope;
- missing common/rate/fact coverage;
- unknown, missing, duplicated, or reordered reasons;
- all exact missing/invalid mismatches;
- negative, fractional, or unsafe counts;
- NaN/infinity;
- inconsistent ratios and totals;
- false null-to-zero shapes.

Invalid input becomes the sanitized `report_invariant_violation` path. The
parser does not repair the payload.

## 22. UI semantics

The React UI displays two independent relations:

- Shots to Enemy hits, from hit-rate sums;
- Enemy hits to Penetrations, from penetration-rate sums.

Each has its own value, numerator/denominator, metric coverage, contributing
count, and local reasons. Common coverage is separate. Each fact has its own
coverage and N/A semantics. No v1 shared funnel/cohort, good/bad scoring,
causal diagnosis, or coaching remains.

The golden render showed hit `6 / 10` and `60.0%`, while penetration was N/A
with its own `0 / 0` aggregate and missing-counter explanation. That `0 / 0`
is a raw aggregate display beside an explicit N/A value, not a false 0% result.

## 23. Cross-layer golden fixture

Input: valid common context, shots 10, direct enemy hits 6, team hits 0,
piercing null, explosion hits 1, damage 2000.

The path was:

```text
Rust read model -> engine -> DTO -> serde JSON
-> production TypeScript parser -> React render
```

Observed:

- common 1/1;
- hit eligible/contributing 1, `6/10`, `0.6`;
- penetration ineligible 1, missing 1, null value;
- team sum 0, explosion sum 1, damage sum 2000;
- the missing reason appeared only under penetration;
- no false zero and no error state.

## 24. AC-001 matrix

| Case | Hit | Penetration | Affected fact |
| --- | --- | --- | --- |
| Missing piercing | unchanged | missing | none |
| Missing explosion | unchanged | unchanged | explosion missing |
| Missing team | unchanged | unchanged | team missing |
| Missing damage | unchanged | unchanged | damage missing |
| Missing shots | missing | eligible when required pair valid | none |
| Missing enemy hits | missing | missing | none |
| Zero shots | zero denominator | valid according to own inputs | none |
| Zero enemy hits | true 0% hit when shots > 0 | zero denominator | none |
| Piercing conflict | unchanged | conflict | none |
| Enemy hits above valid shots | conflict | cross-check conflict | none |
| Invalid explosion | unchanged | unchanged | explosion invalid |
| Mixed scope | independent | independent | independent |

All rows passed Rust, DTO/JSON, and production TypeScript validation. Relevant
presentation states passed React assertions.

## 25. Fresh database

A temporary database was created through the normal initializer:

- `user_version=8`;
- all four new columns nullable with no default;
- no battles;
- recent 10/30/100 returned valid empty v2 reports;
- an existing empty session returned a valid empty session report;
- a second initialization was a no-op;
- no crash and no false zero occurred.

The temporary database and harness were removed.

## 26. Upgrade and real-copy

No authentic v7 database was available in the approved local locations. The
audit did not manufacture one by downgrading a current database. The v7-to-v8
migration remains covered by the dedicated transactional regression test and
the previously accepted R0.2c-L rollout evidence. A full authentic-v7 run stays
on the release checklist.

A coherent current v8 copy was tested. Before and after:

- `integrity_check=ok`;
- `foreign_key_check` returned zero rows;
- battles: 609;
- sessions: 13;
- replay-file rows: 106;
- membership, outcome, WN8, Battle Pace, challenge, and baseline/trends digests
  were identical;
- the copy's file hash was identical.

Normal initialization on the current v8 copy required no migration or
reprocessing. Repeated reports were deterministic.

## 27. Current v2 reports

The real local vehicle-class catalog was loaded once and shared by each logical
report. Results are anonymous aggregates:

| Scope | Selected | Common eligible/ineligible | Hit eligible, sum, value | Pen eligible, sum, value |
| --- | ---: | ---: | --- | --- |
| Latest non-empty session | 7 | 2 / 5 | 2, `20/22`, 0.909091 | 2, `17/20`, 0.85 |
| Recent 10 | 10 | 4 / 6 | 4, `47/54`, 0.870370 | 4, `29/47`, 0.617021 |
| Recent 30 | 30 | 11 / 19 | 11, `150/198`, 0.757576 | 11, `110/150`, 0.733333 |
| Recent 100 | 100 | 66 / 34 | 66, `820/1006`, 0.815109 | 66, `612/820`, 0.746341 |

All rate missing/invalid counts were zero in these four current scopes. Recent
100 had 65 hit contributors plus one zero-shot row and 63 penetration
contributors plus three zero-enemy-hit rows.

Fact sums:

| Scope | Team hits | Explosion hits | Damage |
| --- | ---: | ---: | ---: |
| Session | 0 | 0 | 7,432 |
| Recent 10 | 0 | 0 | 11,014 |
| Recent 30 | 1 | 0 | 33,327 |
| Recent 100 | 3 | 2 | 211,235 |

Non-zero common reasons were partial replay (1 in each recent scope) and
unsupported vehicle mechanics (5 session/recent 10, 18 recent 30, 33 recent
100). The latest session's five exclusions were all unsupported mechanics.
Engine, DTO, handler, JSON, and TypeScript reports agreed; repeated digests
matched.

## 28. Full replay corpus

The available corpus has grown from the historical R0.1 baseline of 1,238
replays (1,135 Full, 103 Partial) to 1,315 (+77):

- parsed: 1,315;
- Full: 1,206;
- Partial: 109;
- ambiguous/invalid: 0;
- parser failures: 0;
- panics: 0;
- parser error records: 0;
- feature schema 2: 1,206;
- supported Random 15v15 candidates: 1,147;
- SPG: 59;
- unsupported/incomplete Full: 59;
- common eligible: 1,088.

Common reasons: partial 109, unsupported mode 58, invalid team structure 1,
unsupported mechanics 59.

Metric/fact results:

- hit: eligible 1,088, missing 0, invalid 0, contributors 1,074,
  zero denominator 14, aggregate 0.726206;
- penetration: eligible 1,088, missing 0, invalid 0, contributors 1,063,
  zero denominator 25, aggregate 0.730725;
- team fact: eligible 1,088, missing/invalid 0/0, sum 50;
- explosion fact: eligible 1,088, missing/invalid 0/0, sum 873;
- damage fact: eligible 1,088, missing/invalid 0/0, sum 3,012,754.

Counter ranges:

| Counter | Min | Max | Present |
| --- | ---: | ---: | ---: |
| shots | 0 | 686 | 1,206 |
| direct enemy hits | 0 | 571 | 1,206 |
| direct team hits | 0 | 10 | 1,206 |
| piercing enemy hits | 0 | 421 | 1,206 |
| explosion hits | 0 | 87 | 1,206 |
| damage | 0 | 30,794 | 1,206 |

There were 38 team-hit battles, 13 cases where explosion hits exceeded shots,
zero out-of-range values, zero hit conflicts, zero penetration conflicts, and
zero non-finite rates. Replay metadata digests were identical before and after.
No filenames, identities, roster data, or paths were recorded.

## 29. Regression checks

Automated tests and stable real-copy digests confirm no change to:

- final-frags-v1;
- WN8 formula, expected values, or aggregate WN8;
- BattleOutcome, Draw, or Unknown;
- Battle Pace;
- challenge eligibility, progress, or memberships;
- personal baseline cutoff, session deviation, or performance trends;
- session membership and replay identity;
- Start, History, Goals, Privacy, or Settings.

Feature schema 2 is an additive superset for core consumers: existing core
paths explicitly accept 1 or 2, while Attempts and Conversion requires exactly
2.

## 30. Security and privacy

The R0.2c-to-HEAD surface adds no:

- network call, telemetry, HTTP, or network permission;
- filesystem export or browser storage;
- report/payload console logging;
- raw replay path or roster exposure;
- dependency, capability, or CSP expansion.

Report queries use read-only SQLite connections with `query_only=ON`,
`trusted_schema=OFF`, bound parameters, fixed SQL, and a clamped/frozen
10/30/100 window validated before the query. An injection-shaped session ID was
tested and returned not found.

Public report DTOs contain aggregate counts only. Command errors expose safe
codes, not database/network details. Production `expect` calls occur only after
the same function has proven the corresponding `Option` present; user data
cannot reach them unchecked. No secret, token, account ID, nickname, arena ID,
raw payload, local path, or runtime cache is included in this artifact.

## 31. Accessibility and responsive behavior

Verified:

- native button semantics and `aria-pressed` for the segmented scope;
- stable DOM order matching visual reading order;
- keyboard-focusable native `details/summary`;
- global visible `:focus-visible` outlines for buttons and summaries;
- values and N/A communicated by text, not color alone;
- no flashing animation in this feature;
- PL and EN rendering;
- no horizontal overflow at tested 1093×614 and 800×600 viewports;
- no label/number overlap or clipping;
- reasons remain readable when expanded.

The controlled browser render also exposed MINOR-01: current markup stacks both
relationship cards vertically and does not engage part of the prepared
rate-grid/list CSS. The resulting audit content was about 916 px tall, so the
card requires vertical scrolling and is more dominant than intended. Values
remain readable and semantically correct.

An honest native Tauri test at Windows 1366×768 with 125% scaling was not
performed in this read-only audit environment. It remains an explicit release
checklist item.

## 32. Performance

Local Windows x64 test/debug harness; current database copy; warm local catalog;
not an SLA.

| Operation | Trials | Median | Maximum |
| --- | ---: | ---: | ---: |
| Session handler | 31 | 10,470 µs | 11,500 µs |
| Recent 10 handler | 31 | 10,960 µs | 13,706 µs |
| Recent 30 handler | 31 | 11,294 µs | 12,119 µs |
| Recent 100 handler | 31 | 11,251 µs | 12,332 µs |
| Engine, recent 100 | 31 | 62 µs | 69 µs |
| DTO mapping, recent 100 | 31 | 13 µs | 16 µs |
| JSON serialization, recent 100 | 31 | 116 µs | 245 µs |
| TypeScript validation, recent 100 | 101 | 5 µs | 24 µs |
| React async JSDOM render | 11 | 15,153 µs | 24,593 µs |

Each report uses one storage query and one resolver snapshot. There is no N+1,
roster load, raw replay JSON read, preload of all scopes, unbounded retry, or
feature cache.

## 33. Automated tests

- Frontend: 15 files, 168/168 passed.
- Rust: 325 passed, 0 failed.
- Exactly two pre-existing destructive manual cleanup tests are ignored.
- No new ignored tests, skips, only markers, broad allows, or weakened
  assertions were added.
- `pnpm build`, Rust formatting, Clippy with warnings as errors, and diff check
  passed before the controlled harnesses.
- The same full validation is repeated after all temporary artifacts are
  removed and this document is added.

## 34. Manual and controlled tests

Controlled checks covered:

- current real-copy session and recent 10/30/100;
- repeated deterministic handler calls;
- Rust-generated JSON through the production TypeScript parser;
- React render of the golden and real recent scopes in PL and EN;
- expanded localized rejection reason;
- stale-response protection during scope switching;
- empty recent/session paths;
- responsive browser viewports;
- full read-only replay corpus.

Database error, missing session, invalid report, retry, session-ID change, and
unmount safety are covered by sanitized mapping and request-generation logic;
the relevant error/stale paths are exercised by automated tests. No production
application process was started against the live database.

## 35. Findings

### BLOCKER

None.

### MAJOR

None.

### MINOR

- **MINOR-01 — vertically dominant report card.** The v2 markup does not use
  part of the existing rate-grid/list styling, so two relationship cards stack
  into a roughly 916 px audit view. Reproduction: render a non-empty recent
  report at a desktop viewport. There is vertical scrolling, but no horizontal
  overflow, clipping, overlap, misleading value, or inaccessible control. This
  MINOR is explicitly accepted for feature freeze.

### OBSERVATION

- No authentic v7 database was available for a real upgrade run.
- Native Tauri 1366×768 at Windows 125% scaling remains unverified.
- SPG remains deliberately unsupported and fails closed.
- Performance numbers are local observations, not an SLA.
- The audit request's optional-invalid-shots sentence conflicts with the
  frozen contract; implementation correctly follows the frozen contract.

## 36. Limitations

Attempts and Conversion v2 is factual replay analysis only. It does not support
SPG mechanics, infer missing counters, grade performance, diagnose causes,
generate coaching, or establish a baseline. Replay formats can change in later
game versions; parser/schema version gates remain the safety boundary.

The current replay corpus is broad but not a proof for every ammunition type,
future game version, or special mode. Unsupported or ambiguous contexts remain
excluded rather than guessed.

## 37. Release checklist

Before an Alpha 0.2 installer is declared ready:

1. run a normal upgrade on an authentic retained v7 database if one becomes
   available, verify reconciliation, then verify second-run no-op;
2. manually test the native Tauri window at 1366×768 and Windows 125% scaling
   in PL and EN;
3. confirm Session/10/30/100 controls, expanded reasons, loading, retry, and
   empty states in the native window;
4. decide whether to accept MINOR-01 for the release or schedule a narrow UI
   layout task after feature freeze;
5. repeat the standard clean validation and private-artifact scan before
   packaging.

## 38. Feature-freeze recommendation

Recommend feature freeze for Attempts and Conversion v2 and closure of R0.2.
All data, eligibility, aggregation, serialization, validation, and UI semantic
boundaries agree. Reads are deterministic and query-only. AC-001, AC-002, exact
reason invariants, current real-copy reports, and the full corpus passed.

The single MINOR is a bounded layout-density issue without correctness,
privacy, crash, or accessibility impact. The two material unexecuted
environment checks are explicitly carried into the release checklist.

## 39. Final verdict

**GO — attempts-conversion-v2 is ready for feature freeze and progression to
R0.3 Team Contribution.**
