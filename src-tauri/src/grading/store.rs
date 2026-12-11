use super::{autocreate, calc, group, keep_ids, validate, validate::Problems, Grading, Item};
use crate::{
    commands::{assignments, subjects},
    db::atomically,
    error::{AppError, AppResult},
    models::Assignment,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub fn load(c: &Connection, subject_id: i64) -> AppResult<Option<Grading>> {
    let raw: Option<String> = c
        .query_row("SELECT grading FROM subjects WHERE id = ?1", [subject_id], |r| r.get(0))
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => AppError::NotFound,
            e => e.into(),
        })?;
    Ok(raw.map(|s| serde_json::from_str(&s)).transpose()?)
}

/// What to do with the works of removed (or shrunk) grading items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OrphanAction {
    /// Delete the works together with their points.
    Delete,
    /// Keep them, but take them out of the grading: they are listed as «Без елемента РСО»
    /// and never matched to another item automatically.
    Keep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeKind {
    /// The item is gone from the new rules.
    Removed,
    /// `count` went down: the works beyond the new count are affected.
    Reduced,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffectedWork {
    pub id: i64,
    pub kind: String,
    pub number: Option<i64>,
    pub title: String,
    pub points: Option<f64>,
}

/// An item of the current rules whose works are touched by a change of the rules.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Affected {
    pub item_id: String,
    pub item_name: String,
    pub change: ChangeKind,
    pub new_count: Option<u32>,
    pub works: Vec<AffectedWork>,
}

/// Works of `old` items that would lose their place in `new`: all works of removed items and
/// the works beyond the new count of shrunk items (in slot order).
pub fn affected(old: &Grading, new: &Grading, works: &[Assignment]) -> Vec<Affected> {
    let (assigned, _) = calc::resolve(&old.items, works);
    let mut out = vec![];
    for (item, mine) in old.items.iter().zip(&assigned) {
        let (change, keep) = match new.items.iter().find(|n| n.id == item.id) {
            None => (ChangeKind::Removed, 0),
            Some(n) if n.count < item.count => (ChangeKind::Reduced, n.count as usize),
            Some(_) => continue,
        };
        let hit: Vec<AffectedWork> = mine
            .iter()
            .skip(keep)
            .map(|w| AffectedWork { id: w.id, kind: w.kind.clone(), number: w.number, title: w.title.clone(), points: w.points })
            .collect();
        if !hit.is_empty() {
            let new_count = (change == ChangeKind::Reduced).then_some(keep as u32);
            out.push(Affected { item_id: item.id.clone(), item_name: item.name.clone(), change, new_count, works: hit });
        }
    }
    out
}

/// What saving `new` would do to the works of this subject (empty when nothing is at stake).
pub fn changes(c: &Connection, subject_id: i64, new: &Grading) -> AppResult<Vec<Affected>> {
    let Some(old) = load(c, subject_id)? else { return Ok(vec![]) };
    Ok(affected(&old, new, &assignments::list_db(c, Some(subject_id))?))
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SaveOptions {
    /// Required when the change touches works (see `changes`).
    pub orphans: Option<OrphanAction>,
    /// The whole РСО is being replaced (syllabus import): works linked explicitly to items that
    /// no longer exist go back to automatic matching instead of asking per item.
    pub replace: bool,
    /// Make works for the items (and counts) this save adds, see `autocreate`.
    pub create_works: bool,
}

/// Saves the rules and, in the same transaction, deals with the works of removed or shrunk items.
/// Structural errors are rejected with a Ukrainian explanation; warnings (e.g. the maxima do not
/// add up to 100 yet) are returned and the rules are saved.
pub fn save_with(c: &Connection, subject_id: i64, g: &Grading, opts: SaveOptions) -> AppResult<Problems> {
    crate::archive::ensure_active(c, subject_id)?;
    let old = load(c, subject_id)?;
    // A part of a combined grading: only its items are saved; its own form of control, threshold
    // and scale stay untouched for the day the pair is split.
    let merged = group::of_subject(c, subject_id)?;
    let (stored, problems) = match &merged {
        Some(m) => {
            if g.yearly {
                return Err(AppError::Rejected("Предмет в об'єднаному оцінюванні не може бути річним.".into()));
            }
            if opts.replace {
                return Err(AppError::Rejected("Імпорт силабуса недоступний для об'єднаного оцінювання.".into()));
            }
            let part = &m.input.parts[m.part_of(subject_id).ok_or(AppError::NotFound)?];
            let problems = validate::check_with(&m.rules().grading(g.items.clone()), part.max_points);
            let mut own = old.clone().unwrap_or_else(|| m.rules().grading(vec![]));
            own.items = g.items.iter().map(|i| Item { semester: None, ..i.clone() }).collect();
            (own, problems)
        }
        None => {
            // semesters mean something only for a yearly subject
            let mut g = g.clone();
            if opts.replace {
                // a new РСО (a syllabus names its items `item-1..N` every time): only an element of
                // the same kind and name keeps its id, and with it its works and points
                g.items = keep_ids(&g.items, old.as_ref().map(|o| o.items.as_slice()).unwrap_or(&[]));
            }
            if !g.yearly {
                g.items.iter_mut().for_each(|i| i.semester = None);
            }
            let problems = validate::check(&g);
            (g, problems)
        }
    };
    if !problems.is_ok() {
        return Err(AppError::Rejected(problems.errors.join(" ")));
    }
    let works = assignments::list_db(c, Some(subject_id))?;

    atomically(c, || {
        if let Some(old) = &old {
            if opts.replace {
                let alive: HashSet<&str> = stored.items.iter().map(|i| i.id.as_str()).collect();
                for w in works.iter().filter(|w| w.rso_item.as_deref().is_some_and(|id| !alive.contains(id))) {
                    c.execute("UPDATE assignments SET rso_item = NULL WHERE id = ?1", [w.id])?;
                }
            } else {
                let hit = affected(old, g, &works);
                if !hit.is_empty() {
                    apply_orphans(c, &hit, opts.orphans)?;
                }
            }
        }
        let n = c.execute(
            "UPDATE subjects SET grading = ?1 WHERE id = ?2",
            params![serde_json::to_string(&stored)?, subject_id],
        )?;
        if n == 0 {
            return Err(AppError::NotFound);
        }
        let mut problems = problems.clone();
        if opts.create_works {
            let before = old.as_ref().map(|o| o.items.as_slice()).unwrap_or(&[]);
            problems.created_works = autocreate::create(c, subject_id, &stored.items, |i| autocreate::new_slots(before, i))?;
        }
        Ok(problems)
    })
}

/// Saves rules that touch no works (first save, edits of names and points, …).
#[cfg(test)]
pub fn save(c: &Connection, subject_id: i64, g: &Grading) -> AppResult<Problems> {
    save_with(c, subject_id, g, SaveOptions::default())
}

/// Applies the user's decision to the affected works; without one nothing may change.
fn apply_orphans(c: &Connection, hit: &[Affected], action: Option<OrphanAction>) -> AppResult<()> {
    if hit.is_empty() {
        return Ok(());
    }
    let action = action
        .ok_or_else(|| AppError::Rejected("Спершу вирішіть, що робити з роботами елементів, які ви змінили.".into()))?;
    for w in hit.iter().flat_map(|a| &a.works) {
        match action {
            OrphanAction::Delete => c.execute("DELETE FROM assignments WHERE id = ?1", [w.id])?,
            OrphanAction::Keep => {
                c.execute("UPDATE assignments SET rso_item = NULL, rso_detached = 1 WHERE id = ?1", [w.id])?
            }
        };
    }
    Ok(())
}

/// «Видалити РСО»: the works of its items are deleted or detached, as the user chose, in the same
/// transaction. Works that belong to no item are not touched.
pub fn clear(c: &Connection, subject_id: i64, orphans: Option<OrphanAction>) -> AppResult<()> {
    crate::archive::ensure_active(c, subject_id)?;
    let old = load(c, subject_id)?;
    atomically(c, || {
        if let Some(old) = &old {
            let none = Grading { items: vec![], ..old.clone() };
            apply_orphans(c, &affected(old, &none, &assignments::list_db(c, Some(subject_id))?), orphans)?;
        }
        if c.execute("UPDATE subjects SET grading = NULL WHERE id = ?1", [subject_id])? == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    })
}

pub fn summary(c: &Connection, subject_id: i64) -> AppResult<Option<calc::Summary>> {
    if let Some(m) = group::of_subject(c, subject_id)? {
        return Ok(Some(group::summary(c, &m, subject_id)?));
    }
    let Some(g) = load(c, subject_id)? else { return Ok(None) };
    let mut s = calc::summarize(&g, &assignments::list_db(c, Some(subject_id))?);
    if g.yearly {
        calc::add_year(&mut s, &g, crate::terms::current(c, crate::commands::terms::today())?.half);
    }
    Ok(Some(s))
}

/// Short per-subject numbers for subject cards and the «Рейтинг» screen.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RsoBrief {
    pub control_type: super::ControlType,
    pub verdict: calc::Verdict,
    /// Points left to a credit (0 for an exam or when already credited).
    pub to_credit: f64,
    pub earned: f64,
    pub max_possible: f64,
    pub grade: Option<String>,
    /// None for a combined grading without admission.
    pub admission: Option<calc::AdmissionStatus>,
    pub threshold: f64,
    pub to_go: f64,
    /// «Річний предмет»: the semester that goes on now («за 1 семестр: 32 з 50»).
    pub year_part: Option<calc::YearPart>,
}

/// A subject's place in a combined grading: «Рейтинг» shows the pair as one row.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupBrief {
    pub id: i64,
    pub name: String,
    pub first_subject_id: i64,
    /// The parts' maxima, part 1 first.
    pub parts: Vec<f64>,
    /// Works of all parts together.
    pub works: calc::WorksProgress,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectStats {
    pub subject_id: i64,
    pub works: calc::WorksProgress,
    pub rso: Option<RsoBrief>,
    pub group: Option<GroupBrief>,
}

pub fn stats(c: &Connection) -> AppResult<Vec<SubjectStats>> {
    let mut out = vec![];
    for s in subjects::list_db(c)? {
        let works = assignments::list_db(c, Some(s.id))?;
        let merged = group::of_subject(c, s.id)?;
        let rso = summary(c, s.id)?.map(|sum| RsoBrief {
            control_type: sum.control_type,
            verdict: sum.verdict,
            to_credit: sum.forecast.credit.as_ref().map_or(0.0, |c| c.needed),
            earned: sum.earned,
            max_possible: sum.forecast.max_possible,
            grade: sum.grade.map(|b| b.grade),
            admission: sum.admission.as_ref().map(|a| a.status),
            threshold: sum.admission.as_ref().map_or(0.0, |a| a.threshold),
            to_go: sum.admission.as_ref().map_or(0.0, |a| a.to_go),
            year_part: sum.year.as_ref().and_then(|y| y.current_part()).cloned(),
        });
        let group = match merged {
            Some(m) => {
                let mut all = vec![];
                for p in &m.input.parts {
                    all.extend(assignments::list_db(c, Some(p.subject_id))?);
                }
                Some(GroupBrief {
                    id: m.id,
                    name: m.input.name.clone(),
                    first_subject_id: m.input.parts[0].subject_id,
                    parts: m.input.parts.iter().map(|p| p.max_points).collect(),
                    works: calc::works_progress(&all),
                })
            }
            None => None,
        };
        out.push(SubjectStats { subject_id: s.id, works: calc::works_progress(&works), rso, group });
    }
    Ok(out)
}

/// Points for one work (the «Скільки балів отримано?» question), checked against its element.
pub fn set_points(c: &Connection, assignment_id: i64, points: f64) -> AppResult<()> {
    crate::archive::ensure_active_of(c, "assignments", assignment_id)?;
    let work = assignments::get_db(c, assignment_id)?;
    if !points.is_finite() || points < 0.0 {
        return Err(AppError::Rejected("Бали не можуть бути від'ємними.".into()));
    }
    if let Some(g) = load(c, work.subject_id)? {
        let works = assignments::list_db(c, Some(work.subject_id))?;
        let (assigned, _) = calc::resolve(&g.items, &works);
        let item = g.items.iter().zip(assigned).find(|(_, ws)| ws.iter().any(|w| w.id == assignment_id)).map(|(i, _)| i);
        if let Some(item) = item.filter(|i| points > i.max_points + 1e-9) {
            return Err(AppError::Rejected(format!("Не більше {} за цим елементом РСО.", super::fmt_num(item.max_points))));
        }
    }
    c.execute(
        "UPDATE assignments SET points = ?1, status = ?2, updated_at = ?3 WHERE id = ?4",
        params![points, assignments::status_after_points(&work.status), crate::db::now_iso(), assignment_id],
    )?;
    Ok(())
}

/// Where a work without an explicit link would count.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    pub item_id: String,
    /// The item already has all its works: this one would add nothing.
    pub extra: bool,
}

/// For the work form: the item a work of this kind and number would count for.
/// `editing` is the work being edited, so that it is not counted twice.
pub fn preview_item(c: &Connection, subject_id: i64, kind: &str, number: Option<i64>, editing: Option<i64>) -> AppResult<Option<Match>> {
    let Some(g) = load(c, subject_id)? else { return Ok(None) };
    let mut works = assignments::list_db(c, Some(subject_id))?;
    works.retain(|w| Some(w.id) != editing);
    let id = editing.unwrap_or(i64::MAX);
    works.push(crate::models::Assignment {
        id,
        subject_id,
        kind: kind.into(),
        number,
        title: String::new(),
        description: String::new(),
        deadline_at: None,
        status: "todo".into(),
        points: None,
        rso_item: None,
        rso_detached: false,
        created_at: String::new(),
        updated_at: String::new(),
    });
    let (assigned, _) = calc::resolve(&g.items, &works);
    Ok(g.items.iter().zip(assigned).find_map(|(item, list)| {
        let at = list.iter().position(|w| w.id == id)?;
        Some(Match { item_id: item.id.clone(), extra: at >= item.count as usize })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        commands::{assignments, subjects},
        db::test_conn,
        grading::{grading, item, over_bonus, ItemKind, Source},
    };

    fn rso() -> Grading {
        grading(vec![
            item("lab", "Лабораторні", ItemKind::Lab, 5, 8.0),
            item("test", "Контрольна", ItemKind::Test, 1, 20.0),
            item("exam", "Екзамен", ItemKind::Exam, 1, 40.0),
        ])
    }

    #[test]
    fn save_load_clear_roundtrip() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("АСД")).unwrap();
        assert!(load(&c, s.id).unwrap().is_none());
        let mut g = rso();
        g.admission_threshold = Some(30.0);
        g.source = Source::Syllabus;
        assert!(save(&c, s.id, &g).unwrap().is_ok());
        assert_eq!(load(&c, s.id).unwrap().unwrap(), g);
        // the raw column is visible through the ordinary subject too
        assert!(subjects::get_db(&c, s.id).unwrap().grading.is_some());
        clear(&c, s.id, None).unwrap();
        assert!(load(&c, s.id).unwrap().is_none());
        assert!(matches!(load(&c, 999), Err(AppError::NotFound)));
        assert!(matches!(clear(&c, 999, None), Err(AppError::NotFound)));
    }

    #[test]
    fn invalid_rules_are_rejected_with_an_explanation_and_warnings_are_kept() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("АСД")).unwrap();
        let mut bad = rso();
        bad.items[0].count = 0;
        match save(&c, s.id, &bad) {
            Err(AppError::Rejected(m)) => assert!(m.contains("«Лабораторні»: кількість"), "{m}"),
            other => panic!("{other:?}"),
        }
        assert!(load(&c, s.id).unwrap().is_none()); // nothing saved

        let mut partial = rso();
        partial.items[0].max_points = 7.0; // sums to 95: allowed while editing
        let p = save(&c, s.id, &partial).unwrap();
        assert_eq!(p.warnings, ["Сума максимумів: 95 з 100."]);
        assert!(load(&c, s.id).unwrap().is_some());
    }

    #[test]
    fn legacy_json_without_optional_fields_loads_with_the_default_scale() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("АСД")).unwrap();
        c.execute(
            "UPDATE subjects SET grading = ?1 WHERE id = ?2",
            params![r#"{"items":[{"id":"x","name":"Лаби","kind":"lab","count":2,"maxPoints":50}]}"#, s.id],
        )
        .unwrap();
        let g = load(&c, s.id).unwrap().unwrap();
        assert_eq!(g.scale.len(), 6);
        assert_eq!((g.admission_threshold, g.source), (None, Source::Manual));
    }

    #[test]
    fn summary_and_stats_use_the_subjects_works() {
        let c = test_conn();
        let with = subjects::create_db(&c, &subjects::sample("АСД")).unwrap();
        let without = subjects::create_db(&c, &subjects::sample("Фізика")).unwrap();
        save(&c, with.id, &rso()).unwrap();

        let mut input = assignments::sample(with.id, None);
        input.number = Some(1);
        input.status = "done".into();
        input.points = Some(8.0);
        assignments::create_db(&c, &input).unwrap();
        input.number = Some(2);
        input.status = "todo".into();
        input.points = None;
        assignments::create_db(&c, &input).unwrap();
        assignments::create_db(&c, &assignments::sample(without.id, None)).unwrap();

        let sum = summary(&c, with.id).unwrap().unwrap();
        assert_eq!(sum.earned, 8.0);
        assert_eq!(sum.items[0].graded, 1);
        assert!(summary(&c, without.id).unwrap().is_none());

        let st = stats(&c).unwrap();
        let a = st.iter().find(|s| s.subject_id == with.id).unwrap();
        assert_eq!((a.works.done, a.works.total), (1, 2));
        let rb = a.rso.as_ref().unwrap();
        assert_eq!((rb.earned, rb.threshold, rb.to_go, rb.grade.as_deref()), (8.0, 36.0, 28.0, Some("FX")));
        assert_eq!(rb.max_possible, 8.0 + 4.0 * 8.0 + 20.0 + 40.0); // 100
        let b = st.iter().find(|s| s.subject_id == without.id).unwrap();
        assert!(b.rso.is_none());
        assert_eq!((b.works.done, b.works.total), (0, 1));
    }

    #[test]
    fn rso_item_link_is_saved_with_the_work() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("АСД")).unwrap();
        let mut input = assignments::sample(s.id, None);
        input.rso_item = Some("  exam ".into());
        let a = assignments::create_db(&c, &input).unwrap();
        assert_eq!(a.rso_item.as_deref(), Some("exam"));
        input.rso_item = Some("  ".into());
        assert_eq!(assignments::update_db(&c, a.id, &input).unwrap().rso_item, None);
    }

    // ---- removing / shrinking items that have works ----

    use crate::{grading::ControlType, models::Assignment};

    /// 8 labs × 10 and two single-test items — «МКР - 2» is the one that gets deleted.
    fn with_two_tests() -> Grading {
        grading(vec![
            item("lab", "Лаби", ItemKind::Lab, 8, 10.0),
            item("m1", "МКР - 1", ItemKind::Test, 1, 10.0),
            item("m2", "МКР - 2", ItemKind::Test, 1, 10.0),
        ])
    }

    fn without_m2(g: &Grading) -> Grading {
        Grading { items: g.items.iter().filter(|i| i.id != "m2").cloned().collect(), ..g.clone() }
    }

    fn add_work(c: &Connection, subject: i64, kind: &str, number: i64, points: f64) -> i64 {
        let mut i = assignments::sample(subject, None);
        i.kind = kind.into();
        i.number = Some(number);
        i.points = Some(points);
        i.status = "done".into();
        assignments::create_db(c, &i).unwrap().id
    }

    fn setup() -> (Connection, i64, i64, i64, i64) {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("КДМ")).unwrap().id;
        save(&c, s, &with_two_tests()).unwrap();
        let lab = add_work(&c, s, "lab", 1, 9.0);
        let t1 = add_work(&c, s, "test", 1, 8.0);
        let t2 = add_work(&c, s, "test", 2, 7.0); // belongs to «МКР - 2»
        (c, s, lab, t1, t2)
    }

    fn work_row(c: &Connection, id: i64) -> Option<Assignment> {
        assignments::get_db(c, id).ok()
    }

    #[test]
    fn removing_an_item_reports_its_works() {
        let (c, s, lab, t1, t2) = setup();
        let hit = changes(&c, s, &without_m2(&with_two_tests())).unwrap();
        assert_eq!(hit.len(), 1);
        assert_eq!((hit[0].item_id.as_str(), hit[0].item_name.as_str(), hit[0].change), ("m2", "МКР - 2", ChangeKind::Removed));
        assert_eq!(hit[0].works.iter().map(|w| (w.id, w.number, w.points)).collect::<Vec<_>>(), [(t2, Some(2), Some(7.0))]);
        // nothing at stake: renaming, other points, a new item, an empty item
        let mut renamed = with_two_tests();
        renamed.items[2].name = "Друга МКР".into();
        renamed.items[0].max_points = 12.0;
        renamed.items.push(item("new", "Нове", ItemKind::Bonus, 1, 5.0));
        assert!(changes(&c, s, &renamed).unwrap().is_empty());
        let _ = (lab, t1);
    }

    #[test]
    fn delete_mode_removes_the_works_with_their_points_and_saves_the_rules() {
        let (c, s, lab, t1, t2) = setup();
        let g = without_m2(&with_two_tests());
        save_with(&c, s, &g, SaveOptions { orphans: Some(OrphanAction::Delete), ..Default::default() }).unwrap();

        assert!(work_row(&c, t2).is_none(), "the work of the removed item is gone");
        assert!(work_row(&c, lab).is_some() && work_row(&c, t1).is_some());
        assert_eq!(load(&c, s).unwrap().unwrap(), g);
        let sum = summary(&c, s).unwrap().unwrap();
        assert_eq!(sum.earned, 9.0 + 8.0); // the 7 points left with the work
        assert!(sum.unassigned.is_empty());
        assert_eq!(sum.items[1].slots.len(), 1); // «МКР - 1» has just its own slot
    }

    #[test]
    fn keep_mode_detaches_the_work_and_it_is_not_matched_to_the_sibling_item() {
        let (c, s, _lab, t1, t2) = setup();
        let g = without_m2(&with_two_tests());
        save_with(&c, s, &g, SaveOptions { orphans: Some(OrphanAction::Keep), ..Default::default() }).unwrap();

        let kept = work_row(&c, t2).unwrap();
        assert_eq!((kept.rso_item.clone(), kept.rso_detached, kept.points), (None, true, Some(7.0))); // still there, with its points
        let sum = summary(&c, s).unwrap().unwrap();
        // «МКР - 1» keeps exactly one slot — its own work — instead of a second grey one
        let m1 = sum.items.iter().find(|i| i.id == "m1").unwrap();
        assert_eq!(m1.slots.iter().map(|x| x.assignment_id).collect::<Vec<_>>(), [Some(t1)]);
        assert!(m1.slots.iter().all(|x| !x.extra));
        assert_eq!(sum.earned, 9.0 + 8.0); // its 7 points are not counted
        assert_eq!(sum.unassigned, [t2]);

        // stays detached when the rules change again, even if a new item of the same kind appears
        let mut again = g.clone();
        again.items.push(item("m3", "МКР - 3", ItemKind::Test, 1, 10.0));
        assert!(changes(&c, s, &again).unwrap().is_empty());
        save(&c, s, &again).unwrap();
        let sum = summary(&c, s).unwrap().unwrap();
        assert_eq!(sum.unassigned, [t2]);
        assert_eq!(sum.items.iter().find(|i| i.id == "m3").unwrap().graded, 0);
    }

    #[test]
    fn an_explicitly_linked_work_is_affected_too() {
        let (c, s, _lab, _t1, t2) = setup();
        c.execute("UPDATE assignments SET rso_item = 'm2' WHERE id = ?1", [t2]).unwrap();
        let g = without_m2(&with_two_tests());
        assert_eq!(changes(&c, s, &g).unwrap()[0].works[0].id, t2);
        save_with(&c, s, &g, SaveOptions { orphans: Some(OrphanAction::Keep), ..Default::default() }).unwrap();
        let kept = work_row(&c, t2).unwrap();
        assert_eq!((kept.rso_item, kept.rso_detached), (None, true));
    }

    #[test]
    fn saving_without_a_decision_is_refused_and_changes_nothing() {
        let (c, s, _lab, _t1, t2) = setup();
        match save_with(&c, s, &without_m2(&with_two_tests()), SaveOptions::default()) {
            Err(AppError::Rejected(m)) => assert!(m.contains("вирішіть, що робити з роботами"), "{m}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(load(&c, s).unwrap().unwrap(), with_two_tests());
        let w = work_row(&c, t2).unwrap();
        assert_eq!((w.rso_detached, w.points), (false, Some(7.0)));
    }

    #[test]
    fn saving_is_one_transaction() {
        let (c, s, _lab, t1, t2) = setup();
        // make the last step (writing the rules) fail after the works were already handled
        c.execute_batch(
            "CREATE TRIGGER boom BEFORE UPDATE OF grading ON subjects BEGIN SELECT RAISE(ABORT, 'boom'); END;",
        )
        .unwrap();
        for action in [OrphanAction::Delete, OrphanAction::Keep] {
            let r = save_with(&c, s, &without_m2(&with_two_tests()), SaveOptions { orphans: Some(action), ..Default::default() });
            assert!(r.is_err(), "{action:?}");
            // rolled back: the work is still there, not detached, rules unchanged
            let w = work_row(&c, t2).unwrap_or_else(|| panic!("{action:?}: work was deleted"));
            assert_eq!((w.rso_detached, w.rso_item.clone(), w.points), (false, None, Some(7.0)), "{action:?}");
            assert!(work_row(&c, t1).is_some());
            assert_eq!(load(&c, s).unwrap().unwrap(), with_two_tests());
        }
    }

    #[test]
    fn lowering_the_count_affects_only_the_works_beyond_it() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("КДМ")).unwrap().id;
        let g = grading(vec![item("lab", "Лаби", ItemKind::Lab, 3, 10.0)]);
        save(&c, s, &g).unwrap();
        let ids: Vec<i64> = (1..=3).map(|n| add_work(&c, s, "lab", n, n as f64)).collect();

        let mut fewer = g.clone();
        fewer.items[0].count = 2;
        let hit = changes(&c, s, &fewer).unwrap();
        assert_eq!(hit.len(), 1);
        assert_eq!((hit[0].change, hit[0].new_count), (ChangeKind::Reduced, Some(2)));
        assert_eq!(hit[0].works.iter().map(|w| w.id).collect::<Vec<_>>(), [ids[2]]); // lab №3 only

        // keep → detached, the other two stay in the item
        save_with(&c, s, &fewer, SaveOptions { orphans: Some(OrphanAction::Keep), ..Default::default() }).unwrap();
        let sum = summary(&c, s).unwrap().unwrap();
        assert_eq!(sum.items[0].slots.len(), 2);
        assert!(sum.items[0].slots.iter().all(|x| !x.extra));
        assert_eq!((sum.earned, sum.unassigned.clone()), (1.0 + 2.0, vec![ids[2]]));

        // delete → gone (fresh data)
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("КДМ")).unwrap().id;
        save(&c, s, &g).unwrap();
        let ids: Vec<i64> = (1..=3).map(|n| add_work(&c, s, "lab", n, n as f64)).collect();
        save_with(&c, s, &fewer, SaveOptions { orphans: Some(OrphanAction::Delete), ..Default::default() }).unwrap();
        assert!(work_row(&c, ids[2]).is_none() && work_row(&c, ids[1]).is_some());

        // fewer works than the new count → nothing to ask about
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("КДМ")).unwrap().id;
        save(&c, s, &g).unwrap();
        add_work(&c, s, "lab", 1, 1.0);
        assert!(changes(&c, s, &fewer).unwrap().is_empty());
    }

    /// `setup` plus a work detached by hand and one no item of the rules accepts.
    fn setup_with_strays() -> (Connection, i64, [i64; 3], [i64; 2]) {
        let (c, s, lab, t1, t2) = setup();
        let detached = add_work(&c, s, "test", 3, 4.0);
        c.execute("UPDATE assignments SET rso_detached = 1 WHERE id = ?1", [detached]).unwrap();
        let no_item = add_work(&c, s, "coursework", 1, 5.0);
        (c, s, [lab, t1, t2], [detached, no_item])
    }

    fn link(c: &Connection, id: i64) -> (Option<String>, bool, Option<f64>) {
        let w = work_row(c, id).unwrap_or_else(|| panic!("work {id} is gone"));
        (w.rso_item, w.rso_detached, w.points)
    }

    #[test]
    fn deleting_the_rso_with_its_works() {
        let (c, s, linked, strays) = setup_with_strays();
        let before = strays.map(|id| link(&c, id));
        clear(&c, s, Some(OrphanAction::Delete)).unwrap();
        assert!(load(&c, s).unwrap().is_none());
        assert!(linked.iter().all(|id| work_row(&c, *id).is_none()));
        assert_eq!(strays.map(|id| link(&c, id)), before);
    }

    #[test]
    fn deleting_only_the_rso_detaches_the_works_and_keeps_their_points() {
        let (c, s, linked, strays) = setup_with_strays();
        let before = strays.map(|id| link(&c, id));
        let points = linked.map(|id| link(&c, id).2);
        clear(&c, s, Some(OrphanAction::Keep)).unwrap();
        assert!(load(&c, s).unwrap().is_none());
        for (id, points) in linked.into_iter().zip(points) {
            assert_eq!(link(&c, id), (None, true, points));
        }
        assert_eq!(strays.map(|id| link(&c, id)), before);
    }

    #[test]
    fn deleting_the_rso_needs_a_decision_when_it_has_works() {
        let (c, s, linked, _) = setup_with_strays();
        assert!(matches!(clear(&c, s, None), Err(AppError::Rejected(_))));
        assert_eq!(load(&c, s).unwrap().unwrap(), with_two_tests());
        assert!(linked.iter().all(|id| !link(&c, *id).1));
    }

    #[test]
    fn deleting_the_rso_is_one_transaction() {
        let (c, s, linked, _) = setup_with_strays();
        let before = linked.map(|id| link(&c, id));
        c.execute_batch("CREATE TRIGGER boom BEFORE UPDATE OF grading ON subjects BEGIN SELECT RAISE(ABORT, 'boom'); END;")
            .unwrap();
        for action in [OrphanAction::Delete, OrphanAction::Keep] {
            assert!(clear(&c, s, Some(action)).is_err(), "{action:?}");
            assert_eq!(linked.map(|id| link(&c, id)), before, "{action:?}");
            assert_eq!(load(&c, s).unwrap().unwrap(), with_two_tests());
        }
    }

    #[test]
    fn works_of_other_subjects_are_never_touched() {
        let (c, s, _lab, _t1, t2) = setup();
        let other = subjects::create_db(&c, &subjects::sample("ОП")).unwrap().id;
        let foreign = add_work(&c, other, "test", 2, 5.0);
        save_with(&c, s, &without_m2(&with_two_tests()), SaveOptions { orphans: Some(OrphanAction::Delete), ..Default::default() }).unwrap();
        assert!(work_row(&c, t2).is_none());
        let f = work_row(&c, foreign).unwrap();
        assert_eq!((f.points, f.rso_detached), (Some(5.0), false));
    }

    #[test]
    fn replacing_the_whole_rso_resets_dead_explicit_links_without_asking() {
        let (c, s, _lab, t1, t2) = setup();
        c.execute("UPDATE assignments SET rso_item = 'm2' WHERE id = ?1", [t2]).unwrap();
        c.execute("UPDATE assignments SET rso_detached = 1 WHERE id = ?1", [t1]).unwrap(); // detached earlier
        let syllabus = Grading {
            items: vec![item("item-1", "МКР", ItemKind::Test, 2, 10.0), item("item-2", "Лаби", ItemKind::Lab, 8, 10.0)],
            ..with_two_tests()
        };
        // no orphan decision is needed in replace mode
        save_with(&c, s, &syllabus, SaveOptions { replace: true, ..Default::default() }).unwrap();
        let w2 = work_row(&c, t2).unwrap();
        assert_eq!((w2.rso_item, w2.rso_detached), (None, false)); // back to automatic matching by kind
        assert!(work_row(&c, t1).unwrap().rso_detached); // a deliberate detachment survives
        let sum = summary(&c, s).unwrap().unwrap();
        assert_eq!(sum.items[0].slots.iter().filter_map(|x| x.assignment_id).collect::<Vec<_>>(), [t2]);
        assert_eq!(sum.unassigned, [t1]);
    }

    /// BUG-13: a parsed syllabus names its items `item-1..N` every time, so a second import used to
    /// hand the works (and points) of the old `item-1` to whatever the new `item-1` was.
    #[test]
    fn a_second_syllabus_never_moves_works_into_other_items() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("ОП")).unwrap().id;
        let import = |items: Vec<Item>| {
            let opts = SaveOptions { replace: true, create_works: true, ..Default::default() };
            save_with(&c, s, &grading(items), opts).unwrap().created_works
        };
        let first = vec![
            item("item-1", "Лабораторні", ItemKind::Lab, 4, 10.0),
            item("item-2", "МКР", ItemKind::Test, 1, 20.0),
            item("item-3", "Екзамен", ItemKind::Exam, 1, 40.0),
        ];
        assert_eq!(import(first), 6);
        for w in assignments::list_db(&c, Some(s)).unwrap() {
            store_points(&c, w.id, 5.0);
        }
        let second = vec![
            item("item-1", "Практичні", ItemKind::Practical, 8, 5.0),
            item("item-2", "Контрольні", ItemKind::Test, 2, 30.0),
            over_bonus("item-3", "Активність", 1, 10.0),
        ];
        // 8 practicals, the second test and the bonus; the old МКР stays as «Контрольна №1»
        assert_eq!(import(second), 10);
        let sum = summary(&c, s).unwrap().unwrap();
        let works = assignments::list_db(&c, Some(s)).unwrap();
        let kind_of = |id: i64| works.iter().find(|w| w.id == id).unwrap().kind.clone();
        for it in &sum.items {
            for id in it.slots.iter().filter_map(|x| x.assignment_id) {
                assert_eq!(kind_of(id), autocreate::work_kind(it.kind), "{} holds a work of another kind", it.name);
            }
        }
        let practicals = &sum.items[0];
        assert_eq!(practicals.slots.iter().filter(|x| x.assignment_id.is_some()).count(), 8);
        assert_eq!(practicals.earned, 0.0);
        assert_eq!(sum.items[2].earned, 0.0); // the exam's points are not a bonus
        // no explicit link points at an item that is not there any more
        let ids: Vec<&str> = sum.items.iter().map(|i| i.id.as_str()).collect();
        for w in &works {
            if let Some(link) = &w.rso_item {
                assert!(ids.contains(&link.as_str()), "{} links to {link}", w.id);
                let target = sum.items.iter().find(|i| &i.id == link).unwrap();
                assert_eq!(w.kind, autocreate::work_kind(target.kind));
            }
        }
    }

    fn store_points(c: &Connection, id: i64, points: f64) {
        c.execute("UPDATE assignments SET points = ?1 WHERE id = ?2", params![points, id]).unwrap();
    }

    #[test]
    fn linking_a_detached_work_again_counts_it() {
        let (c, s, _lab, _t1, t2) = setup();
        save_with(&c, s, &without_m2(&with_two_tests()), SaveOptions { orphans: Some(OrphanAction::Keep), ..Default::default() }).unwrap();
        let w = assignments::get_db(&c, t2).unwrap();
        let mut input = assignments::sample(s, None);
        input.kind = w.kind.clone();
        input.number = w.number;
        input.points = w.points;
        input.status = w.status.clone();
        input.rso_item = Some("m1".into()); // «Прив'язати до елемента»
        input.rso_detached = true; // a stale flag must not win over a link
        let w = assignments::update_db(&c, t2, &input).unwrap();
        assert_eq!((w.rso_item.as_deref(), w.rso_detached), (Some("m1"), false));
        let sum = summary(&c, s).unwrap().unwrap();
        assert!(sum.unassigned.is_empty());
        let m1 = sum.items.iter().find(|i| i.id == "m1").unwrap();
        assert!(m1.slots.iter().any(|x| x.assignment_id == Some(t2) && x.extra)); // linked, but beyond its count of 1
    }

    // ---- form of control ----

    fn exam_rso() -> Grading {
        grading(vec![
            item("lab", "Лаби", ItemKind::Lab, 8, 5.0), // 40
            item("test", "Контрольна", ItemKind::Test, 1, 20.0),
            item("exam", "Екзамен", ItemKind::Exam, 1, 40.0),
        ])
    }

    /// The same rules as a credit: no exam, the 40 points moved into the semester.
    fn credit_rso() -> Grading {
        grading(vec![
            item("lab", "Лаби", ItemKind::Lab, 8, 10.0), // 80
            item("test", "Контрольна", ItemKind::Test, 1, 20.0),
        ])
        .with_control(ControlType::Credit)
    }

    trait WithControl {
        fn with_control(self, c: ControlType) -> Self;
    }
    impl WithControl for Grading {
        fn with_control(mut self, c: ControlType) -> Self {
            self.control_type = c;
            self
        }
    }

    #[test]
    fn rules_saved_before_control_types_existed_are_exams() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("АСД")).unwrap().id;
        c.execute(
            "UPDATE subjects SET grading = ?1 WHERE id = ?2",
            params![r#"{"items":[{"id":"e","name":"Екзамен","kind":"exam","count":1,"maxPoints":40},{"id":"l","name":"Лаби","kind":"lab","count":6,"maxPoints":10}],"admissionThreshold":null,"scale":[{"grade":"A","min":95.0},{"grade":"FX","min":0.0}],"source":"manual"}"#, s],
        )
        .unwrap();
        let g = load(&c, s).unwrap().unwrap();
        assert_eq!(g.control_type, ControlType::Exam);
        let sum = summary(&c, s).unwrap().unwrap();
        assert_eq!(sum.control_type, ControlType::Exam);
        assert!(sum.forecast.credit.is_none());
        // saving writes the field out explicitly
        save(&c, s, &g).unwrap();
        let raw: String = c.query_row("SELECT grading FROM subjects WHERE id = ?1", [s], |r| r.get(0)).unwrap();
        assert!(raw.contains("\"controlType\":\"exam\""), "{raw}");
    }

    #[test]
    fn switching_from_exam_to_credit_with_an_exam_item_is_refused_until_it_is_removed() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("АСД")).unwrap().id;
        save(&c, s, &exam_rso()).unwrap();
        let exam_work = add_work(&c, s, "other", 1, 31.0);
        c.execute("UPDATE assignments SET rso_item = 'exam' WHERE id = ?1", [exam_work]).unwrap();

        // only flipping the switch keeps the exam item → rejected, nothing changes
        let flipped = exam_rso().with_control(ControlType::Credit);
        match save(&c, s, &flipped) {
            Err(AppError::Rejected(m)) => assert!(m.contains("для заліку елемент типу «Екзамен» не потрібен"), "{m}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(load(&c, s).unwrap().unwrap().control_type, ControlType::Exam);

        // removing the exam item asks about its work, like any removed item
        let hit = changes(&c, s, &credit_rso()).unwrap();
        assert_eq!((hit.len(), hit[0].item_id.as_str(), hit[0].works[0].id), (1, "exam", exam_work));
        save_with(&c, s, &credit_rso(), SaveOptions { orphans: Some(OrphanAction::Keep), ..Default::default() }).unwrap();
        let g = load(&c, s).unwrap().unwrap();
        assert_eq!(g.control_type, ControlType::Credit);
        assert!(g.items.iter().all(|i| i.kind != ItemKind::Exam));
        assert!(work_row(&c, exam_work).unwrap().rso_detached);

        // and back: a credit can become an exam again
        save(&c, s, &exam_rso()).unwrap();
        assert_eq!(load(&c, s).unwrap().unwrap().control_type, ControlType::Exam);
    }

    #[test]
    fn the_brief_for_cards_carries_the_verdict_and_points_to_the_credit() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("АСД")).unwrap().id;
        save(&c, s, &credit_rso()).unwrap();
        for n in 1..=5 {
            add_work(&c, s, "lab", n, 10.0); // 50
        }
        let st = stats(&c).unwrap();
        let b = st[0].rso.as_ref().unwrap();
        assert_eq!((b.control_type, b.verdict, b.earned, b.to_credit), (ControlType::Credit, calc::Verdict::NotCredited, 50.0, 10.0));
        assert_eq!((b.admission, b.threshold, b.to_go), (None, 0.0, 0.0)); // the rating shows no admission
        assert_eq!(b.grade.as_deref(), Some("FX")); // grade by the scale, as for an exam
        add_work(&c, s, "lab", 6, 10.0); // 60
        let b = stats(&c).unwrap().remove(0).rso.unwrap();
        assert_eq!((b.verdict, b.to_credit, b.grade.as_deref()), (calc::Verdict::Credited, 0.0, Some("E")));
    }

    #[test]
    fn preview_says_where_a_work_would_count() {
        let c = test_conn();
        let id = subjects::create_db(&c, &subjects::sample("Предмет")).unwrap().id;
        let g = crate::grading::grading(vec![
            crate::grading::item("a", "Лабораторні 1-2", crate::grading::ItemKind::Lab, 2, 5.0),
            crate::grading::item("b", "Лабораторна 3", crate::grading::ItemKind::Lab, 1, 10.0),
        ]);
        save(&c, id, &g).unwrap();
        let at = |number, skip| preview_item(&c, id, "lab", Some(number), skip).unwrap();
        assert_eq!(at(3, None), Some(Match { item_id: "b".into(), extra: false }));
        let mut w = assignments::sample(id, None);
        w.kind = "lab".into();
        w.number = Some(3);
        let work = assignments::create_db(&c, &w).unwrap();
        assert_eq!(at(3, None), Some(Match { item_id: "b".into(), extra: true }));
        // editing that very work does not count it twice
        assert_eq!(at(3, Some(work.id)), Some(Match { item_id: "b".into(), extra: false }));
        assert_eq!(preview_item(&c, id, "test", Some(1), None).unwrap(), None);
    }

    #[test]
    fn handing_in_with_and_without_points() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("ОП")).unwrap().id;
        let g = crate::grading::grading(vec![crate::grading::item("l", "Лабораторні", crate::grading::ItemKind::Lab, 2, 8.0)]);
        save(&c, s, &g).unwrap();
        let work = |n: i64| {
            let mut w = assignments::sample(s, None);
            w.kind = "lab".into();
            w.number = Some(n);
            assignments::create_db(&c, &w).unwrap().id
        };
        let (first, second) = (work(1), work(2));
        let total = || summary(&c, s).unwrap().unwrap();

        // «Пропустити»: the status changes, nothing is scored
        assignments::set_status_db(&c, first, "submitted").unwrap();
        assert_eq!((total().earned, total().forecast.remaining_max), (0.0, 16.0));

        assert!(set_points(&c, first, 8.5).is_err()); // more than the element gives
        assert!(set_points(&c, first, -1.0).is_err());
        assignments::set_status_db(&c, second, "submitted").unwrap();
        set_points(&c, second, 7.0).unwrap();
        assert_eq!((total().earned, total().forecast.remaining_max), (7.0, 8.0));
        let e = total().forecast.targets.iter().find(|t| t.grade == "E").unwrap().needed;
        assert_eq!(e, 53.0);

        // «Здано» is final; the points stay
        assert!(assignments::set_status_db(&c, second, "in_progress").is_err());
        assert_eq!(assignments::get_db(&c, second).unwrap().points, Some(7.0));
        assert_eq!(total().earned, 7.0);
    }
}
