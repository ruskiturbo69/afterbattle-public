use crate::{
    error::AppError,
    expected_values::LoadedExpectedSnapshot,
    history::safe_identity_value,
    models::{
        BaselineComparisonState, BaselineConfidence, BaselineDelta, BaselineMetric, BaselineScope,
        BaselineWindowKind, BaselineWindowResult, Battle, BattleHistoryCursor, DataQuality,
        NormalizedBaselineDeltas, NormalizedBaselineMetrics, PlayerBaselinePresentation,
        SessionBaselineComparison, SessionBaselineKind, SessionInsightUnavailableReason,
        VehicleBaselinePresentation, VehicleSessionBaselineComparison, Wn8Calculation,
    },
    ratings::{WN8_FORMULA_VERSION, calculate_battle_wn8, calculate_wn8},
    session_insights::{derive_session_insights, unavailable_presentation},
    session_wn8_presentation,
    storage::Database,
};
use std::collections::{BTreeMap, BTreeSet};

pub const PLAYER_BASELINE_VERSION: &str = "personal-baseline-v1";
const CANDIDATE_PAGE_SIZE: usize = 200;
const CANDIDATE_SAFETY_LIMIT: usize = 5_000;
const MAX_WINDOW: usize = 100;

pub(crate) struct SessionBaselineContext {
    pub comparison: SessionBaselineComparison,
    pub session_battles: Vec<Battle>,
    pub vehicle_baseline_battles: Vec<Battle>,
}

impl BaselineWindowKind {
    fn limit(self) -> usize {
        match self {
            Self::Last10 => 10,
            Self::Last30 => 30,
            Self::Last100 => 100,
        }
    }
}

pub(crate) fn confidence(eligible_battles: usize) -> BaselineConfidence {
    match eligible_battles {
        0..=9 => BaselineConfidence::Insufficient,
        10..=29 => BaselineConfidence::Preliminary,
        30..=49 => BaselineConfidence::Useful,
        50..=99 => BaselineConfidence::Reliable,
        _ => BaselineConfidence::Stable,
    }
}

fn is_wn8_eligible(battle: &Battle, expected: Option<&LoadedExpectedSnapshot>) -> bool {
    expected.is_some_and(|snapshot| {
        matches!(
            calculate_battle_wn8(battle, snapshot),
            Wn8Calculation::Available(_)
        )
    })
}

fn is_reference_battle(battle: &Battle, expected: Option<&LoadedExpectedSnapshot>) -> bool {
    if expected.is_some() {
        is_wn8_eligible(battle, expected)
    } else {
        battle.data_quality == DataQuality::Full
    }
}

fn load_candidates(
    database: &Database,
    cutoff: i64,
    vehicle_id: Option<i64>,
    excluded_session_id: Option<&str>,
    required_vehicle_ids: &BTreeSet<i64>,
    expected: Option<&LoadedExpectedSnapshot>,
) -> Result<Vec<Battle>, AppError> {
    let mut candidates = Vec::new();
    let mut cursor = None;
    let mut global_reference_count = 0_usize;
    let mut vehicle_reference_counts = BTreeMap::<i64, usize>::new();
    loop {
        let remaining = CANDIDATE_SAFETY_LIMIT.saturating_sub(candidates.len());
        if remaining == 0 {
            break;
        }
        let rows = database.baseline_candidate_rows(
            cutoff,
            vehicle_id,
            excluded_session_id,
            cursor.as_ref(),
            CANDIDATE_PAGE_SIZE.min(remaining),
        )?;
        if rows.is_empty() {
            break;
        }
        let row_count = rows.len();
        for battle in rows {
            cursor = Some(BattleHistoryCursor {
                battle_time: battle.battle_time,
                battle_id: battle.arena_id.clone(),
            });
            if is_reference_battle(&battle, expected) {
                global_reference_count += 1;
                if let Some(id) = battle.wg_tank_id
                    && required_vehicle_ids.contains(&id)
                {
                    *vehicle_reference_counts.entry(id).or_default() += 1;
                }
            }
            candidates.push(battle);
        }
        let global_ready = global_reference_count >= MAX_WINDOW;
        let vehicles_ready = required_vehicle_ids.iter().all(|id| {
            vehicle_reference_counts
                .get(id)
                .copied()
                .unwrap_or_default()
                >= MAX_WINDOW
        });
        if (global_ready && vehicles_ready) || row_count < CANDIDATE_PAGE_SIZE {
            break;
        }
    }
    Ok(candidates)
}

fn window_candidates(
    candidates: &[Battle],
    limit: usize,
    expected: Option<&LoadedExpectedSnapshot>,
) -> Vec<Battle> {
    let mut ordered = candidates.to_vec();
    ordered.sort_by(|left, right| {
        right
            .battle_time
            .cmp(&left.battle_time)
            .then_with(|| right.arena_id.cmp(&left.arena_id))
    });
    let mut selected = Vec::new();
    let mut references = 0_usize;
    for battle in ordered {
        if is_reference_battle(&battle, expected) {
            references += 1;
        }
        selected.push(battle);
        if references == limit {
            break;
        }
    }
    selected
}

fn numeric_metric(
    candidates: &[Battle],
    limit: usize,
    value: impl Fn(&Battle) -> Option<i64>,
) -> BaselineMetric {
    let values = candidates
        .iter()
        .filter(|battle| battle.data_quality == DataQuality::Full)
        .filter_map(value)
        .take(limit)
        .map(|value| value as f64)
        .collect::<Vec<_>>();
    BaselineMetric {
        value: (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64),
        eligible_battles: values.len(),
        candidate_battles: candidates.len(),
    }
}

fn boolean_rate(
    candidates: &[Battle],
    limit: usize,
    value: impl Fn(&Battle) -> Option<bool>,
) -> BaselineMetric {
    let values = candidates
        .iter()
        .filter(|battle| battle.data_quality == DataQuality::Full)
        .filter_map(value)
        .take(limit)
        .collect::<Vec<_>>();
    BaselineMetric {
        value: (!values.is_empty()).then(|| {
            values.iter().filter(|value| **value).count() as f64 / values.len() as f64 * 100.0
        }),
        eligible_battles: values.len(),
        candidate_battles: candidates.len(),
    }
}

fn outcome_rate(candidates: &[Battle], limit: usize) -> BaselineMetric {
    let values = candidates
        .iter()
        .filter(|battle| battle.data_quality == DataQuality::Full)
        .filter_map(|battle| battle.outcome.win_contribution())
        .take(limit)
        .collect::<Vec<_>>();
    BaselineMetric {
        value: (!values.is_empty())
            .then(|| values.iter().sum::<f64>() / values.len() as f64 * 100.0),
        eligible_battles: values.len(),
        candidate_battles: candidates.len(),
    }
}

fn normalized_metrics(
    battles: &[Battle],
    expected: Option<&LoadedExpectedSnapshot>,
) -> NormalizedBaselineMetrics {
    let Some(expected) = expected else {
        return NormalizedBaselineMetrics {
            damage: None,
            frags: None,
            spots: None,
            defense: None,
            win: None,
        };
    };
    let Wn8Calculation::Available(result) = calculate_wn8(battles, expected) else {
        return NormalizedBaselineMetrics {
            damage: None,
            frags: None,
            spots: None,
            defense: None,
            win: None,
        };
    };
    NormalizedBaselineMetrics {
        damage: Some(result.actual_totals.damage / result.expected_totals.damage),
        frags: Some(result.actual_totals.frags / result.expected_totals.frags),
        spots: Some(result.actual_totals.spots / result.expected_totals.spots),
        defense: Some(result.actual_totals.defense / result.expected_totals.defense),
        win: Some(result.actual_totals.win_points / result.expected_totals.win_points),
    }
}

fn baseline_window(
    candidates: &[Battle],
    expected: Option<&LoadedExpectedSnapshot>,
    cutoff: i64,
    scope: BaselineScope,
    vehicle_id: Option<i64>,
    window: BaselineWindowKind,
) -> BaselineWindowResult {
    let limit = window.limit();
    let selected = window_candidates(candidates, limit, expected);
    let wn8 = session_wn8_presentation(&selected, expected);
    let reference_times = selected
        .iter()
        .filter(|battle| is_reference_battle(battle, expected))
        .map(|battle| battle.battle_time)
        .collect::<Vec<_>>();
    let normalized = normalized_metrics(&selected, expected);
    BaselineWindowResult {
        baseline_version: PLAYER_BASELINE_VERSION.to_owned(),
        scope,
        window,
        cutoff,
        vehicle_id,
        candidate_battles: selected.len(),
        eligible_battles: wn8.eligible_battles,
        coverage_ratio: wn8.coverage_ratio,
        confidence: confidence(wn8.eligible_battles),
        first_battle_at: reference_times.iter().min().copied(),
        last_battle_at: reference_times.iter().max().copied(),
        win_rate: outcome_rate(&selected, limit),
        survival_rate: boolean_rate(&selected, limit, |battle| battle.survived),
        average_damage: numeric_metric(&selected, limit, |battle| battle.damage),
        average_assist: numeric_metric(&selected, limit, |battle| battle.assist),
        average_frags: numeric_metric(&selected, limit, |battle| battle.frags),
        average_xp: numeric_metric(&selected, limit, |battle| battle.xp),
        formula_version: WN8_FORMULA_VERSION.to_owned(),
        snapshot_source_version: expected.map(|snapshot| snapshot.manifest.source_version.clone()),
        snapshot_sha256: expected.map(|snapshot| snapshot.manifest.sha256.clone()),
        wn8,
        normalized,
    }
}

fn windows(
    candidates: &[Battle],
    expected: Option<&LoadedExpectedSnapshot>,
    cutoff: i64,
    scope: BaselineScope,
    vehicle_id: Option<i64>,
) -> Vec<BaselineWindowResult> {
    [
        BaselineWindowKind::Last10,
        BaselineWindowKind::Last30,
        BaselineWindowKind::Last100,
    ]
    .into_iter()
    .map(|window| baseline_window(candidates, expected, cutoff, scope, vehicle_id, window))
    .collect()
}

pub(crate) fn player_baseline(
    database: &Database,
    cutoff: i64,
    excluded_session_id: Option<&str>,
    expected: Option<&LoadedExpectedSnapshot>,
) -> Result<PlayerBaselinePresentation, AppError> {
    let candidates = load_candidates(
        database,
        cutoff,
        None,
        excluded_session_id,
        &BTreeSet::new(),
        expected,
    )?;
    Ok(PlayerBaselinePresentation {
        baseline_version: PLAYER_BASELINE_VERSION.to_owned(),
        cutoff,
        windows: windows(&candidates, expected, cutoff, BaselineScope::Player, None),
    })
}

fn vehicle_presentation_from_candidates(
    candidates: &[Battle],
    cutoff: i64,
    vehicle_id: i64,
    expected: Option<&LoadedExpectedSnapshot>,
) -> VehicleBaselinePresentation {
    let newest = candidates.first();
    VehicleBaselinePresentation {
        baseline_version: PLAYER_BASELINE_VERSION.to_owned(),
        cutoff,
        vehicle_id,
        vehicle_key: newest.and_then(|battle| safe_identity_value(Some(&battle.vehicle_key))),
        tank_name: newest.and_then(|battle| safe_identity_value(battle.tank_name.as_deref())),
        windows: windows(
            candidates,
            expected,
            cutoff,
            BaselineScope::Vehicle,
            Some(vehicle_id),
        ),
    }
}

pub(crate) fn vehicle_baseline(
    database: &Database,
    vehicle_id: i64,
    cutoff: i64,
    excluded_session_id: Option<&str>,
    expected: Option<&LoadedExpectedSnapshot>,
) -> Result<VehicleBaselinePresentation, AppError> {
    if vehicle_id <= 0 {
        return Err(AppError::InvalidApiResponse);
    }
    let candidates = load_candidates(
        database,
        cutoff,
        Some(vehicle_id),
        excluded_session_id,
        &BTreeSet::new(),
        expected,
    )?;
    Ok(vehicle_presentation_from_candidates(
        &candidates,
        cutoff,
        vehicle_id,
        expected,
    ))
}

pub(crate) fn delta(current: Option<f64>, baseline: Option<f64>) -> BaselineDelta {
    let (Some(current), Some(baseline)) = (current, baseline) else {
        return BaselineDelta {
            current_value: current,
            baseline_value: baseline,
            absolute_delta: None,
            relative_delta_percent: None,
            comparison_state: BaselineComparisonState::Unavailable,
        };
    };
    let absolute = current - baseline;
    BaselineDelta {
        current_value: Some(current),
        baseline_value: Some(baseline),
        absolute_delta: Some(absolute),
        relative_delta_percent: (baseline != 0.0).then_some(absolute / baseline * 100.0),
        comparison_state: if absolute.abs() < f64::EPSILON {
            BaselineComparisonState::Equal
        } else if absolute > 0.0 {
            BaselineComparisonState::Above
        } else {
            BaselineComparisonState::Below
        },
    }
}

fn normalized_deltas(
    current: &NormalizedBaselineMetrics,
    baseline: &NormalizedBaselineMetrics,
) -> NormalizedBaselineDeltas {
    NormalizedBaselineDeltas {
        damage: delta(current.damage, baseline.damage),
        frags: delta(current.frags, baseline.frags),
        spots: delta(current.spots, baseline.spots),
        defense: delta(current.defense, baseline.defense),
        win: delta(current.win, baseline.win),
    }
}

fn vehicle_comparison(
    current: &[Battle],
    candidates: &[Battle],
    cutoff: i64,
    vehicle_id: i64,
    expected: Option<&LoadedExpectedSnapshot>,
) -> VehicleSessionBaselineComparison {
    let baseline = baseline_window(
        candidates,
        expected,
        cutoff,
        BaselineScope::Vehicle,
        Some(vehicle_id),
        BaselineWindowKind::Last100,
    );
    let current_wn8 = session_wn8_presentation(current, expected);
    let current_damage = numeric_metric(current, current.len(), |battle| battle.damage);
    let current_assist = numeric_metric(current, current.len(), |battle| battle.assist);
    let current_win_rate = outcome_rate(current, current.len());
    let current_survival = boolean_rate(current, current.len(), |battle| battle.survived);
    let newest = current
        .iter()
        .max_by_key(|battle| (battle.battle_time, &battle.arena_id));
    VehicleSessionBaselineComparison {
        vehicle_id,
        vehicle_key: newest.and_then(|battle| safe_identity_value(Some(&battle.vehicle_key))),
        tank_name: newest.and_then(|battle| safe_identity_value(battle.tank_name.as_deref())),
        session_battles: current.len(),
        session_eligible_battles: current_wn8.eligible_battles,
        wn8: delta(current_wn8.value, baseline.wn8.value),
        damage: delta(current_damage.value, baseline.average_damage.value),
        win_rate: delta(current_win_rate.value, baseline.win_rate.value),
        survival_rate: delta(current_survival.value, baseline.survival_rate.value),
        assist: delta(current_assist.value, baseline.average_assist.value),
        baseline,
    }
}

pub(crate) fn session_baseline_context(
    database: &Database,
    session_id: &str,
    expected: Option<&LoadedExpectedSnapshot>,
) -> Result<SessionBaselineContext, AppError> {
    let session = database.session(session_id)?;
    let session_battles = database.session_battles(session_id)?;
    let vehicle_ids = session_battles
        .iter()
        .filter(|battle| is_reference_battle(battle, expected))
        .filter_map(|battle| battle.wg_tank_id)
        .collect::<BTreeSet<_>>();
    let candidates = load_candidates(
        database,
        session.started_at,
        None,
        Some(session_id),
        &vehicle_ids,
        expected,
    )?;
    let global_baseline = baseline_window(
        &candidates,
        expected,
        session.started_at,
        BaselineScope::Player,
        None,
        BaselineWindowKind::Last100,
    );
    let current_wn8 = session_wn8_presentation(&session_battles, expected);
    let current_normalized = normalized_metrics(&session_battles, expected);
    let mut vehicle_baseline_battles = Vec::new();
    let mut vehicles = vehicle_ids
        .iter()
        .map(|vehicle_id| {
            let current = session_battles
                .iter()
                .filter(|battle| battle.wg_tank_id == Some(*vehicle_id))
                .cloned()
                .collect::<Vec<_>>();
            let historical = candidates
                .iter()
                .filter(|battle| battle.wg_tank_id == Some(*vehicle_id))
                .cloned()
                .collect::<Vec<_>>();
            vehicle_baseline_battles.extend(window_candidates(
                &historical,
                BaselineWindowKind::Last100.limit(),
                expected,
            ));
            vehicle_comparison(
                &current,
                &historical,
                session.started_at,
                *vehicle_id,
                expected,
            )
        })
        .collect::<Vec<_>>();
    vehicles.sort_by_key(|comparison| comparison.vehicle_id);
    let kind = match vehicle_ids.len() {
        0 => SessionBaselineKind::NoComparableBattles,
        1 => SessionBaselineKind::SingleVehicle,
        _ => SessionBaselineKind::MultiVehicle,
    };
    let mut comparison = SessionBaselineComparison {
        baseline_version: PLAYER_BASELINE_VERSION.to_owned(),
        session_id: session_id.to_owned(),
        cutoff: session.started_at,
        kind,
        session_battles: session_battles.len(),
        global_wn8: delta(current_wn8.value, global_baseline.wn8.value),
        global_normalized: normalized_deltas(&current_normalized, &global_baseline.normalized),
        global_baseline,
        vehicles,
        insights: unavailable_presentation(SessionInsightUnavailableReason::NoComparableBattles),
    };
    comparison.insights = derive_session_insights(&comparison);
    Ok(SessionBaselineContext {
        comparison,
        session_battles,
        vehicle_baseline_battles,
    })
}

pub(crate) fn session_baseline_comparison(
    database: &Database,
    session_id: &str,
    expected: Option<&LoadedExpectedSnapshot>,
) -> Result<SessionBaselineComparison, AppError> {
    Ok(session_baseline_context(database, session_id, expected)?.comparison)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        expected_values::validate_snapshot_bytes,
        models::{BattleOutcome, SourceKind, Wn8PresentationState},
    };
    use rusqlite::{Connection, OpenFlags};
    use serde_json::json;
    use sha2::{Digest, Sha256};
    use tempfile::tempdir;

    fn snapshot() -> LoadedExpectedSnapshot {
        let rows = (1..=500)
            .map(|id| {
                json!({
                    "IDNum": id,
                    "expDef": 0.5,
                    "expFrag": if id == 2 { 1.2 } else { 0.8 },
                    "expSpot": 1.1,
                    "expDamage": if id == 2 { 1500.0 } else { 900.0 },
                    "expWinRate": 49.5
                })
            })
            .collect::<Vec<_>>();
        validate_snapshot_bytes(
            &serde_json::to_vec(
                &json!({"header":{"source":"XVM","version":"2026-07-10"},"data":rows}),
            )
            .unwrap(),
            None,
        )
        .unwrap()
    }

    fn battle(id: &str, time: i64, vehicle_id: i64, damage: i64) -> Battle {
        Battle {
            arena_id: id.to_owned(),
            arena_unique_id: None,
            battle_time: time,
            battle_time_source: Some("metadata".to_owned()),
            vehicle_key: format!("vehicle-{vehicle_id}-{id}"),
            wg_tank_id: Some(vehicle_id),
            tank_name: Some(format!("Tank {vehicle_id}")),
            map_name: Some("Map".to_owned()),
            map_key: Some("01_map".to_owned()),
            battle_type: Some("random".to_owned()),
            gameplay_id: None,
            source_kind: SourceKind::Replay,
            data_quality: DataQuality::Full,
            parser_version: Some(2),
            feature_schema_version: Some(1),
            game_version: None,
            data_completeness: Some("results".to_owned()),
            replay_source: Some("replay_results".to_owned()),
            parser_error_code: None,
            outcome: if time % 2 == 0 {
                BattleOutcome::Victory
            } else {
                BattleOutcome::Defeat
            },
            battle_pace: Default::default(),
            player_team: Some(1),
            winner_team_raw: Some(if time % 2 == 0 { 1 } else { 2 }),
            damage: Some(damage),
            assist: Some(200),
            assist_spotting: Some(100),
            assist_tracking: Some(100),
            assist_stun: Some(0),
            blocked: None,
            damage_received: None,
            frags: Some(1),
            spots: Some(1),
            shots: None,
            hits: None,
            direct_enemy_hits: None,
            direct_team_hits: None,
            penetrations: None,
            piercing_enemy_hits: None,
            explosion_hits: None,
            defense_points: Some(1),
            moving_avg_damage: None,
            damage_rating: None,
            survived: Some(time % 3 == 0),
            xp: Some(900),
            original_xp: Some(900),
            duration_seconds: None,
            wn8: None,
            wn8_estimated: false,
            wnx: None,
            session_id: None,
        }
    }

    fn database_with_history(count: usize) -> (tempfile::TempDir, Database) {
        let temp = tempdir().unwrap();
        let database = Database::initialize(temp.path().join("baseline.sqlite3")).unwrap();
        for index in 1..=count {
            let vehicle_id = if index % 2 == 0 { 2 } else { 1 };
            let mut value = battle(
                &format!("history-{index:03}"),
                index as i64,
                vehicle_id,
                800 + index as i64 * 10,
            );
            database.insert_battle(&mut value, false).unwrap();
        }
        (temp, database)
    }

    fn logical_digest(path: &std::path::Path) -> String {
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .unwrap();
        connection.execute_batch("PRAGMA query_only=ON").unwrap();
        let mut digest = Sha256::new();
        for query in [
            "SELECT arena_id||'|'||battle_time||'|'||COALESCE(session_id,'')||'|'||data_quality FROM battles ORDER BY arena_id",
            "SELECT id||'|'||started_at||'|'||status||'|'||COALESCE(last_battle_at,'') FROM sessions ORDER BY id",
            "SELECT key||'|'||value FROM settings ORDER BY key",
            "SELECT source_path_key||'|'||content_fingerprint FROM replay_files ORDER BY source_path_key",
        ] {
            let mut statement = connection.prepare(query).unwrap();
            for row in statement
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
            {
                digest.update(row.unwrap().as_bytes());
                digest.update(b"\n");
            }
        }
        format!("{:x}", digest.finalize())
    }

    #[test]
    fn confidence_thresholds_are_central_and_exact() {
        for (count, expected) in [
            (0, BaselineConfidence::Insufficient),
            (9, BaselineConfidence::Insufficient),
            (10, BaselineConfidence::Preliminary),
            (29, BaselineConfidence::Preliminary),
            (30, BaselineConfidence::Useful),
            (49, BaselineConfidence::Useful),
            (50, BaselineConfidence::Reliable),
            (99, BaselineConfidence::Reliable),
            (100, BaselineConfidence::Stable),
        ] {
            assert_eq!(confidence(count), expected);
        }
    }

    #[test]
    fn windows_are_bounded_newest_first_stable_and_order_independent() {
        let expected = snapshot();
        let candidates = (1..=120)
            .map(|index| battle(&format!("id-{index:03}"), index, 1, index))
            .collect::<Vec<_>>();
        let results = windows(
            &candidates,
            Some(&expected),
            1_000,
            BaselineScope::Player,
            None,
        );
        assert_eq!(results[0].eligible_battles, 10);
        assert_eq!(results[1].eligible_battles, 30);
        assert_eq!(results[2].eligible_battles, 100);
        assert_eq!(results[0].first_battle_at, Some(111));
        assert_eq!(results[0].last_battle_at, Some(120));
        assert_eq!(results[0].average_damage.value, Some(115.5));
        let mut reversed = candidates.clone();
        reversed.reverse();
        assert_eq!(
            baseline_window(
                &candidates,
                Some(&expected),
                1_000,
                BaselineScope::Player,
                None,
                BaselineWindowKind::Last100,
            ),
            baseline_window(
                &reversed,
                Some(&expected),
                1_000,
                BaselineScope::Player,
                None,
                BaselineWindowKind::Last100,
            )
        );
        let tied = [battle("a", 500, 1, 100), battle("b", 500, 1, 200)];
        let tied_result = baseline_window(
            &tied,
            Some(&expected),
            1_000,
            BaselineScope::Player,
            None,
            BaselineWindowKind::Last10,
        );
        assert_eq!(tied_result.average_damage.value, Some(150.0));
        assert_eq!(
            window_candidates(&tied, 1, Some(&expected))[0].arena_id,
            "b"
        );
    }

    #[test]
    fn global_baseline_uses_wn8_totals_normalized_ratios_and_partial_coverage() {
        let (_temp, database) = database_with_history(10);
        let mut partial = battle("partial", 11, 1, 99_999);
        partial.data_quality = DataQuality::Partial;
        partial.feature_schema_version = None;
        partial.damage = None;
        database.insert_battle(&mut partial, false).unwrap();
        let expected = snapshot();
        let result = player_baseline(&database, 100, None, Some(&expected)).unwrap();
        let last10 = &result.windows[0];
        assert_eq!(last10.eligible_battles, 10);
        assert_eq!(last10.candidate_battles, 11);
        assert_eq!(last10.coverage_ratio, 10.0 / 11.0);
        let candidates = database
            .baseline_candidate_rows(100, None, None, None, 20)
            .unwrap();
        let engine = calculate_wn8(&candidates, &expected);
        let Wn8Calculation::Available(engine) = engine else {
            panic!("expected an aggregate WN8 result")
        };
        assert_eq!(last10.wn8.value, Some(engine.value));
        assert_eq!(
            last10.normalized.damage,
            Some(engine.actual_totals.damage / engine.expected_totals.damage)
        );
        let per_battle_mean = candidates
            .iter()
            .filter_map(|battle| match calculate_battle_wn8(battle, &expected) {
                Wn8Calculation::Available(result) => Some(result.value),
                Wn8Calculation::Unavailable(_) => None,
            })
            .sum::<f64>()
            / 10.0;
        assert_ne!(last10.wn8.value.unwrap(), per_battle_mean);
    }

    #[test]
    fn missing_snapshot_and_fields_preserve_available_metrics_without_zeroes() {
        let (_temp, database) = database_with_history(12);
        let result = player_baseline(&database, 100, None, None).unwrap();
        let window = &result.windows[0];
        assert_eq!(window.wn8.state, Wn8PresentationState::Unavailable);
        assert_eq!(window.eligible_battles, 0);
        assert!(window.average_damage.value.is_some());
        assert!(window.win_rate.value.is_some());
        let mut candidates = database
            .baseline_candidate_rows(100, None, None, None, 20)
            .unwrap();
        for battle in &mut candidates {
            battle.assist = None;
        }
        let missing = baseline_window(
            &candidates,
            None,
            100,
            BaselineScope::Player,
            None,
            BaselineWindowKind::Last10,
        );
        assert_eq!(missing.average_assist.value, None);
        assert_eq!(missing.average_assist.eligible_battles, 0);
    }

    #[test]
    fn baseline_win_rate_counts_draws_and_excludes_unknown_outcomes() {
        let mut victory = battle("victory", 1, 1, 1_000);
        victory.outcome = BattleOutcome::Victory;
        let mut draw = battle("draw", 2, 1, 1_000);
        draw.outcome = BattleOutcome::Draw;
        let mut defeat = battle("defeat", 3, 1, 1_000);
        defeat.outcome = BattleOutcome::Defeat;
        let mut unknown = battle("unknown", 4, 1, 1_000);
        unknown.outcome = BattleOutcome::Unknown;

        let result = outcome_rate(&[victory, draw, defeat, unknown], 10);
        assert!((result.value.unwrap() - 100.0 / 3.0).abs() < 1e-12);
        assert_eq!(result.eligible_battles, 3);
        assert_eq!(result.candidate_battles, 4);
    }

    #[test]
    fn point_in_time_baseline_keeps_draw_before_cutoff_and_excludes_future_results() {
        let directory = tempdir().unwrap();
        let database = Database::initialize(directory.path().join("draw-cutoff.db")).unwrap();
        for (id, time, outcome) in [
            ("old-victory", 10, BattleOutcome::Victory),
            ("old-draw", 20, BattleOutcome::Draw),
            ("future-draw", 200, BattleOutcome::Draw),
        ] {
            let mut value = battle(id, time, 1, 1_000);
            value.outcome = outcome;
            database.insert_battle(&mut value, false).unwrap();
        }

        let result = player_baseline(&database, 100, None, None).unwrap();
        let last10 = &result.windows[0];
        assert_eq!(last10.win_rate.value, Some(50.0));
        assert_eq!(last10.win_rate.eligible_battles, 2);
        assert_eq!(last10.candidate_battles, 2);
        assert_eq!(last10.cutoff, 100);
    }

    #[test]
    fn vehicle_baseline_uses_only_id_and_keeps_latest_safe_name() {
        let (_temp, database) = database_with_history(40);
        let expected = snapshot();
        let result = vehicle_baseline(&database, 1, 100, None, Some(&expected)).unwrap();
        assert_eq!(result.vehicle_id, 1);
        assert!(
            result
                .windows
                .iter()
                .all(|window| window.vehicle_id == Some(1))
        );
        assert_eq!(result.windows[1].eligible_battles, 20);
        assert_eq!(result.windows[1].average_damage.eligible_battles, 20);
        assert_eq!(result.baseline_version, PLAYER_BASELINE_VERSION);
        assert_eq!(result.windows[0].formula_version, WN8_FORMULA_VERSION);
        assert_eq!(
            result.windows[0].snapshot_source_version.as_deref(),
            Some("2026-07-10")
        );
    }

    #[test]
    fn session_comparison_is_point_in_time_excludes_self_and_returns_mixed_breakdown() {
        let (temp, database) = database_with_history(120);
        let expected = snapshot();
        let mut first = battle("session-one", 1_000, 1, 2_000);
        database.insert_battle(&mut first, true).unwrap();
        let session_id = first.session_id.clone().unwrap();
        let mut second = battle("session-two", 1_001, 2, 3_000);
        database.insert_battle(&mut second, true).unwrap();
        let before_context =
            session_baseline_context(&database, &session_id, Some(&expected)).unwrap();
        let before_future = before_context.comparison.clone();
        assert_eq!(before_future.cutoff, 1_000);
        assert_eq!(before_future.kind, SessionBaselineKind::MultiVehicle);
        assert_eq!(before_future.vehicles.len(), 2);
        assert_eq!(before_future.global_baseline.eligible_battles, 100);
        assert!(
            before_future
                .vehicles
                .iter()
                .all(|vehicle| vehicle.session_battles == 1)
        );
        let digest_before = logical_digest(&temp.path().join("baseline.sqlite3"));
        let _ = player_baseline(&database, 1_000, Some(&session_id), Some(&expected)).unwrap();
        let _ = vehicle_baseline(&database, 1, 1_000, Some(&session_id), Some(&expected)).unwrap();
        let _ = session_baseline_comparison(&database, &session_id, Some(&expected)).unwrap();
        assert_eq!(
            digest_before,
            logical_digest(&temp.path().join("baseline.sqlite3"))
        );
        let mut future = battle("future", 2_000, 1, 99_999);
        database.insert_battle(&mut future, false).unwrap();
        let after_context =
            session_baseline_context(&database, &session_id, Some(&expected)).unwrap();
        let after_future = after_context.comparison.clone();
        assert_eq!(before_future, after_future);
        assert_eq!(
            before_context.vehicle_baseline_battles,
            after_context.vehicle_baseline_battles
        );
        assert!(
            after_future
                .global_baseline
                .first_battle_at
                .is_none_or(|time| time < 1_000)
        );
    }

    #[test]
    fn session_context_keeps_the_full_accepted_window_for_per_metric_coverage() {
        let temp = tempdir().unwrap();
        let database = Database::initialize(temp.path().join("context.sqlite3")).unwrap();
        for index in 1..=100 {
            let mut value = battle(&format!("eligible-{index:03}"), index, 1, 1_000);
            database.insert_battle(&mut value, false).unwrap();
        }
        for index in 101..=200 {
            let mut value = battle(&format!("missing-{index:03}"), index, 1, 1_000);
            value.damage = None;
            database.insert_battle(&mut value, false).unwrap();
        }
        let mut current = battle("session-one", 1_000, 1, 100);
        database.insert_battle(&mut current, true).unwrap();
        let session_id = current.session_id.clone().unwrap();
        for index in 1..3 {
            let mut next = battle(&format!("session-{}", index + 1), 1_000 + index, 1, 100);
            database.insert_battle(&mut next, true).unwrap();
        }

        let context = session_baseline_context(&database, &session_id, Some(&snapshot())).unwrap();
        let vehicle = &context.comparison.vehicles[0];
        assert_eq!(vehicle.baseline.average_damage.value, Some(1_000.0));
        assert_eq!(vehicle.baseline.average_damage.eligible_battles, 100);
        assert_eq!(vehicle.baseline.candidate_battles, 200);
        assert_eq!(context.vehicle_baseline_battles.len(), 200);
        assert_eq!(
            context
                .vehicle_baseline_battles
                .iter()
                .filter(|battle| battle.damage.is_some())
                .count(),
            100
        );
        assert!(
            context
                .vehicle_baseline_battles
                .iter()
                .all(|battle| battle.battle_time < context.comparison.cutoff)
        );
    }

    #[test]
    fn single_vehicle_session_uses_that_vehicle_and_deltas_are_neutral_math() {
        let (_temp, database) = database_with_history(40);
        let expected = snapshot();
        let mut current = battle("single-session", 1_000, 1, 2_000);
        database.insert_battle(&mut current, true).unwrap();
        let comparison = session_baseline_comparison(
            &database,
            current.session_id.as_deref().unwrap(),
            Some(&expected),
        )
        .unwrap();
        assert_eq!(comparison.kind, SessionBaselineKind::SingleVehicle);
        assert_eq!(comparison.vehicles.len(), 1);
        assert_eq!(comparison.vehicles[0].vehicle_id, 1);
        let percent = delta(Some(120.0), Some(100.0));
        assert_eq!(percent.absolute_delta, Some(20.0));
        assert_eq!(percent.relative_delta_percent, Some(20.0));
        assert_eq!(percent.comparison_state, BaselineComparisonState::Above);
        let points = delta(Some(60.0), Some(50.0));
        assert_eq!(points.absolute_delta, Some(10.0));
        let zero = delta(Some(1.0), Some(0.0));
        assert_eq!(zero.relative_delta_percent, None);
        assert_eq!(
            delta(None, Some(1.0)).comparison_state,
            BaselineComparisonState::Unavailable
        );
    }
}
