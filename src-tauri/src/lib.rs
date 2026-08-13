mod advanced;
mod analysis;
pub mod attempts_conversion;
pub mod attempts_conversion_api;
mod baseline;
mod battle_pace;
mod bigworld_packed;
mod challenges;
mod compact_descriptor;
mod diagnostics;
pub mod error;
pub mod expected_values;
mod history;
mod local_tracker;
pub mod models;
mod performance_trends;
mod profile;
pub mod ratings;
mod session_insights;
pub mod storage;
mod team_relative;
mod team_relative_results;
mod tomato;
mod vehicle_catalog_probe;
mod vehicle_class_catalog;

const _: fn(
    &storage::Database,
    &str,
) -> Result<
    team_relative_results::TeamRelativeResultsReport,
    team_relative_results::TeamRelativeResultsError,
> = team_relative_results::team_relative_session_report;
const _: fn(
    &storage::Database,
    usize,
) -> Result<
    team_relative_results::TeamRelativeResultsReport,
    team_relative_results::TeamRelativeResultsError,
> = team_relative_results::team_relative_recent_report;

use chrono::Utc;
use serde_json::{Value, json};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap},
    fs,
    future::Future,
    path::PathBuf,
    sync::{
        Arc, RwLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tauri::{
    Manager, State, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use uuid::Uuid;

use analysis::{battle_feedback, session_feedback};
use attempts_conversion::analyze_with_catalog;
use attempts_conversion_api::{
    AttemptsConversionReportDto, AttemptsConversionScopeDto, report_to_dto,
};
use baseline::{
    player_baseline, session_baseline_comparison, session_baseline_context, vehicle_baseline,
};
use battle_pace::summarize_battle_pace;
use challenges::{build_vehicle_inputs, generate_suggestions};
use diagnostics::build_report;
use error::{AppError, CommandError, CommandResult};
use expected_values::{
    ExpectedUpdateErrorCode, ExpectedUpdateMode, ExpectedUpdateOutcome, ExpectedValuesError,
    LoadedExpectedSnapshot, load_current_or_previous_snapshot, load_expected_update_state,
    update_expected_values,
};
use history::{battle_history_page, vehicle_history_overview, vehicle_history_report};
use local_tracker::LocalTracker;
use models::{
    AdvancedStatus, ApiStatus, AppSnapshot, Battle, BattleHistoryFilter, BattleHistoryPage,
    BattleView, BattleWn8Presentation, ChallengeHistoryPage, ChallengePresentation,
    ChallengeSuggestionResponse, ExpectedValuesAvailability, ExpectedValuesRefreshResult,
    ExpectedValuesStatus, ExpectedValuesUpdateOutcome, HistoricalSessionWn8Presentation,
    LocalImportResult, PerformanceTrendRange, PerformanceTrendReport, PlayerBaselinePresentation,
    ProfileConfig, Session, SessionBaselineComparison, SessionSummary, SessionWn8Presentation,
    SourceStatus, SyncResult, VehicleBaselinePresentation, VehicleClassCatalogRefreshResult,
    VehicleClassCatalogStatus, VehicleClassResolutionState, VehicleHistoryOverview,
    VehicleHistoryReport, Wn8Calculation, Wn8ExclusionCounts, Wn8Presentation,
    Wn8PresentationState, Wn8UnavailableReason,
};
use performance_trends::performance_trends;
use profile::parse_profile_url;
use ratings::{WN8_FORMULA_VERSION, calculate_battle_wn8, calculate_wn8};
use storage::{Database, metrics};
use tomato::{
    TomatoClient, delete_api_key, has_api_key, is_random_battle, load_api_key, normalize_battle,
    store_api_key as persist_api_key,
};
use vehicle_class_catalog::{
    VehicleClassCatalogRuntime, resolution_counts, unavailable_resolution,
};

#[derive(Debug)]
struct AppState {
    database: Database,
    tomato: TomatoClient,
    tracker: LocalTracker,
    ratings_lock: tokio::sync::Mutex<()>,
    expected_values: ExpectedValuesRuntime,
    vehicle_classes: VehicleClassCatalogRuntime,
    challenge_last_error_code: Arc<RwLock<Option<String>>>,
    startup_error_code: Option<String>,
}

#[derive(Debug)]
struct ExpectedValuesRuntimeData {
    snapshot: Option<LoadedExpectedSnapshot>,
    last_attempt_at: Option<i64>,
    last_success_at: Option<i64>,
    last_error_code: Option<String>,
}

#[derive(Debug, Clone)]
struct ExpectedValuesRuntime {
    cache_root: PathBuf,
    data: Arc<RwLock<ExpectedValuesRuntimeData>>,
    active_updates: Arc<AtomicUsize>,
}

impl ExpectedValuesRuntime {
    fn load(cache_root: PathBuf) -> Self {
        let snapshot = load_current_or_previous_snapshot(&cache_root)
            .ok()
            .flatten();
        let update_state = load_expected_update_state(&cache_root).unwrap_or_default();
        Self {
            cache_root,
            data: Arc::new(RwLock::new(ExpectedValuesRuntimeData {
                snapshot,
                last_attempt_at: update_state.last_attempt_at,
                last_success_at: update_state.last_success_at,
                last_error_code: update_state.last_error_code.map(expected_error_code),
            })),
            active_updates: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn begin_update(&self) -> ExpectedValuesProgressGuard {
        self.active_updates.fetch_add(1, Ordering::SeqCst);
        ExpectedValuesProgressGuard {
            runtime: self.clone(),
            active: true,
        }
    }

    fn reload_after(&self, outcome: ExpectedUpdateOutcome) {
        let refreshed_snapshot = matches!(
            outcome,
            ExpectedUpdateOutcome::Activated | ExpectedUpdateOutcome::Unchanged
        )
        .then(|| {
            load_current_or_previous_snapshot(&self.cache_root)
                .ok()
                .flatten()
        })
        .flatten();
        let refreshed_state = load_expected_update_state(&self.cache_root).ok();
        let mut data = self
            .data
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(snapshot) = refreshed_snapshot {
            data.snapshot = Some(snapshot);
        }
        if let Some(state) = refreshed_state {
            data.last_attempt_at = state.last_attempt_at;
            data.last_success_at = state.last_success_at;
            data.last_error_code = state.last_error_code.map(expected_error_code);
        }
    }

    fn reload_state_only(&self) {
        if let Ok(state) = load_expected_update_state(&self.cache_root) {
            let mut data = self
                .data
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            data.last_attempt_at = state.last_attempt_at;
            data.last_success_at = state.last_success_at;
            data.last_error_code = state.last_error_code.map(expected_error_code);
        }
    }

    fn snapshot_and_status(&self) -> (Option<LoadedExpectedSnapshot>, ExpectedValuesStatus) {
        let updating = self.active_updates.load(Ordering::SeqCst) > 0;
        let data = self
            .data
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let availability = if updating {
            ExpectedValuesAvailability::Updating
        } else if data.snapshot.is_some() {
            ExpectedValuesAvailability::Available
        } else {
            ExpectedValuesAvailability::Unavailable
        };
        let manifest = data.snapshot.as_ref().map(|snapshot| &snapshot.manifest);
        let status = ExpectedValuesStatus {
            availability,
            source: manifest.map(|_| "xvm_wargaming".to_owned()),
            source_version: manifest.map(|manifest| manifest.source_version.clone()),
            sha256: manifest.map(|manifest| manifest.sha256.clone()),
            downloaded_at: manifest.map(|manifest| manifest.downloaded_at),
            vehicle_count: manifest.map(|manifest| manifest.vehicle_count),
            last_attempt_at: data.last_attempt_at,
            last_success_at: data.last_success_at,
            last_error_code: data.last_error_code.clone(),
            update_in_progress: updating,
        };
        (data.snapshot.clone(), status)
    }

    fn status(&self) -> ExpectedValuesStatus {
        self.snapshot_and_status().1
    }
}

struct ExpectedValuesProgressGuard {
    runtime: ExpectedValuesRuntime,
    active: bool,
}

impl Drop for ExpectedValuesProgressGuard {
    fn drop(&mut self) {
        if self.active {
            self.runtime.active_updates.fetch_sub(1, Ordering::SeqCst);
            self.active = false;
        }
    }
}

fn expected_error_code(code: ExpectedUpdateErrorCode) -> String {
    match code {
        ExpectedUpdateErrorCode::Offline => "offline",
        ExpectedUpdateErrorCode::HttpStatus => "http_status",
        ExpectedUpdateErrorCode::TooLarge => "too_large",
        ExpectedUpdateErrorCode::InvalidDataset => "invalid_dataset",
    }
    .to_owned()
}

fn expected_outcome(outcome: ExpectedUpdateOutcome) -> ExpectedValuesUpdateOutcome {
    match outcome {
        ExpectedUpdateOutcome::NotDue => ExpectedValuesUpdateOutcome::NotDue,
        ExpectedUpdateOutcome::Unchanged => ExpectedValuesUpdateOutcome::Unchanged,
        ExpectedUpdateOutcome::Activated => ExpectedValuesUpdateOutcome::Activated,
        ExpectedUpdateOutcome::OfflineUsingCurrent => {
            ExpectedValuesUpdateOutcome::OfflineUsingCurrent
        }
        ExpectedUpdateOutcome::RejectedUsingCurrent => {
            ExpectedValuesUpdateOutcome::RejectedUsingCurrent
        }
        ExpectedUpdateOutcome::Unavailable => ExpectedValuesUpdateOutcome::Unavailable,
        ExpectedUpdateOutcome::Busy => ExpectedValuesUpdateOutcome::Busy,
    }
}

async fn run_expected_values_update_with<F, Fut>(
    runtime: &ExpectedValuesRuntime,
    mode: ExpectedUpdateMode,
    updater: F,
) -> Result<ExpectedValuesRefreshResult, ExpectedValuesError>
where
    F: FnOnce(PathBuf, ExpectedUpdateMode) -> Fut,
    Fut: Future<Output = Result<ExpectedUpdateOutcome, ExpectedValuesError>>,
{
    let progress = runtime.begin_update();
    let result = updater(runtime.cache_root.clone(), mode).await;
    match result {
        Ok(outcome) => runtime.reload_after(outcome),
        Err(_) => runtime.reload_state_only(),
    }
    drop(progress);
    result.map(|outcome| ExpectedValuesRefreshResult {
        outcome: expected_outcome(outcome),
        status: runtime.status(),
    })
}

async fn run_expected_values_update(
    runtime: &ExpectedValuesRuntime,
    mode: ExpectedUpdateMode,
) -> Result<ExpectedValuesRefreshResult, ExpectedValuesError> {
    run_expected_values_update_with(runtime, mode, |cache_root, update_mode| async move {
        update_expected_values(&cache_root, update_mode).await
    })
    .await
}

fn view(db: &Database, b: Battle) -> Result<BattleView, AppError> {
    let baseline = db.baseline_for_battle(&b)?;
    Ok(BattleView {
        feedback: battle_feedback(&b, &baseline),
        battle: b,
    })
}
fn summary(
    db: &Database,
    s: Session,
    expected: Option<&LoadedExpectedSnapshot>,
) -> Result<SessionSummary, AppError> {
    let b = db.session_battles(&s.id)?;
    let m = metrics(&b);
    let h = db.historical_battles_excluding_session(&s.id, 200)?;
    let hm = (!h.is_empty()).then(|| metrics(&h));
    let battle_wn8 = b
        .iter()
        .map(|battle| battle_wn8_presentation(battle, expected))
        .collect();
    let battles = b
        .iter()
        .cloned()
        .map(|battle| BattleView {
            battle,
            feedback: Vec::new(),
        })
        .collect();
    Ok(SessionSummary {
        session: s,
        feedback: session_feedback(&m, hm.as_ref()),
        metrics: m,
        wn8: session_wn8_presentation(&b, expected),
        battles,
        battle_wn8,
        battle_pace: summarize_battle_pace(
            b.iter().map(|battle| battle.battle_pace.context.as_ref()),
        ),
    })
}

fn battle_unavailable_reason(exclusions: &Wn8ExclusionCounts) -> Wn8UnavailableReason {
    if exclusions.partial_or_incomplete > 0 {
        Wn8UnavailableReason::PartialOrIncomplete
    } else if exclusions.unsupported_feature_schema > 0 {
        Wn8UnavailableReason::UnsupportedFeatureSchema
    } else if exclusions.vehicle_id_conflict > 0 {
        Wn8UnavailableReason::VehicleIdConflict
    } else if exclusions.missing_vehicle_id > 0 {
        Wn8UnavailableReason::MissingVehicleId
    } else if exclusions.vehicle_not_in_expected_values > 0 {
        Wn8UnavailableReason::VehicleNotInExpectedValues
    } else if exclusions.missing_damage > 0 {
        Wn8UnavailableReason::MissingDamage
    } else if exclusions.missing_frags > 0 {
        Wn8UnavailableReason::MissingFrags
    } else if exclusions.missing_spots > 0 {
        Wn8UnavailableReason::MissingSpots
    } else if exclusions.missing_defense > 0 {
        Wn8UnavailableReason::MissingDefense
    } else if exclusions.missing_result > 0 {
        Wn8UnavailableReason::MissingResult
    } else {
        Wn8UnavailableReason::InvalidNumericInput
    }
}

pub(crate) fn session_wn8_presentation(
    battles: &[Battle],
    expected: Option<&LoadedExpectedSnapshot>,
) -> SessionWn8Presentation {
    let Some(expected) = expected else {
        return SessionWn8Presentation {
            state: Wn8PresentationState::Unavailable,
            value: None,
            eligible_battles: 0,
            total_battles: battles.len(),
            coverage_ratio: 0.0,
            exclusions: Wn8ExclusionCounts::default(),
            formula_version: WN8_FORMULA_VERSION.to_owned(),
            snapshot_source_version: None,
            snapshot_sha256: None,
            unavailable_reason: Some(Wn8UnavailableReason::ExpectedValuesUnavailable),
        };
    };
    match calculate_wn8(battles, expected) {
        Wn8Calculation::Available(result) => SessionWn8Presentation {
            state: Wn8PresentationState::Available,
            value: Some(result.value),
            eligible_battles: result.eligible_battles,
            total_battles: result.total_battles,
            coverage_ratio: result.coverage_ratio,
            exclusions: result.exclusions,
            formula_version: result.formula_version,
            snapshot_source_version: Some(result.snapshot_source_version),
            snapshot_sha256: Some(result.snapshot_sha256),
            unavailable_reason: None,
        },
        Wn8Calculation::Unavailable(result) => SessionWn8Presentation {
            state: Wn8PresentationState::Unavailable,
            value: None,
            eligible_battles: result.eligible_battles,
            total_battles: result.total_battles,
            coverage_ratio: result.coverage_ratio,
            exclusions: result.exclusions,
            formula_version: result.formula_version,
            snapshot_source_version: Some(result.snapshot_source_version),
            snapshot_sha256: Some(result.snapshot_sha256),
            unavailable_reason: Some(Wn8UnavailableReason::NoEligibleBattles),
        },
    }
}

pub(crate) fn battle_wn8_presentation(
    battle: &Battle,
    expected: Option<&LoadedExpectedSnapshot>,
) -> BattleWn8Presentation {
    let Some(expected) = expected else {
        return BattleWn8Presentation {
            battle_id: battle.arena_id.clone(),
            state: Wn8PresentationState::Unavailable,
            value: None,
            exclusion_reason: Some(Wn8UnavailableReason::ExpectedValuesUnavailable),
            formula_version: WN8_FORMULA_VERSION.to_owned(),
            snapshot_source_version: None,
        };
    };
    match calculate_battle_wn8(battle, expected) {
        Wn8Calculation::Available(result) => BattleWn8Presentation {
            battle_id: battle.arena_id.clone(),
            state: Wn8PresentationState::Available,
            value: Some(result.value),
            exclusion_reason: None,
            formula_version: result.formula_version,
            snapshot_source_version: Some(result.snapshot_source_version),
        },
        Wn8Calculation::Unavailable(result) => BattleWn8Presentation {
            battle_id: battle.arena_id.clone(),
            state: Wn8PresentationState::Unavailable,
            value: None,
            exclusion_reason: Some(battle_unavailable_reason(&result.exclusions)),
            formula_version: result.formula_version,
            snapshot_source_version: Some(result.snapshot_source_version),
        },
    }
}

fn wn8_presentation(
    active_battles: Option<&[Battle]>,
    recent_battles: &[Battle],
    recent_sessions: &[Session],
    historical_battles: Vec<Battle>,
    expected: Option<&LoadedExpectedSnapshot>,
    expected_status: ExpectedValuesStatus,
) -> Wn8Presentation {
    let mut grouped = HashMap::<String, Vec<Battle>>::new();
    for battle in historical_battles {
        if let Some(session_id) = &battle.session_id {
            grouped.entry(session_id.clone()).or_default().push(battle);
        }
    }
    Wn8Presentation {
        session: active_battles.map(|battles| session_wn8_presentation(battles, expected)),
        battles: recent_battles
            .iter()
            .map(|battle| battle_wn8_presentation(battle, expected))
            .collect(),
        historical_sessions: recent_sessions
            .iter()
            .map(|session| HistoricalSessionWn8Presentation {
                session_id: session.id.clone(),
                wn8: session_wn8_presentation(
                    grouped.get(&session.id).map(Vec::as_slice).unwrap_or(&[]),
                    expected,
                ),
            })
            .collect(),
        expected_values: expected_status,
    }
}

fn snapshot(state: &AppState) -> Result<AppSnapshot, AppError> {
    if state.startup_error_code.is_some() {
        return Err(AppError::DatabaseIntegrity);
    }
    // Clone the immutable dataset under a short read lock. No runtime lock is held while SQLite
    // is queried or WN8 is calculated.
    let (expected_snapshot, expected_status) = state.expected_values.snapshot_and_status();
    let profile = state.database.profile()?;
    let configured = state.tracker.status().configured;
    let xvm_enabled = state.database.get_setting("xvm_enabled")?.as_deref() == Some("1");
    let active_session = state.database.active_session()?;
    let active_battles = active_session
        .as_ref()
        .map(|session| state.database.session_battles(&session.id))
        .transpose()?;
    let recent_battles = active_battles.clone().unwrap_or_default();
    let recent_sessions = state.database.recent_sessions(30)?;
    let historical_battles = state.database.battles_for_sessions(
        &recent_sessions
            .iter()
            .map(|session| session.id.clone())
            .collect::<Vec<_>>(),
    )?;
    let wn8_presentation = wn8_presentation(
        active_battles.as_deref(),
        &recent_battles,
        &recent_sessions,
        historical_battles,
        expected_snapshot.as_ref(),
        expected_status,
    );
    Ok(AppSnapshot {
        configured,
        onboarding_complete: state
            .database
            .get_setting("onboarding_complete")?
            .as_deref()
            == Some("1"),
        inactivity_minutes: state.database.inactivity_minutes()?,
        has_api_key: profile.as_ref().is_some_and(|p| has_api_key(p.account_id)),
        profile,
        source_status: state.tracker.status(),
        advanced_status: AdvancedStatus {
            has_wg_application_id: advanced::has(),
            xvm_enabled,
            xvm_last_updated_at: state
                .database
                .get_setting("xvm_updated_at")?
                .and_then(|value| value.parse().ok()),
        },
        active_session,
        recent_battles: recent_battles
            .into_iter()
            .map(|b| view(&state.database, b))
            .collect::<Result<_, _>>()?,
        recent_sessions,
        wn8_presentation,
        active_challenge: state.database.active_challenge()?,
        latest_finished_challenge: state.database.latest_finished_challenge()?,
    })
}

#[tauri::command]
fn get_snapshot(state: State<'_, AppState>) -> CommandResult<AppSnapshot> {
    snapshot(&state).map_err(Into::into)
}

#[tauri::command]
fn get_expected_values_status(state: State<'_, AppState>) -> ExpectedValuesStatus {
    state.expected_values.status()
}

fn vehicle_class_catalog_status(state: &AppState) -> Result<VehicleClassCatalogStatus, AppError> {
    let snapshot = state.vehicle_classes.snapshot();
    let vehicles = state.database.distinct_vehicle_class_inputs()?;
    let (unresolved, conflicts) = resolution_counts(snapshot.as_ref(), &vehicles);
    Ok(state.vehicle_classes.status(unresolved, conflicts))
}

#[tauri::command]
fn get_vehicle_class_catalog_status(
    state: State<'_, AppState>,
) -> CommandResult<VehicleClassCatalogStatus> {
    vehicle_class_catalog_status(&state).map_err(Into::into)
}

#[tauri::command]
async fn refresh_vehicle_class_catalog(
    state: State<'_, AppState>,
) -> CommandResult<VehicleClassCatalogRefreshResult> {
    let runtime = state.vehicle_classes.clone();
    let game_root = state.tracker.configured_root();
    let outcome =
        tauri::async_runtime::spawn_blocking(move || runtime.refresh(game_root.as_deref()))
            .await
            .map_err(|_| CommandError {
                code: "vehicle_class_catalog_refresh_failed",
                message: "The local vehicle class catalog could not be refreshed safely."
                    .to_owned(),
            })?
            .map_err(|_| CommandError {
                code: "vehicle_class_catalog_refresh_failed",
                message: "The local vehicle class catalog could not be refreshed safely."
                    .to_owned(),
            })?;
    Ok(VehicleClassCatalogRefreshResult {
        outcome,
        status: vehicle_class_catalog_status(&state).map_err(CommandError::from)?,
    })
}

#[tauri::command]
async fn refresh_expected_values(
    state: State<'_, AppState>,
) -> CommandResult<ExpectedValuesRefreshResult> {
    run_expected_values_update(&state.expected_values, ExpectedUpdateMode::ManualForce)
        .await
        .map_err(|_| CommandError {
            code: "expected_values_update_failed",
            message: "Expected values update failed safely; the previous snapshot is unchanged."
                .to_owned(),
        })
}

#[tauri::command]
fn detect_wot_installations() -> Vec<String> {
    LocalTracker::detect_installations()
}
#[tauri::command]
fn configure_local_source(
    game_root: String,
    language: String,
    state: State<'_, AppState>,
) -> CommandResult<SourceStatus> {
    state
        .database
        .update_preferences(&language, 60)
        .map_err(CommandError::from)?;
    let status = state
        .tracker
        .configure(&game_root)
        .map_err(CommandError::from)?;
    let runtime = state.vehicle_classes.clone();
    let configured_root = state.tracker.configured_root();
    tauri::async_runtime::spawn_blocking(move || {
        let _ = runtime.refresh(configured_root.as_deref());
    });
    Ok(status)
}
#[tauri::command]
fn local_source_status(state: State<'_, AppState>) -> SourceStatus {
    state.tracker.status()
}
#[tauri::command]
fn pause_tracker(state: State<'_, AppState>) -> SourceStatus {
    state.tracker.pause()
}
#[tauri::command]
fn resume_tracker(state: State<'_, AppState>) -> SourceStatus {
    state.tracker.resume()
}
#[tauri::command]
fn import_local_history(state: State<'_, AppState>) -> CommandResult<LocalImportResult> {
    state.tracker.import_history().map_err(Into::into)
}

#[tauri::command]
fn store_wg_application_id(application_id: String) -> CommandResult<()> {
    advanced::store(&application_id).map_err(Into::into)
}

#[tauri::command]
fn remove_wg_application_id() -> CommandResult<()> {
    advanced::remove().map_err(Into::into)
}

#[tauri::command]
async fn set_xvm_enabled(enabled: bool, state: State<'_, AppState>) -> CommandResult<usize> {
    state
        .database
        .set_setting("xvm_enabled", if enabled { "1" } else { "0" })
        .map_err(CommandError::from)?;
    if enabled {
        let _guard = state.ratings_lock.lock().await;
        ratings::refresh(&state.database).await.map_err(Into::into)
    } else {
        Ok(0)
    }
}

#[tauri::command]
async fn refresh_xvm(state: State<'_, AppState>) -> CommandResult<usize> {
    if state
        .database
        .get_setting("xvm_enabled")
        .map_err(CommandError::from)?
        .as_deref()
        != Some("1")
    {
        return Ok(0);
    }
    let _guard = state.ratings_lock.lock().await;
    ratings::refresh(&state.database).await.map_err(Into::into)
}

// Optional Tomato.gg adapter. It is intentionally not part of local onboarding.
#[tauri::command]
fn configure_profile(
    profile_url: String,
    language: String,
    state: State<'_, AppState>,
) -> CommandResult<ProfileConfig> {
    let profile = parse_profile_url(&profile_url, &language).map_err(CommandError::from)?;
    if let Ok(Some(old)) = state.database.profile()
        && old.account_id != profile.account_id
    {
        delete_api_key(old.account_id).map_err(CommandError::from)?;
    }
    state
        .database
        .save_profile(&profile)
        .map_err(CommandError::from)?;
    Ok(profile)
}
#[tauri::command]
fn store_api_key(api_key: String, state: State<'_, AppState>) -> CommandResult<()> {
    let p = state
        .database
        .profile()
        .map_err(CommandError::from)?
        .ok_or_else(|| CommandError::from(AppError::NotConfigured))?;
    persist_api_key(p.account_id, &api_key).map_err(Into::into)
}
#[tauri::command]
fn remove_api_key(state: State<'_, AppState>) -> CommandResult<()> {
    let p = state
        .database
        .profile()
        .map_err(CommandError::from)?
        .ok_or_else(|| CommandError::from(AppError::NotConfigured))?;
    delete_api_key(p.account_id).map_err(Into::into)
}
#[tauri::command]
async fn test_api_connection(state: State<'_, AppState>) -> CommandResult<ApiStatus> {
    let p = state
        .database
        .profile()
        .map_err(CommandError::from)?
        .ok_or_else(|| CommandError::from(AppError::NotConfigured))?;
    let key = load_api_key(p.account_id).map_err(CommandError::from)?;
    let b = state
        .tomato
        .fetch_battle_page(p.account_id, &key, 0, 1)
        .await
        .map_err(CommandError::from)?;
    Ok(ApiStatus {
        ok: true,
        player_id: p.account_id,
        battles_visible: b.len(),
    })
}
async fn import_tomato(state: &AppState, pages: u32) -> Result<SyncResult, AppError> {
    let p = state.database.profile()?.ok_or(AppError::NotConfigured)?;
    let key = load_api_key(p.account_id)?;
    let (mut imported, mut skipped) = (0, 0);
    let mut battles = Vec::new();
    for page in 0..pages.clamp(1, 10) {
        let rows = state
            .tomato
            .fetch_battle_page(p.account_id, &key, page, 10)
            .await?;
        if rows.is_empty() {
            break;
        }
        for row in rows {
            if !is_random_battle(&row) {
                skipped += 1;
                continue;
            }
            if let Ok(mut b) = normalize_battle(&row)
                && state.database.insert_battle(&mut b, false)?
            {
                imported += 1;
                battles.push(b)
            }
        }
    }
    battles.sort_by_key(|b| Reverse(b.battle_time));
    Ok(SyncResult {
        imported,
        skipped_non_random: skipped,
        new_battles: battles
            .into_iter()
            .map(|b| view(&state.database, b))
            .collect::<Result<_, _>>()?,
    })
}
#[tauri::command]
async fn sync_battles(state: State<'_, AppState>) -> CommandResult<SyncResult> {
    import_tomato(&state, 1).await.map_err(Into::into)
}
#[tauri::command]
async fn import_history(
    pages: Option<u32>,
    state: State<'_, AppState>,
) -> CommandResult<SyncResult> {
    import_tomato(&state, pages.unwrap_or(10))
        .await
        .map_err(Into::into)
}

#[tauri::command]
fn start_session(state: State<'_, AppState>) -> CommandResult<Session> {
    state.database.start_session().map_err(Into::into)
}
#[tauri::command]
fn end_session(state: State<'_, AppState>) -> CommandResult<SessionSummary> {
    let (expected, _) = state.expected_values.snapshot_and_status();
    let s = state
        .database
        .end_active_session("ended")
        .map_err(CommandError::from)?;
    summary(&state.database, s, expected.as_ref()).map_err(Into::into)
}
#[tauri::command]
fn get_session_summary(
    session_id: String,
    state: State<'_, AppState>,
) -> CommandResult<SessionSummary> {
    let (expected, _) = state.expected_values.snapshot_and_status();
    let s = state
        .database
        .session(&session_id)
        .map_err(CommandError::from)?;
    summary(&state.database, s, expected.as_ref()).map_err(Into::into)
}

fn attempts_conversion_report_for_battles(
    scope: AttemptsConversionScopeDto,
    battles: &[attempts_conversion::AttemptsConversionBattle],
    catalog: Option<&vehicle_class_catalog::LoadedVehicleClassCatalog>,
) -> Result<AttemptsConversionReportDto, AppError> {
    let report = analyze_with_catalog(battles, catalog)
        .map_err(|_| AppError::AttemptsConversionReportInvariant)?;
    report_to_dto(scope, report).map_err(|_| AppError::AttemptsConversionReportInvariant)
}

fn attempts_conversion_session_report(
    database: &Database,
    catalog: Option<&vehicle_class_catalog::LoadedVehicleClassCatalog>,
    session_id: &str,
) -> Result<AttemptsConversionReportDto, AppError> {
    let battles = database.attempts_conversion_session_battles(session_id)?;
    attempts_conversion_report_for_battles(
        AttemptsConversionScopeDto::Session {
            session_id: session_id.to_owned(),
        },
        &battles,
        catalog,
    )
}

fn attempts_conversion_window(window: u32) -> Result<usize, AppError> {
    match window {
        10 | 30 | 100 => Ok(window as usize),
        _ => Err(AppError::InvalidAttemptsConversionWindow),
    }
}

fn attempts_conversion_recent_report(
    database: &Database,
    catalog: Option<&vehicle_class_catalog::LoadedVehicleClassCatalog>,
    window: u32,
) -> Result<AttemptsConversionReportDto, AppError> {
    let limit = attempts_conversion_window(window)?;
    let battles = database.attempts_conversion_recent_battles(limit)?;
    attempts_conversion_report_for_battles(
        AttemptsConversionScopeDto::Recent {
            window: window as u16,
        },
        &battles,
        catalog,
    )
}

#[tauri::command]
fn get_attempts_conversion_session_report(
    session_id: String,
    state: State<'_, AppState>,
) -> CommandResult<AttemptsConversionReportDto> {
    let catalog = state.vehicle_classes.snapshot();
    attempts_conversion_session_report(&state.database, catalog.as_ref(), &session_id)
        .map_err(Into::into)
}

#[tauri::command]
fn get_attempts_conversion_recent_report(
    window: u32,
    state: State<'_, AppState>,
) -> CommandResult<AttemptsConversionReportDto> {
    let catalog = state.vehicle_classes.snapshot();
    attempts_conversion_recent_report(&state.database, catalog.as_ref(), window).map_err(Into::into)
}

#[tauri::command]
fn get_battle_history_page(
    filter: BattleHistoryFilter,
    state: State<'_, AppState>,
) -> CommandResult<BattleHistoryPage> {
    let (expected, _) = state.expected_values.snapshot_and_status();
    battle_history_page(&state.database, &filter, expected.as_ref()).map_err(Into::into)
}
#[tauri::command]
fn get_vehicle_history_overview(
    state: State<'_, AppState>,
) -> CommandResult<VehicleHistoryOverview> {
    let (expected, _) = state.expected_values.snapshot_and_status();
    let vehicle_classes = state.vehicle_classes.snapshot();
    vehicle_history_overview(&state.database, expected.as_ref(), vehicle_classes.as_ref())
        .map_err(Into::into)
}
#[tauri::command]
fn get_vehicle_history_report(
    vehicle_id: i64,
    state: State<'_, AppState>,
) -> CommandResult<VehicleHistoryReport> {
    let (expected, _) = state.expected_values.snapshot_and_status();
    let vehicle_classes = state.vehicle_classes.snapshot();
    vehicle_history_report(
        &state.database,
        vehicle_id,
        expected.as_ref(),
        vehicle_classes.as_ref(),
    )
    .map_err(Into::into)
}
#[tauri::command]
fn get_player_baseline(state: State<'_, AppState>) -> CommandResult<PlayerBaselinePresentation> {
    let (expected, _) = state.expected_values.snapshot_and_status();
    let active = state
        .database
        .active_session()
        .map_err(CommandError::from)?;
    let cutoff = active.as_ref().map_or_else(
        || Utc::now().timestamp_millis(),
        |session| session.started_at,
    );
    player_baseline(
        &state.database,
        cutoff,
        active.as_ref().map(|session| session.id.as_str()),
        expected.as_ref(),
    )
    .map_err(Into::into)
}
#[tauri::command]
fn get_vehicle_baseline(
    vehicle_id: i64,
    state: State<'_, AppState>,
) -> CommandResult<VehicleBaselinePresentation> {
    let (expected, _) = state.expected_values.snapshot_and_status();
    let active = state
        .database
        .active_session()
        .map_err(CommandError::from)?;
    let cutoff = active.as_ref().map_or_else(
        || Utc::now().timestamp_millis(),
        |session| session.started_at,
    );
    vehicle_baseline(
        &state.database,
        vehicle_id,
        cutoff,
        active.as_ref().map(|session| session.id.as_str()),
        expected.as_ref(),
    )
    .map_err(Into::into)
}
#[tauri::command]
fn get_session_baseline_comparison(
    session_id: String,
    state: State<'_, AppState>,
) -> CommandResult<SessionBaselineComparison> {
    let (expected, _) = state.expected_values.snapshot_and_status();
    session_baseline_comparison(&state.database, &session_id, expected.as_ref()).map_err(Into::into)
}

#[tauri::command]
fn get_performance_trends(
    range: PerformanceTrendRange,
    vehicle_id: Option<i64>,
    state: State<'_, AppState>,
) -> CommandResult<PerformanceTrendReport> {
    let (expected, _) = state.expected_values.snapshot_and_status();
    performance_trends(
        &state.database,
        range,
        vehicle_id,
        expected.as_ref(),
        Utc::now().timestamp_millis(),
    )
    .map_err(Into::into)
}

fn challenge_suggestions_for(
    state: &AppState,
    session_id: &str,
) -> Result<ChallengeSuggestionResponse, AppError> {
    let (expected, _) = state.expected_values.snapshot_and_status();
    let baseline = session_baseline_context(&state.database, session_id, expected.as_ref())?;
    let catalog = state.vehicle_classes.snapshot();
    let resolutions = baseline
        .comparison
        .vehicles
        .iter()
        .map(|vehicle| {
            let resolution = catalog.as_ref().map_or_else(
                || unavailable_resolution(vehicle.vehicle_id),
                |snapshot| snapshot.resolve(vehicle.vehicle_id, vehicle.vehicle_key.as_deref()),
            );
            (vehicle.vehicle_id, resolution)
        })
        .collect::<BTreeMap<_, _>>();
    let inputs = build_vehicle_inputs(
        &baseline.comparison,
        &baseline.session_battles,
        &baseline.vehicle_baseline_battles,
        &resolutions,
    );
    Ok(generate_suggestions(
        &baseline.comparison,
        &inputs,
        state.database.active_challenge()?.is_some(),
    ))
}

fn challenge_command_error(state: &AppState, error: AppError) -> CommandError {
    let command = CommandError::from(error);
    if matches!(
        command.code,
        "stale_suggestion" | "challenge_already_active"
    ) {
        *state
            .challenge_last_error_code
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(command.code.to_owned());
    }
    command
}

#[tauri::command]
fn get_challenge_suggestions(
    session_id: String,
    state: State<'_, AppState>,
) -> CommandResult<ChallengeSuggestionResponse> {
    challenge_suggestions_for(&state, &session_id).map_err(Into::into)
}

#[tauri::command]
fn start_vehicle_challenge(
    session_id: String,
    suggestion_id: String,
    state: State<'_, AppState>,
) -> CommandResult<ChallengePresentation> {
    let response = challenge_suggestions_for(&state, &session_id)
        .map_err(|error| challenge_command_error(&state, error))?;
    let suggestion = response
        .suggestions
        .into_iter()
        .find(|suggestion| suggestion.suggestion_id == suggestion_id)
        .ok_or_else(|| challenge_command_error(&state, AppError::StaleChallengeSuggestion))?;

    // Resolve again at the mutation boundary. The optional vehicle key is only a resolver
    // cross-check; it is never a class fallback.
    let vehicle_key = state
        .database
        .session_battles(&session_id)
        .map_err(|error| challenge_command_error(&state, error))?
        .into_iter()
        .filter(|battle| battle.wg_tank_id == Some(suggestion.vehicle_id))
        .max_by_key(|battle| (battle.battle_time, battle.arena_id.clone()))
        .map(|battle| battle.vehicle_key);
    let resolution = state.vehicle_classes.snapshot().map_or_else(
        || unavailable_resolution(suggestion.vehicle_id),
        |snapshot| snapshot.resolve(suggestion.vehicle_id, vehicle_key.as_deref()),
    );
    if resolution.state != VehicleClassResolutionState::Resolved
        || resolution.vehicle_class != suggestion.vehicle_class
        || resolution.source != suggestion.vehicle_class_source
        || resolution.catalog_schema_version
            != Some(suggestion.vehicle_class_catalog_schema_version)
        || resolution.protocol_source != suggestion.compact_descriptor_protocol_source
        || !challenges::allowed_challenge(suggestion.vehicle_class, suggestion.challenge_type)
    {
        return Err(challenge_command_error(
            &state,
            AppError::StaleChallengeSuggestion,
        ));
    }
    state
        .database
        .start_challenge(&session_id, &suggestion, Utc::now().timestamp_millis())
        .map_err(|error| challenge_command_error(&state, error))
}

#[tauri::command]
fn get_active_challenge(
    state: State<'_, AppState>,
) -> CommandResult<Option<ChallengePresentation>> {
    state.database.active_challenge().map_err(Into::into)
}

#[tauri::command]
fn get_challenge_history(
    offset: usize,
    page_size: usize,
    state: State<'_, AppState>,
) -> CommandResult<ChallengeHistoryPage> {
    state
        .database
        .challenge_history_page(offset, page_size)
        .map_err(Into::into)
}

#[tauri::command]
fn abandon_active_challenge(state: State<'_, AppState>) -> CommandResult<ChallengePresentation> {
    state
        .database
        .abandon_active_challenge()
        .map_err(Into::into)
}

#[tauri::command]
fn update_preferences(
    language: String,
    inactivity_minutes: u32,
    state: State<'_, AppState>,
) -> CommandResult<AppSnapshot> {
    state
        .database
        .update_preferences(&language, inactivity_minutes)
        .map_err(CommandError::from)?;
    snapshot(&state).map_err(Into::into)
}

#[tauri::command]
fn complete_onboarding(state: State<'_, AppState>) -> CommandResult<()> {
    state
        .database
        .set_setting("onboarding_complete", "1")
        .map_err(Into::into)
}

#[tauri::command]
fn reset_onboarding(state: State<'_, AppState>) -> CommandResult<()> {
    state
        .database
        .remove_setting("onboarding_complete")
        .map_err(Into::into)
}

#[tauri::command]
fn get_diagnostics(language: String, state: State<'_, AppState>) -> CommandResult<String> {
    let (_, expected) = state.expected_values.snapshot_and_status();
    let vehicle_classes = vehicle_class_catalog_status(&state).map_err(CommandError::from)?;
    let challenge_last_error = state
        .challenge_last_error_code
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let mut report = build_report(
        &state.database,
        &state.tracker.status(),
        &expected,
        &vehicle_classes,
        challenge_last_error.as_deref(),
        &language,
        Utc::now().timestamp_millis(),
    )
    .map_err(CommandError::from)?;
    if let Some(code) = &state.startup_error_code {
        report.recent_error_codes.push(code.clone());
        report.recent_error_codes.sort();
        report.recent_error_codes.dedup();
    }
    serde_json::to_string_pretty(&report)
        .map_err(|_| CommandError::from(AppError::InvalidApiResponse))
}

#[tauri::command]
fn export_anonymous_session(
    session_id: String,
    state: State<'_, AppState>,
) -> CommandResult<String> {
    let (expected, _) = state.expected_values.snapshot_and_status();
    let s = state
        .database
        .session(&session_id)
        .map_err(CommandError::from)?;
    let sum = summary(&state.database, s.clone(), expected.as_ref()).map_err(CommandError::from)?;
    let battles = state
        .database
        .session_battles(&session_id)
        .map_err(CommandError::from)?;
    anonymous_session_export(&s, &sum, &battles, Utc::now().timestamp_millis())
        .map_err(CommandError::from)
}

fn anonymous_session_export(
    session: &Session,
    summary: &SessionSummary,
    battles: &[Battle],
    now: i64,
) -> Result<String, AppError> {
    let anonymous_battles = battles
        .iter()
        .map(|battle| {
            json!({
                "sourceKind": battle.source_kind,
                "dataQuality": battle.data_quality,
                "outcome": battle.outcome,
                "damage": battle.damage,
                "assist": battle.assist,
                "blocked": battle.blocked,
                "frags": battle.frags,
                "spots": battle.spots,
                "survived": battle.survived,
                "xp": battle.xp,
                "wn8": battle.wn8,
                "wn8Estimated": battle.wn8_estimated
            })
        })
        .collect::<Vec<Value>>();
    let duration = session
        .ended_at
        .unwrap_or(now)
        .saturating_sub(session.started_at)
        / 60_000;
    serde_json::to_string_pretty(&json!({
        "schemaVersion": 3,
        "app": "Afterbattle",
        "appVersion": env!("CARGO_PKG_VERSION"),
        "anonymous": true,
        "session": {
            "durationMinutes": duration,
            "status": session.status,
            "metrics": summary.metrics,
            "feedback": summary.feedback,
            "battles": anonymous_battles
        }
    }))
    .map_err(|_| AppError::InvalidApiResponse)
}
#[tauri::command]
fn delete_all_data(state: State<'_, AppState>) -> CommandResult<()> {
    if let Some(p) = state.database.profile().map_err(CommandError::from)? {
        delete_api_key(p.account_id).map_err(CommandError::from)?
    }
    state
        .tracker
        .clear_configuration()
        .map_err(CommandError::from)?;
    advanced::remove().map_err(CommandError::from)?;
    state
        .database
        .delete_profile()
        .map_err(CommandError::from)?;
    state.database.wipe().map_err(Into::into)
}

fn show_main<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            fs::create_dir_all(&dir)?;
            let expected_values =
                ExpectedValuesRuntime::load(dir.join("expected-values").join("wn8-wg"));
            let vehicle_classes =
                VehicleClassCatalogRuntime::load(dir.join("vehicle-class-catalog").join("wg"));
            let database_path = dir.join("afterbattle.sqlite3");
            let (db, startup_error_code) = match Database::initialize(database_path) {
                Ok(database) => (database, None),
                Err(error) => {
                    let code = CommandError::from(error).code.to_owned();
                    let recovery = std::env::temp_dir()
                        .join(format!("afterbattle-recovery-{}.sqlite3", Uuid::new_v4()));
                    let database = Database::initialize(recovery)
                        .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
                    (database, Some(code))
                }
            };
            let tomato = TomatoClient::new()
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            let challenge_last_error_code = Arc::new(RwLock::new(None));
            let tracker = LocalTracker::new(db.clone(), Arc::clone(&challenge_last_error_code));
            let vehicle_class_source = tracker.configured_root();
            app.manage(AppState {
                database: db.clone(),
                tomato,
                tracker,
                ratings_lock: tokio::sync::Mutex::new(()),
                expected_values: expected_values.clone(),
                vehicle_classes: vehicle_classes.clone(),
                challenge_last_error_code: Arc::clone(&challenge_last_error_code),
                startup_error_code,
            });
            tauri::async_runtime::spawn(async move {
                let _ = run_expected_values_update(&expected_values, ExpectedUpdateMode::Automatic)
                    .await;
            });
            tauri::async_runtime::spawn_blocking(move || {
                let _ = vehicle_classes.refresh(vehicle_class_source.as_deref());
            });
            let challenge_db = db.clone();
            tauri::async_runtime::spawn_blocking(move || {
                if challenge_db.catch_up_active_challenge().is_err() {
                    *challenge_last_error_code
                        .write()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some("challenge_catch_up_failed".to_owned());
                }
            });
            let open = MenuItem::with_id(app, "open", "Open Afterbattle", true, None::<&str>)?;
            let pause =
                MenuItem::with_id(app, "pause", "Pause / Resume tracker", true, None::<&str>)?;
            let end = MenuItem::with_id(app, "end", "End session", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &pause, &end, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().cloned().ok_or("missing icon")?)
                .menu(&menu)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => show_main(app),
                    "pause" => {
                        let s = app.state::<AppState>();
                        if s.tracker.status().paused {
                            s.tracker.resume();
                        } else {
                            s.tracker.pause();
                        }
                    }
                    "end" => {
                        let _ = app.state::<AppState>().database.end_active_session("ended");
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show_main(tray.app_handle())
                    }
                })
                .build(app)?;
            let timer_db = db.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(30)).await;
                    let _ = timer_db.auto_end_stale(timer_db.inactivity_minutes().unwrap_or(60));
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_expected_values_status,
            refresh_expected_values,
            get_vehicle_class_catalog_status,
            refresh_vehicle_class_catalog,
            detect_wot_installations,
            configure_local_source,
            local_source_status,
            pause_tracker,
            resume_tracker,
            import_local_history,
            store_wg_application_id,
            remove_wg_application_id,
            set_xvm_enabled,
            refresh_xvm,
            configure_profile,
            store_api_key,
            remove_api_key,
            test_api_connection,
            sync_battles,
            import_history,
            start_session,
            end_session,
            get_session_summary,
            get_attempts_conversion_session_report,
            get_attempts_conversion_recent_report,
            get_battle_history_page,
            get_vehicle_history_overview,
            get_vehicle_history_report,
            get_player_baseline,
            get_vehicle_baseline,
            get_session_baseline_comparison,
            get_performance_trends,
            get_challenge_suggestions,
            start_vehicle_challenge,
            get_active_challenge,
            get_challenge_history,
            abandon_active_challenge,
            update_preferences,
            complete_onboarding,
            reset_onboarding,
            get_diagnostics,
            export_anonymous_session,
            delete_all_data
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Afterbattle");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        expected_values::activate_snapshot_bytes,
        models::{BattleOutcome, DataQuality, SourceKind},
    };
    use rusqlite::{Connection, OpenFlags, types::ValueRef};
    use sha2::{Digest, Sha256};
    use std::future::ready;
    use tempfile::tempdir;

    fn expected_dataset(version: &str) -> Vec<u8> {
        let rows = (1..=500)
            .map(|id| {
                json!({
                    "IDNum": id,
                    "expDef": 0.5,
                    "expFrag": 0.8,
                    "expSpot": 1.1,
                    "expDamage": 900.0,
                    "expWinRate": 49.5
                })
            })
            .collect::<Vec<_>>();
        serde_json::to_vec(&json!({
            "header": {"source": "XVM", "version": version},
            "data": rows
        }))
        .unwrap()
    }

    fn activate_expected(cache_root: &std::path::Path, version: &str, downloaded_at: i64) {
        activate_snapshot_bytes(cache_root, &expected_dataset(version), downloaded_at).unwrap();
    }

    fn presentation_battle(
        id: &str,
        battle_time: i64,
        vehicle_id: i64,
        quality: DataQuality,
    ) -> Battle {
        Battle {
            arena_id: id.to_owned(),
            arena_unique_id: None,
            battle_time,
            battle_time_source: Some("metadata".to_owned()),
            vehicle_key: format!("vehicle-{vehicle_id}"),
            wg_tank_id: Some(vehicle_id),
            tank_name: None,
            map_name: None,
            map_key: None,
            battle_type: Some("random".to_owned()),
            gameplay_id: None,
            source_kind: models::SourceKind::Replay,
            data_quality: quality,
            parser_version: Some(2),
            feature_schema_version: Some(1),
            game_version: None,
            data_completeness: Some("results".to_owned()),
            replay_source: Some("replay_results".to_owned()),
            parser_error_code: None,
            outcome: BattleOutcome::Victory,
            battle_pace: Default::default(),
            player_team: Some(1),
            winner_team_raw: Some(1),
            damage: Some(1_800),
            assist: None,
            assist_spotting: None,
            assist_tracking: None,
            assist_stun: None,
            blocked: None,
            damage_received: None,
            frags: Some(2),
            spots: Some(2),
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
            survived: Some(true),
            xp: None,
            original_xp: None,
            duration_seconds: None,
            wn8: None,
            wn8_estimated: false,
            wnx: None,
            session_id: None,
        }
    }

    fn logical_database_digest(path: &std::path::Path) -> String {
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .unwrap();
        connection.execute_batch("PRAGMA query_only=ON;").unwrap();
        let tables = {
            let mut statement = connection
                .prepare("SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
                .unwrap();
            statement
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        };
        let mut digest = Sha256::new();
        for table in tables {
            digest.update(table.as_bytes());
            let escaped_table = table.replace('"', "\"\"");
            let columns = {
                let mut statement = connection
                    .prepare(&format!("PRAGMA table_info(\"{escaped_table}\")"))
                    .unwrap();
                statement
                    .query_map([], |row| row.get::<_, String>(1))
                    .unwrap()
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap()
            };
            let quoted = columns
                .iter()
                .map(|column| format!("\"{}\"", column.replace('"', "\"\"")))
                .collect::<Vec<_>>()
                .join(",");
            let mut statement = connection
                .prepare(&format!(
                    "SELECT {quoted} FROM \"{escaped_table}\" ORDER BY {quoted}"
                ))
                .unwrap();
            let column_count = columns.len();
            let mut rows = statement.query([]).unwrap();
            while let Some(row) = rows.next().unwrap() {
                digest.update([0xff]);
                for index in 0..column_count {
                    match row.get_ref(index).unwrap() {
                        ValueRef::Null => digest.update([0]),
                        ValueRef::Integer(value) => {
                            digest.update([1]);
                            digest.update(value.to_le_bytes());
                        }
                        ValueRef::Real(value) => {
                            digest.update([2]);
                            digest.update(value.to_bits().to_le_bytes());
                        }
                        ValueRef::Text(value) => {
                            digest.update([3]);
                            digest.update((value.len() as u64).to_le_bytes());
                            digest.update(value);
                        }
                        ValueRef::Blob(value) => {
                            digest.update([4]);
                            digest.update((value.len() as u64).to_le_bytes());
                            digest.update(value);
                        }
                    }
                }
            }
        }
        format!("{:x}", digest.finalize())
    }

    #[test]
    fn anonymous_export_omits_local_and_account_identifiers() {
        let directory = tempdir().unwrap();
        let database = Database::initialize(directory.path().join("export.db")).unwrap();
        let mut battle = Battle {
            arena_id: "SECRET_ARENA_ID".into(),
            arena_unique_id: Some(3_784_194_389_051_870),
            battle_time: Utc::now().timestamp_millis(),
            battle_time_source: None,
            vehicle_key: "SECRET_VEHICLE_KEY".into(),
            wg_tank_id: Some(12345),
            tank_name: Some("SECRET_TANK_NAME".into()),
            map_name: Some("SECRET_MAP_NAME".into()),
            map_key: None,
            battle_type: Some("random".into()),
            gameplay_id: None,
            source_kind: SourceKind::LocalHybrid,
            data_quality: DataQuality::Full,
            parser_version: Some(2),
            feature_schema_version: None,
            game_version: Some("SECRET_GAME_VERSION".into()),
            data_completeness: Some("results".into()),
            replay_source: Some("replay_results".into()),
            parser_error_code: None,
            outcome: BattleOutcome::Victory,
            battle_pace: Default::default(),
            player_team: None,
            winner_team_raw: None,
            damage: Some(2345),
            assist: Some(321),
            assist_spotting: None,
            assist_tracking: None,
            assist_stun: None,
            blocked: Some(456),
            damage_received: Some(789),
            frags: Some(2),
            spots: Some(1),
            shots: None,
            hits: None,
            direct_enemy_hits: None,
            direct_team_hits: None,
            penetrations: None,
            piercing_enemy_hits: None,
            explosion_hits: None,
            defense_points: Some(7),
            moving_avg_damage: Some(4_490),
            damage_rating: Some(84),
            survived: Some(true),
            xp: Some(987),
            original_xp: None,
            duration_seconds: None,
            wn8: None,
            wn8_estimated: false,
            wnx: None,
            session_id: None,
        };
        database.insert_battle(&mut battle, true).unwrap();
        let ended = database.end_active_session("ended").unwrap();
        let report = summary(&database, ended.clone(), None).unwrap();
        let export = anonymous_session_export(
            &ended,
            &report,
            &database.session_battles(&ended.id).unwrap(),
            ended.ended_at.unwrap(),
        )
        .unwrap();

        for forbidden in [
            "SECRET_ARENA_ID",
            "3784194389051870",
            "SECRET_GAME_VERSION",
            "SECRET_VEHICLE_KEY",
            "SECRET_TANK_NAME",
            "SECRET_MAP_NAME",
            &ended.id,
            "12345",
        ] {
            assert!(!export.contains(forbidden), "export leaked {forbidden}");
        }
        let value: Value = serde_json::from_str(&export).unwrap();
        assert_eq!(value["schemaVersion"], 3);
        assert_eq!(value["anonymous"], true);
        assert_eq!(value["session"]["battles"][0]["damage"], 2345);
        assert_eq!(value["session"]["battles"][0]["outcome"], "victory");
        assert!(value["session"]["battles"][0].get("won").is_none());
    }

    #[test]
    fn expected_runtime_loads_local_snapshot_before_any_update() {
        let directory = tempdir().unwrap();
        activate_expected(directory.path(), "2026-07-10", 1_000);
        let runtime = ExpectedValuesRuntime::load(directory.path().to_path_buf());
        let status = runtime.status();
        assert_eq!(status.availability, ExpectedValuesAvailability::Available);
        assert_eq!(status.source.as_deref(), Some("xvm_wargaming"));
        assert_eq!(status.source_version.as_deref(), Some("2026-07-10"));
        assert_eq!(status.vehicle_count, Some(500));
        assert!(!status.update_in_progress);
    }

    #[test]
    fn expected_runtime_without_snapshot_is_immediately_unavailable() {
        let directory = tempdir().unwrap();
        let runtime = ExpectedValuesRuntime::load(directory.path().to_path_buf());
        let status = runtime.status();
        assert_eq!(status.availability, ExpectedValuesAvailability::Unavailable);
        assert_eq!(status.sha256, None);
        assert!(!status.update_in_progress);
    }

    #[test]
    fn automatic_activated_reloads_snapshot_and_unchanged_preserves_it() {
        let directory = tempdir().unwrap();
        activate_expected(directory.path(), "2026-07-10", 1_000);
        let runtime = ExpectedValuesRuntime::load(directory.path().to_path_buf());
        let activated = tauri::async_runtime::block_on(run_expected_values_update_with(
            &runtime,
            ExpectedUpdateMode::Automatic,
            |cache_root, _| {
                activate_expected(&cache_root, "2026-07-11", 2_000);
                ready(Ok(ExpectedUpdateOutcome::Activated))
            },
        ))
        .unwrap();
        assert_eq!(activated.outcome, ExpectedValuesUpdateOutcome::Activated);
        assert_eq!(
            activated.status.source_version.as_deref(),
            Some("2026-07-11")
        );
        let sha = activated.status.sha256.clone();

        let unchanged = tauri::async_runtime::block_on(run_expected_values_update_with(
            &runtime,
            ExpectedUpdateMode::Automatic,
            |_, _| ready(Ok(ExpectedUpdateOutcome::Unchanged)),
        ))
        .unwrap();
        assert_eq!(unchanged.outcome, ExpectedValuesUpdateOutcome::Unchanged);
        assert_eq!(unchanged.status.sha256, sha);
        assert_eq!(
            unchanged.status.availability,
            ExpectedValuesAvailability::Available
        );
    }

    #[test]
    fn not_due_and_offline_outcomes_preserve_current_snapshot() {
        let directory = tempdir().unwrap();
        activate_expected(directory.path(), "2026-07-10", 1_000);
        let runtime = ExpectedValuesRuntime::load(directory.path().to_path_buf());
        let original_sha = runtime.status().sha256;

        for outcome in [
            ExpectedUpdateOutcome::NotDue,
            ExpectedUpdateOutcome::OfflineUsingCurrent,
            ExpectedUpdateOutcome::RejectedUsingCurrent,
        ] {
            let result = tauri::async_runtime::block_on(run_expected_values_update_with(
                &runtime,
                ExpectedUpdateMode::Automatic,
                |_, _| ready(Ok(outcome)),
            ))
            .unwrap();
            assert_eq!(result.status.sha256, original_sha);
            assert_eq!(
                result.status.availability,
                ExpectedValuesAvailability::Available
            );
        }
    }

    #[test]
    fn offline_without_snapshot_remains_unavailable() {
        let directory = tempdir().unwrap();
        let runtime = ExpectedValuesRuntime::load(directory.path().to_path_buf());
        let result = tauri::async_runtime::block_on(run_expected_values_update_with(
            &runtime,
            ExpectedUpdateMode::Automatic,
            |_, _| ready(Ok(ExpectedUpdateOutcome::Unavailable)),
        ))
        .unwrap();
        assert_eq!(
            result.status.availability,
            ExpectedValuesAvailability::Unavailable
        );
        assert_eq!(result.status.vehicle_count, None);
    }

    #[test]
    fn manual_force_uses_runtime_cache_root_only() {
        let directory = tempdir().unwrap();
        let expected_root = directory.path().to_path_buf();
        let runtime = ExpectedValuesRuntime::load(expected_root.clone());
        let result = tauri::async_runtime::block_on(run_expected_values_update_with(
            &runtime,
            ExpectedUpdateMode::ManualForce,
            |actual_root, mode| {
                assert_eq!(actual_root, expected_root);
                assert_eq!(mode, ExpectedUpdateMode::ManualForce);
                ready(Ok(ExpectedUpdateOutcome::Unavailable))
            },
        ))
        .unwrap();
        assert_eq!(result.outcome, ExpectedValuesUpdateOutcome::Unavailable);
    }

    #[test]
    fn busy_refresh_does_not_clear_another_updates_progress() {
        let directory = tempdir().unwrap();
        let runtime = ExpectedValuesRuntime::load(directory.path().to_path_buf());
        let first_progress = runtime.begin_update();
        assert!(runtime.status().update_in_progress);

        let busy = tauri::async_runtime::block_on(run_expected_values_update_with(
            &runtime,
            ExpectedUpdateMode::ManualForce,
            |_, _| ready(Ok(ExpectedUpdateOutcome::Busy)),
        ))
        .unwrap();
        assert_eq!(busy.outcome, ExpectedValuesUpdateOutcome::Busy);
        assert!(busy.status.update_in_progress);
        drop(first_progress);
        assert!(!runtime.status().update_in_progress);
    }

    #[test]
    fn update_progress_resets_after_success_and_error() {
        let directory = tempdir().unwrap();
        let runtime = ExpectedValuesRuntime::load(directory.path().to_path_buf());
        let success = tauri::async_runtime::block_on(run_expected_values_update_with(
            &runtime,
            ExpectedUpdateMode::Automatic,
            |_, _| ready(Ok(ExpectedUpdateOutcome::NotDue)),
        ));
        assert!(success.is_ok());
        assert!(!runtime.status().update_in_progress);

        let failure = tauri::async_runtime::block_on(run_expected_values_update_with(
            &runtime,
            ExpectedUpdateMode::Automatic,
            |_, _| ready(Err(ExpectedValuesError::InvalidCacheEntry)),
        ));
        assert!(failure.is_err());
        assert!(!runtime.status().update_in_progress);
    }

    #[test]
    fn update_progress_resets_during_panic_unwind() {
        let directory = tempdir().unwrap();
        let runtime = ExpectedValuesRuntime::load(directory.path().to_path_buf());
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            tauri::async_runtime::block_on(run_expected_values_update_with(
                &runtime,
                ExpectedUpdateMode::Automatic,
                |_, _| -> std::future::Ready<Result<ExpectedUpdateOutcome, ExpectedValuesError>> {
                    panic!("synthetic updater panic")
                },
            ))
        }));
        assert!(panic.is_err());
        assert!(!runtime.status().update_in_progress);
    }

    #[test]
    fn expected_status_is_safe_and_restart_loads_same_local_snapshot() {
        let directory = tempdir().unwrap();
        activate_expected(directory.path(), "2026-07-10", 1_000);
        let first = ExpectedValuesRuntime::load(directory.path().to_path_buf());
        first.data.write().unwrap().last_error_code = Some("offline".to_owned());
        let serialized = serde_json::to_string(&first.status()).unwrap();
        assert!(!serialized.contains(&directory.path().to_string_lossy().to_string()));
        assert!(!serialized.contains("expected-values"));
        assert!(serialized.contains("offline"));

        let restarted = ExpectedValuesRuntime::load(directory.path().to_path_buf());
        assert_eq!(first.status().sha256, restarted.status().sha256);
        assert_eq!(
            restarted.status().availability,
            ExpectedValuesAvailability::Available
        );
    }

    #[test]
    fn presentation_uses_engine_for_session_and_battles_and_preserves_visible_order() {
        let directory = tempdir().unwrap();
        let database = Database::initialize(directory.path().join("presentation.db")).unwrap();
        database.start_session().unwrap();
        let now = Utc::now().timestamp_millis();
        for (id, time, vehicle) in [
            ("first", now, 1),
            ("second", now + 1, 2),
            ("third", now + 2, 3),
        ] {
            let mut battle = presentation_battle(id, time, vehicle, DataQuality::Full);
            database.insert_battle(&mut battle, true).unwrap();
        }
        let session = database.active_session().unwrap().unwrap();
        let cache = tempdir().unwrap();
        activate_expected(cache.path(), "2026-07-10", 4_000);
        let runtime = ExpectedValuesRuntime::load(cache.path().to_path_buf());
        let (expected, status) = runtime.snapshot_and_status();
        assert!(runtime.data.try_write().is_ok(), "runtime read lock leaked");
        let visible = database.recent_battles(30).unwrap();
        let before = database.session_battles(&session.id).unwrap();
        let presentation = wn8_presentation(
            Some(&before),
            &visible,
            &[],
            Vec::new(),
            expected.as_ref(),
            status,
        );

        let engine = calculate_wn8(&before, expected.as_ref().unwrap());
        let Wn8Calculation::Available(engine) = engine else {
            panic!("expected available WN8: {engine:?}")
        };
        let shown = presentation.session.unwrap();
        assert_eq!(shown.state, Wn8PresentationState::Available, "{shown:?}");
        assert_eq!(shown.value, Some(engine.value));
        assert_eq!(shown.eligible_battles, 3);
        assert_eq!(shown.total_battles, 3);
        assert_eq!(shown.formula_version, WN8_FORMULA_VERSION);
        assert_eq!(shown.snapshot_source_version.as_deref(), Some("2026-07-10"));
        assert_eq!(
            presentation
                .battles
                .iter()
                .map(|battle| battle.battle_id.as_str())
                .collect::<Vec<_>>(),
            vec!["third", "second", "first"]
        );
        for (shown, battle) in presentation.battles.iter().zip(visible.iter()) {
            let Wn8Calculation::Available(calculated) =
                calculate_battle_wn8(battle, expected.as_ref().unwrap())
            else {
                panic!("expected battle WN8")
            };
            assert_eq!(shown.value, Some(calculated.value));
        }
        assert_eq!(
            database.session_battles(&session.id).unwrap(),
            before,
            "presentation wrote SQLite"
        );
    }

    #[test]
    fn presentation_reports_partial_coverage_and_safe_battle_reasons() {
        let directory = tempdir().unwrap();
        let database = Database::initialize(directory.path().join("coverage.db")).unwrap();
        database.start_session().unwrap();
        let now = Utc::now().timestamp_millis();
        let mut full = presentation_battle("full", now, 1, DataQuality::Full);
        let mut partial = presentation_battle("partial", now + 1, 2, DataQuality::Partial);
        let mut unknown = presentation_battle("unknown", now + 2, 9_999, DataQuality::Full);
        database.insert_battle(&mut full, true).unwrap();
        database.insert_battle(&mut partial, true).unwrap();
        database.insert_battle(&mut unknown, true).unwrap();
        let session = database.active_session().unwrap().unwrap();
        let cache = tempdir().unwrap();
        activate_expected(cache.path(), "2026-07-10", 4_000);
        let runtime = ExpectedValuesRuntime::load(cache.path().to_path_buf());
        let (expected, status) = runtime.snapshot_and_status();
        let visible = database.recent_battles(30).unwrap();
        let active_battles = database.session_battles(&session.id).unwrap();
        let presentation = wn8_presentation(
            Some(&active_battles),
            &visible,
            &[],
            Vec::new(),
            expected.as_ref(),
            status,
        );
        let shown = presentation.session.unwrap();
        assert_eq!(shown.state, Wn8PresentationState::Available);
        assert_eq!(shown.eligible_battles, 1);
        assert_eq!(shown.total_battles, 3);
        assert_eq!(shown.coverage_ratio, 1.0 / 3.0);
        assert_eq!(shown.exclusions.partial_or_incomplete, 1);
        assert_eq!(shown.exclusions.vehicle_not_in_expected_values, 1);
        assert_eq!(
            presentation.battles[0].exclusion_reason,
            Some(Wn8UnavailableReason::VehicleNotInExpectedValues)
        );
        assert_eq!(
            presentation.battles[1].exclusion_reason,
            Some(Wn8UnavailableReason::PartialOrIncomplete)
        );
        assert_eq!(
            presentation.battles[2].state,
            Wn8PresentationState::Available
        );
    }

    #[test]
    fn presentation_without_snapshot_or_eligible_battles_is_explicitly_unavailable() {
        let directory = tempdir().unwrap();
        let database = Database::initialize(directory.path().join("unavailable.db")).unwrap();
        database.start_session().unwrap();
        let mut partial = presentation_battle(
            "partial",
            Utc::now().timestamp_millis(),
            1,
            DataQuality::Partial,
        );
        database.insert_battle(&mut partial, true).unwrap();
        let session = database.active_session().unwrap().unwrap();
        let runtime = ExpectedValuesRuntime::load(directory.path().join("empty-cache"));
        let (none, status) = runtime.snapshot_and_status();
        let visible = database.recent_battles(30).unwrap();
        let active_battles = database.session_battles(&session.id).unwrap();
        let without_snapshot = wn8_presentation(
            Some(&active_battles),
            &visible,
            &[],
            Vec::new(),
            none.as_ref(),
            status,
        );
        assert_eq!(without_snapshot.session.unwrap().value, None);
        assert_eq!(
            without_snapshot.battles[0].exclusion_reason,
            Some(Wn8UnavailableReason::ExpectedValuesUnavailable)
        );

        let cache = tempdir().unwrap();
        activate_expected(cache.path(), "2026-07-10", 4_000);
        let runtime = ExpectedValuesRuntime::load(cache.path().to_path_buf());
        let (expected, status) = runtime.snapshot_and_status();
        let no_eligible = wn8_presentation(
            Some(&active_battles),
            &visible,
            &[],
            Vec::new(),
            expected.as_ref(),
            status,
        );
        let shown = no_eligible.session.unwrap();
        assert_eq!(shown.state, Wn8PresentationState::Unavailable);
        assert_eq!(shown.value, None);
        assert_eq!(
            shown.unavailable_reason,
            Some(Wn8UnavailableReason::NoEligibleBattles)
        );
    }

    #[test]
    fn historical_sessions_are_grouped_in_one_bulk_read_and_keep_session_order() {
        let directory = tempdir().unwrap();
        let database = Database::initialize(directory.path().join("history.db")).unwrap();
        let now = Utc::now().timestamp_millis();
        database.start_session().unwrap();
        for (id, offset, quality) in [
            ("old-full-a", 0, DataQuality::Full),
            ("old-full-b", 1, DataQuality::Full),
            ("old-partial", 2, DataQuality::Partial),
        ] {
            let mut battle = presentation_battle(id, now + offset, 1, quality);
            database.insert_battle(&mut battle, true).unwrap();
        }
        let older = database.end_active_session("ended").unwrap();
        std::thread::sleep(Duration::from_millis(2));
        database.start_session().unwrap();
        let mut newer_battle = presentation_battle("new-full", now + 3, 2, DataQuality::Full);
        database.insert_battle(&mut newer_battle, true).unwrap();
        let newer = database.end_active_session("ended").unwrap();

        let sessions = database.recent_sessions(30).unwrap();
        assert_eq!(
            sessions
                .iter()
                .map(|session| &session.id)
                .collect::<Vec<_>>(),
            vec![&newer.id, &older.id]
        );
        let session_ids = sessions
            .iter()
            .map(|session| session.id.clone())
            .collect::<Vec<_>>();
        let all_history_battles = database.battles_for_sessions(&session_ids).unwrap();
        assert_eq!(all_history_battles.len(), 4);
        let cache = tempdir().unwrap();
        activate_expected(cache.path(), "2026-07-10", now);
        let runtime = ExpectedValuesRuntime::load(cache.path().to_path_buf());
        let (expected, status) = runtime.snapshot_and_status();
        let presentation = wn8_presentation(
            None,
            &[],
            &sessions,
            all_history_battles,
            expected.as_ref(),
            status,
        );
        assert_eq!(
            presentation
                .historical_sessions
                .iter()
                .map(|session| &session.session_id)
                .collect::<Vec<_>>(),
            vec![&newer.id, &older.id]
        );
        assert_eq!(presentation.historical_sessions[0].wn8.eligible_battles, 1);
        assert_eq!(presentation.historical_sessions[0].wn8.total_battles, 1);
        assert_eq!(presentation.historical_sessions[1].wn8.eligible_battles, 2);
        assert_eq!(presentation.historical_sessions[1].wn8.total_battles, 3);
        assert_eq!(
            presentation.historical_sessions[1].wn8.coverage_ratio,
            2.0 / 3.0
        );

        let older_battles = database.session_battles(&older.id).unwrap();
        let Wn8Calculation::Available(expected_older) =
            calculate_wn8(&older_battles, expected.as_ref().unwrap())
        else {
            panic!("historical WN8 should be available")
        };
        assert_eq!(
            presentation.historical_sessions[1].wn8.value,
            Some(expected_older.value)
        );
        let modal = summary(&database, older.clone(), expected.as_ref()).unwrap();
        assert_eq!(modal.wn8.value, Some(expected_older.value));
        assert_eq!(modal.wn8.eligible_battles, 2);
        assert_eq!(modal.wn8.total_battles, 3);
        assert_eq!(
            modal
                .battles
                .iter()
                .map(|view| view.battle.arena_id.as_str())
                .collect::<Vec<_>>(),
            vec!["old-full-a", "old-full-b", "old-partial"]
        );
        assert_eq!(
            modal
                .battle_wn8
                .iter()
                .map(|battle| battle.battle_id.as_str())
                .collect::<Vec<_>>(),
            vec!["old-full-a", "old-full-b", "old-partial"]
        );
        assert!(
            modal
                .battles
                .iter()
                .all(|view| view.battle.session_id.as_deref() == Some(older.id.as_str()))
        );
        assert!(
            !modal
                .battles
                .iter()
                .any(|view| view.battle.arena_id == "new-full")
        );
    }

    #[test]
    fn history_without_snapshot_and_empty_active_session_are_na_not_zero() {
        let directory = tempdir().unwrap();
        let database = Database::initialize(directory.path().join("history-na.db")).unwrap();
        let now = Utc::now().timestamp_millis();
        database.start_session().unwrap();
        let mut battle = presentation_battle("history-full", now, 1, DataQuality::Full);
        database.insert_battle(&mut battle, true).unwrap();
        database.end_active_session("ended").unwrap();
        database.start_session().unwrap();
        let active = database.active_session().unwrap().unwrap();
        let active_battles = database.session_battles(&active.id).unwrap();
        let sessions = database.recent_sessions(30).unwrap();
        let history = database
            .battles_for_sessions(
                &sessions
                    .iter()
                    .map(|session| session.id.clone())
                    .collect::<Vec<_>>(),
            )
            .unwrap();
        let runtime = ExpectedValuesRuntime::load(directory.path().join("empty-cache"));
        let (expected, status) = runtime.snapshot_and_status();
        let presentation = wn8_presentation(
            Some(&active_battles),
            &[],
            &sessions,
            history,
            expected.as_ref(),
            status,
        );
        let active_wn8 = presentation.session.unwrap();
        assert_eq!(active_wn8.total_battles, 0);
        assert_eq!(active_wn8.value, None);
        assert_eq!(
            active_wn8.unavailable_reason,
            Some(Wn8UnavailableReason::ExpectedValuesUnavailable)
        );
        assert!(
            presentation
                .historical_sessions
                .iter()
                .all(|session| session.wn8.value.is_none())
        );
    }

    #[test]
    fn snapshot_history_and_summary_reads_preserve_logical_sqlite_content() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("logical-read.db");
        let database = Database::initialize(path.clone()).unwrap();
        let now = Utc::now().timestamp_millis();
        database.start_session().unwrap();
        let mut battle = presentation_battle("logical-full", now, 1, DataQuality::Full);
        database.insert_battle(&mut battle, true).unwrap();
        let ended = database.end_active_session("ended").unwrap();
        database.start_session().unwrap();
        let cache = tempdir().unwrap();
        activate_expected(cache.path(), "2026-07-10", now);
        let runtime = ExpectedValuesRuntime::load(cache.path().to_path_buf());
        let (expected, status) = runtime.snapshot_and_status();
        let before = logical_database_digest(&path);

        let active = database.active_session().unwrap();
        let active_battles = active
            .as_ref()
            .map(|session| database.session_battles(&session.id))
            .transpose()
            .unwrap();
        let recent_battles = database.recent_battles(30).unwrap();
        for battle in recent_battles.iter().cloned() {
            view(&database, battle).unwrap();
        }
        let sessions = database.recent_sessions(30).unwrap();
        let history = database
            .battles_for_sessions(
                &sessions
                    .iter()
                    .map(|session| session.id.clone())
                    .collect::<Vec<_>>(),
            )
            .unwrap();
        let _snapshot_presentation = wn8_presentation(
            active_battles.as_deref(),
            &recent_battles,
            &sessions,
            history,
            expected.as_ref(),
            status,
        );
        let _modal = summary(&database, ended, expected.as_ref()).unwrap();

        assert_eq!(logical_database_digest(&path), before);
    }

    fn attempts_conversion_battle(id: &str, battle_time: i64, quality: DataQuality) -> Battle {
        let mut battle = presentation_battle(id, battle_time, 1, quality);
        battle.parser_version = Some(6);
        battle.feature_schema_version = Some(2);
        battle.gameplay_id = Some("ctf".to_owned());
        battle.shots = Some(10);
        battle.hits = Some(7);
        battle.direct_enemy_hits = Some(7);
        battle.direct_team_hits = Some(0);
        battle.penetrations = Some(5);
        battle.piercing_enemy_hits = Some(5);
        battle.explosion_hits = Some(0);
        battle.battle_pace.battle_type_raw = Some(1);
        battle.battle_pace.bonus_type_raw = Some(1);
        battle.battle_pace.initial_team1_size = Some(15);
        battle.battle_pace.initial_team2_size = Some(15);
        battle
    }

    #[test]
    fn attempts_conversion_session_command_path_is_read_only_and_safe_without_catalog() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("attempts-session-command.db");
        let database = Database::initialize(path.clone()).unwrap();
        let session = database.start_session().unwrap();
        let now = Utc::now().timestamp_millis();
        let mut full = attempts_conversion_battle("attempts-full", now, DataQuality::Full);
        database.insert_battle(&mut full, true).unwrap();
        let mut partial =
            attempts_conversion_battle("attempts-partial", now + 1, DataQuality::Partial);
        database.insert_battle(&mut partial, true).unwrap();
        let before = logical_database_digest(&path);

        let first = attempts_conversion_session_report(&database, None, &session.id).unwrap();
        let second = attempts_conversion_session_report(&database, None, &session.id).unwrap();

        assert_eq!(first, second);
        assert_eq!(first.selected_battles, 2);
        assert_eq!(first.common_context.eligible_battles, 0);
        assert_eq!(first.common_context.ineligible_battles, 2);
        assert_eq!(first.hit_rate.value, None);
        assert!(matches!(
            first.scope,
            AttemptsConversionScopeDto::Session { ref session_id } if session_id == &session.id
        ));
        let json = serde_json::to_value(&first).unwrap();
        assert_eq!(json["contractVersion"], "attempts-conversion-v2");
        assert_eq!(json["scope"]["type"], "session");
        assert_eq!(json["scope"]["sessionId"], session.id);
        assert!(json["scope"].get("session_id").is_none());
        assert_eq!(
            json["commonContext"],
            serde_json::to_value(&first.common_context).unwrap()
        );
        assert_eq!(
            json["hitRate"],
            serde_json::to_value(&first.hit_rate).unwrap()
        );
        assert_eq!(
            json["penetrationRate"],
            serde_json::to_value(&first.penetration_rate).unwrap()
        );
        assert_eq!(json["facts"], serde_json::to_value(&first.facts).unwrap());
        assert_eq!(
            first
                .common_context
                .rejection_reasons
                .iter()
                .find(|reason| reason.code == "partial_replay")
                .unwrap()
                .count,
            1
        );
        assert_eq!(
            first
                .common_context
                .rejection_reasons
                .iter()
                .find(|reason| reason.code == "vehicle_class_catalog_unavailable")
                .unwrap()
                .count,
            1
        );
        assert_eq!(logical_database_digest(&path), before);
    }

    #[test]
    fn attempts_conversion_recent_command_path_validates_windows_before_reading() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("attempts-recent-command.db");
        let database = Database::initialize(path.clone()).unwrap();
        for index in 0..12 {
            let mut battle = attempts_conversion_battle(
                &format!("attempts-recent-{index}"),
                1_000 - index,
                DataQuality::Full,
            );
            database.insert_battle(&mut battle, false).unwrap();
        }
        let before = logical_database_digest(&path);
        for window in [0, 1, 11, 99, 101, u32::MAX] {
            assert!(matches!(
                attempts_conversion_recent_report(&database, None, window),
                Err(AppError::InvalidAttemptsConversionWindow)
            ));
        }
        let recent = attempts_conversion_recent_report(&database, None, 10).unwrap();
        assert_eq!(recent.selected_battles, 10);
        assert!(matches!(
            recent.scope,
            AttemptsConversionScopeDto::Recent { window: 10 }
        ));
        assert_eq!(logical_database_digest(&path), before);
    }

    #[test]
    fn attempts_conversion_session_command_path_handles_empty_and_missing_sessions() {
        let directory = tempdir().unwrap();
        let database =
            Database::initialize(directory.path().join("attempts-empty-command.db")).unwrap();
        let session = database.start_session().unwrap();
        let empty = attempts_conversion_session_report(&database, None, &session.id).unwrap();
        assert_eq!(empty.selected_battles, 0);
        assert_eq!(empty.common_context.eligible_battles, 0);
        assert_eq!(empty.common_context.ineligible_battles, 0);
        assert_eq!(empty.facts.damage_dealt.value_sum, None);
        assert_eq!(empty.hit_rate.value, None);
        assert_eq!(empty.penetration_rate.value, None);
        assert!(
            empty
                .common_context
                .rejection_reasons
                .iter()
                .all(|reason| reason.count == 0)
        );
        assert!(matches!(
            attempts_conversion_session_report(&database, None, "missing-session"),
            Err(AppError::SessionNotFound)
        ));
        let invalid = CommandError::from(AppError::InvalidAttemptsConversionWindow);
        assert_eq!(invalid.code, "invalid_window");
        assert!(!invalid.message.contains(':'));
    }
}
