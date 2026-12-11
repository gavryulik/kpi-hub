use super::*;
use crate::{
    commands::{assignments, subjects},
    db::test_conn,
    schedule::{weeks, ManualLessonInput},
};
use std::cell::Cell;

fn d(s: &str) -> NaiveDate {
    weeks::parse_date(s).unwrap()
}

/// A week-1 Monday schedule with these classes, at 08:30, 10:25, … in turn.
fn raw(names: &[&str]) -> String {
    raw_at(&names.iter().enumerate().map(|(i, n)| (*n, ["08:30", "10:25", "12:20", "14:15", "16:10"][i])).collect::<Vec<_>>())
}
fn raw_at(classes: &[(&str, &str)]) -> String {
    let pairs: Vec<String> = classes
        .iter()
        .map(|(n, t)| format!(r#"{{"name":"{n}","type":"Лекція","tag":"lec","time":"{t}:00","lecturer":null,"location":null,"dates":[]}}"#))
        .collect();
    format!(r#"{{"groupCode":"1","scheduleFirstWeek":[{{"day":"Пн","pairs":[{}]}}],"scheduleSecondWeek":[]}}"#, pairs.join(","))
}

fn subject_id(c: &Connection, name: &str) -> Option<i64> {
    subjects::list_db(c).unwrap().into_iter().find(|s| s.name == name).map(|s| s.id)
}
fn count(c: &Connection, sql: &str) -> i64 {
    c.query_row(sql, [], |r| r.get(0)).unwrap()
}

/// The old group «А»: Фізика and Хімія from the schedule, a subject of the user's own, works,
/// a material, own classes, a manual deadline, decisions about disciplines, a session.
fn old_group() -> Connection {
    let c = test_conn();
    store::save_and_import(&c, 1, "ХХ-11", &raw(&["Фізика", "Хімія"]), Some(1), d("2026-12-01"), false).unwrap();
    let chem = subject_id(&c, "Хімія").unwrap();
    let phys = subject_id(&c, "Фізика").unwrap();
    let mine = subjects::create_db(&c, &subjects::sample("Мій курс")).unwrap().id;
    for s in [chem, phys, mine] {
        assignments::create_db(&c, &assignments::sample(s, Some("2026-12-20T10:00:00Z"))).unwrap();
    }
    c.execute("INSERT INTO materials (subject_id, kind, title, url, added_at) VALUES (?1, 'link', 'Конспект', 'https://x', 'n')", [chem]).unwrap();
    let own = |name: &str| ManualLessonInput { day: 3, start: "18:30".into(), name: name.into(), kind: "lec".into(), lecturer: None };
    store::create_manual(&c, &own("Хімія"), &[1]).unwrap(); // an own class of Хімія
    store::create_manual(&c, &own("Секція"), &[1]).unwrap(); // an own class of no subject
    c.execute("INSERT INTO deadlines (subject_id, title, due_at, created_at) VALUES (?1, 'Реферат', '2026-12-20T10:00:00Z', 'n')", [chem]).unwrap();
    c.execute("INSERT INTO discipline_choices (discipline, hidden) VALUES ('Медіація', 1), ('Фізика', 0)", []).unwrap();
    c.execute("INSERT INTO ignored_disciplines (discipline) VALUES ('Історія')", []).unwrap();
    c.execute(
        "INSERT INTO exams (source, ext_key, discipline, kind, starts_at, status, first_seen_at, updated_at)
         VALUES ('kpi', 'a', 'Хімія', 'exam', '2027-01-10T06:30:00Z', 'active', 'n', 'n')",
        [],
    )
    .unwrap();
    c
}

fn change_to(raw: String, remove_old: bool) -> Change {
    Change {
        group_id: 2,
        group_name: "ХХ-12".into(),
        raw,
        current_week: Some(1),
        remove_old,
        profile: Profile { full_name: "Студент".into(), group: "хх-12".into(), group_id: None },
    }
}

#[test]
fn the_preview_counts_what_goes_and_what_stays() {
    let c = old_group();
    let p = preview(&c, &raw(&["Фізика", "Біологія"])).unwrap();
    assert_eq!(p, Preview { subjects: 1, works: 1, materials: 1, names: vec!["Хімія".into()], kept: 1, manual: 1 });
    // the same group again (a typo fixed): nothing goes
    assert_eq!(preview(&c, &raw(&["Фізика", "Хімія"])).unwrap().subjects, 0);
}

#[test]
fn only_the_old_groups_subjects_without_a_twin_are_deleted_with_all_of_theirs() {
    let c = old_group();
    let (chem, phys, mine) = (subject_id(&c, "Хімія").unwrap(), subject_id(&c, "Фізика").unwrap(), subject_id(&c, "Мій курс").unwrap());
    let backed_up = Cell::new(false);
    let out = change(&c, &change_to(raw(&["Фізика", "Біологія"]), true), d("2026-12-02"), |c| {
        // the copy is made while everything is still there
        assert!(subject_id(c, "Хімія").is_some());
        backed_up.set(true);
        Ok(())
    })
    .unwrap();
    assert!(backed_up.get());
    assert_eq!(out.removed, [chem]);
    assert_eq!(out.import.unwrap().created, 1); // Біологія
    let names: BTreeSet<String> = subjects::list_db(&c).unwrap().into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["Біологія", "Мій курс", "Фізика"].map(String::from).into());
    // the kept ones keep their works
    assert_eq!(subject_id(&c, "Фізика"), Some(phys));
    assert_eq!(assignments::list_db(&c, Some(phys)).unwrap().len(), 1);
    assert_eq!(assignments::list_db(&c, Some(mine)).unwrap().len(), 1);
    // Хімія's works, material and own class are gone; the own class of no subject stays
    assert_eq!(count(&c, &format!("SELECT COUNT(*) FROM assignments WHERE subject_id = {chem}")), 0);
    assert_eq!(count(&c, "SELECT COUNT(*) FROM materials"), 0);
    let own: Vec<String> = store::lessons(&c).unwrap().into_iter().filter(|l| l.source == "manual").map(|l| l.name).collect();
    assert_eq!(own, ["Секція"]);
    // a manual deadline is not a work: it stays, without the subject
    assert_eq!(count(&c, "SELECT COUNT(*) FROM deadlines WHERE title = 'Реферат' AND subject_id IS NULL"), 1);
    // the new group is in the profile and the schedule
    let p = settings::get_profile_db(&c).unwrap();
    assert_eq!((p.group.as_str(), p.group_id, p.full_name.as_str()), ("ХХ-12", Some(2), "Студент"));
    assert_eq!(store::meta(&c).unwrap().group_name.as_deref(), Some("ХХ-12"));
}

#[test]
fn the_old_groups_decisions_and_session_are_reset() {
    let c = old_group();
    change(&c, &change_to(raw(&["Фізика"]), false), d("2026-12-02"), |_| Ok(())).unwrap();
    assert_eq!(count(&c, "SELECT COUNT(*) FROM discipline_choices"), 0);
    assert_eq!(count(&c, "SELECT COUNT(*) FROM ignored_disciplines"), 0);
    assert_eq!(count(&c, "SELECT COUNT(*) FROM exams"), 0);
    // «keep» keeps every subject
    assert!(subject_id(&c, "Хімія").is_some() && subject_id(&c, "Мій курс").is_some());
}

#[test]
fn the_new_groups_electives_are_asked_about_as_on_the_first_import() {
    let c = old_group();
    // Фізика alone and two disciplines sharing one slot: a choice
    let new = raw_at(&[("Фізика", "08:30"), ("Етика", "10:25"), ("Логіка", "10:25")]);
    let out = change(&c, &change_to(new, true), d("2026-12-02"), |_| Ok(())).unwrap();
    assert!(store::meta(&c).unwrap().ask_electives);
    assert_eq!(out.import.unwrap().created, 0); // no subject until the user says which is theirs
    assert!(subject_id(&c, "Етика").is_none());
}

#[test]
fn a_subject_made_by_the_user_is_never_deleted_even_when_it_is_bound_to_an_old_discipline() {
    let c = test_conn();
    let mine = subjects::create_db(&c, &subjects::sample("Хімія")).unwrap().id; // made before the schedule came
    store::save_and_import(&c, 1, "ХХ-11", &raw(&["Хімія"]), Some(1), d("2026-12-01"), false).unwrap();
    assert_eq!(subject_id(&c, "Хімія"), Some(mine)); // the import bound it, did not make it
    let out = change(&c, &change_to(raw(&["Фізика"]), true), d("2026-12-02"), |_| panic!("nothing to back up")).unwrap();
    assert!(out.removed.is_empty());
    assert_eq!(subject_id(&c, "Хімія"), Some(mine));
}

#[test]
fn a_failed_backup_changes_nothing() {
    let c = old_group();
    let err = change(&c, &change_to(raw(&["Біологія"]), true), d("2026-12-02"), |_| Err(AppError::System("disk full".into()))).unwrap_err();
    assert!(matches!(err, AppError::Rejected(m) if m.contains("резервну копію")));
    assert!(subject_id(&c, "Хімія").is_some());
    assert_eq!(store::meta(&c).unwrap().group_name.as_deref(), Some("ХХ-11"));
    assert_eq!(count(&c, "SELECT COUNT(*) FROM discipline_choices"), 2);
}

#[test]
fn a_failure_halfway_rolls_everything_back() {
    let c = old_group();
    let before = (subjects::list_db(&c).unwrap().len(), count(&c, "SELECT COUNT(*) FROM assignments"), count(&c, "SELECT COUNT(*) FROM lessons"));
    // the new lessons can not be written: the subjects are already deleted by then
    c.execute_batch("CREATE TEMP TRIGGER no_lessons BEFORE INSERT ON lessons BEGIN SELECT RAISE(ABORT, 'disk'); END;").unwrap();
    assert!(change(&c, &change_to(raw(&["Біологія"]), true), d("2026-12-02"), |_| Ok(())).is_err());
    let after = (subjects::list_db(&c).unwrap().len(), count(&c, "SELECT COUNT(*) FROM assignments"), count(&c, "SELECT COUNT(*) FROM lessons"));
    assert_eq!(after, before);
    assert_eq!(count(&c, "SELECT COUNT(*) FROM discipline_choices"), 2);
    assert_eq!(count(&c, "SELECT COUNT(*) FROM exams"), 1);
    assert_eq!(settings::get_profile_db(&c).unwrap().group_id, None);
    assert_eq!(store::meta(&c).unwrap().group_name.as_deref(), Some("ХХ-11"));
}

#[test]
fn a_real_backup_is_written_before_the_deletion() {
    let c = old_group();
    let tmp = tempfile::tempdir().unwrap();
    change(&c, &change_to(raw(&["Біологія"]), true), d("2026-12-02"), |c| {
        crate::backup::archive::safety_copy(c, tmp.path(), crate::backup::archive::BEFORE_GROUP_CHANGE).map(drop)
    })
    .unwrap();
    let copies: Vec<_> = std::fs::read_dir(tmp.path().join("backups")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(copies.len(), 1);
    assert!(copies[0].starts_with("before-group-change-") && copies[0].ends_with(".zip"));
    // the copy holds the old subjects
    let info = crate::backup::archive::unpack(&tmp.path().join("backups").join(&copies[0]), &tmp.path().join("check"), Default::default()).unwrap();
    let old = rusqlite::Connection::open(tmp.path().join("check").join(crate::backup::DB_NAME)).unwrap();
    assert_eq!(count(&old, "SELECT COUNT(*) FROM subjects WHERE name = 'Хімія'"), 1);
    drop(info);
}

#[test]
fn the_migration_marks_only_subjects_named_as_their_discipline() {
    let c = rusqlite::Connection::open_in_memory().unwrap();
    crate::db::migrations::run_up_to(&c, 17).unwrap();
    for (id, name) in [(1, "Фізика"), (2, "Фіз (моя назва)"), (3, "Мій курс")] {
        c.execute("INSERT INTO subjects (id, name, created_at) VALUES (?1, ?2, 'n')", rusqlite::params![id, name]).unwrap();
    }
    c.execute("INSERT INTO discipline_subjects (discipline, subject_id) VALUES ('Фізика', 1), ('Фізика 2', 2)", []).unwrap();
    crate::db::migrations::run(&c).unwrap();
    let origins: Vec<String> = c.prepare("SELECT origin FROM subjects ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().collect::<Result<_, _>>().unwrap();
    assert_eq!(origins, ["schedule", "manual", "manual"]);
}
