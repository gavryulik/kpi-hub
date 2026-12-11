//! Storage of combined grading (`grading_groups`) and the checks around joining and splitting.

use super::{
    calc::Summary,
    combined::{self, PartInput, PartSummary, Rules},
    default_scale, ControlType, GradeBand, Grading, ItemKind, MAX_RATING,
};
use crate::{
    commands::{assignments, subjects},
    db::{atomically, now_iso},
    error::{AppError, AppResult},
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub subject_id: i64,
    pub max_points: f64,
}

/// A group as the wizard sends and receives it. `parts` are in order: part 1 first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupInput {
    pub name: String,
    pub control_type: ControlType,
    /// None = «Допуск не передбачено».
    pub admission_threshold: Option<f64>,
    pub bonus_cap: f64,
    pub credit_work: bool,
    pub parts: Vec<Member>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: i64,
    #[serde(flatten)]
    pub input: GroupInput,
    #[serde(skip)]
    pub scale: Vec<GradeBand>,
}

impl Group {
    pub fn rules(&self) -> Rules {
        Rules {
            control_type: self.input.control_type,
            admission_threshold: self.input.admission_threshold,
            bonus_cap: self.input.bonus_cap,
            scale: self.scale.clone(),
        }
    }

    pub fn part_of(&self, subject_id: i64) -> Option<usize> {
        self.input.parts.iter().position(|p| p.subject_id == subject_id)
    }
}

/// What the «Оцінювання» tab of a member shows besides the ordinary summary.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupSummary {
    pub id: i64,
    pub name: String,
    /// Index of this subject in `parts`.
    pub position: usize,
    pub bonus_cap: f64,
    pub bonus_earned: f64,
    pub bonus_raw: f64,
    pub credit_work: bool,
    pub parts: Vec<PartSummary>,
}

pub fn of_subject(c: &Connection, subject_id: i64) -> AppResult<Option<Group>> {
    let id: Option<i64> = c
        .query_row("SELECT group_id FROM grading_group_members WHERE subject_id = ?1", [subject_id], |r| r.get(0))
        .optional()?;
    let Some(id) = id else { return Ok(None) };
    let (name, control, threshold, bonus_cap, credit_work, scale): (String, String, Option<f64>, f64, bool, String) = c
        .query_row(
            "SELECT name, control_type, admission_threshold, bonus_cap, credit_work, scale FROM grading_groups WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )?;
    let mut st = c.prepare("SELECT subject_id, max_points FROM grading_group_members WHERE group_id = ?1 ORDER BY position")?;
    let parts = st
        .query_map([id], |r| Ok(Member { subject_id: r.get(0)?, max_points: r.get(1)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(Group {
        id,
        input: GroupInput {
            name,
            control_type: if control == "credit" { ControlType::Credit } else { ControlType::Exam },
            admission_threshold: threshold,
            bonus_cap,
            credit_work,
            parts,
        },
        scale: serde_json::from_str(&scale)?,
    }))
}

fn check(c: &Connection, g: &GroupInput) -> AppResult<()> {
    let reject = |m: &str| Err(AppError::Rejected(m.into()));
    if g.name.trim().is_empty() {
        return reject("Вкажіть назву об'єднаного оцінювання.");
    }
    // two for now; the tables would hold more
    if g.parts.len() != 2 || g.parts[0].subject_id == g.parts[1].subject_id {
        return reject("Оберіть два різні предмети.");
    }
    if g.parts.iter().any(|p| !p.max_points.is_finite() || p.max_points <= 0.0)
        || (g.parts.iter().map(|p| p.max_points).sum::<f64>() - MAX_RATING).abs() > 1e-9
    {
        return reject("Максимуми частин мають бути більшими за 0 і разом давати рівно 100.");
    }
    let in_range = |v: f64| v.is_finite() && (0.0..=MAX_RATING).contains(&v);
    if !g.admission_threshold.is_none_or(in_range) || !in_range(g.bonus_cap) {
        return reject("Поріг допуску та ліміт заохочувальних балів мають бути від 0 до 100.");
    }
    for p in &g.parts {
        let subject = subjects::get_db(c, p.subject_id)?;
        let own = super::store::load(c, p.subject_id)?;
        if own.as_ref().is_some_and(|r| r.yearly) {
            return Err(AppError::Rejected(format!("«{}» - річний предмет: його не можна об'єднати з іншим.", subject.name)));
        }
        let has_exam = own.is_some_and(|r| r.items.iter().any(|i| i.kind == ItemKind::Exam));
        if g.control_type == ControlType::Credit && has_exam {
            return Err(AppError::Rejected(format!(
                "У РСО «{}» є елемент «Екзамен». Для заліку спершу приберіть його.",
                subject.name
            )));
        }
    }
    Ok(())
}

/// Joins two subjects, or changes the rules of the group they already form. All or nothing.
pub fn save(c: &Connection, g: &GroupInput) -> AppResult<()> {
    for p in &g.parts {
        crate::archive::ensure_active(c, p.subject_id)?;
    }
    check(c, g)?;
    let existing: Vec<Option<Group>> = g.parts.iter().map(|p| of_subject(c, p.subject_id)).collect::<AppResult<_>>()?;
    let current = match (&existing[0], &existing[1]) {
        (None, None) => None,
        (Some(a), Some(b)) if a.id == b.id => Some(a),
        _ => return Err(AppError::Rejected("Один із предметів уже входить в інше об'єднане оцінювання.".into())),
    };
    // the scale of part 1 (or the KPI one) at the moment of joining; it stays afterwards
    let scale = match current {
        Some(group) => group.scale.clone(),
        None => super::store::load(c, g.parts[0].subject_id)?.map(|r| r.scale).unwrap_or_else(default_scale),
    };

    atomically(c, || {
        if let Some(group) = current {
            c.execute("DELETE FROM grading_groups WHERE id = ?1", [group.id])?;
        }
        c.execute(
            "INSERT INTO grading_groups (name, control_type, admission_threshold, bonus_cap, credit_work, scale, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                g.name.trim(),
                if g.control_type == ControlType::Credit { "credit" } else { "exam" },
                g.admission_threshold,
                g.bonus_cap,
                g.credit_work,
                serde_json::to_string(&scale)?,
                now_iso()
            ],
        )?;
        let id = c.last_insert_rowid();
        for (position, p) in g.parts.iter().enumerate() {
            c.execute(
                "INSERT INTO grading_group_members (group_id, subject_id, position, max_points) VALUES (?1, ?2, ?3, ?4)",
                params![id, p.subject_id, position as i64, p.max_points],
            )?;
        }
        Ok(())
    })
}

/// «Роз'єднати»: the subjects are graded on their own again. Their items, works and points stay;
/// their own form of control, threshold and scale were never overwritten.
pub fn dissolve(c: &Connection, subject_id: i64) -> AppResult<()> {
    crate::archive::ensure_active(c, subject_id)?;
    let Some(group) = of_subject(c, subject_id)? else { return Ok(()) };
    atomically(c, || {
        for p in &group.input.parts {
            // an exam item added while the group had an exam must stay valid on its own
            if let Some(mut own) = super::store::load(c, p.subject_id)? {
                if own.control_type == ControlType::Credit && own.items.iter().any(|i| i.kind == ItemKind::Exam) {
                    own.control_type = ControlType::Exam;
                    c.execute(
                        "UPDATE subjects SET grading = ?1 WHERE id = ?2",
                        params![serde_json::to_string(&own)?, p.subject_id],
                    )?;
                }
            }
        }
        c.execute("DELETE FROM grading_groups WHERE id = ?1", [group.id])?;
        Ok(())
    })
}

pub fn summary(c: &Connection, group: &Group, subject_id: i64) -> AppResult<Summary> {
    let own = group.part_of(subject_id).ok_or(AppError::NotFound)?;
    let loaded: Vec<(Option<Grading>, Vec<crate::models::Assignment>)> = group
        .input
        .parts
        .iter()
        .map(|p| Ok((super::store::load(c, p.subject_id)?, assignments::list_db(c, Some(p.subject_id))?)))
        .collect::<AppResult<_>>()?;
    let parts: Vec<PartInput> = group
        .input
        .parts
        .iter()
        .zip(&loaded)
        .map(|(p, (g, works))| PartInput {
            subject_id: p.subject_id,
            max_points: p.max_points,
            items: g.as_ref().map(|g| g.items.clone()).unwrap_or_default(),
            works,
        })
        .collect();
    let (mut summary, totals) = combined::combine(&group.rules(), &parts, own);
    summary.group = Some(GroupSummary {
        id: group.id,
        name: group.input.name.clone(),
        position: own,
        bonus_cap: group.input.bonus_cap,
        bonus_earned: totals.bonus_earned,
        bonus_raw: totals.bonus_raw,
        credit_work: group.input.credit_work,
        parts: totals.parts,
    });
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        db::test_conn,
        grading::{combined::tests::izsr_items, grading, item, store},
    };

    fn subject(c: &Connection, name: &str) -> i64 {
        subjects::create_db(c, &subjects::sample(name)).unwrap().id
    }

    fn input(a: i64, b: i64, first: f64, second: f64) -> GroupInput {
        GroupInput {
            name: "ІЗСР (1+2)".into(),
            control_type: ControlType::Credit,
            admission_threshold: None,
            bonus_cap: 10.0,
            credit_work: true,
            parts: vec![Member { subject_id: a, max_points: first }, Member { subject_id: b, max_points: second }],
        }
    }

    fn work(c: &Connection, subject: i64, item: &str, points: f64) -> i64 {
        let mut i = assignments::sample(subject, None);
        i.kind = "other".into();
        i.number = None;
        i.points = Some(points);
        i.rso_item = Some(item.into());
        assignments::create_db(c, &i).unwrap().id
    }

    #[test]
    fn the_maxima_must_be_exactly_a_hundred_and_the_parts_free() {
        let c = test_conn();
        let (a, b, d) = (subject(&c, "ІЗСР 1"), subject(&c, "ІЗСР 2"), subject(&c, "Фізика"));
        for (x, y) in [(70.0, 20.0), (70.0, 40.0), (100.0, 0.0)] {
            assert!(save(&c, &input(a, b, x, y)).is_err(), "{x}+{y}");
        }
        assert!(save(&c, &input(a, a, 70.0, 30.0)).is_err());
        assert!(of_subject(&c, a).unwrap().is_none());
        save(&c, &input(a, b, 70.0, 30.0)).unwrap();
        assert!(save(&c, &input(a, d, 70.0, 30.0)).is_err()); // a is taken
        save(&c, &input(a, b, 60.0, 40.0)).unwrap(); // editing the same pair
        assert_eq!(of_subject(&c, b).unwrap().unwrap().input.parts[0].max_points, 60.0);
    }

    #[test]
    fn a_credit_group_does_not_take_an_exam_item() {
        let c = test_conn();
        let (a, b) = (subject(&c, "А"), subject(&c, "Б"));
        store::save(&c, a, &grading(vec![item("e", "Екзамен", ItemKind::Exam, 1, 40.0)])).unwrap();
        assert!(save(&c, &input(a, b, 70.0, 30.0)).is_err());
    }

    #[test]
    fn joining_and_splitting_keeps_rules_works_and_points() {
        let c = test_conn();
        let (a, b) = (subject(&c, "ІЗСР 1"), subject(&c, "ІЗСР 2"));
        let (items_a, items_b) = izsr_items();
        let mut own = grading(items_a);
        own.admission_threshold = Some(33.0);
        store::save(&c, a, &own).unwrap();
        work(&c, a, "s", 8.0);
        save(&c, &input(a, b, 70.0, 30.0)).unwrap();

        // part 2 has no РСО yet and still shows the whole picture
        let s = store::summary(&c, b).unwrap().unwrap();
        assert_eq!((s.earned, s.items.len()), (8.0, 0));
        // its items are added while merged
        store::save(&c, b, &grading(items_b)).unwrap();
        work(&c, b, "s", 10.0);
        assert_eq!(store::summary(&c, a).unwrap().unwrap().earned, 18.0);

        dissolve(&c, b).unwrap();
        let after_a = store::summary(&c, a).unwrap().unwrap();
        let after_b = store::summary(&c, b).unwrap().unwrap();
        assert!(after_a.group.is_none());
        assert_eq!((after_a.earned, after_b.earned), (8.0, 10.0));
        assert_eq!(after_a.admission.unwrap().threshold, 33.0); // its own rules are back
    }

    #[test]
    fn deleting_a_part_splits_the_pair() {
        let c = test_conn();
        let (a, b) = (subject(&c, "А"), subject(&c, "Б"));
        save(&c, &input(a, b, 70.0, 30.0)).unwrap();
        subjects::delete_db(&c, b).unwrap();
        assert!(of_subject(&c, a).unwrap().is_none());
        let groups: i64 = c.query_row("SELECT COUNT(*) FROM grading_groups", [], |r| r.get(0)).unwrap();
        assert_eq!(groups, 0);
    }

    #[test]
    fn stats_give_both_parts_the_same_result_for_one_rating_row() {
        let c = test_conn();
        let (a, b) = (subject(&c, "А"), subject(&c, "Б"));
        save(&c, &input(a, b, 70.0, 30.0)).unwrap();
        let (items_a, items_b) = izsr_items();
        store::save(&c, a, &grading(items_a)).unwrap();
        store::save(&c, b, &grading(items_b)).unwrap();
        work(&c, a, "s", 8.0);
        work(&c, b, "s", 10.0);
        let stats = store::stats(&c).unwrap();
        let of = |id: i64| stats.iter().find(|s| s.subject_id == id).unwrap().clone();
        for id in [a, b] {
            assert_eq!(of(id).rso.unwrap().earned, 18.0);
            let g = of(id).group.unwrap();
            assert_eq!((g.first_subject_id, g.parts.clone(), g.works.total), (a, vec![70.0, 30.0], 2));
            assert_eq!(of(id).works.total, 1); // own works stay on the subject's card
        }
    }

    #[test]
    fn editing_a_part_checks_against_its_maximum_and_keeps_its_own_rules() {
        let c = test_conn();
        let (a, b) = (subject(&c, "А"), subject(&c, "Б"));
        save(&c, &input(a, b, 70.0, 30.0)).unwrap();
        let p = store::save(&c, b, &grading(vec![item("x", "Семінари", ItemKind::Other, 4, 10.0)])).unwrap();
        assert_eq!(p.warnings, ["Сума максимумів: 40 з 30."]);
        // an exam item is refused: the group ends with a credit
        assert!(store::save(&c, b, &grading(vec![item("e", "Екзамен", ItemKind::Exam, 1, 30.0)])).is_err());
        // the syllabus import is off for merged subjects
        let opts = store::SaveOptions { replace: true, ..Default::default() };
        assert!(store::save_with(&c, b, &grading(vec![item("x", "С", ItemKind::Other, 3, 10.0)]), opts).is_err());
    }

    #[test]
    fn seven_seminars_created_at_once_fill_a_part() {
        use crate::grading::bulk::{create_works, BulkWorks, Entry};
        let c = test_conn();
        let (a, b) = (subject(&c, "ІЗСР 1"), subject(&c, "ІЗСР 2"));
        save(&c, &input(a, b, 70.0, 30.0)).unwrap();
        let entries = (1..=7)
            .map(|n| Entry { item_id: format!("s{n}"), name: format!("Семінар {n}"), number: None, title: format!("Семінар {n}"), max_points: 8.0 })
            .collect();
        create_works(&c, &BulkWorks {
            subject_id: a, kind: "other".into(), description: String::new(), deadline_at: None, status: "todo".into(), entries,
        })
        .unwrap();
        let s = store::summary(&c, b).unwrap().unwrap();
        assert_eq!(s.group.unwrap().parts[0].described, 56.0);
        assert_eq!((s.forecast.remaining_max, s.admission.is_none()), (56.0, true));
    }
}
