//! «Експорт у календар»: the user's classes and session as an iCalendar file (RFC 5545) for Google and
//! Apple Calendar. Every real class is its own VEVENT (no RRULE): alternating weeks, classes on a few
//! dates only and own classes all come out right. Times are written in UTC (`Z`), so no VTIMEZONE is
//! needed and the switch to summer / winter time is already in the numbers.

use super::{
    exams::{self, Exam},
    occurrences, store, weeks, Lesson, PAIR_MINUTES,
};
use crate::{
    error::{AppError, AppResult},
    notifier,
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use chrono_tz::Europe::Kyiv;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// Reminders a class may get, in minutes (none is also allowed). Same list as `LESSON_REMINDERS` in src/lib/calendarExport.ts.
pub const LESSON_REMINDERS: [i64; 5] = [5, 10, 15, 30, 60];
/// A session event is announced a day and an hour before.
const SESSION_REMINDERS: [i64; 2] = [24 * 60, 60];
/// The farthest end of the range: a year is more than a semester.
const MAX_DAYS: i64 = 366;
/// RFC 5545: lines longer than 75 octets are folded.
const LINE_OCTETS: usize = 75;
pub const FILE_NAME: &str = "kpi-hub-rozklad.ics";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub lessons: bool,
    pub session: bool,
    /// Minutes before a class; None for no reminder.
    pub lesson_reminder: Option<i64>,
    /// Last day of the classes, "YYYY-MM-DD" (Kyiv). The first one is today.
    pub until: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Built {
    pub text: String,
    pub events: usize,
}

#[derive(Debug, Clone, PartialEq)]
enum When {
    Timed { start: DateTime<Utc>, end: DateTime<Utc> },
    /// The API gave only the date.
    AllDay(NaiveDate),
}

#[derive(Debug, Clone, PartialEq)]
struct Event {
    uid: String,
    when: When,
    summary: String,
    description: String,
    url: Option<String>,
    /// Minutes before the start.
    reminders: Vec<i64>,
}

fn lesson_kind_label(kind: &str) -> &'static str {
    match kind {
        "lec" => "Лекція",
        "prac" => "Практика",
        "lab" => "Лабораторна",
        _ => "Заняття",
    }
}

/// The same for every export of the same class on the same day: a new import updates the event
/// where the calendar can. Not the row id: KPI rows are replaced on every schedule refresh.
fn lesson_uid(l: &Lesson, date: &str) -> String {
    let key = format!("{}|{}", l.lesson_key, l.start);
    format!("lesson-{:x}-{}@kpi-hub", notifier::stable_id(&key), date.replace('-', ""))
}

/// Events for the classes between two Kyiv dates; `name` gives the subject's name for a bound class.
fn lesson_events(
    lessons: &[Lesson],
    from: NaiveDate,
    to: NaiveDate,
    week1_monday: Option<NaiveDate>,
    reminder: Option<i64>,
    name: &dyn Fn(&Lesson) -> String,
) -> Vec<Event> {
    occurrences::between(lessons, from, to, week1_monday)
        .into_iter()
        .filter_map(|o| {
            let start = DateTime::parse_from_rfc3339(&o.starts_at).ok()?.with_timezone(&Utc);
            let l = &o.lesson;
            let mut description = vec![lesson_kind_label(&l.kind).to_string()];
            description.extend(l.lecturer.clone());
            Some(Event {
                uid: lesson_uid(l, &o.date),
                when: When::Timed { start, end: start + Duration::minutes(PAIR_MINUTES) },
                summary: name(l),
                description: description.join("\n"),
                url: l.url.clone(),
                reminders: reminder.into_iter().collect(),
            })
        })
        .collect()
}

/// Events for the active session entries from `from` on (the range of the classes does not cut them).
fn exam_events(list: &[Exam], from: NaiveDate, name: &dyn Fn(&Exam) -> String) -> Vec<Event> {
    list.iter()
        .filter(|e| e.status == "active")
        .filter_map(|e| {
            let start = DateTime::parse_from_rfc3339(e.starts_at.as_deref()?).ok()?.with_timezone(&Utc);
            let day = start.with_timezone(&Kyiv).date_naive();
            if day < from {
                return None;
            }
            let label = notifier::exam_event_label(e);
            let mut description = vec![label.to_string()];
            if e.retake && label != "Перескладання" {
                description.push("Перескладання".into());
            }
            description.extend(e.lecturer.clone());
            let (when, reminders) = if e.has_time {
                (When::Timed { start, end: start + Duration::minutes(PAIR_MINUTES) }, SESSION_REMINDERS.to_vec())
            } else {
                // an hour before midnight says nothing: only the day before
                (When::AllDay(day), vec![SESSION_REMINDERS[0]])
            };
            Some(Event {
                uid: format!("exam-{}@kpi-hub", e.id),
                when,
                summary: format!("{label}: {}", name(e)),
                description: description.join("\n"),
                url: None,
                reminders,
            })
        })
        .collect()
}

/// TEXT value: backslash, semicolon, comma and line breaks are escaped.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// One content line, folded at 75 octets without cutting a UTF-8 character, ended by CRLF.
fn fold(line: &str, out: &mut String) {
    let mut used = 0;
    for ch in line.chars() {
        let n = ch.len_utf8();
        if used + n > LINE_OCTETS {
            out.push_str("\r\n ");
            used = 1; // the leading space counts
        }
        out.push(ch);
        used += n;
    }
    out.push_str("\r\n");
}

fn utc(d: DateTime<Utc>) -> String {
    d.format("%Y%m%dT%H%M%SZ").to_string()
}

/// `-PT10M`, `-PT1H`, `-P1D`.
fn trigger(minutes: i64) -> String {
    match minutes {
        m if m % (24 * 60) == 0 => format!("-P{}D", m / (24 * 60)),
        m if m % 60 == 0 => format!("-PT{}H", m / 60),
        m => format!("-PT{m}M"),
    }
}

fn render(events: &[Event], stamp: DateTime<Utc>) -> String {
    let mut lines: Vec<String> = vec![
        "BEGIN:VCALENDAR".into(),
        "VERSION:2.0".into(),
        "PRODID:-//KPI Hub//Rozklad//UK".into(),
        "CALSCALE:GREGORIAN".into(),
        "METHOD:PUBLISH".into(),
        "X-WR-CALNAME:КПІ Хаб".into(),
    ];
    for e in events {
        lines.push("BEGIN:VEVENT".into());
        lines.push(format!("UID:{}", e.uid));
        lines.push(format!("DTSTAMP:{}", utc(stamp)));
        match &e.when {
            When::Timed { start, end } => {
                lines.push(format!("DTSTART:{}", utc(*start)));
                lines.push(format!("DTEND:{}", utc(*end)));
            }
            When::AllDay(d) => {
                lines.push(format!("DTSTART;VALUE=DATE:{}", d.format("%Y%m%d")));
                lines.push(format!("DTEND;VALUE=DATE:{}", (*d + Duration::days(1)).format("%Y%m%d")));
            }
        }
        lines.push(format!("SUMMARY:{}", escape(&e.summary)));
        if !e.description.is_empty() {
            lines.push(format!("DESCRIPTION:{}", escape(&e.description)));
        }
        if let Some(u) = &e.url {
            // URI value: not escaped, but a line break would end the property
            lines.push(format!("URL:{}", u.replace(['\r', '\n'], "")));
        }
        for m in &e.reminders {
            lines.push("BEGIN:VALARM".into());
            lines.push("ACTION:DISPLAY".into());
            lines.push(format!("DESCRIPTION:{}", escape(&e.summary)));
            lines.push(format!("TRIGGER:{}", trigger(*m)));
            lines.push("END:VALARM".into());
        }
        lines.push("END:VEVENT".into());
    }
    lines.push("END:VCALENDAR".into());
    let mut out = String::new();
    for l in &lines {
        fold(l, &mut out);
    }
    out
}

fn subject_name(c: &Connection, id: Option<i64>) -> AppResult<Option<String>> {
    let Some(id) = id else { return Ok(None) };
    Ok(c.query_row("SELECT COALESCE(NULLIF(short_name, ''), name) FROM subjects WHERE id=?1", [id], |r| r.get(0)).optional()?)
}

/// Checks the options against today (Kyiv).
fn range(o: &Options, today: NaiveDate) -> AppResult<NaiveDate> {
    if !o.lessons && !o.session {
        return Err(AppError::Rejected("Оберіть заняття, сесію або обидва.".into()));
    }
    if let Some(m) = o.lesson_reminder {
        if !LESSON_REMINDERS.contains(&m) {
            return Err(AppError::Invalid(format!("bad reminder {m}")));
        }
    }
    let until = weeks::parse_date(&o.until).ok_or_else(|| AppError::Rejected("Вкажіть дату кінця.".into()))?;
    if o.lessons && until < today {
        return Err(AppError::Rejected("Дата кінця не може бути раніше за сьогодні.".into()));
    }
    if (until - today).num_days() > MAX_DAYS {
        return Err(AppError::Rejected("Можна експортувати не більше ніж на рік уперед.".into()));
    }
    Ok(until)
}

/// The file for the options; classes only from the user's schedule (hidden disciplines are left out
/// by `store::lessons`, own classes and their links are in).
pub fn build(c: &Connection, o: &Options, now: DateTime<Utc>) -> AppResult<Built> {
    let today = occurrences::kyiv_today(now);
    let until = range(o, today)?;
    let mut events = vec![];
    if o.lessons {
        let anchor = store::meta(c)?.week1_monday.as_deref().and_then(weeks::parse_date);
        let lessons = store::lessons(c)?;
        let mut names = std::collections::HashMap::new();
        for l in &lessons {
            if let Some(id) = l.subject_id {
                if let Some(n) = subject_name(c, Some(id))? {
                    names.insert(id, n);
                }
            }
        }
        let name = |l: &Lesson| l.subject_id.and_then(|id| names.get(&id).cloned()).unwrap_or_else(|| l.name.clone());
        events.extend(lesson_events(&lessons, today, until, anchor, o.lesson_reminder, &name));
    }
    if o.session {
        let list = exams::view(c, now)?.exams;
        let mut names = std::collections::HashMap::new();
        for e in &list {
            if let Some(id) = e.subject_id {
                if let Some(n) = subject_name(c, Some(id))? {
                    names.insert(id, n);
                }
            }
        }
        let name = |e: &Exam| {
            e.subject_id
                .and_then(|id| names.get(&id).cloned())
                .or_else(|| e.short_name.clone())
                .unwrap_or_else(|| e.discipline.clone())
        };
        events.extend(exam_events(&list, today, &name));
    }
    if events.is_empty() {
        return Err(AppError::Rejected("У вибраному проміжку немає ні занять, ні подій сесії.".into()));
    }
    Ok(Built { text: render(&events, now), events: events.len() })
}

#[cfg(test)]
mod tests;
