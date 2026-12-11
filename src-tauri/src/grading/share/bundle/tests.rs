use super::*;
use crate::{
    commands::{assignments, settings},
    db::test_conn,
    grading::{grading, item, store::OrphanAction, ControlType, Grading, ItemKind},
    models::Profile,
};

fn subject(c: &Connection, name: &str) -> i64 {
    subjects::create_db(c, &subjects::sample(name)).unwrap().id
}

fn give(c: &Connection, id: i64, g: &Grading) {
    store::save_with(c, id, g, store::SaveOptions { create_works: true, ..Default::default() }).unwrap();
}

/// 4 labs of 10 and a 60-point exam.
fn exam_rules() -> Grading {
    let mut g = grading(vec![item("labs", "Лабораторні", ItemKind::Lab, 4, 10.0), item("ex", "Екзамен", ItemKind::Exam, 1, 60.0)]);
    g.admission_threshold = Some(24.0);
    g
}

/// 5 practicals of 20, a credit.
fn credit_rules() -> Grading {
    let mut g = grading(vec![item("pr", "Практичні", ItemKind::Practical, 5, 20.0)]);
    g.control_type = ControlType::Credit;
    g
}

fn shape(c: &Connection, id: i64) -> Vec<(String, ItemKind, u32, f64)> {
    store::load(c, id).unwrap().unwrap().items.into_iter().map(|i| (i.name, i.kind, i.count, i.max_points)).collect()
}

fn works(c: &Connection, id: i64) -> usize {
    assignments::list_db(c, Some(id)).unwrap().len()
}

fn rejection(r: AppResult<impl std::fmt::Debug>) -> String {
    match r {
        Err(AppError::Rejected(m)) => m,
        other => panic!("expected a rejection, got {other:?}"),
    }
}

fn pair(c: &Connection) -> (i64, i64) {
    let (a, b) = (subject(c, "ІЗСР 1"), subject(c, "ІЗСР 2"));
    give(c, a, &grading(vec![item("p", "Практики", ItemKind::Practical, 1, 70.0)]));
    give(c, b, &grading(vec![item("s", "Семінари", ItemKind::Practical, 1, 30.0)]));
    group::save(c, &group::GroupInput {
        name: "ІЗСР".into(),
        control_type: ControlType::Credit,
        admission_threshold: None,
        bonus_cap: 7.0,
        credit_work: false,
        parts: vec![group::Member { subject_id: a, max_points: 70.0 }, group::Member { subject_id: b, max_points: 30.0 }],
    })
    .unwrap();
    (a, b)
}

#[test]
fn several_subjects_travel_as_one_set_with_nothing_personal() {
    let c = test_conn();
    settings::set_profile_db(&c, &Profile { full_name: "Петренко Іван".into(), group: "ТС-01".into(), ..Default::default() }).unwrap();
    let (bd, sda, empty) = (subject(&c, "Бази даних"), subject(&c, "Структури даних"), subject(&c, "Без РСО"));
    give(&c, bd, &exam_rules());
    give(&c, sda, &credit_rules());
    c.execute("UPDATE subjects SET teachers = '[\"Викладач Таємний\"]'", []).unwrap();
    c.execute("UPDATE assignments SET points = 7.25, status = 'submitted', deadline_at = '2026-12-20T10:00:00Z', title = 'моя тема'", []).unwrap();

    // asked twice: once in the set
    let out = export_many(&c, &[bd, sda, bd]).unwrap();
    for secret in ["Петренко", "ТС-01", "Викладач", "7.25", "submitted", "2026-12-20", "моя", "labs", "\"id\""] {
        assert!(!out.json.contains(secret), "{secret} in {}", out.json);
    }
    let root: Value = serde_json::from_str(&out.json).unwrap();
    let keys: Vec<&str> = root.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["format", "formatVersion", "subjects"]);
    assert_eq!(root["formatVersion"], 2);
    let first: Vec<&str> = root["subjects"][0].as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(first, ["admissionThreshold", "controlType", "items", "scale", "title"]);
    assert!(out.code.starts_with("KPIRSO2:"));

    // a code inside a chat message and the file read the same
    let (head, tail) = out.code.split_at(30);
    for text in [format!("ось РСО: {head}\n{tail} дякую"), out.json.clone()] {
        let preview = parse(&text);
        assert!(preview.errors.is_empty() && preview.package.is_none(), "{:?}", preview.errors);
        let titles: Vec<&str> = preview.entries.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, ["Бази даних", "Структури даних"]);
        assert!(preview.entries.iter().all(|e| e.package.is_some()));
    }

    // one subject in a set is fine too; none, or one without rules, is not
    assert_eq!(parse(&export_many(&c, &[sda]).unwrap().json).entries.len(), 1);
    assert!(rejection(export_many(&c, &[])).contains("хоча б один"));
    assert!(rejection(export_many(&c, &[bd, empty])).contains("«Без РСО»"));
    // «Тільки цей предмет» is still the old version 1 package
    assert!(export(&c, bd).unwrap().code.starts_with("KPIRSO1:"));
}

#[test]
fn only_subjects_with_rules_are_offered() {
    let c = test_conn();
    let ready = subject(&c, "А готовий");
    let incomplete = subject(&c, "Б неповний");
    subject(&c, "В без РСО");
    let (a, b) = pair(&c);
    give(&c, ready, &exam_rules());
    give(&c, incomplete, &grading(vec![item("l", "Лабораторні", ItemKind::Lab, 1, 50.0)]));
    let list: Vec<(i64, State)> = candidates(&c).unwrap().into_iter().map(|x| (x.subject_id, x.state)).collect();
    // the order of the subjects list (by name, as everywhere: «І» sorts before «А» there)
    assert_eq!(list, [(a, State::Combined), (b, State::Combined), (ready, State::Ready), (incomplete, State::Incomplete)]);
    assert!(rejection(export_many(&c, &[ready, incomplete])).contains("«Б неповний»"));
    assert!(rejection(export_many(&c, &[ready, a])).contains("лише окремо"));
}

#[test]
fn a_set_goes_to_subjects_of_the_same_name_and_asks_before_replacing() {
    let c = test_conn();
    let (from_bd, from_sda, from_other) = (subject(&c, "Бази даних"), subject(&c, "Структури даних"), subject(&c, "Філософія науки"));
    give(&c, from_bd, &exam_rules());
    give(&c, from_sda, &credit_rules());
    give(&c, from_other, &credit_rules());
    let text = export_many(&c, &[from_bd, from_sda, from_other]).unwrap().code;

    let mine = test_conn();
    let bd = subject(&mine, "бази даних");
    let sda = subject(&mine, "Структури даних");
    subject(&mine, "Матан");
    // my own rules of СДА, with works and points on an element the set does not have
    give(&mine, sda, &grading(vec![item("k", "Контрольні", ItemKind::Test, 2, 50.0)]));
    mine.execute("UPDATE assignments SET points = 40 WHERE subject_id = ?1", [sda]).unwrap();
    assert_eq!(matches(&mine, &text).unwrap(), [Some(bd), Some(sda), None]);

    let choices = [Choice { index: 0, subject_id: bd }, Choice { index: 1, subject_id: sda }];
    let affected = changes(&mine, &text, &choices).unwrap();
    assert_eq!(affected.len(), 1, "{affected:?}");
    assert!(!rejection(apply(&mine, &text, &choices, None)).is_empty(), "replacing without a decision about the works must not pass");
    assert_eq!(shape(&mine, sda).len(), 1);

    let made = apply(&mine, &text, &choices, Some(OrphanAction::Keep)).unwrap();
    assert_eq!(made, 5 + 5); // 4 labs and the exam, 5 practicals
    assert_eq!(shape(&mine, bd), shape(&c, from_bd));
    assert_eq!(shape(&mine, sda), shape(&c, from_sda));
    assert_eq!(store::load(&mine, sda).unwrap().unwrap().control_type, ControlType::Credit);
    // the kept works stay, unlinked, with their points
    assert_eq!(works(&mine, sda), 2 + 5);
    let kept: i64 = mine.query_row("SELECT COUNT(*) FROM assignments WHERE subject_id = ?1 AND rso_detached = 1 AND points = 40", [sda], |r| r.get(0)).unwrap();
    assert_eq!(kept, 2);
}

#[test]
fn a_set_is_applied_all_or_nothing() {
    let c = test_conn();
    let (x, y) = (subject(&c, "Бази даних"), subject(&c, "ІЗСР"));
    give(&c, x, &exam_rules());
    give(&c, y, &credit_rules());
    let text = export_many(&c, &[x, y]).unwrap().json;

    let mine = test_conn();
    let bd = subject(&mine, "Бази даних");
    let (a, _) = pair(&mine);
    let before = shape(&mine, a);
    // the second subject is in a combined grading: nothing is saved, not even the first one
    let err = rejection(apply(&mine, &text, &[Choice { index: 0, subject_id: bd }, Choice { index: 1, subject_id: a }], None));
    assert!(err.contains("об'єднаному"), "{err}");
    assert!(store::load(&mine, bd).unwrap().is_none());
    assert_eq!(works(&mine, bd), 0);
    assert_eq!(shape(&mine, a), before);
    // each subject and each entry once
    assert!(rejection(apply(&mine, &text, &[Choice { index: 0, subject_id: bd }, Choice { index: 1, subject_id: bd }], None)).contains("двічі"));
    assert!(rejection(apply(&mine, &text, &[Choice { index: 0, subject_id: bd }, Choice { index: 0, subject_id: a }], None)).contains("двічі"));
    assert!(rejection(apply(&mine, &text, &[Choice { index: 7, subject_id: bd }], None)).contains("немає"));
    assert!(rejection(apply(&mine, &text, &[], None)).contains("хоча б один"));
    // the pair is not offered as a match either
    assert_eq!(matches(&mine, &text).unwrap(), [Some(bd), None]);
}

#[test]
fn old_codes_open_and_the_two_kinds_are_not_mixed_up() {
    let c = test_conn();
    let (from, to) = (subject(&c, "Матан"), subject(&c, "Мій матан"));
    give(&c, from, &exam_rules());
    let single = export(&c, from).unwrap();
    let preview = parse(&single.code);
    assert!(preview.package.is_some() && preview.entries.is_empty());
    assert_eq!(super::super::apply(&c, &single.code, Target { subject_id: to, partner_id: None, position: 0 }, None).unwrap(), 5);
    assert!(rejection(matches(&c, &single.code)).contains("одного предмета"));
    let set = export_many(&c, &[from]).unwrap();
    let err = rejection(super::super::apply(&c, &set.code, Target { subject_id: to, partner_id: None, position: 0 }, None));
    assert!(err.contains("набір"), "{err}");
}

fn set_of(subjects: Value) -> String {
    json!({"format": FORMAT, "formatVersion": BUNDLE_VERSION, "subjects": subjects}).to_string()
}

#[test]
fn a_broken_set_is_explained_and_one_bad_entry_spares_the_rest() {
    let errors = |text: &str| parse(text).errors.join(" ");
    assert!(errors(&json!({"format": FORMAT, "formatVersion": 2}).to_string()).contains("немає списку"));
    assert!(errors(&set_of(json!([]))).contains("порожній"));
    assert!(errors(&set_of(json!(vec![json!({}); MAX_SUBJECTS + 1]))).contains("Забагато предметів"));
    assert!(errors("{\"format\": \"kpi-hub/rso\", \"formatVersion\": 2, \"subjects\": [").contains("не РСО"));

    let lab = |max: f64| json!({"name": "Л", "kind": "lab", "count": 1, "maxPoints": max});
    let good = json!({"title": "Добрий", "controlType": "exam", "items": [lab(100.0)]});
    let preview = parse(&set_of(json!([
        {"title": "Неповний", "controlType": "exam", "items": [lab(50.0)]},
        "не предмет",
        {"title": "Пара", "controlType": "credit", "parts": []},
        {"controlType": "exam", "items": [lab(100.0)], "title": " \u{202e} "},
        good,
    ])));
    assert!(preview.errors.is_empty(), "{:?}", preview.errors);
    let read: Vec<(&str, bool)> = preview.entries.iter().map(|e| (e.title.as_str(), e.package.is_some())).collect();
    assert_eq!(read, [("Неповний", false), ("Предмет 2", false), ("Пара", false), ("Предмет 4", true), ("Добрий", true)]);
    assert!(preview.entries[0].errors.join(" ").contains("100"));
    assert!(preview.entries[2].errors.join(" ").contains("лише окремо"));

    let c = test_conn();
    let id = subject(&c, "Добрий");
    let text = set_of(json!([{"title": "Неповний", "controlType": "exam", "items": [lab(50.0)]}, good]));
    assert_eq!(matches(&c, &text).unwrap(), [None, Some(id)]);
    assert!(rejection(apply(&c, &text, &[Choice { index: 0, subject_id: id }], None)).contains("«Неповний»"));
    assert_eq!(apply(&c, &text, &[Choice { index: 1, subject_id: id }], None).unwrap(), 1);
}
