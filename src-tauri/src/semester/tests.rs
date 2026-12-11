use super::*;
use crate::{
    commands::{assignments, subjects},
    db::test_conn,
    schedule::{exams, store, weeks},
};

fn d(s: &str) -> NaiveDate {
    weeks::parse_date(s).unwrap()
}
fn at(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}
fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|s| s.to_string()).collect()
}
/// A schedule with these disciplines, each at its own time on Monday, with one dated class.
fn raw(names: &[&str], date: &str) -> String {
    let times = ["08:30", "10:25", "12:20", "14:15", "16:10", "18:05", "20:00"];
    let pairs: Vec<String> = names
        .iter()
        .zip(times)
        .enumerate()
        .map(|(i, (n, t))| {
            let dates = if i == 0 { format!(r#"["{date}"]"#) } else { "[]".into() };
            format!(r#"{{"name":"{n}","type":"Лекція","tag":"lec","time":"{t}:00","lecturer":null,"location":null,"dates":{dates}}}"#)
        })
        .collect();
    format!(r#"{{"groupCode":"1","scheduleFirstWeek":[{{"day":"Пн","pairs":[{}]}}],"scheduleSecondWeek":[]}}"#, pairs.join(","))
}
fn refresh(c: &Connection, group: i64, names: &[&str], date: &str) {
    store::save_and_import(c, group, "ХХ-11", &raw(names, date), Some(1), d(date), false).unwrap();
}
fn id_of(c: &Connection, name: &str) -> i64 {
    subjects::list_db(c).unwrap().into_iter().find(|s| s.name == name).unwrap().id
}
fn names(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|r| r.name.as_str()).collect()
}

const AUTUMN: [&str; 5] = ["Фізика", "Хімія", "Матаналіз", "Програмування", "Англійська"];
const SPRING: [&str; 5] = ["Фізика", "Біологія", "Матаналіз", "Алгоритми", "Англійська"];

#[test]
fn what_counts_as_a_new_semester() {
    assert!(clearly_different(&set(&AUTUMN), &set(&SPRING)));
    // one renamed discipline out of five: not a new semester
    assert!(!clearly_different(&set(&AUTUMN), &set(&["Фізика", "Хімія", "Матаналіз", "Програмування", "Англ. мова"])));
    // a small schedule: one of three replaced is a third
    assert!(clearly_different(&set(&["А", "Б", "В"]), &set(&["А", "Б", "Г"])));
    // only gone, nothing new (a discipline ended early): not a new semester
    assert!(!clearly_different(&set(&AUTUMN), &set(&["Фізика", "Матаналіз", "Англійська"])));
    // an empty answer of the API is never a new semester
    assert!(!clearly_different(&set(&AUTUMN), &set(&[])));
    assert!(!clearly_different(&set(&[]), &set(&AUTUMN)));
}

#[test]
fn a_refresh_with_the_next_semester_offers_the_subjects_that_are_gone() {
    let c = test_conn();
    refresh(&c, 1, &AUTUMN, "2026-09-01");
    let own = subjects::create_db(&c, &subjects::sample("Мій курс")).unwrap().id;
    assert!(proposal(&c, true, at("2026-12-10T08:00:00Z")).unwrap().is_none(), "nothing noticed yet");

    // the same schedule again, then the spring one
    refresh(&c, 1, &AUTUMN, "2026-09-01");
    assert!(noticed_mark(&c).unwrap().is_none());
    refresh(&c, 1, &SPRING, "2027-02-02");
    let mark = noticed_mark(&c).unwrap().unwrap();
    assert_eq!(mark.term, Some(Key { year: 2026, half: 2 }));
    // a later refresh of the same schedule keeps the mark until the user decides
    refresh(&c, 1, &SPRING, "2027-02-02");
    assert!(noticed_mark(&c).unwrap().is_some());

    let p = proposal(&c, true, at("2027-02-03T08:00:00Z")).unwrap().unwrap();
    assert_eq!(p.closing.label, "1 семестр 2026/27");
    assert_eq!(names(&p.gone), ["Програмування", "Хімія"]);
    // in both schedules; Біологія and Алгоритми came with the spring one: nothing to close there
    assert_eq!(names(&p.continuing), ["Англійська", "Матаналіз", "Фізика"]);
    assert_eq!(names(&p.other), ["Мій курс"]);
    assert!(!p.session_ongoing);

    let chem = id_of(&c, "Хімія");
    assignments::create_db(&c, &assignments::sample(chem, None)).unwrap();
    let started = start(&c, &Start { closing: p.closing.key(), archive: vec![chem, id_of(&c, "Програмування")], fresh: vec![] }).unwrap();
    assert_eq!(started.archived, 2);
    assert_eq!(started.term.unwrap().label, "2 семестр 2026/27");
    assert_eq!(terms::current(&c, d("2027-02-03")).unwrap().label, "2 семестр 2026/27");
    let archived = crate::archive::terms(&c).unwrap();
    assert_eq!(archived.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(), ["1 семестр 2026/27"]);
    assert_eq!(assignments::list_db(&c, Some(chem)).unwrap().len(), 1, "the archive keeps the works");
    assert!(subjects::get_db(&c, own).unwrap().archived_term.is_none());
    // decided: the window does not come back
    assert!(proposal(&c, true, at("2027-02-04T08:00:00Z")).unwrap().is_none());
}

#[test]
fn a_group_change_or_the_first_schedule_is_not_a_new_semester() {
    let c = test_conn();
    refresh(&c, 1, &AUTUMN, "2026-09-01");
    assert!(noticed_mark(&c).unwrap().is_none());
    refresh(&c, 2, &SPRING, "2027-02-02");
    assert!(noticed_mark(&c).unwrap().is_none());
}

#[test]
fn not_now_forgets_the_change_and_the_manual_window_still_opens() {
    let c = test_conn();
    refresh(&c, 1, &AUTUMN, "2026-09-01");
    refresh(&c, 1, &SPRING, "2027-02-02");
    decline(&c).unwrap();
    let now = at("2027-02-03T08:00:00Z");
    assert!(proposal(&c, true, now).unwrap().is_none());
    let p = proposal(&c, false, now).unwrap().unwrap();
    assert!(!p.auto);
    assert_eq!(names(&p.gone), ["Програмування", "Хімія"]);
    // February, no transition yet: the 1st semester is the one to close
    assert_eq!(p.closing.label, "1 семестр 2026/27");
    let labels: Vec<&str> = p.options.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels, ["2 семестр 2025/26", "1 семестр 2026/27", "2 семестр 2026/27"]);
}

#[test]
fn the_window_waits_for_the_end_of_the_session() {
    let c = test_conn();
    refresh(&c, 1, &AUTUMN, "2026-09-01");
    let body = r#"[{"id":"e1","date":"2027-01-20T10:00:00","subject":"Хімія","subjectShort":null,"type":"Exam","room":null}]"#;
    let f = exams::ExamsFetch { group_id: 1, kind: exams::FetchKind::Ok, http_status: Some(200), body: Some(body.into()), error: None };
    exams::save_fetch(&c, &f, at("2027-01-10T08:00:00Z")).unwrap();
    refresh(&c, 1, &SPRING, "2027-02-02");

    let during = at("2027-01-15T08:00:00Z");
    assert!(proposal(&c, true, during).unwrap().is_none());
    let manual = proposal(&c, false, during).unwrap().unwrap();
    assert!(manual.session_ongoing);
    assert!(manual.last_exam.unwrap().starts_with("2027-01-20"));
    // the day after the last exam
    let p = proposal(&c, true, at("2027-01-21T08:00:00Z")).unwrap().unwrap();
    assert!(!p.session_ongoing);
}

#[test]
fn a_yearly_subject_is_never_offered_for_the_archive() {
    let c = test_conn();
    refresh(&c, 1, &AUTUMN, "2026-09-01");
    let eng = id_of(&c, "Хімія");
    c.execute(r#"UPDATE subjects SET grading = '{"yearly": true, "items": []}' WHERE id = ?1"#, [eng]).unwrap();
    refresh(&c, 1, &SPRING, "2027-02-02");
    let p = proposal(&c, true, at("2027-02-03T08:00:00Z")).unwrap().unwrap();
    assert_eq!(names(&p.gone), ["Програмування"]);
    assert!(p.continuing.iter().any(|r| r.id == eng && r.yearly));
}

#[test]
fn the_closing_semester_without_a_noticed_schedule() {
    let c = test_conn();
    let at_day = |s: &str| closing(&c, d(s)).unwrap().label();
    assert_eq!(at_day("2026-12-20"), "1 семестр 2026/27");
    assert_eq!(at_day("2027-01-25"), "1 семестр 2026/27");
    assert_eq!(at_day("2027-02-10"), "1 семестр 2026/27");
    assert_eq!(at_day("2027-06-20"), "2 семестр 2026/27");
    assert_eq!(at_day("2027-09-05"), "2 семестр 2026/27");
    terms::set_current(&c, Key { year: 2027, half: 1 }).unwrap();
    assert_eq!(at_day("2027-02-10"), "1 семестр 2027/28");
    assert!(start(&c, &Start { closing: Key { year: 1990, half: 1 }, archive: vec![], fresh: vec![] }).is_err());
}

fn rules() -> crate::grading::Grading {
    crate::grading::grading(vec![crate::grading::item("l", "Лабораторні", crate::grading::ItemKind::Lab, 4, 25.0)])
}

#[test]
fn a_continuing_subject_can_start_afresh_with_its_rules_copied() {
    let c = test_conn();
    refresh(&c, 1, &AUTUMN, "2026-09-01");
    let (math, phys) = (id_of(&c, "Матаналіз"), id_of(&c, "Фізика"));
    for id in [math, phys] {
        crate::grading::store::save_with(&c, id, &rules(), crate::grading::store::SaveOptions { create_works: true, ..Default::default() }).unwrap();
        c.execute("UPDATE assignments SET points = 20, status = 'done' WHERE subject_id = ?1", [id]).unwrap();
    }
    c.execute("UPDATE subjects SET color = '#123456', teachers = '[\"Викладач\"]' WHERE id = ?1", [math]).unwrap();
    refresh(&c, 1, &SPRING, "2027-02-02");
    let p = proposal(&c, true, at("2027-02-03T08:00:00Z")).unwrap().unwrap();
    let s = Start {
        closing: p.closing.key(),
        archive: vec![],
        fresh: vec![Fresh { subject_id: math, copy_rso: true }, Fresh { subject_id: phys, copy_rso: false }],
    };
    let done = start(&c, &s).unwrap();
    assert_eq!((done.archived, done.fresh), (2, 2));

    // the old ones: in the archive with their points
    for id in [math, phys] {
        let old = subjects::get_db(&c, id).unwrap();
        assert!(old.archived_term.is_some());
        let points: f64 = c.query_row("SELECT SUM(points) FROM assignments WHERE subject_id = ?1", [id], |r| r.get(0)).unwrap();
        assert_eq!(points, 80.0);
    }
    // the new ones: same name, color, teachers; the schedule shows them
    let active = subjects::list_active_db(&c).unwrap();
    let new_math = active.iter().find(|s| s.name == "Матаналіз").unwrap();
    let new_phys = active.iter().find(|s| s.name == "Фізика").unwrap();
    assert_eq!((new_math.color.as_str(), new_math.teachers.clone()), ("#123456", vec!["Викладач".to_string()]));
    let lesson = store::lessons(&c).unwrap().into_iter().find(|l| l.name == "Матаналіз").unwrap();
    assert_eq!(lesson.subject_id, Some(new_math.id));
    // rules copied without points, works made as usual; or nothing when not asked
    let g = crate::grading::store::load(&c, new_math.id).unwrap().unwrap();
    assert_eq!(g.items.len(), 1);
    let works = assignments::list_db(&c, Some(new_math.id)).unwrap();
    assert_eq!(works.len(), 4);
    assert!(works.iter().all(|w| w.points.is_none() && w.status == "todo"));
    assert!(crate::grading::store::load(&c, new_phys.id).unwrap().is_none());
    assert!(assignments::list_db(&c, Some(new_phys.id)).unwrap().is_empty());
    // the next refresh does not make a third one
    refresh(&c, 1, &SPRING, "2027-02-02");
    assert_eq!(subjects::list_db(&c).unwrap().iter().filter(|s| s.name == "Матаналіз").count(), 2);
}

#[test]
fn a_pair_or_a_yearly_subject_can_not_start_afresh_and_nothing_changes() {
    let c = test_conn();
    refresh(&c, 1, &AUTUMN, "2026-09-01");
    let (math, eng) = (id_of(&c, "Матаналіз"), id_of(&c, "Англійська"));
    c.execute(r#"UPDATE subjects SET grading = '{"yearly": true, "controlType": "credit", "items": []}' WHERE id = ?1"#, [eng]).unwrap();
    let before = subjects::list_db(&c).unwrap().len();
    let k = Key { year: 2026, half: 1 };
    let err = start(&c, &Start { closing: k, archive: vec![math], fresh: vec![Fresh { subject_id: eng, copy_rso: true }] }).unwrap_err();
    assert!(err.to_string().contains("річний"), "{err}");
    assert_eq!(subjects::list_db(&c).unwrap().len(), before);
    assert!(subjects::get_db(&c, math).unwrap().archived_term.is_none(), "all or nothing");
    assert!(noticed_mark(&c).unwrap().is_none() && settings::get::<Option<Key>>(&c, "current_term").unwrap().is_none());
}

/// The two files of the simulation stand (`dev/simulation`) stay usable: they parse, the second is
/// a new semester to the first, and with the fake day after the session the window is offered.
#[test]
fn the_simulation_files_make_a_new_semester() {
    let file = |n: u8| -> serde_json::Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../dev/simulation/semester-{n}.json"));
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    };
    let (one, two) = (file(1), file(2));
    let c = test_conn();
    let gid = one["groups"][0]["id"].as_i64().unwrap();
    let save = |v: &serde_json::Value, today: &str| {
        store::save_and_import(&c, gid, "ТС-01", &v["lessons"].to_string(), Some(1), d(today), false).unwrap();
        let fetch = exams::ExamsFetch {
            group_id: gid, kind: exams::FetchKind::Ok, http_status: Some(200), body: Some(v["exams"].to_string()), error: None,
        };
        exams::save_fetch(&c, &fetch, at(&format!("{today}T09:00:00Z"))).unwrap();
    };
    save(&one, "2026-12-10");
    assert_eq!(subjects::list_db(&c).unwrap().len(), 6);
    save(&two, "2027-02-03");
    let mark = noticed_mark(&c).unwrap().expect("a new semester noticed");
    assert_eq!(mark.term, Some(Key { year: 2026, half: 2 }));
    // during the session: not yet; after it: offered
    assert!(proposal(&c, true, at("2027-01-10T09:00:00Z")).unwrap().is_none());
    let p = proposal(&c, true, at("2027-02-03T09:00:00Z")).unwrap().unwrap();
    assert_eq!(p.closing.label, "1 семестр 2026/27");
    assert_eq!(names(&p.gone), ["Історія України", "Основи програмування", "Хімія"]);
    // the new semester's own subjects (made by this very refresh) are not «continuing»
    assert_eq!(names(&p.continuing), ["Іноземна мова", "Математичний аналіз", "Фізика"]);
}
