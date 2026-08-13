use std::{
    collections::{HashMap, HashSet},
    env, fs,
    fs::OpenOptions,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use afterbattle_lib::{models::IntegrityReport, storage::Database};
use chrono::Utc;
use rusqlite::{Connection, OpenFlags};
use sha2::{Digest, Sha256};

#[derive(Debug, PartialEq, Eq)]
struct DataCounts {
    battles_total: i64,
    full: i64,
    partial: i64,
    sessions_total: i64,
    empty_finished_sessions: usize,
    replay_files: i64,
    certain_duplicate_groups: usize,
    ambiguous_candidates: usize,
}

#[derive(Debug)]
struct IdentityRow {
    arena_unique_id: Option<i64>,
    battle_time: i64,
    vehicle_key: String,
    map_name: Option<String>,
    battle_type: Option<String>,
    source_kind: String,
}

fn sha256(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn verify_complete_backup(
    production_root: &Path,
    backup_root: &Path,
    current: &Path,
) -> Result<(), String> {
    for entry in fs::read_dir(current).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let source = entry.path();
        let source_metadata = fs::symlink_metadata(&source).map_err(|error| error.to_string())?;
        if source_metadata.file_type().is_symlink() {
            return Err(format!(
                "refusing backup containing a symlink: {}",
                source.display()
            ));
        }
        let relative = source
            .strip_prefix(production_root)
            .map_err(|error| error.to_string())?;
        let backup = backup_root.join(relative);
        let backup_metadata = fs::symlink_metadata(&backup)
            .map_err(|_| format!("backup is missing {}", relative.display()))?;
        if backup_metadata.file_type().is_symlink() {
            return Err(format!("refusing backup symlink: {}", relative.display()));
        }
        if source_metadata.is_dir() {
            if !backup_metadata.is_dir() {
                return Err(format!(
                    "backup entry is not a directory: {}",
                    relative.display()
                ));
            }
            verify_complete_backup(production_root, backup_root, &source)?;
        } else if source_metadata.is_file() {
            if !backup_metadata.is_file() {
                return Err(format!(
                    "backup entry is not a file: {}",
                    relative.display()
                ));
            }
            if source_metadata.len() != backup_metadata.len()
                || sha256(&source)? != sha256(&backup)?
            {
                return Err(format!(
                    "backup file differs from production: {}",
                    relative.display()
                ));
            }
        } else {
            return Err(format!(
                "unsupported production entry: {}",
                relative.display()
            ));
        }
    }
    Ok(())
}

fn root(parents: &mut [usize], index: usize) -> usize {
    if parents[index] != index {
        parents[index] = root(parents, parents[index]);
    }
    parents[index]
}

fn join(parents: &mut [usize], first: usize, second: usize) {
    let first = root(parents, first);
    let second = root(parents, second);
    if first != second {
        parents[second] = first;
    }
}

fn certain_duplicate_groups(connection: &Connection) -> rusqlite::Result<usize> {
    let rows = connection
        .prepare(
            "SELECT arena_unique_id,battle_time,vehicle_key,map_name,battle_type,source_kind FROM battles",
        )?
        .query_map([], |row| {
            Ok(IdentityRow {
                arena_unique_id: row.get(0)?,
                battle_time: row.get(1)?,
                vehicle_key: row.get(2)?,
                map_name: row.get(3)?,
                battle_type: row.get(4)?,
                source_kind: row.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut parents = (0..rows.len()).collect::<Vec<_>>();
    let mut by_arena = HashMap::<i64, Vec<usize>>::new();
    let mut by_stable = HashMap::<(i64, String, String, String), Vec<usize>>::new();
    for (index, row) in rows.iter().enumerate() {
        if let Some(arena_unique_id) = row.arena_unique_id {
            by_arena.entry(arena_unique_id).or_default().push(index);
        }
        if row.source_kind != "tomato"
            && let (Some(map), Some(battle_type)) = (&row.map_name, &row.battle_type)
            && !map.is_empty()
            && !battle_type.is_empty()
        {
            by_stable
                .entry((
                    row.battle_time,
                    row.vehicle_key.clone(),
                    map.clone(),
                    battle_type.clone(),
                ))
                .or_default()
                .push(index);
        }
    }
    for indices in by_arena.values().filter(|indices| indices.len() > 1) {
        for index in indices.iter().skip(1) {
            join(&mut parents, indices[0], *index);
        }
    }
    for indices in by_stable.values().filter(|indices| indices.len() > 1) {
        let arena_ids = indices
            .iter()
            .filter_map(|index| rows[*index].arena_unique_id)
            .collect::<HashSet<_>>();
        if arena_ids.len() <= 1 {
            for index in indices.iter().skip(1) {
                join(&mut parents, indices[0], *index);
            }
        }
    }
    let mut component_sizes = HashMap::<usize, usize>::new();
    for index in 0..rows.len() {
        *component_sizes
            .entry(root(&mut parents, index))
            .or_default() += 1;
    }
    Ok(component_sizes.values().filter(|size| **size > 1).count())
}

fn data_counts(path: &Path, integrity: &IntegrityReport) -> Result<DataCounts, String> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| error.to_string())?;
    let (battles_total, full, partial) = connection
        .query_row(
            "SELECT COUNT(*),COALESCE(SUM(data_quality='full'),0),COALESCE(SUM(data_quality='partial'),0) FROM battles",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(|error| error.to_string())?;
    let sessions_total = connection
        .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    let replay_files = connection
        .query_row("SELECT COUNT(*) FROM replay_files", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    let certain_duplicate_groups =
        certain_duplicate_groups(&connection).map_err(|error| error.to_string())?;
    Ok(DataCounts {
        battles_total,
        full,
        partial,
        sessions_total,
        empty_finished_sessions: integrity.empty_ended_sessions,
        replay_files,
        certain_duplicate_groups,
        ambiguous_candidates: integrity.ambiguous_candidate_groups,
    })
}

fn write_snapshot(
    report: &mut fs::File,
    label: &str,
    integrity: &IntegrityReport,
    counts: &DataCounts,
) -> std::io::Result<()> {
    writeln!(
        report,
        "{label}.integrity_check={:?}",
        integrity.integrity_check
    )?;
    writeln!(
        report,
        "{label}.foreign_key_check={:?}",
        integrity.foreign_key_check
    )?;
    writeln!(report, "{label}.battles_total={}", counts.battles_total)?;
    writeln!(report, "{label}.full={}", counts.full)?;
    writeln!(report, "{label}.partial={}", counts.partial)?;
    writeln!(report, "{label}.sessions_total={}", counts.sessions_total)?;
    writeln!(
        report,
        "{label}.empty_finished_sessions={}",
        counts.empty_finished_sessions
    )?;
    writeln!(report, "{label}.replay_files={}", counts.replay_files)?;
    writeln!(
        report,
        "{label}.certain_duplicate_groups={}",
        counts.certain_duplicate_groups
    )?;
    writeln!(
        report,
        "{label}.ambiguous_candidates={}",
        counts.ambiguous_candidates
    )?;
    report.sync_all()
}

#[test]
#[ignore = "destructive by design; requires an explicitly named database copy"]
fn cleanup_explicit_database_copy_only() {
    assert_eq!(
        env::var("AFTERBATTLE_CLEANUP_CONFIRM").as_deref(),
        Ok("I_HAVE_A_BACKUP"),
        "set AFTERBATTLE_CLEANUP_CONFIRM=I_HAVE_A_BACKUP"
    );
    let path = PathBuf::from(
        env::var("AFTERBATTLE_DB_COPY").expect("set AFTERBATTLE_DB_COPY to a copied SQLite file"),
    );
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .expect("copy path must have a UTF-8 file name");
    assert!(
        file_name.ends_with(".copy.sqlite3"),
        "refusing cleanup: file name must end with .copy.sqlite3"
    );
    assert!(path.is_file(), "database copy does not exist");
    let canonical = fs::canonicalize(&path).expect("database copy cannot be canonicalized");
    let database = Database::initialize(canonical).expect("database copy cannot be opened");
    let before = database
        .integrity_report()
        .expect("integrity report failed");
    assert!(
        before.is_healthy(),
        "database copy is not healthy: {before:?}"
    );

    let cleanup = database
        .cleanup_legacy_data()
        .expect("legacy cleanup failed");

    assert!(cleanup.after.is_healthy());
    assert_eq!(cleanup.after.certain_duplicate_records, 0);
    println!(
        "cleanup complete: merged={}, deleted_empty_sessions={}, ambiguous_unchanged={}",
        cleanup.merged_battles,
        cleanup.deleted_empty_sessions,
        cleanup.after.ambiguous_candidate_groups
    );
}

#[test]
#[ignore = "destructive by design; modifies the canonical production database"]
fn cleanup_explicit_live_database_only() {
    assert_eq!(
        env::var("AFTERBATTLE_LIVE_CLEANUP_CONFIRM").as_deref(),
        Ok("I_UNDERSTAND_THIS_MODIFIES_MY_REAL_DATABASE"),
        "set AFTERBATTLE_LIVE_CLEANUP_CONFIRM=I_UNDERSTAND_THIS_MODIFIES_MY_REAL_DATABASE"
    );

    let appdata = PathBuf::from(env::var_os("APPDATA").expect("APPDATA is not set"));
    let production_root = fs::canonicalize(appdata.join("app.afterbattle.desktop"))
        .expect("production data directory cannot be canonicalized");
    let production_database = fs::canonicalize(production_root.join("afterbattle.sqlite3"))
        .expect("production database cannot be canonicalized");
    assert_eq!(
        production_database.parent(),
        Some(production_root.as_path()),
        "refusing a database outside the canonical production data directory"
    );
    assert_eq!(
        production_database
            .file_name()
            .and_then(|name| name.to_str()),
        Some("afterbattle.sqlite3"),
        "refusing a non-production database name"
    );

    let backup_root = fs::canonicalize(
        env::var_os("AFTERBATTLE_DATA_BACKUP")
            .map(PathBuf::from)
            .expect("set AFTERBATTLE_DATA_BACKUP to a complete data-directory backup"),
    )
    .expect("backup directory cannot be canonicalized");
    assert!(backup_root.is_dir(), "backup path is not a directory");
    assert!(
        !backup_root.starts_with(&production_root) && !production_root.starts_with(&backup_root),
        "backup must be separate from the production data directory"
    );
    let backup_database = backup_root.join("afterbattle.sqlite3");
    assert!(
        backup_database.is_file(),
        "backup does not contain afterbattle.sqlite3"
    );
    verify_complete_backup(&production_root, &backup_root, &production_root)
        .expect("backup is incomplete or stale");
    let hash_before = sha256(&production_database).expect("production database hash failed");
    let backup_hash = sha256(&backup_database).expect("backup database hash failed");
    assert_eq!(
        hash_before, backup_hash,
        "backup database hash differs from production"
    );

    let report_path = PathBuf::from(
        env::var_os("AFTERBATTLE_CLEANUP_REPORT")
            .expect("set AFTERBATTLE_CLEANUP_REPORT to a new report path"),
    );
    assert!(
        !report_path.exists(),
        "refusing to overwrite an existing cleanup report"
    );
    let report_parent = fs::canonicalize(
        report_path
            .parent()
            .expect("cleanup report must have a parent directory"),
    )
    .expect("cleanup report parent cannot be canonicalized");
    assert!(
        !report_parent.starts_with(&production_root)
            && !production_root.starts_with(&report_parent),
        "cleanup report must be outside the production data directory"
    );
    assert!(
        !report_parent.starts_with(&backup_root),
        "cleanup report must not modify the backup directory"
    );
    let report_name = report_path
        .file_name()
        .expect("cleanup report must have a file name");
    let canonical_report_path = report_parent.join(report_name);
    let mut report = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&canonical_report_path)
        .expect("cleanup report could not be exclusively created");
    writeln!(report, "timestamp={}", Utc::now().to_rfc3339()).unwrap();
    writeln!(report, "sha256_before={hash_before}").unwrap();
    writeln!(report, "backup_sha256={backup_hash}").unwrap();
    report.sync_all().unwrap();

    let lock_probe =
        Connection::open_with_flags(&production_database, OpenFlags::SQLITE_OPEN_READ_WRITE)
            .expect("production database cannot be opened for the required write-lock probe");
    lock_probe
        .busy_timeout(std::time::Duration::ZERO)
        .expect("write-lock probe timeout could not be configured");
    lock_probe
        .execute_batch("BEGIN IMMEDIATE; ROLLBACK;")
        .expect("production database is busy; refusing cleanup");
    drop(lock_probe);

    let database = Database::initialize(production_database.clone())
        .expect("production database cannot be initialized safely");
    let before = database
        .integrity_report()
        .expect("pre-cleanup integrity report failed");
    assert!(before.is_healthy(), "pre-cleanup database is unhealthy");
    let before_counts =
        data_counts(&production_database, &before).expect("pre-cleanup counts failed");
    write_snapshot(&mut report, "before", &before, &before_counts)
        .expect("pre-cleanup report could not be persisted");

    let first = database
        .cleanup_legacy_data()
        .expect("first live cleanup failed");
    writeln!(report, "first_cleanup={first:?}").unwrap();
    report.sync_all().unwrap();
    let after_first = database
        .integrity_report()
        .expect("post-cleanup integrity report failed");
    assert!(
        after_first.is_healthy(),
        "post-cleanup database is unhealthy"
    );
    let after_first_counts =
        data_counts(&production_database, &after_first).expect("post-cleanup counts failed");
    write_snapshot(
        &mut report,
        "after_first",
        &after_first,
        &after_first_counts,
    )
    .expect("post-cleanup report could not be persisted");

    let second = database
        .cleanup_legacy_data()
        .expect("second live cleanup failed");
    assert_eq!(
        second.merged_battles, 0,
        "second cleanup was not idempotent"
    );
    assert_eq!(
        second.deleted_empty_sessions, 0,
        "second cleanup removed more empty sessions"
    );
    writeln!(report, "second_cleanup={second:?}").unwrap();
    let after_second = database
        .integrity_report()
        .expect("final integrity report failed");
    assert!(after_second.is_healthy(), "final database is unhealthy");
    assert!(
        after_second.foreign_key_check.is_empty(),
        "final foreign key check failed"
    );
    let after_second_counts =
        data_counts(&production_database, &after_second).expect("final counts failed");
    write_snapshot(
        &mut report,
        "after_second",
        &after_second,
        &after_second_counts,
    )
    .expect("final report could not be persisted");
    let hash_after = sha256(&production_database).expect("final database hash failed");
    writeln!(report, "sha256_after={hash_after}").unwrap();
    report.sync_all().unwrap();
}
