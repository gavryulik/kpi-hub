use crate::{
    commands::{assignments, subjects},
    db::{now_iso, Db},
    error::{AppError, AppResult},
    models::{DeadlineItem, ManualDeadline, ManualDeadlineInput},
    overview,
};
use rusqlite::{params, Connection, Row};
use tauri::State;

const DONE_STATUSES: &str = "('done','submitted')";

fn manual_from_row(r: &Row) -> rusqlite::Result<ManualDeadline> {
    Ok(ManualDeadline {
        id: r.get(0)?,
        subject_id: r.get(1)?,
        title: r.get(2)?,
        due_at: r.get(3)?,
        done: r.get::<_, i64>(4)? != 0,
        created_at: r.get(5)?,
    })
}

pub fn list_manual_db(c: &Connection) -> AppResult<Vec<ManualDeadline>> {
    let mut st = c.prepare("SELECT id, subject_id, title, due_at, done, created_at FROM deadlines ORDER BY due_at, id")?;
    let rows = st.query_map([], manual_from_row)?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn get_manual(c: &Connection, id: i64) -> AppResult<ManualDeadline> {
    c.query_row(
        "SELECT id, subject_id, title, due_at, done, created_at FROM deadlines WHERE id = ?1",
        [id],
        manual_from_row,
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => AppError::NotFound,
        e => e.into(),
    })
}

fn validate(i: &ManualDeadlineInput) -> AppResult<()> {
    if i.title.trim().is_empty() {
        return Err(AppError::Invalid("deadline title is empty".into()));
    }
    chrono::DateTime::parse_from_rfc3339(&i.due_at)
        .map_err(|_| AppError::Invalid(format!("bad date {}", i.due_at)))?;
    Ok(())
}

pub fn create_manual_db(c: &Connection, i: &ManualDeadlineInput) -> AppResult<ManualDeadline> {
    if let Some(s) = i.subject_id {
        crate::archive::ensure_active(c, s)?;
    }
    validate(i)?;
    c.execute(
        "INSERT INTO deadlines (subject_id, title, due_at, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![i.subject_id, i.title.trim(), i.due_at, now_iso()],
    )?;
    get_manual(c, c.last_insert_rowid())
}

pub fn update_manual_db(c: &Connection, id: i64, i: &ManualDeadlineInput) -> AppResult<ManualDeadline> {
    crate::archive::ensure_active_of(c, "deadlines", id)?;
    if let Some(s) = i.subject_id {
        crate::archive::ensure_active(c, s)?;
    }
    validate(i)?;
    let n = c.execute(
        "UPDATE deadlines SET subject_id=?1, title=?2, due_at=?3 WHERE id=?4",
        params![i.subject_id, i.title.trim(), i.due_at, id],
    )?;
    if n == 0 {
        return Err(AppError::NotFound);
    }
    get_manual(c, id)
}

pub fn set_manual_done_db(c: &Connection, id: i64, done: bool) -> AppResult<ManualDeadline> {
    crate::archive::ensure_active_of(c, "deadlines", id)?;
    if c.execute("UPDATE deadlines SET done=?1 WHERE id=?2", params![done as i64, id])? == 0 {
        return Err(AppError::NotFound);
    }
    get_manual(c, id)
}

pub fn delete_manual_db(c: &Connection, id: i64) -> AppResult<()> {
    crate::archive::ensure_active_of(c, "deadlines", id)?;
    if c.execute("DELETE FROM deadlines WHERE id = ?1", [id])? == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

/// Assignments with a deadline + manual deadlines, sorted by due date. Without `subject_id`,
/// those of subjects in «Архів» are left out (Today, Tasks, reminders).
pub fn list_db(c: &Connection, subject_id: Option<i64>, include_done: bool) -> AppResult<Vec<DeadlineItem>> {
    let sql = format!(
        "SELECT * FROM (
           SELECT 'assignment' AS source, id, subject_id, title, kind, number,
                  deadline_at AS due_at, (status IN {DONE_STATUSES}) AS done
           FROM assignments WHERE deadline_at IS NOT NULL
           UNION ALL
           SELECT 'manual', id, subject_id, title, NULL, NULL, due_at, done FROM deadlines
         )
         WHERE (?1 IS NULL OR subject_id = ?1) AND (?2 OR done = 0)
           AND (?1 IS NOT NULL OR subject_id IS NULL
                OR subject_id NOT IN (SELECT id FROM subjects WHERE archived_term IS NOT NULL))
         ORDER BY due_at, id"
    );
    let mut st = c.prepare(&sql)?;
    let rows = st
        .query_map(params![subject_id, include_done], |r| {
            Ok(DeadlineItem {
                source: r.get(0)?,
                id: r.get(1)?,
                subject_id: r.get(2)?,
                title: r.get(3)?,
                kind: r.get(4)?,
                number: r.get(5)?,
                due_at: r.get(6)?,
                done: r.get::<_, i64>(7)? != 0,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

#[tauri::command]
pub fn list_deadlines(db: State<Db>, subject_id: Option<i64>, include_done: bool) -> AppResult<Vec<DeadlineItem>> {
    db.with(|c| list_db(c, subject_id, include_done))
}
/// «Завдання»: works and manual deadlines for the page.
#[tauri::command]
pub fn list_tasks(db: State<Db>, filter: overview::Filter) -> AppResult<overview::Overview> {
    db.with(|c| tasks_db(c, filter, crate::clock::now()))
}

/// «Завдання» without subjects in «Архів».
pub fn tasks_db(c: &Connection, filter: overview::Filter, now: chrono::DateTime<chrono::Utc>) -> AppResult<overview::Overview> {
    {
        let archived = crate::archive::archived_ids(c)?;
        let gone = |id: Option<i64>| id.is_some_and(|id| archived.contains(&id));
        Ok(overview::build(
            &subjects::list_active_db(c)?,
            assignments::list_db(c, None)?.into_iter().filter(|w| !gone(Some(w.subject_id))).collect(),
            list_manual_db(c)?.into_iter().filter(|d| !gone(d.subject_id)).collect(),
            filter,
            now,
        ))
    }
}
#[tauri::command]
pub fn create_deadline(db: State<Db>, input: ManualDeadlineInput) -> AppResult<ManualDeadline> {
    db.with(|c| create_manual_db(c, &input))
}
#[tauri::command]
pub fn update_deadline(db: State<Db>, id: i64, input: ManualDeadlineInput) -> AppResult<ManualDeadline> {
    db.with(|c| update_manual_db(c, id, &input))
}
#[tauri::command]
pub fn set_deadline_done(db: State<Db>, id: i64, done: bool) -> AppResult<ManualDeadline> {
    db.with(|c| set_manual_done_db(c, id, done))
}
#[tauri::command]
pub fn delete_deadline(db: State<Db>, id: i64) -> AppResult<()> {
    db.with(|c| delete_manual_db(c, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_conn;

    fn manual(subject_id: Option<i64>, title: &str, due: &str) -> ManualDeadlineInput {
        ManualDeadlineInput { subject_id, title: title.into(), due_at: due.into() }
    }

    #[test]
    fn union_sorted_filtered_and_done_closes() {
        let c = test_conn();
        let s1 = subjects::create_db(&c, &subjects::sample("A")).unwrap();
        let s2 = subjects::create_db(&c, &subjects::sample("B")).unwrap();
        let a = assignments::create_db(&c, &assignments::sample(s1.id, Some("2026-12-10T10:00:00Z"))).unwrap();
        assignments::create_db(&c, &assignments::sample(s1.id, None)).unwrap(); // no deadline: excluded
        let m1 = create_manual_db(&c, &manual(Some(s2.id), "Квиз", "2026-12-08T09:00:00Z")).unwrap();
        create_manual_db(&c, &manual(None, "Без предмета", "2026-12-12T09:00:00Z")).unwrap();

        let all = list_db(&c, None, false).unwrap();
        assert_eq!(all.iter().map(|d| d.source.as_str()).collect::<Vec<_>>(), ["manual", "assignment", "manual"]);

        assert_eq!(list_db(&c, Some(s1.id), false).unwrap().len(), 1);

        // marking assignment done closes its deadline; manual done likewise
        assignments::set_status_db(&c, a.id, "submitted").unwrap();
        set_manual_done_db(&c, m1.id, true).unwrap();
        assert_eq!(list_db(&c, None, false).unwrap().len(), 1);
        assert_eq!(list_db(&c, None, true).unwrap().len(), 3);
    }

    #[test]
    fn validation_and_subject_delete_keeps_manual() {
        let c = test_conn();
        assert!(create_manual_db(&c, &manual(None, " ", "2026-12-08T09:00:00Z")).is_err());
        assert!(create_manual_db(&c, &manual(None, "x", "garbage")).is_err());

        let s = subjects::create_db(&c, &subjects::sample("A")).unwrap();
        let m = create_manual_db(&c, &manual(Some(s.id), "x", "2026-12-08T09:00:00Z")).unwrap();
        subjects::delete_db(&c, s.id).unwrap();
        assert_eq!(get_manual(&c, m.id).unwrap().subject_id, None);
    }
}
