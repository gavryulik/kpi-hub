//! «Архів»: subjects of past semesters. An archived subject keeps everything (works, points, rules,
//! materials) and only leaves the everyday screens: the sidebar, «Сьогодні», «Завдання», «Рейтинг»,
//! reminders, the calendar export and past entries of the session. Search still finds it.
//! A combined grading goes to the archive and comes back as a whole.

use crate::{
    commands::subjects,
    db::atomically,
    error::{AppError, AppResult},
    terms::{self, Key, Term},
};
use rusqlite::Connection;
use std::collections::HashSet;

/// The subjects with their partners in a combined grading, each once, in the given order.
fn with_partners(c: &Connection, ids: &[i64]) -> AppResult<Vec<i64>> {
    let mut out: Vec<i64> = vec![];
    let mut st = c.prepare(
        "SELECT m2.subject_id FROM grading_group_members m1
         JOIN grading_group_members m2 ON m2.group_id = m1.group_id
         WHERE m1.subject_id = ?1 ORDER BY m2.subject_id",
    )?;
    for &id in ids {
        let partners = st.query_map([id], |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()?;
        for x in std::iter::once(id).chain(partners) {
            if !out.contains(&x) {
                out.push(x);
            }
        }
    }
    Ok(out)
}

/// Moves the subjects (and their pairs) to the archive under `term`. Returns the ids moved.
pub fn archive(c: &Connection, ids: &[i64], term: Key) -> AppResult<Vec<i64>> {
    atomically(c, || {
        let all = with_partners(c, ids)?;
        if all.is_empty() {
            return Err(AppError::Rejected("Оберіть хоча б один предмет.".into()));
        }
        let term_id = terms::ensure(c, term)?;
        for &id in &all {
            subjects::get_db(c, id)?;
            c.execute("UPDATE subjects SET archived_term = ?1 WHERE id = ?2", [term_id, id])?;
        }
        Ok(all)
    })
}

/// Brings a subject (and its pair) back. Returns the ids restored.
pub fn restore(c: &Connection, id: i64) -> AppResult<Vec<i64>> {
    atomically(c, || {
        subjects::get_db(c, id)?;
        let all = with_partners(c, &[id])?;
        for &x in &all {
            c.execute("UPDATE subjects SET archived_term = NULL WHERE id = ?1", [x])?;
        }
        Ok(all)
    })
}

pub fn archived_ids(c: &Connection) -> AppResult<HashSet<i64>> {
    let mut st = c.prepare("SELECT id FROM subjects WHERE archived_term IS NOT NULL")?;
    let rows = st.query_map([], |r| r.get(0))?.collect::<Result<HashSet<i64>, _>>()?;
    Ok(rows)
}

/// Terms that have archived subjects, the newest first.
pub fn terms(c: &Connection) -> AppResult<Vec<Term>> {
    let mut st = c.prepare(
        "SELECT id, year, half FROM terms WHERE id IN (SELECT archived_term FROM subjects)
         ORDER BY year DESC, half DESC",
    )?;
    let rows = st
        .query_map([], |r| Ok(Term::new(Some(r.get(0)?), Key { year: r.get(1)?, half: r.get(2)? })))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

#[cfg(test)]
mod tests;

/// An archived subject is only for reading: every change of it (the subject, its rules, works,
/// points, statuses, materials, deadlines) is refused with this explanation. Reading, «Поділитися
/// РСО», «Повернути з архіву» and backups are untouched. An unknown subject passes: the change
/// itself then says «не знайдено».
pub fn ensure_active(c: &Connection, subject_id: i64) -> AppResult<()> {
    use rusqlite::OptionalExtension;
    let row: Option<(String, Option<i64>)> = c
        .query_row("SELECT name, archived_term FROM subjects WHERE id = ?1", [subject_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    match row {
        Some((name, Some(_))) => Err(AppError::Rejected(format!(
            "«{name}» в архіві: його можна лише переглядати. Щоб змінити, спершу поверніть предмет з архіву."
        ))),
        _ => Ok(()),
    }
}

/// `ensure_active` for the subject of a work, a material or a manual deadline (`table` is one of
/// those three, never user input).
pub fn ensure_active_of(c: &Connection, table: &str, id: i64) -> AppResult<()> {
    use rusqlite::OptionalExtension;
    debug_assert!(["assignments", "materials", "deadlines"].contains(&table));
    let subject: Option<Option<i64>> =
        c.query_row(&format!("SELECT subject_id FROM {table} WHERE id = ?1"), [id], |r| r.get(0)).optional()?;
    match subject.flatten() {
        Some(s) => ensure_active(c, s),
        None => Ok(()),
    }
}
