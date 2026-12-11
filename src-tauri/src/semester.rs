//! The move to a new semester: noticed when a refreshed schedule of the same group has a clearly
//! different set of disciplines, or started by hand («Почати новий семестр» in «Налаштування»).
//! Nothing happens by itself: the user confirms which subjects go to «Архів».
//!
//! - **Noticing** (`noticed`, called by `store::save_schedule`): only a refresh of the same group
//!   (a group change has its own window), with lessons both before and after. «Clearly different»:
//!   at least 2 disciplines gone and 2 new, or at least a third of them gone and some new.
//!   The mark (setting `semester_change`) stays until the user decides; later refreshes keep it.
//! - **The proposal** sorts the active subjects: «gone» (bound to disciplines of which none is in the
//!   schedule now), «continuing» (at least one is), «other» (not bound to the schedule: own subjects,
//!   offered only in the manual window). A yearly subject is never «gone».
//! - **The window by itself** waits for the end of the session: while any entry of it is still
//!   ahead, the points may still be needed. The manual window only warns.

use crate::{
    archive,
    commands::settings,
    db::atomically,
    error::{AppError, AppResult},
    schedule::exams,
    terms::{self, Key, Term},
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

const CHANGE_KEY: &str = "semester_change";

/// What a refresh noticed: the term the new schedule belongs to, the disciplines it lost and the
/// ones it brought (subjects of only those are the new semester's own, not «continuing»).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Noticed {
    pub term: Option<Key>,
    pub vanished: Vec<String>,
    #[serde(default)]
    pub came: Vec<String>,
}

fn noticed_mark(c: &Connection) -> AppResult<Option<Noticed>> {
    let n: Option<Noticed> = settings::get(c, CHANGE_KEY)?;
    Ok(n.filter(|n| n.term.is_some()))
}

fn clear_mark(c: &Connection) -> AppResult<()> {
    settings::set(c, CHANGE_KEY, &None::<Noticed>)
}

/// Is the change between two sets of shown disciplines a new semester?
pub fn clearly_different(old: &BTreeSet<String>, new: &BTreeSet<String>) -> bool {
    if old.is_empty() || new.is_empty() {
        return false;
    }
    let gone = old.difference(new).count();
    let came = new.difference(old).count();
    (gone >= 2 && came >= 2) || (gone >= 1 && came >= 1 && gone * 3 >= old.len())
}

/// Called by a refresh of the same group: remembers a clearly different schedule.
pub fn notice(c: &Connection, old: &BTreeSet<String>, new: &BTreeSet<String>, term: Key) -> AppResult<()> {
    if !clearly_different(old, new) {
        return Ok(());
    }
    log::info!("a new semester noticed: {} disciplines gone", old.difference(new).count());
    let vanished = old.difference(new).cloned().collect();
    let came = new.difference(old).cloned().collect();
    settings::set(c, CHANGE_KEY, &Some(Noticed { term: Some(term), vanished, came }))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: i64,
    pub name: String,
    pub works: usize,
    pub has_rso: bool,
    /// «Річний предмет»: never offered for the archive.
    pub yearly: bool,
    /// In a combined grading: it continues as it is (no «Почати з чистого аркуша»).
    pub combined: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    /// Opened by itself after a schedule refresh (false: «Почати новий семестр»).
    pub auto: bool,
    /// The semester that ends: archived subjects get its label.
    pub closing: Term,
    /// What the user can pick instead (manual window).
    pub options: Vec<Term>,
    pub gone: Vec<Row>,
    pub continuing: Vec<Row>,
    pub other: Vec<Row>,
    /// An entry of the session is still ahead.
    pub session_ongoing: bool,
    /// The last of those entries.
    pub last_exam: Option<String>,
}

/// The semester the active subjects belong to, before a transition: the one the noticed schedule
/// follows, else the one set by the last transition, else today's. Early in a semester (February -
/// March, August - September) today's term has most likely not been closed yet: the one before it is.
fn closing(c: &Connection, today: NaiveDate) -> AppResult<Key> {
    if let Some(n) = noticed_mark(c)? {
        return Ok(n.term.expect("checked").previous());
    }
    let set: Option<Key> = settings::get(c, "current_term")?;
    if let Some(k) = set.filter(|k| k.valid()) {
        return Ok(k);
    }
    let k = Key::of_date(today);
    Ok(if matches!(today.month(), 2 | 3 | 8 | 9) { k.previous() } else { k })
}

pub(crate) fn shown_disciplines(c: &Connection) -> AppResult<BTreeSet<String>> {
    let mut st = c.prepare(
        "SELECT DISTINCT name FROM lessons
         WHERE source = 'kpi' AND name NOT IN (SELECT discipline FROM discipline_choices WHERE hidden = 1)",
    )?;
    let rows = st.query_map([], |r| r.get(0))?.collect::<Result<BTreeSet<String>, _>>()?;
    Ok(rows)
}

pub fn is_yearly(grading: Option<&serde_json::Value>) -> bool {
    grading.and_then(|g| g.get("yearly")).and_then(serde_json::Value::as_bool).unwrap_or(false)
}

fn session(c: &Connection, now: DateTime<Utc>) -> AppResult<(bool, Option<String>)> {
    let ahead: Vec<String> = exams::view(c, now)?.exams.into_iter().filter(|e| e.upcoming).filter_map(|e| e.starts_at).collect();
    Ok((!ahead.is_empty(), ahead.into_iter().max()))
}

/// The window's contents; `None` when the window should not open by itself.
pub fn proposal(c: &Connection, auto: bool, now: DateTime<Utc>) -> AppResult<Option<Proposal>> {
    let today = crate::schedule::occurrences::kyiv_today(now);
    let mark = noticed_mark(c)?;
    if auto && mark.is_none() {
        return Ok(None);
    }
    // disciplines the new schedule brought: their subjects were made by that refresh
    let came: BTreeSet<String> = mark.map(|m| m.came.into_iter().collect()).unwrap_or_default();
    let (session_ongoing, last_exam) = session(c, now)?;
    if auto && session_ongoing {
        return Ok(None);
    }
    let shown = shown_disciplines(c)?;
    let mut bound: HashMap<i64, Vec<String>> = HashMap::new();
    {
        let mut st = c.prepare("SELECT subject_id, discipline FROM discipline_subjects")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (id, d) = r?;
            bound.entry(id).or_default().push(d);
        }
    }
    let mut works: HashMap<i64, usize> = HashMap::new();
    {
        let mut st = c.prepare("SELECT subject_id, COUNT(*) FROM assignments GROUP BY subject_id")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            let (id, n) = r?;
            works.insert(id, n as usize);
        }
    }
    let (mut gone, mut continuing, mut other) = (vec![], vec![], vec![]);
    for s in crate::commands::subjects::list_active_db(c)? {
        let yearly = is_yearly(s.grading.as_ref());
        let combined = crate::grading::group::of_subject(c, s.id)?.is_some();
        let row = Row { id: s.id, name: s.name, works: works.get(&s.id).copied().unwrap_or(0), has_rso: s.grading.is_some(), yearly, combined };
        match bound.get(&s.id) {
            None => other.push(row),
            Some(ds) if ds.iter().filter(|d| shown.contains(*d)).all(|d| came.contains(d)) && ds.iter().any(|d| shown.contains(d)) => {
                // the new semester's own subject: nothing to close
            }
            Some(ds) if yearly || ds.iter().any(|d| shown.contains(d)) => continuing.push(row),
            Some(_) => gone.push(row),
        }
    }
    if auto && gone.is_empty() {
        return Ok(None);
    }
    let k = closing(c, today)?;
    Ok(Some(Proposal {
        auto,
        closing: Term::new(None, k),
        options: [k.previous(), k, k.next()].into_iter().map(|x| Term::new(None, x)).collect(),
        gone,
        continuing,
        other,
        session_ongoing,
        last_exam,
    }))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Start {
    /// The semester that ends.
    pub closing: Key,
    /// Subjects to «Архів» (their pairs go along).
    pub archive: Vec<i64>,
    /// Continuing subjects that start afresh («Почати з чистого аркуша»).
    #[serde(default)]
    pub fresh: Vec<Fresh>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fresh {
    pub subject_id: i64,
    /// «Скопіювати РСО»: the new subject gets the rules (without points), works made as usual.
    pub copy_rso: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Started {
    pub archived: usize,
    /// Continuing subjects started afresh.
    pub fresh: usize,
    pub term: Option<Term>,
}

/// «Почати з чистого аркуша»: the subject of the closing semester goes to «Архів» with its works,
/// points and materials; a new one of the same name, color and teachers takes its place in the
/// schedule (the disciplines and own classes are bound to it) and, with `copy_rso`, gets the rules
/// without points, its works made as when the rules are set by hand. Returns the new subject's id.
fn start_afresh(c: &Connection, f: &Fresh) -> AppResult<i64> {
    let old = crate::commands::subjects::get_db(c, f.subject_id)?;
    if old.archived_term.is_some() {
        return Err(AppError::Rejected(format!("«{}» уже в архіві.", old.name)));
    }
    if crate::grading::group::of_subject(c, old.id)?.is_some() {
        return Err(AppError::Rejected(format!("«{}» в об'єднаному оцінюванні: його можна лише залишити як є.", old.name)));
    }
    let rules = crate::grading::store::load(c, old.id)?;
    if rules.as_ref().is_some_and(|g| g.yearly) {
        return Err(AppError::Rejected(format!("«{}» - річний предмет: він продовжується як є.", old.name)));
    }
    c.execute(
        "INSERT INTO subjects (name, short_name, teachers, color, links, created_at, teacher_roles, origin)
         SELECT name, short_name, teachers, color, links, ?2, teacher_roles, origin FROM subjects WHERE id = ?1",
        rusqlite::params![old.id, crate::db::now_iso()],
    )?;
    let new = c.last_insert_rowid();
    c.execute("UPDATE discipline_subjects SET subject_id = ?1 WHERE subject_id = ?2", [new, old.id])?;
    if let (true, Some(g)) = (f.copy_rso, rules) {
        let g = crate::grading::Grading { source: crate::grading::Source::Manual, ..g };
        crate::grading::store::save_with(c, new, &g, crate::grading::store::SaveOptions { create_works: true, ..Default::default() })?;
    }
    Ok(new)
}

/// Archives the chosen subjects under the closing semester and makes the next one current.
pub fn start(c: &Connection, s: &Start) -> AppResult<Started> {
    if !s.closing.valid() {
        return Err(AppError::Invalid(format!("bad term {:?}", s.closing)));
    }
    atomically(c, || {
        for f in &s.fresh {
            start_afresh(c, f)?;
        }
        let mut all = s.archive.clone();
        all.extend(s.fresh.iter().map(|f| f.subject_id).filter(|id| !s.archive.contains(id)));
        let archived = if all.is_empty() { vec![] } else { archive::archive(c, &all, s.closing)? };
        let next = s.closing.next();
        let id = terms::set_current(c, next)?;
        clear_mark(c)?;
        Ok(Started { archived: archived.len(), fresh: s.fresh.len(), term: Some(Term::new(Some(id), next)) })
    })
}

/// «Не зараз»: the window does not come back for this change.
pub fn decline(c: &Connection) -> AppResult<()> {
    clear_mark(c)
}

#[cfg(test)]
mod tests;
