use crate::error::AppResult;
use rusqlite::Connection;

/// Append-only list: index + 1 == schema version (stored in PRAGMA user_version).
const MIGRATIONS: &[&str] = &[
    include_str!("../../migrations/0001_init.sql"),
    include_str!("../../migrations/0002_schedule.sql"),
    include_str!("../../migrations/0003_auto_subjects.sql"),
    include_str!("../../migrations/0004_grading.sql"),
    include_str!("../../migrations/0005_rso_detached.sql"),
    include_str!("../../migrations/0006_materials.sql"),
    include_str!("../../migrations/0007_material_hash.sql"),
    include_str!("../../migrations/0008_exams.sql"),
    include_str!("../../migrations/0009_exams_consultation.sql"),
    include_str!("../../migrations/0010_practical_kind.sql"),
    include_str!("../../migrations/0011_grading_groups.sql"),
    include_str!("../../migrations/0012_forward_statuses.sql"),
    include_str!("../../migrations/0013_discipline_choices.sql"),
    include_str!("../../migrations/0014_bonus_mode.sql"),
    include_str!("../../migrations/0015_bonus_kind.sql"),
    include_str!("../../migrations/0016_exam_kind.sql"),
    include_str!("../../migrations/0017_clear_item_titles.sql"),
    include_str!("../../migrations/0018_subject_origin.sql"),
    include_str!("../../migrations/0019_terms.sql"),
];

/// The newest schema version this build knows.
pub fn latest() -> i64 {
    MIGRATIONS.len() as i64
}

pub fn run(conn: &Connection) -> AppResult<()> {
    run_up_to(conn, MIGRATIONS.len())
}

/// Applies the pending migrations up to schema version `version` (tests stop short of the last one).
pub(crate) fn run_up_to(conn: &Connection, version: usize) -> AppResult<()> {
    let current: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().take(version).skip(current as usize) {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
        log::info!("applied migration {}", i + 1);
    }
    Ok(())
}
