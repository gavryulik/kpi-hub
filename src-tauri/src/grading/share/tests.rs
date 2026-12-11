use super::*;
use crate::{
    commands::{assignments, settings},
    db::test_conn,
    grading::{grading, item, store::OrphanAction},
    models::Profile,
};

fn subject(c: &Connection, name: &str) -> i64 {
    subjects::create_db(c, &subjects::sample(name)).unwrap().id
}

fn give(c: &Connection, id: i64, g: &Grading) {
    store::save_with(c, id, g, store::SaveOptions { create_works: true, ..Default::default() }).unwrap();
}

/// 5 labs of 8 and a 60-point exam.
fn exam_rules() -> Grading {
    let mut g = grading(vec![item("labs", "Лабораторні 1-5", ItemKind::Lab, 5, 8.0), item("ex", "Екзамен", ItemKind::Exam, 1, 60.0)]);
    g.admission_threshold = Some(24.0);
    g
}

fn shape(c: &Connection, id: i64) -> Vec<(String, ItemKind, u32, f64)> {
    store::load(c, id).unwrap().unwrap().items.into_iter().map(|i| (i.name, i.kind, i.count, i.max_points)).collect()
}

fn works(c: &Connection, id: i64) -> Vec<crate::models::Assignment> {
    assignments::list_db(c, Some(id)).unwrap()
}

fn to(subject_id: i64) -> Target {
    Target { subject_id, partner_id: None, position: 0 }
}

#[test]
fn nothing_personal_leaves_the_app() {
    let c = test_conn();
    settings::set_profile_db(&c, &Profile { full_name: "Петренко Іван".into(), group: "ТС-01".into(), ..Default::default() }).unwrap();
    let id = subject(&c, "ІЗСР");
    c.execute("UPDATE subjects SET teachers = '[\"Викладач Таємний\"]' WHERE id = ?1", [id]).unwrap();
    give(&c, id, &exam_rules());
    c.execute("UPDATE assignments SET points = 7.25, status = 'submitted', deadline_at = '2026-12-20T10:00:00Z', description = 'моє завдання', title = 'моя тема'", []).unwrap();
    let out = export(&c, id).unwrap();
    for secret in ["Петренко", "ТС-01", "Викладач", "7.25", "submitted", "2026-12-20", "моє", "моя", "points\":7", "labs"] {
        assert!(!out.json.contains(secret), "{secret} in {}", out.json);
    }
    let root: Value = serde_json::from_str(&out.json).unwrap();
    let keys: Vec<&str> = root.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["admissionThreshold", "controlType", "format", "formatVersion", "items", "scale", "title"]);
    assert!(out.code.starts_with("KPIRSO1:") && out.code.len() < 700, "{}", out.code.len());
}

#[test]
fn a_code_and_a_file_rebuild_the_same_rules() {
    let c = test_conn();
    let (from, empty, other) = (subject(&c, "Матан"), subject(&c, "Тест"), subject(&c, "Чужий"));
    give(&c, from, &exam_rules());
    give(&c, other, &exam_rules());
    let before = (shape(&c, other), works(&c, other));
    let out = export(&c, from).unwrap();
    // as it arrives from a chat: words around, lines wrapped
    let (head, tail) = out.code.split_at(40);
    let message = format!("тримай РСО: {head}\n{tail}\nдякую");
    for text in [out.code.as_str(), &message, &out.json] {
        let preview = parse(text);
        assert!(preview.errors.is_empty(), "{:?}", preview.errors);
        assert_eq!(preview.package.unwrap().title, "Матан");
    }
    assert_eq!(apply(&c, &message, to(empty), None).unwrap(), 6); // the labs and the exam: every element has a work
    assert_eq!(shape(&c, empty), shape(&c, from));
    let g = store::load(&c, empty).unwrap().unwrap();
    assert_eq!((g.admission_threshold, g.control_type), (Some(24.0), ControlType::Exam));
    assert_eq!((shape(&c, other), works(&c, other)), before);
}

#[test]
fn replacing_keeps_matching_elements_asks_about_the_rest_and_makes_no_doubles() {
    let c = test_conn();
    let (from, mine) = (subject(&c, "Зразок"), subject(&c, "Мій"));
    give(&c, from, &exam_rules());
    let old = grading(vec![
        item("a", "лабораторні 1-5", ItemKind::Lab, 5, 8.0),
        item("t", "МКР", ItemKind::Test, 1, 60.0),
    ]);
    give(&c, mine, &old);
    let first_lab = works(&c, mine).into_iter().find(|w| w.kind == "lab").unwrap();
    store::set_points(&c, first_lab.id, 6.0).unwrap();
    let code = export(&c, from).unwrap().code;

    let hit = changes(&c, &code, to(mine)).unwrap();
    assert_eq!(hit.iter().map(|a| a.item_name.as_str()).collect::<Vec<_>>(), ["МКР"]);
    assert!(apply(&c, &code, to(mine), None).is_err()); // needs an answer
    assert_eq!(shape(&c, mine)[1].0, "МКР");
    assert_eq!(apply(&c, &code, to(mine), Some(OrphanAction::Keep)).unwrap(), 1); // the new exam element gets its work
    let after = works(&c, mine);
    assert_eq!(after.iter().filter(|w| w.kind == "lab").count(), 5);
    let lab = after.iter().find(|w| w.id == first_lab.id).unwrap();
    assert_eq!((lab.points, lab.rso_item.as_deref()), (Some(6.0), Some("a")));
    // once more: nothing changes
    assert_eq!(apply(&c, &code, to(mine), None).unwrap(), 0);
    assert_eq!(works(&c, mine).len(), after.len());
}

fn pair(c: &Connection) -> (i64, i64) {
    let (a, b) = (subject(c, "ІЗСР 1"), subject(c, "ІЗСР 2"));
    let part = |name: &str, max: f64| grading(vec![item("p", name, ItemKind::Practical, 1, max)]);
    give(c, a, &part("Практики", 70.0));
    give(c, b, &part("Семінари", 30.0));
    group::save(c, &group::GroupInput {
        name: "ІЗСР".into(),
        control_type: ControlType::Credit,
        admission_threshold: None,
        bonus_cap: 7.0,
        credit_work: true,
        parts: vec![group::Member { subject_id: a, max_points: 70.0 }, group::Member { subject_id: b, max_points: 30.0 }],
    })
    .unwrap();
    (a, b)
}

#[test]
fn a_combined_grading_travels_as_one_package() {
    let c = test_conn();
    let (a, b) = pair(&c);
    let out = export(&c, b).unwrap(); // from either part
    let package = parse(&out.code).package.unwrap();
    assert_eq!(package.parts.iter().map(|p| (p.title.as_str(), p.max_points)).collect::<Vec<_>>(), [("ІЗСР 1", 70.0), ("ІЗСР 2", 30.0)]);

    let (x, y) = (subject(&c, "Тест 1"), subject(&c, "Тест 2"));
    assert!(apply(&c, &out.code, to(x), None).is_err()); // which is the second subject?
    // the current subject is part 2
    assert_eq!(apply(&c, &out.code, Target { subject_id: y, partner_id: Some(x), position: 1 }, None).unwrap(), 2);
    let g = group::of_subject(&c, y).unwrap().unwrap();
    assert_eq!((g.input.name.as_str(), g.input.bonus_cap, g.input.credit_work, g.input.control_type), ("ІЗСР", 7.0, true, ControlType::Credit));
    assert_eq!(g.input.parts.iter().map(|p| p.subject_id).collect::<Vec<_>>(), [x, y]);
    assert_eq!(shape(&c, x), shape(&c, a));
    assert_eq!(shape(&c, y), shape(&c, b));
    // importing again over the same pair changes nothing
    assert_eq!(apply(&c, &out.code, Target { subject_id: x, partner_id: Some(y), position: 0 }, None).unwrap(), 0);
    assert!(group::of_subject(&c, x).unwrap().is_some());
}

#[test]
fn a_failed_import_of_a_pair_leaves_both_subjects_alone() {
    let c = test_conn();
    let (a, _) = pair(&c);
    let code = export(&c, a).unwrap().code;
    let (x, y) = (subject(&c, "X"), subject(&c, "Y"));
    give(&c, y, &grading(vec![item("o", "Стара робота", ItemKind::Lab, 2, 50.0)]));
    let before = (store::load(&c, x).unwrap(), store::load(&c, y).unwrap(), works(&c, y));
    // part 2 would lose works and nobody said what to do with them: part 1 is undone too
    assert!(apply(&c, &code, Target { subject_id: x, partner_id: Some(y), position: 0 }, None).is_err());
    assert_eq!((store::load(&c, x).unwrap(), store::load(&c, y).unwrap(), works(&c, y)), before);
    assert!(works(&c, x).is_empty() && group::of_subject(&c, x).unwrap().is_none());
    // a subject of another pair is not touched
    let target = Target { subject_id: x, partner_id: Some(a), position: 0 };
    assert!(apply(&c, &code, target, None).unwrap_err().to_string().contains("інше об'єднане"));
}

fn package_with(items: Value) -> String {
    json!({"format": FORMAT, "formatVersion": 1, "title": "T", "controlType": "exam", "items": items}).to_string()
}

fn error(text: &str) -> String {
    let preview = parse(text);
    assert!(preview.package.is_none(), "{text}");
    preview.errors.join(" ")
}

#[test]
fn bad_input_is_explained() {
    assert!(error("").contains("не РСО"));
    assert!(error("привіт").contains("не РСО"));
    assert!(error("{\"items\": []}").contains("не РСО"));
    assert!(error("KPIRSO1:@@@").contains("пошкоджено"));
    assert!(error("KPIRSO1:AAAA").contains("пошкоджено"));
    assert!(error("KPIRSO2:AAAA").contains("пошкоджено"));
    assert!(error("KPIRSO3:AAAA").contains("пошкоджено"));
    assert!(error("KPIRSO4:AAAA").contains("новішою"));
    assert!(error(&json!({"format": FORMAT, "formatVersion": 4}).to_string()).contains("новішою"));
    assert!(error("KPIRSO0:AAAA").contains("не РСО"));
    assert!(error(&"x".repeat(MAX_INPUT_BYTES + 1)).contains("100 КБ"));
    let mut bomb = DeflateEncoder::new(vec![], Compression::best());
    bomb.write_all(&vec![b' '; 5_000_000]).unwrap();
    assert!(error(&format!("KPIRSO1:{}", BASE64.encode(bomb.finish().unwrap()))).contains("100 КБ"));
    let lab = |max: f64| json!({"name": "Л", "kind": "lab", "count": 1, "maxPoints": max});
    assert!(error(&package_with(json!([lab(50.0)]))).contains("100"));
    assert!(error(&package_with(json!([{"name": "Л", "kind": "magic", "count": 1, "maxPoints": 100}]))).contains("невідомий тип"));
    assert!(error(&package_with(json!(vec![lab(1.0); 51]))).contains("Забагато"));
    assert!(error(&package_with(json!([{"name": "", "kind": "lab", "count": 0, "maxPoints": -1}]))).contains("count"));
    let parts = json!({"format": FORMAT, "formatVersion": 1, "controlType": "credit", "parts": [
        {"title": "A", "maxPoints": 70, "items": [lab(70.0)]},
        {"title": "B", "maxPoints": 30, "items": [lab(20.0)]},
    ]});
    assert!(error(&parts.to_string()).contains("Частина 2"));
}

#[test]
fn strings_are_cleaned_and_cut() {
    let name = format!("  Лаб\u{202e}\n\tодин   {}", "ю".repeat(300));
    let text = package_with(json!([{"name": name, "kind": "lab", "count": 1, "maxPoints": 100}]));
    let item = parse(&text).package.unwrap().parts[0].items[0].name.clone();
    assert!(item.starts_with("Лаб один ю") && item.chars().count() == MAX_NAME_CHARS, "{item}");
}

fn bonus_package(mode: Option<&str>, bonus_max: u32) -> String {
    let mut bonus = json!({"name": "Бонус", "kind": "bonus", "count": 1, "maxPoints": bonus_max});
    if let Some(mode) = mode {
        bonus["bonusMode"] = json!(mode);
    }
    package_with(json!([{"name": "Лаби", "kind": "lab", "count": 10, "maxPoints": 10}, bonus]))
}

fn modes(preview: &Preview) -> Vec<BonusMode> {
    preview.package.as_ref().unwrap().parts[0].items.iter().map(|i| i.bonus_mode).collect()
}

#[test]
fn the_bonus_mode_travels_in_the_code_and_old_codes_without_it_still_open() {
    let c = test_conn();
    let (inside, over) = (subject(&c, "Усередині"), subject(&c, "Понад"));
    let rules = |mode: BonusMode, bonus_max: f64| {
        let mut g = grading(vec![item("l", "Лаби", ItemKind::Lab, 10, 10.0), Item { bonus_mode: mode, ..item("b", "Бонус", ItemKind::Bonus, 1, bonus_max) }]);
        g.items[0].max_points = if mode == BonusMode::Inside { 8.5 } else { 10.0 };
        g
    };
    give(&c, inside, &rules(BonusMode::Inside, 15.0));
    give(&c, over, &rules(BonusMode::Over, 15.0));
    for (id, expected) in [(inside, BonusMode::Inside), (over, BonusMode::Over)] {
        let out = export(&c, id).unwrap();
        let root: Value = serde_json::from_str(&out.json).unwrap();
        assert_eq!(root["items"][1]["bonusMode"], json!(expected));
        assert!(root["items"][0].get("bonusMode").is_none()); // only a bonus has one
        for text in [&out.code, &out.json] {
            assert_eq!(modes(&parse(text)), [BonusMode::Inside, expected]);
        }
    }
    // a code from before: no mode, the bonus is outside the 100 (100 = 10 × 10), so it is read as on top
    assert_eq!(modes(&parse(&bonus_package(None, 15))), [BonusMode::Inside, BonusMode::Over]);
    // an explicit mode is believed: inside makes 115
    assert!(error(&bonus_package(Some("inside"), 15)).contains("115"));
    assert_eq!(modes(&parse(&bonus_package(Some("over"), 15))), [BonusMode::Inside, BonusMode::Over]);
    // and it lands in the subject as it was written
    let target = subject(&c, "Новий");
    apply(&c, &bonus_package(Some("over"), 15), to(target), None).unwrap();
    assert_eq!(store::load(&c, target).unwrap().unwrap().items[1].bonus_mode, BonusMode::Over);
}
