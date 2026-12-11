//! Works made from РСО items: every slot of an item of any kind gets a work without a deadline,
//! linked to its item, of the work kind with the same name («Екзамен» and «Бонус» have their own).
//! A work never gets a topic: it is labelled «{тип} №{номер}». Only «Інше» has no number, so
//! its title is the name of the item.

use super::{calc, Item, ItemKind};
use crate::{commands::assignments, error::AppResult, models::{Assignment, AssignmentInput}};
use rusqlite::Connection;
use std::collections::HashSet;

/// The work kind of an item kind: one for each, nothing is skipped.
pub fn work_kind(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Lab => "lab",
        ItemKind::Practical => "practical",
        ItemKind::Coursework => "coursework",
        ItemKind::Rgr => "rgr",
        ItemKind::Test => "test",
        ItemKind::Exam => "exam",
        ItemKind::Bonus => "bonus",
        ItemKind::Other => "other",
    }
}

/// «Семінар 3» → 3, «МКР 1.2» → 2, «Лабораторні 1–3» → none. Same rule as `nameNumber` in
/// src/lib/workForm.ts — keep them in step.
fn name_number(name: &str) -> Option<i64> {
    let name = name.trim_end();
    let head = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &name[head.len()..];
    let before = head.trim_end();
    let range = before.ends_with(['-', '–', '—'])
        && before[..before.len() - before.chars().last().map_or(0, char::len_utf8)]
            .trim_end()
            .ends_with(|c: char| c.is_ascii_digit());
    if range {
        return None;
    }
    digits.parse().ok().filter(|n| *n >= 1)
}

struct Planned {
    item: usize,
    kind: &'static str,
    /// None for «Інше»: it is not numbered.
    number: Option<i64>,
    title: String,
}

/// The works to make: free slots of every item, at most `wanted(item)` of them. Numbers follow
/// `slotNumbers` of src/lib/workForm.ts: a number held by any work of the type, linked or not, is
/// taken, so a slot whose number belongs to an unlinked work gets the next free one (BUG-11).
fn plan(items: &[Item], works: &[Assignment], wanted: impl Fn(&Item) -> usize) -> Vec<Planned> {
    let (assigned, _) = calc::resolve(items, works);
    let numbers = |kind: &str| -> HashSet<i64> { works.iter().filter(|w| w.kind == kind).filter_map(|w| w.number).collect() };
    let mut out: Vec<Planned> = vec![];
    for (i, item) in items.iter().enumerate() {
        let kind = work_kind(item.kind);
        let free = (item.count as usize).saturating_sub(assigned[i].len()).min(wanted(item));
        if item.kind == ItemKind::Other {
            // not numbered: the name of the item is all there is to tell such works apart
            for k in 0..free {
                let title = if item.count == 1 { item.name.clone() } else { format!("{} {}", item.name, assigned[i].len() + k + 1) };
                out.push(Planned { item: i, kind, number: None, title });
            }
            continue;
        }
        let first = 1 + items[..i].iter().filter(|x| x.kind == item.kind).map(|x| x.count as i64).sum::<i64>();
        let last = first + item.count as i64 - 1;
        let named = name_number(&item.name).filter(|n| {
            item.count == 1 && !items.iter().any(|x| x.id != item.id && x.kind == item.kind && name_number(&x.name) == Some(*n))
        });
        for _ in 0..free {
            let mut used = numbers(kind);
            used.extend(out.iter().filter(|p| p.kind == kind).filter_map(|p| p.number));
            let number = named
                .filter(|n| !used.contains(n))
                .or_else(|| (first..=last).find(|n| !used.contains(n)))
                .unwrap_or_else(|| used.iter().copied().max().unwrap_or(0).max(last) + 1);
            out.push(Planned { item: i, kind, number: Some(number), title: String::new() });
        }
    }
    out
}

/// Makes the works inside the caller's transaction. Returns how many.
pub fn create(c: &Connection, subject_id: i64, items: &[Item], wanted: impl Fn(&Item) -> usize) -> AppResult<usize> {
    let planned = plan(items, &assignments::list_db(c, Some(subject_id))?, wanted);
    for p in &planned {
        let item = &items[p.item];
        assignments::create_db(
            c,
            &AssignmentInput {
                subject_id,
                kind: p.kind.into(),
                number: p.number,
                title: p.title.clone(),
                description: String::new(),
                deadline_at: None,
                status: "todo".into(),
                points: None,
                rso_item: Some(item.id.clone()),
                rso_detached: false,
            },
        )?;
    }
    Ok(planned.len())
}

/// How many works «Створити відсутні роботи» would make.
pub fn missing(c: &Connection, subject_id: i64) -> AppResult<usize> {
    let Some(g) = super::store::load(c, subject_id)? else { return Ok(0) };
    Ok(plan(&g.items, &assignments::list_db(c, Some(subject_id))?, |i| i.count as usize).len())
}

pub fn create_missing(c: &Connection, subject_id: i64) -> AppResult<usize> {
    crate::archive::ensure_active(c, subject_id)?;
    let Some(g) = super::store::load(c, subject_id)? else { return Ok(0) };
    let tx = c.unchecked_transaction()?;
    let n = create(&tx, subject_id, &g.items, |i| i.count as usize)?;
    tx.commit()?;
    Ok(n)
}

/// How many slots of `item` are new compared to the rules before the save.
pub fn new_slots(old: &[Item], item: &Item) -> usize {
    match old.iter().find(|o| o.id == item.id) {
        // the same kind as before: only the added slots; another kind starts from nothing
        Some(o) if work_kind(o.kind) == work_kind(item.kind) => item.count.saturating_sub(o.count) as usize,
        _ => item.count as usize,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        commands::{assignments, deadlines, subjects},
        db::test_conn,
        grading::{grading, group, item, store, Grading},
    };

    fn subject(c: &Connection, name: &str) -> i64 {
        subjects::create_db(c, &subjects::sample(name)).unwrap().id
    }

    fn save(c: &Connection, id: i64, g: &Grading) -> usize {
        let opts = store::SaveOptions { orphans: Some(store::OrphanAction::Keep), create_works: true, ..Default::default() };
        store::save_with(c, id, g, opts).unwrap().created_works
    }

    fn works(c: &Connection, id: i64) -> Vec<(Option<i64>, String, Option<String>)> {
        assignments::list_db(c, Some(id)).unwrap().into_iter().map(|w| (w.number, w.title, w.rso_item)).collect()
    }

    fn seminars(n: i64) -> Vec<Item> {
        (1..=n).map(|i| item(&format!("s{i}"), &format!("Семінар {i}"), ItemKind::Practical, 1, 8.0)).collect()
    }

    #[test]
    fn a_batch_of_items_gets_linked_works_without_deadlines() {
        let c = test_conn();
        let s = subject(&c, "ІЗСР");
        assert_eq!(save(&c, s, &grading(seminars(3))), 3);
        // no topic: «Практична №1» is all the label there is
        assert_eq!(works(&c, s), (1..=3).map(|i| (Some(i), String::new(), Some(format!("s{i}")))).collect::<Vec<_>>());
        let w = &assignments::list_db(&c, Some(s)).unwrap()[0];
        assert_eq!((w.kind.as_str(), w.status.as_str(), &w.deadline_at, w.points), ("practical", "todo", &None, None));
        // no deadline: absent from the deadline list and therefore from reminders
        assert!(deadlines::list_db(&c, None, true).unwrap().is_empty());
        assert_eq!(save(&c, s, &grading(seminars(3))), 0); // saving again adds nothing
    }

    #[test]
    fn only_the_missing_ones_when_the_count_grows() {
        let c = test_conn();
        let s = subject(&c, "ОП");
        let labs = |n| grading(vec![item("l", "Лабораторні", ItemKind::Lab, n, 5.0)]);
        assert_eq!(save(&c, s, &labs(5)), 5);
        assert_eq!(save(&c, s, &labs(7)), 2);
        assert_eq!(works(&c, s).iter().map(|w| w.0.unwrap()).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6, 7]);
        // several works of one item have no common topic
        assert!(works(&c, s).iter().all(|w| w.1.is_empty()));
    }

    /// One item of every kind.
    fn every_kind() -> Grading {
        grading(vec![
            item("lab", "Лабораторні", ItemKind::Lab, 2, 5.0),
            item("pr", "Практичні", ItemKind::Practical, 1, 5.0),
            item("kp", "КП", ItemKind::Coursework, 1, 10.0),
            item("rgr", "РГР", ItemKind::Rgr, 1, 10.0),
            item("kr", "МКР 1", ItemKind::Test, 1, 10.0),
            item("ex", "Екзамен", ItemKind::Exam, 1, 50.0),
            item("b", "Бонус", ItemKind::Bonus, 1, 5.0),
            item("o", "Активність", ItemKind::Other, 2, 5.0),
        ])
    }

    #[test]
    fn every_kind_of_item_gets_its_own_kind_of_work_and_nothing_is_doubled() {
        let c = test_conn();
        let s = subject(&c, "ОП");
        assert_eq!(save(&c, s, &every_kind()), 10);
        let all = assignments::list_db(&c, Some(s)).unwrap();
        let of = |item: &str| -> Vec<(&str, Option<i64>, &str)> {
            all.iter().filter(|w| w.rso_item.as_deref() == Some(item)).map(|w| (w.kind.as_str(), w.number, w.title.as_str())).collect()
        };
        assert_eq!(of("lab"), [("lab", Some(1), ""), ("lab", Some(2), "")]);
        assert_eq!(of("pr"), [("practical", Some(1), "")]);
        assert_eq!(of("kp"), [("coursework", Some(1), "")]);
        assert_eq!(of("rgr"), [("rgr", Some(1), "")]);
        assert_eq!(of("kr"), [("test", Some(1), "")]);
        assert_eq!(of("ex"), [("exam", Some(1), "")]);
        assert_eq!(of("b"), [("bonus", Some(1), "")]);
        // «Інше» is not numbered: its title is the name of the item, with a number when there are several
        assert_eq!(of("o"), [("other", None, "Активність 1"), ("other", None, "Активність 2")]);
        assert!(all.iter().all(|w| w.deadline_at.is_none() && w.status == "todo" && w.points.is_none()));
        // no «Ще не створено» is left and nothing is made twice
        let summary = store::summary(&c, s).unwrap().unwrap();
        assert!(summary.items.iter().all(|i| i.slots.iter().all(|slot| slot.assignment_id.is_some())));
        assert_eq!((save(&c, s, &every_kind()), missing(&c, s).unwrap(), create_missing(&c, s).unwrap()), (0, 0, 0));
        assert_eq!(assignments::list_db(&c, Some(s)).unwrap().len(), 10);
        // none of them is a deadline, so none can be overdue or burn
        assert!(deadlines::list_db(&c, None, false).unwrap().is_empty());
    }

    #[test]
    fn an_old_rso_gets_the_works_of_its_exam_and_other_items_on_request_only() {
        let c = test_conn();
        let s = subject(&c, "ОП");
        store::save(&c, s, &every_kind()).unwrap(); // as saved before: no works at all
        assert_eq!(missing(&c, s).unwrap(), 10);
        // a plain save adds nothing for the items that were there
        assert_eq!(save(&c, s, &every_kind()), 0);
        assert_eq!(create_missing(&c, s).unwrap(), 10);
        assert_eq!(missing(&c, s).unwrap(), 0);
    }

    #[test]
    fn an_exam_work_with_points_does_not_touch_admission() {
        let c = test_conn();
        let s = subject(&c, "ОП");
        let mut g = every_kind();
        g.admission_threshold = None; // 60% of the semester points, the exam is not among them
        save(&c, s, &g);
        let before = store::summary(&c, s).unwrap().unwrap();
        assert_eq!(before.admission.as_ref().unwrap().threshold, 36.0); // 60% of 10+5+10+10+10+5+10 = 60
        let exam = assignments::list_db(&c, Some(s)).unwrap().into_iter().find(|w| w.kind == "exam").unwrap();
        store::set_points(&c, exam.id, 45.0).unwrap();
        let after = store::summary(&c, s).unwrap().unwrap();
        let (a0, a1) = (before.admission.unwrap(), after.admission.unwrap());
        assert_eq!((a1.semester_earned, a1.threshold, a1.to_go), (a0.semester_earned, a0.threshold, a0.to_go));
        assert_eq!(after.earned, 45.0); // the exam counts for the rating
        // entering the score made the work «Здано» by the usual rule
        assert_eq!(assignments::get_db(&c, exam.id).unwrap().status, "submitted");
    }

    #[test]
    fn a_bonus_item_gets_a_numbered_work_of_kind_bonus_without_a_topic() {
        let c = test_conn();
        let s = subject(&c, "КАХУТ");
        let g = grading(vec![
            item("l", "Лабораторні", ItemKind::Lab, 2, 10.0),
            item("b", "КАХУТ - БОНУС", ItemKind::Bonus, 1, 15.0),
        ]);
        assert_eq!(save(&c, s, &g), 3);
        let all = assignments::list_db(&c, Some(s)).unwrap();
        let bonus: Vec<_> = all.iter().filter(|w| w.kind == "bonus").collect();
        assert_eq!(bonus.len(), 1);
        assert_eq!((bonus[0].number, bonus[0].title.as_str(), bonus[0].rso_item.as_deref()), (Some(1), "", Some("b")));
        assert_eq!((&bonus[0].deadline_at, bonus[0].status.as_str(), bonus[0].points), (&None, "todo", None));
        assert_eq!(save(&c, s, &g), 0); // saving again adds nothing
        // no deadline: not among deadlines, so never overdue and never a reminder
        assert!(deadlines::list_db(&c, None, true).unwrap().is_empty());
        let summary = store::summary(&c, s).unwrap().unwrap();
        assert!(summary.items[1].slots.iter().all(|slot| slot.assignment_id.is_some()), "no «Ще не створено» left");
    }

    #[test]
    fn two_bonus_items_get_separate_numbered_works_and_the_button_finds_the_missing_ones() {
        let c = test_conn();
        let s = subject(&c, "ОП");
        store::save(&c, s, &grading(vec![item("a", "Олімпіада", ItemKind::Bonus, 1, 5.0), item("b", "Бонус", ItemKind::Bonus, 2, 3.0)])).unwrap();
        assert_eq!(missing(&c, s).unwrap(), 3);
        assert_eq!(create_missing(&c, s).unwrap(), 3);
        let got: Vec<_> = works(&c, s).into_iter().map(|w| (w.0.unwrap(), w.1, w.2.unwrap())).collect();
        assert_eq!(got, [(1, String::new(), "a".to_string()), (2, String::new(), "b".to_string()), (3, String::new(), "b".to_string())]);
    }

    #[test]
    fn an_existing_work_of_the_same_type_and_number_is_not_doubled() {
        let c = test_conn();
        let s = subject(&c, "ОП");
        let mut mine = assignments::sample(s, None);
        mine.kind = "practical".into();
        mine.number = Some(2);
        assignments::create_db(&c, &mine).unwrap(); // matched to «Семінар 2» by its number
        assert_eq!(save(&c, s, &grading(seminars(3))), 2);
        assert_eq!(works(&c, s).iter().filter(|w| w.0 == Some(2)).count(), 1);
    }

    #[test]
    fn a_removed_item_leaves_its_work_unlinked_and_it_is_not_remade() {
        let c = test_conn();
        let s = subject(&c, "ОП");
        save(&c, s, &grading(seminars(2)));
        let id = assignments::list_db(&c, Some(s)).unwrap()[1].id;
        set_points(&c, id, 7.0);
        save(&c, s, &grading(seminars(1)));
        let w = assignments::get_db(&c, id).unwrap();
        assert_eq!((w.rso_detached, w.rso_item.clone(), w.points), (true, None, Some(7.0)));
        // the item comes back: the unlinked №2 keeps its number and its points (it is linked by
        // hand), the empty slot gets the next free number, as the «Оцінювання» tab shows it
        assert_eq!(save(&c, s, &grading(seminars(2))), 1);
        let got: Vec<_> = works(&c, s).into_iter().map(|w| (w.0.unwrap(), w.2)).collect();
        assert_eq!(got, [(1, Some("s1".into())), (2, None), (3, Some("s2".into()))]);
        assert_eq!(missing(&c, s).unwrap(), 0);
    }

    /// BUG-11: numbers taken by unlinked works used to stop the item from getting its works.
    #[test]
    fn a_new_item_gets_all_its_works_past_the_numbers_of_unlinked_ones() {
        let c = test_conn();
        let s = subject(&c, "ОП");
        let practicals = |id: &str| grading(vec![item(id, "Практичні", ItemKind::Practical, 5, 4.0)]);
        assert_eq!(save(&c, s, &practicals("p")), 5);
        store::clear(&c, s, Some(store::OrphanAction::Keep)).unwrap(); // «Видалити лише РСО»
        assert_eq!(save(&c, s, &practicals("new")), 5);
        let linked: Vec<i64> = works(&c, s).into_iter().filter(|w| w.2.as_deref() == Some("new")).map(|w| w.0.unwrap()).collect();
        assert_eq!(linked, [6, 7, 8, 9, 10]);
        assert_eq!(missing(&c, s).unwrap(), 0);
    }

    #[test]
    fn one_unlinked_number_does_not_block_the_next_ones() {
        let c = test_conn();
        let s = subject(&c, "ОП");
        let mut w = assignments::sample(s, None);
        w.kind = "test".into();
        w.number = Some(1);
        w.rso_detached = true;
        assignments::create_db(&c, &w).unwrap();
        assert_eq!(save(&c, s, &grading(vec![item("kr", "МКР", ItemKind::Test, 2, 10.0)])), 2);
        let linked: Vec<i64> = works(&c, s).into_iter().filter(|w| w.2.is_some()).map(|w| w.0.unwrap()).collect();
        assert_eq!(linked, [2, 3]);
    }

    fn set_points(c: &Connection, id: i64, points: f64) {
        c.execute("UPDATE assignments SET points = ?1 WHERE id = ?2", rusqlite::params![points, id]).unwrap();
    }

    #[test]
    fn old_rso_is_filled_only_on_request() {
        let c = test_conn();
        let s = subject(&c, "ОП");
        store::save(&c, s, &grading(seminars(3))).unwrap(); // as saved before this feature
        let mut renamed = grading(seminars(3));
        renamed.items[0].name = "Вступ 1".into();
        assert_eq!(save(&c, s, &renamed), 0);
        assert_eq!(missing(&c, s).unwrap(), 3);
        assert_eq!(create_missing(&c, s).unwrap(), 3);
        assert_eq!((missing(&c, s).unwrap(), create_missing(&c, s).unwrap()), (0, 0));
    }

    #[test]
    fn a_part_of_a_combined_grading_gets_its_own_works() {
        let c = test_conn();
        let (a, b) = (subject(&c, "ІЗСР 1"), subject(&c, "ІЗСР 2"));
        group::save(&c, &group::GroupInput {
            name: "ІЗСР".into(),
            control_type: crate::grading::ControlType::Credit,
            admission_threshold: None,
            bonus_cap: 10.0,
            credit_work: true,
            parts: vec![group::Member { subject_id: a, max_points: 70.0 }, group::Member { subject_id: b, max_points: 30.0 }],
        })
        .unwrap();
        assert_eq!(save(&c, b, &grading(seminars(3))), 3);
        assert_eq!((works(&c, a).len(), works(&c, b).len()), (0, 3));
    }

    #[test]
    fn importing_the_syllabus_again_makes_no_doubles() {
        let c = test_conn();
        let s = subject(&c, "ОП");
        let labs = |id: &str| grading(vec![item(id, "Лабораторні", ItemKind::Lab, 4, 5.0)]);
        let import = |g: &Grading| {
            let opts = store::SaveOptions { replace: true, create_works: true, ..Default::default() };
            store::save_with(&c, s, g, opts).unwrap().created_works
        };
        assert_eq!((import(&labs("a")), import(&labs("b"))), (4, 0));
        assert_eq!(works(&c, s).len(), 4);
    }

    #[test]
    fn the_name_of_an_item_never_becomes_the_topic_of_its_work() {
        let c = test_conn();
        let s = subject(&c, "ОП");
        let g = grading(vec![
            item("a", "Практична 1", ItemKind::Practical, 1, 5.0),
            item("b", "ПР №2", ItemKind::Practical, 1, 5.0),
            item("c", "МКР - 1", ItemKind::Test, 1, 5.0),
            item("d", "Практична 3. Графи", ItemKind::Practical, 1, 5.0),
        ]);
        assert_eq!(save(&c, s, &g), 4);
        let got: Vec<_> = works(&c, s).into_iter().map(|w| (w.0.unwrap(), w.1, w.2.unwrap())).collect();
        // whatever the name of the item says, the work has no topic
        let want = [(1, "", "a"), (2, "", "b"), (3, "", "d"), (1, "", "c")];
        assert_eq!(got, want.map(|(n, t, i)| (n, t.to_string(), i.to_string())));
    }
}
