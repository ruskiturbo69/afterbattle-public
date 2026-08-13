# Attempts and conversion v1 contract

## 1. Status and scope

**Status:** proposed production contract.

**Contract version:** `attempts-conversion-v1`.

**Research branch:** `feature/replay-analytics-alpha-0.2`.

**Base HEAD:** `c2ea8309875036846b0a04f119ad74e95991fa23`.

This document freezes a narrow replay-results contract before implementation.
It is not an implementation, a database migration, a UI layout, or a promise
that final counters describe a per-shot timeline. No production parser, model,
SQLite, DTO, Tauri command, WN8, baseline, challenge, Battle Pace, or product
version is changed by this research checkpoint.

The Alpha 0.2 recommendation is:

> Implement the non-SPG `shots -> direct enemy hits -> enemy penetrations`
> aggregate, with per-metric coverage and neutral wording. Keep damage adjacent
> as an outcome, not as another funnel stage. SPG is N/A under
> `attempts-conversion-v1`.

## 2. Evidence and method

Evidence sources were:

- the checked-in R0.1 research artifact;
- the production parser, domain model, SQLite schema, replay reprocessing, and
  vehicle-class resolver at the base HEAD;
- a read-only scan of the available replay corpus;
- one immutable, already validated local vehicle-class catalog snapshot;
- a read-only SQLite inspection using `SQLITE_OPEN_READ_ONLY`,
  `SQLITE_OPEN_NO_MUTEX`, and `PRAGMA query_only=ON`;
- the committed `final-frags-v1` parser/reprocessing contract.

The temporary inspector printed aggregates and schema keys only. It did not
print replay names, local paths, player names, account IDs, arena IDs, roster
identities, or raw payloads. It was removed after the experiment. The database
file hash was identical before and after inspection.

### 2.1 Corpus

| Population | Count |
|---|---:|
| Files scanned | 1,239 |
| Valid metadata | 1,238 |
| Full result payloads | 1,135 |
| Partial replay containers | 103 |
| Invalid container | 1 |
| Exact supported Random 15v15 Full scope | 1,076 |
| Other/unsupported Full scope | 59 |
| Full SPG | 19 |
| Full non-SPG | 1,116 |
| Supported SPG | 19 |
| Supported non-SPG | 1,057 |

All 1,135 Full own-vehicle descriptors resolved against the validated catalog:
366 medium tanks, 307 heavy tanks, 242 tank destroyers, 201 light tanks, and 19
SPGs. The supported 1,076-battle subset contained 352 medium tanks, 279 heavy
tanks, 234 tank destroyers, 192 light tanks, and 19 SPGs.

### 2.2 Exact observed mode matrix

| `M.battleType` | `R[0].common.bonusType` | `M.gameplayID` | Initial structure | Full | v1 |
|---:|---:|---|---|---:|---|
| 1 | 1 | `ctf` | 15 + 15, 30 total | 1,076 | supported |
| 1 | 1 | `ctf` | 12 + 12, 24 total | 1 | rejected |
| 29 | 29 | `ctf` | observed non-15v15 structure | 24 | rejected |
| 43 | 43 | `comp7` | 7 + 7 | 1 | rejected |
| 107 | 107 | `ctf` | observed special structure | 8 | rejected |
| 108 | 108 | `ctf` | observed special structure | 10 | rejected |
| 109 | 109 | `ctf` | observed special structure | 15 | rejected |

`gameplayID=ctf` alone is not an allow-list. Likewise,
`battleType=1 && bonusType=1` is insufficient because the corpus contains one
non-15v15 payload with that pair.

## 3. Source schema and raw-field contract

`R` denotes the decoded second replay JSON block. `P` denotes the single own
vehicle object under `R[0].personal`, after excluding the non-vehicle `avatar`
entry. All v1 scalar counters are server-reported final totals, not ordered
events.

The proposed parser bounds are deliberately wider than observed data and match
the existing bounded-counter style:

- count fields: integer `0..=2,000`;
- `damageDealt`: integer `0..=200,000` HP;
- missing, null, non-integral, negative, or out-of-range input: `None`, never
  zero, plus an extraction/rejection reason.

### 3.1 Player scalar fields

| Raw path | Technical type and observed range | Full / Partial | Zero | Relations and anomalies | v1 role |
|---|---|---|---|---|---|
| `P.shots` | integer count; 0-686 | 1,135/1,135 / unavailable | valid fact | 14 supported battles had zero; none had enemy, explosion, or damage counters above zero | denominator and raw count |
| `P.directHits` | integer count; 0-571 | all Full / unavailable | valid fact | equals `directEnemyHits + directTeamHits` in 1,135/1,135; includes team contacts | integrity cross-check and compatibility only |
| `P.directEnemyHits` | integer count; 0-571 | all Full / unavailable | valid fact | `<= shots` in 1,135/1,135 and supported 1,076/1,076 | canonical enemy-hit numerator |
| `P.directTeamHits` | integer count; 0-10 | all Full / unavailable | valid fact | positive in 36 Full and 21 supported battles | diagnostic raw fact and cross-check |
| `P.piercings` | integer count; 0-421 | all Full / unavailable | valid fact | equals `piercingEnemyHits` in 1,135/1,135 | compatibility cross-check only |
| `P.piercingEnemyHits` | integer count; 0-421 | all Full / unavailable | valid fact | `<= directEnemyHits` in 1,135/1,135 | canonical penetration numerator |
| `P.explosionHits` | integer count; 0-87 | all Full / unavailable | valid fact | positive in 157 Full; can exceed shots; cannot be added to direct hits as disjoint attempts | separate raw branch |
| `P.damageDealt` | integer HP; 0-30,794 | all Full / unavailable | valid fact | positive with zero penetrations in 24 supported battles; positive with zero direct and explosion hits once | adjacent outcome only |

The eight scalar fields were integral, non-null, and non-negative in all 1,135
Full payloads. That corpus fact does not permit treating future absence as zero.

### 3.2 Per-target details

| Requested or observed path | Evidence | Decision |
|---|---|---|
| `P.details[*].directHits` | integer 0-159 in 9,325 rows; sum equals broad `P.directHits` in 1,135/1,135, not enemy-only hits when team contacts exist | do not persist per-target rows; scalar proof only |
| `P.details[*].piercings` | integer 0-117; sum equals `P.piercingEnemyHits` in 1,135/1,135 | no v1 storage need |
| `P.details[*].explosionHits` | integer 0-66; sum equals `P.explosionHits` in 1,135/1,135 | no v1 storage need; separate explosion evidence |
| `P.details[*].damageDealt` | integer HP 0-3,764; sum equals `P.damageDealt` in 1,135/1,135 | confirms total, but does not isolate shell damage |
| `P.details[*].rammingDamageDealt` | absent in 9,325/9,325 rows | unavailable; this requested spelling is not the observed schema |
| `P.details[*].damageRamming` | integer HP 0-1,250 in 9,325/9,325 rows; positive in 175 battles | actual observed ramming field; defer outside v1 |
| `P.details[*].fire` | integer 0-2, not boolean; positive target rows occurred in 62 battles | semantics are not frozen; defer outside v1 |

The `rammingDamageDealt` versus `damageRamming` discrepancy corrects a field-name
error in the earlier research description. It does not affect the v1 funnel,
but implementation and future research must use the observed name and must not
create a fallback from a similar name.

## 4. Exact eligibility contract

Eligibility is layered. A battle first passes a base scope. Each metric then
checks only the inputs it needs, so one missing penetration field cannot erase
an otherwise valid hit-rate observation.

### 4.1 Base scope

A battle is base-eligible only when every condition below is true:

1. `data_quality == Full`;
2. `data_completeness == "results"` and
   `replay_source == "replay_results"`;
3. `parser_version >= 6`;
4. `feature_schema_version == 2` (the only accepted v1 schema);
5. `battle_type_raw == 1`;
6. `bonus_type_raw == 1`;
7. `gameplay_id == "ctf"` exactly;
8. initial teams are exactly 15 and 15, with only team IDs 1 and 2;
9. `wg_tank_id` is a positive result descriptor;
10. one immutable resolver snapshot resolves that descriptor with the existing
    resolver, with no vehicle-key conflict;
11. `VehicleClassResolutionState == Resolved`;
12. the resolved class is not `Spg`;
13. all fields required by the requested metric are integral, non-negative, and
    within parser bounds;
14. the metric's counter invariants hold.

Finish reason and outcome are not eligibility inputs. A valid draw, capture
finish, loss, or win can contribute. The contract is about final counters, not
the cause of match completion.

### 4.2 Metric-specific requirements

**Enemy hit rate** additionally requires:

- `shots`, `directHits`, `directEnemyHits`, and `directTeamHits` present;
- `directHits == directEnemyHits + directTeamHits`;
- `directEnemyHits <= shots`.

**Penetration rate among direct enemy hits** additionally requires:

- a valid enemy-hit-rate input set;
- `piercings` and `piercingEnemyHits` present;
- `piercings == piercingEnemyHits`;
- `piercingEnemyHits <= directEnemyHits`.

**Explosion hits** additionally requires `explosionHits` present and in range.
It is a count, not a rate and not a funnel stage.

**Damage** uses the existing nullable `damageDealt` fact and its own coverage.
It is not required to validate either rate.

### 4.3 Zero denominators

`shots == 0` is a valid, base-eligible observation. It does not mean missing
data. Per battle, enemy hit rate and penetration rate are N/A. Across an
aggregate, the row contributes zero to the numerator and denominator; if the
aggregate denominator remains zero, the aggregate rate is N/A.

`directEnemyHits == 0` is likewise valid. Hit rate can be 0% when total shots
are positive; penetration rate is N/A unless the aggregate has at least one
direct enemy hit.

Zero denominators are metric availability states, not battle rejection
reasons. The proposed direction is therefore confirmed by 14 supported
zero-shot observations, all internally consistent.

## 5. Closed rejection-reason catalog

Every rejected row receives one deterministic primary reason per metric using
the following precedence. The names below are the frozen wire values for v1.

1. `partial_replay` — no valid Full results;
2. `results_provenance_missing` — not proven to come from replay results;
3. `parser_too_old` — parser version below 6 or absent;
4. `unsupported_schema` — feature schema is absent or not exactly 2;
5. `unsupported_mode` — battle type, bonus type, or gameplay ID outside the
   exact allow-list;
6. `invalid_team_structure` — not exact two-team 15v15 input;
7. `vehicle_class_catalog_unavailable` — no resolver snapshot;
8. `vehicle_class_unknown` — descriptor not resolved;
9. `vehicle_class_conflict` — descriptor/key cross-check conflict;
10. `unsupported_vehicle_mechanics` — resolved SPG;
11. `missing_counters` — a metric-required counter is absent/null/wrong type;
12. `counter_out_of_range` — negative or above the frozen parser bound;
13. `counter_conflict` — a required invariant fails.

`malformed_results` remains a parser-level quality error and normally produces
Partial or missing feature inputs; it is not silently translated into a v1
zero. Unknown future reasons must fail closed and be surfaced as unavailable,
not treated as eligible.

For a valid but zero denominator, expose `zero_denominator_battles` separately;
do not use `invalid_denominator` as the primary rejection reason.

## 6. Non-SPG contract

### 6.1 Counters

The only common funnel is:

`shots -> directEnemyHits -> piercingEnemyHits`

`directTeamHits` is a separate diagnostic fact. `directHits` and `piercings`
remain integrity cross-checks. `explosionHits` is a separate server-reported
count. `damageDealt` is an adjacent result.

In the 1,057 supported non-SPG battles:

- `directHits == directEnemyHits + directTeamHits`: 1,057/1,057;
- `directEnemyHits <= shots`: 1,057/1,057;
- `piercingEnemyHits <= directEnemyHits`: 1,057/1,057;
- `piercings == piercingEnemyHits`: 1,057/1,057;
- team hits were positive in 21;
- explosion hits were positive in 102;
- `directEnemyHits + explosionHits > shots` in 28;
- `explosionHits > shots` in 2;
- damage was positive with zero penetrations in 8;
- damage was positive with neither direct nor explosion hits in 1;
- direct enemy hits were positive with zero damage in 10.

Those observations support nested direct-hit counters, but explicitly reject a
combined direct-plus-explosion percentage and reject damage as the next causal
conversion stage.

### 6.2 Formulas

Internal ratios are finite fractions in `[0, 1]`; presentation may multiply by
100 and apply locale-aware rounding.

**Enemy hit rate**

```text
sum(directEnemyHits) / sum(shots)
```

Available only when the checked aggregate denominator is greater than zero.

**Penetration rate among direct enemy hits**

```text
sum(piercingEnemyHits) / sum(directEnemyHits)
```

Available only when the checked aggregate denominator is greater than zero.

Never calculate either rate as a mean of battle percentages. Never use
`directHits / shots` as enemy hit rate. Never use total damage per shot, hit, or
penetration as shell efficiency.

All integer sums must use checked arithmetic with a wider accumulator before
conversion to floating point. Overflow yields N/A plus a deterministic engine
error, never wraparound or saturation.

### 6.3 Damage wording

`damageDealt` is the server-reported total damage outcome for the battle. It can
include damage that is not attributable to a direct penetrating shell in the
final scalar payload, including ramming, fire, and explosion/splash effects.
It may be shown near the funnel, but must not be connected by an arrow from
penetrations and must not be described as conversion of those penetrations.

## 7. SPG decision

The available SPG subset has 19 supported Random 15v15 battles from only two
vehicle models: 10 S-51 and 9 M12. Aggregate raw totals were:

| Counter | Total | Per-battle observed range |
|---|---:|---:|
| Shots | 202 | 3-17 |
| Direct enemy hits | 73 | 2-7 |
| Enemy penetrations | 4 | 0-observed small count |
| Explosion hits | 154 | 2-14 |
| Damage | 19,960 HP | not used as a denominator |

All 19 had both direct enemy hits and explosion hits; 10/19 had
`directEnemyHits + explosionHits > shots`. At per-target level, 53 of 116 rows
had both direct and explosion counters above zero. All 19 had positive stun
duration, and 16/19 dealt damage with zero penetrations.

This proves that direct and explosion counts are not safe disjoint stages of a
single SPG funnel. It does not prove whether `explosionHits` counts vehicles,
contacts, or events for every shell mechanic, and it does not prove which
single shot incremented which counters. The subset is too small and narrow to
freeze a universal SPG rate contract.

**Decision:** SPG is excluded from `attempts-conversion-v1` with
`unsupported_vehicle_mechanics`. The product shows N/A, not zero and not the
non-SPG rates. Raw counters may still be parsed and retained for a later,
separate SPG contract. This is option B for Alpha 0.2: non-SPG funnel only, SPG
as N/A.

## 8. HE, HESH, splash, and special mechanics

- The final scalars do not provide a validated ammo-type ledger for every shot.
- `piercingEnemyHits` may support only the neutral phrase "server-reported
  penetrations among direct enemy hits".
- It cannot prove good or bad HE/HESH selection, ammo quality, aim choice, or
  shell efficiency.
- `explosionHits` remains a separate raw count for both SPG and non-SPG. It has
  no v1 rate because no honest universal denominator was established.
- The fact that `explosionHits` can exceed shots, and that direct plus explosion
  counts can exceed shots, prevents treating it as a disjoint conversion stage.
- Autoloaders, magazines, and autoreloaders do not change the arithmetic of
  server-reported final counters when all invariants hold, but v1 makes no claim
  about clip use, reload timing, opportunity, or individual shell sequence.
- Modes 29, 43, 107, 108, and 109, plus non-15v15 type-1 payloads, are excluded.
  Their mechanics and team structures are not normalized into Random 15v15.
- No diagnosis may say "wrong shell", "inaccurate HE", "poor penetration use",
  or "wrong ammunition" from this contract.

## 9. Coverage contract

Coverage is per metric. A common global coverage value is insufficient because
hit rate, penetration rate, explosion counts, and damage have different input
and denominator requirements.

Every aggregate metric carries at least:

```text
contract_version
total_battles
eligible_battles
contributing_battles
numerator_sum
denominator_sum
value: Option<f64>
rejection_reason_counts
zero_denominator_battles
```

`eligible_battles` means rows with valid scope, provenance, class, and required
raw inputs. `contributing_battles` means eligible rows with a positive
denominator for that rate. A valid zero-denominator row remains eligible and is
counted in `zero_denominator_battles`.

Rules:

- no selected battles (`0/0`): neutral empty state, value N/A;
- selected battles but zero eligible (`0/N`): value N/A and explicit rejection
  reason counts; never claim 0% performance;
- partial coverage: display `eligible_battles / total_battles` and do not imply
  the value describes the excluded rows;
- Full plus Partial: Partial contributes only to total and `partial_replay`;
- unresolved or conflicting class: contributes only to total and its reason;
- old parser/schema: contributes only to total and its reason;
- one eligible battle: a descriptive value is allowed with `1/1` coverage, but
  no trend or coaching confidence claim;
- session with only zero shots: the raw shot count is 0, both rates are N/A;
- mixed SPG/non-SPG: non-SPG rate uses only eligible non-SPG rows and exposes
  SPG rejections; there is no combined class rate;
- mixed supported/unsupported modes: supported rate uses only allow-listed rows
  and exposes mode rejections.

Never render "0% efficiency" when no attempts exist or "no penetrations" when
there were no direct enemy hits.

## 10. Aggregation contract

### 10.1 Single battle

Expose raw counters, eligibility, a stable reason when unavailable, and rates
only for positive denominators. A single battle is descriptive evidence only.

### 10.2 Session

Sum checked numerators and denominators across metric-eligible rows, then divide
once. Do not average per-battle rates. Keep values, coverage, zero-denominator
counts, and rejection reasons separate.

### 10.3 Last 10/30/100

Select exactly the last N battles by stable ordering:

```text
battle_time DESC, arena_id DESC
```

Then evaluate metric eligibility inside that selected window. Coverage is
eligible/selected total. Do not pull older rows merely to obtain N eligible
rows.

### 10.4 Vehicle

Use the positive result `wg_tank_id` as the stable vehicle identity. Never group
by display name or fuzzy vehicle key. Take one immutable catalog snapshot at
request start and resolve all rows against it. Return resolver version, catalog
schema/source version, protocol source, and resolution-state coverage with the
aggregate.

### 10.5 Mixed classes

Alpha 0.2 exposes one non-SPG segment. SPG and unresolved/conflicting rows stay
visible in total/coverage reasons but are not blended into the rate. A separate
SPG segment is deferred until its own contract exists.

## 11. Personal baseline and coaching decision

**Decision: defer baseline and coaching for this metric.** Alpha 0.2 should
first ship read-only counters, rates, and explicit coverage.

The existing `personal-baseline-v1` is point-in-time and has 10/30/100 windows,
but its current reference-window selection can continue backward until it has N
reference-eligible battles. The attempts/conversion range contract above
selects the latest N total battles first and does not backfill the window with
older rows. Reusing the current baseline without a new, explicit adapter would
therefore change accepted semantics or create a second window definition.

A later checkpoint may evaluate a per-vehicle baseline with:

- `battle_time < session.started_at` as the historical cutoff;
- stable tie ordering and no future leakage;
- historical rates calculated from sums;
- explicit contract/parser/schema coverage;
- a proposed minimum of 30 previous eligible battles and 3 eligible session
  battles, subject to a separate acceptance test;
- neutral comparative wording only.

Those thresholds are not part of `attempts-conversion-v1` and are not frozen by
this document. Causal coaching such as target choice, firing too quickly,
aiming quality, missed opportunities, or positioning remains prohibited.

## 12. Storage and provenance design

### 12.1 Current pipeline and loss points

Current parser version 5 stores:

- `P.shots` as `Battle.shots` / SQLite `shots`;
- broad `P.directHits` as `Battle.hits` / SQLite `hits`;
- broad `P.piercings` as `Battle.penetrations` / SQLite `penetrations`;
- `P.damageDealt` as `Battle.damage` / SQLite `damage`.

It discards:

- `P.directEnemyHits`;
- `P.directTeamHits`;
- `P.piercingEnemyHits`;
- `P.explosionHits`;
- all per-target detail rows after parsing.

The current UI's broad `hits / shots` value is not an
`attempts-conversion-v1` enemy hit rate and must not be reused as one.

### 12.2 Minimal raw additions

Add nullable raw facts to Rust, SQLite, and TypeScript:

| Field | Rust | SQLite | TypeScript |
|---|---|---|---|
| `direct_enemy_hits` | `Option<i64>` | `INTEGER NULL CHECK(value>=0 AND value<=2000)` | `number \| null` |
| `direct_team_hits` | `Option<i64>` | same | `number \| null` |
| `piercing_enemy_hits` | `Option<i64>` | same | `number \| null` |
| `explosion_hits` | `Option<i64>` | same | `number \| null` |

Keep existing broad `hits` and `penetrations` as explicit compatibility and
integrity inputs; do not silently redefine them. Do not persist percentages,
rounded rates, raw JSON, full rosters, per-target identities, replay paths,
player names, or account IDs.

### 12.3 Versions and provenance

The implementation checkpoint should use:

- replay parser version **6**;
- feature schema version **2** for newly parsed result features;
- SQLite `user_version` **8**;
- engine/DTO contract version **`attempts-conversion-v1`**;
- existing vehicle class resolver version, catalog schema/source version,
  protocol source, and resolution state from one immutable runtime snapshot.

`feature_schema_version=2` says the parser understands the new raw fields; it
does not turn a missing field into zero. Legacy rows retain their old/null
schema version.

Eligibility and rates should be calculated dynamically from raw facts and the
versioned engine. Do not persist rounded ratios. A nullable stored eligibility
reason is unnecessary and risks staleness; the deterministic engine returns
the reason from raw facts and provenance. Parser extraction errors remain
stored in the existing safe error-code mechanism.

For read-only aggregates, resolve vehicle class from one catalog snapshot and
return its safe provenance with the result. Do not expose a local path or local
installation fingerprint. If immutable historical class results later become
a product requirement, add a separate accepted snapshot-persistence contract;
do not improvise it in this implementation.

### 12.4 Flow

```text
raw replay
  -> parser v6: nullable scalar facts + extraction state
  -> Battle domain: raw facts, never percentages
  -> SQLite v8: nullable counters + existing provenance
  -> DTO: raw counters + per-metric aggregate contract
  -> attempts-conversion-v1 engine: eligibility, sums, rates, reasons
  -> UI: neutral labels, N/A, and explicit coverage
```

## 13. Migration and reprocessing

The inspected database remained healthy and unchanged at `user_version=7`.
It contained 563 battles: 60 Full and 503 Partial. All 60 Full rows were older
than parser v5 in that runtime snapshot and all 60 had replay-file processing
state; the 503 Partial rows did not. These are local-history counts, not a
population claim.

Migration v8 must be transactional and additive:

1. add the four nullable checked columns;
2. preserve every existing battle, session, challenge, replay-file state, and
   all current values;
3. leave all legacy new columns null;
4. do not backfill broad `hits` into `direct_enemy_hits`;
5. do not backfill broad `penetrations` into `piercing_enemy_hits`, even though
   equality held in this corpus, because the old row lacks v1 cross-check and
   parser provenance;
6. keep Partial as null/N/A;
7. reprocess stale Full rows only when their real source replay is present;
8. update the existing battle transactionally, without inserting a duplicate,
   changing session battle count, or generating duplicate feedback;
9. update new counters and parser/schema provenance only after a successful
   parse and validation;
10. on missing fields, conflict, corruption, or I/O error, preserve the existing
    battle and old parser provenance so a later retry remains possible;
11. recompute only consumers that actually depend on changed raw fields;
12. do not modify outcome, final frags, WN8 inputs/formula, Battle Pace, baseline,
    challenge digests/progress, session ownership, or battle identity.

Parser refresh currently has a narrow final-frags update path. R0.2c must extend
that path only enough to persist the new counters safely; it must not replace a
Full battle wholesale. Re-running the migration or reprocessing must be
idempotent and exactly once in logical effect.

Without a source replay there is no Full-only backfill. Such records remain N/A
for this feature indefinitely unless the source is supplied again.

## 14. Product wording

The heading "Attempts and conversion" / "Próby i konwersja" is acceptable only
as an aggregate-counter concept. Supporting copy must state that these are
final server-reported totals, not a causal per-shot timeline.

| English | Polish |
|---|---|
| Attempts and conversion | Próby i konwersja |
| Shots | Strzały |
| Direct enemy hits | Bezpośrednie trafienia przeciwników |
| Enemy penetrations | Penetracje przeciwników |
| Explosion hits | Trafienia eksplozją |
| Hit rate | Wskaźnik trafień |
| Penetration rate among direct enemy hits | Udział penetracji w bezpośrednich trafieniach przeciwników |
| Data coverage | Pokrycie danych |
| Not available: no shots | Niedostępne: brak strzałów |
| Not available: no direct enemy hits | Niedostępne: brak bezpośrednich trafień przeciwników |
| Not available for SPGs in this analysis version | Niedostępne dla artylerii w tej wersji analizy |
| X/Y battles have eligible data | X/Y bitew ma dane kwalifikujące się do tej metryki |

Prefer "hit rate" over "accuracy": accuracy can imply aim quality and currently
maps to the broader `directHits`. Avoid "conversion efficiency", "shell
efficiency", and any causal arrow from penetrations to damage.

## 15. Required implementation tests

### 15.1 Parser and raw facts

- canonical enemy/team hit extraction;
- `directEnemyHits != directHits` with team contacts;
- zero shots, zero enemy hits, and valid raw zeros;
- splash without direct hit;
- damage without penetration;
- damage without direct hit;
- direct hit without damage;
- penetration without damage;
- missing, null, string, floating, negative, and out-of-range counters;
- checked-add overflow while validating broad versus split hits;
- special mode where broad `directHits > shots`;
- Partial replay and invalid result block;
- result descriptor missing, class unknown, catalog unavailable, and key
  conflict;
- resolved SPG and each resolved non-SPG class;
- parser-version and feature-schema provenance;
- `details[*].damageRamming` fixture and explicit rejection of the nonexistent
  `rammingDamageDealt` spelling if that field is ever consumed;
- integer `details[*].fire`, including observed value 2, if researched later.

### 15.2 Domain and engine

- exact mode allow-list and the rejected 12v12 type-1 shape;
- ratios from aggregate sums, not a mean of ratios;
- zero denominators produce N/A, not zero or infinity;
- metric-independent coverage when penetration data is missing but hit data is
  valid;
- deterministic primary rejection precedence and reason counts;
- mixed Full/Partial, parser versions, schemas, modes, and classes;
- mixed SPG/non-SPG without blended rates;
- checked integer overflow and finite floating output;
- stable 10/30/100 ordering and no eligible-window backfill;
- same-vehicle grouping by `wg_tank_id` only;
- one immutable resolver snapshot per calculation;
- no future leakage if baseline support is ever added.

### 15.3 Storage and reprocessing

- migration v7 -> v8 on empty and realistic copied databases;
- new columns null on legacy rows;
- insert, read, update, Partial -> Full, restart, and cleanup merge preserve the
  four raw facts;
- stale parser reprocessing updates one logical battle;
- repeated scan/restart is idempotent;
- renamed/copied replay remains deduplicated;
- session battle count and session ownership are unchanged;
- failure after partial work rolls back;
- missing source replay remains N/A;
- failed/conflicting refresh preserves existing data and old parser version;
- outcome, final frags, WN8, Battle Pace, baseline, and challenge digests are
  byte/logically unchanged by the feature refresh.

### 15.4 Presentation

- N/A instead of false zero;
- `0/N` coverage makes no performance claim;
- partial coverage and rejection counts are visible;
- PL/EN labels and number grammar;
- broad current accuracy is not presented as enemy hit rate;
- SPG never receives non-SPG percentages;
- explosion count is visually separate from the direct-hit funnel;
- damage has no causal arrow from penetrations;
- no causal, ammo-choice, aim-quality, target-choice, or positioning wording.

## 16. Rejected metrics and recorder boundary

### 16.1 Rejected for v1

- broad `directHits / shots` labelled as enemy accuracy;
- mean of per-battle percentages;
- `directEnemyHits + explosionHits` as one hit numerator;
- damage per shot/hit/penetration labelled as shell quality or conversion;
- damage as the fourth funnel stage;
- old `hits` or `penetrations` as silent historical fallback;
- SPG using the non-SPG rates;
- fire or ramming conclusions from similar field names;
- shell-selection, aim-quality, target-choice, or positioning diagnoses;
- special-mode normalization into Random 15v15.

### 16.2 RECORDER REQUIRED

Final counters cannot establish:

- shot order or exact timing;
- ammo type and ammo switching per shot;
- aim-circle state or aim duration;
- target selected for each shot;
- missed firing opportunities;
- reload, clip, or autoreloader decisions;
- line of fire, obstruction, or cover state;
- player position, gun direction, exposure, or crossfire at shot time;
- which shot caused a direct, explosion, fire, ram, critical, or damage event;
- causal damage conversion per penetration;
- reaction time or tactical decision quality.

These remain recorder/event-protocol work unless a future versioned packet
decoder proves them. Final aggregates must not be substituted.

## 17. Alpha 0.2 scope classification

### IMPLEMENT NOW

- parser v6 extraction of the four missing nullable scalar counters;
- feature schema v2 and transactional SQLite v8 migration;
- safe stale-replay reprocessing without duplicates or session-count changes;
- exact Random 15v15 allow-list;
- existing resolver, fail-closed class eligibility, and non-SPG-only engine;
- enemy hit rate and penetration rate from sums;
- team-hit diagnostic count;
- separate explosion-hit count;
- adjacent damage fact with non-causal wording;
- per-metric N/A, coverage, reason counts, and PL/EN presentation;
- stable battle/session/vehicle/10-30-100 aggregation.

### DEFER

- any SPG counter/rate presentation beyond explicit N/A;
- a separate SPG mechanics contract;
- attempts/conversion personal baseline and coaching;
- per-target aggregates, `damageRamming`, and `fire` semantics;
- HE/HESH/ammo-type analysis;
- other battle modes and team structures;
- special-mechanic and clip/reload analysis.

### REJECT

- the metrics and fallbacks listed in section 16.1;
- one global coverage value for all metrics;
- treating missing, Partial, unresolved, conflicting, or zero-denominator data
  as zero performance.

### RECORDER REQUIRED

- every timing, position, opportunity, target-selection, ammo-choice, reload,
  and causal per-shot claim listed in section 16.2.

## 18. Open risks

1. The corpus is large but represents one local history, not the full player or
   vehicle population.
2. The observed client versions cover the audited Alpha-era builds; future
   client schemas require parser bounds, fail-closed handling, and regression
   fixtures.
3. The supported subset contains only `gameplayID=ctf`; encounter/assault or
   other future Random variants are not implicitly allowed.
4. The SPG subset contains only 19 battles and two models; that is why SPG is
   explicitly excluded rather than generalized.
5. Ammo type is not proven by the final scalar counters; HE/HESH interpretation
   remains unsafe.
6. Two supported non-SPG battles had more explosion hits than shots. The raw
   count is valid evidence, but its universal event unit remains unproven.
7. Vehicle-class eligibility depends on a valid local catalog snapshot. Missing
   or conflicting resolution must remain visible as coverage loss.
8. The prior research artifact used the wrong ramming detail spelling;
   `damageRamming` is the observed field.
9. The existing UI still has a broad `directHits / shots` accuracy display; it
   is outside this contract and must not be reused as the new enemy-hit metric.
10. Baseline integration would require a separate accepted window/cutoff
    contract to avoid conflicting 10/30/100 semantics.

## 19. Final implementation recommendation

Proceed with a narrowly scoped R0.2c implementing option **B**:

> non-SPG funnel plus explicit SPG N/A.

The 1,057 supported non-SPG observations satisfy every frozen direct-hit and
penetration invariant, including team-hit separation. Zero-shot, splash,
non-penetrating damage, direct-hit-without-damage, and special-mode anomalies
are represented in the contract rather than normalized away. The four missing
raw scalar fields, parser/schema provenance, exact mode allow-list, existing
fail-closed class resolver, per-metric coverage, and aggregation from sums are
sufficient for an honest feature without a recorder.

No baseline or coaching should be included in the first implementation.

**GO — `attempts-conversion-v1` is ready for implementation under the exact
scope and exclusions above.**
