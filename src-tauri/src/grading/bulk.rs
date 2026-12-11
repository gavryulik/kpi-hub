//! «ПР 1–5»: several works at once, each with its own maximum. A work has no maximum of its own,
//! so every one gets a one-work РСО item and is linked to it. All of it is one transaction.

use super::{calc, default_scale, validate, ControlType, Grading, Item, ItemKind, Source};
use crate::{
    commands::assignments,
    error::{AppError, AppResult},
    models::AssignmentInput,
};
use rusqlite::{params, Connection};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

const MAX_BULK: usize = 30;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// Id of the new РСО item (a UUID from the UI).
    pub item_id: String,
    pub name: String,
    pub number: Option<i64>,
    pub title: String,
    pub max_points: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkWorks {
    pub subject_id: i64,
    pub kind: String,
    pub description: String,
    pub deadline_at: Option<String>,
    pub status: String,
    pub entries: Vec<Entry>,
}

fn item_kind(work_kind: &str) -> AppResult<ItemKind> {
    Ok(match work_kind {
        "lab" => ItemKind::Lab,
        "practical" => ItemKind::Practical,
        "coursework" => ItemKind::Coursework,
        "rgr" => ItemKind::Rgr,
        "test" => ItemKind::Test,
        "exam" => ItemKind::Exam,
        "bonus" => ItemKind::Bonus,
        "other" => ItemKind::Other,
        k => return Err(AppError::Invalid(format!("unknown kind {k}"))),
    })
}

/// Same rule as `nameKey` in src/lib/bulk.ts.
fn name_key(name: &str) -> String {
    name.to_lowercase().split_whitespace().collect()
}

pub fn create_works(c: &Connection, b: &BulkWorks) -> AppResult<usize> {
    crate::archive::ensure_active(c, b.subject_id)?;
    if b.entries.is_empty() || b.entries.len() > MAX_BULK {
        return Err(AppError::Rejected(format!("За один раз можна створити від 1 до {MAX_BULK} робіт.")));
    }
    let kind = item_kind(&b.kind)?;
    let saved = super::store::load(c, b.subject_id)?;
    let works = assignments::list_db(c, Some(b.subject_id))?;
    let old_items = saved.as_ref().map(|g| g.items.clone()).unwrap_or_default();

    let mut names: HashSet<String> = old_items.iter().map(|i| name_key(&i.name)).collect();
    names.extend(works.iter().filter(|w| !w.title.trim().is_empty()).map(|w| name_key(&w.title)));
    let mut numbers: HashSet<i64> = works.iter().filter(|w| w.kind == b.kind).filter_map(|w| w.number).collect();
    for e in &b.entries {
        let new_name = !e.name.trim().is_empty() && names.insert(name_key(&e.name));
        if !new_name || !e.number.is_none_or(|n| numbers.insert(n)) {
            return Err(AppError::Rejected(format!("«{}» вже є в цьому предметі. Нічого не створено.", e.name.trim())));
        }
    }

    let mut grading = saved.unwrap_or_else(|| Grading {
        control_type: ControlType::Exam,
        items: vec![],
        admission_threshold: None,
        scale: default_scale(),
        source: Source::Manual,
        yearly: false,
    });
    // a yearly subject: the new elements belong to the semester that goes on now
    let semester = grading.yearly.then(|| crate::terms::current(c, crate::commands::terms::today()).map(|t| t.half)).transpose()?;
    grading.items.extend(b.entries.iter().map(|e| Item {
        id: e.item_id.clone(),
        name: e.name.trim().to_string(),
        kind,
        count: 1,
        max_points: e.max_points,
        bonus_mode: Default::default(),
        semester,
    }));
    let problems = validate::check(&grading);
    if !problems.is_ok() {
        return Err(AppError::Rejected(problems.errors.join(" ")));
    }

    // Existing automatically matched works must stay where they are: the new items must not pull them in.
    let places = |items: &[Item]| -> HashMap<i64, String> {
        let (assigned, _) = calc::resolve(items, &works);
        items.iter().zip(assigned).flat_map(|(it, ws)| ws.into_iter().map(|w| (w.id, it.id.clone()))).collect()
    };
    let before = places(&old_items);
    let after = places(&grading.items);

    let tx = c.unchecked_transaction()?;
    for w in works.iter().filter(|w| w.rso_item.is_none() && !w.rso_detached) {
        if before.get(&w.id) == after.get(&w.id) {
            continue;
        }
        match before.get(&w.id) {
            Some(item) => tx.execute("UPDATE assignments SET rso_item = ?1 WHERE id = ?2", params![item, w.id])?,
            None => tx.execute("UPDATE assignments SET rso_detached = 1 WHERE id = ?1", [w.id])?,
        };
    }
    tx.execute(
        "UPDATE subjects SET grading = ?1 WHERE id = ?2",
        params![serde_json::to_string(&grading)?, b.subject_id],
    )?;
    for e in &b.entries {
        assignments::create_db(
            &tx,
            &AssignmentInput {
                subject_id: b.subject_id,
                kind: b.kind.clone(),
                number: e.number,
                // a work has no topic of its own making; only «Інше» is named by its title
                title: if b.kind == "other" { e.title.clone() } else { String::new() },
                description: b.description.clone(),
                deadline_at: b.deadline_at.clone(),
                status: b.status.clone(),
                points: None,
                rso_item: Some(e.item_id.clone()),
                rso_detached: false,
            },
        )?;
    }
    tx.commit()?;
    Ok(b.entries.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        commands::subjects,
        db::test_conn,
        grading::{grading, item, store},
    };

    fn subject(c: &Connection) -> i64 {
        subjects::create_db(c, &subjects::sample("ОП")).unwrap().id
    }

    fn bulk(subject_id: i64, numbers: &[i64], max: f64) -> BulkWorks {
        BulkWorks {
            subject_id,
            kind: "practical".into(),
            description: String::new(),
            deadline_at: None,
            status: "todo".into(),
            entries: numbers
                .iter()
                .map(|&n| Entry { item_id: format!("i{n}"), name: format!("ПР {n}"), number: Some(n), title: String::new(), max_points: max })
                .collect(),
        }
    }

    #[test]
    fn creates_linked_works_and_one_item_each() {
        let c = test_conn();
        let s = subject(&c);
        let mut b = bulk(s, &[1, 2, 3], 4.0);
        b.entries[2].max_points = 6.0;
        assert_eq!(create_works(&c, &b).unwrap(), 3);
        let g = store::load(&c, s).unwrap().unwrap();
        assert_eq!(g.items.iter().map(|i| (i.name.as_str(), i.count, i.max_points)).collect::<Vec<_>>(),
                   [("ПР 1", 1, 4.0), ("ПР 2", 1, 4.0), ("ПР 3", 1, 6.0)]);
        let works = assignments::list_db(&c, Some(s)).unwrap();
        assert_eq!(works.iter().map(|w| w.rso_item.clone().unwrap()).collect::<Vec<_>>(), ["i1", "i2", "i3"]);
    }

    #[test]
    fn the_works_get_no_topic_whatever_the_template_said() {
        let c = test_conn();
        let s = subject(&c);
        let mut b = bulk(s, &[1, 2], 4.0);
        b.entries[0].title = "ПР 1".into();
        b.entries[1].title = "Своя назва".into();
        create_works(&c, &b).unwrap();
        assert!(assignments::list_db(&c, Some(s)).unwrap().iter().all(|w| w.title.is_empty()));
        // «Інше» has no number: its title is its name
        let mut other = bulk(s, &[], 4.0);
        other.kind = "other".into();
        other.entries = vec![Entry { item_id: "x".into(), name: "Внесок".into(), number: None, title: "Внесок".into(), max_points: 3.0 }];
        create_works(&c, &other).unwrap();
        assert_eq!(assignments::list_db(&c, Some(s)).unwrap().iter().find(|w| w.kind == "other").unwrap().title, "Внесок");
    }

    #[test]
    fn all_or_nothing() {
        let c = test_conn();
        let s = subject(&c);
        let empty = |c: &Connection| store::load(c, s).unwrap().is_none() && assignments::list_db(c, Some(s)).unwrap().is_empty();

        let mut bad_max = bulk(s, &[1, 2], 4.0);
        bad_max.entries[1].max_points = 0.0;
        assert!(create_works(&c, &bad_max).is_err());
        assert!(create_works(&c, &bulk(s, &[1, 1], 4.0)).is_err());
        let mut bad_date = bulk(s, &[1, 2], 4.0);
        bad_date.deadline_at = Some("завтра".into()); // fails while inserting the works
        assert!(create_works(&c, &bad_date).is_err());
        assert!(empty(&c));
        assert!(create_works(&c, &bulk(s, &(1..=31).collect::<Vec<_>>(), 1.0)).is_err());
    }

    #[test]
    fn existing_names_are_rejected_and_old_works_stay_put() {
        let c = test_conn();
        let s = subject(&c);
        store::save(&c, s, &grading(vec![item("t", "Контрольна", ItemKind::Test, 1, 10.0)])).unwrap();
        let mut old = assignments::sample(s, None);
        old.kind = "practical".into();
        old.number = Some(1);
        let old = assignments::create_db(&c, &old).unwrap().id; // counts for nothing yet

        assert!(create_works(&c, &bulk(s, &[1], 4.0)).is_err()); // №1 is taken
        create_works(&c, &bulk(s, &[2, 3], 4.0)).unwrap();
        let w = assignments::get_db(&c, old).unwrap();
        assert!(w.rso_detached && w.rso_item.is_none()); // not pulled into «ПР 2»
        assert!(create_works(&c, &bulk(s, &[2], 4.0)).is_err());
    }
}
