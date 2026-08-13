# Team-relative results v1 — frozen contract

This document freezes the implementable contract for:

`team-relative-results-v1`

It is a research and design contract. It is not production code, does not
authorize scope beyond R0.3, and does not change parser, storage, analytics,
API, UI, security capabilities, or runtime behavior by itself.

## 1. Status

The contract is frozen for the implementation sequence defined in this
document. Its only purpose is to remove semantic and architectural ambiguity
before code is written.

This checkpoint:

- changes documentation only;
- performs no migration or reprocessing;
- does not implement parser, SQLite, Rust, TypeScript, React, or CSS changes;
- does not start R0.3c;
- does not modify the source preflight.

The final implementation recommendation and the single contract verdict are
recorded in sections 43 and 44.

## 2. Branch and HEAD

- Branch: `feature/replay-analytics-alpha-0.2`
- Frozen base HEAD: `ca17e60fb7cf1a499c9a9a164bdafb6ec5edc67f`
- Active replay parser at the base: `6`
- Active feature schema at the base: `2`
- Active SQLite schema at the base: `user_version=8`
- Production changes made by this contract phase: none

The planned versions in this document are future R0.3c versions. They are not
active merely because this document exists.

## 3. Source preflight

The research source is:

`docs/research/team-contribution-preflight-alpha-0.2.md`

The source remains an untracked local research artifact and is not modified by
this contract. Its confirmed properties are:

- 41 numbered sections;
- approximately 46,729 bytes;
- final recommendation to proceed to a frozen contract;
- no private data;
- corpus evidence based on 1,315 replay files;
- no production behavior changes.

This contract resolves the semantic decisions intentionally left open by the
preflight. It does not reinterpret the observed corpus.

## 4. Naming

Frozen internal contract name:

`team-relative-results-v1`

Frozen English UI name:

**Team-relative results**

Frozen Polish UI name:

**Wyniki na tle drużyny**

The following names and concepts are prohibited:

- Team Contribution;
- contribution score;
- impact;
- carry;
- player value;
- performance score.

The feature presents deterministic shares and positions relative to the
player's own team. It does not measure causality, decision quality, or effect
on victory.

## 5. Product boundaries

Version 1 contains exactly three independent fact groups:

1. Damage:
   - player damage;
   - own-team damage total;
   - damage share;
   - damage competition rank;
   - explicit tie information.
2. Final frags:
   - canonical player final frags;
   - own-team final-frag total;
   - final-frag share.
3. WG XP position:
   - competition rank based on final roster `xp`;
   - explicit tie information;
   - no XP share or contribution percentage.

Damage is the primary fact. Final-frag share and WG XP position are secondary
context. None of them is a quality classification.

Version 1 does not contain:

- assist shares or assist sums;
- spots, blocked, defence, capture, survival, received-damage, or stun shares;
- enemy-team comparisons;
- a composite or performance score;
- coaching, thresholds, baselines, trends, or challenges;
- class normalization;
- causal claims;
- roster persistence;
- on-demand replay parsing during report generation.

## 6. Supported scope

A battle is common-eligible only when all of the following are true:

- `DataQuality::Full`;
- source provenance is `replay_results`;
- parser version is exactly `7`;
- feature schema is exactly `3`;
- `battleType = 1`;
- `bonusType = 1`;
- `gameplayID = "ctf"`;
- initial roster exists;
- final roster exists;
- initial roster has exactly 30 participants;
- final roster has exactly 30 participants;
- the only teams are 1 and 2;
- each team has exactly 15 participants;
- initial and final roster keys agree exactly;
- every final roster row has exactly one rollout object;
- the own player is resolved exactly once;
- structural arithmetic is checked and finite within integer limits.

Unsupported in v1:

- Assault;
- Encounter;
- Grand Battles;
- Comp7;
- Frontline;
- respawn modes;
- special modes;
- expanded rosters;
- bot or AI roster structures;
- any other `battleType`, `bonusType`, or `gameplayID`.

`Full` alone is insufficient.

Outcome does not affect eligibility. Victory, Defeat, Draw, and structurally
valid Unknown outcome may all be eligible.

Battle Pace does not affect eligibility.

Vehicle class does not affect eligibility. SPG is not excluded.

`vehicle-class-resolver-v1` is not a dependency of this contract.

## 7. Own-player resolution

The frozen algorithm is:

1. Find exactly one non-`avatar` personal result record.
2. Read its positive `accountDBID`.
3. Keep that identifier only temporarily in parser memory.
4. Find exactly one final-roster row with the same `accountDBID`.
5. Resolve that row's arena vehicle key and team.
6. Compute anonymous team aggregates and relative counts.
7. Remove the identity before constructing domain facts.

The following fallbacks are prohibited:

- vehicle descriptor;
- team plus vehicle descriptor;
- player name;
- vehicle name;
- fuzzy matching;
- first matching record;
- most likely record;
- `accountDBID = 0`.

No candidate produces `own_player_missing`.

More than one candidate produces `own_player_ambiguous`.

Identity must not enter:

- the domain fact model;
- SQLite;
- DTOs;
- logs;
- diagnostics;
- fixtures;
- documentation.

## 8. Common context

The frozen first-match validation order is:

1. Full replay quality;
2. replay-results provenance;
3. parser version exactly 7;
4. feature schema exactly 3;
5. exact supported mode identity;
6. initial roster present;
7. final roster present;
8. initial roster size exactly 30;
9. final roster size exactly 30;
10. exact teams 1 and 2;
11. exact 15 plus 15 team composition;
12. exact initial/final roster-key agreement;
13. exactly one rollout object per final row;
14. valid team assignment;
15. exactly one personal record;
16. positive own account identifier;
17. exactly one own-player join;
18. own team in `{1, 2}`;
19. structural agreement of the own row;
20. no checked-arithmetic overflow in common structural processing.

Common context is independent of:

- the presence or value of a damage scalar;
- the presence or value of a frag scalar;
- the presence or value of an XP scalar;
- assist;
- outcome;
- Battle Pace;
- WN8;
- vehicle class or catalog;
- challenges;
- baselines;
- trends.

A scalar mismatch affects only its metric.

Checked team sums are evaluated within their metric after per-scalar range
validation. With the frozen ranges and team size of 15, the mathematical
maximums fit safely in signed 64-bit integers. Any impossible overflow detected
by the implementation is treated as `numeric_overflow` and fails the complete
report row closed; it is never wrapped, clamped, or converted to zero.

## 9. Common reasons

The common reason catalog contains exactly 15 codes in this order:

1. `partial_replay`
2. `results_provenance_missing`
3. `parser_too_old`
4. `unsupported_feature_schema`
5. `unsupported_mode`
6. `missing_initial_roster`
7. `missing_final_roster`
8. `roster_size_conflict`
9. `roster_key_conflict`
10. `duplicate_rollout`
11. `invalid_team_assignment`
12. `own_player_missing`
13. `own_player_ambiguous`
14. `player_row_conflict`
15. `numeric_overflow`

One common-ineligible battle receives exactly the first matching reason.

`player_row_conflict` is limited to structural conflict in:

- team;
- arena key;
- descriptor or metadata identity;
- rollout ownership.

It does not include damage, frag, or XP scalar mismatch. Those conflicts are
metric-specific.

## 10. Damage facts

Required sources:

- canonical player damage: existing `battles.damage`;
- own final-roster damage: `damageDealt`;
- every own-team final-roster damage: `damageDealt`.

Requirements:

- exactly 15 own-team values;
- every value is an integer;
- every value is in `0..=200000`;
- own roster damage equals canonical player damage;
- the team sum uses checked arithmetic;
- team damage total is at least player damage.

The damage metric reason catalog is appended after the common catalog:

16. `damage_missing`
17. `damage_out_of_range`
18. `damage_conflict`

Classification:

- absent scalar: `damage_missing`;
- negative, non-integer, or greater than 200000:
  `damage_out_of_range`;
- own scalar mismatch or player damage greater than team damage:
  `damage_conflict`.

A damage failure does not block frags or XP.

## 11. Damage share

Per-battle formula:

```text
damageShare = playerDamage / teamDamage
```

The own player is included in `teamDamage`.

When `teamDamage > 0`:

- the battle contributes to share aggregation;
- `damageShare` is finite and in `[0, 1]`;
- player damage zero is a real `0%`.

When `teamDamage = 0`:

- damage remains metric-eligible;
- `zeroDenominatorBattles` increases by one;
- `contributing=false`;
- share is `null` / N/A;
- damage rank remains available.

Session and recent share use sums:

```text
sum(playerDamage for contributing battles)
/
sum(teamDamage for contributing battles)
```

Prohibited:

- mean or median of per-battle shares as the headline;
- clamping;
- damage plus assist;
- enemy-team denominator;
- target-quality inference.

## 12. Damage rank

Damage uses competition rank.

For one eligible battle:

```text
greaterCount = own-team players with damage strictly greater than playerDamage
equalCount   = own-team players, including the player, with equal damage
rankStart    = greaterCount + 1
rankEnd      = rankStart + equalCount - 1
```

Invariants:

- team size is 15;
- `greaterCount` is in `0..=14`;
- `equalCount` is in `1..=15`;
- `greaterCount + equalCount <= 15`;
- `rankStart` is in `1..=15`;
- `rankEnd` is in `rankStart..=15`;
- a tie exists exactly when `equalCount > 1`.

Example:

```text
greaterCount = 1
equalCount   = 2
rankStart    = 2
rankEnd      = 3
```

The presentation is a shared position `2–3/15`.

Prohibited:

- dense rank;
- arbitrary ordinal rank;
- random tie-breaking;
- identity-based tie-breaking;
- average, median, percentile, or typical rank.

## 13. Final-frag facts

The player numerator is canonical `battles.frags` under
`final-frags-v1`.

Allowed source:

- `P.kills`;
- optional exact confirmation through `R[2].frags`.

Prohibited source:

- `R[1].frags`;
- broad fallback;
- roster-first override of canonical player frags.

Roster requirements:

- exactly 15 own-team final `kills` values;
- every value is an integer;
- every value is in `0..=15`;
- own roster kills equal canonical player frags;
- checked team sum;
- team total is in `0..=15`;
- player frags do not exceed team frags.

Metric reason catalog:

16. `frags_missing`
17. `frags_out_of_range`
18. `frags_conflict`

A frag failure does not block damage or XP.

No frag rank is included in v1.

## 14. Frag share

Per-battle formula:

```text
fragShare = playerFrags / teamFrags
```

When `teamFrags > 0`:

- the battle contributes;
- player frags zero is a real `0%`;
- share is finite and in `[0, 1]`.

When `teamFrags = 0`:

- the metric remains eligible;
- `zeroDenominatorBattles` increases by one;
- the battle is non-contributing;
- share is `null` / N/A.

Session and recent aggregation:

```text
sum(playerFrags for contributing battles)
/
sum(teamFrags for contributing battles)
```

Frag share must not be interpreted as:

- target-selection quality;
- kill-conversion quality;
- finishing skill;
- carry.

## 15. XP facts

The player value is canonical `battles.original_xp`.

The roster value is final roster `xp`.

Requirements:

- exactly 15 own-team XP values;
- every value is an integer;
- every value is in `0..=100000`;
- own roster XP equals canonical `original_xp`;
- ranking arithmetic is checked.

Metric reason catalog:

16. `xp_missing`
17. `xp_out_of_range`
18. `xp_conflict`

An XP failure does not block damage or frags.

`battles.xp` is not a fallback for `original_xp`.

## 16. XP rank

XP uses the same competition-rank algorithm as damage:

```text
greaterCount = own-team players with xp strictly greater than playerXp
equalCount   = own-team players, including the player, with equal xp
rankStart    = greaterCount + 1
rankEnd      = rankStart + equalCount - 1
```

The same 15-player and tie invariants apply.

Prohibited:

- XP share;
- player XP sum in the public report;
- team XP sum in the public report;
- average or median XP rank;
- XP percentile;
- XP contribution score.

The rank is a position in the final World of Tanks XP result, not an
outcome-neutral performance score.

## 17. Tie semantics

Competition-rank ties are frozen for damage and XP.

`equalCount` always includes the player.

One battle contributes to exactly one rank-distribution bucket using
`rankStart`, even when `rankEnd > rankStart`.

The tie range remains reconstructable from:

```text
rankStart = greaterCount + 1
rankEnd   = rankStart + equalCount - 1
```

Aggregated reports contain:

- `tiedBattles`;
- `metricEligibleBattles`;
- an exact 15-bucket distribution by `rankStart`.

No scalar aggregate rank exists.

## 18. Null, zero, and eligibility

Frozen rules:

- missing input makes only that metric ineligible;
- malformed or out-of-range input makes only that metric ineligible;
- scalar conflict makes only that metric ineligible;
- a valid zero remains zero;
- positive denominator plus zero numerator is `0%`;
- zero denominator is eligible, non-contributing, and N/A;
- common failure makes all metrics common-ineligible;
- one missing metric does not block the other metrics;
- null is never converted to zero;
- missing values are never inferred or repaired.

Damage with a zero denominator still has a rank.

Frags with a zero denominator do not become a metric rejection.

XP has no denominator semantics.

## 19. Numeric ranges

Frozen scalar ranges:

| Fact | Per-player range | Team range |
| --- | ---: | ---: |
| Damage | `0..=200000` | `0..=3000000` |
| Final frags | `0..=15` | `0..=15` |
| WG XP | `0..=100000` | not persisted or exposed |
| Team player count | exactly `15` | exactly `15` |
| Rank greater count | `0..=14` | n/a |
| Rank equal count | `1..=15` | n/a |

All persisted counts and totals are integers.

All sums use checked arithmetic.

All public counts must fit TypeScript safe integers.

All public shares must be finite and in `[0, 1]`.

No value is clamped, wrapped, truncated, or replaced by a default.

## 20. Storage table

Frozen future SQLite version:

`user_version=9`

Frozen table:

`team_relative_facts`

Relationship:

- exactly zero or one row per battle;
- `battle_id` is both primary key and foreign key;
- deletion cascades from `battles`.

Conceptual key:

```sql
battle_id INTEGER PRIMARY KEY
  REFERENCES battles(id)
  ON DELETE CASCADE
```

The table must never store:

- roster rows;
- participant names;
- account identifiers;
- arena identifiers;
- other-player vehicle identities;
- raw JSON;
- team composition;
- a list of 15 scalar values.

Row semantics are:

1. Common eligible:
   - the joined battle is `DataQuality::Full`;
   - parser/feature/fact versions are exactly `7/3/1`;
   - `common_reason IS NULL`;
   - `team_player_count = 15`;
   - each metric has either all required facts and no metric reason, or
     exactly one metric reason and all of that metric's facts null.
2. Common-ineligible Full:
   - the joined battle is `DataQuality::Full`;
   - parser/feature/fact versions are exactly `7/3/1`;
   - `common_reason IS NOT NULL`;
   - `common_reason != 'partial_replay'`;
   - `team_player_count IS NULL`;
   - every metric fact is null;
   - every metric reason is null.
3. Current Partial sentinel:
   - the joined battle is `DataQuality::Partial`;
   - parser version is exactly `7`;
   - feature schema is null;
   - fact schema is exactly `1`;
   - `common_reason = 'partial_replay'`;
   - `team_player_count IS NULL`;
   - every metric fact is null;
   - every metric reason is null.
4. No row:
   - no team fact may be inferred from player-only `battles` columns;
   - a legacy battle that does not declare current parser state maps
     fail-closed to `parser_too_old`;
   - a current Full `7/3` battle without a fact row is
     `report_invariant_violation`;
   - a current Partial `7/NULL` battle without its sentinel row is
     `report_invariant_violation`;
   - any other parser-7 or unknown-version combination without the required
     row is `report_invariant_violation`.

## 21. SQLite constraints

The future migration must implement equivalent constraints to this conceptual
DDL:

```sql
CREATE TABLE team_relative_facts (
  battle_id INTEGER PRIMARY KEY
    REFERENCES battles(id) ON DELETE CASCADE,
  fact_schema_version INTEGER NOT NULL
    CHECK (fact_schema_version = 1),
  common_reason TEXT NULL
    CHECK (
      common_reason IS NULL OR common_reason IN (
        'partial_replay',
        'results_provenance_missing',
        'parser_too_old',
        'unsupported_feature_schema',
        'unsupported_mode',
        'missing_initial_roster',
        'missing_final_roster',
        'roster_size_conflict',
        'roster_key_conflict',
        'duplicate_rollout',
        'invalid_team_assignment',
        'own_player_missing',
        'own_player_ambiguous',
        'player_row_conflict',
        'numeric_overflow'
      )
    ),
  team_player_count INTEGER NULL
    CHECK (team_player_count IS NULL OR team_player_count = 15),

  team_damage_total INTEGER NULL
    CHECK (
      team_damage_total IS NULL OR
      team_damage_total BETWEEN 0 AND 3000000
    ),
  damage_greater_count INTEGER NULL
    CHECK (
      damage_greater_count IS NULL OR
      damage_greater_count BETWEEN 0 AND 14
    ),
  damage_equal_count INTEGER NULL
    CHECK (
      damage_equal_count IS NULL OR
      damage_equal_count BETWEEN 1 AND 15
    ),
  damage_reason TEXT NULL
    CHECK (
      damage_reason IS NULL OR damage_reason IN (
        'damage_missing',
        'damage_out_of_range',
        'damage_conflict'
      )
    ),

  team_frags_total INTEGER NULL
    CHECK (
      team_frags_total IS NULL OR
      team_frags_total BETWEEN 0 AND 15
    ),
  frags_reason TEXT NULL
    CHECK (
      frags_reason IS NULL OR frags_reason IN (
        'frags_missing',
        'frags_out_of_range',
        'frags_conflict'
      )
    ),

  xp_greater_count INTEGER NULL
    CHECK (
      xp_greater_count IS NULL OR
      xp_greater_count BETWEEN 0 AND 14
    ),
  xp_equal_count INTEGER NULL
    CHECK (
      xp_equal_count IS NULL OR
      xp_equal_count BETWEEN 1 AND 15
    ),
  xp_reason TEXT NULL
    CHECK (
      xp_reason IS NULL OR xp_reason IN (
        'xp_missing',
        'xp_out_of_range',
        'xp_conflict'
      )
    ),

  CHECK (
    (common_reason IS NOT NULL
      AND team_player_count IS NULL
      AND team_damage_total IS NULL
      AND damage_greater_count IS NULL
      AND damage_equal_count IS NULL
      AND damage_reason IS NULL
      AND team_frags_total IS NULL
      AND frags_reason IS NULL
      AND xp_greater_count IS NULL
      AND xp_equal_count IS NULL
      AND xp_reason IS NULL)
    OR
    (common_reason IS NULL AND team_player_count = 15)
  ),

  CHECK (
    common_reason IS NOT NULL OR
    (
      (damage_reason IS NULL
        AND team_damage_total IS NOT NULL
        AND damage_greater_count IS NOT NULL
        AND damage_equal_count IS NOT NULL
        AND damage_greater_count + damage_equal_count <= 15)
      OR
      (damage_reason IS NOT NULL
        AND team_damage_total IS NULL
        AND damage_greater_count IS NULL
        AND damage_equal_count IS NULL)
    )
  ),

  CHECK (
    common_reason IS NOT NULL OR
    (
      (frags_reason IS NULL AND team_frags_total IS NOT NULL)
      OR
      (frags_reason IS NOT NULL AND team_frags_total IS NULL)
    )
  ),

  CHECK (
    common_reason IS NOT NULL OR
    (
      (xp_reason IS NULL
        AND xp_greater_count IS NOT NULL
        AND xp_equal_count IS NOT NULL
        AND xp_greater_count + xp_equal_count <= 15)
      OR
      (xp_reason IS NOT NULL
        AND xp_greater_count IS NULL
        AND xp_equal_count IS NULL)
    )
  )
);
```

`fact_schema_version` has no default.

Every metric column is nullable and has no default zero.

Player numerators remain only in `battles`:

- `damage`;
- `frags`;
- `original_xp`.

They are not duplicated in the fact table.

## 22. Parser and feature-schema versions

Frozen future versions:

- replay parser: `7`;
- feature schema: `3`;
- SQLite: `9`;
- fact schema: `1`.

Parser 7 may use identity only temporarily during parsing.

Parser output contains anonymous facts only.

Feature schema 3 identifies the complete additive Full-result feature payload
and is an additive superset of schema 2. It is not a general parser-version
marker.

Feature schema 3 is not assigned to Partial because Partial has no complete
final-result feature payload. The only current states are therefore:

- current Full: parser `7`, feature schema `3`;
- current Partial: parser `7`, feature schema `NULL`.

Feature schema must not be inferred from fact-row presence. Implementations
must not assign schema 3 to Partial, invent schema 0, or replace a missing
schema with zero. Parser version and feature schema have separate meanings.

Existing core consumers must explicitly accept the schemas whose existing
facts they support. Consumers that use only schema-1 core facts must accept
`1 | 2 | 3` after equivalence tests.

Current Full team-relative facts require exactly schema 3. The only exception
is the exact current Partial sentinel defined below, which requires a null
feature schema.

Attempts and Conversion must preserve coverage when a replay moves from
schema 2 to schema 3. The preferred compatibility rule is:

- schema 3 contains all schema-2 Attempts and Conversion facts;
- Attempts and Conversion explicitly accepts `2 | 3`;
- its formulas, reasons, coverage, and contract version do not change.

R0.3c must audit every schema gate before implementation.

If schema 3 would reduce Attempts and Conversion coverage, R0.3c stops.

### 22.1. Normative version-state matrix

The engine must evaluate the joined `battles` and `team_relative_facts` state
according to this exhaustive matrix before aggregating facts.

#### State A: current Full facts

The legal state is:

- `DataQuality::Full`;
- parser version exactly `7`;
- feature schema exactly `3`;
- fact row present;
- fact schema exactly `1`.

The fact row is either:

1. Common eligible:
   - `common_reason IS NULL`;
   - `team_player_count = 15`;
   - every metric has either a complete success state or a complete failure
     state.
2. Common-ineligible Full:
   - `common_reason` is one of the frozen common reasons except
     `partial_replay`;
   - `team_player_count` and all metric facts and metric reasons are null.

#### State B: current Partial sentinel

The only legal current Partial state is:

- `DataQuality::Partial`;
- parser version exactly `7`;
- feature schema is null;
- fact row present;
- fact schema exactly `1`;
- `common_reason = 'partial_replay'`;
- `team_player_count IS NULL`;
- `team_damage_total IS NULL`;
- `damage_greater_count IS NULL`;
- `damage_equal_count IS NULL`;
- `damage_reason IS NULL`;
- `team_frags_total IS NULL`;
- `frags_reason IS NULL`;
- `xp_greater_count IS NULL`;
- `xp_equal_count IS NULL`;
- `xp_reason IS NULL`.

This sentinel is valid current parser output. It is common-ineligible,
increments `partial_replay`, is not `parser_too_old`, is not storage
corruption, produces no false zero, and produces no metric missing or invalid
reason.

#### State C: legacy or not enriched

A battle without a fact row is legacy when it does not declare current parser
state: its parser version is absent or older than `7`. An old or absent feature
schema does not by itself promote the battle to a current state.

The engine classifies this battle as `parser_too_old`. It does not invent
`partial_replay`, metric reasons, totals, or rank inputs. State C is
common-ineligible and does not invalidate the complete report.

#### State D: storage invariant violation

Every combination outside states A, B, and C is invalid. This includes at
least:

1. Full, parser 7, schema 3, without a fact row;
2. Partial, parser 7, schema null, without a fact row;
3. a fact row with parser version other than exactly 7;
4. a fact row with fact schema other than exactly 1;
5. a Partial sentinel with feature schema 3;
6. a Full fact row with a null feature schema;
7. `common_reason = 'partial_replay'` for `DataQuality::Full`;
8. `DataQuality::Partial` with a common reason other than `partial_replay`;
9. a Partial sentinel with non-null `team_player_count`;
10. a Partial sentinel with any non-null metric fact;
11. a Partial sentinel with any non-null metric reason;
12. a parser-7/schema-null fact row without `partial_replay`;
13. parser 7/schema 3 with `DataQuality::Partial`;
14. an unknown parser, feature-schema, or fact-schema version;
15. any current-state battle without its required fact row.

Each State D combination returns `report_invariant_violation`. It must not be
degraded to N/A or `parser_too_old`.

### 22.2. Conditional fact-row version gate

The exact current Partial sentinel requires parser/feature/fact versions
`7/NULL/1`, `partial_replay`, and the exact empty metric state defined in State
B.

Every other fact row requires versions exactly `7/3/1`.

There are no other exceptions. The gate must not use `parser >= 7`,
`schema >= 3`, or `fact schema >= 1`; unknown future versions fail closed as
`report_invariant_violation`.

### 22.3. Required engine read model

The future R0.3d storage read model must include:

- `data_quality`;
- `parser_version`;
- `feature_schema_version`;
- fact-row presence;
- `fact_schema_version`;
- `common_reason`;
- the remaining anonymous team-relative facts.

`data_quality` is required to distinguish the legal Partial sentinel from an
illegal Full/schema-null state and an illegal Partial/schema-3 state. It must
not be inferred from `common_reason`.

The read model must not read a replay or roster.

### 22.4. Partial coverage aggregation

For one legal Partial sentinel:

- `selectedBattles` increases by one;
- `commonContext.ineligibleBattles` increases by one;
- common reason `partial_replay` increases by one.

For each of damage, frags, and XP position:

- `metricIneligibleBattles` increases by one;
- rejection reason `partial_replay` increases by one;
- `missingBattles` and `invalidBattles` do not increase;
- contributing, zero-denominator, rank-distribution, and sum fields do not
  increase.

The Partial sentinel never increases `damage_missing`, `frags_missing`,
`xp_missing`, or any metric-invalid reason.

### 22.5. SQLite compatibility

The existing R0.3c DDL represents the Partial sentinel without changes:

- `common_reason = 'partial_replay'`;
- `team_player_count IS NULL`;
- all metric facts are null;
- all metric reasons are null.

Version-state consistency is checked by joining the fact row to `battles`.
The fact table does not gain feature schema, data quality, a sentinel flag, a
new schema version, or a backfill.

## 23. Reconciliation

Reprocessing is required because historical rows do not contain anonymous team
facts.

Eligible reconciliation cohort:

- Full battle rows;
- parser versions 2, 3, 4, 5, or 6;
- readable source replay;
- stable replay identity;
- no conflicting existing fact row.

Partial behavior:

- parser 7 may write a common-ineligible `partial_replay` row only after
  safely confirming Partial;
- no false totals or zero facts may be written.

Missing source behavior:

- the battle remains unchanged;
- no fact row is created;
- unchanged legacy rows remain N/A through `parser_too_old`;
- player-only columns are not used to invent team facts.

Batch contract:

- at most 100 candidates per invocation;
- stable ascending order by `battle_time`, then `battle_id`;
- cursor contains `battle_time` plus `battle_id`;
- bounded and resumable.

Transaction contract:

- one transaction per battle;
- no partially written battle/facts pair;
- provenance updates only after complete validation.

Existing-row behavior:

- identical result: no-op;
- different result: preserve old row and report `facts_conflict`;
- never overwrite a conflicting row automatically.

Second successful pass:

- zero changed rows;
- identical digests;
- identical counts.

One batch reports:

- `scanned`;
- `enriched`;
- `already_current`;
- `partial`;
- `unsupported`;
- `skipped_no_source`;
- `conflicts`;
- `errors`;
- `nextCursor`;
- `done`.

Public status contains no paths or identities.

Reprocessing must not change:

- battle or replay identity;
- session membership;
- BattleOutcome;
- Battle Pace;
- WN8 or expected values;
- challenges;
- baselines;
- trends;
- Attempts and Conversion facts.

## 24. Session selection

Session scope selects all battles assigned to one existing session.

Frozen behavior:

- missing session returns `session_not_found`;
- empty session returns a valid empty report;
- selection uses one bounded query;
- rows are deterministically ordered by `battle_time ASC, id ASC`;
- the aggregate is order-independent;
- eligibility is evaluated after selection;
- no replay is read;
- no roster is loaded;
- no write occurs.

The report is aggregate-only and does not expose battle identifiers.

## 25. Recent selection

Supported recent windows are exactly:

- 10;
- 30;
- 100.

The window is validated before SQLite access.

Selection order is:

```text
battle_time DESC,
arena_id DESC
```

The query first selects exactly the newest N battle rows. Eligibility is
evaluated afterward.

There is no eligible backfill from older rows.

Reporting uses:

- one bounded SELECT;
- one `LEFT JOIN team_relative_facts`;
- no N+1;
- no replay reads;
- no roster load;
- one deterministic engine pass.

Internal use of `arena_id` for stable selection does not authorize exposing or
logging it.

## 26. Report top-level shape

Frozen public shape:

```json
{
  "contractVersion": "team-relative-results-v1",
  "scope": {},
  "selectedBattles": 0,
  "commonContext": {},
  "damage": {},
  "frags": {},
  "xpPosition": {}
}
```

Session scope:

```json
{
  "type": "session",
  "sessionId": "opaque-session-id"
}
```

Recent scope:

```json
{
  "type": "recent",
  "window": 10
}
```

`window` is exactly 10, 30, or 100.

All public keys use camelCase.

The report contains no:

- account or arena identifiers;
- roster;
- replay paths;
- raw payloads;
- nicknames;
- vehicle list;
- backend display strings.

## 27. Common DTO

`commonContext` contains:

```text
eligibleBattles
ineligibleBattles
rejectionReasons
```

`rejectionReasons` contains exactly 15 entries in the frozen common-reason
order. Every entry is:

```json
{
  "code": "partial_replay",
  "battles": 0
}
```

Invariants:

```text
eligibleBattles + ineligibleBattles = selectedBattles
sum(rejectionReasons[*].battles) = ineligibleBattles
```

Every common-ineligible battle contributes to exactly one reason.

## 28. Damage DTO

`damage` contains exactly:

```text
selectedBattles
commonEligibleBattles
metricEligibleBattles
metricIneligibleBattles
missingBattles
invalidBattles
contributingBattles
zeroDenominatorBattles
playerDamageSum
teamDamageSum
share
tiedBattles
rankDistribution
rejectionReasons
```

`rankDistribution` contains exactly 15 ordered entries:

```json
{
  "rank": 1,
  "battles": 0
}
```

`rejectionReasons` contains exactly 18 ordered entries:

- the 15 common reasons;
- `damage_missing`;
- `damage_out_of_range`;
- `damage_conflict`.

Common-ineligible battles contribute their common reason. Common-eligible but
damage-ineligible battles contribute their metric reason.

## 29. Frags DTO

`frags` contains exactly:

```text
selectedBattles
commonEligibleBattles
metricEligibleBattles
metricIneligibleBattles
missingBattles
invalidBattles
contributingBattles
zeroDenominatorBattles
playerFragsSum
teamFragsSum
share
rejectionReasons
```

`rejectionReasons` contains exactly 18 ordered entries:

- the 15 common reasons;
- `frags_missing`;
- `frags_out_of_range`;
- `frags_conflict`.

Frags has no rank distribution.

## 30. XP DTO

`xpPosition` contains exactly:

```text
selectedBattles
commonEligibleBattles
metricEligibleBattles
metricIneligibleBattles
missingBattles
invalidBattles
tiedBattles
rankDistribution
rejectionReasons
```

`rankDistribution` contains exactly 15 ordered buckets.

`rejectionReasons` contains exactly 18 ordered entries:

- the 15 common reasons;
- `xp_missing`;
- `xp_out_of_range`;
- `xp_conflict`.

The XP DTO contains no share or XP totals.

## 31. Report invariants

For every metric:

```text
metricEligibleBattles + metricIneligibleBattles = selectedBattles
commonEligibleBattles = commonContext.eligibleBattles
sum(rejectionReasons[*].battles) = metricIneligibleBattles
```

Damage:

```text
missingBattles = count(damage_missing)
invalidBattles = count(damage_out_of_range) + count(damage_conflict)
contributingBattles + zeroDenominatorBattles = metricEligibleBattles
sum(rankDistribution[*].battles) = metricEligibleBattles
tiedBattles <= metricEligibleBattles
playerDamageSum <= teamDamageSum
teamDamageSum = 0 iff share = null
teamDamageSum > 0 implies share = playerDamageSum / teamDamageSum
share, when present, is finite and in [0, 1]
```

Damage sums include contributing battles only.

Frags:

```text
missingBattles = count(frags_missing)
invalidBattles = count(frags_out_of_range) + count(frags_conflict)
contributingBattles + zeroDenominatorBattles = metricEligibleBattles
playerFragsSum <= teamFragsSum
teamFragsSum = 0 iff share = null
teamFragsSum > 0 implies share = playerFragsSum / teamFragsSum
share, when present, is finite and in [0, 1]
```

Frag sums include contributing battles only.

XP:

```text
missingBattles = count(xp_missing)
invalidBattles = count(xp_out_of_range) + count(xp_conflict)
sum(rankDistribution[*].battles) = metricEligibleBattles
tiedBattles <= metricEligibleBattles
```

Every rank distribution:

- has exactly 15 buckets;
- is ordered 1 through 15;
- has no duplicate rank;
- assigns each eligible battle to its `rankStart` bucket exactly once.

An empty report has zero counts, zero sums, null shares, and complete zeroed
reason/rank catalogs.

## 32. Reason catalogs

Common catalog, exact order:

```text
partial_replay
results_provenance_missing
parser_too_old
unsupported_feature_schema
unsupported_mode
missing_initial_roster
missing_final_roster
roster_size_conflict
roster_key_conflict
duplicate_rollout
invalid_team_assignment
own_player_missing
own_player_ambiguous
player_row_conflict
numeric_overflow
```

Damage metric suffix:

```text
damage_missing
damage_out_of_range
damage_conflict
```

Frags metric suffix:

```text
frags_missing
frags_out_of_range
frags_conflict
```

XP metric suffix:

```text
xp_missing
xp_out_of_range
xp_conflict
```

No unknown or implementation-defined reason is allowed in a v1 report.

The first matching common reason wins. If common context is eligible, the
first matching reason within each metric's three-code order wins.

## 33. TypeScript validation

The future production runtime parser must reject:

- an unknown `contractVersion`;
- a v1-shaped report from another feature;
- snake_case;
- a missing field;
- an extra identity field;
- a missing reason;
- an unknown reason;
- a duplicate reason;
- incorrect reason order;
- incomplete rank distribution;
- duplicate rank;
- rank outside 1 through 15;
- inconsistent selected, eligible, or ineligible counts;
- inconsistent missing or invalid counts;
- inconsistent contributing or zero-denominator counts;
- inconsistent sums or share;
- rank-distribution sum mismatch;
- unsafe integer;
- fractional count;
- negative count;
- `NaN`;
- `Infinity`;
- null converted to zero;
- ratio outside `[0, 1]`.

The parser must not:

- clamp values;
- repair values;
- fill missing fields;
- normalize snake_case;
- accept a fallback contract.

An invalid report becomes:

`report_invariant_violation`

UI receives only a sanitized message.

## 34. UI semantics

The future UI is one compact card.

Primary presentation:

- damage share.

Secondary presentations:

- final-frag share;
- damage position distribution and details;
- XP position distribution and details.

Prohibited UI:

- one composite score;
- good/bad colors;
- coaching;
- carry or impact language;
- arbitrary thresholds;
- cross-session player ranking;
- average position.

Rank rules:

- no average-place headline;
- exact distribution is allowed;
- number of rank-1 battles is allowed;
- full distribution is available in details;
- ties are disclosed explicitly.

Coverage:

- compact;
- metric-specific;
- detailed on demand;
- no technical reason codes in normal presentation.

N/A:

- explicit;
- visually distinct from `0%`;
- never replaced with a dash that can be confused with zero.

The card must avoid the approximately 916-pixel vertical-layout problem
previously observed in Attempts and Conversion.

R0.3f must test:

- 1366×768;
- Windows 125% scaling;
- Polish and English;
- keyboard navigation;
- focus visibility;
- ARIA semantics;
- no horizontal overflow.

## 35. Internationalized labels

Feature:

| English | Polish |
| --- | --- |
| Team-relative results | Wyniki na tle drużyny |
| Damage share | Udział w obrażeniach drużyny |
| Final-frag share | Udział w końcowych fragach drużyny |
| Damage position in team | Miejsce w drużynie wg obrażeń |
| XP position in team | Miejsce w drużynie wg XP |
| Coverage | Pokrycie |
| Not available | Niedostępne |
| Tied | Remis na pozycji |

Mandatory WG XP explanation:

English:

> Based on the final XP value recorded by World of Tanks. The value may
> include outcome-dependent game bonuses.

Polish:

> Na podstawie końcowej wartości XP zapisanej przez World of Tanks. Wartość
> może uwzględniać premie zależne od wyniku bitwy.

Prohibited XP names:

- Pure base XP;
- outcome-neutral XP;
- Afterbattle XP score;
- contribution XP.

## 36. Security and privacy

Frozen requirements:

- local-only;
- query-only reports;
- no network;
- no telemetry;
- no export in R0.3;
- no roster persistence;
- no identity persistence;
- no identity logging;
- no raw replay path in a DTO;
- no raw payload in errors;
- no new Tauri capabilities;
- parameterized SQL;
- `trusted_schema=OFF`;
- `query_only=ON` for report connections or report transactions.

Identity exists only transiently in parser memory and is erased before domain
facts are constructed.

SQLite stores aggregate-only facts.

DTOs, logs, diagnostics, fixtures, documents, and UI contain no:

- nickname;
- account identifier;
- arena identifier;
- replay filename or path;
- roster row;
- team composition;
- raw result payload;
- token or secret.

Any identity leak is a BLOCKER.

## 37. Integration boundaries

Team-relative results does not change:

- WN8;
- expected values;
- personal baseline;
- vehicle baseline;
- session deviation;
- performance trends;
- challenges or challenge progress;
- Battle Pace;
- BattleOutcome;
- Attempts and Conversion;
- session creation;
- session membership;
- replay identity.

R0.3 does not add:

- team-share trends;
- team-share baselines;
- team-share challenges;
- team-share coaching;
- outcome correlations;
- causal insights.

Each future extension requires a separate contract.

## 38. Golden fixtures

Future tests must include at least:

1. Damage: player 3000, team 15000 gives 20%.
2. Damage zero numerator: player 0, positive team total gives real 0%.
3. Damage zero denominator: player 0 and team 0 remains eligible,
   non-contributing, N/A, with rank tie `1–15/15`.
4. Damage conflict: player greater than team gives `damage_conflict`.
5. Damage tie: greater 1, equal 2 gives `2–3/15`.
6. Frags: player 2, team 5 gives 40%.
7. Team frags zero remains eligible, non-contributing, N/A.
8. Missing frags leaves damage and XP eligible.
9. XP: greater 2, equal 1 gives `3/15`.
10. XP tie: greater 2, equal 3 gives `3–5/15`.
11. Missing own row gives `own_player_missing`.
12. Two own candidates give `own_player_ambiguous`.
13. Incomplete roster gives `roster_size_conflict`.
14. Initial/final key mismatch gives `roster_key_conflict`.
15. Duplicate rollout gives `duplicate_rollout`.
16. Wrong team gives `invalid_team_assignment`.
17. Scalar mismatch affects only the matching metric.
18. Partial replay gives `partial_replay`.
19. SPG remains eligible.
20. Draw remains eligible.
21. Checked overflow fails closed.
22. Session aggregation uses sum of sums, not mean of shares.
23. Recent selection applies N before eligibility and does not backfill.
24. Rank distribution contains exactly 15 ordered buckets and sums to
    eligible battles.
25. No identity appears in domain facts, SQLite, DTO, logs, or diagnostics.
26. Empty session returns a valid zero-count, null-share report.
27. Missing fact row with absent parser or parser 2 through 6 fails closed as
    `parser_too_old`.
28. Missing fact row with parser 7/schema 3 returns
    `report_invariant_violation`.
29. Schema 3 preserves all Attempts and Conversion v2 facts and coverage.
30. A second reconciliation pass is a no-op with identical digests.
31. Legal Partial sentinel (`Partial`, parser 7, schema null, fact schema 1,
    `partial_replay`, empty metrics) produces a valid report with
    `partial_replay`.
32. Current Partial without a fact row returns
    `report_invariant_violation`.
33. Partial with feature schema 3 returns `report_invariant_violation`.
34. Partial with any metric fact returns `report_invariant_violation`.
35. Partial with any metric reason returns `report_invariant_violation`.
36. Partial with a common reason other than `partial_replay` returns
    `report_invariant_violation`.
37. Full with `partial_replay` returns `report_invariant_violation`.
38. Full parser 7/schema null returns `report_invariant_violation`.
39. Full parser 7/schema 3 without a fact row returns
    `report_invariant_violation`.
40. Legacy Partial parser 2 through 6 without a fact row produces
    `parser_too_old`, not `partial_replay`.
41. Legacy Full parser 2 through 6 without a fact row produces
    `parser_too_old`.
42. A fact row joined to parser 6/schema 3/fact schema 1 returns
    `report_invariant_violation`.
43. Unknown fact schema returns `report_invariant_violation`.
44. Mixed scope containing current Full, current Partial, and legacy no-row
    battles classifies them respectively as eligible, `partial_replay`, and
    `parser_too_old`.

All fixtures are synthetic and identity-free.

## 39. Implementation sequence

R0.3c — parser and storage enrichment:

- parser 7;
- feature schema 3;
- SQLite 9;
- `team_relative_facts`;
- reconciliation;
- real-copy test;
- no public API or UI.

R0.3d — read-only engine:

- session and recent selection;
- a joined read model containing data quality, parser version, feature schema,
  fact-row presence, fact schema, common reason, and anonymous facts;
- sum-of-sums shares;
- rank distributions;
- independent coverage;
- no public API or UI.

R0.3e — backend API:

- DTO;
- serde;
- Tauri commands;
- TypeScript runtime parser;
- no UI.

R0.3f — UI:

- compact Polish/English card;
- accessibility;
- responsive behavior;
- no scoring.

R0.3g — final audit:

- parser through React;
- full synthetic corpus;
- fresh database;
- production-database copy;
- security and privacy;
- native Windows scaling test.

## 40. STOP conditions

R0.3c stops if:

- identity would have to be persisted;
- roster would have to be persisted;
- schema 3 would break Attempts and Conversion;
- null could not be distinguished from zero;
- reprocessing would alter an existing analysis;
- source identity were unstable;
- a conflicting existing row would have to be overwritten.

R0.3d stops if:

- metrics share one coverage;
- a headline uses mean of ratios;
- a scalar average rank is introduced;
- arithmetic can overflow;
- a non-finite share can escape;
- a composite is introduced.

R0.3e stops if:

- any private field enters the DTO;
- a query is unbounded;
- an error exposes a raw payload;
- TypeScript accepts a fallback.

R0.3f stops if:

- good/bad scoring appears;
- coaching appears;
- technical reason codes leak into normal UI;
- the layout is tall and dominant;
- N/A is absent or confused with zero;
- ties are hidden.

R0.3g stops if:

- any privacy leak occurs;
- a report path writes data;
- engine, DTO, TypeScript, and UI disagree;
- an existing subsystem regresses;
- missing data becomes false zero.

## 41. Known limitations

- Corpus evidence comes from one local client history and is not population
  sampling.
- Nine observed client builds do not guarantee future format stability.
- Assault, Encounter, and Grand Battle cohorts are not separately verified.
- Special and respawn modes remain unsupported.
- WG's XP formula is opaque and outcome-sensitive.
- Damage does not distinguish blind, environmental, self, or friendly-damage
  HP.
- Final-frag share reflects last-hit allocation and is not decision quality.
- Roster facts are available only while a source replay remains readable for
  reconciliation.
- Historical battles without a source replay remain N/A.
- The UI design is semantically frozen, not visually implemented.
- Native 1366×768 at Windows 125% remains a required R0.3f and R0.3g test.

## 42. Excluded scope

Explicitly excluded:

- assist shares and assist-component sums;
- spots share;
- blocked-damage share;
- defence or capture share;
- survival contribution;
- damage-received share;
- stun duration;
- enemy-team comparison;
- a composite score;
- good/bad classification;
- coaching;
- thresholds;
- baselines;
- trends;
- challenges;
- class normalization;
- non-standard modes;
- roster persistence;
- identity persistence;
- per-battle public scope;
- report-time replay parsing;
- exports;
- networking;
- telemetry.

No excluded item may be added as an implementation convenience.

## 43. Final recommendation

Proceed next with R0.3c only within this frozen contract:

- parser 7;
- feature schema 3 as an additive schema-2 superset;
- SQLite 9;
- anonymous one-to-one facts;
- bounded and idempotent reconciliation;
- strict Random 15v15 CTF;
- independent metric coverage;
- checked arithmetic;
- explicit ties;
- null and N/A preserved;
- no identity or roster persistence.

There are no unresolved semantic choices for v1. Implementation details may
vary only where they preserve every formula, reason order, invariant, privacy
boundary, and STOP condition in this document.

## 44. Final verdict

GO — team-relative-results-v1 is frozen and R0.3c parser/storage enrichment may begin.
