//! Summary of a subject's grading: which work counts for which item, points earned,
//! grade, admission status, forecast. Pure functions over `Grading` + the subject's works.

use super::{fsum, BonusMode, ControlType, GradeBand, Grading, Item, ItemKind, CREDIT_PASS_POINTS, EPS, MAX_RATING};
use crate::models::Assignment;
use serde::Serialize;

pub(crate) const CLOSED: [&str; 2] = ["done", "submitted"];

/// Which grading items can a work of this kind count for?
fn accepts(work_kind: &str, item: ItemKind) -> bool {
    match work_kind {
        "lab" => item == ItemKind::Lab,
        "practical" => item == ItemKind::Practical,
        "coursework" => item == ItemKind::Coursework,
        "rgr" => item == ItemKind::Rgr,
        "test" => item == ItemKind::Test,
        "exam" => item == ItemKind::Exam,
        "bonus" => item == ItemKind::Bonus,
        _ => matches!(item, ItemKind::Exam | ItemKind::Bonus | ItemKind::Other),
    }
}

fn order(a: &&Assignment) -> (i64, i64) {
    (a.number.unwrap_or(i64::MAX), a.id)
}

/// With several items of one kind ("Лабораторні 1–3", "Лабораторні 4–6") work №5 belongs to the
/// item whose number range contains it; unnumbered works fill the items in order.
fn pick_by_number(items: &[Item], candidates: &[usize], assigned: &[Vec<&Assignment>], work: &Assignment) -> usize {
    if let Some(n) = work.number.filter(|n| *n >= 1) {
        let mut end = 0i64;
        for &i in candidates {
            end += items[i].count as i64;
            if n <= end {
                return i;
            }
        }
        return *candidates.last().unwrap();
    }
    candidates
        .iter()
        .copied()
        .find(|&i| assigned[i].len() < items[i].count as usize)
        .unwrap_or(*candidates.last().unwrap())
}

/// Assigns every work to a grading item. Priority: explicit `rso_item`, then the single item of
/// a matching kind, then number ranges / order among several items of one kind. A plain "other"
/// work is ambiguous between exam / bonus / other items and needs an explicit link.
///
/// Matching by kind and number is only for works that were never linked. A work that was taken
/// out on purpose (`rso_detached`) or whose explicit item no longer exists is not matched to
/// anything: it waits in the "no item" list until the user links it.
pub(crate) fn resolve<'a>(items: &[Item], works: &'a [Assignment]) -> (Vec<Vec<&'a Assignment>>, Vec<i64>) {
    let mut assigned: Vec<Vec<&Assignment>> = vec![vec![]; items.len()];
    let mut unassigned = vec![];
    let mut rest: Vec<&Assignment> = vec![];

    for w in works {
        match w.rso_item.as_deref() {
            Some(id) => match items.iter().position(|it| it.id == id) {
                Some(i) => assigned[i].push(w),
                None => unassigned.push(w.id), // its item is gone
            },
            None if w.rso_detached => unassigned.push(w.id),
            None => rest.push(w),
        }
    }
    rest.sort_by_key(order);
    for w in rest {
        let candidates: Vec<usize> = (0..items.len()).filter(|&i| accepts(&w.kind, items[i].kind)).collect();
        match candidates.as_slice() {
            [] => unassigned.push(w.id),
            [only] => assigned[*only].push(w),
            _ if w.kind == "other" => unassigned.push(w.id),
            _ => {
                let i = pick_by_number(items, &candidates, &assigned, w);
                assigned[i].push(w);
            }
        }
    }
    for list in &mut assigned {
        list.sort_by_key(order);
    }
    (assigned, unassigned)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    pub assignment_id: Option<i64>,
    pub kind: Option<String>,
    pub number: Option<i64>,
    pub title: Option<String>,
    pub status: Option<String>,
    /// Points entered for the work (None = not graded yet).
    pub points: Option<f64>,
    pub closed: bool,
    /// More works than the item's `count`: shown, but they add nothing.
    pub extra: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSummary {
    pub id: String,
    pub name: String,
    pub kind: ItemKind,
    /// Only a bonus has a mode that matters.
    pub bonus_mode: BonusMode,
    /// Number of the item's first work among items of the same kind (labs 4–6 → 4).
    pub first_number: i64,
    pub count: u32,
    pub max_points: f64,
    pub total_max: f64,
    pub earned: f64,
    pub graded: u32,
    /// Points still available from works that have no points yet.
    pub remaining_max: f64,
    pub slots: Vec<Slot>,
    /// «Річний предмет» only: the semester of the element.
    pub semester: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AdmissionStatus {
    Admitted,
    /// Not yet, but still reachable with the points left.
    Possible,
    Impossible,
}

/// What the subject's standing means for its form of control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Credit: 60 or more points.
    Credited,
    /// Exam: the threshold is reached.
    AdmittedToExam,
    /// The threshold is not reached yet, but still can be.
    Possible,
    /// The threshold can no longer be reached.
    NotAdmitted,
    /// Credit: below 60 so far. A credit has no admission.
    NotCredited,
    /// Combined exam without admission.
    NoAdmission,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub earned: f64,
    pub max: f64,
    pub remaining_max: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Admission {
    pub threshold: f64,
    pub threshold_is_default: bool,
    pub semester_earned: f64,
    pub to_go: f64,
    pub max_reachable: f64,
    pub status: AdmissionStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub grade: String,
    pub min: f64,
    pub needed: f64,
    pub achieved: bool,
    pub reachable: bool,
}

/// How far a credit is: 60 points.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditGoal {
    pub min: f64,
    pub needed: f64,
    pub achieved: bool,
    pub reachable: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Forecast {
    /// «Ще можна отримати»: the most that can still be added to the sum, within the 100.
    /// A bonus on top of the 100 is not in it (see `bonus_left`).
    pub remaining_max: f64,
    /// Points of the bonuses on top of the 100 that are not earned yet: shown apart, «+15 бонус».
    pub bonus_left: f64,
    pub max_possible: f64,
    /// Only for a credit: points still needed for «Зараховано».
    pub credit: Option<CreditGoal>,
    /// Every grade with a positive threshold, best first.
    pub targets: Vec<Target>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub control_type: ControlType,
    pub verdict: Verdict,
    pub items: Vec<ItemSummary>,
    /// Works that count for no item: detached on purpose, their item was removed, or ambiguous
    /// ("other" without a link). Shown in «Без елемента РСО» until linked to an item.
    pub unassigned: Vec<i64>,
    pub earned: f64,
    pub grade: Option<GradeBand>,
    pub semester: Part,
    /// Only for an exam (and not for a combined one without admission).
    pub admission: Option<Admission>,
    pub forecast: Forecast,
    /// Set when the subject is part of a combined grading (see `group`).
    pub group: Option<super::group::GroupSummary>,
    /// «Річний предмет»: the two semesters apart (see `add_year`).
    pub year: Option<Year>,
}

/// One semester of a yearly subject.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearPart {
    pub half: u8,
    pub earned: f64,
    pub max: f64,
    pub remaining_max: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Year {
    /// The semester that goes on now (1 or 2).
    pub current: u8,
    pub parts: Vec<YearPart>,
}

impl Year {
    pub fn current_part(&self) -> Option<&YearPart> {
        self.parts.iter().find(|p| p.half == self.current)
    }
}

/// A yearly subject: the points of each semester apart. The total, the admission and the forecast
/// stay those of the whole year; during the 1st semester there is no grade yet (it is given at
/// the end of the year).
pub fn add_year(s: &mut Summary, g: &Grading, current: u8) {
    if !g.yearly {
        return;
    }
    let over = |i: &&ItemSummary| i.kind == ItemKind::Bonus && i.bonus_mode == BonusMode::Over;
    let parts = [1u8, 2]
        .into_iter()
        .map(|half| {
            let of = |i: &&ItemSummary| i.semester == Some(half);
            YearPart {
                half,
                earned: fsum(s.items.iter().filter(of).map(|i| i.earned)),
                max: g.half_max(half),
                remaining_max: fsum(s.items.iter().filter(of).filter(|i| !over(i)).map(|i| i.remaining_max)),
            }
        })
        .collect();
    if current == 1 {
        s.grade = None;
    }
    s.year = Some(Year { current, parts });
}

fn item_summary(item: &Item, first_number: i64, works: &[&Assignment]) -> ItemSummary {
    let count = item.count as usize;
    let mut slots: Vec<Slot> = works
        .iter()
        .enumerate()
        .map(|(i, w)| Slot {
            assignment_id: Some(w.id),
            kind: Some(w.kind.clone()),
            number: w.number,
            title: Some(w.title.clone()),
            status: Some(w.status.clone()),
            points: w.points,
            closed: CLOSED.contains(&w.status.as_str()),
            extra: i >= count,
        })
        .collect();
    while slots.len() < count {
        slots.push(Slot {
            assignment_id: None,
            kind: None,
            number: None,
            title: None,
            status: None,
            points: None,
            closed: false,
            extra: false,
        });
    }
    let counted = slots.iter().filter(|s| !s.extra);
    let earned = fsum(counted.clone().filter_map(|s| s.points).map(|p| p.clamp(0.0, item.max_points)));
    let graded = counted.filter(|s| s.points.is_some()).count() as u32;
    ItemSummary {
        id: item.id.clone(),
        name: item.name.clone(),
        kind: item.kind,
        bonus_mode: item.bonus_mode,
        first_number,
        count: item.count,
        max_points: item.max_points,
        total_max: item.total_max(),
        earned,
        graded,
        remaining_max: (item.count - graded) as f64 * item.max_points,
        slots,
        semester: item.semester,
    }
}

pub fn summarize(g: &Grading, works: &[Assignment]) -> Summary {
    let (assigned, unassigned) = resolve(&g.items, works);
    let items: Vec<ItemSummary> = g
        .items
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let before: u32 = g.items[..i].iter().filter(|p| p.kind == it.kind).map(|p| p.count).sum();
            item_summary(it, before as i64 + 1, &assigned[i])
        })
        .collect();

    let earned = fsum(items.iter().map(|i| i.earned)).min(MAX_RATING);
    let over = |i: &&ItemSummary| i.kind == ItemKind::Bonus && i.bonus_mode == BonusMode::Over;
    // what can still be added to the sum: never more than is left up to 100
    let remaining_sum = fsum(items.iter().filter(|i| !over(i)).map(|i| i.remaining_max)).min((MAX_RATING - earned).max(0.0));
    let bonus_left = fsum(items.iter().filter(over).map(|i| i.remaining_max));
    let in_semester = |i: &&ItemSummary| i.kind != ItemKind::Exam;
    let semester = Part {
        earned: fsum(items.iter().filter(in_semester).map(|i| i.earned)),
        max: g.semester_max(),
        remaining_max: fsum(items.iter().filter(in_semester).filter(|i| !over(i)).map(|i| i.remaining_max)),
    };

    // admission belongs to exams only; a threshold saved for a credit is kept and ignored
    let admission = (g.control_type == ControlType::Exam).then(|| {
        let bonus_in_semester = fsum(items.iter().filter(in_semester).filter(over).map(|i| i.remaining_max));
        let reachable = semester.earned + semester.remaining_max + bonus_in_semester;
        admission(g.effective_threshold(), g.admission_threshold.is_none(), semester.earned, reachable)
    });
    let max_possible = (earned + remaining_sum + bonus_left).min(MAX_RATING);
    let verdict = verdict(g.control_type, earned, admission.as_ref());

    Summary {
        control_type: g.control_type,
        verdict,
        items,
        unassigned,
        earned,
        grade: g.grade_for(earned).cloned(),
        admission,
        forecast: forecast(g, earned, remaining_sum, bonus_left, max_possible),
        semester,
        group: None,
        year: None,
    }
}

pub(crate) fn verdict(control: ControlType, earned: f64, admission: Option<&Admission>) -> Verdict {
    match (control, admission.map(|a| a.status)) {
        (ControlType::Credit, _) if earned + EPS >= CREDIT_PASS_POINTS => Verdict::Credited,
        (ControlType::Credit, _) => Verdict::NotCredited,
        (ControlType::Exam, Some(AdmissionStatus::Admitted)) => Verdict::AdmittedToExam,
        (ControlType::Exam, Some(AdmissionStatus::Possible)) => Verdict::Possible,
        (ControlType::Exam, Some(AdmissionStatus::Impossible)) => Verdict::NotAdmitted,
        (ControlType::Exam, None) => Verdict::NoAdmission,
    }
}

pub(crate) fn admission(threshold: f64, is_default: bool, semester_earned: f64, max_reachable: f64) -> Admission {
    let status = if semester_earned + EPS >= threshold {
        AdmissionStatus::Admitted
    } else if max_reachable + EPS >= threshold {
        AdmissionStatus::Possible
    } else {
        AdmissionStatus::Impossible
    };
    Admission {
        threshold,
        threshold_is_default: is_default,
        semester_earned,
        to_go: (threshold - semester_earned).max(0.0) + 0.0,
        max_reachable,
        status,
    }
}

/// What every grade (and a credit) still takes, by the scale of `g`.
pub(crate) fn forecast(g: &Grading, earned: f64, remaining_max: f64, bonus_left: f64, max_possible: f64) -> Forecast {
    let mut bands: Vec<&GradeBand> = g.scale.iter().filter(|b| b.min > 0.0).collect();
    bands.sort_by(|a, b| b.min.total_cmp(&a.min));
    let targets = bands
        .into_iter()
        .map(|b| Target {
            grade: b.grade.clone(),
            min: b.min,
            needed: (b.min - earned).max(0.0) + 0.0,
            achieved: earned + EPS >= b.min,
            reachable: max_possible + EPS >= b.min,
        })
        .collect();
    let credit = (g.control_type == ControlType::Credit).then(|| CreditGoal {
        min: CREDIT_PASS_POINTS,
        needed: (CREDIT_PASS_POINTS - earned).max(0.0) + 0.0,
        achieved: earned + EPS >= CREDIT_PASS_POINTS,
        reachable: max_possible + EPS >= CREDIT_PASS_POINTS,
    });
    Forecast { remaining_max, bonus_left, max_possible, credit, targets }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorksProgress {
    pub done: u32,
    pub total: u32,
}

/// Closed works out of all works of the subject (independent of grading).
pub fn works_progress(works: &[Assignment]) -> WorksProgress {
    WorksProgress {
        done: works.iter().filter(|w| CLOSED.contains(&w.status.as_str())).count() as u32,
        total: works.len() as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grading::{default_scale, grading, item, kdm, over_bonus, BonusMode, ControlType, GradeBand};

    fn work(id: i64, kind: &str, number: Option<i64>, points: Option<f64>, status: &str) -> Assignment {
        Assignment {
            id,
            subject_id: 1,
            kind: kind.into(),
            number,
            title: String::new(),
            description: String::new(),
            deadline_at: None,
            status: status.into(),
            points,
            rso_item: None,
            rso_detached: false,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }
    fn lab(n: i64, points: Option<f64>) -> Assignment {
        work(100 + n, "lab", Some(n), points, if points.is_some() { "done" } else { "todo" })
    }
    fn linked(mut w: Assignment, item: &str) -> Assignment {
        w.rso_item = Some(item.into());
        w
    }

    /// 5 labs × 8 = 40 and a test 20 → semester 60 (admission 36), exam 40.
    fn rso() -> Grading {
        grading(vec![
            item("lab", "Лабораторні", ItemKind::Lab, 5, 8.0),
            item("test", "Контрольна", ItemKind::Test, 1, 20.0),
            item("exam", "Екзамен", ItemKind::Exam, 1, 40.0),
        ])
    }

    fn bonus_work(id: i64, item: &str, points: Option<f64>) -> Assignment {
        linked(work(id, "other", None, points, if points.is_some() { "done" } else { "todo" }), item)
    }

    #[test]
    fn a_bonus_inside_the_100_is_an_ordinary_item() {
        let s = summarize(&kdm(), &[]);
        assert_eq!((s.forecast.remaining_max, s.forecast.bonus_left), (100.0, 0.0)); // 60 + 25 + 15
        assert_eq!(s.items[2].bonus_mode, BonusMode::Inside);
        // 6 tests of 10 and the РГР earned: only the bonus is left, and it is not «extra»
        let mut works: Vec<_> = (1..=6).map(|n| work(n, "test", Some(n), Some(10.0), "done")).collect();
        works.push(work(9, "rgr", Some(1), Some(25.0), "done"));
        let s = summarize(&kdm(), &works);
        assert_eq!((s.earned, s.forecast.remaining_max, s.forecast.bonus_left), (85.0, 15.0, 0.0));
        works.push(bonus_work(10, "b", Some(15.0)));
        let s = summarize(&kdm(), &works);
        assert_eq!((s.earned, s.forecast.remaining_max, s.verdict), (100.0, 0.0, Verdict::Credited));
    }

    #[test]
    fn works_of_kind_bonus_count_for_bonus_items_in_both_modes() {
        // inside the 100 (КДМ): the work counts like any other and fills the sum
        let mut works: Vec<_> = (1..=6).map(|n| work(n, "test", Some(n), Some(10.0), "done")).collect();
        works.push(work(9, "rgr", Some(1), Some(25.0), "done"));
        works.push(work(10, "bonus", Some(1), Some(15.0), "done")); // no explicit link: found by its kind
        let s = summarize(&kdm(), &works);
        assert!(s.unassigned.is_empty());
        assert_eq!((s.items[2].earned, s.earned, s.forecast.remaining_max), (15.0, 100.0, 0.0));
        // on top of the 100: the same points, and it makes up for a lost test
        let mut on_top = kdm();
        on_top.items[2].bonus_mode = BonusMode::Over;
        assert_eq!(summarize(&on_top, &works).earned, 100.0); // 85 + 15
        works[0].points = Some(0.0);
        let s = summarize(&on_top, &works);
        assert_eq!((s.earned, s.forecast.bonus_left), (90.0, 0.0));
        // an unrated bonus work is what is left of the bonus, apart from «Ще можна отримати»
        works.last_mut().unwrap().points = None;
        let s = summarize(&on_top, &works);
        assert_eq!((s.earned, s.forecast.remaining_max, s.forecast.bonus_left), (75.0, 0.0, 15.0));
    }

    #[test]
    fn a_work_of_another_kind_linked_to_a_bonus_item_still_counts() {
        // as it was before «Бонус» existed: an «Інше» work, linked by hand
        let works = [bonus_work(1, "b", Some(15.0))];
        let s = summarize(&kdm(), &works);
        assert_eq!((s.items[2].earned, s.earned), (15.0, 15.0));
        // and a lab that somebody linked there does too
        let lab_linked = [linked(lab(1, Some(7.0)), "b")];
        assert_eq!(summarize(&kdm(), &lab_linked).items[2].earned, 7.0);
    }

    #[test]
    fn a_work_of_kind_exam_counts_for_the_exam_item_and_an_old_other_work_still_does() {
        let by_kind = [work(1, "exam", Some(1), Some(40.0), "done")]; // no explicit link: found by its kind
        let s = summarize(&rso(), &by_kind);
        assert_eq!((s.items[2].earned, s.earned, s.unassigned.len()), (40.0, 40.0, 0));
        // admission stays on the semester points: the exam is not in them
        let a = s.admission.unwrap();
        assert_eq!((a.semester_earned, a.threshold, a.status), (0.0, 36.0, AdmissionStatus::Possible));
        // as it was before «Екзамен» existed: an «Інше» work linked by hand
        let old = [linked(work(2, "other", None, Some(40.0), "done"), "exam")];
        let s = summarize(&rso(), &old);
        assert_eq!((s.items[2].earned, s.earned, s.admission.unwrap().semester_earned), (40.0, 40.0, 0.0));
    }

    fn with_bonus_on_top() -> Grading {
        let mut g = grading(vec![item("lab", "Лаби", ItemKind::Lab, 10, 10.0), over_bonus("b", "Бонус", 1, 15.0)]);
        g.control_type = ControlType::Credit;
        g
    }

    #[test]
    fn a_bonus_on_top_is_shown_apart_and_is_not_in_what_can_still_be_earned() {
        let s = summarize(&with_bonus_on_top(), &[]);
        assert_eq!((s.forecast.remaining_max, s.forecast.bonus_left, s.forecast.max_possible), (100.0, 15.0, 100.0));
        assert_eq!(s.items[1].bonus_mode, BonusMode::Over);
    }

    #[test]
    fn a_bonus_on_top_makes_up_for_lost_points_but_the_total_stops_at_100() {
        let mut works: Vec<_> = (1..=9).map(|n| lab(n, Some(10.0))).collect(); // 90
        works.push(lab(10, Some(0.0))); // the last one is lost: 10 points gone
        let without = summarize(&with_bonus_on_top(), &works);
        assert_eq!((without.earned, without.forecast.remaining_max, without.forecast.bonus_left), (90.0, 0.0, 15.0));
        assert_eq!(without.forecast.max_possible, 100.0); // the bonus can still bring it to 100
        works.push(bonus_work(50, "b", Some(15.0)));
        let s = summarize(&with_bonus_on_top(), &works);
        assert_eq!((s.earned, s.grade.unwrap().grade.as_str()), (100.0, "A")); // 105 cut at 100
        assert_eq!(s.forecast.bonus_left, 0.0);
        // a part of the bonus: the rest is what is left of it
        let s = summarize(&with_bonus_on_top(), &[lab(1, Some(10.0)), bonus_work(50, "b", Some(5.0))]);
        assert_eq!((s.earned, s.forecast.bonus_left), (15.0, 0.0)); // graded once: nothing more to get from it
    }

    #[test]
    fn what_can_still_be_earned_never_passes_what_is_left_of_the_100() {
        // 15 bonus points on top already earned, 1 lab of 10: 25 earned, the labs left are worth 90, but only 75 fit
        let s = summarize(&with_bonus_on_top(), &[lab(1, Some(10.0)), bonus_work(50, "b", Some(15.0))]);
        assert_eq!((s.earned, s.forecast.remaining_max), (25.0, 75.0));
    }

    #[test]
    fn the_goal_and_the_credit_follow_the_mode_of_the_bonus() {
        // inside: the 15 are part of what is needed; on top: they are a way to make up for losses
        let mut works: Vec<_> = (1..=6).map(|n| work(n, "test", Some(n), Some(0.0), "done")).collect(); // all 6 lost
        works.push(work(9, "rgr", Some(1), Some(0.0), "done"));
        let inside = summarize(&kdm(), &works); // only the 15 bonus points are left
        assert!(!inside.forecast.credit.as_ref().unwrap().reachable);
        let mut on_top = kdm();
        on_top.items[2].bonus_mode = BonusMode::Over;
        works.push(bonus_work(10, "b", Some(15.0)));
        let s = summarize(&on_top, &works);
        assert_eq!((s.earned, s.forecast.credit.as_ref().unwrap().needed), (15.0, 45.0));
        assert_eq!(s.forecast.targets.iter().find(|t| t.grade == "A").unwrap().needed, 80.0);
    }

    #[test]
    fn a_bonus_on_top_keeps_admission_reachable_but_does_not_raise_the_threshold() {
        let mut g = grading(vec![
            item("lab", "Лаби", ItemKind::Lab, 5, 10.0),
            over_bonus("b", "Бонус", 1, 20.0),
            item("exam", "Екзамен", ItemKind::Exam, 1, 50.0),
        ]);
        assert_eq!((g.semester_max(), g.effective_threshold()), (50.0, 30.0)); // 60% of 50, the bonus is not in it
        let works: Vec<_> = (1..=5).map(|n| lab(n, Some(2.0))).collect(); // 10 of 50: 40 left in labs... all graded
        let a = summarize(&g, &works).admission.unwrap();
        assert_eq!(a.status, AdmissionStatus::Possible); // 10 + the 20 of bonus = 30 = threshold
        g.items[1].bonus_mode = BonusMode::Inside;
        assert_eq!((g.semester_max(), g.effective_threshold()), (70.0, 42.0)); // inside: part of the semester
    }

    #[test]
    fn nothing_scored_yet_never_produces_negative_zero() {
        // Rust's empty f64 sum is -0.0; it must not reach the UI as «-0».
        for works in [vec![], vec![lab(1, None)]] {
            let json = serde_json::to_string(&summarize(&rso(), &works)).unwrap();
            for bad in ["-0.0", "-0,", "-0}", "-0]"] {
                assert!(!json.contains(bad), "{bad} in {json}");
            }
        }
        let only_bonus = grading(vec![item("b", "Бонус", ItemKind::Bonus, 1, 10.0)]);
        assert!(!serde_json::to_string(&only_bonus.semester_max()).unwrap().starts_with('-'));
        assert!(!serde_json::to_string(&grading(vec![]).sum_max()).unwrap().starts_with('-'));
        assert!(!serde_json::to_string(&summarize(&grading(vec![]), &[]).forecast.remaining_max).unwrap().starts_with('-'));
    }

    #[test]
    fn earned_grade_and_per_item_numbers() {
        let works = [lab(1, Some(8.0)), lab(2, Some(6.5)), lab(3, None), work(7, "test", Some(1), Some(15.0), "done")];
        let s = summarize(&rso(), &works);
        assert_eq!(s.earned, 29.5);
        assert_eq!(s.grade.as_ref().unwrap().grade, "FX");
        let labs = &s.items[0];
        assert_eq!((labs.earned, labs.graded, labs.remaining_max), (14.5, 2, 24.0)); // 3 ungraded × 8
        assert_eq!(labs.slots.len(), 5);
        assert_eq!(labs.slots.iter().filter(|x| x.assignment_id.is_some()).count(), 3);
        assert!(!labs.slots[2].closed && labs.slots[0].closed); // №3 has no points and is still open
        assert_eq!(s.items[2].remaining_max, 40.0); // exam not taken yet
    }

    #[test]
    fn points_above_the_maximum_are_capped_and_zero_is_a_real_grade() {
        let s = summarize(&rso(), &[lab(1, Some(12.0)), lab(2, Some(0.0))]);
        assert_eq!(s.items[0].earned, 8.0);
        assert_eq!(s.items[0].graded, 2); // a 0 is graded: those 8 points are gone
        assert_eq!(s.items[0].remaining_max, 24.0);
    }

    #[test]
    fn admission_reached() {
        let works: Vec<_> = (1..=5).map(|n| lab(n, Some(8.0))).collect(); // 40 ≥ 36
        let a = summarize(&rso(), &works).admission.unwrap();
        assert_eq!((a.status, a.to_go, a.threshold), (AdmissionStatus::Admitted, 0.0, 36.0));
        assert!(a.threshold_is_default);
    }

    #[test]
    fn admission_still_reachable() {
        let works = [lab(1, Some(8.0)), lab(2, Some(8.0)), lab(3, Some(8.0))]; // 24; left: 2 labs 16 + test 20
        let a = summarize(&rso(), &works).admission.unwrap();
        assert_eq!(a.status, AdmissionStatus::Possible);
        assert_eq!((a.semester_earned, a.to_go, a.max_reachable), (24.0, 12.0, 60.0));
    }

    #[test]
    fn admission_already_out_of_reach() {
        // All labs and the test are graded and far below 36; nothing left to earn before the exam.
        let mut works: Vec<_> = (1..=5).map(|n| lab(n, Some(1.0))).collect();
        works.push(work(7, "test", Some(1), Some(0.0), "done"));
        let a = summarize(&rso(), &works).admission.unwrap();
        assert_eq!((a.status, a.semester_earned, a.max_reachable), (AdmissionStatus::Impossible, 5.0, 5.0));
        assert_eq!(a.to_go, 31.0);
    }

    #[test]
    fn admission_boundary_is_inclusive_and_exam_is_not_semester() {
        // exactly 36 admits; exam points never count towards admission
        let mut works: Vec<_> = (1..=3).map(|n| lab(n, Some(8.0))).collect(); // 24
        works.push(lab(4, Some(8.0))); // 32
        works.push(work(9, "test", Some(1), Some(4.0), "done")); // 36
        assert_eq!(summarize(&rso(), &works).admission.as_ref().unwrap().status, AdmissionStatus::Admitted);
        let exam = linked(work(50, "other", None, Some(40.0), "done"), "exam");
        let s = summarize(&rso(), &[exam]);
        assert_eq!((s.earned, s.admission.as_ref().unwrap().semester_earned, s.admission.as_ref().unwrap().status), (40.0, 0.0, AdmissionStatus::Possible));
    }

    #[test]
    fn explicit_threshold_and_empty_semester() {
        let mut g = rso();
        g.admission_threshold = Some(50.0);
        let a = summarize(&g, &[lab(1, Some(8.0))]).admission.unwrap();
        assert_eq!((a.threshold, a.threshold_is_default, a.to_go), (50.0, false, 42.0));
        // only an exam: no semester points, threshold 0 → admitted from the start
        let only_exam = grading(vec![item("e", "Екзамен", ItemKind::Exam, 1, 100.0)]);
        assert_eq!(summarize(&only_exam, &[]).admission.as_ref().unwrap().status, AdmissionStatus::Admitted);
    }

    #[test]
    fn forecast_and_goal_numbers() {
        let g = grading(vec![item("l", "Лабораторні", ItemKind::Lab, 10, 10.0)]);
        let works: Vec<_> = (1..=6).map(|n| lab(n, Some(8.0))).collect(); // 48 earned, 4 × 10 left
        let s = summarize(&g, &works);
        assert_eq!((s.earned, s.forecast.remaining_max, s.forecast.max_possible), (48.0, 40.0, 88.0));
        let t = |grade: &str| s.forecast.targets.iter().find(|t| t.grade == grade).unwrap();
        assert_eq!((t("A").needed, t("A").reachable), (47.0, false)); // 95 > 88
        assert_eq!((t("B").needed, t("B").reachable), (37.0, true));
        assert_eq!((t("C").needed, t("D").needed, t("E").needed), (27.0, 17.0, 12.0));
        assert!(s.forecast.targets.iter().all(|t| !t.achieved));
        assert_eq!(s.forecast.targets.len(), 5); // FX (min 0) is not a goal
        assert_eq!(s.forecast.targets[0].grade, "A"); // best first
    }

    #[test]
    fn achieved_targets_and_total_cap_with_bonus() {
        let mut g = grading(vec![
            item("l", "Лабораторні", ItemKind::Lab, 10, 10.0),
            item("b", "Бонус", ItemKind::Bonus, 1, 10.0),
        ]);
        let mut works: Vec<_> = (1..=10).map(|n| lab(n, Some(10.0))).collect(); // 100
        works.push(linked(work(60, "other", None, Some(10.0), "done"), "b"));
        let s = summarize(&g, &works);
        assert_eq!((s.earned, s.forecast.max_possible, s.grade.unwrap().grade), (100.0, 100.0, "A".into()));
        assert!(s.forecast.targets.iter().all(|t| t.achieved && t.needed == 0.0));
        // a bonus lifts the total of an incomplete РСО but not above 100
        works.truncate(9);
        works.push(linked(work(61, "other", None, Some(10.0), "done"), "b"));
        g.scale = default_scale();
        assert_eq!(summarize(&g, &works).earned, 100.0); // 90 + 10
    }

    #[test]
    fn empty_scale_gives_no_grade_or_targets() {
        let mut g = rso();
        g.scale = vec![];
        let s = summarize(&g, &[lab(1, Some(8.0))]);
        assert!(s.grade.is_none() && s.forecast.targets.is_empty());
        g.scale = vec![GradeBand { grade: "зараховано".into(), min: 60.0 }];
        assert!(summarize(&g, &[lab(1, Some(8.0))]).grade.is_none()); // below the only band
    }

    // ---- which work counts for which item ----

    fn split_labs() -> Grading {
        grading(vec![
            item("a", "Лабораторні 1–3", ItemKind::Lab, 3, 3.0),
            item("b", "Лабораторні 4–6", ItemKind::Lab, 3, 8.0),
        ])
    }

    #[test]
    fn items_of_one_kind_are_split_by_work_number() {
        let works: Vec<_> = (1..=6).map(|n| lab(n, Some(2.0 + n as f64))).collect(); // 3,4,5 | 6,7,8
        let s = summarize(&split_labs(), &works);
        assert_eq!((s.items[0].earned, s.items[1].earned), (3.0 + 3.0 + 3.0, 6.0 + 7.0 + 8.0)); // 3,4,5 capped at 3
        assert_eq!((s.items[0].graded, s.items[1].graded), (3, 3));
        assert!(s.unassigned.is_empty());
    }

    // ---- credit (залік) ----

    /// A credit: ten labs × 10 = 100, everything is earned during the semester.
    fn credit_rso() -> Grading {
        Grading { control_type: ControlType::Credit, ..grading(vec![item("l", "Лаби", ItemKind::Lab, 10, 10.0)]) }
    }
    /// `n` labs worth `points` each.
    fn labs(n: i64, points: f64) -> Vec<Assignment> {
        (1..=n).map(|i| lab(i, Some(points))).collect()
    }

    #[test]
    fn credit_boundary_59_is_not_enough_60_is_a_credit() {
        let mut w = labs(6, 10.0);
        w[0].points = Some(9.0);
        let s = summarize(&credit_rso(), &w);
        assert_eq!((s.earned, s.verdict), (59.0, Verdict::NotCredited));
        let c = s.forecast.credit.unwrap();
        assert_eq!((c.min, c.needed, c.achieved), (60.0, 1.0, false));

        let s = summarize(&credit_rso(), &labs(6, 10.0));
        assert_eq!((s.earned, s.verdict), (60.0, Verdict::Credited));
        let c = s.forecast.credit.unwrap();
        assert_eq!((c.needed, c.achieved), (0.0, true));
    }

    #[test]
    fn credit_shows_the_grade_from_the_scale_next_to_the_credit() {
        // 60 → E, 88 → B, 100 → A: the same scale as for an exam
        for (n, last, grade) in [(6, 10.0, "E"), (9, 8.0, "B"), (10, 10.0, "A")] {
            let mut w = labs(n - 1, 10.0);
            w.push(lab(n, Some(last)));
            let s = summarize(&credit_rso(), &w);
            assert_eq!(s.verdict, Verdict::Credited, "{n}");
            assert_eq!(s.grade.unwrap().grade, grade, "{} points", s.earned);
        }
    }

    #[test]
    fn a_credit_has_no_admission_whatever_threshold_was_saved() {
        for threshold in [None, Some(30.0), Some(95.0)] {
            let mut g = credit_rso();
            g.admission_threshold = threshold;
            // nothing graded, a little, and everything lost: never «не допущено»
            for works in [vec![], labs(3, 10.0), labs(10, 1.0)] {
                let s = summarize(&g, &works);
                assert_eq!((s.verdict, s.admission), (Verdict::NotCredited, None));
            }
        }
    }

    #[test]
    fn switching_the_form_back_and_forth_keeps_the_threshold() {
        let mut g = grading(vec![item("l", "Лаби", ItemKind::Lab, 10, 10.0)]);
        g.admission_threshold = Some(30.0);
        let w = labs(3, 10.0);
        let exam = summarize(&g, &w);
        g.control_type = ControlType::Credit;
        assert_eq!(summarize(&g, &w).admission, None);
        g.control_type = ControlType::Exam;
        assert_eq!(summarize(&g, &w), exam);
        assert_eq!(exam.admission.unwrap().threshold, 30.0);
    }

    #[test]
    fn credit_forecast_counts_points_to_the_credit_and_to_a_grade() {
        let all: Vec<_> = (1..=10).map(|n| lab(n, Some(5.0))).collect(); // 50 earned, nothing left
        let s = summarize(&credit_rso(), &all);
        let c = s.forecast.credit.as_ref().unwrap();
        assert_eq!((c.needed, c.reachable), (10.0, false)); // credit out of reach
        let mut w = labs(5, 8.0); // 40, five labs open → 90 at best
        w.extend(std::iter::empty());
        let s = summarize(&credit_rso(), &w);
        assert_eq!((s.forecast.max_possible, s.forecast.credit.as_ref().unwrap().needed), (90.0, 20.0));
        assert!(s.forecast.credit.as_ref().unwrap().reachable);
        let b = s.forecast.targets.iter().find(|t| t.grade == "B").unwrap();
        assert_eq!((b.needed, b.reachable), (45.0, true));
        let a = s.forecast.targets.iter().find(|t| t.grade == "A").unwrap();
        assert!(!a.reachable); // 95 > 90
    }

    #[test]
    fn an_exam_has_no_credit_goal_and_keeps_its_statuses() {
        let full: Vec<_> = (1..=5).map(|n| lab(n, Some(8.0))).collect(); // 40 ≥ 36
        let s = summarize(&rso(), &full);
        assert_eq!((s.control_type, s.verdict, s.forecast.credit.clone()), (ControlType::Exam, Verdict::AdmittedToExam, None));
        assert_eq!(summarize(&rso(), &[lab(1, Some(8.0))]).verdict, Verdict::Possible);
        let mut dead: Vec<_> = (1..=5).map(|n| lab(n, Some(1.0))).collect();
        dead.push(work(7, "test", Some(1), Some(0.0), "done"));
        assert_eq!(summarize(&rso(), &dead).verdict, Verdict::NotAdmitted);
        // 60+ points before the exam is not a credit
        let high: Vec<_> = (1..=5).map(|n| lab(n, Some(8.0))).chain([work(7, "test", Some(1), Some(20.0), "done")]).collect();
        assert_eq!(summarize(&rso(), &high).verdict, Verdict::AdmittedToExam);
    }

    #[test]
    fn credit_verdicts_serialize_in_snake_case() {
        let json = serde_json::to_string(&summarize(&credit_rso(), &labs(4, 10.0))).unwrap();
        assert!(json.contains("\"verdict\":\"not_credited\""), "{json}");
        assert!(json.contains("\"admission\":null") && json.contains("\"controlType\":\"credit\""));
    }

    #[test]
    fn a_detached_work_is_not_matched_to_a_sibling_item_of_the_same_kind() {
        let g = grading(vec![
            item("m1", "МКР - 1", ItemKind::Test, 1, 10.0),
            item("m2", "МКР - 2", ItemKind::Test, 1, 10.0),
        ]);
        let mut orphan = work(22, "test", Some(2), Some(7.0), "done");
        orphan.rso_detached = true; // МКР - 2 was removed and the work kept
        let g1 = grading(vec![g.items[0].clone()]); // only МКР - 1 is left
        let s = summarize(&g1, &[work(21, "test", Some(1), Some(8.0), "done"), orphan.clone()]);
        assert_eq!(s.items[0].slots.len(), 1); // no second (extra) slot — no overlap
        assert_eq!(s.items[0].slots[0].assignment_id, Some(21));
        assert_eq!((s.items[0].earned, s.earned), (8.0, 8.0)); // the orphan's 7 points do not count
        assert_eq!(s.unassigned, [22]);
        // never linked works still match by kind, so only the detached flag keeps it away
        orphan.rso_detached = false;
        let s = summarize(&g1, &[work(21, "test", Some(1), Some(8.0), "done"), orphan]);
        assert!(s.unassigned.is_empty());
        assert!(s.items[0].slots[1].extra);
    }

    #[test]
    fn linking_a_detached_work_makes_it_count_again() {
        let g = grading(vec![item("m1", "МКР - 1", ItemKind::Test, 2, 10.0)]);
        let mut w = work(22, "test", Some(2), Some(7.0), "done");
        w.rso_detached = true;
        assert_eq!(summarize(&g, &[w.clone()]).earned, 0.0);
        w.rso_detached = false;
        w.rso_item = Some("m1".into());
        let s = summarize(&g, &[w]);
        assert_eq!((s.earned, s.unassigned.len()), (7.0, 0));
    }

    #[test]
    fn numbers_count_per_kind_so_a_test_after_six_labs_is_number_one() {
        let g = grading(vec![
            item("a", "Лабораторні 1–3", ItemKind::Lab, 3, 3.0),
            item("b", "Лабораторні 4–6", ItemKind::Lab, 3, 8.0),
            item("t", "Контрольні", ItemKind::Test, 2, 10.0),
        ]);
        let mut works: Vec<_> = (1..=6).map(|n| lab(n, Some(5.0))).collect();
        works.push(work(21, "test", Some(1), Some(7.0), "done")); // №1 of its own kind
        works.push(work(22, "test", Some(2), Some(9.0), "done")); // №2
        let s = summarize(&g, &works);
        assert!(s.unassigned.is_empty());
        assert_eq!((s.items[0].graded, s.items[1].graded, s.items[2].graded), (3, 3, 2));
        assert_eq!(s.items[2].slots.iter().map(|x| x.number).collect::<Vec<_>>(), [Some(1), Some(2)]);
        assert_eq!((s.items[2].first_number, s.items[2].earned), (1, 16.0));
        assert_eq!(s.items[1].slots.iter().map(|x| x.number).collect::<Vec<_>>(), [Some(4), Some(5), Some(6)]);
    }

    #[test]
    fn first_numbers_continue_across_items_of_the_same_kind() {
        let g = grading(vec![
            item("a", "Лаби 1–3", ItemKind::Lab, 3, 3.0),
            item("t", "Контрольна", ItemKind::Test, 2, 5.0),
            item("b", "Лаби 4–6", ItemKind::Lab, 3, 8.0),
        ]);
        let s = summarize(&g, &[]);
        assert_eq!(s.items.iter().map(|i| i.first_number).collect::<Vec<_>>(), [1, 1, 4]);
    }

    #[test]
    fn a_single_late_numbered_work_lands_in_the_right_item() {
        let s = summarize(&split_labs(), &[lab(5, Some(8.0))]);
        assert_eq!((s.items[0].graded, s.items[1].graded), (0, 1));
        assert_eq!(s.items[1].slots[0].points, Some(8.0));
        assert_eq!(s.items[0].remaining_max, 9.0);
    }

    #[test]
    fn unnumbered_works_fill_items_in_order_and_overflow_is_extra() {
        let mut works: Vec<_> = (1..=7).map(|i| work(i, "lab", None, Some(1.0), "done")).collect();
        works.push(work(99, "lab", None, None, "todo"));
        let s = summarize(&split_labs(), &works);
        assert_eq!((s.items[0].graded, s.items[1].graded), (3, 3));
        let last = &s.items[1];
        assert_eq!(last.slots.len(), 5); // 3 + two extras
        assert!(last.slots[3].extra && last.slots[4].extra);
        assert_eq!(last.earned, 3.0); // extras add nothing
    }

    #[test]
    fn explicit_link_beats_kind_and_number() {
        let works = [linked(lab(1, Some(8.0)), "b"), lab(2, Some(3.0))];
        let s = summarize(&split_labs(), &works);
        assert_eq!((s.items[0].graded, s.items[1].graded), (1, 1));
        assert_eq!(s.items[1].slots[0].assignment_id, Some(101)); // №1 forced into item b
        // a link to a deleted item is NOT replaced by matching on kind: the work waits for a new link
        let s = summarize(&split_labs(), &[linked(lab(1, Some(3.0)), "gone")]);
        assert_eq!((s.items[0].graded, s.items[1].graded, s.unassigned.clone()), (0, 0, vec![101]));
    }

    #[test]
    fn kind_matching_and_ambiguous_other() {
        let exam_and_bonus = grading(vec![
            item("e", "Екзамен", ItemKind::Exam, 1, 60.0),
            item("b", "Бонус", ItemKind::Bonus, 1, 10.0),
            item("l", "Лаби", ItemKind::Lab, 4, 10.0),
        ]);
        let s = summarize(
            &exam_and_bonus,
            &[work(1, "other", None, Some(50.0), "done"), work(2, "test", None, Some(5.0), "done"), lab(1, Some(9.0))],
        );
        assert_eq!(s.unassigned, [1, 2]); // "other" is ambiguous; no test item at all
        assert_eq!(s.earned, 9.0);
        // a lone exam item takes the "other" work automatically
        let only_exam = grading(vec![item("e", "Екзамен", ItemKind::Exam, 1, 60.0)]);
        let s = summarize(&only_exam, &[work(1, "other", None, Some(50.0), "done")]);
        assert_eq!((s.earned, s.unassigned.len()), (50.0, 0));
        // explicit link resolves the ambiguity
        let s = summarize(&exam_and_bonus, &[linked(work(1, "other", None, Some(50.0), "done"), "e")]);
        assert_eq!((s.items[0].earned, s.items[1].earned), (50.0, 0.0));
    }

    #[test]
    fn works_progress_counts_closed_statuses() {
        let works = [
            work(1, "lab", Some(1), None, "done"),
            work(2, "lab", Some(2), None, "submitted"),
            work(3, "lab", Some(3), None, "submitted"),
            work(4, "lab", Some(4), None, "in_progress"),
            work(5, "lab", Some(5), None, "todo"),
        ];
        assert_eq!(works_progress(&works), WorksProgress { done: 3, total: 5 });
        assert_eq!(works_progress(&[]), WorksProgress { done: 0, total: 0 });
    }

    #[test]
    fn practical_works_count_for_practical_items_only() {
        let c = crate::db::test_conn();
        let s = crate::commands::subjects::create_db(&c, &crate::commands::subjects::sample("ОП")).unwrap().id;
        for (kind, points) in [("practical", 4.0), ("lab", 3.0)] {
            let mut i = crate::commands::assignments::sample(s, None);
            i.kind = kind.into();
            i.number = Some(1);
            i.points = Some(points);
            crate::commands::assignments::create_db(&c, &i).unwrap();
        }
        let works = crate::commands::assignments::list_db(&c, Some(s)).unwrap();
        let g = crate::grading::grading(vec![crate::grading::item("p", "Практичні", ItemKind::Practical, 2, 5.0)]);
        let sum = summarize(&g, &works);
        assert_eq!(sum.earned, 4.0);
        assert_eq!(sum.unassigned.len(), 1);
    }
}
