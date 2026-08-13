use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, SystemTime},
};

use chrono::{Local, NaiveDateTime, TimeZone, Utc};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{
    battle_pace::{BattlePaceInput, resolve_battle_pace},
    error::AppError,
    models::{
        Battle, BattleOutcome, BattlePaceDestroyedScore, BattlePaceProvenance, BattlePaceReason,
        BattlePaceRecord, BattlePaceTeamSizes, DataQuality, LocalImportResult, ParserState,
        SourceKind, SourceStatus,
    },
    storage::{
        Database, ReplayFileState, ReplayUpsertOutcome, TEAM_RELATIVE_RECONCILIATION_BATCH_SIZE,
        TeamRelativeReconciliationCursor, TeamRelativeReconciliationOutcome,
        TeamRelativeReconciliationStatus,
    },
    team_relative::{TeamRelativeFactsV1, TeamRelativeParseInput, extract_team_relative_facts},
};

const REPLAY_MAGIC: u32 = 0x1134_3212;
const REPLAY_PARSER_VERSION: i64 = 7;
const FEATURE_SCHEMA_VERSION: i64 = 3;
const MAX_REPLAY_BYTES: u64 = 64 * 1024 * 1024;
const MAX_HEADER_BYTES: usize = 2 * 1024 * 1024;
const MAX_RESULTS_BYTES: usize = 8 * 1024 * 1024;
const MAX_REPLAY_BLOCKS: u32 = 16;
const MAX_FINAL_FRAGS: i64 = 1_000;
const MAX_LOG_TAIL_BYTES: u64 = 8 * 1024 * 1024;
const MAX_LOG_RECORD_BYTES: usize = 512 * 1024;
const HISTORY_DAYS: u64 = 90;
const HISTORY_LIMIT: usize = 500;
const MAX_TRACKED_FILES: usize = 2_048;
const MAX_DIRTY_FILES: usize = 256;
const MAX_PENDING_DELTAS: usize = 256;
const MAX_REPLAY_RETRIES: u8 = 5;
const SOURCE_CREDENTIAL_SERVICE: &str = "app.afterbattle.desktop.local-source";
const SOURCE_CREDENTIAL_USER: &str = "wot-root";

#[derive(Debug)]
struct ReplayMetadata {
    battle: Battle,
    client_version: Option<String>,
    pace: ReplayPaceMetadata,
}

#[derive(Debug, Clone, Default)]
struct ReplayPaceMetadata {
    battle_type_raw: Option<i64>,
    initial_team_sizes: Option<BattlePaceTeamSizes>,
    vehicle_teams: Option<HashMap<String, i64>>,
    extraction_error: Option<BattlePaceReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BattleResults {
    arena_unique_id: i64,
    wg_tank_id: Option<i64>,
    outcome: BattleOutcome,
    player_team: Option<i64>,
    winner_team_raw: Option<i64>,
    damage: Option<i64>,
    assist: Option<i64>,
    assist_spotting: Option<i64>,
    assist_tracking: Option<i64>,
    assist_stun: Option<i64>,
    blocked: Option<i64>,
    damage_received: Option<i64>,
    frags: Option<i64>,
    spots: Option<i64>,
    shots: Option<i64>,
    hits: Option<i64>,
    direct_enemy_hits: Option<i64>,
    direct_team_hits: Option<i64>,
    penetrations: Option<i64>,
    piercing_enemy_hits: Option<i64>,
    explosion_hits: Option<i64>,
    survived: Option<bool>,
    xp: Option<i64>,
    original_xp: Option<i64>,
    duration_seconds: Option<i64>,
    defense_points: Option<i64>,
    moving_avg_damage: Option<i64>,
    damage_rating: Option<i64>,
    pace_resolution: crate::models::BattlePaceResolution,
    parser_error_code: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BattleResultsError {
    InvalidShape,
}

impl BattleResultsError {
    fn code(self) -> &'static str {
        match self {
            Self::InvalidShape => "invalid_results_shape",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FinalFragsResolution {
    value: Option<i64>,
    parser_error_code: Option<&'static str>,
}

#[derive(Debug)]
struct ParsedReplay {
    metadata: ReplayMetadata,
    results: Option<BattleResults>,
    block_count: u32,
    parser_version: i64,
    parser_error_code: Option<&'static str>,
    file_state: ReplayFileState,
    team_relative_facts: TeamRelativeFactsV1,
}

impl ParsedReplay {
    #[cfg(test)]
    fn into_battle(self) -> (Battle, ReplayFileState, Option<String>) {
        let (battle, file_state, client_version, _) = self.into_import();
        (battle, file_state, client_version)
    }

    fn into_import(self) -> (Battle, ReplayFileState, Option<String>, TeamRelativeFactsV1) {
        let partial_pace = resolve_battle_pace(&BattlePaceInput {
            data_quality: DataQuality::Partial,
            feature_schema_version: None,
            battle_type_raw: self.metadata.pace.battle_type_raw,
            bonus_type_raw: None,
            gameplay_id: self.metadata.battle.gameplay_id.clone(),
            duration_seconds: None,
            finish_reason_raw: None,
            initial_team_sizes: self.metadata.pace.initial_team_sizes,
            destroyed_score: None,
            player_team: None,
            winner_team_raw: None,
            outcome: BattleOutcome::Unknown,
            extraction_error: self.metadata.pace.extraction_error,
            provenance: BattlePaceProvenance::ReplayMetadata,
        });
        let mut battle = self.metadata.battle;
        battle.parser_version = Some(self.parser_version);
        battle.parser_error_code = self.parser_error_code.map(str::to_owned);
        battle.battle_pace = BattlePaceRecord::from_resolution(&partial_pace);
        if let Some(results) = self.results {
            battle.arena_unique_id = Some(results.arena_unique_id);
            let metadata_tank_id = battle.wg_tank_id;
            battle.wg_tank_id = match (results.wg_tank_id, metadata_tank_id) {
                (Some(results_id), Some(metadata_id)) if results_id != metadata_id => {
                    battle.parser_error_code = Some("vehicle_id_conflict".into());
                    None
                }
                (Some(results_id), _) => Some(results_id),
                (None, metadata_id) => metadata_id,
            };
            battle.source_kind = SourceKind::Replay;
            battle.data_quality = DataQuality::Full;
            battle.feature_schema_version = Some(FEATURE_SCHEMA_VERSION);
            battle.data_completeness = Some("results".into());
            battle.replay_source = Some("replay_results".into());
            battle.outcome = results.outcome;
            battle.player_team = results.player_team;
            battle.winner_team_raw = results.winner_team_raw;
            battle.damage = results.damage;
            battle.assist = results.assist;
            battle.assist_spotting = results.assist_spotting;
            battle.assist_tracking = results.assist_tracking;
            battle.assist_stun = results.assist_stun;
            battle.blocked = results.blocked;
            battle.damage_received = results.damage_received;
            battle.frags = results.frags;
            battle.spots = results.spots;
            battle.shots = results.shots;
            battle.hits = results.hits;
            battle.direct_enemy_hits = results.direct_enemy_hits;
            battle.direct_team_hits = results.direct_team_hits;
            battle.penetrations = results.penetrations;
            battle.piercing_enemy_hits = results.piercing_enemy_hits;
            battle.explosion_hits = results.explosion_hits;
            battle.survived = results.survived;
            battle.xp = results.xp;
            battle.original_xp = results.original_xp;
            battle.duration_seconds = results.duration_seconds;
            battle.defense_points = results.defense_points;
            battle.moving_avg_damage = results.moving_avg_damage;
            battle.damage_rating = results.damage_rating;
            battle.battle_pace = BattlePaceRecord::from_resolution(&results.pace_resolution);
        }
        debug_assert_eq!(self.block_count as i64, self.file_state.block_count);
        (
            battle,
            self.file_state,
            self.metadata.client_version,
            self.team_relative_facts,
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
struct StatsSnapshot {
    battles: i64,
    wins: Option<i64>,
    survived: Option<i64>,
    damage: Option<i64>,
    assist: Option<i64>,
    blocked: Option<i64>,
    received: Option<i64>,
    frags: Option<i64>,
    spots: Option<i64>,
    shots: Option<i64>,
    hits: Option<i64>,
    penetrations: Option<i64>,
    xp: Option<i64>,
}

#[derive(Debug, Default)]
struct LogCursor {
    offset: u64,
    prefix_hash: Vec<u8>,
    carry: Vec<u8>,
}

#[derive(Debug, Clone)]
struct PendingDelta {
    vehicle: String,
    previous: StatsSnapshot,
    next: StatsSnapshot,
    battle_count: i64,
    observed_at: i64,
}

#[derive(Debug, Clone, Copy)]
struct RetryState {
    stamp: (u64, SystemTime),
    attempts: u8,
    next_retry: SystemTime,
}

#[derive(Clone)]
pub struct LocalTracker {
    database: Database,
    root: Arc<RwLock<Option<PathBuf>>>,
    paused: Arc<AtomicBool>,
    status: Arc<Mutex<SourceStatus>>,
    snapshots: Arc<Mutex<HashMap<String, StatsSnapshot>>>,
    log_cursor: Arc<Mutex<LogCursor>>,
    pending_deltas: Arc<Mutex<Vec<PendingDelta>>>,
    stable_files: Arc<Mutex<HashMap<PathBuf, (u64, SystemTime)>>>,
    processed_files: Arc<Mutex<HashMap<PathBuf, (u64, SystemTime)>>>,
    dirty_files: Arc<Mutex<HashSet<PathBuf>>>,
    retry_files: Arc<Mutex<HashMap<PathBuf, RetryState>>>,
    operation_lock: Arc<Mutex<()>>,
    team_relative_cursor: Arc<Mutex<Option<TeamRelativeReconciliationCursor>>>,
    team_relative_done: Arc<AtomicBool>,
    team_relative_status: Arc<Mutex<TeamRelativeReconciliationStatus>>,
    team_relative_fingerprint_index: Arc<Mutex<Option<HashMap<String, PathBuf>>>>,
    challenge_last_error_code: Arc<RwLock<Option<String>>>,
}

impl std::fmt::Debug for LocalTracker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalTracker").finish_non_exhaustive()
    }
}

impl LocalTracker {
    pub fn new(database: Database, challenge_last_error_code: Arc<RwLock<Option<String>>>) -> Self {
        let legacy = database.get_setting("wot_root").ok().flatten();
        let configured = load_source_root()
            .or_else(|| legacy.clone())
            .map(PathBuf::from);
        if let Some(path) = legacy {
            let _ = store_source_root(&path);
            let _ = database.remove_setting("wot_root");
        }
        let tracker = Self {
            database,
            root: Arc::new(RwLock::new(configured)),
            paused: Arc::new(AtomicBool::new(false)),
            status: Arc::new(Mutex::new(SourceStatus::default())),
            snapshots: Arc::new(Mutex::new(HashMap::new())),
            log_cursor: Arc::new(Mutex::new(LogCursor::default())),
            pending_deltas: Arc::new(Mutex::new(Vec::new())),
            stable_files: Arc::new(Mutex::new(HashMap::new())),
            processed_files: Arc::new(Mutex::new(HashMap::new())),
            dirty_files: Arc::new(Mutex::new(HashSet::new())),
            retry_files: Arc::new(Mutex::new(HashMap::new())),
            operation_lock: Arc::new(Mutex::new(())),
            team_relative_cursor: Arc::new(Mutex::new(None)),
            team_relative_done: Arc::new(AtomicBool::new(false)),
            team_relative_status: Arc::new(Mutex::new(TeamRelativeReconciliationStatus::default())),
            team_relative_fingerprint_index: Arc::new(Mutex::new(None)),
            challenge_last_error_code,
        };
        tracker.refresh_status();
        tracker.spawn_worker();
        tracker
    }

    pub fn configure(&self, root: &str) -> Result<SourceStatus, AppError> {
        let canonical = validate_root(Path::new(root))?;
        {
            let _operation = self.operation_lock.lock().map_err(|_| AppError::Tracker)?;
            store_source_root(&canonical.to_string_lossy())?;
            self.reset_transient_state()?;
            *self.root.write().map_err(|_| AppError::Tracker)? = Some(canonical);
        }
        self.paused.store(false, Ordering::Relaxed);
        self.refresh_status();
        let _ = self.reconcile(false);
        Ok(self.status())
    }

    pub(crate) fn configured_root(&self) -> Option<PathBuf> {
        self.root
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn clear_configuration(&self) -> Result<(), AppError> {
        let _guard = self.operation_lock.lock().map_err(|_| AppError::Tracker)?;
        delete_source_root()?;
        *self.root.write().map_err(|_| AppError::Tracker)? = None;
        self.snapshots
            .lock()
            .map_err(|_| AppError::Tracker)?
            .clear();
        self.pending_deltas
            .lock()
            .map_err(|_| AppError::Tracker)?
            .clear();
        *self.log_cursor.lock().map_err(|_| AppError::Tracker)? = LogCursor::default();
        self.stable_files
            .lock()
            .map_err(|_| AppError::Tracker)?
            .clear();
        self.processed_files
            .lock()
            .map_err(|_| AppError::Tracker)?
            .clear();
        self.dirty_files
            .lock()
            .map_err(|_| AppError::Tracker)?
            .clear();
        self.retry_files
            .lock()
            .map_err(|_| AppError::Tracker)?
            .clear();
        *self
            .team_relative_cursor
            .lock()
            .map_err(|_| AppError::Tracker)? = None;
        self.team_relative_done.store(false, Ordering::Relaxed);
        *self
            .team_relative_status
            .lock()
            .map_err(|_| AppError::Tracker)? = TeamRelativeReconciliationStatus::default();
        *self
            .team_relative_fingerprint_index
            .lock()
            .map_err(|_| AppError::Tracker)? = None;
        *self.status.lock().map_err(|_| AppError::Tracker)? = SourceStatus::default();
        Ok(())
    }

    pub fn pause(&self) -> SourceStatus {
        self.paused.store(true, Ordering::Relaxed);
        self.refresh_status();
        self.status()
    }
    pub fn resume(&self) -> SourceStatus {
        self.paused.store(false, Ordering::Relaxed);
        self.refresh_status();
        let _ = self.reconcile(false);
        self.status()
    }
    pub fn status(&self) -> SourceStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn import_history(&self) -> Result<LocalImportResult, AppError> {
        self.reconcile(true)
    }

    fn reset_transient_state(&self) -> Result<(), AppError> {
        self.snapshots
            .lock()
            .map_err(|_| AppError::Tracker)?
            .clear();
        self.pending_deltas
            .lock()
            .map_err(|_| AppError::Tracker)?
            .clear();
        *self.log_cursor.lock().map_err(|_| AppError::Tracker)? = LogCursor::default();
        self.stable_files
            .lock()
            .map_err(|_| AppError::Tracker)?
            .clear();
        self.processed_files
            .lock()
            .map_err(|_| AppError::Tracker)?
            .clear();
        self.dirty_files
            .lock()
            .map_err(|_| AppError::Tracker)?
            .clear();
        self.retry_files
            .lock()
            .map_err(|_| AppError::Tracker)?
            .clear();
        *self
            .team_relative_cursor
            .lock()
            .map_err(|_| AppError::Tracker)? = None;
        self.team_relative_done.store(false, Ordering::Relaxed);
        *self
            .team_relative_status
            .lock()
            .map_err(|_| AppError::Tracker)? = TeamRelativeReconciliationStatus::default();
        *self
            .team_relative_fingerprint_index
            .lock()
            .map_err(|_| AppError::Tracker)? = None;
        Ok(())
    }

    pub fn detect_installations() -> Vec<String> {
        let mut candidates = Vec::new();
        for path in [
            r"C:\Games\World_of_Tanks_EU",
            r"C:\Games\World_of_Tanks",
            r"C:\Program Files (x86)\World_of_Tanks_EU",
            r"C:\Program Files\World_of_Tanks_EU",
        ] {
            if validate_root(Path::new(path)).is_ok() {
                candidates.push(path.to_owned());
            }
        }
        candidates
    }

    fn refresh_status(&self) {
        let root = self.root.read().ok().and_then(|r| r.clone());
        let paused = self.paused.load(Ordering::Relaxed);
        let mut status = self.status.lock().unwrap_or_else(|e| e.into_inner());
        status.configured = root.is_some();
        status.active = root.is_some() && !paused;
        status.paused = paused;
        status.game_root_display = root
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|v| v.to_string_lossy().into_owned());
        if root.is_some() && status.message.is_none() {
            status.parser_state = ParserState::Waiting;
        }
    }

    fn spawn_worker(&self) {
        let tracker = self.clone();
        thread::Builder::new()
            .name("afterbattle-local-tracker".into())
            .spawn(move || {
                let (tx, rx) = std::sync::mpsc::sync_channel::<notify::Result<notify::Event>>(64);
                let make_watcher = || {
                    let event_tx = tx.clone();
                    notify::recommended_watcher(move |event| {
                        let _ = event_tx.try_send(event);
                    })
                    .ok()
                };
                let mut watcher: Option<RecommendedWatcher> = None;
                let mut watched: Option<PathBuf> = None;
                loop {
                    let root = tracker.root.read().ok().and_then(|r| r.clone());
                    if root != watched {
                        drop(watcher.take());
                        watcher = make_watcher();
                        if let (Some(w), Some(new)) = (&mut watcher, &root) {
                            let _ = w.watch(new, RecursiveMode::NonRecursive);
                            let _ = w.watch(&new.join("replays"), RecursiveMode::NonRecursive);
                        }
                        watched = root;
                    }
                    let mut events = Vec::new();
                    if let Ok(event) = rx.recv_timeout(Duration::from_secs(30)) {
                        events.push(event);
                    }
                    while let Ok(event) = rx.try_recv() {
                        events.push(event);
                    }
                    for event in events.into_iter().flatten() {
                        for path in event.paths {
                            if !path.extension().is_some_and(|extension| {
                                extension.eq_ignore_ascii_case("wotreplay")
                            }) {
                                continue;
                            }
                            let Ok(path) = fs::canonicalize(path) else {
                                continue;
                            };
                            if let Ok(mut dirty) = tracker.dirty_files.lock() {
                                if dirty.len() >= MAX_DIRTY_FILES && !dirty.contains(&path) {
                                    dirty.clear();
                                }
                                dirty.insert(path.clone());
                            }
                            if let Ok(mut stable) = tracker.stable_files.lock() {
                                stable.remove(&path);
                            }
                            if let Ok(mut processed) = tracker.processed_files.lock() {
                                processed.remove(&path);
                            }
                            if let Ok(mut retries) = tracker.retry_files.lock() {
                                retries.remove(&path);
                            }
                            tracker.team_relative_done.store(false, Ordering::Relaxed);
                            if let Ok(mut cursor) = tracker.team_relative_cursor.lock() {
                                *cursor = None;
                            }
                            if let Ok(mut index) = tracker.team_relative_fingerprint_index.lock() {
                                *index = None;
                            }
                        }
                    }
                    if !tracker.paused.load(Ordering::Relaxed) {
                        if let Err(error) = tracker.reconcile(false) {
                            let mut s = tracker.status.lock().unwrap_or_else(|e| e.into_inner());
                            s.parser_state = ParserState::Error;
                            s.message = Some(error.to_string());
                            s.partial_mode = true;
                        }
                        let _ = tracker
                            .database
                            .auto_end_stale(tracker.database.inactivity_minutes().unwrap_or(60));
                    }
                }
            })
            .ok();
    }

    fn reconcile(&self, history: bool) -> Result<LocalImportResult, AppError> {
        if self.paused.load(Ordering::Relaxed) {
            return Ok(LocalImportResult {
                scanned: 0,
                imported: 0,
                duplicates: 0,
                partial: 0,
            });
        }
        let _operation = self.operation_lock.lock().map_err(|_| AppError::Tracker)?;
        let root = self
            .root
            .read()
            .map_err(|_| AppError::Tracker)?
            .clone()
            .ok_or(AppError::NotConfigured)?;
        let root = validate_root(&root)?;
        let replay_dir = fs::canonicalize(root.join("replays"))?;
        prune_file_cache(&self.stable_files)?;
        prune_file_cache(&self.processed_files)?;
        if self
            .retry_files
            .lock()
            .map_err(|_| AppError::Tracker)?
            .len()
            > MAX_TRACKED_FILES
        {
            self.retry_files
                .lock()
                .map_err(|_| AppError::Tracker)?
                .clear();
        }
        let stale_source_keys = HashSet::<String>::new();
        let mut files = fs::read_dir(&replay_dir)?
            .filter_map(Result::ok)
            .take(5_000)
            .filter(|entry| {
                entry
                    .file_type()
                    .is_ok_and(|kind| kind.is_file() && !kind.is_symlink())
            })
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("wotreplay"))
            })
            .collect::<Vec<_>>();
        files.sort_by_key(|p| {
            fs::metadata(p)
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH)
        });
        let now = SystemTime::now();
        let mut replay_still_stabilizing = false;
        if history {
            files.retain(|p| {
                fs::metadata(p)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| now.duration_since(t).ok())
                    .is_some_and(|age| age <= Duration::from_secs(HISTORY_DAYS * 86400))
            });
            if files.len() > HISTORY_LIMIT {
                files = files.split_off(files.len() - HISTORY_LIMIT);
            }
        } else {
            replay_still_stabilizing = files.iter().any(|path| {
                fs::metadata(path)
                    .and_then(|metadata| metadata.modified())
                    .ok()
                    .and_then(|modified| now.duration_since(modified).ok())
                    .is_some_and(|age| age < Duration::from_secs(2))
            });
            let processed_files = self.processed_files.lock().map_err(|_| AppError::Tracker)?;
            files.retain(|p| {
                let needs_parser_refresh = stale_source_keys
                    .contains(&hash_text(&p.to_string_lossy().to_ascii_lowercase()));
                let Ok(metadata) = fs::metadata(p) else {
                    return false;
                };
                let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                let stamp = (metadata.len(), modified);
                let already_processed = fs::canonicalize(p)
                    .ok()
                    .is_some_and(|safe_path| processed_files.get(&safe_path) == Some(&stamp));
                needs_parser_refresh
                    || (!already_processed
                        && now.duration_since(modified).is_ok_and(|age| {
                            age >= Duration::from_secs(2) && age <= Duration::from_secs(15 * 60)
                        }))
            });
            drop(processed_files);
            if files.len() > 20 {
                files = files.split_off(files.len() - 20);
            }
        }
        let mut result = LocalImportResult {
            scanned: files.len(),
            imported: 0,
            duplicates: 0,
            partial: 0,
        };
        for path in files {
            let Ok(safe_path) = fs::canonicalize(&path) else {
                continue;
            };
            self.dirty_files
                .lock()
                .map_err(|_| AppError::Tracker)?
                .remove(&safe_path);
            if !safe_path.starts_with(&replay_dir) {
                continue;
            }
            let Ok(metadata) = fs::metadata(&safe_path) else {
                continue;
            };
            let stamp = (
                metadata.len(),
                metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            );
            let needs_parser_refresh = stale_source_keys.contains(&hash_text(
                &safe_path.to_string_lossy().to_ascii_lowercase(),
            ));
            if self
                .processed_files
                .lock()
                .map_err(|_| AppError::Tracker)?
                .get(&safe_path)
                == Some(&stamp)
                && !needs_parser_refresh
            {
                continue;
            }
            if !history {
                let mut stable = self.stable_files.lock().map_err(|_| AppError::Tracker)?;
                if stable.insert(safe_path.clone(), stamp) != Some(stamp) {
                    replay_still_stabilizing = true;
                    continue;
                }
                drop(stable);
                let mut retries = self.retry_files.lock().map_err(|_| AppError::Tracker)?;
                if let Some(retry) = retries.get(&safe_path).copied() {
                    if retry.stamp != stamp {
                        retries.remove(&safe_path);
                    } else if retry.attempts >= MAX_REPLAY_RETRIES
                        || SystemTime::now() < retry.next_retry
                    {
                        continue;
                    }
                }
            }
            match parse_replay_file(&safe_path) {
                Ok(parsed) => {
                    self.retry_files
                        .lock()
                        .map_err(|_| AppError::Tracker)?
                        .remove(&safe_path);
                    let (mut replay, file_state, client_version, team_relative_facts) =
                        parsed.into_import();
                    if !is_random(&replay.battle_type) {
                        self.processed_files
                            .lock()
                            .map_err(|_| AppError::Tracker)?
                            .insert(safe_path, stamp);
                        continue;
                    }
                    if history
                        && replay.battle_time
                            < Utc::now().timestamp_millis() - HISTORY_DAYS as i64 * 86_400_000
                    {
                        self.processed_files
                            .lock()
                            .map_err(|_| AppError::Tracker)?
                            .insert(safe_path, stamp);
                        continue;
                    }
                    match self.database.upsert_replay_with_team_relative_facts(
                        &mut replay,
                        &file_state,
                        !history,
                        Some(&team_relative_facts),
                    )? {
                        ReplayUpsertOutcome::Inserted | ReplayUpsertOutcome::Updated => {
                            result.imported += 1;
                            if replay.data_quality == DataQuality::Partial {
                                result.partial += 1;
                            } else if self
                                .database
                                .process_battle_for_active_challenge(&replay.arena_id)
                                .is_err()
                            {
                                *self
                                    .challenge_last_error_code
                                    .write()
                                    .unwrap_or_else(std::sync::PoisonError::into_inner) =
                                    Some("challenge_progress_failed".to_owned());
                            }
                        }
                        ReplayUpsertOutcome::Duplicate => result.duplicates += 1,
                    }
                    let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
                    s.last_replay_at = Some(replay.battle_time);
                    s.client_version = client_version.or(s.client_version.clone());
                    self.processed_files
                        .lock()
                        .map_err(|_| AppError::Tracker)?
                        .insert(safe_path, stamp);
                }
                Err(AppError::ReplayIncomplete) => {
                    replay_still_stabilizing = true;
                    if !history {
                        self.note_replay_retry(&safe_path, stamp)?;
                    }
                }
                Err(_) => {
                    if !history {
                        self.note_replay_retry(&safe_path, stamp)?;
                    }
                    let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
                    s.message = Some("replay_parse_failed".into());
                }
            }
        }
        if !history && !self.team_relative_done.load(Ordering::Relaxed) {
            let status = self.reconcile_team_relative_batch(&replay_dir)?;
            *self
                .team_relative_status
                .lock()
                .map_err(|_| AppError::Tracker)? = status;
        }
        let log_parser_state = self.process_log(&root)?;
        if !replay_still_stabilizing {
            self.correlate_pending()?;
        }
        let replay_results_ready = self
            .database
            .recent_battles(1)?
            .first()
            .is_some_and(|battle| battle.replay_source.as_deref() == Some("replay_results"));
        let parser_state = if replay_results_ready {
            ParserState::Ready
        } else {
            log_parser_state
        };
        let mut s = self.status.lock().unwrap_or_else(|e| e.into_inner());
        s.configured = true;
        s.active = true;
        s.paused = false;
        s.partial_mode = parser_state != ParserState::Ready;
        if s.parser_state != ParserState::Error {
            s.parser_state = parser_state;
        }
        if s.parser_state == ParserState::Ready {
            s.message = None;
        }
        Ok(result)
    }

    fn reconcile_team_relative_batch(
        &self,
        replay_dir: &Path,
    ) -> Result<TeamRelativeReconciliationStatus, AppError> {
        fn increment(counter: &mut usize) -> Result<(), AppError> {
            *counter = counter.checked_add(1).ok_or(AppError::Tracker)?;
            Ok(())
        }

        let cursor = self
            .team_relative_cursor
            .lock()
            .map_err(|_| AppError::Tracker)?
            .clone();
        let mut candidates = self
            .database
            .team_relative_reconciliation_candidates(cursor.as_ref())?;
        let has_more = candidates.len() > TEAM_RELATIVE_RECONCILIATION_BATCH_SIZE;
        candidates.truncate(TEAM_RELATIVE_RECONCILIATION_BATCH_SIZE);

        let wanted = candidates
            .iter()
            .map(|candidate| candidate.source_path_key.as_str())
            .collect::<HashSet<_>>();
        let mut sources = HashMap::with_capacity(wanted.len());
        for entry in fs::read_dir(replay_dir)?.filter_map(Result::ok).take(5_000) {
            if !entry
                .file_type()
                .is_ok_and(|kind| kind.is_file() && !kind.is_symlink())
            {
                continue;
            }
            let path = entry.path();
            if !path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("wotreplay"))
            {
                continue;
            }
            let Ok(safe_path) = fs::canonicalize(path) else {
                continue;
            };
            if !safe_path.starts_with(replay_dir) {
                continue;
            }
            let source_key = hash_text(&safe_path.to_string_lossy().to_ascii_lowercase());
            if wanted.contains(source_key.as_str()) {
                sources.insert(source_key, safe_path);
            }
        }
        if sources.len() < wanted.len() && !candidates.is_empty() {
            let mut guard = self
                .team_relative_fingerprint_index
                .lock()
                .map_err(|_| AppError::Tracker)?;
            if guard.is_none() {
                let mut paths = fs::read_dir(replay_dir)?
                    .filter_map(Result::ok)
                    .take(5_000)
                    .filter(|entry| {
                        entry
                            .file_type()
                            .is_ok_and(|kind| kind.is_file() && !kind.is_symlink())
                    })
                    .map(|entry| entry.path())
                    .filter(|path| {
                        path.extension()
                            .is_some_and(|extension| extension.eq_ignore_ascii_case("wotreplay"))
                    })
                    .filter_map(|path| fs::canonicalize(path).ok())
                    .filter(|path| path.starts_with(replay_dir))
                    .collect::<Vec<_>>();
                paths.sort();
                let mut index = HashMap::with_capacity(paths.len());
                for path in paths {
                    let Ok(metadata) = fs::metadata(&path) else {
                        continue;
                    };
                    if metadata.len() > MAX_REPLAY_BYTES {
                        continue;
                    }
                    let Ok(mut file) = File::open(&path) else {
                        continue;
                    };
                    let Ok(fingerprint) = hash_replay_file(&mut file, metadata.len()) else {
                        continue;
                    };
                    index.entry(fingerprint).or_insert(path);
                }
                *guard = Some(index);
            }
            if let Some(index) = guard.as_ref() {
                for candidate in &candidates {
                    if !sources.contains_key(&candidate.source_path_key)
                        && let Some(path) = index.get(&candidate.content_fingerprint)
                    {
                        sources.insert(candidate.source_path_key.clone(), path.clone());
                    }
                }
            }
        }

        let mut status = TeamRelativeReconciliationStatus {
            scanned: candidates.len(),
            done: !has_more,
            ..Default::default()
        };
        for candidate in &candidates {
            let Some(path) = sources.get(&candidate.source_path_key) else {
                increment(&mut status.skipped_no_source)?;
                continue;
            };
            let parsed = match parse_replay_file(path) {
                Ok(parsed) => parsed,
                Err(_) => {
                    increment(&mut status.errors)?;
                    continue;
                }
            };
            let (battle, file_state, _, facts) = parsed.into_import();
            if battle.data_quality != DataQuality::Full {
                increment(&mut status.partial)?;
                continue;
            }
            let unsupported = facts.common_reason.is_some();
            match self.database.reconcile_team_relative_candidate(
                candidate,
                &battle,
                &file_state,
                &facts,
            ) {
                Ok(TeamRelativeReconciliationOutcome::Enriched) => {
                    increment(&mut status.enriched)?;
                    if unsupported {
                        increment(&mut status.unsupported)?;
                    }
                }
                Ok(TeamRelativeReconciliationOutcome::AlreadyCurrent) => {
                    increment(&mut status.already_current)?;
                }
                Ok(TeamRelativeReconciliationOutcome::Conflict) => {
                    increment(&mut status.conflicts)?;
                }
                Err(_) => increment(&mut status.errors)?,
            }
        }
        let last_cursor = candidates
            .last()
            .map(|candidate| TeamRelativeReconciliationCursor {
                battle_time: candidate.battle_time,
                battle_id: candidate.battle_id.clone(),
            });
        if has_more {
            status.next_cursor = last_cursor.clone();
        }
        if let Some(last_cursor) = last_cursor {
            *self
                .team_relative_cursor
                .lock()
                .map_err(|_| AppError::Tracker)? = Some(last_cursor);
        }
        self.team_relative_done.store(!has_more, Ordering::Relaxed);
        Ok(status)
    }

    #[cfg(test)]
    fn team_relative_reconciliation_status(&self) -> TeamRelativeReconciliationStatus {
        self.team_relative_status
            .lock()
            .map(|status| status.clone())
            .unwrap_or_default()
    }

    fn note_replay_retry(&self, path: &Path, stamp: (u64, SystemTime)) -> Result<(), AppError> {
        let mut retries = self.retry_files.lock().map_err(|_| AppError::Tracker)?;
        let attempts = retries
            .get(path)
            .filter(|retry| retry.stamp == stamp)
            .map_or(1, |retry| retry.attempts.saturating_add(1));
        let delay_seconds = 1_u64 << u32::from(attempts.min(5));
        retries.insert(
            path.to_path_buf(),
            RetryState {
                stamp,
                attempts,
                next_retry: SystemTime::now() + Duration::from_secs(delay_seconds),
            },
        );
        Ok(())
    }

    fn process_log(&self, root: &Path) -> Result<ParserState, AppError> {
        let path = root.join("python.log");
        if !path.is_file() {
            return Ok(ParserState::ReplayOnly);
        }
        if fs::symlink_metadata(&path)?.file_type().is_symlink() {
            return Err(AppError::InvalidGameDirectory);
        }
        let safe_path = fs::canonicalize(&path)?;
        if !safe_path.starts_with(root) || !safe_path.is_file() {
            return Err(AppError::InvalidGameDirectory);
        }

        let mut file = File::open(&safe_path)?;
        let len = file.metadata()?.len();
        let prefix_hash = prefix_hash(&mut file)?;
        let (offset, reset) = {
            let cursor = self.log_cursor.lock().map_err(|_| AppError::Tracker)?;
            (
                cursor.offset,
                cursor.prefix_hash.is_empty()
                    || cursor.prefix_hash != prefix_hash
                    || len < cursor.offset,
            )
        };

        if reset || len.saturating_sub(offset) > MAX_LOG_TAIL_BYTES {
            let start = len.saturating_sub(MAX_LOG_TAIL_BYTES);
            let bytes = read_bounded_range(&mut file, start, len - start, MAX_LOG_TAIL_BYTES)?;
            self.snapshots
                .lock()
                .map_err(|_| AppError::Tracker)?
                .clear();
            self.pending_deltas
                .lock()
                .map_err(|_| AppError::Tracker)?
                .clear();
            let (_, parsed) = self.consume_log_lines(&bytes, false, start > 0)?;
            let mut cursor = self.log_cursor.lock().map_err(|_| AppError::Tracker)?;
            cursor.offset = len;
            cursor.prefix_hash = prefix_hash;
            cursor.carry.clear();
            return Ok(if parsed > 0 {
                ParserState::Ready
            } else {
                ParserState::Waiting
            });
        }

        if len == offset {
            return Ok(self
                .status
                .lock()
                .map(|status| status.parser_state.clone())
                .unwrap_or(ParserState::Waiting));
        }

        let mut bytes = {
            let mut cursor = self.log_cursor.lock().map_err(|_| AppError::Tracker)?;
            std::mem::take(&mut cursor.carry)
        };
        bytes.extend(read_bounded_range(
            &mut file,
            offset,
            len - offset,
            MAX_LOG_TAIL_BYTES,
        )?);
        let complete_len = bytes
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |position| position + 1);
        let carry = bytes.split_off(complete_len);
        let (markers, parsed) = self.consume_log_lines(&bytes, true, false)?;
        {
            let mut cursor = self.log_cursor.lock().map_err(|_| AppError::Tracker)?;
            cursor.offset = len;
            cursor.prefix_hash = prefix_hash;
            cursor.carry = if carry.len() <= MAX_LOG_RECORD_BYTES {
                carry
            } else {
                Vec::new()
            };
        }
        if markers > 0 && parsed == 0 {
            let mut status = self
                .status
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            status.message = Some("unsupported_session_stats_format".into());
            return Ok(ParserState::Unsupported);
        }
        if parsed > 0 {
            return Ok(ParserState::Ready);
        }
        Ok(self
            .status
            .lock()
            .map(|status| status.parser_state.clone())
            .unwrap_or(ParserState::Waiting))
    }

    fn consume_log_lines(
        &self,
        bytes: &[u8],
        correlate: bool,
        skip_first_partial: bool,
    ) -> Result<(usize, usize), AppError> {
        let text = String::from_utf8_lossy(bytes);
        let mut markers = 0;
        let mut parsed = 0;
        for (index, line) in text.lines().enumerate() {
            if skip_first_partial && index == 0 {
                continue;
            }
            if !line.to_ascii_lowercase().contains("sessionstats") {
                continue;
            }
            markers += 1;
            if line.len() > MAX_LOG_RECORD_BYTES {
                continue;
            }
            let Ok(stats) = parse_session_stats(line) else {
                continue;
            };
            parsed += 1;
            for (vehicle, next) in stats.into_iter().take(1024) {
                if vehicle.is_empty() {
                    continue;
                }
                let previous = {
                    let mut snapshots = self.snapshots.lock().map_err(|_| AppError::Tracker)?;
                    let previous = snapshots.get(&vehicle).cloned();
                    if previous
                        .as_ref()
                        .is_none_or(|old| next.battles >= old.battles)
                    {
                        snapshots.insert(vehicle.clone(), next.clone());
                    }
                    previous
                };
                let Some(previous) = previous else { continue };
                let battle_count = next.battles.saturating_sub(previous.battles);
                if correlate && battle_count > 0 && battle_count <= 100 {
                    let mut pending = self.pending_deltas.lock().map_err(|_| AppError::Tracker)?;
                    if pending.len() >= MAX_PENDING_DELTAS {
                        pending.remove(0);
                    }
                    pending.push(PendingDelta {
                        vehicle,
                        previous,
                        next,
                        battle_count,
                        observed_at: Utc::now().timestamp_millis(),
                    });
                }
            }
        }
        Ok((markers, parsed))
    }

    fn correlate_pending(&self) -> Result<(), AppError> {
        let now = Utc::now().timestamp_millis();
        let deltas = {
            let mut pending = self.pending_deltas.lock().map_err(|_| AppError::Tracker)?;
            std::mem::take(&mut *pending)
        };
        let mut waiting = Vec::new();
        for delta in deltas.into_iter().take(256) {
            if now.saturating_sub(delta.observed_at) > 10 * 60_000 {
                continue;
            }
            let candidates = self.database.pending_replays_between(
                &delta.vehicle,
                delta.observed_at - 30 * 60_000,
                delta.observed_at + 5 * 60_000,
            )?;
            if candidates.is_empty() {
                waiting.push(delta);
            } else if delta.battle_count == 1 && candidates.len() == 1 {
                let battle = &candidates[0];
                let values = delta_battle(battle, &delta.previous, &delta.next);
                self.database
                    .enrich_battle(&battle.arena_id, &values, DataQuality::Full)?;
            } else {
                for battle in candidates.iter().take(100) {
                    self.database.enrich_battle(
                        &battle.arena_id,
                        battle,
                        DataQuality::Ambiguous,
                    )?;
                }
            }
        }
        *self.pending_deltas.lock().map_err(|_| AppError::Tracker)? = waiting;
        Ok(())
    }
}

fn prune_file_cache(cache: &Mutex<HashMap<PathBuf, (u64, SystemTime)>>) -> Result<(), AppError> {
    let mut cache = cache.lock().map_err(|_| AppError::Tracker)?;
    cache.retain(|path, _| path.exists());
    if cache.len() > MAX_TRACKED_FILES {
        cache.clear();
    }
    Ok(())
}

fn prefix_hash(file: &mut File) -> Result<Vec<u8>, AppError> {
    file.seek(SeekFrom::Start(0))?;
    let mut prefix = Vec::with_capacity(64);
    file.by_ref().take(64).read_to_end(&mut prefix)?;
    Ok(Sha256::digest(prefix).to_vec())
}

fn read_bounded_range(
    file: &mut File,
    start: u64,
    length: u64,
    limit: u64,
) -> Result<Vec<u8>, AppError> {
    if length > limit {
        return Err(AppError::LogRecordTooLarge);
    }
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::with_capacity(length as usize);
    file.by_ref().take(length).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != length {
        return Err(AppError::ReplayIncomplete);
    }
    Ok(bytes)
}

fn source_credential() -> Result<keyring::Entry, AppError> {
    keyring::Entry::new(SOURCE_CREDENTIAL_SERVICE, SOURCE_CREDENTIAL_USER)
        .map_err(|_| AppError::Credential)
}

fn load_source_root() -> Option<String> {
    source_credential().ok()?.get_password().ok()
}

fn store_source_root(path: &str) -> Result<(), AppError> {
    source_credential()?
        .set_password(path)
        .map_err(|_| AppError::Credential)
}

fn delete_source_root() -> Result<(), AppError> {
    match source_credential()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err(AppError::Credential),
    }
}

fn validate_root(path: &Path) -> Result<PathBuf, AppError> {
    let root = fs::canonicalize(path).map_err(|_| AppError::InvalidGameDirectory)?;
    let has_executable = root.join("WorldOfTanks.exe").is_file()
        || root.join("win64").join("WorldOfTanks.exe").is_file();
    if !root.is_dir() || !root.join("replays").is_dir() || !has_executable {
        return Err(AppError::InvalidGameDirectory);
    }
    let replays =
        fs::canonicalize(root.join("replays")).map_err(|_| AppError::InvalidGameDirectory)?;
    if !replays.starts_with(&root) {
        return Err(AppError::InvalidGameDirectory);
    }
    Ok(root)
}

fn parse_replay_file(path: &Path) -> Result<ParsedReplay, AppError> {
    let file_metadata = fs::metadata(path)?;
    let file_size = file_metadata.len();
    if file_size > MAX_REPLAY_BYTES {
        return Err(AppError::ReplayTooLarge);
    }
    if file_size < 12 {
        return Err(AppError::ReplayIncomplete);
    }
    let mut file = File::open(path)?;
    let magic = read_replay_u32(&mut file)?;
    if magic != REPLAY_MAGIC {
        return Err(AppError::InvalidReplay);
    }
    let block_count = read_replay_u32(&mut file)?;
    if block_count == 0 || block_count > MAX_REPLAY_BLOCKS {
        return Err(AppError::InvalidReplay);
    }
    let mut json_blocks = Vec::with_capacity(usize::min(block_count as usize, 2));
    for index in 0..block_count {
        let block_length = read_replay_u32(&mut file)? as usize;
        let limit = if index == 0 {
            MAX_HEADER_BYTES
        } else {
            MAX_RESULTS_BYTES
        };
        if block_length == 0 || block_length > limit {
            return Err(AppError::InvalidReplay);
        }
        let position = file.stream_position()?;
        let end = position
            .checked_add(block_length as u64)
            .ok_or(AppError::InvalidReplay)?;
        if end > file_size {
            return Err(AppError::ReplayIncomplete);
        }
        if index < 2 {
            let mut block = vec![0_u8; block_length];
            file.read_exact(&mut block)?;
            json_blocks.push(block);
        } else {
            file.seek(SeekFrom::Start(end))?;
        }
    }
    let metadata_json: Value =
        serde_json::from_slice(json_blocks.first().ok_or(AppError::ReplayIncomplete)?)
            .map_err(|_| AppError::InvalidReplay)?;
    let client_version = text(
        &metadata_json,
        &["clientVersionFromXml", "clientVersion", "version"],
    );
    let mut battle =
        replay_from_metadata(String::new(), &metadata_json, file_metadata.modified().ok())?;
    battle.game_version = client_version.clone();
    battle.arena_id = provisional_battle_id(&battle);
    let pace_metadata = parse_replay_pace_metadata(&metadata_json);

    let (results, parser_error_code, results_value) = if let Some(results_json) = json_blocks.get(1)
    {
        match serde_json::from_slice::<Value>(results_json) {
            Ok(value) => match parse_battle_results(&value, &pace_metadata, &battle) {
                Ok(results) => {
                    let parser_error_code = results.parser_error_code;
                    (Some(results), parser_error_code, Some(value))
                }
                Err(error) => (None, Some(error.code()), Some(value)),
            },
            Err(_) => (None, Some("invalid_results_json"), None),
        }
    } else {
        (None, None, None)
    };
    let team_relative_facts = extract_team_relative_facts(&TeamRelativeParseInput {
        data_quality: if results.is_some() {
            DataQuality::Full
        } else {
            DataQuality::Partial
        },
        data_completeness: results.as_ref().map(|_| "results"),
        replay_source: Some(if results.is_some() {
            "replay_results"
        } else {
            "replay_metadata"
        }),
        parser_version: Some(REPLAY_PARSER_VERSION),
        feature_schema_version: results.as_ref().map(|_| FEATURE_SCHEMA_VERSION),
        metadata: &metadata_json,
        results: results_value.as_ref(),
        canonical_damage: results.as_ref().and_then(|results| results.damage),
        canonical_frags: results.as_ref().and_then(|results| results.frags),
        canonical_original_xp: results.as_ref().and_then(|results| results.original_xp),
    });

    let content_fingerprint = hash_replay_file(&mut file, file_size)?;
    let source_path_key = hash_text(&path.to_string_lossy().to_ascii_lowercase());
    let file_mtime_ms = file_metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
        .unwrap_or(0);
    Ok(ParsedReplay {
        metadata: ReplayMetadata {
            battle,
            client_version,
            pace: pace_metadata,
        },
        results,
        block_count,
        parser_version: REPLAY_PARSER_VERSION,
        parser_error_code,
        file_state: ReplayFileState {
            source_path_key,
            file_size: i64::try_from(file_size).map_err(|_| AppError::ReplayTooLarge)?,
            file_mtime_ms,
            content_fingerprint,
            block_count: i64::from(block_count),
        },
        team_relative_facts,
    })
}

fn read_replay_u32(file: &mut File) -> Result<u32, AppError> {
    let mut bytes = [0_u8; 4];
    file.read_exact(&mut bytes)
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::UnexpectedEof => AppError::ReplayIncomplete,
            _ => AppError::Io(error),
        })?;
    Ok(u32::from_le_bytes(bytes))
}

fn hash_replay_file(file: &mut File, file_size: u64) -> Result<String, AppError> {
    file.seek(SeekFrom::Start(0))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut read_total = 0_u64;
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        read_total = read_total
            .checked_add(read as u64)
            .ok_or(AppError::ReplayTooLarge)?;
        if read_total > MAX_REPLAY_BYTES {
            return Err(AppError::ReplayTooLarge);
        }
        hasher.update(&buffer[..read]);
    }
    if read_total != file_size {
        return Err(AppError::ReplayIncomplete);
    }
    Ok(hex_digest(hasher.finalize()))
}

fn hash_text(value: &str) -> String {
    hex_digest(Sha256::digest(value.as_bytes()))
}

fn hex_digest(bytes: impl AsRef<[u8]>) -> String {
    bytes
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn provisional_battle_id(battle: &Battle) -> String {
    format!(
        "local:{}",
        hash_text(&format!(
            "{}|{}|{}|{}",
            battle.battle_time,
            battle.vehicle_key,
            battle.map_name.as_deref().unwrap_or_default(),
            battle.battle_type.as_deref().unwrap_or_default()
        ))
    )
}

fn parse_replay_pace_metadata(root: &Value) -> ReplayPaceMetadata {
    let battle_type_raw = root.get("battleType").and_then(as_i64);
    let Some(vehicles) = root.get("vehicles").and_then(Value::as_object) else {
        return ReplayPaceMetadata {
            battle_type_raw,
            extraction_error: Some(BattlePaceReason::MissingFinalRoster),
            ..Default::default()
        };
    };
    if vehicles.is_empty() {
        return ReplayPaceMetadata {
            battle_type_raw,
            extraction_error: Some(BattlePaceReason::MissingFinalRoster),
            ..Default::default()
        };
    }
    let mut vehicle_teams = HashMap::with_capacity(vehicles.len());
    let mut team1 = 0_i64;
    let mut team2 = 0_i64;
    for (vehicle_id, vehicle) in vehicles {
        let Some(team) = vehicle.get("team").and_then(as_i64) else {
            return ReplayPaceMetadata {
                battle_type_raw,
                extraction_error: Some(BattlePaceReason::MissingTeamAssignment),
                ..Default::default()
            };
        };
        match team {
            1 => team1 += 1,
            2 => team2 += 1,
            _ => {
                return ReplayPaceMetadata {
                    battle_type_raw,
                    extraction_error: Some(BattlePaceReason::MissingTeamAssignment),
                    ..Default::default()
                };
            }
        }
        vehicle_teams.insert(vehicle_id.clone(), team);
    }
    ReplayPaceMetadata {
        battle_type_raw,
        initial_team_sizes: Some(BattlePaceTeamSizes { team1, team2 }),
        vehicle_teams: Some(vehicle_teams),
        extraction_error: None,
    }
}

fn final_destroyed_score(
    summary: &serde_json::Map<String, Value>,
    metadata: &ReplayPaceMetadata,
) -> (Option<BattlePaceDestroyedScore>, Option<BattlePaceReason>) {
    if let Some(reason) = metadata.extraction_error {
        return (None, Some(reason));
    }
    let Some(initial_teams) = metadata.vehicle_teams.as_ref() else {
        return (None, Some(BattlePaceReason::MissingFinalRoster));
    };
    let Some(final_vehicles) = summary.get("vehicles").and_then(Value::as_object) else {
        return (None, Some(BattlePaceReason::MissingFinalRoster));
    };
    if final_vehicles.len() != initial_teams.len() {
        return (None, Some(BattlePaceReason::ConflictingData));
    }

    let mut team1 = 0_i64;
    let mut team2 = 0_i64;
    for (vehicle_id, initial_team) in initial_teams {
        let Some(rollouts) = final_vehicles.get(vehicle_id).and_then(Value::as_array) else {
            return (None, Some(BattlePaceReason::MissingFinalRoster));
        };
        if rollouts.len() != 1 {
            return (None, Some(BattlePaceReason::ConflictingData));
        }
        let Some(rollout) = rollouts.first().and_then(Value::as_object) else {
            return (None, Some(BattlePaceReason::MissingFinalRoster));
        };
        let Some(final_team) = rollout.get("team").and_then(as_i64) else {
            return (None, Some(BattlePaceReason::MissingTeamAssignment));
        };
        if final_team != *initial_team {
            return (None, Some(BattlePaceReason::ConflictingData));
        }
        let Some(death_reason) = rollout.get("deathReason").and_then(as_i64) else {
            return (None, Some(BattlePaceReason::MissingFinalRoster));
        };
        if !(-1..=64).contains(&death_reason) {
            return (None, Some(BattlePaceReason::ConflictingData));
        }
        if death_reason != -1 {
            if final_team == 1 {
                team2 += 1;
            } else if final_team == 2 {
                team1 += 1;
            } else {
                return (None, Some(BattlePaceReason::MissingTeamAssignment));
            }
        }
    }
    (Some(BattlePaceDestroyedScore { team1, team2 }), None)
}

fn parse_battle_results(
    root: &Value,
    pace_metadata: &ReplayPaceMetadata,
    metadata_battle: &Battle,
) -> Result<BattleResults, BattleResultsError> {
    let sections = root.as_array().ok_or(BattleResultsError::InvalidShape)?;
    let summary = sections
        .first()
        .and_then(Value::as_object)
        .ok_or(BattleResultsError::InvalidShape)?;
    let arena_unique_id = summary
        .get("arenaUniqueID")
        .and_then(as_i64)
        .filter(|value| *value > 0)
        .ok_or(BattleResultsError::InvalidShape)?;
    let personal = summary
        .get("personal")
        .and_then(Value::as_object)
        .ok_or(BattleResultsError::InvalidShape)?;
    let mut personal_entries = personal
        .iter()
        .filter(|(key, value)| key.as_str() != "avatar" && value.is_object());
    let (_, personal_stats) = personal_entries
        .next()
        .ok_or(BattleResultsError::InvalidShape)?;
    if personal_entries.next().is_some() {
        return Err(BattleResultsError::InvalidShape);
    }
    let personal_stats = personal_stats
        .as_object()
        .ok_or(BattleResultsError::InvalidShape)?;
    let account_id = personal_stats.get("accountDBID").and_then(as_i64);
    let arena_vehicle_id = account_id.and_then(|account_id| {
        summary
            .get("vehicles")?
            .as_object()?
            .iter()
            .find_map(|(vehicle_id, entries)| {
                entries
                    .as_array()?
                    .iter()
                    .any(|entry| entry.get("accountDBID").and_then(as_i64) == Some(account_id))
                    .then(|| vehicle_id.clone())
            })
    });
    let frags = final_player_frags(sections, arena_vehicle_id.as_deref(), personal_stats);
    let assist_fields = [
        "damageAssistedRadio",
        "damageAssistedTrack",
        "damageAssistedStun",
        "damageAssistedSmoke",
        "damageAssistedInspire",
    ];
    let assist_values = assist_fields
        .iter()
        .filter_map(|key| personal_stats.get(*key).and_then(as_i64))
        .filter(|value| *value >= 0)
        .collect::<Vec<_>>();
    let assist = (!assist_values.is_empty())
        .then(|| assist_values.into_iter().try_fold(0_i64, i64::checked_add))
        .flatten()
        .filter(|value| *value <= 200_000);
    let player_team = bounded_object_field(personal_stats, &["team"], 2);
    let winner_team_raw = summary
        .get("common")
        .and_then(|value| bounded_field(value, &["winnerTeam"], 2));
    let outcome = BattleOutcome::from_replay_teams(player_team, winner_team_raw);
    let common = summary.get("common").and_then(Value::as_object);
    let bonus_type_raw = common
        .and_then(|value| value.get("bonusType"))
        .and_then(as_i64);
    let finish_reason_raw = common
        .and_then(|value| value.get("finishReason"))
        .and_then(as_i64);
    let duration_seconds = common
        .and_then(|value| value.get("duration"))
        .and_then(as_i64)
        .filter(|value| (0..=7_200).contains(value));
    let (destroyed_score, roster_error) = final_destroyed_score(summary, pace_metadata);
    let pace_resolution = resolve_battle_pace(&BattlePaceInput {
        data_quality: DataQuality::Full,
        feature_schema_version: Some(FEATURE_SCHEMA_VERSION),
        battle_type_raw: pace_metadata.battle_type_raw,
        bonus_type_raw,
        gameplay_id: metadata_battle.gameplay_id.clone(),
        duration_seconds,
        finish_reason_raw,
        initial_team_sizes: pace_metadata.initial_team_sizes,
        destroyed_score,
        player_team,
        winner_team_raw,
        outcome,
        extraction_error: roster_error.or(pace_metadata.extraction_error),
        provenance: BattlePaceProvenance::ReplayResults,
    });
    let survived = personal_stats
        .get("deathReason")
        .and_then(as_i64)
        .filter(|value| (-1..=64).contains(value))
        .map(|value| value == -1);
    Ok(BattleResults {
        arena_unique_id,
        wg_tank_id: bounded_object_field(personal_stats, &["typeCompDescr"], i64::MAX),
        outcome,
        player_team,
        winner_team_raw,
        damage: bounded_object_field(personal_stats, &["damageDealt"], 200_000),
        assist,
        assist_spotting: bounded_object_field(personal_stats, &["damageAssistedRadio"], 200_000),
        assist_tracking: bounded_object_field(personal_stats, &["damageAssistedTrack"], 200_000),
        assist_stun: bounded_object_field(personal_stats, &["damageAssistedStun"], 200_000),
        blocked: bounded_object_field(personal_stats, &["damageBlockedByArmor"], 500_000),
        damage_received: bounded_object_field(personal_stats, &["damageReceived"], 500_000),
        frags: frags.value,
        spots: bounded_object_field(personal_stats, &["spotted"], 30),
        shots: bounded_object_field(personal_stats, &["shots"], 2_000),
        hits: bounded_object_field(personal_stats, &["directHits"], 2_000),
        direct_enemy_hits: strict_counter_field(personal_stats, "directEnemyHits", 2_000),
        direct_team_hits: strict_counter_field(personal_stats, "directTeamHits", 2_000),
        penetrations: bounded_object_field(personal_stats, &["piercings"], 2_000),
        piercing_enemy_hits: strict_counter_field(personal_stats, "piercingEnemyHits", 2_000),
        explosion_hits: strict_counter_field(personal_stats, "explosionHits", 2_000),
        survived,
        xp: bounded_object_field(personal_stats, &["originalXP", "xp"], 100_000),
        original_xp: bounded_object_field(personal_stats, &["originalXP"], 100_000),
        duration_seconds,
        defense_points: bounded_object_field(personal_stats, &["droppedCapturePoints"], 1_000),
        moving_avg_damage: bounded_object_field(personal_stats, &["movingAvgDamage"], 200_000),
        damage_rating: bounded_object_field(personal_stats, &["damageRating"], 100),
        pace_resolution,
        parser_error_code: frags.parser_error_code,
    })
}

fn final_player_frags(
    sections: &[Value],
    arena_vehicle_id: Option<&str>,
    personal_stats: &serde_json::Map<String, Value>,
) -> FinalFragsResolution {
    let Some(personal_frags) = bounded_object_field(personal_stats, &["kills"], MAX_FINAL_FRAGS)
    else {
        return FinalFragsResolution {
            value: None,
            parser_error_code: None,
        };
    };
    let (Some(vehicle_id), Some(final_section)) = (arena_vehicle_id, sections.get(2)) else {
        return FinalFragsResolution {
            value: Some(personal_frags),
            parser_error_code: None,
        };
    };
    let Some(final_section) = final_section.as_object() else {
        return FinalFragsResolution {
            value: None,
            parser_error_code: Some("invalid_final_frags_confirmation"),
        };
    };
    let Some(own_entry) = final_section.get(vehicle_id) else {
        return FinalFragsResolution {
            value: Some(personal_frags),
            parser_error_code: None,
        };
    };
    let Some(own_entry) = own_entry.as_object() else {
        return FinalFragsResolution {
            value: None,
            parser_error_code: Some("invalid_final_frags_confirmation"),
        };
    };
    let Some(value) = own_entry.get("frags") else {
        return FinalFragsResolution {
            value: Some(personal_frags),
            parser_error_code: None,
        };
    };
    let Some(confirmed) = as_i64(value).filter(|value| (0..=MAX_FINAL_FRAGS).contains(value))
    else {
        return FinalFragsResolution {
            value: None,
            parser_error_code: Some("invalid_final_frags_confirmation"),
        };
    };
    if confirmed != personal_frags {
        return FinalFragsResolution {
            value: None,
            parser_error_code: Some("final_frags_conflict"),
        };
    }
    FinalFragsResolution {
        value: Some(personal_frags),
        parser_error_code: None,
    }
}

fn bounded_object_field(
    value: &serde_json::Map<String, Value>,
    keys: &[&str],
    maximum: i64,
) -> Option<i64> {
    keys.iter()
        .find_map(|key| value.get(*key))
        .and_then(as_i64)
        .filter(|value| (0..=maximum).contains(value))
}

fn strict_counter_field(
    value: &serde_json::Map<String, Value>,
    key: &str,
    maximum: i64,
) -> Option<i64> {
    let number = value.get(key)?.as_number()?;
    number
        .as_i64()
        .or_else(|| number.as_u64().and_then(|value| i64::try_from(value).ok()))
        .filter(|value| (0..=maximum).contains(value))
}

fn bounded_field(value: &Value, keys: &[&str], maximum: i64) -> Option<i64> {
    value
        .as_object()
        .and_then(|object| bounded_object_field(object, keys, maximum))
}

fn replay_from_metadata(
    id: String,
    v: &Value,
    modified: Option<SystemTime>,
) -> Result<Battle, AppError> {
    let vehicle =
        text(v, &["playerVehicle", "vehicle", "vehicleName"]).ok_or(AppError::InvalidReplay)?;
    let metadata_battle_time =
        text(v, &["dateTime", "battleTime"]).and_then(|d| parse_replay_time(&d));
    let (battle_time, battle_time_source) = if let Some(value) = metadata_battle_time {
        (value, "metadata")
    } else {
        let value = modified
            .and_then(|m| m.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .ok_or(AppError::InvalidReplay)?;
        (value, "file_mtime")
    };
    let map = text(v, &["mapDisplayName", "mapName"]);
    let battle_type = text(v, &["gameplayID", "battleType"]);
    Ok(Battle {
        arena_id: id,
        arena_unique_id: None,
        battle_time,
        battle_time_source: Some(battle_time_source.into()),
        vehicle_key: canonicalize_vehicle_key(&vehicle)
            .map(|key| key.as_str().to_owned())
            .unwrap_or_default(),
        wg_tank_id: integer(v, &["vehicleCompDescr", "tankId"]),
        tank_name: Some(vehicle),
        map_name: map,
        map_key: text(v, &["mapName"]),
        battle_type,
        gameplay_id: text(v, &["gameplayID"]),
        source_kind: SourceKind::Replay,
        data_quality: DataQuality::Partial,
        parser_version: Some(REPLAY_PARSER_VERSION),
        feature_schema_version: None,
        game_version: text(v, &["clientVersionFromXml", "clientVersion", "version"]),
        data_completeness: Some("metadata_only".into()),
        replay_source: Some("replay_metadata".into()),
        parser_error_code: None,
        outcome: BattleOutcome::Unknown,
        battle_pace: Default::default(),
        player_team: None,
        winner_team_raw: None,
        damage: None,
        assist: None,
        assist_spotting: None,
        assist_tracking: None,
        assist_stun: None,
        blocked: None,
        damage_received: None,
        frags: None,
        spots: None,
        shots: None,
        hits: None,
        direct_enemy_hits: None,
        direct_team_hits: None,
        penetrations: None,
        piercing_enemy_hits: None,
        explosion_hits: None,
        defense_points: None,
        moving_avg_damage: None,
        damage_rating: None,
        survived: None,
        xp: None,
        original_xp: None,
        duration_seconds: None,
        wn8: None,
        wn8_estimated: false,
        wnx: None,
        session_id: None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct CanonicalVehicleKey(String);

impl CanonicalVehicleKey {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CanonicalVehicleKeyError {
    Empty,
}

pub(crate) fn canonicalize_vehicle_key(
    value: &str,
) -> Result<CanonicalVehicleKey, CanonicalVehicleKeyError> {
    let canonical: String = value
        .trim()
        .to_ascii_lowercase()
        .replace(':', "-")
        .replace(' ', "_")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(128)
        .collect();
    if canonical.is_empty() {
        Err(CanonicalVehicleKeyError::Empty)
    } else {
        Ok(CanonicalVehicleKey(canonical))
    }
}
fn is_random(kind: &Option<String>) -> bool {
    kind.as_ref().is_some_and(|v| {
        let v = v.to_ascii_lowercase();
        [
            "random",
            "regular",
            "standard",
            "assault",
            "encounter",
            "ctf",
            "domination",
        ]
        .iter()
        .any(|x| v == *x || v.starts_with(&format!("{x}_")))
            && !v.contains("ranked")
            && !v.contains("onslaught")
    })
}
fn parse_replay_time(v: &str) -> Option<i64> {
    ["%d.%m.%Y %H:%M:%S", "%Y-%m-%d %H:%M:%S"]
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(v, f).ok())
        .and_then(|n| Local.from_local_datetime(&n).single())
        .map(|d| d.timestamp_millis())
        .filter(|timestamp| {
            *timestamp >= 1_262_304_000_000
                && *timestamp <= Utc::now().timestamp_millis() + 24 * 60 * 60 * 1000
        })
}
fn text(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|k| v.get(*k))
        .and_then(|v| v.as_str())
        .map(|v| v.trim().chars().take(256).collect())
}
fn integer(v: &Value, keys: &[&str]) -> Option<i64> {
    keys.iter().find_map(|k| v.get(*k)).and_then(as_i64)
}
fn as_i64(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_u64().and_then(|n| i64::try_from(n).ok()))
        .or_else(|| v.as_f64().map(|n| n as i64))
        .or_else(|| v.as_str()?.parse().ok())
}

fn extract_object(line: &str) -> Option<&str> {
    let start = line.find('{')?;
    let bytes = line.as_bytes();
    let mut depth = 0usize;
    let mut quote = 0u8;
    let mut escape = false;
    for (i, b) in bytes.iter().copied().enumerate().skip(start) {
        if quote != 0 {
            if escape {
                escape = false
            } else if b == b'\\' {
                escape = true
            } else if b == quote {
                quote = 0
            }
            continue;
        }
        if b == b'\'' || b == b'"' {
            quote = b
        } else if b == b'{' {
            depth += 1
        } else if b == b'}' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return line.get(start..=i);
            }
        }
    }
    None
}

fn parse_session_stats(line: &str) -> Result<HashMap<String, StatsSnapshot>, AppError> {
    if line.len() > MAX_LOG_RECORD_BYTES {
        return Err(AppError::LogRecordTooLarge);
    }
    let object = extract_object(line).ok_or(AppError::UnsupportedLogFormat)?;
    let normalized = object
        .replace("None", "null")
        .replace("True", "true")
        .replace("False", "false");
    let value: Value = serde_json::from_str(&normalized)
        .or_else(|_| json5::from_str(&normalized))
        .map_err(|_| AppError::UnsupportedLogFormat)?;
    let stats = find_key(&value, "sessionStats").unwrap_or(&value);
    let map = stats.as_object().ok_or(AppError::UnsupportedLogFormat)?;
    let mut result = HashMap::new();
    for (vehicle, value) in map {
        if let Some(snapshot) = snapshot(value) {
            result.insert(
                canonicalize_vehicle_key(vehicle)
                    .map(|key| key.as_str().to_owned())
                    .unwrap_or_default(),
                snapshot,
            );
        }
    }
    if result.is_empty() {
        Err(AppError::UnsupportedLogFormat)
    } else {
        Ok(result)
    }
}
fn find_key<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m
            .get(key)
            .or_else(|| m.values().find_map(|v| find_key(v, key))),
        Value::Array(a) => a.iter().find_map(|v| find_key(v, key)),
        _ => None,
    }
}
fn field(v: &Value, keys: &[&str]) -> Option<i64> {
    keys.iter().find_map(|k| v.get(*k)).and_then(as_i64)
}
fn snapshot(v: &Value) -> Option<StatsSnapshot> {
    let battles = field(v, &["battles", "battlesCount", "battleCount", "count"])?;
    if !(0..=10_000).contains(&battles) {
        return None;
    }
    let bounded =
        |keys: &[&str]| field(v, keys).filter(|value| (0..=1_000_000_000_000_i64).contains(value));
    Some(StatsSnapshot {
        battles,
        wins: bounded(&["wins", "winCount"]),
        survived: bounded(&["survived", "survivedBattles"]),
        damage: bounded(&["damage", "damageDealt"]),
        assist: bounded(&["assist", "helpDamage", "assistedDamage"]),
        blocked: bounded(&["blocked", "damageBlockedByArmor"]),
        received: bounded(&["damageReceived", "received"]),
        frags: bounded(&["frags", "kills"]),
        spots: bounded(&["spots", "spotted"]),
        shots: bounded(&["shots", "shotsFired"]),
        hits: bounded(&["hits", "directHits"]),
        penetrations: bounded(&["penetrations", "piercings"]),
        xp: bounded(&["xp", "experience"]),
    })
}
fn difference(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    Some(b?.checked_sub(a?)?).filter(|v| *v >= 0)
}
fn delta_battle(meta: &Battle, a: &StatsSnapshot, b: &StatsSnapshot) -> Battle {
    let mut d = meta.clone();
    d.source_kind = SourceKind::LocalHybrid;
    d.data_quality = DataQuality::Full;
    d.outcome = match difference(a.wins, b.wins) {
        Some(value) if value > 0 => BattleOutcome::Victory,
        _ => BattleOutcome::Unknown,
    };
    d.survived = difference(a.survived, b.survived).map(|v| v > 0);
    d.damage = difference(a.damage, b.damage);
    d.assist = difference(a.assist, b.assist);
    d.blocked = difference(a.blocked, b.blocked);
    d.damage_received = difference(a.received, b.received);
    d.frags = difference(a.frags, b.frags);
    d.spots = difference(a.spots, b.spots);
    d.shots = difference(a.shots, b.shots);
    d.hits = difference(a.hits, b.hits);
    d.penetrations = difference(a.penetrations, b.penetrations);
    d.xp = difference(a.xp, b.xp);
    d.damage = d.damage.filter(|value| *value <= 100_000);
    d.assist = d.assist.filter(|value| *value <= 100_000);
    d.blocked = d.blocked.filter(|value| *value <= 100_000);
    d.damage_received = d.damage_received.filter(|value| *value <= 100_000);
    d.frags = d.frags.filter(|value| *value <= 15);
    d.spots = d.spots.filter(|value| *value <= 15);
    d.shots = d.shots.filter(|value| *value <= 1_000);
    d.hits = d
        .hits
        .filter(|value| *value <= 1_000 && d.shots.is_none_or(|shots| *value <= shots));
    d.penetrations = d
        .penetrations
        .filter(|value| *value <= 1_000 && d.hits.is_none_or(|hits| *value <= hits));
    d.xp = d.xp.filter(|value| *value <= 100_000);
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{battle_pace::BATTLE_PACE_RESOLVER_VERSION, models::BattlePaceContext};
    use serde_json::json;
    use std::{fs::FileTimes, fs::OpenOptions, io::Write};
    use tempfile::tempdir;

    fn tracker(database: Database) -> LocalTracker {
        LocalTracker {
            database,
            root: Arc::new(RwLock::new(None)),
            paused: Arc::new(AtomicBool::new(false)),
            status: Arc::new(Mutex::new(SourceStatus::default())),
            snapshots: Arc::new(Mutex::new(HashMap::new())),
            log_cursor: Arc::new(Mutex::new(LogCursor::default())),
            pending_deltas: Arc::new(Mutex::new(Vec::new())),
            stable_files: Arc::new(Mutex::new(HashMap::new())),
            processed_files: Arc::new(Mutex::new(HashMap::new())),
            dirty_files: Arc::new(Mutex::new(HashSet::new())),
            retry_files: Arc::new(Mutex::new(HashMap::new())),
            operation_lock: Arc::new(Mutex::new(())),
            team_relative_cursor: Arc::new(Mutex::new(None)),
            team_relative_done: Arc::new(AtomicBool::new(false)),
            team_relative_status: Arc::new(Mutex::new(TeamRelativeReconciliationStatus::default())),
            team_relative_fingerprint_index: Arc::new(Mutex::new(None)),
            challenge_last_error_code: Arc::new(RwLock::new(None)),
        }
    }

    fn partial_battle(id: &str, vehicle: &str, battle_time: i64) -> Battle {
        Battle {
            arena_id: id.into(),
            arena_unique_id: None,
            battle_time,
            battle_time_source: None,
            vehicle_key: vehicle.into(),
            wg_tank_id: None,
            tank_name: Some(vehicle.into()),
            map_name: Some("map".into()),
            map_key: None,
            battle_type: Some("random".into()),
            gameplay_id: None,
            source_kind: SourceKind::Replay,
            data_quality: DataQuality::Partial,
            parser_version: Some(REPLAY_PARSER_VERSION),
            feature_schema_version: None,
            game_version: None,
            data_completeness: Some("metadata_only".into()),
            replay_source: Some("replay_metadata".into()),
            parser_error_code: None,
            outcome: BattleOutcome::Unknown,
            battle_pace: Default::default(),
            player_team: None,
            winner_team_raw: None,
            damage: None,
            assist: None,
            assist_spotting: None,
            assist_tracking: None,
            assist_stun: None,
            blocked: None,
            damage_received: None,
            frags: None,
            spots: None,
            shots: None,
            hits: None,
            direct_enemy_hits: None,
            direct_team_hits: None,
            penetrations: None,
            piercing_enemy_hits: None,
            explosion_hits: None,
            defense_points: None,
            moving_avg_damage: None,
            damage_rating: None,
            survived: None,
            xp: None,
            original_xp: None,
            duration_seconds: None,
            wn8: None,
            wn8_estimated: false,
            wnx: None,
            session_id: None,
        }
    }

    fn stats_line(battles: i64, damage: i64) -> String {
        format!(
            "INFO sessionStats {}\n",
            json!({"sessionStats":{"tank":{"battlesCount":battles,"damage":damage,"wins":battles,"frags":battles,"spots":battles,"xp":damage}}})
        )
    }
    fn replay_bytes(metadata: Value) -> Vec<u8> {
        let j = serde_json::to_vec(&metadata).unwrap();
        let mut b = Vec::new();
        b.extend(REPLAY_MAGIC.to_le_bytes());
        b.extend(1u32.to_le_bytes());
        b.extend((j.len() as u32).to_le_bytes());
        b.extend(j);
        b
    }
    fn captured_replay_bytes(metadata: Value, blocks: u32) -> Vec<u8> {
        let json = serde_json::to_vec(&metadata).unwrap();
        let mut bytes = Vec::new();
        bytes.extend([0x12, 0x32, 0x34, 0x11]);
        bytes.extend(blocks.to_le_bytes());
        bytes.extend((json.len() as u32).to_le_bytes());
        bytes.extend(json);
        bytes
    }
    fn completed_replay_bytes(metadata: Value, results: Value) -> Vec<u8> {
        let metadata = serde_json::to_vec(&metadata).unwrap();
        let results = serde_json::to_vec(&results).unwrap();
        replay_with_raw_second_block(metadata, results)
    }
    fn replay_with_raw_second_block(metadata: Vec<u8>, results: Vec<u8>) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend(REPLAY_MAGIC.to_le_bytes());
        bytes.extend(2u32.to_le_bytes());
        bytes.extend((metadata.len() as u32).to_le_bytes());
        bytes.extend(metadata);
        bytes.extend((results.len() as u32).to_le_bytes());
        bytes.extend(results);
        bytes
    }
    fn realistic_results() -> Value {
        json!([{
            "personal": {
                "33345": {
                    "accountDBID": 1001,
                    "typeCompDescr": 33345,
                    "damageDealt": 9061,
                    "damageReceived": 2738,
                    "damageBlockedByArmor": 0,
                    "damageAssistedRadio": 254,
                    "damageAssistedTrack": 0,
                    "damageAssistedStun": 0,
                    "damageAssistedSmoke": 0,
                    "droppedCapturePoints": 7,
                    "movingAvgDamage": 4490,
                    "damageRating": 84,
                    "shots": 27,
                    "directHits": 23,
                    "directEnemyHits": 22,
                    "directTeamHits": 1,
                    "piercings": 20,
                    "piercingEnemyHits": 20,
                    "explosionHits": 2,
                    "originalXP": 1439,
                    "kills": 4,
                    "deathReason": -1,
                    "spotted": 1,
                    "team": 2
                },
                "avatar": {}
            },
            "vehicles": {
                "854161": [{"accountDBID": 1001, "typeCompDescr": 33345}]
            },
            "common": {"winnerTeam": 2},
            "arenaUniqueID": 3784194389051870_i64
        }, {
            "854161": {"frags": 4, "team": 2}
        }, {
            "854161": {"frags": 4}
        }])
    }

    fn frag_results(
        personal_kills: Option<Value>,
        initial_frags: Value,
        final_section: Option<Value>,
    ) -> Value {
        let mut results = realistic_results();
        let personal = results[0]["personal"]["33345"].as_object_mut().unwrap();
        match personal_kills {
            Some(value) => {
                personal.insert("kills".into(), value);
            }
            None => {
                personal.remove("kills");
            }
        }
        results[1]["854161"]["frags"] = initial_frags;
        match final_section {
            Some(value) => results[2] = value,
            None => {
                results.as_array_mut().unwrap().pop();
            }
        }
        results
    }

    fn parse_frag_battle(results: Value) -> Battle {
        let directory = tempdir().unwrap();
        let path = directory.path().join("frags.wotreplay");
        fs::write(
            &path,
            completed_replay_bytes(
                json!({
                    "battleType": 1,
                    "playerVehicle": "synthetic-vehicle",
                    "dateTime": "11.07.2026 11:16:00"
                }),
                results,
            ),
        )
        .unwrap();
        parse_replay_file(&path).unwrap().into_battle().0
    }

    #[test]
    fn final_frags_use_personal_kills_instead_of_initial_section() {
        for (personal, initial) in [(3, 0), (2, 7), (0, 0)] {
            let battle = parse_frag_battle(frag_results(
                Some(json!(personal)),
                json!(initial),
                Some(json!({"854161": {"frags": personal}})),
            ));
            assert_eq!(battle.data_quality, DataQuality::Full);
            assert_eq!(battle.frags, Some(personal));
            assert_eq!(battle.parser_error_code, None);
        }
    }

    #[test]
    fn final_frags_accept_personal_kills_without_final_confirmation() {
        let battle = parse_frag_battle(frag_results(Some(json!(2)), json!(0), None));
        assert_eq!(battle.data_quality, DataQuality::Full);
        assert_eq!(battle.frags, Some(2));
        assert_eq!(battle.parser_error_code, None);
    }

    #[test]
    fn final_frags_conflict_is_explicit_and_fail_closed() {
        let battle = parse_frag_battle(frag_results(
            Some(json!(2)),
            json!(0),
            Some(json!({"854161": {"frags": 3}})),
        ));
        assert_eq!(battle.data_quality, DataQuality::Full);
        assert_eq!(battle.frags, None);
        assert_eq!(
            battle.parser_error_code.as_deref(),
            Some("final_frags_conflict")
        );
    }

    #[test]
    fn final_frags_never_fall_back_when_personal_kills_are_missing() {
        let battle = parse_frag_battle(frag_results(
            None,
            json!(4),
            Some(json!({"854161": {"frags": 4}})),
        ));
        assert_eq!(battle.data_quality, DataQuality::Full);
        assert_eq!(battle.frags, None);
    }

    #[test]
    fn final_frags_join_only_the_own_player_entry() {
        let battle = parse_frag_battle(frag_results(
            Some(json!(2)),
            json!(7),
            Some(json!({
                "111": {"frags": 15},
                "854161": {"frags": 2},
                "999": {"frags": 14},
                "tkills": {"111": 1}
            })),
        ));
        assert_eq!(battle.data_quality, DataQuality::Full);
        assert_eq!(battle.frags, Some(2));
    }

    #[test]
    fn final_frags_handle_missing_extra_and_malformed_confirmation_safely() {
        let missing_own = parse_frag_battle(frag_results(
            Some(json!(2)),
            json!(7),
            Some(json!({"111": {"frags": 9}})),
        ));
        assert_eq!(missing_own.data_quality, DataQuality::Full);
        assert_eq!(missing_own.frags, Some(2));

        let malformed_section =
            parse_frag_battle(frag_results(Some(json!(2)), json!(7), Some(json!("bad"))));
        assert_eq!(malformed_section.data_quality, DataQuality::Full);
        assert_eq!(malformed_section.frags, None);
        assert_eq!(
            malformed_section.parser_error_code.as_deref(),
            Some("invalid_final_frags_confirmation")
        );

        let malformed_value = parse_frag_battle(frag_results(
            Some(json!(2)),
            json!(7),
            Some(json!({"854161": {"frags": "two"}})),
        ));
        assert_eq!(malformed_value.data_quality, DataQuality::Full);
        assert_eq!(malformed_value.frags, None);
        assert_eq!(
            malformed_value.parser_error_code.as_deref(),
            Some("invalid_final_frags_confirmation")
        );
    }

    #[test]
    fn final_frags_bounds_do_not_overflow_or_truncate() {
        let special_mode = parse_frag_battle(frag_results(
            Some(json!(29)),
            json!(0),
            Some(json!({"854161": {"frags": 29}})),
        ));
        assert_eq!(special_mode.data_quality, DataQuality::Full);
        assert_eq!(special_mode.frags, Some(29));

        let malformed_personal = parse_frag_battle(frag_results(
            Some(json!("two")),
            json!(4),
            Some(json!({"854161": {"frags": 4}})),
        ));
        assert_eq!(malformed_personal.data_quality, DataQuality::Full);
        assert_eq!(malformed_personal.frags, None);

        let oversized_personal = parse_frag_battle(frag_results(
            Some(json!(i64::MAX)),
            json!(4),
            Some(json!({"854161": {"frags": 4}})),
        ));
        assert_eq!(oversized_personal.data_quality, DataQuality::Full);
        assert_eq!(oversized_personal.frags, None);

        let oversized_confirmation = parse_frag_battle(frag_results(
            Some(json!(2)),
            json!(0),
            Some(json!({"854161": {"frags": i64::MAX}})),
        ));
        assert_eq!(oversized_confirmation.data_quality, DataQuality::Full);
        assert_eq!(oversized_confirmation.frags, None);
        assert_eq!(
            oversized_confirmation.parser_error_code.as_deref(),
            Some("invalid_final_frags_confirmation")
        );
    }

    fn pace_metadata() -> Value {
        let mut vehicles = serde_json::Map::new();
        for vehicle_id in 1..=30 {
            vehicles.insert(
                vehicle_id.to_string(),
                json!({"team": if vehicle_id <= 15 { 1 } else { 2 }}),
            );
        }
        json!({
            "battleType": 1,
            "dateTime": "11.07.2026 11:16:00",
            "gameplayID": "ctf",
            "mapDisplayName": "Synthetic map",
            "mapName": "synthetic_map",
            "playerVehicle": "nation-Synthetic_Tank",
            "vehicles": vehicles
        })
    }

    fn pace_results(duration: i64, loser_destroyed_score: i64) -> Value {
        let mut vehicles = serde_json::Map::new();
        for vehicle_id in 1..=30 {
            let team = if vehicle_id <= 15 { 1 } else { 2 };
            let destroyed = team == 1 || (vehicle_id - 15) <= loser_destroyed_score;
            let account_id = if vehicle_id == 30 {
                1001
            } else {
                10_000 + vehicle_id
            };
            vehicles.insert(
                vehicle_id.to_string(),
                json!([{
                    "accountDBID": account_id,
                    "deathReason": if destroyed { 0 } else { -1 },
                    "team": team,
                    "typeCompDescr": if vehicle_id == 30 { 33345 } else { 100_000 + vehicle_id },
                    "damageDealt": if vehicle_id == 30 { 1234 } else { vehicle_id * 10 },
                    "kills": 0,
                    "xp": if vehicle_id == 30 { 777 } else { 400 + vehicle_id }
                }]),
            );
        }
        json!([{
            "personal": {
                "33345": {
                    "accountDBID": 1001,
                    "typeCompDescr": 33345,
                    "damageDealt": 1234,
                    "damageAssistedRadio": 10,
                    "damageAssistedTrack": 20,
                    "damageAssistedStun": 0,
                    "deathReason": -1,
                    "originalXP": 777,
                    "shots": 10,
                    "directHits": 8,
                    "piercings": 6,
                    "spotted": 2,
                    "team": 2
                },
                "avatar": {}
            },
            "vehicles": vehicles,
            "common": {
                "bonusType": 1,
                "duration": duration,
                "finishReason": 1,
                "winnerTeam": 2
            },
            "arenaUniqueID": 123456789_i64
        }, {
            "30": {"frags": 15, "isAlive": false, "team": 2}
        }])
    }

    #[test]
    fn parses_all_pace_inputs_and_derives_destroyed_score_only_from_death_reason() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("pace-inputs.wotreplay");
        fs::write(
            &path,
            completed_replay_bytes(pace_metadata(), pace_results(205, 0)),
        )
        .unwrap();

        let (battle, _, _) = parse_replay_file(&path).unwrap().into_battle();

        assert_eq!(battle.data_quality, DataQuality::Full);
        assert_eq!(
            battle.battle_pace.context,
            Some(BattlePaceContext::BorderlineSteamroll)
        );
        assert_eq!(battle.battle_pace.reason, None);
        assert_eq!(battle.duration_seconds, Some(205));
        assert_eq!(battle.gameplay_id.as_deref(), Some("ctf"));
        assert_eq!(battle.battle_pace.battle_type_raw, Some(1));
        assert_eq!(battle.battle_pace.bonus_type_raw, Some(1));
        assert_eq!(battle.battle_pace.finish_reason_raw, Some(1));
        assert_eq!(battle.battle_pace.initial_team1_size, Some(15));
        assert_eq!(battle.battle_pace.initial_team2_size, Some(15));
        assert_eq!(battle.battle_pace.destroyed_team1_score, Some(0));
        assert_eq!(battle.battle_pace.destroyed_team2_score, Some(15));
        assert_eq!(battle.outcome, BattleOutcome::Victory);
    }

    #[test]
    fn parser_seven_emits_schema_three_and_anonymous_team_relative_facts() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("team-relative.wotreplay");
        fs::write(
            &path,
            completed_replay_bytes(pace_metadata(), pace_results(205, 0)),
        )
        .unwrap();

        let (battle, _, _, facts) = parse_replay_file(&path).unwrap().into_import();
        assert_eq!(battle.parser_version, Some(7));
        assert_eq!(battle.feature_schema_version, Some(3));
        assert_eq!(facts.common_reason, None);
        assert_eq!(facts.team_player_count, Some(15));
        assert_eq!(facts.team_damage_total, Some(4_384));
        assert_eq!(facts.damage_greater_count, Some(0));
        assert_eq!(facts.damage_equal_count, Some(1));
        assert_eq!(facts.team_frags_total, None);
        assert_eq!(
            facts.frags_reason,
            Some(crate::team_relative::TeamRelativeFragsReason::Missing)
        );
        assert_eq!(facts.xp_greater_count, Some(0));
        assert_eq!(facts.xp_equal_count, Some(1));
    }

    #[test]
    fn parser_fails_closed_for_duplicate_rollout_team_conflict_and_missing_roster() {
        let directory = tempdir().unwrap();
        let cases = [
            (
                "duplicate-rollout",
                {
                    let mut results = pace_results(179, 2);
                    let duplicate = results[0]["vehicles"]["1"][0].clone();
                    results[0]["vehicles"]["1"]
                        .as_array_mut()
                        .unwrap()
                        .push(duplicate);
                    results
                },
                BattlePaceReason::ConflictingData,
            ),
            (
                "team-conflict",
                {
                    let mut results = pace_results(179, 2);
                    results[0]["vehicles"]["1"][0]["team"] = json!(2);
                    results
                },
                BattlePaceReason::ConflictingData,
            ),
            (
                "missing-final-roster",
                {
                    let mut results = pace_results(179, 2);
                    results[0].as_object_mut().unwrap().remove("vehicles");
                    results
                },
                BattlePaceReason::MissingFinalRoster,
            ),
        ];

        for (name, results, expected_reason) in cases {
            let path = directory.path().join(format!("{name}.wotreplay"));
            fs::write(&path, completed_replay_bytes(pace_metadata(), results)).unwrap();
            let (battle, _, _) = parse_replay_file(&path).unwrap().into_battle();
            assert_eq!(battle.data_quality, DataQuality::Full);
            assert_eq!(battle.battle_pace.context, Some(BattlePaceContext::Unknown));
            assert_eq!(battle.battle_pace.reason, Some(expected_reason));
        }
    }

    #[test]
    fn death_reason_minus_one_is_alive_and_other_supported_values_are_destroyed() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("death-reason.wotreplay");
        let mut results = pace_results(179, 2);
        results[0]["vehicles"]["1"][0]["deathReason"] = json!(-1);
        results[0]["vehicles"]["16"][0]["deathReason"] = json!(3);
        fs::write(&path, completed_replay_bytes(pace_metadata(), results)).unwrap();

        let (battle, _, _) = parse_replay_file(&path).unwrap().into_battle();

        assert_eq!(battle.battle_pace.destroyed_team2_score, Some(14));
        assert_eq!(battle.battle_pace.destroyed_team1_score, Some(2));
        assert_eq!(battle.battle_pace.context, Some(BattlePaceContext::Unknown));
        assert_eq!(
            battle.battle_pace.reason,
            Some(BattlePaceReason::ConflictingData)
        );
    }

    #[test]
    fn canonical_vehicle_key_preserves_the_existing_normalization_contract() {
        let key = canonicalize_vehicle_key("  FRANCE:F136 AMX!_67  ").unwrap();
        assert_eq!(key.as_str(), "france-f136_amx_67");

        let capped = canonicalize_vehicle_key(&"A".repeat(140)).unwrap();
        assert_eq!(capped.as_str().len(), 128);
        assert!(capped.as_str().bytes().all(|byte| byte == b'a'));
    }

    #[test]
    fn canonical_vehicle_key_is_idempotent_and_rejects_empty_results() {
        let once = canonicalize_vehicle_key("UK:GB147 FV4025").unwrap();
        let twice = canonicalize_vehicle_key(once.as_str()).unwrap();
        assert_eq!(once, twice);
        assert_eq!(
            canonicalize_vehicle_key("  !Ż!  "),
            Err(CanonicalVehicleKeyError::Empty)
        );
    }

    #[test]
    fn parses_valid_replay_header() {
        let b = replay_bytes(
            json!({"playerVehicle":"france-AMX_13","mapDisplayName":"Steppes","mapName":"internal_map","gameplayID":"random","dateTime":"10.07.2026 12:00:00"}),
        );
        let len = u32::from_le_bytes(b[8..12].try_into().unwrap()) as usize;
        let v: Value = serde_json::from_slice(&b[12..12 + len]).unwrap();
        let battle = replay_from_metadata("id".into(), &v, None).unwrap();
        assert_eq!(battle.vehicle_key, "france-amx_13");
        assert_eq!(battle.map_name.as_deref(), Some("Steppes"));
        assert_eq!(battle.map_key.as_deref(), Some("internal_map"));
        assert_eq!(battle.gameplay_id.as_deref(), Some("random"));
        assert_eq!(battle.battle_time_source.as_deref(), Some("metadata"));
        assert_eq!(battle.feature_schema_version, None);
    }

    #[test]
    fn metadata_time_falls_back_to_file_mtime_with_provenance() {
        let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let battle = replay_from_metadata(
            "id".into(),
            &json!({"playerVehicle":"synthetic-vehicle"}),
            Some(modified),
        )
        .unwrap();

        assert_eq!(battle.battle_time, 1_700_000_000_000);
        assert_eq!(battle.battle_time_source.as_deref(), Some("file_mtime"));
    }
    #[test]
    fn parses_realistic_second_block_as_full_results() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("complete.wotreplay");
        fs::write(
            &path,
            completed_replay_bytes(
                json!({
                    "playerVehicle": "france-F136_AMX_67_Imbattable",
                    "mapDisplayName": "Cliff",
                    "mapName": "synthetic_cliff_key",
                    "gameplayID": "ctf",
                    "dateTime": "11.07.2026 11:16:00",
                    "clientVersionFromXml": "World of Tanks v.2.3.0.1 #892"
                }),
                realistic_results(),
            ),
        )
        .unwrap();

        let (battle, _, _) = parse_replay_file(&path).unwrap().into_battle();

        assert_eq!(battle.data_quality, DataQuality::Full);
        assert_eq!(battle.damage, Some(9061));
        assert_eq!(battle.frags, Some(4));
        assert_eq!(battle.shots, Some(27));
        assert_eq!(battle.hits, Some(23));
        assert_eq!(battle.direct_enemy_hits, Some(22));
        assert_eq!(battle.direct_team_hits, Some(1));
        assert_eq!(battle.penetrations, Some(20));
        assert_eq!(battle.piercing_enemy_hits, Some(20));
        assert_eq!(battle.explosion_hits, Some(2));
        assert_eq!(battle.assist, Some(254));
        assert_eq!(battle.assist_spotting, Some(254));
        assert_eq!(battle.assist_tracking, Some(0));
        assert_eq!(battle.assist_stun, Some(0));
        assert_eq!(battle.xp, Some(1439));
        assert_eq!(battle.original_xp, Some(1439));
        assert_eq!(battle.survived, Some(true));
        assert_eq!(battle.outcome, BattleOutcome::Victory);
        assert_eq!(battle.player_team, Some(2));
        assert_eq!(battle.winner_team_raw, Some(2));
        assert_eq!(battle.wg_tank_id, Some(33345));
        assert_eq!(battle.map_key.as_deref(), Some("synthetic_cliff_key"));
        assert_eq!(battle.gameplay_id.as_deref(), Some("ctf"));
        assert_eq!(battle.battle_time_source.as_deref(), Some("metadata"));
        assert_eq!(battle.feature_schema_version, Some(3));
        assert_eq!(battle.arena_unique_id, Some(3_784_194_389_051_870));
        assert_eq!(battle.defense_points, Some(7));
        assert_eq!(battle.moving_avg_damage, Some(4490));
        assert_eq!(battle.damage_rating, Some(84));
        assert_eq!(battle.parser_version, Some(REPLAY_PARSER_VERSION));
        assert_eq!(battle.data_completeness.as_deref(), Some("results"));
        assert_eq!(battle.replay_source.as_deref(), Some("replay_results"));
    }

    fn raw_counter(battle: &Battle, key: &str) -> Option<i64> {
        match key {
            "directEnemyHits" => battle.direct_enemy_hits,
            "directTeamHits" => battle.direct_team_hits,
            "piercingEnemyHits" => battle.piercing_enemy_hits,
            "explosionHits" => battle.explosion_hits,
            _ => panic!("unexpected synthetic counter"),
        }
    }

    #[test]
    fn attempts_conversion_counters_preserve_zero_missing_and_do_not_use_broad_fallbacks() {
        let mut zero_results = realistic_results();
        let personal = zero_results[0]["personal"]["33345"]
            .as_object_mut()
            .unwrap();
        for key in [
            "directEnemyHits",
            "directTeamHits",
            "piercingEnemyHits",
            "explosionHits",
        ] {
            personal.insert(key.into(), json!(0));
        }
        let zero = parse_frag_battle(zero_results);
        assert_eq!(zero.data_quality, DataQuality::Full);
        assert_eq!(zero.feature_schema_version, Some(3));
        assert_eq!(zero.direct_enemy_hits, Some(0));
        assert_eq!(zero.direct_team_hits, Some(0));
        assert_eq!(zero.piercing_enemy_hits, Some(0));
        assert_eq!(zero.explosion_hits, Some(0));

        let mut missing_results = realistic_results();
        let personal = missing_results[0]["personal"]["33345"]
            .as_object_mut()
            .unwrap();
        personal.remove("directEnemyHits");
        personal.remove("piercingEnemyHits");
        let missing = parse_frag_battle(missing_results);
        assert_eq!(missing.data_quality, DataQuality::Full);
        assert_eq!(missing.hits, Some(23));
        assert_eq!(missing.penetrations, Some(20));
        assert_eq!(missing.direct_enemy_hits, None);
        assert_eq!(missing.piercing_enemy_hits, None);
        assert_eq!(missing.direct_team_hits, Some(1));
        assert_eq!(missing.explosion_hits, Some(2));
    }

    #[test]
    fn attempts_conversion_counters_reject_malformed_values_without_panics_or_truncation() {
        let malformed = [
            json!(-1),
            json!(1.5),
            json!("1"),
            json!(true),
            Value::Null,
            json!({"value": 1}),
            json!([1]),
            json!(u64::MAX),
            json!(2_001),
        ];
        for key in [
            "directEnemyHits",
            "directTeamHits",
            "piercingEnemyHits",
            "explosionHits",
        ] {
            for value in &malformed {
                let mut results = realistic_results();
                results[0]["personal"]["33345"]
                    .as_object_mut()
                    .unwrap()
                    .insert(key.into(), value.clone());
                let battle = parse_frag_battle(results);
                assert_eq!(battle.data_quality, DataQuality::Full);
                assert_eq!(battle.feature_schema_version, Some(3));
                assert_eq!(raw_counter(&battle, key), None, "key={key}, value={value}");
            }
        }
    }

    #[test]
    fn attempts_conversion_raw_facts_do_not_apply_false_causal_invariants() {
        let mut results = realistic_results();
        let personal = results[0]["personal"]["33345"].as_object_mut().unwrap();
        personal.insert("shots".into(), json!(0));
        personal.insert("directHits".into(), json!(0));
        personal.insert("directEnemyHits".into(), json!(0));
        personal.insert("directTeamHits".into(), json!(0));
        personal.insert("piercings".into(), json!(0));
        personal.insert("piercingEnemyHits".into(), json!(0));
        personal.insert("explosionHits".into(), json!(3));
        personal.insert("damageDealt".into(), json!(900));
        let splash = parse_frag_battle(results);
        assert_eq!(splash.data_quality, DataQuality::Full);
        assert_eq!(splash.shots, Some(0));
        assert_eq!(splash.direct_enemy_hits, Some(0));
        assert_eq!(splash.piercing_enemy_hits, Some(0));
        assert_eq!(splash.explosion_hits, Some(3));
        assert_eq!(splash.damage, Some(900));

        let mut no_damage_results = realistic_results();
        let personal = no_damage_results[0]["personal"]["33345"]
            .as_object_mut()
            .unwrap();
        personal.insert("damageDealt".into(), json!(0));
        personal.insert("directEnemyHits".into(), json!(5));
        personal.insert("piercingEnemyHits".into(), json!(2));
        let no_damage = parse_frag_battle(no_damage_results);
        assert_eq!(no_damage.data_quality, DataQuality::Full);
        assert_eq!(no_damage.damage, Some(0));
        assert_eq!(no_damage.direct_enemy_hits, Some(5));
        assert_eq!(no_damage.piercing_enemy_hits, Some(2));
    }

    #[test]
    fn special_mode_keeps_raw_counters_without_deciding_eligibility() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("special-mode.wotreplay");
        fs::write(
            &path,
            completed_replay_bytes(
                json!({
                    "battleType": 99,
                    "gameplayID": "synthetic_special",
                    "playerVehicle": "synthetic-spg",
                    "dateTime": "11.07.2026 11:16:00"
                }),
                realistic_results(),
            ),
        )
        .unwrap();
        let battle = parse_replay_file(&path).unwrap().into_battle().0;
        assert_eq!(battle.data_quality, DataQuality::Full);
        assert_eq!(battle.feature_schema_version, Some(3));
        assert_eq!(battle.direct_enemy_hits, Some(22));
        assert_eq!(battle.direct_team_hits, Some(1));
        assert_eq!(battle.piercing_enemy_hits, Some(20));
        assert_eq!(battle.explosion_hits, Some(2));
    }

    #[test]
    fn missing_raw_features_stay_missing_and_xp_fallback_is_not_original_xp() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("missing-raw-features.wotreplay");
        let mut results = realistic_results();
        let stats = results[0]["personal"]["33345"].as_object_mut().unwrap();
        for key in [
            "typeCompDescr",
            "team",
            "damageAssistedRadio",
            "damageAssistedTrack",
            "damageAssistedStun",
            "damageAssistedSmoke",
            "damageAssistedInspire",
            "originalXP",
        ] {
            stats.remove(key);
        }
        stats.insert("xp".into(), json!(777));
        results[0]["common"]
            .as_object_mut()
            .unwrap()
            .remove("winnerTeam");
        fs::write(
            &path,
            completed_replay_bytes(
                json!({
                    "playerVehicle": "synthetic-vehicle",
                    "dateTime": "11.07.2026 11:16:00"
                }),
                results,
            ),
        )
        .unwrap();

        let (battle, _, _) = parse_replay_file(&path).unwrap().into_battle();

        assert_eq!(battle.data_quality, DataQuality::Full);
        assert_eq!(battle.feature_schema_version, Some(3));
        assert_eq!(battle.map_key, None);
        assert_eq!(battle.gameplay_id, None);
        assert_eq!(battle.wg_tank_id, None);
        assert_eq!(battle.player_team, None);
        assert_eq!(battle.winner_team_raw, None);
        assert_eq!(battle.outcome, BattleOutcome::Unknown);
        assert_eq!(battle.assist, None);
        assert_eq!(battle.assist_spotting, None);
        assert_eq!(battle.assist_tracking, None);
        assert_eq!(battle.assist_stun, None);
        assert_eq!(battle.xp, Some(777));
        assert_eq!(battle.original_xp, None);
    }

    #[test]
    fn zero_raw_values_and_independent_assist_components_are_preserved() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("zero-raw-features.wotreplay");
        let mut results = realistic_results();
        let stats = results[0]["personal"]["33345"].as_object_mut().unwrap();
        stats.insert("team".into(), json!(0));
        stats.insert("damageAssistedRadio".into(), json!(120));
        stats.remove("damageAssistedTrack");
        stats.insert("damageAssistedStun".into(), json!(30));
        stats.remove("damageAssistedSmoke");
        stats.remove("damageAssistedInspire");
        stats.insert("originalXP".into(), json!(0));
        results[0]["common"]["winnerTeam"] = json!(0);
        fs::write(
            &path,
            completed_replay_bytes(
                json!({
                    "playerVehicle": "synthetic-vehicle",
                    "dateTime": "11.07.2026 11:16:00"
                }),
                results,
            ),
        )
        .unwrap();

        let (battle, _, _) = parse_replay_file(&path).unwrap().into_battle();

        assert_eq!(battle.player_team, Some(0));
        assert_eq!(battle.winner_team_raw, Some(0));
        assert_eq!(battle.outcome, BattleOutcome::Draw);
        assert_eq!(battle.assist_spotting, Some(120));
        assert_eq!(battle.assist_tracking, None);
        assert_eq!(battle.assist_stun, Some(30));
        assert_eq!(battle.assist, Some(150));
        assert_eq!(battle.original_xp, Some(0));
        assert_eq!(battle.xp, Some(0));
    }

    #[test]
    fn maps_confirmed_winner_team_contract_to_defeat_draw_and_unknown() {
        let directory = tempdir().unwrap();
        for (name, winner_team, expected) in [
            ("defeat", 1, BattleOutcome::Defeat),
            ("draw", 0, BattleOutcome::Draw),
            ("unknown", 9, BattleOutcome::Unknown),
        ] {
            let path = directory.path().join(format!("{name}.wotreplay"));
            let mut results = realistic_results();
            results[0]["common"]["winnerTeam"] = json!(winner_team);
            fs::write(
                &path,
                completed_replay_bytes(
                    json!({
                        "playerVehicle": "synthetic-vehicle",
                        "dateTime": "11.07.2026 11:16:00"
                    }),
                    results,
                ),
            )
            .unwrap();

            let (battle, _, _) = parse_replay_file(&path).unwrap().into_battle();
            assert_eq!(battle.outcome, expected);
        }
    }

    #[test]
    fn results_vehicle_id_is_primary_metadata_is_fallback_and_conflict_is_explicit() {
        let directory = tempdir().unwrap();
        let results_primary = directory.path().join("results-primary.wotreplay");
        fs::write(
            &results_primary,
            completed_replay_bytes(
                json!({
                    "playerVehicle": "synthetic-vehicle",
                    "dateTime": "11.07.2026 11:16:00"
                }),
                realistic_results(),
            ),
        )
        .unwrap();
        let (primary, _, _) = parse_replay_file(&results_primary).unwrap().into_battle();
        assert_eq!(primary.wg_tank_id, Some(33345));
        assert_eq!(primary.parser_error_code, None);

        let fallback = directory.path().join("metadata-fallback.wotreplay");
        let mut no_results_id = realistic_results();
        no_results_id[0]["personal"]["33345"]
            .as_object_mut()
            .unwrap()
            .remove("typeCompDescr");
        fs::write(
            &fallback,
            completed_replay_bytes(
                json!({
                    "playerVehicle": "synthetic-vehicle",
                    "vehicleCompDescr": 444,
                    "dateTime": "11.07.2026 11:16:00"
                }),
                no_results_id,
            ),
        )
        .unwrap();
        let (fallback, _, _) = parse_replay_file(&fallback).unwrap().into_battle();
        assert_eq!(fallback.wg_tank_id, Some(444));
        assert_eq!(fallback.parser_error_code, None);

        let conflict = directory.path().join("vehicle-conflict.wotreplay");
        fs::write(
            &conflict,
            completed_replay_bytes(
                json!({
                    "playerVehicle": "synthetic-vehicle",
                    "vehicleCompDescr": 444,
                    "dateTime": "11.07.2026 11:16:00"
                }),
                realistic_results(),
            ),
        )
        .unwrap();
        let (conflict, _, _) = parse_replay_file(&conflict).unwrap().into_battle();
        assert_eq!(conflict.data_quality, DataQuality::Full);
        assert_eq!(conflict.wg_tank_id, None);
        assert_eq!(
            conflict.parser_error_code.as_deref(),
            Some("vehicle_id_conflict")
        );
        assert_eq!(conflict.damage, Some(9061));
        assert_eq!(conflict.feature_schema_version, Some(3));
    }

    #[test]
    fn absent_assist_components_remain_missing() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("missing-assist.wotreplay");
        let mut results = realistic_results();
        let stats = results[0]["personal"]["33345"].as_object_mut().unwrap();
        for key in [
            "damageAssistedRadio",
            "damageAssistedTrack",
            "damageAssistedStun",
            "damageAssistedSmoke",
        ] {
            stats.remove(key);
        }
        fs::write(
            &path,
            completed_replay_bytes(
                json!({
                    "playerVehicle": "france-F136_AMX_67_Imbattable",
                    "mapDisplayName": "Cliff",
                    "gameplayID": "ctf",
                    "dateTime": "11.07.2026 11:16:00"
                }),
                results,
            ),
        )
        .unwrap();

        let (battle, _, _) = parse_replay_file(&path).unwrap().into_battle();
        assert_eq!(battle.data_quality, DataQuality::Full);
        assert_eq!(battle.assist, None);
    }
    #[test]
    fn imports_anonymized_captured_replay_headers() {
        let directory = tempdir().unwrap();
        let replay_dir = directory.path().join("replays");
        fs::create_dir(&replay_dir).unwrap();
        fs::write(directory.path().join("WorldOfTanks.exe"), []).unwrap();
        let battle_time = Local::now().format("%d.%m.%Y %H:%M:%S").to_string();
        fs::write(
            replay_dir.join("captured-one.wotreplay"),
            captured_replay_bytes(
                json!({
                    "battleType": 1,
                    "clientVersionFromXml": "World of Tanks v.2.3.0.1 #892",
                    "dateTime": battle_time,
                    "gameplayID": "ctf",
                    "mapDisplayName": "Map A",
                    "mapName": "map_a",
                    "playerVehicle": "nation-Vehicle_A"
                }),
                1,
            ),
        )
        .unwrap();
        fs::write(
            replay_dir.join("captured-two.wotreplay"),
            captured_replay_bytes(
                json!({
                    "battleType": 1,
                    "clientVersionFromXml": "World of Tanks v.2.3.0.1 #892",
                    "dateTime": battle_time,
                    "gameplayID": "ctf",
                    "mapDisplayName": "Map B",
                    "mapName": "map_b",
                    "playerVehicle": "nation-Vehicle_B"
                }),
                1,
            ),
        )
        .unwrap();
        let database = Database::initialize(directory.path().join("test.sqlite3")).unwrap();
        let tracker = tracker(database.clone());
        *tracker.root.write().unwrap() = Some(fs::canonicalize(directory.path()).unwrap());

        thread::sleep(Duration::from_millis(2_100));
        let first_observation = tracker.reconcile(false).unwrap();
        assert_eq!(first_observation.imported, 0);
        assert!(database.recent_battles(10).unwrap().is_empty());

        let result = tracker.reconcile(false).unwrap();
        let battles = database.recent_battles(10).unwrap();

        assert_eq!(result.imported, 2);
        assert_eq!(battles.len(), 2);
        assert!(battles.iter().all(
            |battle| battle.data_quality == DataQuality::Partial && battle.session_id.is_some()
        ));
        let session_id = battles[0].session_id.as_deref().unwrap();
        assert!(
            battles
                .iter()
                .all(|battle| battle.session_id.as_deref() == Some(session_id))
        );
        let session = database.active_session().unwrap().unwrap();
        assert_eq!(session.id, session_id);
        assert_eq!(session.battle_count, 2);
        assert!(
            battles
                .iter()
                .any(|battle| battle.vehicle_key == "nation-vehicle_a")
        );
        assert!(
            battles
                .iter()
                .any(|battle| battle.vehicle_key == "nation-vehicle_b")
        );
    }
    #[test]
    fn appended_replay_content_does_not_duplicate_battle() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("appended.wotreplay");
        let metadata = json!({
            "battleType": 1,
            "dateTime": Local::now().format("%d.%m.%Y %H:%M:%S").to_string(),
            "gameplayID": "ctf",
            "mapDisplayName": "Map",
            "mapName": "map",
            "playerVehicle": "nation-Vehicle"
        });
        fs::write(&path, captured_replay_bytes(metadata.clone(), 1)).unwrap();
        let database = Database::initialize(directory.path().join("test.sqlite3")).unwrap();
        let (mut first, first_state, _) = parse_replay_file(&path).unwrap().into_battle();
        assert_eq!(first.data_quality, DataQuality::Partial);
        assert_eq!(
            database
                .upsert_replay(&mut first, &first_state, true)
                .unwrap(),
            ReplayUpsertOutcome::Inserted
        );
        let session_id = first.session_id.clone().unwrap();

        fs::write(&path, completed_replay_bytes(metadata, realistic_results())).unwrap();
        let (mut completed, completed_state, _) = parse_replay_file(&path).unwrap().into_battle();
        assert_eq!(first.arena_id, completed.arena_id);
        assert_ne!(
            first_state.content_fingerprint,
            completed_state.content_fingerprint
        );
        assert_eq!(
            database
                .upsert_replay(&mut completed, &completed_state, true)
                .unwrap(),
            ReplayUpsertOutcome::Updated
        );

        let battles = database.recent_battles(10).unwrap();
        assert_eq!(battles.len(), 1);
        assert_eq!(battles[0].data_quality, DataQuality::Full);
        assert_eq!(battles[0].damage, Some(9061));
        assert_eq!(battles[0].feature_schema_version, Some(3));
        assert_eq!(battles[0].player_team, Some(2));
        assert_eq!(battles[0].winner_team_raw, Some(2));
        assert_eq!(battles[0].assist_spotting, Some(254));
        assert_eq!(battles[0].assist_tracking, Some(0));
        assert_eq!(battles[0].assist_stun, Some(0));
        assert_eq!(battles[0].original_xp, Some(1439));
        assert_eq!(battles[0].direct_enemy_hits, Some(22));
        assert_eq!(battles[0].direct_team_hits, Some(1));
        assert_eq!(battles[0].piercing_enemy_hits, Some(20));
        assert_eq!(battles[0].explosion_hits, Some(2));
        assert_eq!(battles[0].session_id.as_deref(), Some(session_id.as_str()));
        assert_eq!(database.active_session().unwrap().unwrap().battle_count, 1);
        assert_eq!(
            database
                .upsert_replay(&mut completed, &completed_state, true)
                .unwrap(),
            ReplayUpsertOutcome::Duplicate
        );
        assert_eq!(database.active_session().unwrap().unwrap().battle_count, 1);
    }

    #[test]
    fn partial_to_full_persists_pace_enrichment_without_duplicate_or_outcome_change() {
        let directory = tempdir().unwrap();
        let database_path = directory.path().join("pace-enrichment.sqlite3");
        let replay_path = directory.path().join("pace-enrichment.wotreplay");
        let metadata = pace_metadata();
        fs::write(&replay_path, captured_replay_bytes(metadata.clone(), 1)).unwrap();
        let database = Database::initialize(database_path.clone()).unwrap();

        let (mut partial, partial_state, _) =
            parse_replay_file(&replay_path).unwrap().into_battle();
        assert_eq!(partial.data_quality, DataQuality::Partial);
        assert_eq!(
            partial.battle_pace.context,
            Some(BattlePaceContext::Unknown)
        );
        assert_eq!(
            database
                .upsert_replay(&mut partial, &partial_state, true)
                .unwrap(),
            ReplayUpsertOutcome::Inserted
        );

        fs::write(
            &replay_path,
            completed_replay_bytes(metadata, pace_results(205, 0)),
        )
        .unwrap();
        let (mut full, full_state, _) = parse_replay_file(&replay_path).unwrap().into_battle();
        assert_eq!(full.outcome, BattleOutcome::Victory);
        assert_eq!(
            full.battle_pace.context,
            Some(BattlePaceContext::BorderlineSteamroll)
        );
        assert_eq!(
            database
                .upsert_replay(&mut full, &full_state, true)
                .unwrap(),
            ReplayUpsertOutcome::Updated
        );
        assert_eq!(database.active_session().unwrap().unwrap().battle_count, 1);
        drop(database);

        let reopened = Database::initialize(database_path).unwrap();
        let battles = reopened.recent_battles(10).unwrap();
        assert_eq!(battles.len(), 1);
        assert_eq!(battles[0].data_quality, DataQuality::Full);
        assert_eq!(battles[0].outcome, BattleOutcome::Victory);
        assert_eq!(
            battles[0].battle_pace.context,
            Some(BattlePaceContext::BorderlineSteamroll)
        );
        assert_eq!(
            battles[0].battle_pace.resolver_version.as_deref(),
            Some(BATTLE_PACE_RESOLVER_VERSION)
        );
        assert_eq!(battles[0].battle_pace.destroyed_team1_score, Some(0));
        assert_eq!(battles[0].battle_pace.destroyed_team2_score, Some(15));
        assert_eq!(reopened.active_session().unwrap().unwrap().battle_count, 1);
    }

    #[test]
    fn copied_complete_replay_is_deduplicated_by_arena_unique_id() {
        let directory = tempdir().unwrap();
        let first_path = directory.path().join("first.wotreplay");
        let copied_path = directory.path().join("renamed-copy.wotreplay");
        let bytes = completed_replay_bytes(
            json!({
                "playerVehicle": "france-F136_AMX_67_Imbattable",
                "mapDisplayName": "Cliff",
                "gameplayID": "ctf",
                "dateTime": "11.07.2026 11:16:00"
            }),
            realistic_results(),
        );
        fs::write(&first_path, &bytes).unwrap();
        fs::write(&copied_path, &bytes).unwrap();
        let database = Database::initialize(directory.path().join("test.sqlite3")).unwrap();
        let (mut first, first_state, _) = parse_replay_file(&first_path).unwrap().into_battle();
        assert_eq!(
            database
                .upsert_replay(&mut first, &first_state, false)
                .unwrap(),
            ReplayUpsertOutcome::Inserted
        );
        let (mut copied, copied_state, _) = parse_replay_file(&copied_path).unwrap().into_battle();
        assert_ne!(first_state.source_path_key, copied_state.source_path_key);
        assert_eq!(
            database
                .upsert_replay(&mut copied, &copied_state, false)
                .unwrap(),
            ReplayUpsertOutcome::Duplicate
        );
        assert_eq!(database.recent_battles(10).unwrap().len(), 1);
    }

    #[test]
    fn vehicle_id_conflict_upgrades_the_same_record_without_losing_results() {
        let directory = tempdir().unwrap();
        let replay_path = directory.path().join("vehicle-conflict-upgrade.wotreplay");
        let metadata = json!({
            "playerVehicle": "synthetic-vehicle",
            "vehicleCompDescr": 444,
            "mapDisplayName": "Synthetic map",
            "mapName": "synthetic_map",
            "gameplayID": "ctf",
            "dateTime": "11.07.2026 11:16:00"
        });
        fs::write(&replay_path, replay_bytes(metadata.clone())).unwrap();
        let database = Database::initialize(directory.path().join("test.sqlite3")).unwrap();
        let (mut partial, partial_state, _) =
            parse_replay_file(&replay_path).unwrap().into_battle();
        database
            .upsert_replay(&mut partial, &partial_state, true)
            .unwrap();

        fs::write(
            &replay_path,
            completed_replay_bytes(metadata, realistic_results()),
        )
        .unwrap();
        let (mut full, full_state, _) = parse_replay_file(&replay_path).unwrap().into_battle();
        assert_eq!(full.wg_tank_id, None);
        assert_eq!(
            database
                .upsert_replay(&mut full, &full_state, true)
                .unwrap(),
            ReplayUpsertOutcome::Updated
        );

        let battles = database.recent_battles(10).unwrap();
        assert_eq!(battles.len(), 1);
        assert_eq!(battles[0].data_quality, DataQuality::Full);
        assert_eq!(battles[0].wg_tank_id, None);
        assert_eq!(
            battles[0].parser_error_code.as_deref(),
            Some("vehicle_id_conflict")
        );
        assert_eq!(battles[0].damage, Some(9061));
        assert_eq!(battles[0].feature_schema_version, Some(3));
        assert_eq!(database.active_session().unwrap().unwrap().battle_count, 1);
    }

    #[test]
    fn partial_to_full_upgrade_survives_database_restart() {
        let directory = tempdir().unwrap();
        let replay_path = directory.path().join("restart.wotreplay");
        let database_path = directory.path().join("test.sqlite3");
        let metadata = json!({
            "playerVehicle": "france-F136_AMX_67_Imbattable",
            "mapDisplayName": "Cliff",
            "gameplayID": "ctf",
            "dateTime": "11.07.2026 11:16:00"
        });
        fs::write(&replay_path, replay_bytes(metadata.clone())).unwrap();
        let database = Database::initialize(database_path.clone()).unwrap();
        let (mut partial, state, _) = parse_replay_file(&replay_path).unwrap().into_battle();
        database.upsert_replay(&mut partial, &state, true).unwrap();
        drop(database);

        fs::write(
            &replay_path,
            completed_replay_bytes(metadata, realistic_results()),
        )
        .unwrap();
        let reopened = Database::initialize(database_path).unwrap();
        let (mut full, state, _) = parse_replay_file(&replay_path).unwrap().into_battle();
        assert_eq!(
            reopened.upsert_replay(&mut full, &state, true).unwrap(),
            ReplayUpsertOutcome::Updated
        );
        let battles = reopened.recent_battles(10).unwrap();
        assert_eq!(battles.len(), 1);
        assert_eq!(battles[0].data_quality, DataQuality::Full);
        assert_eq!(battles[0].feature_schema_version, Some(3));
        assert_eq!(battles[0].player_team, Some(2));
        assert_eq!(battles[0].winner_team_raw, Some(2));
        assert_eq!(battles[0].assist_spotting, Some(254));
        assert_eq!(battles[0].assist_tracking, Some(0));
        assert_eq!(battles[0].assist_stun, Some(0));
        assert_eq!(battles[0].original_xp, Some(1439));
        assert_eq!(battles[0].direct_enemy_hits, Some(22));
        assert_eq!(battles[0].direct_team_hits, Some(1));
        assert_eq!(battles[0].piercing_enemy_hits, Some(20));
        assert_eq!(battles[0].explosion_hits, Some(2));
        assert_eq!(reopened.active_session().unwrap().unwrap().battle_count, 1);
    }

    #[test]
    fn watcher_reprocesses_a_replay_after_results_are_appended() {
        let directory = tempdir().unwrap();
        let replay_directory = directory.path().join("replays");
        fs::create_dir(&replay_directory).unwrap();
        fs::write(directory.path().join("WorldOfTanks.exe"), []).unwrap();
        let replay_path = replay_directory.join("growing.wotreplay");
        let metadata = json!({
            "playerVehicle": "france-F136_AMX_67_Imbattable",
            "mapDisplayName": "Cliff",
            "gameplayID": "ctf",
            "dateTime": Local::now().format("%d.%m.%Y %H:%M:%S").to_string()
        });
        fs::write(&replay_path, replay_bytes(metadata.clone())).unwrap();
        let database = Database::initialize(directory.path().join("test.sqlite3")).unwrap();
        let tracker = tracker(database.clone());
        *tracker.root.write().unwrap() = Some(fs::canonicalize(directory.path()).unwrap());

        thread::sleep(Duration::from_millis(2_100));
        tracker.reconcile(false).unwrap();
        tracker.reconcile(false).unwrap();
        assert_eq!(
            database.recent_battles(10).unwrap()[0].data_quality,
            DataQuality::Partial
        );
        assert_eq!(database.active_session().unwrap().unwrap().battle_count, 1);

        fs::write(
            &replay_path,
            completed_replay_bytes(metadata, realistic_results()),
        )
        .unwrap();
        tracker.reconcile(false).unwrap();
        thread::sleep(Duration::from_millis(2_100));
        tracker.reconcile(false).unwrap();
        tracker.reconcile(false).unwrap();

        let battles = database.recent_battles(10).unwrap();
        assert_eq!(battles.len(), 1);
        assert_eq!(battles[0].data_quality, DataQuality::Full);
        assert_eq!(battles[0].damage, Some(9061));
        assert_eq!(battles[0].parser_version, Some(REPLAY_PARSER_VERSION));
        assert_eq!(battles[0].feature_schema_version, Some(3));
        assert_eq!(battles[0].direct_enemy_hits, Some(22));
        assert_eq!(battles[0].direct_team_hits, Some(1));
        assert_eq!(battles[0].piercing_enemy_hits, Some(20));
        assert_eq!(battles[0].explosion_hits, Some(2));
        assert_eq!(database.active_session().unwrap().unwrap().battle_count, 1);
    }

    #[test]
    fn stale_parser_reprocesses_an_old_source_once_without_session_changes() {
        let directory = tempdir().unwrap();
        let replay_directory = directory.path().join("replays");
        fs::create_dir(&replay_directory).unwrap();
        fs::write(directory.path().join("WorldOfTanks.exe"), []).unwrap();
        let replay_path = replay_directory.join("legacy.wotreplay");
        fs::write(
            &replay_path,
            completed_replay_bytes(
                json!({
                    "battleType": 1,
                    "dateTime": "11.07.2026 11:16:00",
                    "gameplayID": "ctf",
                    "mapDisplayName": "Synthetic map",
                    "mapName": "synthetic_map",
                    "playerVehicle": "synthetic-vehicle"
                }),
                frag_results(
                    Some(json!(3)),
                    json!(0),
                    Some(json!({"854161": {"frags": 3}})),
                ),
            ),
        )
        .unwrap();
        OpenOptions::new()
            .write(true)
            .open(&replay_path)
            .unwrap()
            .set_times(
                FileTimes::new().set_modified(
                    SystemTime::now()
                        .checked_sub(Duration::from_secs(20 * 60))
                        .unwrap(),
                ),
            )
            .unwrap();

        let database = Database::initialize(directory.path().join("test.sqlite3")).unwrap();
        let canonical_replay_path = fs::canonicalize(&replay_path).unwrap();
        let (mut legacy, state, _) = parse_replay_file(&canonical_replay_path)
            .unwrap()
            .into_battle();
        legacy.parser_version = Some(3);
        legacy.feature_schema_version = Some(2);
        assert_eq!(
            database.upsert_replay(&mut legacy, &state, true).unwrap(),
            ReplayUpsertOutcome::Inserted
        );
        assert_eq!(
            database.recent_battles(1).unwrap()[0].parser_version,
            Some(3)
        );
        assert!(
            database
                .stale_replay_source_keys()
                .unwrap()
                .contains(&state.source_path_key)
        );
        let discovered = fs::read_dir(fs::canonicalize(&replay_directory).unwrap())
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(
            hash_text(&discovered.to_string_lossy().to_ascii_lowercase()),
            state.source_path_key
        );
        let session_before = database.active_session().unwrap().unwrap();
        let pace_before = database.recent_battles(1).unwrap()[0].battle_pace.clone();

        let tracker = tracker(database.clone());
        *tracker.root.write().unwrap() = Some(fs::canonicalize(directory.path()).unwrap());

        let first_observation = tracker.reconcile(false).unwrap();
        assert_eq!(
            (first_observation.scanned, first_observation.imported),
            (0, 0)
        );
        assert_eq!(tracker.team_relative_reconciliation_status().enriched, 1);
        let refresh = tracker.reconcile(false).unwrap();
        assert_eq!(
            (refresh.scanned, refresh.imported, refresh.duplicates),
            (0, 0, 0),
            "stored={:?}",
            database
                .recent_battles(1)
                .unwrap()
                .into_iter()
                .map(|battle| (battle.parser_version, battle.frags))
                .collect::<Vec<_>>()
        );

        let battles = database.recent_battles(10).unwrap();
        assert_eq!(battles.len(), 1);
        assert_eq!(battles[0].frags, Some(3));
        assert_eq!(battles[0].parser_version, Some(REPLAY_PARSER_VERSION));
        assert_eq!(battles[0].feature_schema_version, Some(3));
        assert_eq!(battles[0].direct_enemy_hits, Some(22));
        assert_eq!(battles[0].direct_team_hits, Some(1));
        assert_eq!(battles[0].piercing_enemy_hits, Some(20));
        assert_eq!(battles[0].explosion_hits, Some(2));
        assert_eq!(battles[0].session_id, legacy.session_id);
        assert_eq!(battles[0].outcome, legacy.outcome);
        assert_eq!(battles[0].battle_pace, pace_before);
        assert_eq!(database.active_session().unwrap().unwrap(), session_before);

        assert_eq!(tracker.reconcile(false).unwrap().imported, 0);
        assert_eq!(database.recent_battles(10).unwrap().len(), 1);
        assert_eq!(database.active_session().unwrap().unwrap(), session_before);
    }

    #[test]
    fn legacy_reconciliation_uses_exact_fingerprint_after_source_move() {
        let directory = tempdir().unwrap();
        let replay_directory = directory.path().join("replays");
        fs::create_dir(&replay_directory).unwrap();
        fs::write(directory.path().join("WorldOfTanks.exe"), []).unwrap();
        let replay_path = replay_directory.join("moved-source.wotreplay");
        fs::write(
            &replay_path,
            completed_replay_bytes(
                json!({
                    "battleType": 1,
                    "dateTime": "11.07.2026 11:16:00",
                    "gameplayID": "ctf",
                    "mapDisplayName": "Synthetic map",
                    "mapName": "synthetic_map",
                    "playerVehicle": "synthetic-vehicle"
                }),
                realistic_results(),
            ),
        )
        .unwrap();
        OpenOptions::new()
            .write(true)
            .open(&replay_path)
            .unwrap()
            .set_times(
                FileTimes::new().set_modified(
                    SystemTime::now()
                        .checked_sub(Duration::from_secs(20 * 60))
                        .unwrap(),
                ),
            )
            .unwrap();

        let database = Database::initialize(directory.path().join("test.sqlite3")).unwrap();
        let (mut legacy, mut stored_state, _) =
            parse_replay_file(&fs::canonicalize(&replay_path).unwrap())
                .unwrap()
                .into_battle();
        legacy.parser_version = Some(6);
        legacy.feature_schema_version = Some(2);
        stored_state.source_path_key = "previous-location-key".into();
        database
            .upsert_replay(&mut legacy, &stored_state, false)
            .unwrap();

        let tracker = tracker(database.clone());
        *tracker.root.write().unwrap() = Some(fs::canonicalize(directory.path()).unwrap());
        tracker.reconcile(false).unwrap();

        assert_eq!(tracker.team_relative_reconciliation_status().enriched, 1);
        let stored = database.recent_battles(1).unwrap().remove(0);
        assert_eq!(stored.parser_version, Some(7));
        assert_eq!(stored.feature_schema_version, Some(3));
        assert!(
            database
                .team_relative_facts(&stored.arena_id)
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn legacy_reconciliation_pages_past_recent_files_without_starvation() {
        let directory = tempdir().unwrap();
        let replay_directory = directory.path().join("replays");
        fs::create_dir(&replay_directory).unwrap();
        fs::write(directory.path().join("WorldOfTanks.exe"), []).unwrap();
        let database = Database::initialize(directory.path().join("test.sqlite3")).unwrap();

        for index in 0_i64..45 {
            let replay_path = replay_directory.join(format!("reconciliation-{index:02}.wotreplay"));
            let mut results = realistic_results();
            results[0]["arenaUniqueID"] = json!(50_000_i64 + index);
            fs::write(
                &replay_path,
                completed_replay_bytes(
                    json!({
                        "battleType": 1,
                        "dateTime": "11.07.2026 11:16:00",
                        "gameplayID": "ctf",
                        "mapDisplayName": format!("Synthetic map {index}"),
                        "mapName": format!("synthetic_map_{index}"),
                        "playerVehicle": "synthetic-vehicle"
                    }),
                    results,
                ),
            )
            .unwrap();
            let age = if index < 25 { 20 * 60 } else { 5 * 60 };
            OpenOptions::new()
                .write(true)
                .open(&replay_path)
                .unwrap()
                .set_times(
                    FileTimes::new().set_modified(
                        SystemTime::now()
                            .checked_sub(Duration::from_secs(age as u64))
                            .unwrap(),
                    ),
                )
                .unwrap();
            let canonical = fs::canonicalize(&replay_path).unwrap();
            let (mut battle, state, _) = parse_replay_file(&canonical).unwrap().into_battle();
            if index < 25 {
                battle.parser_version = Some(2 + index % 4);
                battle.feature_schema_version = Some(2);
            }
            assert_eq!(
                database.upsert_replay(&mut battle, &state, false).unwrap(),
                ReplayUpsertOutcome::Inserted
            );
        }

        let tracker = tracker(database.clone());
        *tracker.root.write().unwrap() = Some(fs::canonicalize(directory.path()).unwrap());
        for _ in 0..8 {
            tracker.reconcile(false).unwrap();
        }

        assert!(database.stale_replay_source_keys().unwrap().is_empty());
        let battles = database.recent_battles(100).unwrap();
        assert_eq!(battles.len(), 45);
        assert_eq!(
            battles
                .iter()
                .filter(|battle| battle.parser_version == Some(REPLAY_PARSER_VERSION))
                .count(),
            45
        );
        assert_eq!(tracker.team_relative_reconciliation_status().enriched, 25);
        assert_eq!(tracker.reconcile(false).unwrap().imported, 0);
    }

    #[test]
    fn stale_parser_without_source_remains_unverified() {
        let directory = tempdir().unwrap();
        let replay_directory = directory.path().join("replays");
        fs::create_dir(&replay_directory).unwrap();
        fs::write(directory.path().join("WorldOfTanks.exe"), []).unwrap();
        let replay_path = replay_directory.join("missing-after-import.wotreplay");
        fs::write(
            &replay_path,
            completed_replay_bytes(
                json!({
                    "battleType": 1,
                    "dateTime": "11.07.2026 11:16:00",
                    "gameplayID": "ctf",
                    "playerVehicle": "synthetic-vehicle"
                }),
                frag_results(
                    Some(json!(2)),
                    json!(0),
                    Some(json!({"854161": {"frags": 2}})),
                ),
            ),
        )
        .unwrap();
        let canonical = fs::canonicalize(&replay_path).unwrap();
        let database = Database::initialize(directory.path().join("test.sqlite3")).unwrap();
        let (mut legacy, state, _) = parse_replay_file(&canonical).unwrap().into_battle();
        legacy.parser_version = Some(REPLAY_PARSER_VERSION - 1);
        legacy.feature_schema_version = Some(2);
        database.upsert_replay(&mut legacy, &state, true).unwrap();
        fs::remove_file(&canonical).unwrap();

        let tracker = tracker(database.clone());
        *tracker.root.write().unwrap() = Some(fs::canonicalize(directory.path()).unwrap());
        assert_eq!(tracker.reconcile(false).unwrap().scanned, 0);

        let stored = database.recent_battles(1).unwrap().remove(0);
        assert_eq!(stored.frags, Some(2));
        assert_eq!(stored.parser_version, Some(REPLAY_PARSER_VERSION - 1));
        assert_eq!(stored.feature_schema_version, Some(2));
        assert_eq!(
            tracker
                .team_relative_reconciliation_status()
                .skipped_no_source,
            1
        );
        assert!(
            database
                .stale_replay_source_keys()
                .unwrap()
                .contains(&state.source_path_key)
        );
    }

    #[test]
    fn stale_parser_corruption_and_conflict_preserve_existing_full_data() {
        for case in ["corrupt", "conflict"] {
            let directory = tempdir().unwrap();
            let replay_directory = directory.path().join("replays");
            fs::create_dir(&replay_directory).unwrap();
            fs::write(directory.path().join("WorldOfTanks.exe"), []).unwrap();
            let replay_path = replay_directory.join(format!("{case}.wotreplay"));
            let metadata = json!({
                "battleType": 1,
                "dateTime": "11.07.2026 11:16:00",
                "gameplayID": "ctf",
                "playerVehicle": "synthetic-vehicle"
            });
            fs::write(
                &replay_path,
                completed_replay_bytes(
                    metadata.clone(),
                    frag_results(
                        Some(json!(2)),
                        json!(0),
                        Some(json!({"854161": {"frags": 2}})),
                    ),
                ),
            )
            .unwrap();
            let canonical = fs::canonicalize(&replay_path).unwrap();
            let database = Database::initialize(directory.path().join("test.sqlite3")).unwrap();
            let (mut legacy, state, _) = parse_replay_file(&canonical).unwrap().into_battle();
            legacy.parser_version = Some(if case == "corrupt" { 2 } else { 4 });
            legacy.feature_schema_version = Some(2);
            database.upsert_replay(&mut legacy, &state, true).unwrap();
            let stored_before = database.recent_battles(1).unwrap().remove(0);
            let session_before = database.active_session().unwrap().unwrap();

            if case == "corrupt" {
                fs::write(&canonical, b"not-a-replay").unwrap();
            } else {
                fs::write(
                    &canonical,
                    completed_replay_bytes(
                        metadata,
                        frag_results(
                            Some(json!(2)),
                            json!(0),
                            Some(json!({"854161": {"frags": 3}})),
                        ),
                    ),
                )
                .unwrap();
            }
            OpenOptions::new()
                .write(true)
                .open(&canonical)
                .unwrap()
                .set_times(
                    FileTimes::new().set_modified(
                        SystemTime::now()
                            .checked_sub(Duration::from_secs(20 * 60))
                            .unwrap(),
                    ),
                )
                .unwrap();

            let tracker = tracker(database.clone());
            *tracker.root.write().unwrap() = Some(fs::canonicalize(directory.path()).unwrap());
            tracker.reconcile(false).unwrap();
            tracker.reconcile(false).unwrap();

            let stored_after = database.recent_battles(1).unwrap().remove(0);
            assert_eq!(stored_after.frags, stored_before.frags, "{case}");
            assert_eq!(
                stored_after.parser_version, stored_before.parser_version,
                "{case}"
            );
            assert_eq!(
                stored_after.feature_schema_version, stored_before.feature_schema_version,
                "{case}"
            );
            assert_eq!(
                stored_after.direct_enemy_hits, stored_before.direct_enemy_hits,
                "{case}"
            );
            assert_eq!(
                stored_after.direct_team_hits, stored_before.direct_team_hits,
                "{case}"
            );
            assert_eq!(
                stored_after.piercing_enemy_hits, stored_before.piercing_enemy_hits,
                "{case}"
            );
            assert_eq!(
                stored_after.explosion_hits, stored_before.explosion_hits,
                "{case}"
            );
            assert_eq!(stored_after.outcome, stored_before.outcome, "{case}");
            assert_eq!(
                stored_after.battle_pace, stored_before.battle_pace,
                "{case}"
            );
            assert_eq!(
                database.active_session().unwrap().unwrap(),
                session_before,
                "{case}"
            );
            if case == "conflict" {
                assert_eq!(tracker.team_relative_reconciliation_status().conflicts, 1);
            } else {
                assert_eq!(tracker.team_relative_reconciliation_status().errors, 1);
            }
        }
    }
    #[test]
    fn rejects_bad_and_truncated_headers() {
        let mut b = replay_bytes(json!({"playerVehicle":"tank"}));
        b[0] = 0;
        assert_ne!(
            u32::from_le_bytes(b[0..4].try_into().unwrap()),
            REPLAY_MAGIC
        );
        assert!(serde_json::from_slice::<Value>(&b[12..13]).is_err());
    }
    #[test]
    fn replay_file_enforces_signature_json_and_size() {
        let directory = tempdir().unwrap();
        let valid = directory.path().join("valid.wotreplay");
        fs::write(&valid, replay_bytes(json!({"playerVehicle":"tank","gameplayID":"random","dateTime":"10.07.2026 12:00:00","clientVersion":"2.3"}))).unwrap();
        let (battle, _, version) = parse_replay_file(&valid).unwrap().into_battle();
        assert_eq!(battle.vehicle_key, "tank");
        assert_eq!(version.as_deref(), Some("2.3"));
        assert_eq!(battle.data_quality, DataQuality::Partial);
        assert_eq!(battle.damage, None);

        let bad_magic = directory.path().join("bad.wotreplay");
        let mut bytes = replay_bytes(json!({"playerVehicle":"tank"}));
        bytes[0] = 0;
        fs::write(&bad_magic, bytes).unwrap();
        assert!(matches!(
            parse_replay_file(&bad_magic),
            Err(AppError::InvalidReplay)
        ));

        let broken_json = directory.path().join("broken.wotreplay");
        let mut bytes = replay_bytes(json!({"playerVehicle":"tank"}));
        bytes[12] = b'!';
        fs::write(&broken_json, bytes).unwrap();
        assert!(matches!(
            parse_replay_file(&broken_json),
            Err(AppError::InvalidReplay)
        ));

        let partial = directory.path().join("partial.wotreplay");
        fs::write(&partial, [0_u8; 8]).unwrap();
        assert!(matches!(
            parse_replay_file(&partial),
            Err(AppError::ReplayIncomplete)
        ));

        let oversized = directory.path().join("oversized.wotreplay");
        File::create(&oversized)
            .unwrap()
            .set_len(MAX_REPLAY_BYTES + 1)
            .unwrap();
        assert!(matches!(
            parse_replay_file(&oversized),
            Err(AppError::ReplayTooLarge)
        ));

        let absurd_block = directory.path().join("absurd-block.wotreplay");
        let metadata = serde_json::to_vec(&json!({"playerVehicle":"tank"})).unwrap();
        let mut bytes = Vec::new();
        bytes.extend(REPLAY_MAGIC.to_le_bytes());
        bytes.extend(2_u32.to_le_bytes());
        bytes.extend((metadata.len() as u32).to_le_bytes());
        bytes.extend(metadata);
        bytes.extend(((MAX_RESULTS_BYTES as u32) + 1).to_le_bytes());
        fs::write(&absurd_block, bytes).unwrap();
        assert!(matches!(
            parse_replay_file(&absurd_block),
            Err(AppError::InvalidReplay)
        ));

        let truncated_block = directory.path().join("truncated-block.wotreplay");
        let metadata = serde_json::to_vec(&json!({"playerVehicle":"tank"})).unwrap();
        let mut bytes = Vec::new();
        bytes.extend(REPLAY_MAGIC.to_le_bytes());
        bytes.extend(2_u32.to_le_bytes());
        bytes.extend((metadata.len() as u32).to_le_bytes());
        bytes.extend(metadata);
        bytes.extend(128_u32.to_le_bytes());
        bytes.extend(b"{}");
        fs::write(&truncated_block, bytes).unwrap();
        assert!(matches!(
            parse_replay_file(&truncated_block),
            Err(AppError::ReplayIncomplete)
        ));

        let invalid_results = directory.path().join("invalid-results.wotreplay");
        let metadata = serde_json::to_vec(&json!({
            "playerVehicle":"tank",
            "gameplayID":"random",
            "dateTime":"10.07.2026 12:00:00"
        }))
        .unwrap();
        fs::write(
            &invalid_results,
            replay_with_raw_second_block(metadata, b"not-json".to_vec()),
        )
        .unwrap();
        let (battle, _, _) = parse_replay_file(&invalid_results).unwrap().into_battle();
        assert_eq!(battle.data_quality, DataQuality::Partial);
        assert_eq!(
            battle.parser_error_code.as_deref(),
            Some("invalid_results_json")
        );
        assert_eq!(battle.damage, None);
    }
    #[test]
    fn parses_json_and_pythonish_stats() {
        let a=parse_session_stats("x sessionStats {'sessionStats': {'france-AMX_13': {'battlesCount': 2, 'damage': 1200, 'wins': 1, 'xp': 800}}}").unwrap();
        assert_eq!(a["france-amx_13"].damage, Some(1200));
    }
    #[test]
    fn delta_keeps_missing_accuracy_missing() {
        let a = StatsSnapshot {
            battles: 1,
            damage: Some(10),
            ..Default::default()
        };
        let b = StatsSnapshot {
            battles: 2,
            damage: Some(30),
            ..Default::default()
        };
        let meta = replay_from_metadata(
            "x".into(),
            &json!({"playerVehicle":"tank","dateTime":"10.07.2026 12:00:00"}),
            None,
        )
        .unwrap();
        let d = delta_battle(&meta, &a, &b);
        assert_eq!(d.damage, Some(20));
        assert_eq!(d.shots, None);
    }
    #[test]
    fn refuses_oversized_log_record() {
        assert!(matches!(
            parse_session_stats(&"x".repeat(MAX_LOG_RECORD_BYTES + 1)),
            Err(AppError::LogRecordTooLarge)
        ));
    }

    #[test]
    fn log_cursor_consumes_appends_once_and_handles_rotation() {
        let directory = tempdir().unwrap();
        fs::create_dir(directory.path().join("replays")).unwrap();
        let database = Database::initialize(directory.path().join("test.sqlite3")).unwrap();
        let tracker = tracker(database);
        let log = directory.path().join("python.log");
        let root = fs::canonicalize(directory.path()).unwrap();
        fs::write(&log, stats_line(1, 100)).unwrap();
        assert_eq!(tracker.process_log(&root).unwrap(), ParserState::Ready);
        assert!(tracker.pending_deltas.lock().unwrap().is_empty());

        OpenOptions::new()
            .append(true)
            .open(&log)
            .unwrap()
            .write_all(stats_line(2, 350).as_bytes())
            .unwrap();
        tracker.process_log(&root).unwrap();
        assert_eq!(tracker.pending_deltas.lock().unwrap().len(), 1);
        tracker.process_log(&root).unwrap();
        assert_eq!(
            tracker.pending_deltas.lock().unwrap().len(),
            1,
            "idempotent rescan must not duplicate a delta"
        );

        fs::write(&log, stats_line(0, 0)).unwrap();
        tracker.process_log(&root).unwrap();
        assert!(
            tracker.pending_deltas.lock().unwrap().is_empty(),
            "rotation primes a baseline without a fake delta"
        );
    }

    #[test]
    fn correlates_one_battle_and_marks_multiple_candidates_ambiguous() {
        let directory = tempdir().unwrap();
        fs::create_dir(directory.path().join("replays")).unwrap();
        let database = Database::initialize(directory.path().join("test.sqlite3")).unwrap();
        let tracker = tracker(database.clone());
        let now = Utc::now().timestamp_millis();
        let mut battle = partial_battle("one", "tank", now);
        database.insert_battle(&mut battle, false).unwrap();
        let log = directory.path().join("python.log");
        let root = fs::canonicalize(directory.path()).unwrap();
        fs::write(&log, stats_line(1, 100)).unwrap();
        tracker.process_log(&root).unwrap();
        OpenOptions::new()
            .append(true)
            .open(&log)
            .unwrap()
            .write_all(stats_line(2, 600).as_bytes())
            .unwrap();
        tracker.process_log(&root).unwrap();
        tracker.correlate_pending().unwrap();
        let stored = database.recent_battles(1).unwrap().remove(0);
        assert_eq!(stored.data_quality, DataQuality::Full);
        assert_eq!(stored.damage, Some(500));

        let mut first = partial_battle("two-a", "tank", now + 1);
        let mut second = partial_battle("two-b", "tank", now + 2);
        database.insert_battle(&mut first, false).unwrap();
        database.insert_battle(&mut second, false).unwrap();
        OpenOptions::new()
            .append(true)
            .open(&log)
            .unwrap()
            .write_all(stats_line(3, 900).as_bytes())
            .unwrap();
        tracker.process_log(&root).unwrap();
        tracker.correlate_pending().unwrap();
        let ambiguous = database
            .recent_battles(3)
            .unwrap()
            .into_iter()
            .filter(|battle| battle.arena_id.starts_with("two-"))
            .collect::<Vec<_>>();
        assert_eq!(ambiguous.len(), 2);
        assert!(
            ambiguous
                .iter()
                .all(|battle| battle.data_quality == DataQuality::Ambiguous
                    && battle.damage.is_none())
        );
    }

    #[test]
    fn delta_waits_while_new_replay_is_unstable() {
        let directory = tempdir().unwrap();
        let replay_dir = directory.path().join("replays");
        fs::create_dir(&replay_dir).unwrap();
        fs::write(directory.path().join("WorldOfTanks.exe"), []).unwrap();
        let database = Database::initialize(directory.path().join("test.sqlite3")).unwrap();
        let tracker = tracker(database.clone());
        let root = fs::canonicalize(directory.path()).unwrap();
        *tracker.root.write().unwrap() = Some(root.clone());
        let now = Utc::now().timestamp_millis();
        let mut old = partial_battle("old-partial", "tank", now - 60_000);
        database.insert_battle(&mut old, false).unwrap();
        let log = directory.path().join("python.log");
        fs::write(&log, stats_line(1, 100)).unwrap();
        tracker.process_log(&root).unwrap();
        fs::write(
            replay_dir.join("new.wotreplay"),
            replay_bytes(json!({
                "playerVehicle": "tank",
                "gameplayID": "random"
            })),
        )
        .unwrap();
        OpenOptions::new()
            .append(true)
            .open(&log)
            .unwrap()
            .write_all(stats_line(2, 600).as_bytes())
            .unwrap();

        tracker.reconcile(false).unwrap();

        let stored = database
            .recent_battles(1)
            .unwrap()
            .into_iter()
            .find(|battle| battle.arena_id == "old-partial")
            .unwrap();
        assert_eq!(stored.data_quality, DataQuality::Partial);
        assert_eq!(stored.damage, None);
        assert_eq!(tracker.pending_deltas.lock().unwrap().len(), 1);
    }
}
