//! Disciplines that stand in the same slot (electives, parallel sections): the API sends every
//! variant, so the user marks their own. A decision is per discipline name and always reversible;
//! a hidden discipline only loses its classes on screen and their reminders.

use super::import::{self, ImportReport};
use crate::{error::AppResult, schedule::store};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slot {
    pub week: i64,
    pub day: i64,
    pub start: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Elective {
    pub name: String,
    /// Where it overlaps with another discipline.
    pub slots: Vec<Slot>,
    /// How the checkbox starts: shown by an earlier decision, or already has a subject.
    pub checked: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Electives {
    /// Overlapping disciplines the user has not decided about.
    pub pending: Vec<Elective>,
    /// Every overlapping discipline of the schedule, to choose again.
    pub all: Vec<Elective>,
    pub hidden: Vec<String>,
    /// Open the window by itself: a new group's schedule has just arrived.
    pub ask: bool,
}

/// Can two entries of one slot fall on the same date? Entries without dates repeat every time.
/// Different dates mean the disciplines take turns, and a few dated classes laid over a weekly one
/// are not a choice either (that is how maths and civil defence share a slot).
fn meet(a: &[String], b: &[String]) -> bool {
    match (a.is_empty(), b.is_empty()) {
        (true, true) => true,
        (false, false) => a.iter().any(|d| b.contains(d)),
        _ => false,
    }
}

/// Disciplines of the KPI schedule that share a slot with another one, with those slots.
/// Reads the table directly: hidden disciplines still take part in the overlap.
fn overlapping(c: &Connection) -> AppResult<BTreeMap<String, BTreeSet<Slot>>> {
    let mut st = c.prepare("SELECT week, day, start, name, dates FROM lessons WHERE source = 'kpi'")?;
    let mut slots: HashMap<Slot, Vec<(String, Vec<String>)>> = HashMap::new();
    let rows = st.query_map([], |r| {
        let slot = Slot { week: r.get(0)?, day: r.get(1)?, start: r.get(2)? };
        Ok((slot, r.get::<_, String>(3)?, r.get::<_, String>(4)?))
    })?;
    for row in rows {
        let (slot, name, dates) = row?;
        slots.entry(slot).or_default().push((name, serde_json::from_str(&dates).unwrap_or_default()));
    }
    let mut out: BTreeMap<String, BTreeSet<Slot>> = BTreeMap::new();
    for (slot, entries) in slots {
        for (name, dates) in &entries {
            if entries.iter().any(|(other, d)| other != name && meet(dates, d)) {
                out.entry(name.clone()).or_default().insert(slot.clone());
            }
        }
    }
    Ok(out)
}

/// discipline → hidden
fn decisions(c: &Connection) -> AppResult<HashMap<String, bool>> {
    let mut st = c.prepare("SELECT discipline, hidden FROM discipline_choices")?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    Ok(rows)
}

pub fn view(c: &Connection) -> AppResult<Electives> {
    let decided = decisions(c)?;
    let bound = store::bound_disciplines(c)?;
    let all: Vec<Elective> = overlapping(c)?
        .into_iter()
        .map(|(name, slots)| Elective {
            checked: decided.get(&name).map_or_else(|| bound.contains(&name), |hidden| !hidden),
            slots: slots.into_iter().collect(),
            name,
        })
        .collect();
    let pending: Vec<Elective> = all.iter().filter(|e| !decided.contains_key(&e.name)).cloned().collect();
    let mut hidden: Vec<String> = decided.into_iter().filter(|(_, h)| *h).map(|(n, _)| n).collect();
    hidden.sort();
    let ask = store::meta(c)?.ask_electives && !pending.is_empty();
    Ok(Electives { pending, all, hidden, ask })
}

pub fn undecided(c: &Connection) -> AppResult<HashSet<String>> {
    let decided = decisions(c)?;
    Ok(overlapping(c)?.into_keys().filter(|n| !decided.contains_key(n)).collect())
}

fn record(c: &Connection, discipline: &str, hidden: bool) -> AppResult<()> {
    c.execute(
        "INSERT INTO discipline_choices (discipline, hidden) VALUES (?1, ?2)
         ON CONFLICT(discipline) DO UPDATE SET hidden = excluded.hidden",
        params![discipline, hidden],
    )?;
    Ok(())
}

/// Subjects for what has just become the user's own, if automatic subjects are on.
fn import_chosen(c: &Connection) -> AppResult<Option<ImportReport>> {
    if import::prefs(c)?.auto_create {
        return Ok(Some(import::import_subjects(c, false)?));
    }
    Ok(None)
}

/// The window's answer («Пропустити» passes everything as shown).
pub fn decide(c: &Connection, shown: &[String], hidden: &[String]) -> AppResult<Option<ImportReport>> {
    for (list, hide) in [(shown, false), (hidden, true)] {
        for name in list {
            record(c, name, hide)?;
        }
    }
    dismiss(c)?;
    import_chosen(c)
}

/// The window was closed without an answer: nothing is decided, the banner stays.
pub fn dismiss(c: &Connection) -> AppResult<()> {
    store::set_ask_electives(c, false)
}

/// «Це не моя пара» / «Показати».
pub fn set_hidden(c: &Connection, discipline: &str, hidden: bool) -> AppResult<Option<ImportReport>> {
    record(c, discipline, hidden)?;
    if hidden {
        return Ok(None);
    }
    import_chosen(c)
}

/// Works of the subject the discipline is bound to, to warn before hiding it.
pub fn works_count(c: &Connection, discipline: &str) -> AppResult<i64> {
    Ok(c.query_row(
        "SELECT COUNT(*) FROM assignments a JOIN discipline_subjects ds ON ds.subject_id = a.subject_id
         WHERE ds.discipline = ?1",
        [discipline],
        |r| r.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        commands::{assignments, settings, subjects},
        db::test_conn,
        notifier,
        schedule::{weeks, ManualLessonInput},
    };
    use chrono::{DateTime, Utc};
    use serde_json::{json, Value};

    /// (day 1..6, time, name, kind, dates); every entry goes to week 1.
    type Pair<'a> = (usize, &'a str, &'a str, &'a str, &'a [&'a str]);

    fn raw(pairs: &[Pair]) -> String {
        let week = |list: &[Pair]| -> Vec<Value> {
            (1..=6)
                .map(|day| {
                    let pairs: Vec<Value> = list
                        .iter()
                        .filter(|p| p.0 == day)
                        .map(|p| json!({"name": p.2, "tag": p.3, "time": p.1, "dates": p.4}))
                        .collect();
                    json!({ "pairs": pairs })
                })
                .collect()
        };
        json!({"scheduleFirstWeek": week(pairs), "scheduleSecondWeek": week(&[])}).to_string()
    }

    /// Monday: Math alone, then German against French in one slot.
    const LANGUAGES: &[Pair] = &[
        (1, "08:30", "Математика", "lec", &[]),
        (1, "10:25", "Німецька", "prac", &[]),
        (1, "10:25", "Французька", "prac", &[]),
    ];

    fn today() -> chrono::NaiveDate {
        weeks::parse_date("2026-12-07").unwrap() // Monday, week 1
    }

    fn load(c: &Connection, group: i64, pairs: &[Pair]) -> Option<ImportReport> {
        store::save_and_import(c, group, "ХХ-01", &raw(pairs), Some(1), today(), false).unwrap()
    }

    fn names(list: &[Elective]) -> Vec<&str> {
        list.iter().map(|e| e.name.as_str()).collect()
    }

    fn subject_names(c: &Connection) -> Vec<String> {
        let mut v: Vec<String> = subjects::list_db(c).unwrap().into_iter().map(|s| s.name).collect();
        v.sort();
        v
    }

    fn lesson_names(c: &Connection) -> Vec<String> {
        let mut v: Vec<String> = store::lessons(c).unwrap().into_iter().map(|l| l.name).collect();
        v.sort();
        v.dedup();
        v
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn only_different_disciplines_that_can_meet_on_one_date_are_a_choice() {
        let c = test_conn();
        load(&c, 1, &[
            // one subject: lecture + practical, two subgroups
            (1, "08:30", "Фізика", "lec", &[]),
            (1, "08:30", "Фізика", "prac", &[]),
            // different disciplines on different dates take turns
            (2, "08:30", "Алгебра", "prac", &["2026-10-19"]),
            (2, "08:30", "Геометрія", "prac", &["2026-11-02"]),
            // a weekly class and a few dated ones laid over it
            (3, "08:30", "Аналіз", "lec", &[]),
            (3, "08:30", "Цивільний захист", "prac", &["2026-12-16"]),
            // weekly against weekly
            (4, "08:30", "Німецька", "prac", &[]),
            (4, "08:30", "Французька", "prac", &[]),
            // dated, with a common date
            (5, "08:30", "Іміджелогія", "lec", &["2026-09-04", "2026-09-18"]),
            (5, "08:30", "Медіація", "lec", &["2026-09-18"]),
        ]);
        let v = view(&c).unwrap();
        assert_eq!(names(&v.pending), ["Іміджелогія", "Медіація", "Німецька", "Французька"]);
        assert_eq!(v.pending[2].slots, [Slot { week: 1, day: 4, start: "08:30".into() }]);
        assert!(v.ask && v.hidden.is_empty());
    }

    #[test]
    fn undecided_choices_stay_visible_but_get_no_subject() {
        let c = test_conn();
        let report = load(&c, 1, LANGUAGES).unwrap();
        assert_eq!(report.created, 1);
        assert_eq!(subject_names(&c), ["Математика"]);
        assert_eq!(lesson_names(&c), ["Математика", "Німецька", "Французька"]);
    }

    #[test]
    fn saving_the_choice_creates_subjects_for_the_chosen_only_and_hides_the_rest() {
        let c = test_conn();
        load(&c, 1, LANGUAGES);
        let report = decide(&c, &s(&["Німецька"]), &s(&["Французька"])).unwrap().unwrap();
        assert_eq!(report.created, 1);
        assert_eq!(subject_names(&c), ["Математика", "Німецька"]);
        assert_eq!(lesson_names(&c), ["Математика", "Німецька"]);
        let v = view(&c).unwrap();
        assert!(v.pending.is_empty() && !v.ask);
        assert_eq!(v.hidden, ["Французька"]);
        assert_eq!(v.all.iter().map(|e| e.checked).collect::<Vec<_>>(), [true, false]);
    }

    #[test]
    fn skipping_marks_all_as_shown() {
        let c = test_conn();
        load(&c, 1, LANGUAGES);
        decide(&c, &s(&["Німецька", "Французька"]), &[]).unwrap();
        assert_eq!(subject_names(&c).len(), 3);
        assert!(view(&c).unwrap().hidden.is_empty());
    }

    #[test]
    fn a_refresh_keeps_decisions_and_offers_only_new_disciplines() {
        let c = test_conn();
        load(&c, 1, LANGUAGES);
        decide(&c, &s(&["Німецька"]), &s(&["Французька"])).unwrap();
        let mut more = LANGUAGES.to_vec();
        more.push((1, "10:25", "Іспанська", "prac", &[]));
        load(&c, 1, &more);
        let v = view(&c).unwrap();
        assert_eq!(names(&v.pending), ["Іспанська"]);
        assert!(!v.ask, "a refresh of the same group shows the banner, not the window");
        assert_eq!(v.hidden, ["Французька"]);
        assert_eq!(lesson_names(&c), ["Іспанська", "Математика", "Німецька"]);
        assert_eq!(subject_names(&c), ["Математика", "Німецька"]);
    }

    #[test]
    fn closing_the_window_decides_nothing_and_a_new_group_asks_again() {
        let c = test_conn();
        load(&c, 1, LANGUAGES);
        dismiss(&c).unwrap();
        let v = view(&c).unwrap();
        assert!(!v.ask);
        assert_eq!(v.pending.len(), 2);
        load(&c, 2, LANGUAGES);
        assert!(view(&c).unwrap().ask);
    }

    #[test]
    fn hiding_keeps_the_subject_with_its_works_and_showing_brings_classes_back() {
        let c = test_conn();
        load(&c, 1, LANGUAGES);
        let math = subjects::list_db(&c).unwrap()[0].id;
        assert_eq!(works_count(&c, "Математика").unwrap(), 0);
        assignments::create_db(&c, &assignments::sample(math, None)).unwrap();
        assert_eq!(works_count(&c, "Математика").unwrap(), 1);

        set_hidden(&c, "Математика", true).unwrap();
        assert!(!lesson_names(&c).contains(&"Математика".to_string()));
        assert_eq!(subject_names(&c), ["Математика"]);
        assert_eq!(works_count(&c, "Математика").unwrap(), 1);

        set_hidden(&c, "Математика", false).unwrap();
        assert!(lesson_names(&c).contains(&"Математика".to_string()));
        assert_eq!(subject_names(&c), ["Математика"]);
    }

    #[test]
    fn showing_a_discipline_creates_its_subject() {
        let c = test_conn();
        load(&c, 1, LANGUAGES);
        decide(&c, &s(&["Німецька"]), &s(&["Французька"])).unwrap();
        assert_eq!(set_hidden(&c, "Французька", false).unwrap().unwrap().created, 1);
        assert_eq!(subject_names(&c).len(), 3);
    }

    #[test]
    fn manual_classes_are_never_hidden() {
        let c = test_conn();
        load(&c, 1, LANGUAGES);
        let own = ManualLessonInput { day: 2, start: "08:30".into(), name: "Математика".into(), kind: "other".into(), lecturer: None };
        store::create_manual(&c, &own, &[1]).unwrap();
        set_hidden(&c, "Математика", true).unwrap();
        let left: Vec<_> = store::lessons(&c).unwrap().into_iter().filter(|l| l.name == "Математика").collect();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].source, "manual");
    }

    #[test]
    fn hidden_disciplines_get_no_reminders() {
        let c = test_conn();
        load(&c, 1, LANGUAGES);
        // Monday 10:20 Kyiv, five minutes before the 10:25 slot
        let now: DateTime<Utc> = "2026-12-07T08:20:00Z".parse().unwrap();
        assert!(settings::get_notification_settings_db(&c).unwrap().lessons_enabled);
        assert_eq!(notifier::collect_lessons_due(&c, now).unwrap().len(), 2);
        decide(&c, &s(&["Німецька"]), &s(&["Французька"])).unwrap();
        let due = notifier::collect_lessons_due(&c, now).unwrap();
        assert_eq!(due.len(), 1);
        assert!(due[0].title.contains("Німе"), "{}", due[0].title);
    }

    #[test]
    fn the_view_counts_downloaded_classes_even_when_all_are_hidden() {
        let c = test_conn();
        let now: DateTime<Utc> = "2026-12-07T08:20:00Z".parse().unwrap();
        load(&c, 1, &[]);
        let v = store::view(&c, now).unwrap();
        assert_eq!((v.kpi_lessons, v.lessons.len()), (0, 0));
        assert!(v.meta.fetched_at.is_some());

        load(&c, 1, LANGUAGES);
        for name in ["Математика", "Німецька", "Французька"] {
            set_hidden(&c, name, true).unwrap();
        }
        let v = store::view(&c, now).unwrap();
        assert_eq!((v.kpi_lessons, v.lessons.len()), (3, 0));
    }
}
