# Attempts and conversion v2 metric-specific coverage contract

## 1. Status and purpose

**Status:** proposed correction contract, ready for an implementation
checkpoint.

**Contract version:** `attempts-conversion-v2`.

**Research branch:** `feature/replay-analytics-alpha-0.2`.

**Base HEAD:** `11ba50a9d5baf11439ed9a9284c4039d532e6a5b`.

This document corrects AC-001 from
`attempts-conversion-v1-e2e-audit.md`. That audit remains an immutable record
of the failed v1 implementation audit and its NO-GO verdict. This document does
not retroactively change that result.

The correction is contract-only. It does not change Rust, SQLite, the replay
parser, feature extraction, reprocessing, TypeScript, React, CSS, translations,
or tests in this checkpoint.

The central rule is:

> Common battle context is evaluated once. Every rate and every additional
> fact then has independent eligibility, coverage, rejection reasons, and
> aggregation.

Missing or invalid data unrelated to one metric cannot exclude an otherwise
valid observation from that metric.

## 2. Why this is version 2

The current public v1 report exposes top-level `eligibleBattles`,
`ineligibleBattles`, one top-level `rejectionReasons` catalog, and raw sums
produced from one globally eligible cohort. Both rates are required to share
that cohort. The UI also presents one three-stage funnel whose middle value is
implicitly shared.

Correct metric-specific coverage requires:

- an explicit common-context cohort;
- independent hit-rate and penetration-rate cohorts;
- independent reason counts for every rate;
- independent coverage for team hits, explosion hits, and damage;
- two separately covered relations instead of one shared-cohort funnel.

Those changes alter the meaning of existing fields and the public report
shape. They are not safely additive to the implemented v1 JSON contract.
Although the feature has not been publicly released and has no external
consumers, retaining the v1 identifier would hide a breaking semantic change.

**Decision:** use `attempts-conversion-v2`. The implementation may keep the
existing local Tauri command names, but both commands must return only the v2
shape after the correction. No compatibility shim is required for the
unreleased v1 report.

## 3. Existing data and provenance remain authoritative

The correction uses only existing nullable raw facts:

| Meaning | Domain/storage input | Canonical v2 role |
|---|---|---|
| Shots | `shots` | hit-rate denominator |
| Direct enemy hits | `direct_enemy_hits` | hit-rate numerator and penetration-rate denominator |
| Direct team hits | `direct_team_hits` | independent fact |
| Enemy penetrations | `piercing_enemy_hits` | penetration-rate numerator |
| Explosion hits | `explosion_hits` | independent fact |
| Damage dealt | `damage` / read-model `damage_dealt` | independent fact |

Broad `hits`/`directHits` and `penetrations`/`piercings` remain stored
compatibility facts. They are not canonical v2 numerators or denominators and
do not gate any v2 rate. There is no fallback from either broad field to a
canonical split field.

The following versions remain unchanged:

- replay parser: 6;
- feature schema: 2;
- SQLite `user_version`: 8;
- legacy reconciliation: `legacy-replay-reconciliation-v1`.

Null remains unavailable. Valid raw zero remains zero. The correction does not
reinterpret any replay field.

## 4. Layered eligibility

### 4.1 Common context eligibility

Common eligibility contains only conditions applying to every v2 metric and
fact. A selected battle is common-eligible only when all conditions below are
true:

1. `data_quality == Full`;
2. `data_completeness == "results"`;
3. `replay_source == "replay_results"`;
4. `parser_version >= 6`;
5. `feature_schema_version == 2`;
6. `battle_type_raw == 1`;
7. `bonus_type_raw == 1`;
8. `gameplay_id == "ctf"` exactly;
9. the parser-derived initial structure is exactly team 1 with 15 vehicles and
   team 2 with 15 vehicles, with no additional team;
10. `wg_tank_id` is present and positive;
11. one immutable vehicle-class catalog snapshot is available for the whole
    report;
12. the existing resolver returns
    `VehicleClassResolutionState::Resolved`;
13. vehicle identity/canonical-key resolution is not conflicting;
14. the resolved class is not `Spg`.

Outcome, finish reason, broad hit counters, and all six v2 metric/fact counters
are not common-context inputs.

Common rejection precedence and wire codes are:

1. `partial_replay`;
2. `results_provenance_missing`;
3. `parser_too_old`;
4. `unsupported_schema`;
5. `unsupported_mode`;
6. `invalid_team_structure`;
7. `vehicle_class_catalog_unavailable`;
8. `vehicle_class_unknown`;
9. `vehicle_class_conflict`;
10. `unsupported_vehicle_mechanics`.

A common-ineligible battle receives exactly one first common reason. The sum of
common reason counts equals `selectedBattles -
commonContext.eligibleBattles`.

### 4.2 Counter reason precedence

After common eligibility passes, each metric or fact evaluates only its own
required fields. Its counter-reason precedence is:

1. `missing_counters`;
2. `counter_out_of_range`;
3. `counter_conflict`.

Every metric/fact rejection catalog contains all 13 wire codes in the fixed
order: the ten common reasons followed by the three counter reasons. A selected
battle either qualifies for that metric/fact or contributes exactly one first
reason to that metric/fact.

Therefore, for each metric/fact independently:

```text
sum(rejectionReasons.count)
  == selectedBattles - eligibleBattles
```

Reasons from different metrics must never be added together and presented as a
count of unique rejected battles.

### 4.3 Parser-null limitation

Parser 6 deliberately maps missing, malformed, negative, overflowed, or
over-limit raw scalar inputs to `None`. SQLite does not retain per-field
extraction provenance. Consequently, a stored null is reported by the v2
engine as `missing_counters`, meaning “required counter unavailable”; the
engine cannot distinguish absence from a malformed source value.

`counter_out_of_range` remains defense-in-depth for a non-null invalid value
that reaches the engine, including synthetic tests or corrupted input that
bypasses normal SQLite checks. This limitation does not change coverage and
does not justify a migration or parser version bump.

## 5. Hit-rate eligibility

### 5.1 Required fields

Hit rate depends only on:

- `shots`;
- `direct_enemy_hits`.

Missing `piercing_enemy_hits`, `direct_team_hits`, `explosion_hits`, damage,
broad `hits`, or broad `penetrations` does not affect hit-rate eligibility.

### 5.2 Validation

After common eligibility:

1. either required field null -> `missing_counters`;
2. either required field outside `0..=2_000` ->
   `counter_out_of_range`;
3. `direct_enemy_hits > shots` -> `counter_conflict`;
4. otherwise the battle is hit-rate eligible.

Broad `directHits == directEnemyHits + directTeamHits` is not a v2 hit-rate
invariant. Broad hits and team hits have different scopes and are not required
to prove the two canonical hit-rate inputs.

### 5.3 Aggregation

For hit-rate eligible rows:

```text
hit rate = sum(direct_enemy_hits) / sum(shots)
```

Integer totals are checked before conversion to a finite fraction in
`0.0..=1.0`. The rate is calculated from sums, never from a mean of per-battle
rates.

When `shots == 0`:

- the battle remains eligible;
- `contributingBattles` does not increase;
- `zeroDenominatorBattles` increases;
- the row does not change numerator or denominator sums;
- the aggregate value is null/N/A when the aggregate denominator remains zero.

## 6. Penetration-rate eligibility

### 6.1 Required fields

Penetration rate depends on:

- `direct_enemy_hits`;
- `piercing_enemy_hits`.

`shots` is not a required field. Missing or out-of-range shots alone cannot
exclude an otherwise valid penetration-rate observation. Missing team hits,
explosion hits, damage, broad hits, or broad penetrations also cannot exclude
it.

### 6.2 Validation

After common eligibility:

1. either required field null -> `missing_counters`;
2. either required field outside `0..=2_000` ->
   `counter_out_of_range`;
3. `piercing_enemy_hits > direct_enemy_hits` -> `counter_conflict`;
4. when `shots` is present and within `0..=2_000`,
   `direct_enemy_hits > shots` -> `counter_conflict`;
5. otherwise the battle is penetration-rate eligible.

The optional shots cross-check is used only when shots is present and valid.
Absent or independently invalid shots cannot remove penetration coverage. A
valid `direct_enemy_hits > shots` relation rejects penetration rate because the
shared denominator itself is contradicted, not because shots is a required
penetration input.

Broad `piercings == piercingEnemyHits` is not a v2 penetration-rate invariant.
The canonical split counter is used directly without a broad-field fallback.

### 6.3 Aggregation

For penetration-rate eligible rows:

```text
penetration rate
  = sum(piercing_enemy_hits) / sum(direct_enemy_hits)
```

When `direct_enemy_hits == 0`:

- the battle remains eligible;
- `contributingBattles` does not increase;
- `zeroDenominatorBattles` increases;
- the row does not change numerator or denominator sums;
- the aggregate value is null/N/A when the aggregate denominator remains zero.

### 6.4 Frozen missing-shots decision

**Decision:** missing shots does not block penetration rate.

If both penetration inputs are present, in range, and satisfy their invariant,
the rate remains valid. If valid shots is additionally available and
contradicts the enemy-hit denominator, penetration rate fails closed with
`counter_conflict`.

## 7. Independent fact coverage

Every additional fact is evaluated after common eligibility. Zero is a valid
contributing value. A missing field is never added as zero.

### 7.1 Direct team hits

Required field:

- `direct_team_hits`.

Rules:

- null -> `missing_counters`;
- outside `0..=2_000` -> `counter_out_of_range`;
- otherwise eligible and contributing, including zero.

Broad `directHits` and enemy hits do not gate this fact. There is no independent
relational conflict in v2, so `counter_conflict` is always zero for this fact.

### 7.2 Explosion hits

Required field:

- `explosion_hits`.

Rules:

- null -> `missing_counters`;
- outside `0..=2_000` -> `counter_out_of_range`;
- otherwise eligible and contributing, including zero.

Explosion hits may exceed shots and may overlap direct-hit evidence. That is
not a conflict. This fact never gates either rate.

### 7.3 Damage dealt

Required field:

- `damage_dealt`.

Rules:

- null -> `missing_counters`;
- outside `0..=200_000` -> `counter_out_of_range`;
- otherwise eligible and contributing, including zero.

Although damage was observed in every audited Full payload, future completeness
is not guaranteed. Damage therefore retains independent coverage. It is an
adjacent outcome and never a causal funnel stage.

### 7.4 Fact aggregation

Each fact sums only valid contributing rows with checked arithmetic:

```text
sum: null    when contributingBattles == 0
sum: Some(0) when at least one valid row contributes and the total is zero
```

For facts, `eligibleBattles == contributingBattles`; there is no denominator
state.

## 8. Top-level semantics

**Chosen model: Model A — common context.**

The v2 report exposes `selectedBattles` at the top level and nests the common
cohort under `commonContext`.

`commonContext.eligibleBattles` means only that the battle has supported
quality, provenance, parser/schema version, mode/team structure, vehicle
identity, catalog resolution, and non-SPG mechanics. It makes no claim that a
particular counter exists.

`commonContext.ineligibleBattles` is
`selectedBattles - commonContext.eligibleBattles`.

`commonContext.rejectionReasons` contains only the ten common reasons. Missing
or invalid counters never make a battle common-ineligible.

The ambiguous v1 top-level fields `eligibleBattles`, `ineligibleBattles`, and
`rejectionReasons` are not present at the report root in v2. Their replacement
is not a cosmetic rename; it prevents a metric-specific counter failure from
being described as an unsupported battle context.

Consequences:

- a mixed session can be 8/10 common-eligible, 7/10 hit-rate eligible, 5/10
  penetration-rate eligible, and 6/10 explosion-fact eligible;
- an all-Partial selection is common-ineligible and all metrics are N/A;
- an SPG-only selection is common-ineligible with
  `unsupported_vehicle_mechanics`;
- a supported selection with missing penetration counters remains
  common-eligible and can still produce hit rate;
- there is no single “eligible data: X/Y” value standing in for every metric.

## 9. Public DTO

### 9.1 Report shape

The exact v2 public JSON model is:

```text
AttemptsConversionReportV2 {
  contractVersion: "attempts-conversion-v2"
  scope: SessionScope | RecentScope
  selectedBattles: integer
  commonContext: CommonContextCoverage
  hitRate: RateCoverage
  penetrationRate: RateCoverage
  facts: {
    directTeamHits: FactCoverage
    explosionHits: FactCoverage
    damageDealt: FactCoverage
  }
}
```

The scope contract and supported recent windows remain unchanged.

### 9.2 Common context coverage

```text
CommonContextCoverage {
  eligibleBattles: integer
  ineligibleBattles: integer
  rejectionReasons: CommonRejectionReason[10]
}
```

Every common reason is present in fixed order, including count zero.

### 9.3 Rate coverage

```text
RateCoverage {
  selectedBattles: integer
  commonEligibleBattles: integer
  eligibleBattles: integer
  ineligibleBattles: integer
  contributingBattles: integer
  missingBattles: integer
  invalidBattles: integer
  zeroDenominatorBattles: integer
  numeratorSum: integer
  denominatorSum: integer
  value: number | null
  rejectionReasons: MetricRejectionReason[13]
}
```

For each rate:

```text
selectedBattles == report.selectedBattles
commonEligibleBattles == report.commonContext.eligibleBattles
eligibleBattles + ineligibleBattles == selectedBattles
sum(rejectionReasons.count) == ineligibleBattles
missingBattles == count(missing_counters)
invalidBattles == count(counter_out_of_range) + count(counter_conflict)
contributingBattles + zeroDenominatorBattles == eligibleBattles
contributingBattles <= eligibleBattles
0 <= numeratorSum <= denominatorSum
value == null iff denominatorSum == 0
value is finite and in 0.0..=1.0 when non-null
```

### 9.4 Fact coverage

```text
FactCoverage {
  selectedBattles: integer
  commonEligibleBattles: integer
  eligibleBattles: integer
  ineligibleBattles: integer
  contributingBattles: integer
  missingBattles: integer
  invalidBattles: integer
  sum: integer | null
  rejectionReasons: MetricRejectionReason[13]
}
```

For each fact:

```text
selectedBattles == report.selectedBattles
commonEligibleBattles == report.commonContext.eligibleBattles
eligibleBattles + ineligibleBattles == selectedBattles
eligibleBattles == contributingBattles
sum(rejectionReasons.count) == ineligibleBattles
missingBattles == count(missing_counters)
invalidBattles == count(counter_out_of_range) + count(counter_conflict)
sum == null iff contributingBattles == 0
sum >= 0 when non-null
```

### 9.5 Removed v1 shape

V2 does not expose:

- root `eligibleBattles`;
- root `ineligibleBattles`;
- root `rejectionReasons`;
- one shared `rawSums` object.

Rate numerator/denominator sums live in their own rate objects. Additional
facts live in independently covered fact objects. This prevents sums from
silently representing different cohorts.

No account, arena, roster, player, replay-path, local-path, raw-payload, or
presentation string is added.

## 10. Rejection reason model

The common catalog is:

```text
partial_replay
results_provenance_missing
parser_too_old
unsupported_schema
unsupported_mode
invalid_team_structure
vehicle_class_catalog_unavailable
vehicle_class_unknown
vehicle_class_conflict
unsupported_vehicle_mechanics
```

Every rate and fact catalog is:

```text
partial_replay
results_provenance_missing
parser_too_old
unsupported_schema
unsupported_mode
invalid_team_structure
vehicle_class_catalog_unavailable
vehicle_class_unknown
vehicle_class_conflict
unsupported_vehicle_mechanics
missing_counters
counter_out_of_range
counter_conflict
```

If common eligibility fails, the same first common reason appears in every
metric/fact rejection catalog for that battle. Counter evaluation does not run.
If common eligibility passes, only the three metric-specific counter reasons
may be used.

`counter_conflict` has these v2 uses:

- hit rate: `direct_enemy_hits > shots`;
- penetration rate: `piercing_enemy_hits > direct_enemy_hits`, or valid
  `shots` additionally proves `direct_enemy_hits > shots`;
- direct team hits, explosion hits, damage: none in v2.

## 11. Zero, null, and denominator semantics

Zero remains a raw fact:

- `shots=0` is hit-rate eligible but not contributing;
- `direct_enemy_hits=0` is penetration-rate eligible but not contributing;
- a valid fact value of zero contributes to fact coverage and produces
  `sum=0` when appropriate.

Null means unavailable:

- it produces `missing_counters` only for metrics/facts requiring that field;
- it never increments a sum;
- it never becomes a zero denominator;
- it never becomes 0%.

UI rules:

- non-null rate zero -> localized `0.0%` / `0,0%`;
- null rate -> `N/A`;
- fact `sum=0` -> `0`;
- fact `sum=null` -> `N/A`.

Zero denominator is not a rejection reason.

## 12. Presentation model

### 12.1 Chosen relation model

**Chosen model: Model B — two independently covered relations.**

The UI must not render one shared-cohort three-stage funnel. It renders:

```text
Shots -> Direct enemy hits
```

and separately:

```text
Direct enemy hits -> Enemy penetrations
```

Each relation displays the numerator and denominator from its own rate object,
its own value, and its own coverage. Repeating the direct-enemy-hit label is
intentional because the two totals may come from different cohorts.

Team hits, explosion hits, and damage remain separate factual rows/cards with
their own coverage. Damage is never connected by a causal arrow.

### 12.2 Coverage wording

The UI may state, without combining the cohorts:

- “Supported context: 8 of 10 battles”;
- “Hit rate: 7 of 10 battles eligible”;
- “Calculated from 6 battles”;
- “Penetration rate: 5 of 10 battles eligible”;
- “Explosion hits available for 6 of 10 battles”.

Coverage is visible but subordinate to the values. A single global
“Eligible data: 5 of 10 battles” banner is forbidden.

Common rejection details belong to the common-context summary. Metric/fact
details show only that metric/fact’s nonzero reasons. They must not sum reason
counts across metrics.

### 12.3 Empty and unavailable states

- no selected battles: neutral empty state; do not show 0/0 as performance;
- zero common-eligible: all values N/A and common reasons visible;
- SPG-only: dedicated neutral SPG-unavailable message;
- common-eligible but zero rate-eligible: rate N/A with metric reasons;
- rate-eligible but all denominators zero: rate N/A with neutral
  zero-denominator explanation;
- one rate may show a value while the other is N/A;
- missing explosion/team/damage does not lower either rate’s displayed
  coverage.

No good/bad score, causal explanation, baseline, trend, or coaching is added.

## 13. TypeScript validation consequences

The runtime validator must:

1. require `contractVersion == "attempts-conversion-v2"`;
2. reject the old v1 root shape;
3. validate the common ten-code catalog in exact order;
4. validate each metric/fact 13-code catalog independently in exact order;
5. enforce every invariant in section 9;
6. preserve null and numeric zero;
7. reject NaN, infinity, negative counts, unsafe integers, and out-of-range
   ratios;
8. reject reason-count mismatches instead of clamping or repairing them;
9. reject unexpected reason codes fail-closed;
10. preserve the existing sanitized
    `report_invariant_violation` boundary;
11. keep scope/session and 10/30/100 validation unchanged.

Unknown additional JSON fields may follow the project’s current structural
validation policy, but no unknown field may substitute a required v2 field.

## 14. AC-002 pluralization contract

The contributing-count sentence must use the existing central battle-count
grammar rather than a static noun.

Frozen English output:

| Count | Text |
|---:|---|
| 0 | `Calculated from 0 battles` |
| 1 | `Calculated from 1 battle` |
| 2 | `Calculated from 2 battles` |
| 5 | `Calculated from 5 battles` |
| 12 | `Calculated from 12 battles` |
| 22 | `Calculated from 22 battles` |

Frozen Polish output:

| Count | Text |
|---:|---|
| 0 | `Policzono z 0 bitew` |
| 1 | `Policzono z 1 bitwy` |
| 2 | `Policzono z 2 bitew` |
| 5 | `Policzono z 5 bitew` |
| 12 | `Policzono z 12 bitew` |
| 22 | `Policzono z 22 bitew` |

This is a presentation-only correction and does not affect coverage.

## 15. Frozen test contract

### A. Missing penetration only

Input has valid shots and direct enemy hits; `piercing_enemy_hits` is null.

- common context eligible;
- hit rate eligible and contributing;
- penetration rate rejected as `missing_counters`;
- other facts follow only their own fields.

### B. Missing explosion only

- both rates unchanged and eligible;
- explosion fact rejected as `missing_counters`;
- explosion sum is null if no other row contributes;
- no false zero.

### C. Missing direct team hits only

- both rates unchanged and eligible;
- team-hit fact rejected as `missing_counters`;
- no false zero.

### D. Missing shots only

- hit rate rejected as `missing_counters`;
- penetration rate remains eligible when direct enemy hits and enemy
  penetrations are present, in range, and consistent;
- no optional shots cross-check is attempted.

### E. Missing direct enemy hits

- hit rate rejected as `missing_counters`;
- penetration rate rejected as `missing_counters`;
- unrelated facts retain independent coverage.

### F. Missing penetration with zero shots

- hit rate eligible;
- hit rate zero-denominator count increases and value remains N/A when no other
  denominator contributes;
- penetration rate rejected as `missing_counters`;
- common context remains eligible.

### G. Invalid explosion

- both rates remain unaffected;
- explosion fact rejected as `counter_out_of_range` when a non-null invalid
  value reaches the engine;
- parser-produced null is `missing_counters`, never zero.

### H. Hit conflict

For valid `direct_enemy_hits > shots`:

- hit rate rejected as `counter_conflict`;
- penetration rate also rejects as `counter_conflict` because its denominator
  is contradicted by a valid available shots value;
- unrelated facts remain independently eligible.

### I. Penetration conflict

For `piercing_enemy_hits > direct_enemy_hits`:

- penetration rate rejected as `counter_conflict`;
- hit rate remains eligible when its own inputs are valid.

### J. Mixed session

Use several battles with different missing or invalid fields and verify:

- one stable common cohort;
- distinct rate/fact eligible counts;
- distinct contributing counts;
- distinct reason totals;
- no single false global coverage;
- formulas still use aggregate sums inside each metric’s contributing cohort.

### K. DTO and runtime validation

- every rate/fact carries its own complete ordered reason catalog;
- each reason sum equals that metric/fact’s ineligible count;
- common reason sum equals common ineligible count;
- metric common-eligible counts match the top-level common context;
- null never becomes zero;
- old v1 JSON and inconsistent v2 JSON fail closed.

### L. UI

- hit-rate coverage may be higher than penetration-rate coverage;
- the UI uses two separately covered relations;
- missing explosion does not lower rate coverage;
- each fact shows independent availability;
- all unavailable and zero-denominator states are neutral;
- AC-002 grammar passes for 0, 1, 2, 5, 12, and 22 in PL and EN.

### M. Cross-layer golden fixture

At least one synthetic record must pass through:

```text
engine
  -> Rust DTO
  -> JSON serialization
  -> TypeScript validation
  -> React UI
```

Frozen input:

```text
common context: valid
shots: 10
direct_enemy_hits: 6
piercing_enemy_hits: null
direct_team_hits: 0
explosion_hits: 2
damage_dealt: 1_000
```

Frozen result:

```text
selectedBattles: 1
commonContext.eligibleBattles: 1

hitRate:
  eligibleBattles: 1
  contributingBattles: 1
  numeratorSum: 6
  denominatorSum: 10
  value: 0.6
  missingBattles: 0

penetrationRate:
  eligibleBattles: 0
  contributingBattles: 0
  value: null
  missingBattles: 1
  missing_counters: 1

facts.directTeamHits:
  contributingBattles: 1
  sum: 0

facts.explosionHits:
  contributingBattles: 1
  sum: 2

facts.damageDealt:
  contributingBattles: 1
  sum: 1_000
```

The rendered UI must show a valid 60.0%/60,0% hit rate, N/A penetration rate,
their different coverage, and true raw zero for team hits.

### N. Existing regressions

Retain tests proving:

- formulas use sums, not a mean of ratios;
- checked overflow and finite rates;
- exact session membership;
- exact recent 10/30/100 selection without backfill;
- stale-response protection;
- sanitized public errors;
- SPG N/A;
- no mutation during reporting;
- no change to WN8, Battle Pace, challenges, baseline, trends, history, or
  session ownership.

## 16. Storage, migration, and parser decision

No persistent field is missing for this correction.

**Required changes:**

- engine eligibility and aggregation;
- DTO/API contract;
- TypeScript validation and types;
- UI presentation and wording;
- tests and architecture documentation.

**Explicitly not required:**

- SQLite migration;
- SQLite `user_version` change;
- new column;
- parser version 7;
- feature schema 3;
- legacy reprocessing;
- replay reinterpretation;
- changes to storage selection queries;
- changes to WN8, Battle Pace, challenges, baseline, or trends.

Storage already returns every nullable field needed by v2. Session and recent
queries retain their exact accepted ordering and read-only behavior.

## 17. File-by-file implementation plan

### `src-tauri/src/attempts_conversion.rs`

Change:

- replace the global all-counter evaluator with one common-context evaluator;
- add independent hit-rate, penetration-rate, and fact evaluators;
- add v2 common, rate, fact, and report models;
- aggregate each cohort independently;
- set `ATTEMPTS_CONVERSION_VERSION` to v2;
- implement exact reason precedence and invariants from this document.

Do not change:

- raw field meaning;
- parser, storage, class resolver, formulas, scope selection, WN8, Battle Pace,
  challenges, baseline, or trends.

Tests:

- cases A-J, zero denominators, overflow, order independence, and SPG.

Risk:

- accidentally allowing an optional field to gate an unrelated metric;
- accidentally summing values from different cohorts into one total.

### `src-tauri/src/attempts_conversion_api.rs`

Change:

- replace the v1 DTO with the exact v2 shape;
- map common, rate, and fact reason catalogs independently;
- enforce all section 9 invariants fail-closed;
- serialize null and zero without presentation formatting.

Do not change:

- error text exposure or scope semantics.

Tests:

- v2 JSON golden shape, every reason catalog, inconsistent count rejection,
  null/zero, non-finite rates, old-v1 rejection at the TypeScript boundary.

Risk:

- accepting a reason total that belongs to another metric.

### `src-tauri/src/lib.rs`

Change only if required by v2 type names:

- update command return types and command-path tests;
- retain command names, one catalog snapshot, read-only storage calls, window
  validation, and sanitized errors.

Do not change:

- command inputs, capabilities, startup, database initialization, or runtime
  state.

Tests:

- session/recent command paths return v2 and remain read-only.

Risk:

- accidental scope or command behavior change while replacing DTO types.

### `src/types.ts`

Change:

- introduce exact v2 common-context, rate, fact, reason, and report types;
- require null rather than undefined.

Do not change:

- unrelated domain or UI types.

Tests:

- compile-time compatibility through existing frontend build.

Risk:

- retaining ambiguous v1 root fields in callers.

### `src/api.ts`

Change:

- require `attempts-conversion-v2`;
- validate nested common context, every rate, every fact, and every reason
  catalog independently;
- enforce safe integers, null semantics, finite rates, and all count
  invariants.

Do not change:

- command names, window allow-list, error sanitization, or other APIs.

Tests in `src/api.test.ts`:

- valid v2 report;
- malformed common/metric/fact coverage;
- wrong reason order/counts;
- null-to-zero defense;
- old v1 report rejected;
- cross-layer fixture’s serialized DTO accepted unchanged.

Risk:

- structural casting before complete runtime validation.

### `src/AttemptsConversionUi.tsx`

Change:

- show a compact common-context coverage summary;
- replace the shared funnel with two independently covered relations;
- show rate-specific coverage and zero-denominator notes;
- show team hits, explosion hits, and damage as independently covered facts;
- render per-metric nonzero reasons;
- apply the central battle noun helper to contributing-count wording.

Do not change:

- scope loading, request generation/stale protection, retry behavior, neutral
  language, navigation, or unrelated Session layout.

Tests in `src/AttemptsConversionUi.test.tsx`:

- cases L and M, all-ineligible, SPG-only, mixed reasons, loading/error/retry,
  scope races, and AC-002 grammar.

Risk:

- visually implying that the two direct-enemy-hit totals share one cohort.

### `src/i18n.ts`

Change:

- add concise common-context, per-rate coverage, and per-fact availability
  wording in PL and EN;
- route contributing count through the frozen AC-002 grammar.

Do not change:

- reason wire codes or unrelated translations.

Tests in `src/i18n.test.ts`:

- key completeness and exact AC-002 cases.

Risk:

- translating a metric-specific loss as a globally unsupported battle.

### `docs/ARCHITECTURE.md`

Change:

- document v2 layered eligibility, two relation cohorts, independent facts,
  unchanged parser/schema/SQLite versions, and read-only command behavior;
- retain the failed v1 audit as historical evidence.

Do not change:

- contracts for other subsystems.

Risk:

- leaving v1 wording that still claims one global cohort.

### Files that must remain unchanged

- `src-tauri/src/storage.rs`;
- `src-tauri/src/local_tracker.rs`;
- `src-tauri/src/models.rs`;
- SQLite migrations;
- `src-tauri/src/ratings.rs`;
- Battle Pace, challenge, baseline, and trend engines;
- Tauri capabilities.

If implementation reveals a need to change any of those files, stop and
reassess this contract instead of expanding scope.

## 18. Open risks

1. Stored null does not distinguish absent from malformed per-field input. V2
   reports both honestly as unavailable through `missing_counters`.
2. Optional valid shots can invalidate penetration rate when it contradicts
   the shared enemy-hit denominator. Tests must freeze this deliberate
   fail-closed behavior.
3. Broad hit and penetration fields no longer gate the canonical split-field
   rates. This is intentional and requires regression tests preventing their
   accidental reuse.
4. Multiple reason catalogs increase DTO size and validation complexity, but
   the selected windows are bounded and correctness takes precedence.
5. Common reasons are repeated inside each metric/fact catalog. UI must not add
   those counts across catalogs.
6. The exact native-window responsive check remains part of the later full
   end-to-end audit.

None of these risks requires new raw data, persistence, parser extraction, or a
change to another analytics subsystem.

## 19. Preflight recommendation

The existing nullable raw counters and provenance are sufficient to implement
independent coverage. Model A gives top-level fields one unambiguous common
meaning. Model B gives each displayed relation the exact sums and coverage used
by its rate. V2 makes the necessary public-shape change explicit.

**GO — `attempts-conversion-v2` metric-specific coverage is ready for a
dedicated implementation checkpoint.**
