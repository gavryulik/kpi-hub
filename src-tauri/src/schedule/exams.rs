//! Session schedule: storage, comparison with the previous answer (змінено / скасовано),
//! subject matching and the view the UI shows. Parsing lives in `exams_parse`.

use super::{
    exams_parse::{parse_exams, split_suffixes, ParsedExam},
    groups::normalize,
    import, occurrences, suggest,
};
use crate::{
    commands::{settings, subjects},
    error::AppResult,
};
use chrono::{DateTime, Duration, Utc};
use chrono_tz::Europe::Kyiv;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
#[cfg(test)]
use serde_json::Value;
use std::collections::HashMap;

const META_KEY: &str = "exams_meta";
/// How long the «змінено» mark stays on an exam.
const CHANGED_DAYS: i64 = 7;
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ExamsState {
    /// Never fetched.
    #[default]
    Never,
    Published,
    /// The API answered, but there is nothing yet («Розклад сесії ще не опубліковано»).
    Empty,
    /// The last attempt failed and there is nothing to show.
    Failed,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ExamsMeta {
    pub group_id: Option<i64>,
    pub state: ExamsState,
    pub fetched_at: Option<String>,
    /// When the session schedule first appeared for this group (the «З'явився розклад сесії» notice is keyed on it).
    pub published_at: Option<String>,
    /// Technical text of the last failed attempt (the user sees a Ukrainian message instead).
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Exam {
    pub id: i64,
    pub source: String,
    pub discipline: String,
    pub short_name: Option<String>,
    /// `exam` | `credit` | `unknown` — unknown unless the name says it unambiguously.
    pub kind: String,
    pub starts_at: Option<String>,
    pub has_time: bool,
    pub date_raw: String,
    pub room: Option<String>,
    pub lecturer: Option<String>,
    /// «(N перескладання)» in the API's name.
    pub retake: bool,
    /// `active` | `cancelled`
    pub status: String,
    pub changed_at: Option<String>,
    /// Changed or cancelled within the last week.
    pub changed: bool,
    pub prev_starts_at: Option<String>,
    pub prev_room: Option<String>,
    pub subject_id: Option<i64>,
    /// Kyiv calendar days until the exam (0 = today, negative = past).
    pub days_left: Option<i64>,
    /// Active and not over yet.
    pub upcoming: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExamsReport {
    pub created: usize,
    pub changed: usize,
    pub cancelled: usize,
    /// The schedule appeared for the first time.
    pub first_publication: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExamsView {
    pub meta: ExamsMeta,
    pub exams: Vec<Exam>,
    /// The nearest upcoming active exam.
    pub next_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<ExamsReport>,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FetchKind {
    Ok,
    NotFound,
    Failed,
}

/// What the WebView got from the API (it cannot be fetched from Rust: the API blocks non-browser clients).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExamsFetch {
    pub group_id: i64,
    pub kind: FetchKind,
    pub http_status: Option<u16>,
    pub body: Option<String>,
    pub error: Option<String>,
}

pub fn meta(c: &Connection) -> AppResult<ExamsMeta> {
    settings::get(c, META_KEY)
}
fn set_meta(c: &Connection, m: &ExamsMeta) -> AppResult<()> {
    settings::set(c, META_KEY, m)
}
// ---------- comparison ----------

struct Row {
    id: i64,
    ext_key: String,
    discipline: String,
    kind: String,
    starts_at: Option<String>,
    room: Option<String>,
    status: String,
}

fn kpi_rows(c: &Connection) -> AppResult<Vec<Row>> {
    let mut st = c.prepare("SELECT id, ext_key, discipline, kind, starts_at, room, status FROM exams WHERE source='kpi' ORDER BY id")?;
    let rows = st
        .query_map([], |r| Ok(Row { id: r.get(0)?, ext_key: r.get(1)?, discipline: r.get(2)?, kind: r.get(3)?, starts_at: r.get(4)?, room: r.get(5)?, status: r.get(6)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn iso(d: DateTime<Utc>) -> String {
    d.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn same_room(a: &Option<String>, b: &Option<String>) -> bool {
    let n = |x: &Option<String>| x.as_deref().map(normalize).unwrap_or_default();
    n(a) == n(b)
}

/// Pairs the new entries with the stored ones: by key first; then entries of the same discipline
/// and kind that are alone on both sides (the API gave no id and the date changed).
fn pair(old: &[Row], new: &[ParsedExam]) -> Vec<(usize, usize)> {
    let mut pairs = vec![];
    let (mut old_used, mut new_used) = (vec![false; old.len()], vec![false; new.len()]);
    let by_key: HashMap<&str, usize> = old.iter().enumerate().map(|(i, r)| (r.ext_key.as_str(), i)).collect();
    for (j, n) in new.iter().enumerate() {
        if let Some(&i) = by_key.get(n.ext_key.as_str()) {
            if !old_used[i] {
                (old_used[i], new_used[j]) = (true, true);
                pairs.push((i, j));
            }
        }
    }
    let group = |used: &[bool], names: Vec<String>| -> HashMap<String, Vec<usize>> {
        let mut m: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, n) in names.into_iter().enumerate() {
            if !used[i] {
                m.entry(n).or_default().push(i);
            }
        }
        m
    };
    let go = group(&old_used, old.iter().map(|r| format!("{}|{}", normalize(&r.discipline), r.kind)).collect());
    let gn = group(&new_used, new.iter().map(|n| format!("{}|{}", normalize(&n.discipline), n.kind.as_str())).collect());
    for (name, os) in &go {
        if let (1, Some(ns)) = (os.len(), gn.get(name)) {
            if ns.len() == 1 {
                pairs.push((os[0], ns[0]));
            }
        }
    }
    pairs
}

/// Stores a non-empty answer: new entries are added, changed ones are marked, missing ones are cancelled.
fn apply(c: &Connection, parsed: &[ParsedExam], now: DateTime<Utc>) -> AppResult<ExamsReport> {
    let now_s = iso(now);
    let tx = c.unchecked_transaction()?;
    let old = kpi_rows(&tx)?;
    let pairs = pair(&old, parsed);
    let mut report = ExamsReport::default();
    let mut seen_new = vec![false; parsed.len()];
    let mut seen_old = vec![false; old.len()];

    for (i, j) in pairs {
        let (o, n) = (&old[i], &parsed[j]);
        (seen_old[i], seen_new[j]) = (true, true);
        let new_start = n.starts_at.map(iso);
        let changed = o.status == "cancelled" || o.starts_at != new_start || !same_room(&o.room, &n.room);
        if changed {
            report.changed += 1;
            tx.execute(
                "UPDATE exams SET ext_key=?1, discipline=?2, short_name=?3, kind=?4, starts_at=?5, has_time=?6, date_raw=?7,
                        room=?8, lecturer=?9, status='active', changed_at=?10, prev_starts_at=?11, prev_room=?12, updated_at=?10
                 WHERE id=?13",
                params![n.ext_key, n.discipline, n.short_name, n.kind.as_str(), new_start, n.has_time, n.date_raw, n.room, n.lecturer, now_s, o.starts_at, o.room, o.id],
            )?;
        } else {
            tx.execute(
                "UPDATE exams SET ext_key=?1, discipline=?2, short_name=?3, kind=?4, has_time=?5, date_raw=?6, lecturer=?7, updated_at=?8 WHERE id=?9",
                params![n.ext_key, n.discipline, n.short_name, n.kind.as_str(), n.has_time, n.date_raw, n.lecturer, now_s, o.id],
            )?;
        }
    }
    for (j, n) in parsed.iter().enumerate().filter(|(j, _)| !seen_new[*j]) {
        let _ = j;
        report.created += 1;
        tx.execute(
            "INSERT INTO exams (source, ext_key, discipline, short_name, kind, starts_at, has_time, date_raw, room, lecturer, first_seen_at, updated_at)
             VALUES ('kpi', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)
             ON CONFLICT(source, ext_key) DO UPDATE SET updated_at = excluded.updated_at",
            params![n.ext_key, n.discipline, n.short_name, n.kind.as_str(), n.starts_at.map(iso), n.has_time, n.date_raw, n.room, n.lecturer, now_s],
        )?;
    }
    for (i, o) in old.iter().enumerate().filter(|(i, _)| !seen_old[*i]) {
        let _ = i;
        if o.status != "cancelled" {
            report.cancelled += 1;
            tx.execute(
                "UPDATE exams SET status='cancelled', changed_at=?1, prev_starts_at=starts_at, prev_room=room, updated_at=?1 WHERE id=?2",
                params![now_s, o.id],
            )?;
        }
    }
    tx.commit()?;
    Ok(report)
}

// ---------- saving what the WebView fetched ----------

/// Handles one fetch result: update the stored exams and the state. A failed or empty answer never
/// wipes stored exams. The log gets one short line (status and number of entries): the answer itself
/// has lecturer ids and is not written anywhere.
pub fn save_fetch(c: &Connection, f: &ExamsFetch, now: DateTime<Utc>) -> AppResult<ExamsView> {
    let body = f.body.as_deref();
    let mut m = meta(c)?;
    if m.group_id != Some(f.group_id) {
        c.execute("DELETE FROM exams WHERE source='kpi'", [])?;
        m = ExamsMeta { group_id: Some(f.group_id), ..Default::default() };
    }
    let have_rows: i64 = c.query_row("SELECT COUNT(*) FROM exams WHERE source='kpi'", [], |r| r.get(0))?;
    let now_s = iso(now);
    let mut report = ExamsReport::default();
    let mut entries = None;

    let failed = |m: &mut ExamsMeta, why: String| {
        log::warn!("exams: {why}");
        m.error = Some(why);
        if matches!(m.state, ExamsState::Never | ExamsState::Empty) && have_rows == 0 {
            m.state = ExamsState::Failed;
        }
    };

    match f.kind {
        FetchKind::Failed => failed(&mut m, f.error.clone().unwrap_or_else(|| "request failed".into())),
        FetchKind::NotFound => {
            m.error = None;
            m.fetched_at = Some(now_s.clone());
            if have_rows == 0 {
                m.state = ExamsState::Empty;
            }
        }
        FetchKind::Ok => match parse_exams(body.unwrap_or("")) {
            Err(e) => failed(&mut m, format!("unreadable answer: {e}")),
            Ok(p) => {
                entries = Some(p.exams.len());
                m.error = None;
                m.fetched_at = Some(now_s.clone());
                if p.exams.is_empty() {
                    if have_rows == 0 {
                        m.state = ExamsState::Empty;
                    } else {
                        log::warn!("exams: the API returned an empty list, keeping {have_rows} stored exams");
                    }
                } else {
                    report = apply(c, &p.exams, now)?;
                    if m.published_at.is_none() {
                        m.published_at = Some(now_s.clone());
                        report.first_publication = true;
                    }
                    m.state = ExamsState::Published;
                }
            }
        },
    }

    set_meta(c, &m)?;
    log::info!("exams fetch: status={:?} entries={:?} state={:?}", f.http_status, entries, m.state);
    let mut v = view(c, now)?;
    v.report = Some(report);
    Ok(v)
}

// ---------- view ----------

/// Is the entry's name (or the API's short name) one of the KPI abbreviations of `discipline`
/// (`suggest::initials`: first letters of all words, or of all but the service ones)?
fn is_abbreviation_of(entry: &str, short: Option<&str>, discipline: &str) -> bool {
    let keys: Vec<String> = std::iter::once(entry).chain(short).map(normalize).filter(|k| !k.is_empty()).collect();
    suggest::initials(discipline).iter().any(|a| keys.contains(&normalize(a)))
}

fn resolve_subject(
    discipline: &str,
    short: Option<&str>,
    bound: &[(String, i64)],
    subs: &[crate::models::Subject],
) -> Option<i64> {
    if let Some((_, id)) = bound.iter().find(|(d, _)| normalize(d) == normalize(discipline)) {
        return Some(*id);
    }
    if let Some(s) = import::find_match(subs, discipline) {
        return Some(s.id);
    }
    if let Some(sh) = short.map(normalize).filter(|s| !s.is_empty()) {
        if let Some(s) = subs.iter().filter(|s| normalize(&s.name) == sh || s.short_name.as_deref().map(normalize).as_deref() == Some(&sh)).min_by_key(|s| s.id) {
            return Some(s.id);
        }
    }
    // «ЕТРБ (зал)»: an abbreviation of a bound discipline or of a subject's name; only when it points to one subject
    let candidates: std::collections::BTreeSet<i64> = bound
        .iter()
        .filter(|(d, _)| is_abbreviation_of(discipline, short, d))
        .map(|(_, id)| *id)
        .chain(subs.iter().filter(|s| is_abbreviation_of(discipline, short, &s.name)).map(|s| s.id))
        .collect();
    (candidates.len() == 1).then(|| *candidates.iter().next().unwrap())
}

/// Does a session entry belong to one of these schedule disciplines? The same rules as the import
/// (`import::find_match`): full name, name without «Частина N…», usual abbreviation, both for the
/// entry's name (suffixes like «(зал)» already cut) and the API's short name.
fn is_of(discipline: &str, short: Option<&str>, names: &[String]) -> bool {
    let entry = crate::models::Subject {
        id: 0,
        name: discipline.to_string(),
        short_name: short.map(String::from),
        teachers: vec![],
        teacher_roles: Default::default(),
        color: String::new(),
        links: vec![],
        grading: None,
        created_at: String::new(),
        archived_term: None,
    };
    names.iter().any(|d| import::find_match(std::slice::from_ref(&entry), d).is_some() || is_abbreviation_of(discipline, short, d))
}

/// Hidden disciplines («Це не моя пара», «Познач свої») and the KPI disciplines still shown.
fn hidden_and_shown(c: &Connection) -> AppResult<(Vec<String>, Vec<String>)> {
    let mut st = c.prepare("SELECT discipline FROM discipline_choices WHERE hidden = 1")?;
    let hidden = st.query_map([], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?;
    let mut st = c.prepare(
        "SELECT DISTINCT name FROM lessons
         WHERE source = 'kpi' AND name NOT IN (SELECT discipline FROM discipline_choices WHERE hidden = 1)",
    )?;
    let shown = st.query_map([], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?;
    Ok((hidden, shown))
}

/// The session as the user sees it: entries of hidden disciplines are left out here, the one place
/// every screen, reminder, notice, search and the calendar export read from. An entry is hidden only
/// when it is surely of a hidden discipline: it matches one and none of the shown ones.
pub fn view(c: &Connection, now: DateTime<Utc>) -> AppResult<ExamsView> {
    let today = occurrences::kyiv_today(now);
    let subs = subjects::list_db(c)?;
    let bound: Vec<(String, i64)> = {
        let mut st = c.prepare("SELECT discipline, subject_id FROM discipline_subjects ORDER BY discipline")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
        rows
    };
    let mut st = c.prepare(
        "SELECT id, source, discipline, short_name, kind, starts_at, has_time, date_raw, room, lecturer, status,
                changed_at, prev_starts_at, prev_room FROM exams
         ORDER BY starts_at IS NULL, starts_at, id",
    )?;
    let mut exams = st
        .query_map([], |r| {
            Ok(Exam {
                id: r.get(0)?,
                source: r.get(1)?,
                discipline: r.get(2)?,
                short_name: r.get(3)?,
                kind: r.get(4)?,
                starts_at: r.get(5)?,
                has_time: r.get(6)?,
                date_raw: r.get(7)?,
                room: r.get(8)?,
                lecturer: r.get(9)?,
                retake: false,
                status: r.get(10)?,
                changed_at: r.get(11)?,
                changed: false,
                prev_starts_at: r.get(12)?,
                prev_room: r.get(13)?,
                subject_id: None,
                days_left: None,
                upcoming: false,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let (hidden, shown) = hidden_and_shown(c)?;
    for e in &mut exams {
        let name = split_suffixes(&e.discipline);
        e.retake = name.retake.is_some();
        e.discipline = name.name;
    }
    if !hidden.is_empty() {
        exams.retain(|e| {
            let short = e.short_name.as_deref();
            !(is_of(&e.discipline, short, &hidden) && !is_of(&e.discipline, short, &shown))
        });
    }
    for e in &mut exams {
        e.subject_id = resolve_subject(&e.discipline, e.short_name.as_deref(), &bound, &subs);
        let start = e.starts_at.as_deref().and_then(|s| DateTime::parse_from_rfc3339(s).ok()).map(|d| d.with_timezone(&Utc));
        if let Some(s) = start {
            let day = s.with_timezone(&Kyiv).date_naive();
            e.days_left = Some((day - today).num_days());
            e.upcoming = e.status == "active" && if e.has_time { s >= now } else { day >= today };
        }
        e.changed = e
            .changed_at
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .is_some_and(|d| now - d.with_timezone(&Utc) < Duration::days(CHANGED_DAYS));
    }
    // a subject in «Архів» takes its past entries along; what is still ahead stays
    let archived: Vec<i64> = subs.iter().filter(|s| s.archived_term.is_some()).map(|s| s.id).collect();
    exams.retain(|e| e.upcoming || !e.subject_id.is_some_and(|id| archived.contains(&id)));
    let next_id = exams.iter().filter(|e| e.upcoming).min_by_key(|e| e.starts_at.clone()).map(|e| e.id);
    Ok(ExamsView { meta: meta(c)?, exams, next_id, report: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{commands::subjects, db::test_conn, models::SubjectInput, schedule::store};

    const SAMPLE: &str = include_str!("../../tests/fixtures/exams_sample.json");

    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }
    fn ok(body: &str) -> ExamsFetch {
        fetch(FetchKind::Ok, Some(body))
    }
    fn fetch(kind: FetchKind, body: Option<&str>) -> ExamsFetch {
        ExamsFetch {
            group_id: 9999,
            kind,
            http_status: Some(200),
            body: body.map(String::from),
            error: (kind == FetchKind::Failed).then(|| "offline".to_string()),
        }
    }
    const NOW: &str = "2026-12-10T08:00:00Z";
    fn save(c: &Connection, f: &ExamsFetch) -> ExamsView {
        save_fetch(c, f, at(NOW)).unwrap()
    }
    fn by_id<'a>(v: &'a ExamsView, key: &str) -> &'a Exam {
        v.exams.iter().find(|e| e.discipline.starts_with(key)).unwrap()
    }

    #[test]
    fn first_answer_publishes_and_sorts_by_date() {
        let c = test_conn();
        let v = save(&c, &ok(SAMPLE));
        assert_eq!(v.meta.state, ExamsState::Published);
        assert_eq!(v.report, Some(ExamsReport { created: 4, changed: 0, cancelled: 0, first_publication: true }));
        assert!(v.exams.windows(2).all(|w| w[0].starts_at <= w[1].starts_at));
        assert_eq!(v.exams[0].discipline, "Англійська мова"); // 22.12, the earliest
        assert_eq!(v.next_id, Some(v.exams[0].id));
        let kinds: Vec<_> = v.exams.iter().map(|e| e.kind.as_str()).collect();
        assert_eq!(kinds, ["credit", "consultation", "exam", "unknown"]);
        assert_eq!(by_id(&v, "Основи").discipline, "Основи тестування. Частина 1. Базові конструкції");
        assert_eq!(by_id(&v, "Англійська").room, None);
        // no second "first publication"
        let again = save(&c, &ok(SAMPLE));
        assert_eq!(again.report, Some(ExamsReport::default()));
        assert_eq!(again.meta.published_at, v.meta.published_at);
    }

    #[test]
    fn empty_and_404_mean_not_published_yet() {
        let c = test_conn();
        for f in [ok("[]"), fetch(FetchKind::NotFound, None), ok("")] {
            let v = save(&c, &f);
            assert_eq!((v.meta.state, v.exams.len(), v.meta.error.clone()), (ExamsState::Empty, 0, None));
        }
    }

    #[test]
    fn failure_is_not_empty_and_never_wipes_stored_exams() {
        let c = test_conn();
        assert_eq!(save(&c, &fetch(FetchKind::Failed, None)).meta.state, ExamsState::Failed);
        assert_eq!(save(&c, &ok("<html>nope</html>")).meta.state, ExamsState::Failed);

        save(&c, &ok(SAMPLE));
        let v = save(&c, &fetch(FetchKind::Failed, None));
        assert_eq!((v.meta.state, v.exams.len()), (ExamsState::Published, 4));
        assert_eq!(v.meta.error.as_deref(), Some("offline"));
        // an empty list after a published one keeps what we have and cancels nothing
        let v = save(&c, &ok("[]"));
        assert_eq!((v.meta.state, v.exams.len(), v.exams.iter().filter(|e| e.status == "cancelled").count()), (ExamsState::Published, 4, 0));
        // a good answer clears the error
        assert_eq!(save(&c, &ok(SAMPLE)).meta.error, None);
    }

    #[test]
    fn moved_exam_is_marked_changed_and_keeps_the_old_values() {
        let c = test_conn();
        save(&c, &ok(SAMPLE));
        let moved = SAMPLE.replace("2026-12-28T08:30:00", "2026-12-29T10:00:00").replace("101-18", "202");
        let v = save(&c, &ok(&moved));
        assert_eq!(v.report, Some(ExamsReport { created: 0, changed: 1, cancelled: 0, first_publication: false }));
        let e = by_id(&v, "Основи");
        assert!(e.changed);
        assert_eq!(e.starts_at.as_deref(), Some("2026-12-29T08:00:00Z"));
        assert_eq!((e.prev_starts_at.as_deref(), e.prev_room.as_deref(), e.room.as_deref()), (Some("2026-12-28T06:30:00Z"), Some("101-18"), Some("202")));
        assert!(!by_id(&v, "Англійська").changed);
        // the same answer again changes nothing more
        assert_eq!(save(&c, &ok(&moved)).report.unwrap().changed, 0);
    }

    #[test]
    fn missing_exam_is_cancelled_and_comes_back_as_changed() {
        let c = test_conn();
        save(&c, &ok(SAMPLE));
        let without: Value = {
            let mut v: Value = serde_json::from_str(SAMPLE).unwrap();
            v.as_array_mut().unwrap().remove(1); // the English credit
            v
        };
        let v = save(&c, &ok(&without.to_string()));
        assert_eq!(v.report.clone().unwrap().cancelled, 1);
        let e = by_id(&v, "Англійська");
        assert_eq!((e.status.as_str(), e.changed, e.upcoming), ("cancelled", true, false));
        assert_eq!(v.exams.len(), 4, "cancelled exams stay in the list");
        assert_eq!(save(&c, &ok(&without.to_string())).report.unwrap().cancelled, 0, "not cancelled twice");

        let v = save(&c, &ok(SAMPLE));
        assert_eq!((v.report.clone().unwrap().changed, by_id(&v, "Англійська").status.as_str()), (1, "active"));
    }

    #[test]
    fn without_ids_a_moved_exam_is_still_recognised() {
        let c = test_conn();
        save(&c, &ok(r#"[{"subject":"Фізика","date":"2026-12-28T10:00:00"},{"subject":"Хімія","date":"2026-12-29T10:00:00"}]"#));
        let v = save(&c, &ok(r#"[{"subject":"Фізика","date":"2026-12-30T10:00:00"},{"subject":"Хімія","date":"2026-12-29T10:00:00"}]"#));
        assert_eq!(v.report, Some(ExamsReport { created: 0, changed: 1, cancelled: 0, first_publication: false }));
        assert_eq!(v.exams.len(), 2);
    }

    #[test]
    fn an_exam_and_a_consultation_of_one_discipline_are_not_mixed_up() {
        let c = test_conn();
        let a = r#"[{"subject":"Фізика (консультація)","date":"2026-12-20T10:00:00"},{"subject":"Фізика (екзамен)","date":"2026-12-28T10:00:00"}]"#;
        save(&c, &ok(a));
        let b = r#"[{"subject":"Фізика (консультація)","date":"2026-12-20T10:00:00"},{"subject":"Фізика (екзамен)","date":"2026-12-29T10:00:00"}]"#;
        let v = save(&c, &ok(b));
        assert_eq!(v.report, Some(ExamsReport { created: 0, changed: 1, cancelled: 0, first_publication: false }));
        assert!(!v.exams.iter().find(|e| e.kind == "consultation").unwrap().changed);
        assert!(v.exams.iter().find(|e| e.kind == "exam").unwrap().changed);
    }

    #[test]
    fn changed_mark_expires() {
        let c = test_conn();
        save(&c, &ok(SAMPLE));
        save(&c, &ok(&SAMPLE.replace("101-18", "202")));
        assert!(by_id(&view(&c, at(NOW)).unwrap(), "Основи").changed);
        assert!(!by_id(&view(&c, at("2026-12-20T08:00:00Z")).unwrap(), "Основи").changed);
    }

    #[test]
    fn another_group_starts_from_scratch() {
        let c = test_conn();
        save(&c, &ok(SAMPLE));
        let mut f = ok(r#"[{"subject":"Фізика","date":"2026-12-28T10:00:00"}]"#);
        f.group_id = 1;
        let v = save_fetch(&c, &f, at(NOW)).unwrap();
        assert_eq!((v.exams.len(), v.report.clone().unwrap().first_publication, v.meta.group_id), (1, true, Some(1)));
    }

    #[test]
    fn days_left_upcoming_and_subject_matching() {
        let c = test_conn();
        let mut sub = subjects::sample("Основи тестування");
        sub.short_name = Some("ОТ".into());
        let main = subjects::create_db(&c, &sub).unwrap();
        let phys = subjects::create_db(&c, &subjects::sample("Фізика")).unwrap();
        store::bind_discipline(&c, "Вища математика", Some(phys.id)).unwrap(); // explicit binding wins
        let v = save(&c, &ok(SAMPLE));
        // the suffix is gone, so "Основи тестування. Частина 1. … (екзамен)" matches by the name before ". "
        assert_eq!(by_id(&v, "Основи").subject_id, Some(main.id));
        assert_eq!(by_id(&v, "Вища").subject_id, Some(phys.id));
        assert_eq!(by_id(&v, "Фізика").subject_id, Some(phys.id));
        assert_eq!(by_id(&v, "Англійська").subject_id, None);
        // 10.12 (Kyiv) → 28.12 08:30 is 18 days ahead
        let e = by_id(&v, "Основи");
        assert_eq!((e.days_left, e.upcoming), (Some(18), true));
        // after the exam it is no longer upcoming
        let late = view(&c, at("2026-12-28T06:31:00Z")).unwrap();
        assert!(!by_id(&late, "Основи").upcoming);
    }

    #[test]
    fn a_date_without_time_is_upcoming_all_of_its_day() {
        let c = test_conn();
        save(&c, &ok(r#"[{"subject":"Фізика","date":"2026-12-28"}]"#));
        let v = view(&c, at("2026-12-28T15:00:00Z")).unwrap();
        assert_eq!((v.exams[0].has_time, v.exams[0].days_left, v.exams[0].upcoming), (false, Some(0), true));
        assert!(!view(&c, at("2026-12-29T00:00:00Z")).unwrap().exams[0].upcoming);
    }

    #[test]
    fn retakes_and_abbreviated_names_find_their_subject() {
        let c = test_conn();
        let pk = subjects::create_db(&c, &SubjectInput { short_name: Some("ПК".into()), ..subjects::sample("Правознавство і культура") }).unwrap();
        let body = r#"[{"id":"a","subject":"ПК (зал) (залік)","type":"Assessment","date":"2026-12-15T10:25:00"},
                       {"id":"b","subject":"ПК (1 перескладання)","date":"2027-01-12T10:25:00"}]"#;
        let v = save(&c, &ok(body));
        assert_eq!(v.exams.iter().map(|e| e.subject_id).collect::<Vec<_>>(), [Some(pk.id), Some(pk.id)]);
        assert_eq!(v.exams.iter().map(|e| e.discipline.as_str()).collect::<Vec<_>>(), ["ПК", "ПК"]);
        assert_eq!(v.exams.iter().map(|e| (e.kind.as_str(), e.retake)).collect::<Vec<_>>(), [("credit", false), ("unknown", true)]);
        // the same answer again changes nothing
        let again = save(&c, &ok(body)).report.unwrap();
        assert_eq!((again.created, again.changed, again.cancelled), (0, 0, 0));
    }

    fn lessons(c: &Connection, names: &[&str]) {
        let times = ["08:30", "10:25", "12:20", "14:15", "16:10"];
        let pairs: Vec<String> = names
            .iter()
            .enumerate()
            .map(|(i, n)| format!(r#"{{"name":"{n}","type":"Лекція","tag":"lec","time":"{}:00","lecturer":null,"location":null,"dates":[]}}"#, times[i]))
            .collect();
        let raw = format!(r#"{{"groupCode":"1","scheduleFirstWeek":[{{"day":"Пн","pairs":[{}]}}],"scheduleSecondWeek":[]}}"#, pairs.join(","));
        store::save_schedule(c, 9999, "ХХ-11", &raw, Some(1), occurrences::kyiv_today(at(NOW))).unwrap();
    }
    fn hide(c: &Connection, name: &str, hidden: bool) {
        c.execute("INSERT OR REPLACE INTO discipline_choices (discipline, hidden) VALUES (?1, ?2)", rusqlite::params![name, hidden]).unwrap();
    }
    const HIDDEN_BODY: &str = r#"[
        {"id":"a","subject":"Іміджелогія (зал)","type":"Assessment","date":"2026-12-15T10:25:00"},
        {"id":"b","subject":"ПК (екз)","type":"Exam","date":"2026-12-16T10:25:00"},
        {"id":"c","subject":"ПК (консультація)","date":"2026-12-15T14:15:00"},
        {"id":"d","subject":"Невідома дисципліна (залік)","type":"Assessment","date":"2026-12-17T10:25:00"},
        {"id":"e","subject":"Фізика (екзамен)","type":"Exam","date":"2026-12-18T10:25:00"},
        {"id":"f","subject":"Математика (екзамен)","type":"Exam","date":"2026-12-19T08:30:00"}]"#;
    fn names(v: &ExamsView) -> Vec<String> {
        v.exams.iter().map(|e| format!("{} {}", e.discipline, e.kind)).collect()
    }

    #[test]
    fn a_hidden_disciplines_session_is_left_out_everywhere_and_comes_back_when_shown() {
        let c = test_conn();
        // «Фізика. Частина 1» hidden, «Фізика. Частина 2» shown: «Фізика» in the session is not surely the hidden one
        lessons(&c, &["Іміджелогія", "Правознавство і культура", "Фізика. Частина 1", "Фізика. Частина 2", "Математика"]);
        for d in ["Іміджелогія", "Правознавство і культура", "Фізика. Частина 1"] {
            hide(&c, d, true);
        }
        let v = save(&c, &ok(HIDDEN_BODY));
        // the abbreviated «ПК (екз)» and its consultation go with «Правознавство і культура»;
        // the unknown discipline and the ambiguous «Фізика» stay
        assert_eq!(names(&v), ["Невідома дисципліна credit", "Фізика exam", "Математика exam"]);
        assert!(v.next_id.is_some_and(|id| v.exams.iter().any(|e| e.id == id)));

        // reminders, notices, the calendar
        // the morning before «ПК (екз)»: its reminder would be due now
        let soon = at("2026-12-16T05:00:00Z");
        let due = |c: &Connection| -> Vec<String> { crate::notifier::collect_exams_due(c, soon).unwrap().into_iter().map(|p| p.title).collect() };
        assert!(due(&c).iter().all(|t| !t.contains("ПК")), "{:?}", due(&c));
        let ics = crate::schedule::ics::build(
            &c,
            &crate::schedule::ics::Options { lessons: false, session: true, lesson_reminder: None, until: "2026-12-10".into() },
            at(NOW),
        )
        .unwrap();
        assert_eq!(ics.events, 3);
        assert!(!ics.text.contains("ПК") && !ics.text.contains("Іміджелогія"));

        // «Показати» brings them back
        hide(&c, "Правознавство і культура", false);
        hide(&c, "Іміджелогія", false);
        assert_eq!(view(&c, at(NOW)).unwrap().exams.len(), 6);
        assert!(due(&c).iter().any(|t| t.contains("ПК")), "{:?}", due(&c));
    }

    #[test]
    fn a_session_of_hidden_disciplines_alone_is_not_announced() {
        let c = test_conn();
        lessons(&c, &["Іміджелогія"]);
        hide(&c, "Іміджелогія", true);
        let v = save(&c, &ok(r#"[{"id":"a","subject":"Іміджелогія (зал)","type":"Assessment","date":"2026-12-15T10:25:00"}]"#));
        assert!(v.exams.is_empty());
        assert!(crate::notifier::collect_exam_notices(&c, at(NOW)).unwrap().iter().all(|p| p.source != "exam_notice"));
        hide(&c, "Іміджелогія", false);
        assert!(crate::notifier::collect_exam_notices(&c, at(NOW)).unwrap().iter().any(|p| p.source == "exam_notice"));
    }

    /// ХХ-о51, autumn 2026: the class disciplines and the session as the API gave them (names only).
    const SAMPLE_DISCIPLINES: [&str; 16] = [
        "Історія розвитку військової техніки", "Історія ігор: від Колізею до гейм-деву", "Англійська мова професійного спрямування",
        "Бази даних", "Бази даних. Курсова робота", "Енергоефективність та розумні будинки",
        "Компоненти програмної інженерії. Частина 2. Моделювання та аналіз вимог до програмного забезпечення",
        "Основи підприємницької діяльності", "Програмування веб-застосувань", "Проєктування алгоритмів", "Психологія конфлікту",
        "Смарт-управління містами", "Соціальна психологія", "Теорія ймовірностей", "Технології сталої енергетики",
        "Цивільний захист, оборона та патріотичне виховання",
    ];
    const SAMPLE_SESSION: [&str; 11] = [
        "ТСЕ (зал) (залік)", "СП (зал) (залік)", "СМ (зал) (залік)", "ПК (зал) (залік)", "ІРВТ (зал) (залік)", "ІІВКДГ (зал) (залік)",
        "ОПД (зал) (залік)", "ЕТРБ (зал) (залік)", "ЦЗОТПВ (зал) (залік)", "Бази даних (екзамен)", "Теорія ймовірностей (екзамен)",
    ];

    fn schedule_of(c: &Connection, disciplines: &[&str]) {
        // one class a day: Mon-Sat, both weeks, so any number of disciplines fits
        let days = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб"];
        let times = ["08:30", "10:25", "12:20"];
        let week = |from: usize| -> String {
            let mut by_day: Vec<Vec<String>> = vec![vec![]; 6];
            for (i, n) in disciplines.iter().enumerate().skip(from).step_by(2) {
                let k = i / 2;
                by_day[k % 6].push(format!(r#"{{"name":"{n}","type":"Лекція","tag":"lec","time":"{}:00","lecturer":null,"location":null,"dates":[]}}"#, times[(k / 6) % 3]));
            }
            let days: Vec<String> = by_day.iter().enumerate().filter(|(_, p)| !p.is_empty()).map(|(d, p)| format!(r#"{{"day":"{}","pairs":[{}]}}"#, days[d], p.join(","))).collect();
            days.join(",")
        };
        let raw = format!(r#"{{"groupCode":"1","scheduleFirstWeek":[{}],"scheduleSecondWeek":[{}]}}"#, week(0), week(1));
        store::save_and_import(c, 9999, "ХХ-о51", &raw, Some(1), occurrences::kyiv_today(at(NOW)), false).unwrap();
    }
    fn session_body(entries: &[&str]) -> String {
        let rows: Vec<String> = entries
            .iter()
            .enumerate()
            .map(|(i, s)| format!(r#"{{"id":"{i}","subject":"{s}","type":null,"date":"2026-12-{:02}T10:25:00"}}"#, 15 + i))
            .collect();
        format!("[{}]", rows.join(","))
    }
    fn subject_of(c: &Connection, e: &Exam) -> Option<String> {
        e.subject_id.map(|id| subjects::get_db(c, id).unwrap().name)
    }

    #[test]
    fn kpi_abbreviations_count_every_word_and_find_their_discipline() {
        let c = test_conn();
        schedule_of(&c, &SAMPLE_DISCIPLINES);
        let v = save(&c, &ok(&session_body(&SAMPLE_SESSION)));
        let got: Vec<(String, Option<String>)> = v.exams.iter().map(|e| (e.discipline.clone(), subject_of(&c, e))).collect();
        let want = [
            ("ТСЕ", "Технології сталої енергетики"),
            ("СП", "Соціальна психологія"),
            ("СМ", "Смарт-управління містами"),
            ("ПК", "Психологія конфлікту"),
            ("ІРВТ", "Історія розвитку військової техніки"),
            ("ІІВКДГ", "Історія ігор: від Колізею до гейм-деву"),
            ("ОПД", "Основи підприємницької діяльності"),
            ("ЕТРБ", "Енергоефективність та розумні будинки"),
            ("ЦЗОТПВ", "Цивільний захист, оборона та патріотичне виховання"),
            ("Бази даних", "Бази даних"),
            ("Теорія ймовірностей", "Теорія ймовірностей"),
        ];
        assert_eq!(got, want.map(|(a, b)| (a.to_string(), Some(b.to_string()))));
    }

    #[test]
    fn a_hidden_discipline_hides_its_abbreviated_session_entry() {
        let c = test_conn();
        schedule_of(&c, &SAMPLE_DISCIPLINES);
        hide(&c, "Енергоефективність та розумні будинки", true);
        hide(&c, "Історія ігор: від Колізею до гейм-деву", true);
        let v = save(&c, &ok(&session_body(&SAMPLE_SESSION)));
        let left: Vec<&str> = v.exams.iter().map(|e| e.discipline.as_str()).collect();
        assert_eq!(left.len(), 9);
        assert!(!left.contains(&"ЕТРБ") && !left.contains(&"ІІВКДГ"));
        hide(&c, "Енергоефективність та розумні будинки", false);
        assert!(view(&c, at(NOW)).unwrap().exams.iter().any(|e| e.discipline == "ЕТРБ"));
    }

    #[test]
    fn an_abbreviation_is_not_guessed() {
        let c = test_conn();
        // «ТТС» fits both; «ХЙЗ» and «Ф» fit nothing (a one-word discipline has no abbreviation)
        schedule_of(&c, &["Теорія та системи", "Технології та стандарти", "Фізика"]);
        let v = save(&c, &ok(&session_body(&["ТТС (зал)", "ХЙЗ (екз)", "Ф (зал)"])));
        assert!(v.exams.iter().all(|e| e.subject_id.is_none()), "{:?}", v.exams.iter().map(|e| (&e.discipline, e.subject_id)).collect::<Vec<_>>());
        // hiding one of the two does not hide the shared abbreviation
        hide(&c, "Теорія та системи", true);
        assert_eq!(view(&c, at(NOW)).unwrap().exams.len(), 3);
    }
}
