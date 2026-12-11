use super::*;
use crate::{
    commands::{assignments, deadlines, search},
    db::test_conn,
    grading::{grading, group, item, store as rso, ControlType, ItemKind},
    models::ManualDeadlineInput,
    overview::{Filter, Mode, View},
    schedule::{exams, group_change, store, weeks, ManualLessonInput},
};
use chrono::{DateTime, NaiveDate, Utc};

const AUTUMN: Key = Key { year: 2026, half: 1 };

fn d(s: &str) -> NaiveDate {
    weeks::parse_date(s).unwrap()
}
fn at(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}
fn raw(names: &[&str]) -> String {
    let pairs: Vec<String> = names
        .iter()
        .zip(["08:30", "10:25", "12:20", "14:15"])
        .map(|(n, t)| format!(r#"{{"name":"{n}","type":"Лекція","tag":"lec","time":"{t}:00","lecturer":null,"location":null,"dates":[]}}"#))
        .collect();
    format!(r#"{{"groupCode":"1","scheduleFirstWeek":[{{"day":"Пн","pairs":[{}]}}],"scheduleSecondWeek":[]}}"#, pairs.join(","))
}
fn id_of(c: &Connection, name: &str) -> i64 {
    subjects::list_db(c).unwrap().into_iter().find(|s| s.name == name).unwrap().id
}
fn names(list: Vec<crate::models::Subject>) -> Vec<String> {
    list.into_iter().map(|s| s.name).collect()
}

/// Фізика and Хімія from the schedule, each with a work due soon and a manual deadline,
/// and an own class of Хімія.
fn setup() -> (Connection, i64, i64) {
    let c = test_conn();
    store::save_and_import(&c, 1, "ХХ-11", &raw(&["Фізика", "Хімія"]), Some(1), d("2026-12-01"), false).unwrap();
    let (phys, chem) = (id_of(&c, "Фізика"), id_of(&c, "Хімія"));
    for s in [phys, chem] {
        assignments::create_db(&c, &assignments::sample(s, Some("2026-12-20T10:00:00Z"))).unwrap();
        deadlines::create_manual_db(&c, &ManualDeadlineInput { subject_id: Some(s), title: "Дедлайн".into(), due_at: "2026-12-21T10:00:00Z".into() }).unwrap();
    }
    let own = ManualLessonInput { name: "Хімія".into(), kind: "lab".into(), day: 3, start: "10:25".into(), lecturer: None };
    store::create_manual(&c, &own, &[1]).unwrap();
    (c, phys, chem)
}

#[test]
fn an_archived_subject_leaves_the_everyday_screens_and_keeps_its_data() {
    let (c, phys, chem) = setup();
    assert_eq!(archive(&c, &[chem], AUTUMN).unwrap(), [chem]);

    assert_eq!(names(subjects::list_active_db(&c).unwrap()), ["Фізика"]);
    assert_eq!(subjects::list_db(&c).unwrap().len(), 2);
    // classes (from the schedule and own ones): schedule, Today, tray, reminders, calendar
    let lessons: Vec<String> = store::lessons(&c).unwrap().into_iter().map(|l| l.name).collect();
    assert_eq!(lessons, ["Фізика"]);
    // deadlines of Today and reminders; the subject's own page still has them
    let open = deadlines::list_db(&c, None, true).unwrap();
    assert!(open.iter().all(|x| x.subject_id == Some(phys)) && open.len() == 2, "{open:?}");
    assert_eq!(deadlines::list_db(&c, Some(chem), true).unwrap().len(), 2);
    assert!(crate::notifier::collect_due(&c, at("2026-12-20T08:00:00Z")).unwrap().iter().all(|p| !p.body.contains("Хімія")));
    // «Завдання»
    let filter = Filter { mode: Mode::All, view: View::Subjects, subject_id: None, finished: false };
    let tasks = deadlines::tasks_db(&c, filter, at("2026-12-10T08:00:00Z")).unwrap();
    let groups: Vec<Option<i64>> = tasks.groups.iter().map(|g| g.subject_id).collect();
    assert_eq!(groups, [Some(phys)]);
    assert!(tasks.groups.iter().flat_map(|g| &g.tasks).all(|t| t.subject_id() == Some(phys)));
    // works and deadlines are kept
    assert_eq!(assignments::list_db(&c, Some(chem)).unwrap().len(), 1);
    assert_eq!(terms(&c).unwrap().iter().map(|t| t.label.as_str()).collect::<Vec<_>>(), ["1 семестр 2026/27"]);

    assert_eq!(restore(&c, chem).unwrap(), [chem]);
    assert_eq!(store::lessons(&c).unwrap().len(), 3);
    assert_eq!(deadlines::list_db(&c, None, true).unwrap().len(), 4);
    assert!(terms(&c).unwrap().is_empty());
}

#[test]
fn a_combined_grading_goes_and_comes_back_whole() {
    let c = test_conn();
    let [a, b, other] = ["ІЗСР 1", "ІЗСР 2", "Інше"].map(|n| subjects::create_db(&c, &subjects::sample(n)).unwrap().id);
    rso::save(&c, a, &grading(vec![item("p", "Практики", ItemKind::Practical, 1, 70.0)])).unwrap();
    rso::save(&c, b, &grading(vec![item("s", "Семінари", ItemKind::Practical, 1, 30.0)])).unwrap();
    group::save(&c, &group::GroupInput {
        name: "ІЗСР".into(),
        control_type: ControlType::Credit,
        admission_threshold: None,
        bonus_cap: 0.0,
        credit_work: false,
        parts: vec![group::Member { subject_id: a, max_points: 70.0 }, group::Member { subject_id: b, max_points: 30.0 }],
    })
    .unwrap();
    assert_eq!(archive(&c, &[b, other, a], AUTUMN).unwrap(), [b, a, other]);
    assert_eq!(archived_ids(&c).unwrap().len(), 3);
    assert_eq!(restore(&c, a).unwrap(), [a, b]);
    assert_eq!(archived_ids(&c).unwrap(), HashSet::from([other]));
    assert!(matches!(archive(&c, &[], AUTUMN), Err(AppError::Rejected(_))));
    assert!(matches!(archive(&c, &[999], AUTUMN), Err(AppError::NotFound)));
    assert_eq!(archived_ids(&c).unwrap(), HashSet::from([other]), "a failed call changes nothing");
}

#[test]
fn the_schedule_never_takes_an_archived_subject_back() {
    let (c, phys, chem) = setup();
    archive(&c, &[chem], AUTUMN).unwrap();
    // the next semester: Хімія again (a new course of the same name) and Біологія
    store::save_and_import(&c, 1, "ХХ-11", &raw(&["Фізика", "Хімія 2", "Біологія"]), Some(1), d("2027-02-02"), false).unwrap();
    store::save_and_import(&c, 1, "ХХ-11", &raw(&["Фізика", "Хімія", "Біологія"]), Some(1), d("2027-02-02"), true).unwrap();
    let active = names(subjects::list_active_db(&c).unwrap());
    assert!(active.contains(&"Біологія".to_string()) && active.contains(&"Фізика".to_string()), "{active:?}");
    // the old Хімія stays in the archive with its binding; its classes are hidden
    assert_eq!(archived_ids(&c).unwrap(), HashSet::from([chem]));
    assert!(store::lessons(&c).unwrap().iter().all(|l| l.subject_id != Some(chem)));
    let _ = phys;
}

#[test]
fn a_group_change_leaves_the_archive_alone() {
    let (c, _, chem) = setup();
    archive(&c, &[chem], AUTUMN).unwrap();
    let new = raw(&["Географія"]);
    let p = group_change::preview(&c, &new).unwrap();
    assert_eq!(p.names, ["Фізика"]);
    let ch = group_change::Change { group_id: 2, group_name: "ХХ-12".into(), raw: new, current_week: Some(1), remove_old: true, profile: Default::default() };
    group_change::change(&c, &ch, d("2026-12-01"), |_| Ok(())).unwrap();
    assert!(subjects::get_db(&c, chem).is_ok());
    assert_eq!(assignments::list_db(&c, Some(chem)).unwrap().len(), 1);
}

#[test]
fn the_session_drops_past_entries_of_archived_subjects() {
    let (c, _, chem) = setup();
    let body = r#"[
      {"id": "a1", "date": "2026-12-01T10:00:00", "subject": "Хімія", "subjectShort": null, "type": "Exam", "room": null},
      {"id": "a2", "date": "2027-01-15T10:00:00", "subject": "Хімія", "subjectShort": null, "type": "Exam", "room": null},
      {"id": "a3", "date": "2026-12-02T10:00:00", "subject": "Фізика", "subjectShort": null, "type": "Credit", "room": null}
    ]"#;
    let f = exams::ExamsFetch { group_id: 1, kind: exams::FetchKind::Ok, http_status: Some(200), body: Some(body.into()), error: None };
    let now = at("2026-12-10T08:00:00Z");
    assert_eq!(exams::save_fetch(&c, &f, now).unwrap().exams.len(), 3);
    archive(&c, &[chem], AUTUMN).unwrap();
    let left: Vec<(String, bool)> = exams::view(&c, now).unwrap().exams.into_iter().map(|e| (e.discipline, e.upcoming)).collect();
    assert_eq!(left, [("Фізика".to_string(), false), ("Хімія".to_string(), true)]);
}

#[test]
fn search_still_finds_the_archive_and_says_so() {
    let (c, _, chem) = setup();
    archive(&c, &[chem], AUTUMN).unwrap();
    let pages: [search::Page; 0] = [];
    let hits = crate::search::rank(search::documents(&c, &pages, at("2026-12-10T08:00:00Z")).unwrap(), "хімія");
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|h| h.archived), "{hits:?}");
    let hits = crate::search::rank(search::documents(&c, &pages, at("2026-12-10T08:00:00Z")).unwrap(), "фізика");
    assert!(hits.iter().all(|h| !h.archived));
}

/// An archived subject is only for reading: every change of it is refused in Ukrainian, nothing
/// changes; reading, «Поділитися РСО» and a backup still work, and after «Повернути з архіву» the
/// same changes go through.
#[test]
fn an_archived_subject_can_not_be_changed_until_it_is_back() {
    use crate::materials::{store as materials, Category};
    let (c, _phys, chem) = setup();
    rso::save(&c, chem, &grading(vec![item("l", "Лабораторні", ItemKind::Lab, 1, 100.0)])).unwrap();
    let work = assignments::list_db(&c, Some(chem)).unwrap()[0].id;
    let deadline: i64 = c.query_row("SELECT id FROM deadlines WHERE subject_id = ?1", [chem], |r| r.get(0)).unwrap();
    let root = std::env::temp_dir().join(format!("kpi-hub-archive-guard-{}", std::process::id()));
    let material = match materials::add_link(&c, &root, chem, "Конспект", Category::Lecture, "https://example.com/a").unwrap() {
        crate::materials::store::Added::New(m) | crate::materials::store::Added::Duplicate(m) => m.id,
    };
    archive(&c, &[chem], AUTUMN).unwrap();
    let before = digest(&c);

    let refused = |what: &str, r: AppResult<()>| {
        let e = r.expect_err(what).to_string();
        assert!(e.contains("«Хімія» в архіві") && e.contains("поверніть"), "{what}: {e}");
    };
    let sample = assignments::sample(chem, None);
    let dl = ManualDeadlineInput { subject_id: Some(chem), title: "Новий".into(), due_at: "2026-12-30T10:00:00Z".into() };
    refused("subject", subjects::update_db(&c, chem, &subjects::sample("Інша")).map(drop));
    refused("delete subject", subjects::delete_db(&c, chem));
    refused("new work", assignments::create_db(&c, &sample).map(drop));
    refused("edit work", assignments::update_db(&c, work, &sample).map(drop));
    refused("status", assignments::set_status_db(&c, work, "done").map(drop));
    refused("delete work", assignments::delete_db(&c, work));
    refused("points", rso::set_points(&c, work, 50.0));
    refused("rules", rso::save(&c, chem, &grading(vec![item("t", "Тести", ItemKind::Test, 2, 50.0)])).map(drop));
    refused("clear rules", rso::clear(&c, chem, None));
    refused("missing works", crate::grading::autocreate::create_missing(&c, chem).map(drop));
    refused("new deadline", deadlines::create_manual_db(&c, &dl).map(drop));
    refused("edit deadline", deadlines::update_manual_db(&c, deadline, &dl).map(drop));
    refused("deadline done", deadlines::set_manual_done_db(&c, deadline, true).map(drop));
    refused("delete deadline", deadlines::delete_manual_db(&c, deadline));
    refused("new material", materials::add_link(&c, &root, chem, "", Category::Other, "https://example.com/b").map(drop));
    refused("rename material", materials::rename(&c, &root, material, "Нова назва").map(drop));
    refused("material category", materials::set_category(&c, &root, material, Category::Lab).map(drop));
    refused("delete material", materials::delete(&c, &root, material));
    refused("bind discipline", store::bind_discipline(&c, "Фізика", Some(chem)));
    assert_eq!(digest(&c), before, "nothing changed");

    // reading, sharing the rules and a backup still work
    assert_eq!(assignments::list_db(&c, Some(chem)).unwrap().len(), 1);
    assert!(rso::summary(&c, chem).unwrap().is_some());
    assert!(crate::grading::share::export(&c, chem).is_ok());
    std::fs::create_dir_all(&root).unwrap();
    let copy = root.join("snapshot.db");
    crate::backup::archive::snapshot(&c, &copy).unwrap();

    // back from the archive: the same changes go through
    restore(&c, chem).unwrap();
    assignments::set_status_db(&c, work, "done").unwrap();
    rso::set_points(&c, work, 50.0).unwrap();
    deadlines::set_manual_done_db(&c, deadline, true).unwrap();
    materials::rename(&c, &root, material, "Нова назва").unwrap();
    std::fs::remove_dir_all(&root).ok();
}

/// Everything a change of a subject could touch, as text.
fn digest(c: &Connection) -> String {
    ["subjects", "assignments", "deadlines", "materials", "discipline_subjects"]
        .iter()
        .map(|t| {
            let mut st = c.prepare(&format!("SELECT * FROM {t} ORDER BY rowid")).unwrap();
            let n = st.column_count();
            let rows: Vec<String> = st
                .query_map([], |r| {
                    Ok((0..n).map(|i| format!("{:?}", r.get_ref(i).unwrap())).collect::<Vec<_>>().join("|"))
                })
                .unwrap()
                .map(Result::unwrap)
                .collect();
            format!("{t}: {}", rows.join("\n"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}
