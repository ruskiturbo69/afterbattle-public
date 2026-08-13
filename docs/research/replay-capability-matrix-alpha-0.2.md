# R0.1 — Replay capability matrix for Alpha 0.2

Status: research artifact, not a production contract

Branch: `feature/replay-analytics-alpha-0.2`

Base checkpoint: `cf5c8396fc3a0044384b130eb5c074eb8201491a`
Verdict: **CONDITIONAL GO**

## 1. Scope and evidence

This document describes what Afterbattle can safely learn from the current
`.wotreplay` corpus and pipeline without a recorder mod. It does not change the
parser, database, DTOs, analytics, WN8, baseline, Battle Pace, challenges, or UI.

Evidence used:

- static review of the replay container parser, raw models, domain model,
  SQLite v7, DTOs, reports, fixtures, and current consumers;
- read-only structural inspection of 1,239 local replay files spanning eight
  client builds;
- invariant checks over 1,135 valid two-block result payloads and 33,828 final
  roster rows;
- read-only inspection of a coherent temporary copy of the local SQLite
  database; the copy was deleted after the audit and the source hash was
  unchanged;
- the existing synthetic fixtures and 270 passing Rust tests;
- external context only where explicitly cited. Wargaming documents replay
  recording and playback, but does not publish a schema for the internal JSON
  blocks: <https://www.wargaming.net/support/en/products/wot/article/19157/>.
  An older open-source parser demonstrates that the encrypted packet stream can
  historically contain temporal events and positions, but it is not evidence
  that its protocol is stable for current clients:
  <https://github.com/evido/wotreplay-parser>.

Reliability labels are deliberately strict:

- **RELIABLE** — safe as a fact in the explicitly stated scope;
- **PARTIAL** — safe only with explicit eligibility and coverage;
- **AMBIGUOUS** — present, but the product meaning or denominator is not yet
  sufficiently established;
- **UNAVAILABLE** — not present in the decoded final payload or absent from the
  current supporting catalog;
- **UNSAFE TO INFER** — a number can be manufactured, but it would claim timing,
  causality, or behavior not demonstrated by the data.

No classification treats a similar field name as proof of semantics.

## 2. Corpus and schema variants

| Client build | Full | Partial | Total |
|---|---:|---:|---:|
| v2.2.0.2 #859 | 295 | 15 | 310 |
| v2.2.1.0 #869 | 28 | 4 | 32 |
| v2.2.1.1 #871 | 8 | 2 | 10 |
| v2.2.1.2 #875 | 19 | 5 | 24 |
| v2.2.1.3 #879 | 164 | 18 | 182 |
| v2.3.0.0 #887 | 150 | 23 | 173 |
| v2.3.0.1 #892 | 415 | 35 | 450 |
| v2.3.1.0 #903 | 56 | 1 | 57 |
| **Total valid** | **1,135** | **103** | **1,238** |

One additional file was too short to contain a valid container. Every Full
result payload was a three-element array. Partial means the metadata block was
valid but a valid second result block was not available. The audit never
rewrote or normalized a replay.

Observed metadata roster sizes were 30 in 1,178 replays, 5 in 33, 15 in 24,
and 14, 18, or 24 once each. The final result modes were predominantly Random
15v15, but also included mode identifiers 29, 43, 107, 108, and 109. A field's
presence across the corpus therefore does not automatically make its meaning
mode-independent.

SQLite evidence, inspected on a temporary copy:

- schema/user version 7; `integrity_check=ok`; no foreign-key violations;
- 563 battles: 60 Full and 503 Partial;
- parser versions: legacy/null 503, v2 3, v3 46, v4 11;
- feature schema v1 on 57 rows, null on 506 legacy rows;
- raw Battle Pace inputs available only for the 11 newest v7-compatible rows;
- 9 sessions and 60 replay-file state rows;
- no stored raw replay JSON or roster detail.

These counts describe one local history snapshot, not a population estimate.

### 2.1 Distribution and bounds checks

Own-vehicle class distribution for the 1,135 Full payloads, resolved against
the already active local catalog, was: 366 medium tanks, 307 heavy tanks, 242
tank destroyers, 201 light tanks, and 19 SPGs; none was unresolved. This is an
audit distribution only and was not written to the catalog or database.

Full-result mode distribution by `battleType`/`bonusType` was: 1 in 1,077
payloads, 29 in 24, 43 in 1, 107 in 8, 108 in 10, and 109 in 15. Finish reasons
were 1 in 1,057, 2 in 56, 3 in 20, and 10 in 2. Winner-team values were 0 in
19, 1 in 540, 2 in 552, with higher team identifiers confined to special modes.

All listed player scalars below were present and non-null in 1,135/1,135 Full
payloads. Observed inclusive ranges were:

| Raw field | Min | Max | Negative values |
|---|---:|---:|---:|
| `damageDealt` | 0 | 30,794 | 0 |
| `kills` | 0 | 29 | 0 |
| `shots` | 0 | 686 | 0 |
| `directHits` / `directEnemyHits` | 0 | 571 | 0 |
| `directTeamHits` | 0 | 10 | 0 |
| `piercings` / `piercingEnemyHits` | 0 | 421 | 0 |
| `explosionHits` | 0 | 87 | 0 |
| `spotted` | 0 | 31 | 0 |
| radio / tracking / stun assist | 0 | 8,059 / 2,095 / 1,288 | 0 |
| blocked / received / potential damage | 0 | 7,974 / 11,174 / 18,248 | 0 |
| received direct / penetrating / no-damage / explosion hits | 0 | 200 / 112 / 61 / 85 | 0 |
| `health` | -29 | 2,541 | 104 payloads |
| `maxHealth` | 320 | 3,270 | 0 |
| `lifeTime` | 24 | 900 | 0 |
| `mileage` | 0 | 8,588 | 0 |
| capture / defence points | 0 | 52 / 76 | 0 |
| `stunDuration` | 0 | 144.07 | 0 |
| `originalXP` / `xp` | 0 | 2,215 / 16,641 | 0 |

The high maxima for kills, shots, hits, and spots occur in the mixed-mode
corpus and must not be normalized as impossible Random-battle values. Negative
remaining health is an observed server result, not a parser overflow. All
bounded parser conversions use checked integer ranges; no overflow or numeric
panic was observed. Zeros in these complete Full fields are real observations,
whereas absence in Partial records remains null/N/A.

## 3. Current pipeline and loss points

### 3.1 Container and parser

`local_tracker::parse_replay_file` validates the little-endian magic
`0x11343212`, declared block count, bounds, per-block limits, whole-file limit,
and parses at most the first two JSON blocks:

1. block 1 → `ReplayMetadata` plus `ReplayPaceMetadata`;
2. block 2 → `BattleResults` when valid;
3. remaining encrypted/binary packet stream → intentionally not decoded.

The metadata block supplies stable battle context even for Partial records. The
second block contains `R[0].common`, `R[0].personal`, `R[0].players`, and
`R[0].vehicles`. The parser currently retains only the player scalar subset and
small Battle Pace aggregates.

### 3.2 Domain, SQLite, DTO, consumers

`BattleResults` is converted into `models::Battle`. SQLite stores scalar battle
facts, provenance, result quality, outcome, Battle Pace inputs, and replay-file
processing state. It does not store:

- the full roster;
- per-target `personal.details`;
- economy breakdowns;
- stun duration, health, mileage, or received-hit funnel details;
- raw JSON or the binary packet timeline.

`BattleHistoryItem` and the current UI expose an even narrower subset. Existing
production consumers use:

- session/history: outcome, damage, assist, blocked, frags, XP, survival;
- WN8: vehicle ID, damage, frags, spots, defence, outcome;
- personal baseline/trends: WN8, damage, assist, survival, win rate;
- challenges: damage, survival, radio/tracking assist, stun assist, vehicle
  class;
- Battle Pace: final destroyed score, duration, mode, team size, finish reason;
- battle detail UI: damage, assist, XP, frags, `directHits/shots` labelled as
  accuracy, WN8, outcome, and pace.

Important current loss points:

- player `details` and final roster are discarded after parsing;
- reliable raw fields such as health, max health, lifeTime, mileage, received
  hits, received penetrations, stun duration, capture, and several damage
  breakdowns never enter the domain model;
- separately available smoke/inspire assist is folded into `assist_total` but
  not preserved as components;
- many stored scalar fields are not present in `BattleHistoryItem` or reports;
- roster-relative ranks and shares cannot be reproduced after import because
  roster aggregates are not stored;
- the binary packet stream is not decoded, so no event timeline survives.

### 3.3 P0 correctness finding: final frags are parsed from the wrong section

The result array is structurally observed as:

- `R[0]`: final summary, including `personal` and `vehicles`;
- `R[1]`: initial/metadata-like section with roster values and `frags` that are
  not final;
- `R[2]`: final `frags` map, with optional team-kill data.

The current parser searches `sections.iter().skip(1).find_map(...)`, so it
accepts the first `frags` value from `R[1]`. Across all 1,135 Full replays:

- `P.kills == R[2] own frags` in 1,135/1,135;
- the value selected from `R[1]` differed in 192/1,135 (16.9%);
- all 192 mismatches replaced a non-zero final count with zero;
- the mismatches included 181 Random 15v15 battles and 11 other-mode battles.

This affects stored frags and therefore existing WN8 inputs for newly imported
affected replays. R0.1 does not modify the parser, but R0.2 must not rely on the
current `Battle.frags` until a narrow parser fix and regression tests establish
`P.kills`/`R[2]` as the final source.

## 4. Capability matrix — arena and identity

Availability uses `F` for the 1,135 valid Full replays and `P` for the 103
valid Partial replays. `All` means present in every replay of that class in the
audited corpus. A zero is retained whenever it is a valid observed fact; an
absent or ineligible value must remain null/N/A.

| Product signal | Technical field / source | Type | F / P; observed coverage | Class | Zero and missing-data semantics | Denominator / aggregation | Risk and recommendation |
|---|---|---|---|---|---|---|---|
| Container validity | magic, block count, block lengths | bytes/u32 | All valid / All valid | RELIABLE | zero block length is invalid, not an empty battle | per file; no aggregate | Existing validation is adequate; implement now as quality only |
| Game version | `M.clientVersionFromXml` / fallback executable version | string | All / All; 1,238/1,238 | RELIABLE | empty is missing | count by exact version | Already stored; use as provenance |
| Battle timestamp | `M.dateTime` or `M.battleTime`; fallback file mtime | timestamp | All / All; source tracked | PARTIAL | epoch zero is not a fact | exact timestamp; preserve source | Metadata source reliable; mtime is fallback, not battle evidence |
| Map key | `M.mapName` | string | All / All | RELIABLE | empty is missing | group exact key | Already stored; implement now |
| Map display name | `M.mapDisplayName` | string | All / All | PARTIAL | empty is missing | display only | Localized/versioned; never use as identity |
| Arena unique ID | `R[0].arenaUniqueID` | integer/string identity | All / none; 1,135/1,135 | RELIABLE | zero should be rejected as identity | equality only | Full-only; already used for dedup; never expose/export |
| Battle type | `M.battleType`, `R[0].common.bonusType` | integer | All / All for metadata value | PARTIAL | zero is an observed code, not “Random” | group by exact code and version | Two similarly named codes; preserve both before interpreting |
| Gameplay ID | `M.gameplayID` | string | All / All | PARTIAL | empty is missing | exact allow-list | `ctf` dominates but other value observed; do not infer rules from name alone |
| Duration | `R[0].common.duration` | seconds | All / none | RELIABLE | zero is invalid/incomplete | only eligible Full; sum or weighted rates | Already stored; mode scoping still required |
| Finish reason | `R[0].common.finishReason` | integer enum | All / none | PARTIAL | zero is an unknown code | exact allow-list | Known Battle Pace scope only; preserve unknowns |
| Winner team | `R[0].common.winnerTeam` | integer enum | All / none | PARTIAL | 0 is a real raw value; current outcome logic treats supported 0 as draw | eligible supported modes | Other modes have team IDs beyond 1/2; never coerce unknown to defeat |
| Player team | `P.team` | integer enum | All / none | PARTIAL | 0 is not a known team | compare only in supported modes | Already stored raw |
| Outcome | player team + winner team + supported mode contract | enum | Full only | PARTIAL | draw is not loss; unknown is not zero | win-rate denominator excludes unknown, includes draws as 0 win points | Existing H0.1 contract; implement now within its scope |
| Initial roster | `M.vehicles[*]` | array | All / All; roster-size distribution above | PARTIAL | empty roster is missing | require expected team counts | Contains team/maxHealth/vehicleType and sensitive participant data; parse ephemeral aggregates only |
| Final roster | `R[0].vehicles[*][0]` | map/array | All / none; 33,828 rows | PARTIAL | a scalar zero can be fact; missing row invalidates comparison | require complete supported roster | Strong source for team-relative final totals; do not persist names/account IDs |
| Player vehicle descriptor | `P.typeCompDescr`; metadata fallback only | integer | All / All fallback | RELIABLE | zero is invalid | exact descriptor | Results descriptor wins; current conflict is surfaced, not guessed |
| Vehicle key | `M.playerVehicle` | string | All / All | PARTIAL | empty is missing | canonical/exact resolver only | Display/identity fallback; never fuzzy match |
| Vehicle class | existing validated local resolver by descriptor | enum | 1,135/1,135 own Full in corpus; Partial depends on descriptor/cache | PARTIAL | Unknown/Conflict/CatalogUnavailable stay N/A | only Resolved; report coverage | Reliable when resolved, but dependent on client catalog snapshot |
| Nation | descriptor/catalog entry | integer/key | catalog-dependent | PARTIAL | unknown stays N/A | only resolved catalog entries | Available in catalog, not currently exported as battle fact |
| Own tier | no tier in replay scalar or current class catalog | — | none | UNAVAILABLE | N/A | none | Requires a separately validated tier catalog; reject for current replay-only contract |
| Battle tier | no validated field/catalog join | — | none | UNAVAILABLE | N/A | none | Never infer from team composition without own/vehicle tiers |
| Top/middle/bottom tier | derived from validated roster tiers | enum | none today | UNAVAILABLE | N/A | only complete supported rosters | Major extension after a tier-catalog preflight |
| Team size | counts from metadata/final roster | integer | All / metadata only | PARTIAL | zero invalid | per team, not total roster alone | Safe with completeness and mode checks; Battle Pace already requires 15v15 |
| Squad/platoon membership | `R[0].players[*].prebattleID` | integer/group key | Full only; own join 1,135/1,135, non-zero in 374 | AMBIGUOUS | zero appears to mean none but is not formally verified | no production denominator yet | Investigate with controlled platoon fixtures; do not expose group IDs |
| Bot presence | metadata bot fields, `R[0].common.bots` | mixed | present | AMBIGUOUS | zero may be valid | mode-specific | Semantics and roster linkage not validated; investigate |

## 5. Capability matrix — player result

| Product signal | Technical field / source | Type | F / P; observed coverage | Class | Zero and missing-data semantics | Denominator / aggregation | Risk and recommendation |
|---|---|---|---|---|---|---|---|
| Base XP | `P.originalXP` | integer XP | All / none; 1,135/1,135 | RELIABLE | 0 is a valid raw result | Full rows with non-null value; sum/mean | Already stored as `original_xp`; prefer over fallback `xp` |
| Current XP field | `P.originalXP` fallback `P.xp` | integer XP | All / none | PARTIAL | 0 valid | per available metric | Existing compatibility field can mix provenance; do not label fallback as confirmed base XP |
| Final/modified XP | `P.xp`, `factualXP`, `subtotalXP`, factor fields | integers | present in all Full | AMBIGUOUS | zeros may be valid | none until economy contract | `P.xp` differed from `originalXP` in 1,102/1,135; product meaning depends on modifiers |
| Credits/economy | `P.credits`, `originalCredits`, `factualCredits`, `subtotalCredits`, repair/equipment/event/premium/contribution fields | integers/arrays | present in all Full | AMBIGUOUS | many legitimate zeros | none until dedicated reconciliation | Rich but highly modifier-dependent; do not implement gross/net without an economy preflight |
| Gold/equipment/free XP/crew XP | corresponding `P.*` fields | integers/arrays | present in Full | AMBIGUOUS | zeros legitimate | none | Sensitive account-economy surface and unclear reconciliation; reject for Alpha 0.2 |
| Damage dealt | `P.damageDealt`; `sum(P.details[*].damageDealt)` | integer HP | All / none; exact detail sum 1,135/1,135 | RELIABLE | 0 valid | Full non-null; sum/mean/rates | Already stored; total includes non-shell sources |
| Kills/frags raw | `P.kills`; `R[2].frags[own]` | integer vehicles | All / none; exact 1,135/1,135 | RELIABLE | 0 valid | Full non-null; sum | Implement after correcting current section-selection bug |
| Current parsed frags | first `frags` in `R[1..]` | integer | present but wrong in 192/1,135 | AMBIGUOUS | false zero is possible | none | P0 blocker; reject current value for new analytics |
| Spots | `P.spotted` | integer vehicles | All / none | RELIABLE | 0 valid | Full non-null; sum/mean | Already stored and used by WN8 |
| Radio assist | `P.damageAssistedRadio` | integer HP | All / none | RELIABLE | 0 valid | per component; sum/mean | Already stored |
| Tracking assist | `P.damageAssistedTrack` | integer HP | All / none | RELIABLE | 0 valid | per component; sum/mean | Already stored |
| Stun assist | `P.damageAssistedStun` | integer HP | All / none | PARTIAL | 0 valid for non-SPG and no-stun battles | class/mode-aware coverage | Already stored; do not use zero as evidence of poor play outside stun-capable vehicles |
| Smoke assist | `P.damageAssistedSmoke` | integer HP | All / none; all zero in corpus | PARTIAL | 0 valid but corpus lacks positive validation | report coverage by mode | Parsed into total but component lost; investigate before product use |
| Inspire assist | `P.damageAssistedInspire` | integer HP | All / none; all zero in corpus | PARTIAL | 0 valid but corpus lacks positive validation | report coverage by mode | Parsed into total but component lost; investigate before product use |
| Assist total | sum of five `P.damageAssisted*` counters | integer HP | All / none | AMBIGUOUS | 0 valid only when all five exist | Full with all components; label as reported-component sum | Same target can have radio+track positive; uniqueness of assisted HP is not proved |
| Stun duration | `P.stunDuration` | decimal seconds | All / none | PARTIAL | 0 valid | stun-capable eligible battles | Ignored by pipeline; requires class/mechanic-aware tests |
| Stun count | `P.stunNum` / `P.stunned` | integer | All / none | AMBIGUOUS | 0 valid | none until semantics reconciled | Two counters with unverified distinction |
| Potential stun duration | no validated final scalar | — | none | UNAVAILABLE | N/A | none | Recorder/event protocol may be needed |
| Damage blocked | `P.damageBlockedByArmor` | integer HP | All / none | RELIABLE | 0 valid | Full non-null; sum/mean | Already stored; do not equate to good angling |
| Damage received | `P.damageReceived` | integer HP | All / none | RELIABLE | 0 valid | Full non-null | Already stored; can exceed maxHealth in special/overkill contexts |
| Direct hits received | `P.directHitsReceived` | integer count | All / none | RELIABLE | 0 valid | Full non-null | Ignored by pipeline; counts contacts, not incoming shots fired |
| Penetrations received | `P.piercingsReceived` | integer count | All / none | RELIABLE | 0 valid | Full non-null | Invariant `<= directHitsReceived` held 1,135/1,135 |
| Non-damage direct hits received | `P.noDamageDirectHitsReceived` | integer count | All / none | RELIABLE | 0 valid | Full non-null | Not identical to armor blocks; may include tracks/other no-damage contacts |
| Explosion hits received | `P.explosionHitsReceived` | integer count | All / none | PARTIAL | 0 valid | Full non-null; separate branch | Splash/explosion semantics require SPG/HE labelling |
| Potential damage received | `P.potentialDamageReceived` | integer nominal HP | All / none | PARTIAL | 0 valid | Full non-null; never denominator without coverage | Blocked never exceeded it in corpus; not “damage avoided” or armor quality |
| Shots | `P.shots` | integer count | All / none | PARTIAL | 0 valid | supported mode/class only | Strong raw counter, but special modes produced `directHits > shots` |
| Direct hits | `P.directHits` | integer count | All / none | PARTIAL | 0 valid | supported mode; keep enemy/team distinction | Includes team hits: 21 Random battles had `directHits > directEnemyHits` |
| Direct enemy hits | `P.directEnemyHits` | integer count | All / none | RELIABLE | 0 valid | preferred accuracy numerator | Ignored by pipeline; safer than `directHits` for player conversion |
| Direct team hits | `P.directTeamHits` | integer count | All / none | RELIABLE | 0 valid | diagnostic only | Positive in 21 Random battles; privacy-safe aggregate |
| Penetrations | `P.piercings` / `piercingEnemyHits` | integer count | All / none; equal 1,135/1,135 | PARTIAL | 0 valid | supported mode/class only | Does not imply damage; shell/mechanic semantics not explicit |
| Explosion/splash hits | `P.explosionHits` | integer count | All / none | PARTIAL | 0 valid | separate SPG/HE branch | Positive but rare; must not be merged with direct-hit conversion |
| Critical hits/modules/crew | `P.details[*].crits` bitmask | integer bitmask per target | Full only; positive in 984 battles | AMBIGUOUS | 0 means no encoded critical in target row | none until bitmask version contract | Field is reliable as raw bits, not yet as named modules/crew injuries |
| Damaged vehicles | count of `P.details` rows with damage > 0; `P.damagedHp` | integer vehicles | Full only; exact 1,135/1,135 | RELIABLE | 0 valid | Full only; count distinct target rows | Prefer detail-derived/`damagedHp`; `P.damaged` disagreed in 130 battles |
| `P.damaged` | scalar | integer | All Full | AMBIGUOUS | 0 valid | none | Semantics differ from damaged target count; investigate |
| Survival | `P.deathReason == -1` | boolean | All / none | RELIABLE | false is a fact; missing is N/A | Full non-null | Already stored |
| Death reason | `P.deathReason`, target detail death reason | integer enum | All / none | PARTIAL | -1 denotes survived in verified contract; other codes need mapping | exact code/version | Battle Pace safely uses only destroyed/not-destroyed; named causes need preflight |
| Health remaining | `P.health` | integer HP | All / none | PARTIAL | 0 may mean destroyed; negative values occurred | Full only; clamp only for display after contract | Raw value reliable; normalized remaining HP needs mode/overkill handling |
| Max health | `P.maxHealth` | integer HP | All / none | RELIABLE | 0 invalid | Full only | Useful context; ignored today |
| Life time | `P.lifeTime` | integer/seconds | All / none; always `<= duration` | PARTIAL | 0 possible | Full only; explicit coverage | Survivors equalled battle duration only 150/327, so it is not universally “time alive” |
| Distance travelled | `P.mileage` | integer metres (probable) | All / none; observed 0–8,588 | AMBIGUOUS | 0 can be valid | none until unit/mechanic verified | Do not label unit or mobility quality without controlled fixture |
| Capture points | `P.capturePoints` | integer points | All / none | PARTIAL | 0 valid | supported base modes only | Ignored today; mode-dependent |
| Defence points | `P.droppedCapturePoints` | integer points | All / none | RELIABLE within supported base modes | 0 valid | WN8 already consumes non-null value | Preserve N/A when absent; name as defence points, not “resets” |
| Fires caused | `P.details[*].fire` | boolean/count per target | Full only; positive in 62 battles | PARTIAL | 0 valid | count targets/events only after semantics test | Per-target flag may not count multiple fires |
| Ramming damage | `P.details[*].rammingDamageDealt` | integer HP | Full only; positive in 175 battles | RELIABLE | 0 valid | sum detail rows | Good raw damage source; total damage already includes it |
| Environmental damage/cause | death reason and destructible fields | mixed | present | AMBIGUOUS | zeros legitimate | none | Drowning/fall cause codes are not version-mapped; do not name causes yet |
| Damage while moving | `P.damagedWhileMoving`, `damagedWhileEnemyMoving` | integers | All / none | AMBIGUOUS | 0 valid | none | Unit/meaning (vehicles vs HP/events) not established |
| Damage before team damaged | `P.damageBeforeTeamWasDamaged`, kills counterpart | integer | All / none | AMBIGUOUS | 0 valid | none | Name suggests ordering but exact trigger/threshold is undocumented |
| Sniper damage | `P.sniperDamageDealt` | integer HP | All / none | AMBIGUOUS | 0 valid | none | Camera/mode definition is not documented; unsafe as positioning evidence |
| Invisible-source damage received | `P.damageReceivedFromInvisibles` | integer HP | All / none | PARTIAL | 0 valid | Full only | Can state server-reported amount; cannot infer awareness/reaction |
| Ammunition/consumable usage | no validated compact aggregate in final player result | —/cost arrays | economy arrays exist | AMBIGUOUS | zeros may be valid | none | Costs are not usage counts; recorder required for timing, dedicated economy preflight for totals |

## 6. Capability matrix — roster and relational signals

The final roster has 33,828 rows. Each row contains team, vehicle descriptor,
damage, kills, all five assist components, XP, survival/death reason, health,
max health, lifetime, shots, direct hits, penetrations, spots, capture, and
defence. It does not contain `originalXP`, but the own row's `xp` equalled
`P.originalXP` in 1,135/1,135 joined battles and differed from `P.xp` in
1,102/1,135. This supports a scoped base-XP comparison, not a universal public
schema promise.

| Product signal | Technical field / derivation | Type | Availability / coverage | Class | Zero/missing and denominator | Aggregation / risk / recommendation |
|---|---|---|---|---|---|---|
| Complete final roster | `R[0].vehicles[*][0]` | rows | Full only; 33,828 rows | PARTIAL | require supported expected team sizes and own-row join | Never compare incomplete/special-mode rosters; implement coverage first |
| Team-relative base XP rank | roster `xp`, empirically equal to own `originalXP` | ordinal | Full complete rosters | PARTIAL | zero participates; missing row makes N/A | Competition rank with ties; mode allow-list; add fixture across premium/non-premium cases |
| Damage rank | roster `damageDealt` | ordinal | Full complete rosters | RELIABLE within scope | zero participates | Rank inside player's team; define ties explicitly |
| Assist rank | sum of roster five assist counters | ordinal | Full complete rosters | AMBIGUOUS | zero participates only if all components exist | Sum may double-count overlapping assistance; rank labelled “reported assist components” only |
| Team damage total | sum roster `damageDealt` by team | integer HP | 1,111 safely comparable two-team payloads | RELIABLE within scope | zero team total makes share N/A | Sum exact rows; exclude incomplete/special modes |
| Player team-damage share | player damage / team damage | ratio | 1,111/1,111 computable rows matched `P.percentFromTotalTeamDamage` | RELIABLE within scope | team total 0 → N/A; player 0 → 0% | Ratio of totals, not mean of shares; strong Alpha candidate |
| Team kill total/share | sum roster `kills`; player kills / total | count/ratio | Full complete rosters after frags-source fix | PARTIAL | team kills 0 → share N/A | Exclude current corrupted scalar; use final roster/`P.kills`; special modes scoped out |
| Team assist total/share | sum reported component totals | count/ratio | Full complete rosters | AMBIGUOUS | denominator 0 → N/A | Overlap across mechanics and players can duplicate HP; investigate, do not market as unique share |
| Relative composite contribution | weighted damage/XP/assist/survival | score | technically derivable | UNSAFE TO INFER | no defensible denominator | Weight choice invents value judgment; reject |
| Final allied/enemy score | destroyed rows derived from roster `deathReason` | integer vehicles | supported complete scope | PARTIAL | 0 is valid | Existing Battle Pace uses strict mode/team/finish checks; do not generalize |
| Allied/enemy total damage | sum roster damage by team | integer HP | supported complete two-team scope | RELIABLE within scope | zero valid | Useful context, not proof of match quality or causality |
| Team initial HP | sum metadata/final roster maxHealth; `common.teamHealth` | integer HP | roster sum available; common matched only 997/1,111 | PARTIAL | missing team invalidates | Prefer explicit roster sum; `common.teamHealth` semantics/scope need investigation |
| Team survival | count final `deathReason == -1` | count/ratio | Full complete supported rosters | PARTIAL | 0 valid | Mode/respawn/finish reason restrictions required |
| Vehicle class composition | resolve every roster descriptor through current catalog | counts | 33,421/33,828 rows resolved (98.80%); 13 distinct unknown IDs | PARTIAL | unresolved rows stay Unknown and reduce coverage | Fail closed; no fuzzy fallback; current cache has all five classes |
| Tier composition | descriptor → validated tier catalog | counts | unavailable in current catalog | UNAVAILABLE | N/A | Requires separate catalog work; do not infer from vehicle order/name |
| Platoon-relative result | players `prebattleID` plus roster result | grouped rows | raw group key present | AMBIGUOUS | 0 meaning not formally verified | Sensitive group relation; controlled fixture and privacy review required |
| Participant names/account IDs | `R[0].players`, roster keys | identifiers | Full only | RELIABLE as raw identity, but prohibited product input | never display/store/export for analytics | Reject; compute anonymous aggregates in-memory only |

## 7. Derived performance metrics

| Metric | Formula | Class | Eligible denominator and N/A rules | Aggregation rule | Recommendation |
|---|---|---|---|---|---|
| Enemy hit rate | `directEnemyHits / shots` | PARTIAL | supported non-special mode; shots > 0; show coverage | aggregate sums before division | Implement after preserving `directEnemyHits`; current UI uses broader `directHits` |
| Current displayed accuracy | `directHits / shots` | PARTIAL | shots > 0; includes team hits | aggregate sums | Rename/replace only in a later scoped change |
| Penetration rate among direct enemy hits | `piercingEnemyHits / directEnemyHits` | PARTIAL | supported mode; directEnemyHits > 0; class/mechanic coverage | aggregate sums | Candidate with HE/SPG separation and anomaly tests |
| Damage per shot | total `damageDealt / shots` | AMBIGUOUS | shots > 0 | aggregate sums | Total damage includes ram/fire/splash; do not call shell damage efficiency |
| Damage per direct hit | total damage / directEnemyHits | AMBIGUOUS | directEnemyHits > 0 | aggregate sums | Same non-shell contamination and splash branch |
| Damage per penetration | total damage / piercingEnemyHits | AMBIGUOUS | piercingEnemyHits > 0 | aggregate sums | Penetration does not map one-to-one to HP; reject as conversion quality |
| Damage per minute | `damageDealt / duration * 60` | PARTIAL | Full, duration > 0, supported modes | sum damage / sum duration | Throughput only; never claim timing or early/late activity |
| Assist per minute | reported assist-component sum / duration * 60 | AMBIGUOUS | duration > 0 and all components | aggregate sums | Component overlap must be resolved or label explicitly |
| Base XP per minute | `originalXP / duration * 60` | PARTIAL | Full, duration > 0 | aggregate sums | Context metric only; XP formula includes many factors |
| Damage ratio | damage dealt / damage received | PARTIAL | received > 0; zero received → N/A/infinite not a number | ratio of sums | Does not measure trade quality or causality |
| HP utilization | damage dealt / maxHealth | PARTIAL | maxHealth > 0; mode scoped | ratio of sums or per-battle distribution, label clearly | Output relative to own HP, not “used HP” |
| Damage received / max health | received / maxHealth | PARTIAL | maxHealth > 0; values may exceed 100% | aggregate sums | Overkill/respawn/heal contexts require exclusions |
| Player share of team damage | own damage / allied roster damage | RELIABLE within complete supported scope | allied total > 0; complete roster | sum own / sum team across eligible battles | Highest-value relational candidate |
| Survival-relative contribution | damage/share conditioned on survival | UNSAFE TO INFER | no causal denominator | none | Survival is outcome/context, not proof of contribution quality |
| Simple steamroll proxy | existing Battle Pace v1 strict final score/duration contract | PARTIAL | only supported Random 15v15 extermination with complete inputs | count classified / eligible | Already implemented; do not broaden from new raw fields |

## 8. Shots → direct hits → penetrations → damage

### 8.1 Observed invariants

For 1,076 supported Random 15v15 result payloads:

- `directHits <= shots`: 1,076/1,076;
- `directEnemyHits <= shots`: 1,076/1,076;
- `piercings <= directHits`: 1,076/1,076;
- `piercingEnemyHits <= directEnemyHits`: 1,076/1,076;
- `piercings == piercingEnemyHits`: 1,076/1,076;
- `directHits == directEnemyHits`: 1,055/1,076;
- 21 battles contained positive `directTeamHits`, explaining the difference;
- damage > 0 with zero penetrations: 24 battles;
- damage > 0 with zero direct hits: 1 battle;
- direct hits > 0 with zero damage: 10 battles;
- penetrations > 0 with zero damage: 0 battles.

Across the 59 other-mode Full payloads, two had `directHits > shots`. Those
payloads include respawn/special mechanics and prove that the common inequality
cannot be assumed without mode scoping.

`P.details` also exposes per-target direct hits, penetrations, explosion hits,
ramming damage, fire flags, and total damage. Detail damage summed exactly to
the player total in all 1,135 Full replays, but the data does not isolate all
shell-caused HP from ram, fire, splash, or other sources in a single safe
denominator.

### 8.2 Safe common contract

For an initial Alpha 0.2 “Attempts and conversion” surface:

1. eligibility must be explicit: Full, known supported mode, complete required
   counters, stable parser version, and resolved vehicle class;
2. use `shots`, `directEnemyHits`, and `piercingEnemyHits`; do not use
   `directHits` as enemy accuracy;
3. show the funnel as independent server-reported counters, not as a causal
   ammunition ledger;
4. calculate hit rate as sum(hits)/sum(shots) and penetration rate as
   sum(penetrations)/sum(direct enemy hits), never the mean of battle ratios;
5. shots = 0 makes both rates N/A; direct enemy hits = 0 makes penetration rate
   N/A; absent fields make the affected metric N/A, not zero;
6. report eligible/total coverage for every aggregate;
7. keep total damage adjacent as an outcome, not the final funnel conversion;
8. do not ship damage per penetration/shot/hit under a shell-efficiency label.

### 8.3 SPG, HE, splash, and special mechanics

- Preserve `explosionHits` as a separate branch.
- Separate SPG from non-SPG using only a resolved vehicle class.
- Do not interpret stun or splash for Unknown/Conflict/CatalogUnavailable
  vehicles.
- HE/HESH penetration and damage semantics are not encoded as a validated ammo
  type in the final scalar payload; direct and penetration counters alone do
  not prove shell behavior.
- Multi-shot/autoreloader behavior may still use counts correctly, but no
  controlled fixture currently proves every modern special mechanic.
- Exclude unsupported/special modes until their `shots` anomalies have a
  dedicated contract.

Required implementation tests: aggregation from sums, zero denominators,
missing components, team hits, splash with no direct hit, damage with zero
penetrations, special-mode `directHits > shots`, SPG/non-SPG split, unresolved
class, Partial rows, version variance, integer bounds, and deterministic
coverage.

## 9. Assist composition

All five raw assist counters and their per-target counterparts existed in every
Full payload. Per-target sums matched the player scalars for radio, tracking,
and stun in all 1,135 replays. However:

- radio and tracking were both positive for the same target in 27 of 9,325
  target-detail rows and in the same battle in 124 cases;
- spotting and stun were both positive for the same target once and in the
  same battle twice;
- smoke and inspire had no positive example in this corpus.

Therefore individual components are facts; their arithmetic sum is only the
sum of reported components, not proven unique assisted HP. Use per-component
non-null sample counts. A combined total may be shown only with that explicit
label until overlap semantics are validated. “Share of team assist” is not a
safe Alpha metric because overlap can exist both within and between players.

## 10. Defensive funnel

The following held in 1,135/1,135 Full replays:

- `piercingsReceived <= directHitsReceived`;
- `noDamageDirectHitsReceived <= directHitsReceived`;
- `piercingsReceived + noDamageDirectHitsReceived <= directHitsReceived`;
- `damageBlockedByArmor <= potentialDamageReceived`;
- no battle had positive blocked damage with zero potential damage.

Safe facts: received HP, direct contacts received, penetrations received,
server-reported no-damage direct hits, explosion hits received, blocked HP, and
potential damage received. Unsafe interpretations: armor-use quality,
positioning quality, angling quality, “avoidable damage,” or shot exposure.
There is no incoming `shots fired at player` counter, and contact categories do
not explain tactical context. Damage received exceeded max health in 57
replays, so max-health-normalized output must handle overkill, healing, respawn,
and special modes rather than clamp silently.

## 11. Matchmaking and team context

Replay identity and team membership are strong, and the existing resolver can
resolve vehicle class for 98.80% of final roster rows in the inspected corpus.
It cannot currently provide tier. Consequently:

- team sizes and class counts are **PARTIAL**, with complete-roster and catalog
  coverage;
- own tier, battle tier, top/middle/bottom tier, and counts above/equal/below
  own tier are **UNAVAILABLE** in the current pipeline;
- those tier features require a separately validated local vehicle-tier
  catalog and version/provenance contract before implementation;
- vehicle names or descriptor magnitude must never be used to guess tier.

## 12. Recommended Alpha 0.2 candidates

Ordered by coaching value, confidence, then implementation cost:

| Priority | Candidate | Confidence | Cost | Required work |
|---|---|---|---|---|
| P0 | Correct final frags source | High | Low | Parser fix plus real-structure synthetic regression; protect WN8 input |
| P0 | Enemy hit rate and penetration rate with coverage | Medium-high | Low/medium | Preserve enemy/team hit counters; strict mode/class eligibility |
| P1 | Player share of allied damage | High in complete two-team scope | Medium | Ephemeral roster aggregation or privacy-safe scalar persistence; completeness contract |
| P1 | Damage and base-XP team ranks | High/medium | Medium | Tie rules, complete roster, mode allow-list; validate roster XP provenance |
| P1 | Defensive funnel facts | High for raw facts | Medium | Add nullable raw fields; neutral wording; no tactical diagnosis |
| P1 | HP utilization and total damage/min | Medium | Low | Preserve max health; mode/duration coverage; context-only wording |
| P1 | Assist composition | High for individual counters | Low | Preserve smoke/inspire; component coverage; avoid unique-total claim |
| P2 | Distance and stun-duration context | Medium-low | Low | Controlled fixtures for units and class mechanics |
| P2 | Team class composition | Medium-high when resolved | Medium | Snapshot provenance and unresolved-row coverage |
| Investigate | Economy, detailed criticals, platoon context | Low/unknown | High | Separate contracts; not Alpha 0.2 analytics |

Rejected for the current Alpha: composite “contribution scores,” target-choice
quality, armor/positioning diagnoses, damage-per-penetration as shell quality,
assist share as unique HP, tier context without a tier catalog, gross/net
credits without reconciliation, and any timing/causal advice from final totals.

## 13. RECORDER REQUIRED

The final decoded JSON payload does not provide a validated event timeline for
the following. The trailing binary packet stream may contain some events, but
there is no current-version production decoder or stability contract. Do not
substitute final aggregates.

- exact route and player position over time;
- exact shot timing;
- time with gun ready;
- hull, turret, gun, and camera direction;
- aiming-circle state;
- exact spot timing;
- reaction time after being spotted;
- line-of-fire state;
- unused firing opportunities;
- target selection at a specific moment;
- ordered incoming-damage timeline;
- consumable-use timing;
- rotation timing;
- local numerical advantage over time;
- target tunneling;
- first-contact timing;
- first-damage timing;
- exact time distribution of damage, assist, XP, or blocked damage;
- moment-by-moment crossfire, cover, exposure, and positioning quality.

Every item above is **RECORDER REQUIRED** unless a future, versioned and audited
packet decoder can establish the same facts safely. An older community decoder
is research evidence, not a production contract.

## 14. Migration and existing-data risks

- Historical Partial rows cannot be backfilled with Full-only metrics unless
  their source replay is explicitly reprocessed; missing must remain null.
- Only 57 of 563 inspected rows carry feature schema v1, and only 11 carry the
  latest Battle Pace raw inputs. Any new metric requires per-field coverage,
  not a global Full assumption.
- Existing Full rows may contain incorrect parsed frags because of the section
  bug. A migration must not silently claim that legacy frags are corrected.
  Safe options are source-replay reprocessing with provenance or excluding
  affected parser versions from frags-dependent new output.
- Roster-derived values are not reconstructible from current SQLite. Adding
  them later should store only privacy-safe aggregates and provenance, never
  participant identities or raw roster payloads.
- Re-import/upsert must preserve null semantics and must not increment session
  battle count when enriching an existing record.
- New rates must be calculated dynamically from stored numerators and
  denominators; persisting rounded ratios risks drift and irreproducibility.
- Version, mode, class-resolution state, schema version, parser version, and
  eligibility reason must be retained so future rule changes remain auditable.

## 15. Required preflights before production work

1. **R0.2 prerequisite — frags correction:** prove the section contract with
   synthetic three-section fixtures, use `P.kills`/final `R[2]`, test old parser
   provenance, and define legacy reprocessing behavior.
2. **Attempts/conversion contract:** controlled SPG, HE/HESH, stun, team-hit,
   zero-shot, and special-mode fixtures; decide exact mode allow-list.
3. **Roster completeness contract:** define expected teams/sizes per supported
   mode, tie ranking, own-row join, and privacy-safe persisted aggregates.
4. **Vehicle tier catalog preflight:** only if tier context remains in scope;
   establish source, versioning, round-trip descriptor join, and fail-closed
   behavior.
5. **Economy preflight:** only if credits/XP modifiers become a product goal;
   reconcile original/subtotal/factual/final fields across account states.
6. **Critical/death-reason preflight:** version the bitmasks and cause enums
   before naming modules, crew injuries, drowning, falling, or fire causes.
7. **Packet/recorder preflight:** separate future project; no Alpha dependency.

## 16. Final decision

**CONDITIONAL GO** for a narrowly scoped “Attempts and conversion” feature.

Conditions:

- first fix and test the final-frags source; do not consume the currently
  parsed frags in new analytics;
- use `directEnemyHits`, not broad `directHits`, for enemy hit rate;
- aggregate ratios from sums and expose eligible/total coverage;
- keep explosion/splash separate and split SPG/non-SPG only with a resolved
  class;
- exclude unsupported/special modes and any record with missing/conflicting
  inputs;
- keep total damage outside the causal funnel and reject shell-efficiency
  claims based on total damage;
- retain null/N/A and versioned provenance throughout raw → domain → SQLite →
  DTO;
- do not infer any RECORDER REQUIRED behavior from final totals.

Under these restrictions the replay payload is sufficient for honest counter
and rate reporting. It is not sufficient for timing, positioning, tactical
causality, or missed-opportunity coaching.
