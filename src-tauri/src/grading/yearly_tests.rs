//! «Річний предмет»: elements of two semesters, one total and one grade at the end of the year.

use super::{
    bulk, grading, group, item,
    share::{self, bundle, Target},
    store::{self, SaveOptions},
    validate, ControlType, Grading, Item, ItemKind,
};
use crate::{
    commands::{assignments, subjects},
    db::test_conn,
    terms::{self, Key},
};
use rusqlite::Connection;
use serde_json::{json, Value};

fn half(it: Item, semester: u8) -> Item {
    Item { semester: Some(semester), ..it }
}

/// Іноземна мова: 50 points a semester, one credit at the end of the year.
fn english() -> Grading {
    let mut g = grading(vec![
        half(item("p1", "Практичні 1 семестр", ItemKind::Practical, 5, 6.0), 1),
        half(item("t1", "Контрольна 1 семестр", ItemKind::Test, 1, 20.0), 1),
        half(item("p2", "Практичні 2 семестр", ItemKind::Practical, 5, 6.0), 2),
        half(item("t2", "Контрольна 2 семестр", ItemKind::Test, 1, 20.0), 2),
    ]);
    g.control_type = ControlType::Credit;
    g.yearly = true;
    g
}

/// An exam at the end of the year: 30 + 30 during the year (admission 36), exam 40.
fn yearly_exam() -> Grading {
    let mut g = grading(vec![
        half(item("l1", "Лабораторні", ItemKind::Lab, 3, 10.0), 1),
        half(item("l2", "Лабораторні 2", ItemKind::Lab, 3, 10.0), 2),
        half(item("ex", "Екзамен", ItemKind::Exam, 1, 40.0), 2),
    ]);
    g.yearly = true;
    g
}

fn subject(c: &Connection, name: &str) -> i64 {
    subjects::create_db(c, &subjects::sample(name)).unwrap().id
}
fn give(c: &Connection, id: i64, g: &Grading) {
    store::save_with(c, id, g, SaveOptions { create_works: true, ..Default::default() }).unwrap();
}
/// Points for the works of an element, in the order of their numbers.
fn score(c: &Connection, id: i64, item_id: &str, points: &[f64]) {
    let works: Vec<_> = assignments::list_db(c, Some(id)).unwrap().into_iter().filter(|w| w.rso_item.as_deref() == Some(item_id)).collect();
    for (w, p) in works.iter().zip(points) {
        store::set_points(c, w.id, *p).unwrap();
    }
}

#[test]
fn every_element_needs_its_semester_and_the_exam_comes_at_the_end() {
    assert!(validate::check(&english()).is_ok());
    let mut g = english();
    g.items[1].semester = None;
    g.items[2].semester = Some(3);
    let errors = validate::check(&g).errors.join(" ");
    assert!(errors.contains("«Контрольна 1 семестр»: вкажіть семестр") && errors.contains("«Практичні 2 семестр»: вкажіть семестр"), "{errors}");
    let mut g = yearly_exam();
    g.items[2].semester = Some(1);
    assert!(validate::check(&g).errors.join(" ").contains("екзамен річного предмета"));
    let mut g = english();
    g.items.retain(|i| i.semester == Some(1));
    g.items[0].count = 10;
    g.items[0].max_points = 8.0;
    assert!(validate::check(&g).warnings.join(" ").contains("У 2 семестрі ще немає елементів"));
}

#[test]
fn old_rules_stay_ordinary_and_semesters_mean_nothing_without_the_mark() {
    let c = test_conn();
    let id = subject(&c, "Фізика");
    c.execute(
        r#"UPDATE subjects SET grading = '{"controlType":"credit","items":[{"id":"a","name":"Лаби","kind":"lab","count":10,"maxPoints":10}]}' WHERE id = ?1"#,
        [id],
    )
    .unwrap();
    let g = store::load(&c, id).unwrap().unwrap();
    assert!(!g.yearly && g.items[0].semester.is_none());
    // a semester left on an ordinary subject is dropped, and nothing new is written
    let mut with = g.clone();
    with.items[0].semester = Some(2);
    store::save(&c, id, &with).unwrap();
    let raw: String = c.query_row("SELECT grading FROM subjects WHERE id = ?1", [id], |r| r.get(0)).unwrap();
    assert!(!raw.contains("semester") && !raw.contains("yearly"), "{raw}");
    assert!(store::summary(&c, id).unwrap().unwrap().year.is_none());
}

#[test]
fn the_first_semester_counts_apart_and_the_grade_waits_for_the_end_of_the_year() {
    let c = test_conn();
    let id = subject(&c, "Іноземна мова");
    give(&c, id, &english());
    terms::set_current(&c, Key { year: 2026, half: 1 }).unwrap();
    score(&c, id, "p1", &[6.0, 6.0, 6.0, 6.0, 0.0]);
    score(&c, id, "t1", &[8.0]);

    let s = store::summary(&c, id).unwrap().unwrap();
    let y = s.year.as_ref().unwrap();
    assert_eq!(y.current, 1);
    assert_eq!((y.parts[0].earned, y.parts[0].max, y.parts[0].remaining_max), (32.0, 50.0, 0.0));
    assert_eq!((y.parts[1].earned, y.parts[1].max, y.parts[1].remaining_max), (0.0, 50.0, 50.0));
    assert_eq!(s.earned, 32.0);
    assert!(s.grade.is_none(), "no grade before the end of the year");
    assert_eq!(s.forecast.max_possible, 82.0);
    assert!(s.forecast.credit.as_ref().unwrap().reachable);
    let brief = store::stats(&c).unwrap().into_iter().find(|x| x.subject_id == id).unwrap().rso.unwrap();
    assert_eq!(brief.year_part.as_ref().map(|p| (p.half, p.earned, p.max)), Some((1, 32.0, 50.0)));
    assert!(brief.grade.is_none());

    // the 2nd semester: the points of the 1st stay and add up
    terms::set_current(&c, Key { year: 2026, half: 2 }).unwrap();
    score(&c, id, "p2", &[6.0, 6.0, 6.0, 6.0, 6.0]);
    score(&c, id, "t2", &[18.0]);
    let s = store::summary(&c, id).unwrap().unwrap();
    assert_eq!(s.earned, 32.0 + 48.0);
    assert_eq!(s.year.as_ref().unwrap().current_part().unwrap().earned, 48.0);
    assert_eq!(s.grade.unwrap().grade, "C");
}

#[test]
fn the_admission_of_a_yearly_exam_is_judged_on_the_whole_year() {
    let c = test_conn();
    let id = subject(&c, "Матаналіз");
    give(&c, id, &yearly_exam());
    terms::set_current(&c, Key { year: 2026, half: 1 }).unwrap();
    score(&c, id, "l1", &[10.0, 10.0, 10.0]);
    let a = store::summary(&c, id).unwrap().unwrap().admission.unwrap();
    // 30 of the 36 needed: possible with the 30 of the 2nd semester, not admitted after one
    assert_eq!((a.threshold, a.semester_earned, a.to_go, a.max_reachable), (36.0, 30.0, 6.0, 60.0));
    assert_eq!(a.status, super::calc::AdmissionStatus::Possible);
}

#[test]
fn a_new_work_of_a_yearly_subject_belongs_to_the_current_semester() {
    let c = test_conn();
    let id = subject(&c, "Іноземна мова");
    give(&c, id, &english());
    terms::set_current(&c, Key { year: 2026, half: 2 }).unwrap();
    let mut g = store::load(&c, id).unwrap().unwrap();
    // room for it: the 2nd semester's test is 10 instead of 20
    g.items[3].max_points = 10.0;
    store::save_with(&c, id, &g, SaveOptions { orphans: Some(store::OrphanAction::Keep), ..Default::default() }).unwrap();
    let entry = bulk::Entry { item_id: "essay".into(), name: "Есе".into(), number: None, title: "Есе".into(), max_points: 10.0 };
    let b = bulk::BulkWorks { subject_id: id, kind: "other".into(), description: String::new(), deadline_at: None, status: "todo".into(), entries: vec![entry] };
    bulk::create_works(&c, &b).unwrap();
    let g = store::load(&c, id).unwrap().unwrap();
    assert_eq!(g.items.last().map(|i| (i.name.as_str(), i.semester)), Some(("Есе", Some(2))));
}

#[test]
fn a_yearly_subject_is_never_combined() {
    let c = test_conn();
    let (a, b) = (subject(&c, "Мова 1"), subject(&c, "Мова 2"));
    give(&c, a, &english());
    give(&c, b, &grading(vec![item("x", "Есе", ItemKind::Other, 1, 30.0)]));
    let pair = |c: &Connection| {
        group::save(c, &group::GroupInput {
            name: "Мова".into(),
            control_type: ControlType::Credit,
            admission_threshold: None,
            bonus_cap: 0.0,
            credit_work: false,
            parts: vec![group::Member { subject_id: a, max_points: 70.0 }, group::Member { subject_id: b, max_points: 30.0 }],
        })
    };
    let err = pair(&c).unwrap_err().to_string();
    assert!(err.contains("річний предмет"), "{err}");
    // and a part of a pair can not become yearly
    store::clear(&c, a, Some(store::OrphanAction::Delete)).unwrap();
    give(&c, a, &grading(vec![item("p", "Практики", ItemKind::Practical, 1, 70.0)]));
    pair(&c).unwrap();
    let mut g = store::load(&c, a).unwrap().unwrap();
    g.yearly = true;
    g.items[0].semester = Some(1);
    assert!(store::save(&c, a, &g).unwrap_err().to_string().contains("не може бути річним"));
}

#[test]
fn yearly_rules_travel_as_version_3_and_only_alone() {
    let c = test_conn();
    let id = subject(&c, "Іноземна мова");
    give(&c, id, &english());
    let out = share::export(&c, id).unwrap();
    assert!(out.code.starts_with("KPIRSO3:"));
    let root: Value = serde_json::from_str(&out.json).unwrap();
    assert_eq!((root["formatVersion"].as_u64(), root["yearly"].as_bool()), (Some(3), Some(true)));
    assert_eq!(root["items"][2]["semester"], 2);

    let preview = share::parse(&out.code);
    assert!(preview.errors.is_empty(), "{:?}", preview.errors);
    let p = preview.package.unwrap();
    assert!(p.yearly);
    assert_eq!(p.parts[0].items.iter().map(|i| i.semester).collect::<Vec<_>>(), [Some(1), Some(1), Some(2), Some(2)]);

    let mine = test_conn();
    let to = subject(&mine, "Англійська");
    assert_eq!(share::apply(&mine, &out.code, Target { subject_id: to, partner_id: None, position: 0 }, None).unwrap(), 12);
    let g = store::load(&mine, to).unwrap().unwrap();
    assert!(g.yearly && g.control_type == ControlType::Credit);
    assert_eq!(g.items.iter().map(|i| i.semester).collect::<Vec<_>>(), [Some(1), Some(1), Some(2), Some(2)]);

    // a version 3 package must be yearly, with a semester for every element and no pair
    let mut broken = root.clone();
    broken["items"][0].as_object_mut().unwrap().remove("semester");
    assert!(share::parse(&broken.to_string()).errors.join(" ").contains("вкажіть семестр"));
    let mut not_yearly = root.clone();
    not_yearly["yearly"] = json!(false);
    assert!(share::parse(&not_yearly.to_string()).errors.join(" ").contains("не РСО"));
    let mut pair = root.clone();
    pair["parts"] = json!([]);
    assert!(share::parse(&pair.to_string()).errors.join(" ").contains("не буває річним"));
    // the same rules as version 1 (what an older app would make of them) are ordinary
    let mut old = root.clone();
    old["formatVersion"] = json!(1);
    assert!(!share::parse(&old.to_string()).package.unwrap().yearly);

    // not in a set
    let other = subject(&c, "Фізика");
    give(&c, other, &grading(vec![item("l", "Лаби", ItemKind::Lab, 10, 10.0)]));
    let states: Vec<_> = bundle::candidates(&c).unwrap().into_iter().map(|x| (x.subject_id, x.state)).collect();
    assert!(states.contains(&(id, bundle::State::Yearly)) && states.contains(&(other, bundle::State::Ready)));
    assert!(bundle::export_many(&c, &[other, id]).unwrap_err().to_string().contains("річний предмет"));
    let mut set: Value = serde_json::from_str(&bundle::export_many(&c, &[other]).unwrap().json).unwrap();
    let mut entry = root.clone();
    entry.as_object_mut().unwrap().remove("format");
    set["subjects"].as_array_mut().unwrap().push(entry);
    let preview = share::parse(&set.to_string());
    assert!(preview.entries[0].package.is_some());
    assert!(preview.entries[1].errors.join(" ").contains("лише окремо"));
}
