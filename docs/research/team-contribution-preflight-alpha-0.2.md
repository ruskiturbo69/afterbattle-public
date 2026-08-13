# Team-relative results — capability and semantics preflight for Alpha 0.2

Research artifact. This document records a read-only capability study. It is
not a production contract, does not authorize implementation, and does not
change parser, storage, analytics, API, or UI behavior.

## 1. Status

Status: **GO for a narrow frozen-contract phase**.

The replay corpus supports a factual, aggregate-only view of the player's
result relative to the player's own team. The strongest facts are damage share
and damage rank. Final-frag share and team XP rank are technically sound within
the same strict scope but require careful labels. Assist is mathematically
aggregatable but semantically overlapping and is excluded from the recommended
v1.

No BLOCKER was found. The recommendation deliberately rejects a composite
“contribution,” “impact,” or “carry” score.

## 2. Branch and HEAD

- Branch: `feature/replay-analytics-alpha-0.2`
- Audited base and current HEAD: `ca17e60fb7cf1a499c9a9a164bdafb6ec5edc67f`
- Initial working tree: clean
- Audit date: 2026-07-29
- Production changes made by this preflight: none
- Intended final tracked change: this research document only

## 3. Goal

The preflight asks whether final replay results can support anonymous,
deterministic team-relative facts:

- what the player recorded;
- what the player's team recorded;
- the player's share of an exact team total;
- an exact position within the team when tie semantics are explicit.

The preflight also determines the smallest honest mode scope, the minimum data
that would need to be retained, and the parser/schema/reprocessing impact of a
future implementation.

## 4. Scope and prohibitions

The study is limited to decoded metadata and final-result JSON blocks from the
available replay corpus. It does not decode the encrypted packet timeline and
does not infer positioning, tactics, causality, target quality, or decision
quality.

This preflight does not:

- implement a feature;
- modify the replay parser, SQLite, DTOs, Tauri commands, React, or CSS;
- assign good/bad labels or coaching;
- design a baseline or threshold;
- persist identities, rosters, raw payloads, or replay paths;
- alter WN8, Battle Pace, BattleOutcome, challenges, or sessions;
- create a composite score;
- use a network service or telemetry.

Only raw facts and deterministic derived facts are eligible for Alpha 0.2.

## 5. Existing architecture

The active versions at the audited HEAD are:

| Component | Active version |
| --- | --- |
| Replay parser | `6` |
| Feature schema | `2` |
| SQLite | `user_version=8` |
| Attempts and Conversion | `attempts-conversion-v2` |
| Vehicle resolver | `vehicle-class-resolver-v1` |
| WN8 | `wn8-standard-v1` |
| Battle Pace | `battle-pace-context-v1` |
| Challenges | `vehicle-challenge-v1` |

`local_tracker::parse_replay_file` validates the container and reads at most
the metadata and result JSON blocks. `parse_battle_results` keeps the personal
scalar record. It accesses the final roster only to:

- join the own personal record to one arena-vehicle row by `accountDBID`;
- confirm final frags through `R[2]`;
- derive strict Battle Pace destroyed-team counts.

The full roster, `R[0].players`, identities, per-player team totals, and ranks
are discarded. `models::Battle`, SQLite `battles`, the TypeScript boundary, and
the current UI contain no reproducible team-relative denominator or rank.

Therefore the current architecture can display the numerator but cannot
reconstruct team-relative facts after import.

## 6. Replay sources

Names below are symbolic paths. No identity value is retained.

| Structure | Payload location and container | Records | Full / Partial | Current use | Semantic confidence |
| --- | --- | ---: | --- | --- | --- |
| Metadata | `M`, JSON object | 1 | Full and Partial | map, mode, time, initial roster, vehicle key | high for exact raw values |
| Initial roster | `M.vehicles.<arenaVehicleId>`, object map | mode-dependent | Full and Partial | team-size and team mapping for Battle Pace | high inside an exact supported mode |
| Final summary | `R[0]`, JSON object | 1 | Full only | common and personal results | high |
| Own personal result | `R[0].personal.<own>`, object; sibling `avatar` ignored | exactly 1 in corpus | Full only | source of stored battle scalars | high |
| Final roster | `R[0].vehicles.<arenaVehicleId>[0]`, object map of one-element arrays | mode-dependent | Full only | own join and Battle Pace only | high within complete roster scope |
| Player identity metadata | `R[0].players`, object map | mode-dependent | Full only | not used | raw identity is reliable but prohibited product data |
| Common result | `R[0].common`, object | 1 | Full only | winner, duration, mode, finish reason | exact raw fields; interpretation is mode-scoped |
| Non-final frag section | `R[1]` | mode-dependent | Full only | explicitly prohibited as final-frag source | not final |
| Final frag confirmation | `R[2].<arenaVehicleId>.frags` | one entry per arena vehicle when present | Full only | confirms `P.kills` | high under `final-frags-v1` |

The final roster contains raw `team`, `typeCompDescr`, `damageDealt`, `kills`,
`xp`, `spotted`, five `damageAssisted*` components,
`damageBlockedByArmor`, `damageReceived`, `deathReason`,
`droppedCapturePoints`, `capturePoints`, `stunDuration`, `health`,
`maxHealth`, and `lifeTime` for every audited final row.

Partial replays have metadata but no valid final summary or final roster.
Team-relative metrics are therefore N/A for Partial records.

Across nine observed client builds, every Full result was a three-element
array. Candidate scalar fields were present with the same types in every Full
build. That is strong corpus evidence, not a promise about unknown future
clients.

## 7. Own-player resolution

The own personal result must be joined to exactly one final-roster row before
any team total is accepted.

| Candidate key | Exact / missing / multiple in 1,206 Full | Collision behavior | Privacy | Verdict |
| --- | ---: | --- | --- | --- |
| `accountDBID` from personal to final row | 1,206 / 0 / 0 | no positive-ID duplicate group observed | sensitive; use in memory only | primary ephemeral join |
| `typeCompDescr` alone | 587 / 0 / 619 | same vehicle can appear more than once | non-personal but ambiguous | reject |
| `team + typeCompDescr` | 1,061 / 0 / 145 | same vehicle can appear twice on one team | non-personal but ambiguous | reject |
| Arena vehicle ID | 1,206 exact after the account join | not directly present in `P`; cannot bootstrap itself | arena identity; do not persist/expose | internal continuation key only |
| Personal-map key | corresponds to vehicle descriptor, not a unique participant | same collision as descriptor | lower privacy, insufficient uniqueness | reject |
| Display name / vehicle key | not an exact participant key | fuzzy and localization/version risks | unnecessary | reject |

The roster contained 997 rows whose raw account identifier was zero and 58
battles with duplicate raw identifiers because of those zero placeholders.
There were zero duplicate positive account identifiers. A zero identifier must
never be used for own-player matching.

The permitted future algorithm is:

1. identify the single non-`avatar` personal record;
2. require a valid non-zero account identifier;
3. find exactly one final-roster row with that identifier;
4. derive its arena vehicle ID and team;
5. use the identity only while computing anonymous aggregates;
6. discard it before returning parser facts.

Missing or multiple candidates produce `Unknown`/N/A. There is no
“most likely” fallback. Same-tank teams, platoons, death, and leaving early do
not break the observed account join; all 1,206 Full replays joined exactly
once.

## 8. Roster completeness

Corpus-wide metadata roster sizes:

| Metadata rows | Replays |
| ---: | ---: |
| 30 | 1,255 |
| 5 | 33 |
| 15 | 24 |
| 14 | 1 |
| 18 | 1 |
| 24 | 1 |

Final-roster results:

- 1,147 Full replays had exactly 30 rows and exact 15/15 teams;
- 1,149 Full replays had a complete, exact two-team mapping relative to their
  initial roster;
- 57 Full replays had excess or conflicting special-mode structures;
- 0 final rollout arrays had a length other than one;
- 0 positive account-identifier duplicate groups were found;
- 24 Full replays contained team identifiers outside the supported 1/2 model;
- 0 Full replays lacked the own player;
- 0 Full replays produced multiple own-player candidates;
- 0 Full replays were shorter than their initial roster; the unsupported
  cases were excess/changed structures rather than a safe ordinary roster.

The 1,147 strict Random 15v15 CTF results are complete 15/15. Dead and
surviving vehicles both remain final roster rows. Early exit does not remove the
own final row in this corpus.

Special modes may add rows, teams, respawns, bots, or other entities. The
presence of `common.bots` in the result does not itself prove how each row
should be interpreted. Zero identity placeholders and expanded rosters are
enough to reject those modes without guessing.

Proposed fail-closed reasons include:

- `missing_initial_roster`;
- `missing_final_roster`;
- `roster_size_conflict`;
- `roster_key_conflict`;
- `duplicate_rollout`;
- `invalid_team_assignment`;
- `own_player_missing`;
- `own_player_ambiguous`;
- `player_row_conflict`.

## 9. Field capability matrix

Counts below refer to 1,206 own personal records and 35,958 final-roster rows.
All listed present fields had zero malformed values.

| Fact | Raw source | Type/unit | Own present; zero; range | Roster present; zero; range | Current Rust / SQLite | Reliability |
| --- | --- | --- | --- | --- | --- | --- |
| Damage | `P.damageDealt`; roster same | integer HP | 1,206; 34; 0–30,794 | 35,958; 3,520; 0–39,569 | `damage` / `damage` | reliable |
| Final frags | `P.kills`; roster `kills`; `R[2].frags` confirmation | integer vehicles | 1,206; 486; 0–29 | 35,958; 20,228; 0–38 | `frags` / `frags` | reliable in scoped modes |
| Base/original XP fact | `P.originalXP`; roster `xp` | integer XP | 1,206; 33; 0–2,215 | 35,958; 869; 0–2,350 | `original_xp` / `original_xp`; roster discarded | reliable as server result, opaque formula |
| Modified XP | `P.xp` | integer XP | 1,206; 33; 0–16,641 | n/a | fallback `xp` / `xp` | not a base-XP rank source |
| Spots | `P.spotted`; roster same | integer vehicles | 1,206; 366; 0–31 | 35,958; 18,771; 0–42 | `spots` / `spots` | reliable fact |
| Spotting assist | `P.damageAssistedRadio`; roster same | integer HP credit | 1,206; 400; 0–8,059 | 35,958; 15,768; 0–11,576 | `assist_spotting` / same | reliable component; share is risky |
| Tracking assist | `P.damageAssistedTrack`; roster same | integer HP credit | 1,206; 1,039; 0–2,095 | 35,958; 32,515; 0–4,666 | `assist_tracking` / same | reliable component; share is risky |
| Stun assist | `P.damageAssistedStun`; roster same | integer HP credit | 1,206; 1,159; 0–2,922 | 35,958; 34,880; 0–4,667 | `assist_stun` / same | reliable component; mechanic-specific |
| Smoke assist | `damageAssistedSmoke` | integer HP credit | all present; all zero | all present; all zero | folded into `assist`; not separate | no positive corpus validation |
| Inspire assist | `damageAssistedInspire` | integer HP credit | all present; all zero | all present; one positive; max 2,860 | folded into `assist`; not separate | special-mode only; exclude |
| Blocked | `damageBlockedByArmor` | integer HP | 1,206; 491; 0–7,974 | 35,958; 18,579; 0–11,150 | `blocked` / `blocked` | reliable fact, not quality |
| Damage received | `damageReceived` | integer HP | 1,206; 27; 0–11,174 | 35,958; 2,012; 0–14,431 | `damage_received` / same | reliable fact |
| Survival/death | `deathReason == -1` | enum → boolean | 1,206; 350 survived | 35,958; 9,657 survived | `survived` / `survived` | reliable boolean |
| Defence | `droppedCapturePoints` | integer points | 1,206; 1,198; 0–76 | 35,958; 35,687; 0–100 | `defense_points` / same | reliable in supported base modes |
| Capture | `capturePoints` | integer points | 1,206; 1,193; 0–52 | 35,958; 35,293; 0–100 | discarded | mode-dependent |
| Stun duration | `stunDuration` | floating seconds | 1,206; 1,144; 0–204.803 | 35,958; 34,350; 0–342.941 | discarded | raw fact; class/mechanic context needed |
| Team | `team` | integer enum | all present; values 1–15 across all modes | all present; values 1–21 | `player_team` only | strict 1/2 scope required |
| Vehicle descriptor | `typeCompDescr` | integer descriptor | all present | all present | own `wg_tank_id`; roster discarded | exact raw key |

Additional reconciliation evidence:

- `sum(P.details[*].damageDealt) == P.damageDealt` in 1,206/1,206;
- `P.kills` had zero mismatches with final `R[2]` confirmation;
- own roster `xp == P.originalXP` in 1,206/1,206;
- `P.xp != P.originalXP` in 1,173/1,206;
- no personal or roster scalar named `damageDealtToTeam`,
  `damageDealtToAllies`, `selfDamage`, or `teamDamage` was present;
- `directTeamHits` was positive in 38 personal results, but it is a hit count,
  not a friendly-damage amount.

Secondary candidate assessment inside the 1,147-battle strict scope:

| Candidate | Data/denominator | Zero-denominator behavior | Meaning and v1 decision |
| --- | --- | --- | --- |
| Spots share | complete in 1,147; team total never zero; per-battle 0–80% | N/A if a future team total is zero | exact count share, but strongly role/mechanic-dependent; exclude |
| Blocked-damage share | complete in 1,147; team total never zero; per-battle 0–68.72% | N/A if zero | exact recorded armor-block share, not angling quality; exclude |
| Defence share | complete in 1,147; 1,066 zero team totals | N/A in 1,066 | too sparse and mode-objective-dependent; exclude |
| Capture share | complete in 1,147; 899 zero team totals | N/A in 899 | too sparse and mode-objective-dependent; exclude |
| Survival | complete boolean for player and roster | zero surviving teammates is a valid team state | player survival and team survivor count are facts, but a “survival contribution share” has no honest meaning; exclude |
| Damage received | complete non-negative HP | a team total of zero would be valid | share would measure received burden, not contribution; exclude |
| Stun duration | complete numeric result | zero is common and valid | class/mechanic-specific duration, not a team-relative result; exclude |

The final result has no event chronology, so damage before/after detection,
timing, drowning causality, and environmental attribution remain unsupported.

## 10. Damage share

Proposed derived fact:

```text
damage_share = player_damage / own_team_damage
```

Where:

- `player_damage = P.damageDealt`;
- `own_team_damage` is the checked sum of exactly one final
  `damageDealt` value for each member of the complete own team;
- the own player is included in the denominator;
- the own roster value must equal `P.damageDealt`;
- every input must be a non-negative integer;
- `own_team_damage >= player_damage`.

Strict Random 15v15 CTF evidence:

- eligible: 1,147/1,147 strict-scope Full battles;
- missing/invalid/mismatch/conflict: 0;
- zero denominator: 0;
- numerator sum: 3,074,912 HP;
- denominator sum: 28,394,362 HP;
- share of sums: 10.8293%;
- per-battle range: 0%–38.9500%;
- non-finite results: 0.

`teamDamage=0` would be N/A. Positive team damage with player damage zero is a
real 0%. Outcome does not alter the formula.

Team damage exceeded summed enemy initial max health in 34 Full replays, all
outside the strict Random 15v15 CTF scope; it never did so in the strict scope.
The replay scalars do not isolate blind damage, environmental damage,
friendly-damage HP, self damage, or object damage. Consequently:

- the metric is “recorded damage share,” not “share of enemy HP removed”;
- no causal or target-quality interpretation is permitted;
- special/respawn modes remain excluded;
- `R[0].common.teamHealth` is not a safe substitute: it disagreed with roster
  max-health sums in 50/1,206 Full results.

## 11. Frag share

Proposed derived fact:

```text
frag_share = player_final_frags / own_team_final_frags
```

The numerator follows `final-frags-v1`: `P.kills`, optionally confirmed by
`R[2]`. `R[1].frags` is never read as final.

Strict-scope evidence:

- eligible: 1,147;
- player/roster mismatches: 0;
- invalid totals: 0;
- team-frag zero denominator: 2;
- numerator sum: 1,320;
- denominator sum: 13,078;
- share of sums: 10.0933%;
- defined per-battle share range: 0%–50%;
- non-finite results: 0.

A zero team total makes per-battle share N/A. A positive team total and player
zero is a real 0%. Frag share is factual but sensitive to last-hit allocation;
it must not be labelled target selection, conversion quality, or carry.

## 12. Assist semantics

All five assist fields are present on every Full own and roster row. The
official game description distinguishes spotting, tracking, and stun
assistance, but the replay does not provide a unique “team assisted HP”
denominator.

Empirical evidence:

- 30 own target-detail rows had more than one positive assist component;
- 127 battles had positive own radio and tracking assist;
- 2 had positive own radio and stun assist;
- 4 had positive own tracking and stun assist;
- the sum of five team components did not exceed team damage in the strict
  corpus, but this does not prove unique attribution across players;
- smoke had no positive value;
- inspire had a positive roster value only outside the recommended scope.

Strict-scope mathematical coverage:

| Candidate | Eligible | Zero denominator | Sum player / team | Share of sums |
| --- | ---: | ---: | ---: | ---: |
| Spotting assist share | 1,147 | 4 | 605,559 / 7,052,414 | 8.5865% |
| Tracking assist share | 1,147 | 281 | 71,774 / 860,282 | 8.3431% |
| Stun assist share | 1,147 | 685 | 39,492 / 557,736 | 7.0808% |
| Sum of recorded components | 1,147 | 2 | 716,825 / 8,470,432 | 8.4627% |

These ratios are deterministic credit shares, but easy to misread as a share
of unique damage. They are classified **factual-but-risky** and excluded from
recommended v1.

No `damage + assist`, `combined contribution`, or assist-weighted score is
defensible. The component overlap proves a double-counting risk.

## 13. XP and rank

`P.originalXP` exists in every Full personal record. Final roster `xp` exists
for every roster row and equals own `P.originalXP` in 1,206/1,206 joined
results. It is therefore a stable server-reported basis for a within-team rank.

It is not safe to claim that the value is outcome-neutral. Wargaming's official
[XP description](https://wargaming.net/support/en/products/wot/article/18960/)
states that the winning team normally receives a 50% XP bonus, with a
courageous-resistance exception. The replay field name and corpus do not prove
that this component has been removed. Absolute XP shares across mixed outcomes
are therefore context-sensitive.

Evidence:

- strict-scope XP share inputs: 1,147/1,147;
- own/roster mismatch: 0;
- zero team denominator: 0;
- numerator/denominator: 770,307 / 9,458,201;
- 48 complete-roster battles tied the own player with at least one teammate on
  XP;
- modified `P.xp` differed from `P.originalXP` in 1,173 battles and is rejected
  as a fallback for team rank.

Team rank is preferable to XP share because all compared players share the
same team outcome, while rank avoids presenting WG's opaque XP formula as an
Afterbattle contribution weight. R0.3b must explicitly choose a tie rule.

Transparent candidates are:

- competition rank: `1 + count(strictly greater)`;
- accompanying `equal_count`;
- counts strictly below and equal for a percentile-like fact.

Dense or arbitrary ordinal rank would hide ties and is not recommended.

## 14. Composite-score decision

Composite scoring is rejected for Alpha 0.2.

| Candidate | Reason for rejection |
| --- | --- |
| Damage + assist | mixed and potentially overlapping HP credits |
| Damage share + frag share | unrelated denominators and arbitrary weighting |
| Weighted contribution | no empirical or product basis for weights |
| Normalized impact / carry | implies causality and quality not in replay facts |
| Survival-weighted result | confuses an outcome with evidence of contribution |
| XP-weighted composite | imports WG's opaque and outcome-sensitive formula |

A composite would add false precision, class/mode dependence, and coaching-like
meaning. The approved direction is several independent facts.

## 15. Share versus rank

| Model | Strength | Limitation | Best use |
| --- | --- | --- | --- |
| Share | exact numerator/denominator and scale | depends on teammate totals; unstable at small denominators | battle and aggregate windows |
| Rank | intuitive relative position | loses magnitude; ties need a contract | single battle |
| Both | preserves scale and position without weights | denser UI | recommended for damage |

Recommended model:

- damage: share and competition-rank proposal;
- frags: numerator/team total and share, not a quality rank;
- XP: rank with visible tie semantics, not a contribution percentage;
- no composite.

## 16. Session aggregation

Recommended aggregation is metric-specific.

| Fact | Battle | Session / recent window | Coverage |
| --- | --- | --- | --- |
| Damage share | player/team ratio | `sum(player_damage) / sum(team_damage)` | selected, eligible, contributing, zero-denominator |
| Frag share | player/team ratio or N/A | `sum(player_frags) / sum(team_frags)` if aggregate denominator > 0 | separate zero-denominator count |
| Damage rank | competition rank + equal count | no arithmetic mean in v1; optional distribution later | rank-eligible battles |
| XP rank | competition rank + equal count | no arithmetic mean in v1 | XP-rank-eligible battles |
| Assist component share | factual-but-risky | not in v1 | independent component coverage if added later |

Share of sums is the primary aggregate because it preserves the exact combined
numerator and denominator. Mean of per-battle shares answers a different
question and overweights low-denominator battles. Median share may be a future
distribution fact, not the v1 headline.

No minimum sample is required to display raw totals, but:

- one-battle output must be labelled as one battle;
- windows must show contributing/selected counts;
- no trend, baseline, or good/bad comparison is part of v1.

## 17. Outcome and Battle Pace

Team-relative facts are independent of outcome and Battle Pace.

Corpus evidence by outcome:

| Outcome | Full selected | Complete-team eligible |
| --- | ---: | ---: |
| Victory | 651 | 641 |
| Defeat | 512 | 489 |
| Draw | 19 | 19 |
| Unknown | 24 | 0 |

The Unknown cases are unsupported special-mode/team structures, not evidence
that outcome itself is required. Draws remain eligible when the roster is
valid.

Battle Pace is neither an input nor an eligibility condition. Standard,
borderline, obvious, or unknown pace may be displayed separately as context,
but it cannot change the arithmetic or the interpretation of a share.

High share in a loss is not automatically good, bad, or causal.

## 18. SPG and vehicle classes

The full corpus resolved every own vehicle for audit grouping, but a future
team-relative engine does not need `vehicle-class-resolver-v1`.

| Class | Full selected | Complete-team candidate coverage | Verdict |
| --- | ---: | ---: | --- |
| Light tank | 208 | 200 | damage/frags/XP supported |
| Medium tank | 366 | 352 | supported |
| Heavy tank | 331 | 303 | supported |
| Tank destroyer | 242 | 235 | supported |
| SPG | 59 | 59 | damage/frags/XP supported; stun remains separate |

SPG must not inherit the Attempts and Conversion exclusion. Team-relative
damage and final frags are the same kind of final facts for SPG. Stun assist is
a separate factual component and is not merged into a class-neutral assist
score.

Class resolution may be used for research breakdowns, not common eligibility.
Unknown/conflicting catalog state must not block otherwise valid damage facts.

## 19. Supported modes

Observed Full mode identities:

| Identity | Full | Exact complete two-team structure | v1 recommendation |
| --- | ---: | ---: | --- |
| `battleType=1`, `bonusType=1`, `gameplayID=ctf` | 1,148 | 1,148; 1,147 are exact 15/15 | include exact 15/15 only |
| `43/43/comp7` | 1 | 1 | exclude pending dedicated fixture |
| `29/29/ctf` | 24 | 0 | exclude |
| `107/107/ctf` | 8 | 0 | exclude |
| `108/108/ctf` | 10 | 0 | exclude |
| `109/109/ctf` | 15 | 0 | exclude |

Comparison:

- Model A — exact Random 15v15 CTF: 1,147/1,206 Full (95.11%);
- Model B — any empirically complete roster: 1,149/1,206 (95.27%);
- Model C — all Full: 1,206/1,206, but 57 have expanded/conflicting team
  structures and are unsafe.

Recommended v1 scope is Model A. The 0.16 percentage-point gain from Model B
does not justify weakening the mode contract.

No separately verified Assault, Encounter, or Grand Battle cohort was present.
They remain unsupported until their exact mode identity, team structure, and
golden fixture are validated. “Full” alone is not sufficient.

## 20. Proposed common context

This is a proposal for R0.3b, not a frozen contract.

Common context should require, in order:

1. `DataQuality::Full`;
2. `replay_source == replay_results`;
3. parser version at least the future team-facts parser;
4. exact supported feature schema;
5. exact Random mode identity;
6. exact 15/15 initial roster with teams 1 and 2;
7. exact matching final roster keys;
8. exactly one rollout object per arena vehicle;
9. exact final team agreement with metadata;
10. exactly one personal record;
11. exactly one own-player account join;
12. own row team in `{1,2}`;
13. no checked-sum overflow.

Proposed ordered common reason catalog:

1. `partial_replay`;
2. `results_provenance_missing`;
3. `parser_too_old`;
4. `unsupported_feature_schema`;
5. `unsupported_mode`;
6. `missing_initial_roster`;
7. `missing_final_roster`;
8. `roster_size_conflict`;
9. `roster_key_conflict`;
10. `duplicate_rollout`;
11. `invalid_team_assignment`;
12. `own_player_missing`;
13. `own_player_ambiguous`;
14. `player_row_conflict`;
15. `numeric_overflow`.

Outcome, Battle Pace, WN8, vehicle class, expected values, challenge state, and
unrelated metric counters are not common requirements.

## 21. Metric-specific eligibility

Each metric requires common context plus only its own facts.

| Metric | Additional requirements | Missing / invalid reason proposal |
| --- | --- | --- |
| Damage share | non-negative player and every team damage; exact own-row match; checked team sum; player ≤ team | `damage_missing`, `damage_invalid`, `damage_conflict` |
| Damage rank | same damage vector; explicit tie contract | same reasons plus `rank_unavailable` |
| Frag share | canonical non-negative `P.kills`; non-negative roster kills; exact own match; checked sum | `frags_missing`, `frags_invalid`, `frags_conflict` |
| XP rank | `P.originalXP`; all roster `xp`; exact own match; explicit tie contract | `xp_missing`, `xp_invalid`, `xp_conflict` |
| Spotting assist share | matching complete radio-assist vector | component-specific missing/invalid/conflict |
| Tracking assist share | matching complete tracking vector | component-specific |
| Stun assist share | matching complete stun vector | component-specific |

A missing assist field cannot lower damage, frag, or XP coverage. A frag zero
denominator cannot lower damage coverage. This metric-specific design avoids
the historical shared-coverage failure corrected in Attempts and Conversion
v2.

## 22. Null, zero, and zero denominators

Proposed invariant for every metric:

- missing input → N/A with a missing reason;
- malformed, negative, conflicting, or overflowed input → N/A with an invalid
  reason;
- valid zero numerator + positive denominator → true 0%;
- zero denominator → N/A, never 0%;
- Partial → N/A;
- player value greater than team total → conflict;
- incomplete or duplicate roster → common ineligible;
- checked integer overflow → fail closed.

Observed zero-denominator counts in strict scope:

| Denominator | Battles |
| --- | ---: |
| Team damage | 0 |
| Team final frags | 2 |
| Team spotting assist | 4 |
| Team tracking assist | 281 |
| Team stun assist | 685 |
| Sum of five assist components | 2 |
| Team XP | 0 |
| Team defence | 1,066 |
| Team capture | 899 |

High zero-denominator rates make defence, capture, and stun poor headline share
metrics even though their zeros are valid.

## 23. Storage options

| Model | Advantages | Costs and risks | Verdict |
| --- | --- | --- | --- |
| Full roster in SQLite | maximum future flexibility | persists identities/team composition; large privacy and storage surface; unnecessary | reject |
| Anonymous final aggregates | local, reproducible, small, fast; no identities | requires parser/schema migration and explicit versioning | recommend |
| Re-read replay on demand | no new DB facts | replay may be removed; slow and version-dependent; mixes reporting with ingestion | reject |

The anonymous model can retain only:

- battle foreign key;
- fact schema/provenance version;
- common eligibility state/reason;
- team player count;
- team damage total;
- counts with damage strictly greater/equal to the player;
- team final-frag total;
- counts with XP strictly greater/equal to the player;
- metric-specific nullable facts/reasons if required.

Existing `battles.damage`, `frags`, and `original_xp` remain player numerators.
No participant identity, roster row, name, account identifier, arena
identifier, or raw JSON is needed after parsing.

## 24. Parser, feature-schema, and SQLite options

Current parser 6 / feature schema 2 / SQLite 8 do not contain team totals or
ranks.

Proposed next versions for a future implementation:

- replay parser: `7`;
- feature schema: `3`;
- SQLite: `user_version=9`;
- internal fact contract: `team-relative-results-v1`.

Storage comparisons:

| Shape | Integrity | Query cost | Versioning | Privacy | Recommendation |
| --- | --- | --- | --- | --- | --- |
| Nullable columns on `battles` | strong checks, simplest join | lowest | increasingly wide table | good | viable minimal alternative |
| Strict one-to-one `team_contribution_facts` | clear boundary and per-metric nulls | one `LEFT JOIN` | strongest | good | preferred |
| Versioned JSON blob | flexible | JSON validation/query complexity | easy to drift | good | reject |
| Roster table | flexible | many rows and joins | complex | poor | reject |

The preferred table should have one row per battle at most, strict checks,
nullable metric facts, no defaults, a foreign key with cascade cleanup, and no
identity columns. Public shares and ranks remain dynamically derived from
stored integer facts.

## 25. Reprocessing

Team-relative facts require source replay reprocessing because roster
aggregates were previously discarded.

Proposed reconciliation cohort:

- existing Full replay rows with parser versions 2–6;
- an existing, readable, path-hash-associated source replay;
- stable battle identity and non-conflicting final results.

Rows without a source replay remain N/A. Partial source files remain N/A.

Safety model:

- additive enrichment only;
- no backfill from current player-only columns;
- one transaction per battle;
- no battle identity or session-membership change;
- no WN8, Battle Pace, outcome, challenge ledger, baseline, or trend mutation;
- validated old facts are not deleted on parse conflict;
- stable pagination by battle time and battle ID/source key;
- bounded batches and resumability;
- parser/version provenance written only after all fact checks pass;
- second successful run is a no-op;
- temporary identities are dropped before transaction data is constructed.

The raw corpus audit took about one minute in an unoptimized test build for
1,315 files while performing substantially more checks than production
enrichment. This is an observation, not an SLA.

## 26. Corpus results

Current corpus:

| Quality | Count | Share |
| --- | ---: | ---: |
| Full | 1,206 | 91.71% |
| Partial | 109 | 8.29% |
| Parser failures | 0 | 0% |
| Panics | 0 | 0% |
| Total | 1,315 | 100% |

Client-build distribution:

| Client build | Full | Partial |
| --- | ---: | ---: |
| 2.2.0.2 #859 | 295 | 15 |
| 2.2.1.0 #869 | 28 | 4 |
| 2.2.1.1 #871 | 8 | 2 |
| 2.2.1.2 #875 | 19 | 5 |
| 2.2.1.3 #879 | 164 | 18 |
| 2.3.0.0 #887 | 150 | 23 |
| 2.3.0.1 #892 | 415 | 35 |
| 2.3.1.0 #903 | 58 | 1 |
| 2.3.1.0 #908 | 69 | 6 |

Strict v1 coverage:

- common eligible: 1,147/1,206 Full (95.11%);
- common eligible over all replay files: 1,147/1,315 (87.22%);
- damage, damage rank, frag, XP rank, spots, blocked, and every assist
  component had 1,147/1,147 required fields within that scope;
- candidate mismatches, negative values, checked-sum failures, team-total
  conflicts, and non-finite shares: 0.

Candidate metric summary:

| Candidate | Eligible strict scope | Zero denominator | Player / team sums | Per-battle share |
| --- | ---: | ---: | ---: | ---: |
| Damage | 1,147 | 0 | 3,074,912 / 28,394,362 | 0–38.9500% |
| Final frags | 1,147 | 2 | 1,320 / 13,078 | 0–50% |
| XP | 1,147 | 0 | 770,307 / 9,458,201 | 2.1323–28.1123% |
| Spotting assist | 1,147 | 4 | 605,559 / 7,052,414 | 0–64.2726% |
| Tracking assist | 1,147 | 281 | 71,774 / 860,282 | 0–100% |
| Stun assist | 1,147 | 685 | 39,492 / 557,736 | 0–100% |
| Recorded assist-component sum | 1,147 | 2 | 716,825 / 8,470,432 | 0–63.6926% |

Important conflicts and boundaries:

- positive identity duplicates: 0;
- raw zero-identity rows: 997;
- own account joins: 1,206/1,206 exact;
- descriptor-only ambiguous joins: 619;
- team+descriptor ambiguous joins: 145;
- own damage/detail mismatches: 0;
- own final-frag mismatches: 0;
- own original-XP/roster-XP mismatches: 0;
- damage rank ties: 31 complete-roster battles;
- XP rank ties: 48 complete-roster battles;
- special-mode roster conflicts/excess: 57;
- Random 15v15 team damage above enemy initial HP: 0;
- other-mode team damage above enemy initial HP: 34.

No single-battle payload, roster, identity, path, or filename was retained by
the audit.

## 27. Golden fixtures

Future R0.3 tests should use synthetic, identity-free containers:

1. Standard 15v15, player damage 3,000, team damage 15,000 → 20%.
2. Player damage 0, positive team damage → true 0%.
3. Team damage 0 → N/A.
4. Player damage greater than team damage → conflict.
5. Team frags 0 → frag share N/A.
6. Player 2 frags, team 5 → 40%.
7. Missing assist only → damage/frags remain eligible.
8. Missing own roster row → common ineligible.
9. Two own-account candidates → common ineligible.
10. Incomplete or excess roster → common ineligible.
11. SPG with stun assist → independent raw facts, no composite.
12. Draw → contribution facts remain eligible.
13. Extreme but checked-valid values → finite result.
14. Integer sum overflow → fail closed.
15. Rank tie → proposed competition rank plus equal count.

Additional fixtures should cover zero identity placeholders, duplicated
descriptors, wrong final team, a one-element rollout invariant, an unsupported
respawn roster, and player/roster scalar conflict.

## 28. Naming

| Name | Problem / fit |
| --- | --- |
| Team Contribution | suggests objective value or causality; too strong |
| Team Share | accurate for ratios, but not XP rank |
| Team Performance Context | broad and evaluative |
| Contribution Context | still implies contribution quality |
| Your Share | natural but omits rank and needs object context |
| Team-relative Results | factual, covers shares and ranks, no causal claim |

Recommendation:

- internal contract: `team-relative-results-v1`;
- English UI: **Team-relative results**;
- Polish UI: **Wyniki na tle drużyny**.

“Impact,” “carry,” “value,” and “contribution score” are rejected.

## 29. Minimal v1 scope

Recommended v1 contains four independent presentations:

1. Damage share: player damage / team damage.
2. Damage rank: proposed competition rank with tie disclosure.
3. Final-frag share: player/team count, clearly secondary.
4. Team XP rank: based only on `originalXP`/roster `xp`, labelled as WG XP
   position rather than an Afterbattle score.

Damage is the primary team-relative fact. Frag share and XP rank are context,
not quality judgements.

Each metric has:

- its own eligibility and coverage;
- N/A rather than false zero;
- checked integer inputs;
- battle-level display;
- only share-of-sums aggregation where a share is shown.

Explicitly excluded from v1:

- all assist shares and assist sum;
- spots, blocked, defence, capture, survival share;
- composite score;
- good/bad bands, coaching, thresholds, baseline, or trends;
- enemy-team comparison;
- class normalization;
- non-Random/special modes;
- full roster persistence;
- on-demand replay parsing in reports.

## 30. UI semantics

Future UI should be one compact card, not a dashboard and not a score:

```text
Wyniki na tle drużyny

Obrażenia      3 000 / 15 000    20%    2/15
Fragi          2 / 5             40%
Bazowe XP      3/15

Pokrycie       8/10 bitew
```

Semantics:

- no good/bad colour;
- no “impact” label;
- no causality or coaching;
- every N/A explicit;
- coverage compact and metric-specific in details;
- limitations/reasons expandable;
- PL/EN strings, keyboard access, and 1366×768 at 125% must be tested;
- do not repeat the tall, reason-heavy layout previously identified as an
  Attempts and Conversion UX risk.

The example is not a frozen visual design.

## 31. Integration boundaries

Future team-relative facts must not automatically change:

- WN8 or expected values;
- personal/vehicle baseline;
- session deviation and deterministic insights;
- performance trends;
- vehicle challenges or challenge progress;
- Battle Pace or BattleOutcome;
- Attempts and Conversion;
- session creation, membership, counts, or ordering.

Potential later trends, baselines, challenges, and coaching require separate
contracts. They are not part of R0.3 v1.

## 32. Security and privacy

Required security direction:

- local-only;
- no network and no telemetry;
- identities used only in parser memory;
- no roster in SQLite;
- no nicknames, account identifiers, arena identifiers, team composition, or
  raw payloads in DTOs;
- no roster or identity in logs, diagnostics, fixtures, exports, or research;
- aggregate-only database facts;
- safe reason codes rather than parser contents;
- no new Tauri filesystem, shell, HTTP, or browser capability.

The full-roster storage option is a MAJOR privacy design cost and is rejected.
The recommended architecture needs no additional sensitive data at rest.

## 33. Performance and storage observations

Approximate storage, not an SLA:

| Model | Per battle | 1k battles | 10k battles | 100k battles |
| --- | ---: | ---: | ---: | ---: |
| Extra nullable columns on `battles` | 80–150 B | 0.08–0.15 MB | 0.8–1.5 MB | 8–15 MB |
| One-to-one anonymous fact table and index | 200–400 B | 0.2–0.4 MB | 2–4 MB | 20–40 MB |
| Full roster with identities/details | 4–10+ KiB | 4–10+ MB | 40–100+ MB | 0.4–1+ GB |

Recommended reports:

- one bounded storage query with a `LEFT JOIN`;
- session by session ID;
- recent 10/30/100 ordered stably;
- checked aggregation in one engine pass;
- no raw replay read at report time;
- no roster load and no N+1.

The fact table's primary/foreign key is sufficient for battle lookup. Existing
session/time indexes support the selection side; no roster index is needed.

## 34. Architecture options

### Variant A — minimal damage context

- Facts: team damage total, damage share, damage rank.
- Parser/schema/SQLite impact: small.
- Privacy: aggregate-only.
- UX: clearest and most defensible.
- Extensibility: moderate.
- Main risk: product may feel too narrow.
- Recommendation: safe fallback if R0.3b minimizes scope further.

### Variant B — bounded multi-fact team-relative results

- Facts: damage share/rank, final-frag share, XP rank.
- Parser/schema/SQLite impact: one versioned anonymous fact table.
- Privacy: aggregate-only.
- UX: useful context without a composite.
- Extensibility: strong metric-specific coverage.
- Main risk: frags and XP can be overinterpreted unless labels stay factual.
- Recommendation: preferred.

### Variant C — full contribution framework

- Facts: damage, frags, assist components, XP, spots, blocked, defence,
  survival, ranks, distributions.
- Parser/schema/SQLite impact: broad.
- Privacy: can remain aggregate-only, but much larger fact/reason surface.
- UX: dense and prone to false “contribution” meaning.
- Extensibility: highest.
- Main risk: complexity and hidden scoring pressure.
- Recommendation: reject for Alpha 0.2.

## 35. Recommended option

Select Variant B with the internal/product name changed from Team Contribution
to Team-relative results.

The contract should:

- make damage the primary fact;
- treat frags and XP rank as secondary context;
- exclude assist and every composite;
- use exact Random 15v15 CTF only;
- persist one-to-one anonymous aggregates;
- expose independent coverage;
- keep rank ties explicit;
- keep outcome, pace, class, and WN8 outside eligibility.

If R0.3b cannot freeze unambiguous labels for frag share and XP rank, it should
reduce to Variant A without changing the validated damage contract.

## 36. Proposed implementation sequence

No stage is executed by this preflight.

### R0.3b — frozen contract

- Goal: freeze scope, formulas, reason order, tie semantics, DTO invariants,
  and labels.
- Checkpoint: research/contract only.
- STOP: unresolved tie policy, hidden composite, shared metric coverage, or
  identity in public/storage contracts.

### R0.3c — raw parser/storage enrichment

- Goal: parser 7, feature schema 3, SQLite 9, anonymous facts, safe
  reconciliation.
- Checkpoint: parser/storage tests and copy-only reprocessing test.
- STOP: roster persistence, identity leakage, false zero, or mutation of
  existing analytics.

### R0.3d — read-only engine

- Goal: checked battle/session/recent calculations from stored facts.
- Checkpoint: golden fixtures, determinism, metric-specific coverage.
- STOP: mean-of-ratios headline, non-finite value, shared coverage, or
  composite score.

### R0.3e — backend DTO and Tauri API

- Goal: safe aggregate-only DTO and bounded read commands.
- Checkpoint: exact JSON and invariant tests.
- STOP: identity/path/raw payload exposure or unbounded query.

### R0.3f — UI

- Goal: one compact PL/EN card with N/A and coverage.
- Checkpoint: accessibility, runtime validation, 1366×768 at 125%.
- STOP: coaching, good/bad colour, technical reason leakage, or oversized
  layout.

### R0.3g — final end-to-end audit

- Goal: parser → storage → engine → DTO → TypeScript → UI, plus real-copy
  read-only verification.
- Checkpoint: final audit document.
- STOP: privacy leak, write from report paths, aggregation mismatch, or
  regression in existing systems.

## 37. Findings

### BLOCKER

None.

### MAJOR

1. Assist components overlap at target-detail level; summed assist cannot be
   marketed as unique team contribution. Exclude it from v1.
2. Fifty-seven Full special-mode payloads have expanded/conflicting roster
   structures. Full quality alone cannot authorize team-relative metrics.
3. Existing storage discards all team denominators and ranks, so safe
   implementation requires versioned parser/schema/SQLite enrichment and
   source replay reprocessing.

### MINOR

1. Rank ties occurred in 31 damage and 48 XP cases; R0.3b must freeze and
   disclose tie semantics.
2. Two strict-scope battles have zero team final frags; per-battle frag share
   must be N/A.
3. “Team Contribution” overstates the facts. Use Team-relative results.
4. No verified Assault, Encounter, or Grand Battle cohort is available.

### OBSERVATION

1. All five vehicle classes, including 59 SPG results, support the recommended
   facts without a class dependency.
2. Draws remain structurally eligible.
3. Common `teamHealth` is not a safe denominator substitute.
4. A future assist-specific surface may be possible with independent component
   labels and a separate contract.
5. Future trends, baselines, challenges, and coaching are out of scope.

## 38. Known limitations

- The corpus belongs to one local client history and is not population
  sampling.
- Nine client builds are observed; future formats may change.
- The corpus does not contain a separately verified Assault, Encounter, or
  Grand Battle cohort.
- Only one complete competitive-mode sample exists and is insufficient.
- XP rank is empirically reconciled but WG's internal XP formula remains
  opaque and outcome-sensitive.
- The audit does not distinguish blind, environmental, self, or
  friendly-damage HP.
- `common.bots` presence does not establish exact bot-row semantics.
- Storage-size estimates are directional.
- No production migration or real database write was performed.

## 39. Open questions

R0.3b must decide:

1. competition rank plus `equal_count`, or a count-below/equal presentation;
2. whether final-frag share and XP rank ship in v1 or remain behind Variant A;
3. exact common and metric-specific reason names/order;
4. whether the fact table stores rank inputs (`greater_count`, `equal_count`)
   or only a frozen rank;
5. whether zero-denominator battles are “eligible but non-contributing” or
   metric-ineligible in the public coverage shape;
6. the exact UI noun for `originalXP` without claiming a pre-victory value;
7. a bounded reconciliation batch size and progress/status contract.

None of these questions invalidates the damage capability. They are contract
decisions, not reasons to guess during implementation.

## 40. Final recommendation

Proceed to R0.3b and freeze `team-relative-results-v1`.

The frozen contract should use exact Random 15v15 CTF, ephemeral own-player
identity matching, aggregate-only storage, damage share/rank as the primary
fact, metric-specific coverage, checked arithmetic, and explicit N/A rules.
Final-frag share and XP rank may remain secondary facts if R0.3b freezes honest
labels and tie behavior. Assist and every composite remain excluded.

The feature must stay descriptive. It must not say why a battle was won, how
well the player played, or whether the share was good.

## 41. Final verdict

**GO — the available replay corpus supports an honest, minimal,
aggregate-only Team-relative results contract, and R0.3b may begin.**
