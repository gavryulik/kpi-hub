use crate::{db::{now_iso, Db}, error::{AppError, AppResult}, models::{Subject, SubjectInput}};
use rusqlite::{params, types::Type, Connection, Row};
use tauri::State;

fn json_col<T: serde::de::DeserializeOwned>(row: &Row, idx: usize) -> rusqlite::Result<T> {
    let s: String = row.get(idx)?;
    serde_json::from_str(&s)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(idx, Type::Text, Box::new(e)))
}

fn from_row(row: &Row) -> rusqlite::Result<Subject> {
    let grading: Option<String> = row.get(6)?;
    Ok(Subject {
        id: row.get(0)?,
        name: row.get(1)?,
        short_name: row.get(2)?,
        teachers: json_col(row, 3)?,
        color: row.get(4)?,
        links: json_col(row, 5)?,
        grading: grading
            .map(|s| serde_json::from_str(&s))
            .transpose()
            .map_err(|e| rusqlite::Error::FromSqlConversionFailure(6, Type::Text, Box::new(e)))?,
        created_at: row.get(7)?,
        teacher_roles: json_col(row, 8)?,
        archived_term: row.get(9)?,
    })
}

const COLS: &str = "id, name, short_name, teachers, color, links, grading, created_at, teacher_roles, archived_term";

fn validate(i: &SubjectInput) -> AppResult<()> {
    if i.name.trim().is_empty() {
        return Err(AppError::Invalid("subject name is empty".into()));
    }
    Ok(())
}

fn clean(s: &Option<String>) -> Option<String> {
    s.as_ref().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

pub fn list_db(c: &Connection) -> AppResult<Vec<Subject>> {
    let mut st = c.prepare(&format!("SELECT {COLS} FROM subjects ORDER BY name COLLATE NOCASE"))?;
    let rows = st.query_map([], from_row)?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Subjects not in «Архів».
pub fn list_active_db(c: &Connection) -> AppResult<Vec<Subject>> {
    Ok(list_db(c)?.into_iter().filter(|s| s.archived_term.is_none()).collect())
}

pub fn get_db(c: &Connection, id: i64) -> AppResult<Subject> {
    c.query_row(&format!("SELECT {COLS} FROM subjects WHERE id = ?1"), [id], from_row)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => AppError::NotFound,
            e => e.into(),
        })
}

pub fn create_db(c: &Connection, i: &SubjectInput) -> AppResult<Subject> {
    validate(i)?;
    c.execute(
        "INSERT INTO subjects (name, short_name, teachers, color, links, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            i.name.trim(),
            clean(&i.short_name),
            serde_json::to_string(&i.teachers)?,
            i.color,
            serde_json::to_string(&i.links)?,
            now_iso()
        ],
    )?;
    get_db(c, c.last_insert_rowid())
}

pub fn update_db(c: &Connection, id: i64, i: &SubjectInput) -> AppResult<Subject> {
    crate::archive::ensure_active(c, id)?;
    validate(i)?;
    let current = get_db(c, id)?;
    // Roles stay only for teachers that are still in the list.
    let roles: std::collections::BTreeMap<_, _> =
        current.teacher_roles.into_iter().filter(|(name, _)| i.teachers.contains(name)).collect();
    c.execute(
        "UPDATE subjects SET name=?1, short_name=?2, teachers=?3, color=?4, links=?5, teacher_roles=?6 WHERE id=?7",
        params![
            i.name.trim(),
            clean(&i.short_name),
            serde_json::to_string(&i.teachers)?,
            i.color,
            serde_json::to_string(&i.links)?,
            serde_json::to_string(&roles)?,
            id
        ],
    )?;
    get_db(c, id)
}

/// Replaces the teacher list and roles together (used by the schedule import).
pub fn set_teachers(
    c: &Connection,
    id: i64,
    teachers: &[String],
    roles: &std::collections::BTreeMap<String, Vec<String>>,
) -> AppResult<()> {
    let n = c.execute(
        "UPDATE subjects SET teachers=?1, teacher_roles=?2 WHERE id=?3",
        params![serde_json::to_string(teachers)?, serde_json::to_string(roles)?, id],
    )?;
    if n == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

/// Deleting a subject also makes its schedule disciplines "ignored", so the automatic
/// import does not bring the subject back on the next refresh.
pub fn delete_db(c: &Connection, id: i64) -> AppResult<()> {
    crate::archive::ensure_active(c, id)?;
    let tx = c.unchecked_transaction()?;
    tx.execute(
        "INSERT OR IGNORE INTO ignored_disciplines (discipline)
         SELECT discipline FROM discipline_subjects WHERE subject_id = ?1",
        [id],
    )?;
    // a combined grading can not live with one part
    tx.execute(
        "DELETE FROM grading_groups WHERE id IN (SELECT group_id FROM grading_group_members WHERE subject_id = ?1)",
        [id],
    )?;
    if tx.execute("DELETE FROM subjects WHERE id = ?1", [id])? == 0 {
        return Err(AppError::NotFound);
    }
    tx.commit()?;
    Ok(())
}

#[tauri::command]
pub fn list_subjects(db: State<Db>) -> AppResult<Vec<Subject>> {
    db.with(list_db)
}
#[tauri::command]
pub fn get_subject(db: State<Db>, id: i64) -> AppResult<Subject> {
    db.with(|c| get_db(c, id))
}
#[tauri::command]
pub fn create_subject(db: State<Db>, input: SubjectInput) -> AppResult<Subject> {
    db.with(|c| create_db(c, &input))
}
#[tauri::command]
pub fn update_subject(db: State<Db>, id: i64, input: SubjectInput) -> AppResult<Subject> {
    db.with(|c| update_db(c, id, &input))
}
/// Deletes the subject (its material records go with it, by cascade) and then the folder with the
/// copies of its material files.
#[tauri::command]
pub fn delete_subject(app: tauri::AppHandle, db: State<Db>, id: i64) -> AppResult<()> {
    db.with(|c| delete_db(c, id))?;
    match super::materials::root(&app) {
        Ok(root) => {
            if let Err(e) = crate::materials::storage::remove_subject_dir(&root, id) {
                log::error!("could not remove the materials folder of subject {id}: {e}");
            }
        }
        Err(e) => log::error!("materials root unavailable: {e}"),
    }
    Ok(())
}

#[cfg(test)]
pub fn sample(name: &str) -> SubjectInput {
    SubjectInput { name: name.into(), short_name: None, teachers: vec![], color: "#111111".into(), links: vec![] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db::test_conn, models::Link};

    #[test]
    fn create_update_delete() {
        let c = test_conn();
        let mut input = sample("  Алгоритми  ");
        input.short_name = Some("АСД".into());
        input.links = vec![Link { label: "Classroom".into(), url: "https://example.com".into() }];
        let s = create_db(&c, &input).unwrap();
        assert_eq!(s.name, "Алгоритми");
        assert_eq!(s.links.len(), 1);

        input.name = "Алгоритми і структури".into();
        assert_eq!(update_db(&c, s.id, &input).unwrap().name, "Алгоритми і структури");
        assert_eq!(list_db(&c).unwrap().len(), 1);

        delete_db(&c, s.id).unwrap();
        assert!(matches!(get_db(&c, s.id), Err(AppError::NotFound)));
        assert!(matches!(delete_db(&c, s.id), Err(AppError::NotFound)));
    }

    #[test]
    fn empty_name_rejected() {
        assert!(matches!(create_db(&test_conn(), &sample("   ")), Err(AppError::Invalid(_))));
    }
}
