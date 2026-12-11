use super::*;
use crate::{
    commands::subjects,
    db::test_conn,
    schedule::{occurrences::lesson, ManualLessonInput},
};

fn d(s: &str) -> NaiveDate {
    weeks::parse_date(s).unwrap()
}
fn at(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}
fn plain(l: &Lesson) -> String {
    l.name.clone()
}
/// Week 1 starts on Monday 2026-11-30.
const W1: &str = "2026-11-30";

fn exam(id: i64, kind: &str, starts_at: &str, has_time: bool) -> Exam {
    Exam {
        id,
        source: "kpi".into(),
        discipline: "Вища математика".into(),
        short_name: None,
        kind: kind.into(),
        starts_at: Some(starts_at.into()),
        has_time,
        date_raw: String::new(),
        room: Some("301".into()),
        lecturer: Some("Петренко П. П.".into()),
        retake: false,
        status: "active".into(),
        changed_at: None,
        changed: false,
        prev_starts_at: None,
        prev_room: None,
        subject_id: None,
        days_left: None,
        upcoming: true,
    }
}

/// The unfolded content lines.
fn unfold(text: &str) -> Vec<String> {
    text.replace("\r\n ", "").split("\r\n").filter(|l| !l.is_empty()).map(String::from).collect()
}

fn events(lines: &[String]) -> Vec<Vec<String>> {
    let mut out = vec![];
    let mut cur: Option<Vec<String>> = None;
    for l in lines {
        match l.as_str() {
            "BEGIN:VEVENT" => cur = Some(vec![]),
            "END:VEVENT" => out.push(cur.take().unwrap()),
            _ => {
                if let Some(c) = cur.as_mut() {
                    c.push(l.clone())
                }
            }
        }
    }
    out
}

fn prop<'a>(ev: &'a [String], name: &str) -> Option<&'a str> {
    ev.iter().find_map(|l| l.strip_prefix(&format!("{name}:")))
}

#[test]
fn the_file_is_crlf_folded_at_75_octets_and_escaped() {
    let mut l = lesson(1, 1, 1, "08:30", "Теорія ймовірностей, математична статистика; і ще дуже довга назва дисципліни", &[]);
    l.lecturer = Some("Іваненко І. І.".into());
    let ev = lesson_events(&[l], d(W1), d(W1), Some(d(W1)), Some(10), &plain);
    let text = render(&ev, at("2026-12-01T10:00:00Z"));
    assert!(text.starts_with("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n"));
    assert!(text.ends_with("END:VCALENDAR\r\n"));
    // no bare LF, and no physical line over 75 octets
    assert!(!text.replace("\r\n", "").contains('\n'));
    for line in text.split("\r\n") {
        assert!(line.len() <= 75, "{} octets: {line}", line.len());
    }
    // folding never splits a Cyrillic letter (the text is valid UTF-8 at every line)
    assert!(text.split("\r\n").all(|l| std::str::from_utf8(l.as_bytes()).is_ok()));
    let lines = unfold(&text);
    let e = &events(&lines)[0];
    assert_eq!(prop(e, "SUMMARY"), Some("Теорія ймовірностей\\, математична статистика\\; і ще дуже довга назва дисципліни"));
    assert_eq!(prop(e, "DESCRIPTION"), Some("Лекція\\nІваненко І. І."));
    assert_eq!(escape("a\\b"), "a\\\\b");
}

#[test]
fn every_real_date_is_its_own_event_with_a_stable_uid() {
    // week 1 Monday and week 2 Wednesday; a lab on two dates only
    let mon = lesson(1, 1, 1, "08:30", "Фізика", &[]);
    let wed = lesson(2, 2, 3, "10:25", "Хімія", &[]);
    let lab = lesson(3, 1, 5, "12:20", "Лаба", &["2026-12-04", "2026-12-18"]);
    let all = [mon.clone(), wed, lab];
    let ev = lesson_events(&all, d(W1), d("2026-12-27"), Some(d(W1)), None, &plain);
    let starts = |name: &str| -> Vec<String> {
        ev.iter().filter(|e| e.summary == name).map(|e| match e.when { When::Timed { start, .. } => utc(start), _ => unreachable!() }).collect()
    };
    // winter time: 08:30 Kyiv = 06:30Z
    assert_eq!(starts("Фізика"), ["20261130T063000Z", "20261214T063000Z"]); // weeks 1 only
    assert_eq!(starts("Хімія"), ["20261209T082500Z", "20261223T082500Z"]); // weeks 2 only
    assert_eq!(starts("Лаба"), ["20261204T102000Z", "20261218T102000Z"]); // its dates only
    assert!(ev.iter().all(|e| e.reminders.is_empty()));
    // no RRULE anywhere
    assert!(!render(&ev, at("2026-12-01T10:00:00Z")).contains("RRULE"));
    // the UID depends on the class and the date, not on the row id (KPI rows are replaced on refresh)
    let mut renumbered = mon.clone();
    renumbered.id = 99;
    let again = lesson_events(&[renumbered], d(W1), d("2026-12-27"), Some(d(W1)), None, &plain);
    let uids = |v: &[Event], name: &str| v.iter().filter(|e| e.summary == name).map(|e| e.uid.clone()).collect::<Vec<_>>();
    assert_eq!(uids(&again, "Фізика"), uids(&ev, "Фізика"));
    let all_uids: std::collections::HashSet<_> = ev.iter().map(|e| e.uid.clone()).collect();
    assert_eq!(all_uids.len(), ev.len());
    assert!(ev[0].uid.ends_with("-20261130@kpi-hub"));
}

#[test]
fn the_range_is_inclusive_at_both_ends() {
    let daily: Vec<Lesson> = (1..=6).map(|day| lesson(day, 1, day, "08:30", "Пара", &[])).collect();
    let ev = lesson_events(&daily, d("2026-12-01"), d("2026-12-03"), Some(d(W1)), None, &plain);
    assert_eq!(ev.len(), 3); // Tue, Wed, Thu of week 1
    assert!(lesson_events(&daily, d("2026-12-07"), d("2026-12-13"), Some(d(W1)), None, &plain).is_empty()); // week 2
}

#[test]
fn summer_and_winter_time_are_in_the_utc_numbers() {
    // Kyiv: summer time ends on the last Sunday of October (25.10.2026) and starts on the last Sunday of March (28.03.2027)
    let mon = lesson(1, 1, 1, "08:30", "Фізика", &["2026-10-19", "2026-10-26", "2027-03-22", "2027-03-29"]);
    let ev = lesson_events(&[mon], d("2026-10-01"), d("2027-04-30"), None, None, &plain);
    let got: Vec<_> = ev.iter().map(|e| match e.when { When::Timed { start, end } => (utc(start), utc(end)), _ => unreachable!() }).collect();
    assert_eq!(
        got,
        [
            ("20261019T053000Z".into(), "20261019T070500Z".into()), // summer, UTC+3
            ("20261026T063000Z".into(), "20261026T080500Z".into()), // winter, UTC+2
            ("20270322T063000Z".into(), "20270322T080500Z".into()),
            ("20270329T053000Z".into(), "20270329T070500Z".into()),
        ]
    );
}

#[test]
fn reminders_are_alarms_with_the_chosen_offsets() {
    assert_eq!([5, 10, 15, 30, 60, 24 * 60].map(trigger), ["-PT5M", "-PT10M", "-PT15M", "-PT30M", "-PT1H", "-P1D"]);
    let mut l = lesson(1, 1, 1, "08:30", "Фізика", &[]);
    l.url = Some("https://meet.example/abc?x=1,2".into());
    let ev = lesson_events(&[l], d(W1), d(W1), Some(d(W1)), Some(15), &plain);
    let lines = unfold(&render(&ev, at("2026-12-01T10:00:00Z")));
    assert_eq!(lines.iter().filter(|l| *l == "BEGIN:VALARM").count(), 1);
    assert!(lines.contains(&"TRIGGER:-PT15M".to_string()));
    assert!(lines.contains(&"ACTION:DISPLAY".to_string()));
    // a link is a URI: not escaped
    assert_eq!(prop(&events(&lines)[0], "URL"), Some("https://meet.example/abc?x=1,2"));
}

#[test]
fn the_session_has_its_type_in_the_title_retakes_and_two_reminders() {
    let mut retake = exam(2, "unknown", "2027-01-20T08:30:00+02:00", true);
    retake.retake = true;
    let mut credit_retake = exam(3, "credit", "2027-01-21T10:25:00+02:00", true);
    credit_retake.retake = true;
    let mut cancelled = exam(4, "exam", "2027-01-22T08:30:00+02:00", true);
    cancelled.status = "cancelled".into();
    let list = [
        exam(1, "exam", "2027-01-12T08:30:00+02:00", true),
        retake,
        credit_retake,
        cancelled,
        exam(5, "consultation", "2027-01-11T00:00:00+02:00", false),
        exam(6, "exam", "2026-11-01T08:30:00+02:00", true), // already past
    ];
    let name = |e: &Exam| e.discipline.clone();
    let ev = exam_events(&list, d("2026-12-09"), &name);
    let got: Vec<_> = ev.iter().map(|e| (e.summary.as_str(), e.description.as_str(), e.reminders.clone())).collect();
    assert_eq!(
        got,
        [
            ("Екзамен: Вища математика", "Екзамен\nПетренко П. П.", vec![1440, 60]),
            ("Перескладання: Вища математика", "Перескладання\nПетренко П. П.", vec![1440, 60]),
            ("Залік: Вища математика", "Залік\nПерескладання\nПетренко П. П.", vec![1440, 60]),
            ("Консультація: Вища математика", "Консультація\nПетренко П. П.", vec![1440]),
        ]
    );
    assert_eq!(ev[0].uid, "exam-1@kpi-hub");
    assert_eq!(ev[0].when, When::Timed { start: at("2027-01-12T06:30:00Z"), end: at("2027-01-12T08:05:00Z") });
    assert_eq!(ev[3].when, When::AllDay(d("2027-01-11")));
    let lines = unfold(&render(&ev, at("2026-12-09T10:00:00Z")));
    assert!(lines.contains(&"DTSTART;VALUE=DATE:20270111".to_string()));
    assert!(lines.contains(&"DTEND;VALUE=DATE:20270112".to_string()));
    assert!(lines.contains(&"TRIGGER:-P1D".to_string()) && lines.contains(&"TRIGGER:-PT1H".to_string()));
    // no room in the file
    assert!(!lines.iter().any(|l| l.starts_with("LOCATION") || l.contains("301")));
}

const RAW: &str = r#"{"groupCode":"1","scheduleFirstWeek":[{"day":"Пн","pairs":[
    {"name":"Фізика","type":"Лекція","tag":"lec","time":"08:30:00","lecturer":{"id":"1","name":"Іваненко І. І."},"location":null,"dates":[]},
    {"name":"Іміджелогія","type":"Лекція","tag":"lec","time":"10:25:00","lecturer":null,"location":null,"dates":[]}]}],
    "scheduleSecondWeek":[]}"#;

#[test]
fn the_file_holds_only_the_users_classes_with_their_edits_and_the_session() {
    let c = test_conn();
    let now = at("2026-12-01T06:00:00Z"); // Tuesday of week 1
    store::save_schedule(&c, 1, "ТС-01", RAW, Some(1), d("2026-12-01")).unwrap();
    // hidden elective, own class, a link of a class, a subject with a short name
    c.execute("INSERT INTO discipline_choices (discipline, hidden) VALUES ('Іміджелогія', 1)", []).unwrap();
    let manual = ManualLessonInput { day: 3, start: "18:30".into(), name: "Англійська".into(), kind: "prac".into(), lecturer: None };
    store::create_manual(&c, &manual, &[1, 2]).unwrap();
    let key = store::lessons(&c).unwrap().into_iter().find(|l| l.name == "Фізика").unwrap().lesson_key;
    store::set_override(&c, &key, Some("101"), Some("https://meet.example/f")).unwrap();
    let mut s = subjects::sample("Загальна фізика");
    s.short_name = Some("Фіз".into());
    let sid = subjects::create_db(&c, &s).unwrap().id;
    store::bind_discipline(&c, "Фізика", Some(sid)).unwrap();
    c.execute(
        "INSERT INTO exams (source, ext_key, discipline, kind, starts_at, has_time, lecturer, status, first_seen_at, updated_at)
         VALUES ('kpi', 'a', 'Фізика (1 перескладання)', 'unknown', '2027-01-15T06:30:00Z', 1, NULL, 'active', 'x', 'x')",
        [],
    )
    .unwrap();

    let opts = |lessons, session| Options { lessons, session, lesson_reminder: Some(10), until: "2026-12-13".into() };
    let built = build(&c, &opts(true, false), now).unwrap();
    let lines = unfold(&built.text);
    let ev = events(&lines);
    let summaries: Vec<_> = ev.iter().map(|e| prop(e, "SUMMARY").unwrap()).collect();
    // Фізика: next Monday of week 1 is 14.12, out of range; the own class every Wednesday (weeks 1 and 2)
    assert_eq!(summaries, ["Англійська", "Англійська"]);
    assert_eq!(built.events, 2);
    let wider = build(&c, &Options { until: "2026-12-14".into(), ..opts(true, false) }, now).unwrap();
    let ev = events(&unfold(&wider.text));
    let physics = ev.iter().find(|e| prop(e, "SUMMARY") == Some("Фіз")).expect("the subject's short name");
    assert_eq!(prop(physics, "URL"), Some("https://meet.example/f"));
    assert_eq!(prop(physics, "DESCRIPTION"), Some("Лекція\\nІваненко І. І."));
    assert!(!wider.text.contains("Іміджелогія"));

    let session = build(&c, &opts(false, true), now).unwrap();
    let ev = events(&unfold(&session.text));
    assert_eq!(ev.len(), 1);
    assert_eq!(prop(&ev[0], "SUMMARY"), Some("Перескладання: Фіз"));
    assert_eq!(build(&c, &opts(true, true), now).unwrap().events, 3);
}

#[test]
fn bad_options_are_explained() {
    let c = test_conn();
    let now = at("2026-12-01T06:00:00Z");
    let o = |lessons, session, reminder, until: &str| Options { lessons, session, lesson_reminder: reminder, until: until.into() };
    assert!(matches!(build(&c, &o(false, false, None, "2026-12-10"), now), Err(AppError::Rejected(_))));
    assert!(matches!(build(&c, &o(true, false, Some(7), "2026-12-10"), now), Err(AppError::Invalid(_))));
    assert!(matches!(build(&c, &o(true, false, None, "2026-11-30"), now), Err(AppError::Rejected(_))));
    assert!(matches!(build(&c, &o(true, false, None, "2028-01-01"), now), Err(AppError::Rejected(_))));
    // nothing to export is said, not saved as an empty file
    assert!(matches!(build(&c, &o(true, true, None, "2026-12-10"), now), Err(AppError::Rejected(_))));
}
