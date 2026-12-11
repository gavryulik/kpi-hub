//! Background deadline reminders. The notification plugin cannot schedule on desktop,
//! so a thread checks every minute which reminders have become due.

use crate::{
    commands::{deadlines, settings},
    schedule,
    db::{now_iso, Db},
    error::AppResult,
    models::DeadlineItem,
};
use chrono::{DateTime, Duration, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

pub struct Pending {
    pub source: String,
    pub id: i64,
    pub due_at: String,
    pub title: String,
    pub body: String,
    /// All reminder offsets already reached; marked as sent together so that
    /// a late-created deadline does not trigger several notifications at once.
    pub entered: Vec<i64>,
}

pub(crate) fn kind_label(kind: &str) -> &'static str {
    match kind {
        "lab" => "Лабораторна",
        "practical" => "Практична",
        "coursework" => "Курсова",
        "rgr" => "РГР",
        "test" => "Контрольна",
        "exam" => "Екзамен",
        "bonus" => "Бонус",
        _ => "Інше",
    }
}

pub fn format_left(secs: i64) -> String {
    let mins = secs / 60;
    if mins < 1 {
        return "менше хвилини".into();
    }
    if mins < 60 {
        return format!("{mins} хв");
    }
    let (hours, m) = (mins / 60, mins % 60);
    if hours < 24 {
        return if m > 0 { format!("{hours} год {m} хв") } else { format!("{hours} год") };
    }
    let (days, h) = (hours / 24, hours % 24);
    if h > 0 { format!("{days} д {h} год") } else { format!("{days} д") }
}

fn label(d: &DeadlineItem) -> String {
    match (&d.source[..], &d.kind) {
        ("assignment", Some(k)) => {
            let mut s = kind_label(k).to_string();
            if let Some(n) = d.number {
                s.push_str(&format!(" №{n}"));
            }
            let topic = crate::topic::topic_of(k, d.number, &d.title);
            if !topic.is_empty() {
                s.push_str(&format!(" - {topic}"));
            }
            s
        }
        _ => d.title.clone(),
    }
}

fn was_sent(c: &Connection, source: &str, id: i64, offset: i64, due_at: &str) -> AppResult<bool> {
    let hit: Option<i64> = c
        .query_row(
            "SELECT 1 FROM notifications_sent WHERE source=?1 AND source_id=?2 AND offset_min=?3 AND due_at=?4",
            params![source, id, offset, due_at],
            |r| r.get(0),
        )
        .optional()?;
    Ok(hit.is_some())
}

fn already_sent(c: &Connection, d: &DeadlineItem, offset: i64) -> AppResult<bool> {
    was_sent(c, &d.source, d.id, offset, &d.due_at)
}

pub(crate) fn subject_name(c: &Connection, id: Option<i64>) -> AppResult<Option<String>> {
    let Some(id) = id else { return Ok(None) };
    Ok(c.query_row("SELECT COALESCE(NULLIF(short_name, ''), name) FROM subjects WHERE id=?1", [id], |r| r.get(0))
        .optional()?)
}

/// Reminders that should be shown now (not yet marked as sent).
pub fn collect_due(c: &Connection, now: DateTime<Utc>) -> AppResult<Vec<Pending>> {
    let s = settings::get_notification_settings_db(c)?;
    if !s.enabled || s.offsets_min.is_empty() {
        return Ok(vec![]);
    }
    let mut offsets = s.offsets_min;
    offsets.sort_unstable();

    let mut out = vec![];
    for d in deadlines::list_db(c, None, false)? {
        let Ok(due) = DateTime::parse_from_rfc3339(&d.due_at) else { continue };
        let remaining = (due.with_timezone(&Utc) - now).num_seconds();
        if remaining <= 0 {
            continue; // overdue deadlines are not announced
        }
        let entered: Vec<i64> = offsets.iter().copied().filter(|o| o * 60 >= remaining).collect();
        let Some(&tightest) = entered.first() else { continue };
        if already_sent(c, &d, tightest)? {
            continue;
        }
        let left = format!("Залишилось {}", format_left(remaining));
        let body = match subject_name(c, d.subject_id)? {
            Some(s) => format!("{s} · {left}"),
            None => left,
        };
        out.push(Pending {
            source: d.source.clone(),
            id: d.id,
            due_at: d.due_at.clone(),
            title: format!("Дедлайн: {}", label(&d)),
            body,
            entered,
        });
    }
    Ok(out)
}

// ---- Class reminders ----

/// Stable id for a lesson slot (FNV-1a of its key). Lesson row ids change on every schedule
/// refresh, so reminders are deduplicated by this id + the class start time instead.
pub fn stable_id(key: &str) -> i64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in key.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    (h & i64::MAX as u64) as i64
}

pub(crate) fn lesson_kind_short(kind: &str) -> &'static str {
    match kind {
        "lec" => "лек",
        "prac" => "прак",
        "lab" => "лаб",
        _ => "інше",
    }
}

/// Classes starting within the configured number of minutes that were not announced yet.
pub fn collect_lessons_due(c: &Connection, now: DateTime<Utc>) -> AppResult<Vec<Pending>> {
    let s = settings::get_notification_settings_db(c)?;
    if !s.lessons_enabled {
        return Ok(vec![]);
    }
    let offset = s.lesson_offset_min;
    let today = schedule::occurrences::kyiv_today(now);
    let anchor = schedule::store::meta(c)?.week1_monday.as_deref().and_then(schedule::weeks::parse_date);
    let lessons = schedule::store::lessons(c)?;

    let mut out = vec![];
    for o in schedule::occurrences::between(&lessons, today, today + Duration::days(1), anchor) {
        let Ok(start) = DateTime::parse_from_rfc3339(&o.starts_at) else { continue };
        let until = (start.with_timezone(&Utc) - now).num_seconds();
        if until <= 0 || until > offset * 60 {
            continue;
        }
        let sid = stable_id(&o.lesson.lesson_key);
        if was_sent(c, "lesson", sid, offset, &o.starts_at)? {
            continue;
        }
        let l = &o.lesson;
        let name = match subject_name(c, l.subject_id)? {
            Some(s) => s,
            None => l.name.clone(),
        };
        let mut body = vec![];
        match (&l.room, &l.url) {
            (Some(r), _) => body.push(format!("Аудиторія {r}")),
            (None, Some(_)) => body.push("Онлайн".to_string()),
            _ => {}
        }
        if let Some(t) = &l.lecturer {
            body.push(t.clone());
        }
        out.push(Pending {
            source: "lesson".into(),
            id: sid,
            due_at: o.starts_at.clone(),
            title: format!("Пара через {}: {} ({})", format_left(until), name, lesson_kind_short(&l.kind)),
            body: if body.is_empty() { format!("Початок о {}", l.start) } else { body.join(", ") },
            entered: vec![offset],
        });
    }
    Ok(out)
}

// ---- Session (exams / credits) ----

fn exam_kind_label(kind: &str) -> &'static str {
    match kind {
        "exam" => "Екзамен",
        "credit" => "Залік",
        "consultation" => "Консультація",
        _ => "Іспит/залік",
    }
}

/// A retake comes without a type, so it is named for what it is.
pub(crate) fn exam_event_label(e: &schedule::exams::Exam) -> &'static str {
    if e.retake && e.kind == "unknown" {
        "Перескладання"
    } else {
        exam_kind_label(&e.kind)
    }
}

/// "21.12 12:20" (Kyiv), or "21.12" when the API gave only a date.
fn exam_when(starts_at: &str, has_time: bool) -> String {
    let Ok(d) = DateTime::parse_from_rfc3339(starts_at) else { return String::new() };
    let k = d.with_timezone(&chrono_tz::Europe::Kyiv);
    if has_time { k.format("%d.%m %H:%M").to_string() } else { k.format("%d.%m").to_string() }
}

fn exam_label(c: &Connection, e: &schedule::exams::Exam) -> AppResult<String> {
    Ok(subject_name(c, e.subject_id)?
        .or_else(|| e.short_name.clone())
        .unwrap_or_else(|| e.discipline.clone()))
}

/// Exam reminders with the same offsets as deadlines (by default a day and three hours before).
/// Deduplicated by exam row id + start time; a moved exam is announced again.
pub fn collect_exams_due(c: &Connection, now: DateTime<Utc>) -> AppResult<Vec<Pending>> {
    let s = settings::get_notification_settings_db(c)?;
    if !s.enabled || s.offsets_min.is_empty() {
        return Ok(vec![]);
    }
    let mut offsets = s.offsets_min;
    offsets.sort_unstable();

    let mut out = vec![];
    for e in schedule::exams::view(c, now)?.exams {
        if e.status != "active" {
            continue;
        }
        let Some(starts) = e.starts_at.clone() else { continue };
        let Ok(due) = DateTime::parse_from_rfc3339(&starts) else { continue };
        let remaining = (due.with_timezone(&Utc) - now).num_seconds();
        if remaining <= 0 {
            continue;
        }
        let entered: Vec<i64> = offsets.iter().copied().filter(|o| o * 60 >= remaining).collect();
        let Some(&tightest) = entered.first() else { continue };
        if was_sent(c, "exam", e.id, tightest, &starts)? {
            continue;
        }
        let mut body = vec![format!("Залишилось {}", format_left(remaining))];
        if e.has_time {
            body.push(exam_when(&starts, true)[6..].to_string());
        }
        if let Some(r) = &e.room {
            body.push(format!("ауд. {r}"));
        }
        out.push(Pending {
            source: "exam".into(),
            id: e.id,
            due_at: starts,
            title: format!("{}: {}", exam_event_label(&e), exam_label(c, &e)?),
            body: body.join(" · "),
            entered,
        });
    }
    Ok(out)
}

/// «З'явився розклад сесії» (once per publication) and «Розклад сесії змінено» (once per change).
pub fn collect_exam_notices(c: &Connection, now: DateTime<Utc>) -> AppResult<Vec<Pending>> {
    if !settings::get_notification_settings_db(c)?.enabled {
        return Ok(vec![]);
    }
    let v = schedule::exams::view(c, now)?;
    let mut out = vec![];
    // only what the user sees: a session of hidden disciplines alone is not announced
    if let (schedule::exams::ExamsState::Published, Some(at), false) = (v.meta.state, v.meta.published_at.clone(), v.exams.is_empty()) {
        if !was_sent(c, "exam_notice", 1, 0, &at)? {
            out.push(Pending {
                source: "exam_notice".into(),
                id: 1,
                due_at: at,
                title: "З'явився розклад сесії".into(),
                body: "Дивіться в розділі «Розклад» → «Сесія».".into(),
                entered: vec![0],
            });
        }
    }
    for e in &v.exams {
        let Some(at) = e.changed_at.clone() else { continue };
        let fresh = DateTime::parse_from_rfc3339(&at).is_ok_and(|d| now - d.with_timezone(&Utc) < Duration::hours(24));
        if !fresh || was_sent(c, "exam_changed", e.id, 0, &at)? {
            continue;
        }
        let what = match (&e.status[..], &e.starts_at) {
            ("cancelled", _) => "скасовано".to_string(),
            (_, Some(s)) => format!("тепер {}", exam_when(s, e.has_time)),
            _ => "змінено".to_string(),
        };
        out.push(Pending {
            source: "exam_changed".into(),
            id: e.id,
            due_at: at,
            title: "Розклад сесії змінено".into(),
            body: format!("{}: {what}", exam_label(c, e)?),
            entered: vec![0],
        });
    }
    Ok(out)
}

pub fn mark_sent(c: &Connection, p: &Pending) -> AppResult<()> {
    for o in &p.entered {
        c.execute(
            "INSERT OR IGNORE INTO notifications_sent (source, source_id, offset_min, due_at, sent_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![p.source, p.id, o, p.due_at, now_iso()],
        )?;
    }
    Ok(())
}

fn prune(c: &Connection, now: DateTime<Utc>) -> AppResult<()> {
    let cutoff = (now - Duration::days(30)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    // the «З'явився розклад сесії» record must outlive the cutoff, or the notice would come back
    c.execute("DELETE FROM notifications_sent WHERE due_at < ?1 AND source <> 'exam_notice'", [cutoff])?;
    Ok(())
}

fn tick(app: &AppHandle) {
    let db = app.state::<Db>();
    let now = crate::clock::now();
    let pending = match db.with(|c| {
        let mut p = collect_due(c, now)?;
        p.extend(collect_lessons_due(c, now)?);
        p.extend(collect_exams_due(c, now)?);
        p.extend(collect_exam_notices(c, now)?);
        Ok(p)
    }) {
        Ok(p) => p,
        Err(e) => return log::error!("notifier: {e}"),
    };
    for p in pending {
        match app.notification().builder().title(&p.title).body(&p.body).show() {
            Ok(()) => {
                log::info!("notification sent: {}", p.title);
                if let Err(e) = db.with(|c| mark_sent(c, &p)) {
                    log::error!("notifier: {e}");
                }
            }
            Err(e) => log::error!("notification failed: {e}"),
        }
    }
    if let Err(e) = db.with(|c| prune(c, now)) {
        log::error!("notifier: {e}");
    }
    match db.with(|c| crate::tray::status_line(c, now)) {
        Ok(line) => crate::tray::set_status(app, &line),
        Err(e) => log::error!("tray status: {e}"),
    }
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || loop {
        tick(&app);
        std::thread::sleep(std::time::Duration::from_secs(60));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{commands::{assignments, subjects}, db::test_conn, models::{ManualDeadlineInput, NotificationSettings}};

    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    fn manual(c: &Connection, due: &str) -> i64 {
        deadlines::create_manual_db(c, &ManualDeadlineInput { subject_id: None, title: "Квиз".into(), due_at: due.into() })
            .unwrap()
            .id
    }

    #[test]
    fn format_left_units() {
        assert_eq!(format_left(30), "менше хвилини");
        assert_eq!(format_left(45 * 60), "45 хв");
        assert_eq!(format_left(3 * 3600 + 5 * 60), "3 год 5 хв");
        assert_eq!(format_left(24 * 3600), "1 д");
        assert_eq!(format_left(26 * 3600), "1 д 2 год");
    }

    #[test]
    fn nothing_before_window_and_after_deadline() {
        let c = test_conn();
        manual(&c, "2026-12-10T12:00:00Z");
        assert!(collect_due(&c, at("2026-12-07T12:00:00Z")).unwrap().is_empty()); // 3 days left
        assert!(collect_due(&c, at("2026-12-10T12:00:01Z")).unwrap().is_empty()); // overdue
    }

    #[test]
    fn day_then_three_hours_each_once() {
        let c = test_conn();
        let id = manual(&c, "2026-12-10T12:00:00Z");

        let p = collect_due(&c, at("2026-12-09T11:00:00Z")).unwrap(); // 25h left: not reached yet
        assert!(p.is_empty());

        let p = collect_due(&c, at("2026-12-09T12:00:00Z")).unwrap(); // exactly 24h
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].id, id);
        assert_eq!(p[0].title, "Дедлайн: Квиз");
        assert_eq!(p[0].body, "Залишилось 1 д");
        mark_sent(&c, &p[0]).unwrap();
        assert!(collect_due(&c, at("2026-12-09T13:00:00Z")).unwrap().is_empty()); // not repeated

        let p = collect_due(&c, at("2026-12-10T09:00:00Z")).unwrap(); // 3h left
        assert_eq!(p.len(), 1);
        mark_sent(&c, &p[0]).unwrap();
        assert!(collect_due(&c, at("2026-12-10T10:00:00Z")).unwrap().is_empty());
    }

    #[test]
    fn late_created_deadline_gets_one_notification() {
        let c = test_conn();
        manual(&c, "2026-12-10T12:00:00Z");
        let now = at("2026-12-10T10:00:00Z"); // 2h left: both 1d and 3h windows reached
        let p = collect_due(&c, now).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].entered, vec![180, 1440]);
        mark_sent(&c, &p[0]).unwrap();
        assert!(collect_due(&c, now).unwrap().is_empty());
    }

    #[test]
    fn moved_deadline_notifies_again_and_done_is_skipped() {
        let c = test_conn();
        let id = manual(&c, "2026-12-10T12:00:00Z");
        let now = at("2026-12-10T10:00:00Z");
        mark_sent(&c, &collect_due(&c, now).unwrap()[0]).unwrap();

        deadlines::update_manual_db(&c, id, &ManualDeadlineInput { subject_id: None, title: "Квиз".into(), due_at: "2026-12-10T12:30:00Z".into() }).unwrap();
        assert_eq!(collect_due(&c, now).unwrap().len(), 1);

        deadlines::set_manual_done_db(&c, id, true).unwrap();
        assert!(collect_due(&c, now).unwrap().is_empty());
    }

    #[test]
    fn disabled_and_custom_offsets() {
        let c = test_conn();
        manual(&c, "2026-12-10T12:00:00Z");
        let now = at("2026-12-10T11:30:00Z");
        settings::set_notification_settings_db(&c, &NotificationSettings { enabled: false, offsets_min: vec![60], ..Default::default() }).unwrap();
        assert!(collect_due(&c, now).unwrap().is_empty());
        settings::set_notification_settings_db(&c, &NotificationSettings { enabled: true, offsets_min: vec![60], ..Default::default() }).unwrap();
        assert_eq!(collect_due(&c, now).unwrap().len(), 1);
    }

    const FIXTURE: &str = include_str!("../tests/fixtures/lessons_sample.json");

    /// ТС-01, Mon 07.12.2026 (week 1): first class is АСД practice at 12:20 Kyiv = 10:20Z.
    fn with_schedule() -> Connection {
        let c = test_conn();
        let today = schedule::weeks::parse_date("2026-12-05").unwrap();
        schedule::store::save_schedule(&c, 990001, "ТС-01", FIXTURE, Some(2), today).unwrap();
        c
    }

    fn first_monday_class(c: &Connection) -> schedule::Occurrence {
        let d = schedule::weeks::parse_date("2026-12-07").unwrap();
        let ls = schedule::store::lessons(c).unwrap();
        let anchor = schedule::store::meta(c).unwrap().week1_monday.as_deref().and_then(schedule::weeks::parse_date);
        schedule::occurrences::between(&ls, d, d, anchor).remove(0)
    }

    #[test]
    fn class_reminder_once_inside_window() {
        let c = with_schedule();
        let o = first_monday_class(&c);
        let start = at(&o.starts_at);
        assert!(collect_lessons_due(&c, start - Duration::minutes(11)).unwrap().is_empty()); // too early
        let p = collect_lessons_due(&c, start - Duration::minutes(10)).unwrap();
        assert_eq!(p.len(), 1);
        assert!(p[0].title.starts_with("Пара через 10 хв: "), "{}", p[0].title);
        mark_sent(&c, &p[0]).unwrap();
        assert!(collect_lessons_due(&c, start - Duration::minutes(5)).unwrap().is_empty()); // no repeat
        assert!(collect_lessons_due(&c, start + Duration::minutes(1)).unwrap().is_empty()); // already started
    }

    #[test]
    fn class_reminder_not_repeated_after_schedule_refresh() {
        let c = with_schedule();
        let o = first_monday_class(&c);
        let now = at(&o.starts_at) - Duration::minutes(8);
        mark_sent(&c, &collect_lessons_due(&c, now).unwrap()[0]).unwrap();
        let today = schedule::weeks::parse_date("2026-12-05").unwrap();
        schedule::store::save_schedule(&c, 990001, "ТС-01", FIXTURE, Some(2), today).unwrap(); // new row ids
        assert!(collect_lessons_due(&c, now).unwrap().is_empty());
    }

    #[test]
    fn class_reminder_settings_and_subject_label() {
        let c = with_schedule();
        let o = first_monday_class(&c);
        let start = at(&o.starts_at);
        let mut s = NotificationSettings { lessons_enabled: false, ..Default::default() };
        settings::set_notification_settings_db(&c, &s).unwrap();
        assert!(collect_lessons_due(&c, start - Duration::minutes(5)).unwrap().is_empty());

        s.lessons_enabled = true;
        s.lesson_offset_min = 30;
        settings::set_notification_settings_db(&c, &s).unwrap();
        let mut sub = subjects::sample("Алгоритми та структури даних");
        sub.short_name = Some("АСД".into());
        let subj = subjects::create_db(&c, &sub).unwrap();
        schedule::store::bind_discipline(&c, &o.lesson.name, Some(subj.id)).unwrap();
        schedule::store::set_override(&c, &o.lesson.lesson_key, Some("304-18"), None).unwrap();

        let p = collect_lessons_due(&c, start - Duration::minutes(25)).unwrap();
        assert_eq!(p[0].title, "Пара через 25 хв: АСД (прак)");
        assert!(p[0].body.starts_with("Аудиторія 304-18"), "{}", p[0].body);
    }

    #[test]
    fn stable_id_is_deterministic() {
        assert_eq!(stable_id("a|lec|"), stable_id("a|lec|"));
        assert_ne!(stable_id("a|lec|"), stable_id("a|prac|"));
        assert!(stable_id("x") >= 0);
    }

    // ---- session ----

    const EXAMS: &str = r#"[{"id":"e1","date":"2026-12-21T12:20:00","subject":"Алгоритми та структури даних","room":"304-18"}]"#;

    fn exams_fetch(c: &Connection, body: &str, now: DateTime<Utc>) {
        let f = schedule::exams::ExamsFetch {
            group_id: 990001,
            kind: schedule::exams::FetchKind::Ok,
            http_status: Some(200),
            body: Some(body.into()),
            error: None,
        };
        schedule::exams::save_fetch(c, &f, now).unwrap();
    }

    #[test]
    fn exam_reminders_day_then_three_hours_each_once() {
        let c = test_conn();
        let mut sub = subjects::sample("Алгоритми та структури даних");
        sub.short_name = Some("АСД".into());
        subjects::create_db(&c, &sub).unwrap();
        exams_fetch(&c, EXAMS, at("2026-12-10T08:00:00Z")); // exam: 21.12 10:20Z

        assert!(collect_exams_due(&c, at("2026-12-20T09:00:00Z")).unwrap().is_empty()); // 25h left
        let p = collect_exams_due(&c, at("2026-12-20T10:20:00Z")).unwrap(); // exactly a day
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].title, "Іспит/залік: АСД");
        assert_eq!(p[0].body, "Залишилось 1 д · 12:20 · ауд. 304-18");
        mark_sent(&c, &p[0]).unwrap();
        assert!(collect_exams_due(&c, at("2026-12-20T20:00:00Z")).unwrap().is_empty()); // no repeat
        let p = collect_exams_due(&c, at("2026-12-21T07:30:00Z")).unwrap(); // 2h50m left
        assert_eq!(p.len(), 1);
        mark_sent(&c, &p[0]).unwrap();
        assert!(collect_exams_due(&c, at("2026-12-21T08:00:00Z")).unwrap().is_empty());
        assert!(collect_exams_due(&c, at("2026-12-21T10:21:00Z")).unwrap().is_empty()); // over
    }

    #[test]
    fn exam_reminders_survive_a_refresh_and_follow_a_move() {
        let c = test_conn();
        exams_fetch(&c, EXAMS, at("2026-12-10T08:00:00Z"));
        let now = at("2026-12-21T08:00:00Z");
        mark_sent(&c, &collect_exams_due(&c, now).unwrap()[0]).unwrap();
        exams_fetch(&c, EXAMS, at("2026-12-20T08:00:00Z")); // refresh with the same data: same row, no repeat
        assert!(collect_exams_due(&c, now).unwrap().is_empty());
        exams_fetch(&c, &EXAMS.replace("12:20", "14:00"), at("2026-12-20T09:00:00Z")); // moved
        assert_eq!(collect_exams_due(&c, now).unwrap().len(), 1);
    }

    #[test]
    fn exam_reminders_skip_cancelled_and_disabled() {
        let c = test_conn();
        exams_fetch(&c, EXAMS, at("2026-12-10T08:00:00Z"));
        let now = at("2026-12-21T08:00:00Z");
        settings::set_notification_settings_db(&c, &NotificationSettings { enabled: false, offsets_min: vec![1440], ..Default::default() }).unwrap();
        assert!(collect_exams_due(&c, now).unwrap().is_empty());
        assert!(collect_exam_notices(&c, now).unwrap().is_empty());
        settings::set_notification_settings_db(&c, &NotificationSettings { enabled: true, offsets_min: vec![1440], ..Default::default() }).unwrap();
        assert_eq!(collect_exams_due(&c, now).unwrap().len(), 1);
        exams_fetch(&c, "[{\"subject\":\"Інша\",\"date\":\"2026-12-30 10:00\"}]", at("2026-12-20T08:00:00Z")); // first one vanished → cancelled
        assert!(collect_exams_due(&c, now).unwrap().is_empty());
    }

    #[test]
    fn session_appeared_notice_is_sent_once_and_never_again() {
        let c = test_conn();
        exams_fetch(&c, "[]", at("2026-12-01T08:00:00Z"));
        assert!(collect_exam_notices(&c, at("2026-12-01T09:00:00Z")).unwrap().is_empty()); // nothing yet
        exams_fetch(&c, EXAMS, at("2026-12-10T08:00:00Z"));
        let p = collect_exam_notices(&c, at("2026-12-10T08:01:00Z")).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].title, "З'явився розклад сесії");
        mark_sent(&c, &p[0]).unwrap();
        exams_fetch(&c, EXAMS, at("2026-12-11T08:00:00Z"));
        assert!(collect_exam_notices(&c, at("2026-12-11T08:01:00Z")).unwrap().is_empty());
        // not even after the usual cleanup of old records
        prune(&c, at("2027-03-01T00:00:00Z")).unwrap();
        assert!(collect_exam_notices(&c, at("2027-03-01T00:01:00Z")).unwrap().is_empty());
    }

    #[test]
    fn session_changed_notice_once_per_change() {
        let c = test_conn();
        exams_fetch(&c, EXAMS, at("2026-12-10T08:00:00Z"));
        mark_sent(&c, &collect_exam_notices(&c, at("2026-12-10T08:01:00Z")).unwrap()[0]).unwrap(); // the «appeared» one
        exams_fetch(&c, &EXAMS.replace("12:20", "14:00"), at("2026-12-12T08:00:00Z"));
        let p = collect_exam_notices(&c, at("2026-12-12T08:01:00Z")).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].title.as_str(), p[0].body.as_str()), ("Розклад сесії змінено", "Алгоритми та структури даних: тепер 21.12 14:00"));
        mark_sent(&c, &p[0]).unwrap();
        assert!(collect_exam_notices(&c, at("2026-12-12T08:02:00Z")).unwrap().is_empty());
        assert!(collect_exam_notices(&c, at("2026-12-14T08:00:00Z")).unwrap().is_empty(), "too old to announce");
    }

    #[test]
    fn assignment_message_with_subject() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("Алгоритми")).unwrap();
        assignments::create_db(&c, &assignments::sample(s.id, Some("2026-12-10T12:00:00Z"))).unwrap();
        let p = collect_due(&c, at("2026-12-10T10:00:00Z")).unwrap();
        assert_eq!(p[0].title, "Дедлайн: Лабораторна №1 - Тема");
        assert_eq!(p[0].body, "Алгоритми · Залишилось 2 год");
    }
}
