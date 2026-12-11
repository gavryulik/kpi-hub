//! Changing the group in the profile: the new group's schedule replaces the old one, and the subjects
//! the import made for the old group can go with it.
//!
//! A subject goes only when it was made by the import (`subjects.origin = 'schedule'`, migration 0018)
//! and none of the new group's disciplines is it (the same matching as the import: `import::find_match`,
//! or a discipline already bound to it). A subject the user made is never deleted. Everything is one
//! transaction; a full backup is made before it, and nothing is deleted if the backup fails.

use super::{groups::normalize, import, parse, store};
use crate::{
    commands::{settings, subjects},
    db::atomically,
    error::{AppError, AppResult},
    models::{Profile, Subject},
};
use chrono::NaiveDate;
use rusqlite::{params_from_iter, Connection};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    /// Subjects of the old schedule without a counterpart in the new one: offered for deletion.
    pub subjects: usize,
    pub works: usize,
    pub materials: usize,
    /// Their names, for the confirmation.
    pub names: Vec<String>,
    /// Subjects of the old schedule that are in the new one too: kept with everything.
    pub kept: usize,
    /// Subjects the user made: never deleted.
    pub manual: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub group_id: i64,
    pub group_name: String,
    pub raw: String,
    pub current_week: Option<u8>,
    /// «Змінити групу й видалити старі предмети».
    pub remove_old: bool,
    pub profile: Profile,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Applied {
    pub import: Option<import::ImportReport>,
    /// Deleted subjects: their material folders are removed after the commit.
    pub removed: Vec<i64>,
}

fn disciplines(raw: &str) -> AppResult<BTreeSet<String>> {
    Ok(parse::parse_lessons(raw)?.into_iter().map(|l| l.name).collect())
}

/// Import-made subjects split into (to delete, kept).
fn split(c: &Connection, new: &BTreeSet<String>) -> AppResult<(Vec<Subject>, usize)> {
    let mut st = c.prepare("SELECT id FROM subjects WHERE origin = 'schedule' AND archived_term IS NULL")?;
    let ids: BTreeSet<i64> = st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let mut bound = c.prepare("SELECT discipline FROM discipline_subjects WHERE subject_id = ?1")?;
    let (mut gone, mut kept) = (vec![], 0);
    for s in subjects::list_db(c)?.into_iter().filter(|s| ids.contains(&s.id)) {
        let own: Vec<String> = bound.query_map([s.id], |r| r.get::<_, String>(0))?.collect::<Result<_, _>>()?;
        let one = std::slice::from_ref(&s);
        let has_twin = new
            .iter()
            .any(|d| import::find_match(one, d).is_some() || own.iter().any(|b| normalize(b) == normalize(d)));
        if has_twin {
            kept += 1;
        } else {
            gone.push(s);
        }
    }
    Ok((gone, kept))
}

fn count_in(c: &Connection, table: &str, ids: &[i64]) -> AppResult<usize> {
    if ids.is_empty() {
        return Ok(0);
    }
    let marks = vec!["?"; ids.len()].join(",");
    let n: i64 = c.query_row(&format!("SELECT COUNT(*) FROM {table} WHERE subject_id IN ({marks})"), params_from_iter(ids), |r| r.get(0))?;
    Ok(n as usize)
}

/// What a change to the group with this schedule would delete.
pub fn preview(c: &Connection, raw: &str) -> AppResult<Preview> {
    let (gone, kept) = split(c, &disciplines(raw)?)?;
    let ids: Vec<i64> = gone.iter().map(|s| s.id).collect();
    Ok(Preview {
        subjects: gone.len(),
        works: count_in(c, "assignments", &ids)?,
        materials: count_in(c, "materials", &ids)?,
        names: gone.iter().map(|s| s.short_name.clone().filter(|x| !x.is_empty()).unwrap_or_else(|| s.name.clone())).collect(),
        kept,
        manual: c.query_row("SELECT COUNT(*) FROM subjects WHERE origin = 'manual'", [], |r| r.get::<_, i64>(0))? as usize,
    })
}

/// Deletes one subject with everything of it: works (their deadlines and points), РСО, materials
/// (records; the files go after the commit), a combined grading it was in, and its own classes.
fn delete_subject(c: &Connection, id: i64) -> AppResult<()> {
    c.execute(
        "DELETE FROM lessons WHERE source = 'manual'
           AND name IN (SELECT discipline FROM discipline_subjects WHERE subject_id = ?1)",
        [id],
    )?;
    c.execute("DELETE FROM grading_groups WHERE id IN (SELECT group_id FROM grading_group_members WHERE subject_id = ?1)", [id])?;
    c.execute("DELETE FROM subjects WHERE id = ?1", [id])?; // assignments, materials, bindings: by cascade
    Ok(())
}

/// Changes the group. `backup` runs first, outside the transaction, and only when something is
/// to be deleted; if it fails, nothing changes.
pub fn change(c: &Connection, ch: &Change, today: NaiveDate, backup: impl FnOnce(&Connection) -> AppResult<()>) -> AppResult<Applied> {
    let new = disciplines(&ch.raw)?;
    let gone: Vec<i64> = if ch.remove_old { split(c, &new)?.0.iter().map(|s| s.id).collect() } else { vec![] };
    if !gone.is_empty() {
        backup(c).map_err(|e| {
            log::error!("backup before a group change: {e}");
            AppError::Rejected("Не вдалося створити резервну копію, тож групу не змінено й нічого не видалено. Перевірте вільне місце на диску.".into())
        })?;
    }
    atomically(c, || {
        for id in &gone {
            delete_subject(c, *id)?;
        }
        // the old group's decisions: which disciplines are mine, which subjects not to bring back
        c.execute("DELETE FROM discipline_choices", [])?;
        c.execute("DELETE FROM ignored_disciplines", [])?;
        // the old session: the new group's one is downloaded right after
        c.execute("DELETE FROM exams", [])?;
        c.execute("DELETE FROM settings WHERE key = 'exams_meta'", [])?;
        let import = store::save_and_import(c, ch.group_id, &ch.group_name, &ch.raw, ch.current_week, today, false)?;
        settings::set_profile_db(c, &Profile { group: ch.group_name.clone(), group_id: Some(ch.group_id), ..ch.profile.clone() })?;
        Ok(Applied { import, removed: gone.clone() })
    })
}

#[cfg(test)]
mod tests;
