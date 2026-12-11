use super::{electives, 
    import, occurrences, parse, weeks, Lesson, ManualLessonInput, NowNext, ScheduleMeta, ScheduleView, KINDS,
};
use crate::{
    commands::settings,
    db::now_iso,
    error::{AppError, AppResult},
};
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{params, Connection, Row};
use std::collections::HashSet;

const META_KEY: &str = "schedule_meta";

pub fn meta(c: &Connection) -> AppResult<ScheduleMeta> {
    settings::get(c, META_KEY)
}

fn set_meta(c: &Connection, m: &ScheduleMeta) -> AppResult<()> {
    settings::set(c, META_KEY, m)
}

fn anchor(m: &ScheduleMeta) -> Option<NaiveDate> {
    m.week1_monday.as_deref().and_then(weeks::parse_date)
}

/// Replaces the cached KPI lessons (manual lessons, overrides and bindings stay).
pub fn save_schedule(
    c: &Connection,
    group_id: i64,
    group_name: &str,
    raw: &str,
    current_week: Option<u8>,
    today: NaiveDate,
) -> AppResult<usize> {
    let parsed = parse::parse_lessons(raw)?;
    let mut m = meta(c)?;
    let anchor = current_week
        .filter(|w| *w == 1 || *w == 2)
        .map(|w| weeks::week1_monday_from_current(today, w))
        .or_else(|| parse::week1_monday_from_dates(&parsed))
        .or_else(|| anchor(&m));

    let new_group = m.group_id != Some(group_id);
    // a savepoint: a group change runs this inside its own transaction
    crate::db::atomically(c, || {
        let tx = c;
        // a refresh of the same group may bring the next semester (a group change has its own window)
        let before = if new_group { None } else { Some(crate::semester::shown_disciplines(tx)?) };
        tx.execute("DELETE FROM lessons WHERE source = 'kpi'", [])?;
        {
            let mut st = tx.prepare(
                "INSERT INTO lessons (source, week, day, start, name, kind, lecturer, location, dates, lesson_key)
                 VALUES ('kpi', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for l in &parsed {
                st.execute(params![
                    l.week, l.day, l.start, l.name, l.kind, l.lecturer, l.location,
                    serde_json::to_string(&l.dates)?, l.lesson_key
                ])?;
            }
        }
        if let Some(before) = before {
            let term = crate::terms::Key::of_dates(parsed.iter().flat_map(|l| l.dates.iter().map(String::as_str)), today);
            crate::semester::notice(tx, &before, &crate::semester::shown_disciplines(tx)?, term)?;
        }
        m.group_id = Some(group_id);
        m.group_name = Some(group_name.to_string());
        m.fetched_at = Some(now_iso());
        m.week1_monday = anchor.map(|a| a.format("%Y-%m-%d").to_string());
        m.ask_electives = (new_group || m.ask_electives) && !electives::undecided(&tx)?.is_empty();
        set_meta(tx, &m)?;
        Ok(())
    })?;
    Ok(parsed.len())
}

fn row(r: &Row) -> rusqlite::Result<Lesson> {
    let dates: String = r.get(9)?;
    Ok(Lesson {
        id: r.get(0)?,
        source: r.get(1)?,
        week: r.get(2)?,
        day: r.get(3)?,
        start: r.get(4)?,
        name: r.get(5)?,
        kind: r.get(6)?,
        lecturer: r.get(7)?,
        location: r.get(8)?,
        dates: serde_json::from_str(&dates).unwrap_or_default(),
        lesson_key: r.get(10)?,
        room: r.get(11)?,
        url: r.get(12)?,
        subject_id: r.get(13)?,
    })
}

pub fn set_ask_electives(c: &Connection, ask: bool) -> AppResult<()> {
    let mut m = meta(c)?;
    m.ask_electives = ask;
    set_meta(c, &m)
}

/// The classes the user attends: KPI disciplines they hid are left out everywhere
/// (screens, tray, reminders, subject import). Own classes are never hidden, except those of a
/// subject in «Архів», which leave with it.
pub fn lessons(c: &Connection) -> AppResult<Vec<Lesson>> {
    let mut st = c.prepare(
        "SELECT l.id, l.source, l.week, l.day, l.start, l.name, l.kind, l.lecturer, l.location, l.dates,
                l.lesson_key, o.room, o.url, ds.subject_id
         FROM lessons l
         LEFT JOIN lesson_overrides o ON o.lesson_key = l.lesson_key
         LEFT JOIN discipline_subjects ds ON ds.discipline = l.name
         WHERE (l.source <> 'kpi' OR l.name NOT IN (SELECT discipline FROM discipline_choices WHERE hidden = 1))
           AND (ds.subject_id IS NULL OR ds.subject_id NOT IN (SELECT id FROM subjects WHERE archived_term IS NOT NULL))
         ORDER BY l.week, l.day, l.start, l.id",
    )?;
    let rows = st.query_map([], row)?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn view(c: &Connection, now: DateTime<Utc>) -> AppResult<ScheduleView> {
    let m = meta(c)?;
    let today = occurrences::kyiv_today(now);
    Ok(ScheduleView {
        current_week: anchor(&m).map(|a| weeks::week_of(today, a)),
        current_monday: weeks::monday_of(today).format("%Y-%m-%d").to_string(),
        lessons: lessons(c)?,
        kpi_lessons: c.query_row("SELECT COUNT(*) FROM lessons WHERE source = 'kpi'", [], |r| r.get(0))?,
        meta: m,
        import: None,
    })
}

pub fn now_next(c: &Connection, now: DateTime<Utc>) -> AppResult<NowNext> {
    let m = meta(c)?;
    Ok(occurrences::now_next(&lessons(c)?, now, anchor(&m)))
}

pub fn day_plan(c: &Connection, now: DateTime<Utc>) -> AppResult<super::DayPlan> {
    let m = meta(c)?;
    Ok(occurrences::day_plan(&lessons(c)?, now, anchor(&m)))
}

/// Concrete classes between two Kyiv dates ("YYYY-MM-DD", inclusive, at most 31 days).
pub fn occurrences_between(c: &Connection, from: &str, to: &str) -> AppResult<Vec<super::Occurrence>> {
    let (Some(f), Some(t)) = (weeks::parse_date(from), weeks::parse_date(to)) else {
        return Err(AppError::Invalid(format!("bad range {from}..{to}")));
    };
    if t < f || (t - f).num_days() > 31 {
        return Err(AppError::Invalid(format!("bad range {from}..{to}")));
    }
    let m = meta(c)?;
    Ok(occurrences::between(&lessons(c)?, f, t, anchor(&m)))
}

/// Manual override of week parity ("this week is week N"), for manual-only schedules.
pub fn set_current_week(c: &Connection, week: u8, today: NaiveDate) -> AppResult<()> {
    if week != 1 && week != 2 {
        return Err(AppError::Invalid(format!("bad week {week}")));
    }
    let mut m = meta(c)?;
    m.week1_monday = Some(weeks::week1_monday_from_current(today, week).format("%Y-%m-%d").to_string());
    set_meta(c, &m)
}

fn clean(s: Option<&str>) -> Option<String> {
    s.map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

pub fn set_override(c: &Connection, lesson_key: &str, room: Option<&str>, url: Option<&str>) -> AppResult<()> {
    let (room, url) = (clean(room), clean(url));
    if let Some(u) = &url {
        if !(u.starts_with("https://") || u.starts_with("http://")) {
            return Err(AppError::Invalid(format!("bad url {u}")));
        }
    }
    if room.is_none() && url.is_none() {
        c.execute("DELETE FROM lesson_overrides WHERE lesson_key = ?1", [lesson_key])?;
    } else {
        c.execute(
            "INSERT INTO lesson_overrides (lesson_key, room, url) VALUES (?1, ?2, ?3)
             ON CONFLICT(lesson_key) DO UPDATE SET room = excluded.room, url = excluded.url",
            params![lesson_key, room, url],
        )?;
    }
    Ok(())
}

/// Binds a discipline to a subject (and stops ignoring it), or unbinds it ("no subject"),
/// which makes the automatic import leave it alone from now on.
pub fn bind_discipline(c: &Connection, discipline: &str, subject_id: Option<i64>) -> AppResult<()> {
    match subject_id {
        Some(id) => {
            crate::archive::ensure_active(c, id)?;
            c.execute(
                "INSERT INTO discipline_subjects (discipline, subject_id) VALUES (?1, ?2)
                 ON CONFLICT(discipline) DO UPDATE SET subject_id = excluded.subject_id",
                params![discipline, id],
            )?;
            c.execute("DELETE FROM ignored_disciplines WHERE discipline = ?1", [discipline])?;
        }
        None => {
            c.execute("DELETE FROM discipline_subjects WHERE discipline = ?1", [discipline])?;
            c.execute("INSERT OR IGNORE INTO ignored_disciplines (discipline) VALUES (?1)", [discipline])?;
        }
    };
    Ok(())
}

pub fn ignored(c: &Connection) -> AppResult<HashSet<String>> {
    let mut st = c.prepare("SELECT discipline FROM ignored_disciplines")?;
    let rows = st.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<HashSet<_>, _>>()?;
    Ok(rows)
}

pub fn bound_disciplines(c: &Connection) -> AppResult<HashSet<String>> {
    let mut st = c.prepare("SELECT discipline FROM discipline_subjects")?;
    let rows = st.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<HashSet<_>, _>>()?;
    Ok(rows)
}

/// Saves a downloaded schedule and, if enabled in the settings, creates subjects for new disciplines.
/// `manual` marks a refresh the user asked for: it also restores subjects deleted earlier
/// (see `import::import_subjects`); background refreshes pass false and respect the ignore list.
pub fn save_and_import(
    c: &Connection,
    group_id: i64,
    group_name: &str,
    raw: &str,
    current_week: Option<u8>,
    today: NaiveDate,
    manual: bool,
) -> AppResult<Option<import::ImportReport>> {
    save_schedule(c, group_id, group_name, raw, current_week, today)?;
    if import::prefs(c)?.auto_create {
        return Ok(Some(import::import_subjects(c, manual)?));
    }
    Ok(None)
}

fn validate_manual(i: &ManualLessonInput) -> AppResult<(String, String)> {
    if i.name.trim().is_empty() {
        return Err(AppError::Invalid("lesson name is empty".into()));
    }
    if !(1..=7).contains(&i.day) {
        return Err(AppError::Invalid(format!("bad day {}", i.day)));
    }
    if !KINDS.contains(&i.kind.as_str()) {
        return Err(AppError::Invalid(format!("bad kind {}", i.kind)));
    }
    let start = parse::hhmm(&i.start).ok_or_else(|| AppError::Invalid(format!("bad time {}", i.start)))?;
    let key = parse::lesson_key(&i.name, &i.kind, clean(i.lecturer.as_deref()).as_deref());
    Ok((start, key))
}

pub fn create_manual(c: &Connection, i: &ManualLessonInput, weeks: &[u8]) -> AppResult<Vec<i64>> {
    let (start, key) = validate_manual(i)?;
    if weeks.is_empty() || weeks.iter().any(|w| *w != 1 && *w != 2) {
        return Err(AppError::Invalid("bad weeks".into()));
    }
    let mut ids = vec![];
    for w in weeks {
        c.execute(
            "INSERT INTO lessons (source, week, day, start, name, kind, lecturer, lesson_key)
             VALUES ('manual', ?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![w, i.day, start, i.name.trim(), i.kind, clean(i.lecturer.as_deref()), key],
        )?;
        ids.push(c.last_insert_rowid());
    }
    Ok(ids)
}

pub fn update_manual(c: &Connection, id: i64, i: &ManualLessonInput) -> AppResult<()> {
    let (start, key) = validate_manual(i)?;
    let n = c.execute(
        "UPDATE lessons SET day=?1, start=?2, name=?3, kind=?4, lecturer=?5, lesson_key=?6
         WHERE id=?7 AND source='manual'",
        params![i.day, start, i.name.trim(), i.kind, clean(i.lecturer.as_deref()), key, id],
    )?;
    if n == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub fn delete_manual(c: &Connection, id: i64) -> AppResult<()> {
    if c.execute("DELETE FROM lessons WHERE id=?1 AND source='manual'", [id])? == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{commands::subjects, db::test_conn};

    const FIXTURE: &str = include_str!("../../tests/fixtures/lessons_sample.json");

    fn d(s: &str) -> NaiveDate {
        weeks::parse_date(s).unwrap()
    }
    fn manual(name: &str) -> ManualLessonInput {
        ManualLessonInput { day: 3, start: "18:30".into(), name: name.into(), kind: "lec".into(), lecturer: None }
    }

    #[test]
    fn day_plan_on_the_real_group_schedule() {
        let c = test_conn();
        save_schedule(&c, 990001, "ТС-01", FIXTURE, Some(2), d("2026-12-05")).unwrap();
        let at = |s: &str| DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc);
        // whatever the weekday, the plan is consistent with the «Розклад» page for that date
        for day in ["2026-12-05", "2026-12-06", "2026-12-07", "2026-12-08", "2026-12-12"] {
            let p = day_plan(&c, at(&format!("{day}T04:00:00Z"))).unwrap();
            let shown = match (&p.card, &p.day) {
                (Some(card), None) => {
                    let mut v = vec![card.clone()];
                    v.extend(p.rest.clone());
                    v
                }
                (None, Some(up)) => up.items.clone(),
                other => panic!("{day}: {other:?}"),
            };
            let date = &shown[0].date;
            assert!(shown.iter().all(|o| &o.date == date), "{day}: one day only");
            let page = occurrences_between(&c, date, date).unwrap();
            assert_eq!(shown.len(), page.len(), "{day}: the same classes as the schedule page");
        }
    }

    #[test]
    fn save_sets_meta_and_anchor() {
        let c = test_conn();
        let n = save_schedule(&c, 990001, "ТС-01", FIXTURE, Some(2), d("2026-12-05")).unwrap();
        assert_eq!(n, 35);
        let m = meta(&c).unwrap();
        assert_eq!((m.group_id, m.group_name.as_deref()), (Some(990001), Some("ТС-01")));
        assert_eq!(m.week1_monday.as_deref(), Some("2026-11-23"));
        assert!(m.fetched_at.is_some());
        // Without /time/current the anchor comes from the lessons' dates and gives the same parity.
        let c2 = test_conn();
        save_schedule(&c2, 990001, "ТС-01", FIXTURE, None, d("2026-12-05")).unwrap();
        let a2 = meta(&c2).unwrap().week1_monday.unwrap();
        assert_eq!(weeks::week_of(d("2026-12-05"), d(&a2)), 2);
    }

    #[test]
    fn refresh_keeps_manual_overrides_and_bindings() {
        let c = test_conn();
        save_schedule(&c, 990001, "ТС-01", FIXTURE, Some(2), d("2026-12-05")).unwrap();
        let asd = lessons(&c).unwrap().into_iter().find(|l| l.name.starts_with("Алгоритми")).unwrap();
        let subj = subjects::create_db(&c, &subjects::sample("АСД")).unwrap();
        set_override(&c, &asd.lesson_key, Some("  ауд. 304 "), Some("https://meet.google.com/abc")).unwrap();
        bind_discipline(&c, &asd.name, Some(subj.id)).unwrap();
        create_manual(&c, &manual("Факультатив"), &[1, 2]).unwrap();

        save_schedule(&c, 990001, "ТС-01", FIXTURE, Some(2), d("2026-12-05")).unwrap(); // refresh

        let all = lessons(&c).unwrap();
        assert_eq!(all.len(), 37);
        assert_eq!(all.iter().filter(|l| l.source == "manual").count(), 2);
        let again: Vec<_> = all.iter().filter(|l| l.lesson_key == asd.lesson_key).collect();
        assert!(!again.is_empty());
        assert!(again.iter().all(|l| l.room.as_deref() == Some("ауд. 304") && l.subject_id == Some(subj.id)));
        // Every lesson of the discipline gets the subject, whatever its kind.
        assert!(all.iter().filter(|l| l.name == asd.name).all(|l| l.subject_id == Some(subj.id)));
    }

    #[test]
    fn switching_group_replaces_kpi_lessons_and_keeps_subjects_and_manual_lessons() {
        const OTHER: &str = r#"{"groupCode":"1","scheduleFirstWeek":[{"day":"Пн","pairs":[{"name":"Фізика","type":"Лекція","tag":"lec","time":"08:30:00","lecturer":null,"location":null,"dates":[]}]}],"scheduleSecondWeek":[]}"#;
        let c = test_conn();
        save_and_import(&c, 990001, "ТС-01", FIXTURE, Some(2), d("2026-12-05"), false).unwrap();
        let subs_before = subjects::list_db(&c).unwrap().len();
        assert!(subs_before > 0);
        let mine = subjects::create_db(&c, &subjects::sample("Моє")).unwrap();
        create_manual(&c, &manual("Факультатив"), &[1]).unwrap();

        save_and_import(&c, 1, "ХХ-01", OTHER, Some(2), d("2026-12-05"), false).unwrap();

        let m = meta(&c).unwrap();
        assert_eq!((m.group_id, m.group_name.as_deref()), (Some(1), Some("ХХ-01")));
        let all = lessons(&c).unwrap();
        assert_eq!(all.iter().filter(|l| l.source == "kpi").count(), 1);
        assert_eq!(all.iter().filter(|l| l.source == "manual").count(), 1);
        let subs = subjects::list_db(&c).unwrap();
        assert!(subs.iter().any(|s| s.id == mine.id));
        assert_eq!(subs.len(), subs_before + 2, "old subjects kept, «Моє» and the new discipline added");
    }

    #[test]
    fn override_validation_and_clearing() {
        let c = test_conn();
        assert!(set_override(&c, "k", None, Some("javascript:alert(1)")).is_err());
        set_override(&c, "k", Some("101"), None).unwrap();
        set_override(&c, "k", Some(" "), Some("")).unwrap();
        let n: i64 = c.query_row("SELECT COUNT(*) FROM lesson_overrides", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn deleting_subject_unbinds_discipline() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("АСД")).unwrap();
        bind_discipline(&c, "Алгоритми", Some(s.id)).unwrap();
        subjects::delete_db(&c, s.id).unwrap();
        let n: i64 = c.query_row("SELECT COUNT(*) FROM discipline_subjects", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn manual_crud_and_validation() {
        let c = test_conn();
        let ids = create_manual(&c, &manual("Факультатив"), &[1]).unwrap();
        let mut upd = manual("Факультатив 2");
        upd.start = "9:00".into();
        update_manual(&c, ids[0], &upd).unwrap();
        let l = lessons(&c).unwrap().pop().unwrap();
        assert_eq!((l.name.as_str(), l.start.as_str()), ("Факультатив 2", "09:00"));
        assert!(create_manual(&c, &manual(" "), &[1]).is_err());
        assert!(create_manual(&c, &manual("x"), &[3]).is_err());
        assert!(create_manual(&c, &manual("x"), &[]).is_err());
        delete_manual(&c, ids[0]).unwrap();
        assert!(matches!(delete_manual(&c, ids[0]), Err(AppError::NotFound)));
    }

    #[test]
    fn kpi_lessons_cannot_be_edited_as_manual() {
        let c = test_conn();
        save_schedule(&c, 990001, "ТС-01", FIXTURE, Some(2), d("2026-12-05")).unwrap();
        let id = lessons(&c).unwrap()[0].id;
        assert!(matches!(delete_manual(&c, id), Err(AppError::NotFound)));
    }

    #[test]
    fn occurrences_for_a_week() {
        let c = test_conn();
        save_schedule(&c, 990001, "ТС-01", FIXTURE, Some(2), d("2026-12-05")).unwrap();
        let wk1 = occurrences_between(&c, "2026-12-07", "2026-12-13").unwrap(); // week 1
        assert!(!wk1.is_empty());
        assert!(wk1.iter().all(|o| o.lesson.week == 1));
        assert!(wk1.windows(2).all(|w| w[0].starts_at <= w[1].starts_at));
        assert!(occurrences_between(&c, "2026-12-13", "2026-12-07").is_err());
        assert!(occurrences_between(&c, "2026-12-01", "2027-02-01").is_err());
        assert!(occurrences_between(&c, "bad", "2026-12-07").is_err());
    }

    #[test]
    fn view_reports_current_week_and_set_current_week() {
        let c = test_conn();
        let now = DateTime::parse_from_rfc3339("2026-12-05T10:00:00Z").unwrap().with_timezone(&Utc);
        assert_eq!(view(&c, now).unwrap().current_week, None);
        set_current_week(&c, 1, d("2026-12-05")).unwrap();
        let v = view(&c, now).unwrap();
        assert_eq!((v.current_week, v.current_monday.as_str()), (Some(1), "2026-11-30"));
        assert!(set_current_week(&c, 3, d("2026-12-05")).is_err());
    }
}
