//! Combined grading: several subjects counted as one 100-point rating. Pure functions: every part
//! is summarized by `calc` with the group's rules, then the parts are added up.
//!
//! - a part's ordinary points are cut at the part's maximum;
//! - bonuses of all parts together are cut at the group's bonus cap and added on top;
//! - the total is cut at 100;
//! - admission exists only for an exam with a threshold.

use super::{
    calc::{self, Summary},
    fsum, BonusMode, ControlType, GradeBand, Grading, Item, ItemKind, Source, MAX_RATING,
};
use crate::models::Assignment;
use serde::Serialize;

/// Shared rules of a group.
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    pub control_type: ControlType,
    /// None = «Допуск не передбачено».
    pub admission_threshold: Option<f64>,
    pub bonus_cap: f64,
    pub scale: Vec<GradeBand>,
}

impl Rules {
    /// A part's items seen under the group's rules. Bonuses of a combined grading are always on
    /// top: the group's cap limits them, whatever mode the items carry.
    pub fn grading(&self, items: Vec<Item>) -> Grading {
        let items = items.into_iter().map(|i| Item { bonus_mode: BonusMode::Over, ..i }).collect();
        Grading {
            control_type: self.control_type,
            items,
            admission_threshold: None,
            scale: self.scale.clone(),
            source: Source::Manual,
            yearly: false,
        }
    }
}

pub struct PartInput<'a> {
    pub subject_id: i64,
    pub max_points: f64,
    pub items: Vec<Item>,
    pub works: &'a [Assignment],
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartSummary {
    pub subject_id: i64,
    pub max_points: f64,
    /// Ordinary points that count: at most `max_points`.
    pub earned: f64,
    /// Ordinary points entered; more than `earned` means they were cut.
    pub raw: f64,
    /// Sum of the maxima of the part's items (bonuses aside): below `max_points` = not filled in yet.
    pub described: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub parts: Vec<PartSummary>,
    pub bonus_earned: f64,
    pub bonus_raw: f64,
}

/// The combined standing. `items` and `unassigned` of the result are those of part `own`
/// (what its page edits); every total is of the whole group.
pub fn combine(rules: &Rules, parts: &[PartInput], own: usize) -> (Summary, Totals) {
    let mut part_sums = vec![];
    let mut own_summary = None;
    let (mut regular, mut remaining, mut exam_earned, mut exam_remaining) = (0.0, 0.0, 0.0, 0.0);
    let (mut bonus_raw, mut bonus_left) = (0.0, 0.0);

    for (i, p) in parts.iter().enumerate() {
        let grading = rules.grading(p.items.clone());
        let s = calc::summarize(&grading, p.works);
        let of = |kind: fn(ItemKind) -> bool| s.items.iter().filter(move |it| kind(it.kind));
        let raw = fsum(of(|k| k != ItemKind::Bonus).map(|it| it.earned));
        let earned = raw.min(p.max_points);
        let left = fsum(of(|k| k != ItemKind::Bonus).map(|it| it.remaining_max)).min((p.max_points - earned).max(0.0));
        regular += earned;
        remaining += left;
        exam_earned += fsum(of(|k| k == ItemKind::Exam).map(|it| it.earned)).min(earned);
        exam_remaining += fsum(of(|k| k == ItemKind::Exam).map(|it| it.remaining_max)).min(left);
        bonus_raw += fsum(of(|k| k == ItemKind::Bonus).map(|it| it.earned));
        bonus_left += fsum(of(|k| k == ItemKind::Bonus).map(|it| it.remaining_max));
        part_sums.push(PartSummary {
            subject_id: p.subject_id,
            max_points: p.max_points,
            earned,
            raw,
            described: grading.sum_max(),
        });
        if i == own {
            own_summary = Some(s);
        }
    }

    let bonus = bonus_raw.min(rules.bonus_cap);
    let bonus_left = f64::min(bonus_left, (rules.bonus_cap - bonus).max(0.0));
    let earned = (regular + bonus).min(MAX_RATING);
    // the group's bonus is on top of the 100: it is not in «Ще можна отримати», but it still counts
    // toward what can be reached
    let remaining_all = remaining + bonus_left;
    let remaining_sum = remaining.min((MAX_RATING - earned).max(0.0));
    let max_possible = (earned + remaining_all).min(MAX_RATING);

    let semester = calc::Part {
        earned: (earned - exam_earned).max(0.0),
        max: fsum(part_sums.iter().map(|p| p.max_points)),
        remaining_max: (remaining_all - exam_remaining).max(0.0),
    };
    let threshold = rules.admission_threshold.filter(|_| rules.control_type == ControlType::Exam);
    let admission = threshold.map(|t| calc::admission(t, false, semester.earned, semester.earned + semester.remaining_max));
    let verdict = calc::verdict(rules.control_type, earned, admission.as_ref());

    let own = own_summary.expect("own part is one of the parts");
    let grading = rules.grading(vec![]);
    let summary = Summary {
        control_type: rules.control_type,
        verdict,
        items: own.items,
        unassigned: own.unassigned,
        earned,
        grade: grading.grade_for(earned).cloned(),
        semester,
        admission,
        forecast: calc::forecast(&grading, earned, remaining_sum, bonus_left, max_possible),
        group: None,
        year: None,
    };
    (summary, Totals { parts: part_sums, bonus_earned: bonus, bonus_raw })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::grading::{calc::{AdmissionStatus, Verdict}, default_scale, item};

    /// ІЗСР: seminars 8 × 7 and two tests of 7 (70), seminars 10 × 3 (30).
    pub fn izsr_items() -> (Vec<Item>, Vec<Item>) {
        (
            vec![
                item("s", "Семінар 1-7", ItemKind::Other, 7, 8.0),
                item("m1", "МКР 1.1", ItemKind::Test, 1, 7.0),
                item("m2", "МКР 1.2", ItemKind::Test, 1, 7.0),
                item("b1", "Заохочувальні", ItemKind::Bonus, 1, 8.0),
            ],
            vec![
                item("s", "Семінар 1-3", ItemKind::Other, 3, 10.0),
                item("b2", "Заохочувальні", ItemKind::Bonus, 1, 8.0),
            ],
        )
    }

    fn rules() -> Rules {
        Rules { control_type: ControlType::Credit, admission_threshold: None, bonus_cap: 10.0, scale: default_scale() }
    }

    /// `count` works of an item, each with `points` (None = not graded).
    fn works(from: i64, item: &str, count: i64, points: Option<f64>) -> Vec<Assignment> {
        (from..from + count)
            .map(|id| Assignment {
                id,
                subject_id: 1,
                kind: "other".into(),
                number: None,
                title: String::new(),
                description: String::new(),
                deadline_at: None,
                status: "done".into(),
                points,
                rso_item: Some(item.into()),
                rso_detached: false,
                created_at: String::new(),
                updated_at: String::new(),
            })
            .collect()
    }

    fn run(rules: &Rules, first: &[Assignment], second: &[Assignment]) -> (Summary, Totals) {
        let (a, b) = izsr_items();
        let parts = [
            PartInput { subject_id: 1, max_points: 70.0, items: a, works: first },
            PartInput { subject_id: 2, max_points: 30.0, items: b, works: second },
        ];
        combine(rules, &parts, 0)
    }

    #[test]
    fn the_parts_add_up_to_one_rating() {
        let first = [works(1, "s", 4, Some(8.0)), works(10, "m1", 1, Some(6.0))].concat();
        let second = works(20, "s", 1, Some(10.0));
        let (s, t) = run(&rules(), &first, &second);
        assert_eq!(s.earned, 48.0);
        assert_eq!(t.parts.iter().map(|p| (p.earned, p.described)).collect::<Vec<_>>(), [(38.0, 70.0), (10.0, 30.0)]);
        assert_eq!(s.verdict, Verdict::NotCredited);
        assert!(s.admission.is_none());
        assert_eq!(s.grade.as_ref().unwrap().grade, "FX");
        // still to get: 3 seminars × 8 + МКР 7 and two seminars × 10; the 10 bonus points are shown apart
        assert_eq!((s.forecast.remaining_max, s.forecast.bonus_left), (24.0 + 7.0 + 20.0, 10.0));
        assert_eq!(s.forecast.max_possible, 100.0);
        let credit = s.forecast.credit.as_ref().unwrap();
        assert_eq!((credit.needed, credit.reachable), (12.0, true));
        let a = s.forecast.targets.iter().find(|t| t.grade == "A").unwrap();
        assert_eq!((a.needed, a.reachable), (47.0, true));
        // the page of part 1 edits its own items
        assert_eq!(s.items.len(), 4);
    }

    #[test]
    fn a_credit_comes_at_sixty_and_nothing_is_ever_not_admitted() {
        let (s, _) = run(&rules(), &works(1, "s", 7, Some(8.0)), &works(20, "s", 1, Some(4.0)));
        assert_eq!((s.earned, s.verdict), (60.0, Verdict::Credited));
        // all graded with zeros: not credited, but there is no admission to fail
        let first = [works(1, "s", 7, Some(0.0)), works(10, "m1", 1, Some(0.0)), works(11, "m2", 1, Some(0.0))].concat();
        let (s, _) = run(&rules(), &first, &works(20, "s", 3, Some(0.0)));
        assert_eq!(s.verdict, Verdict::NotCredited);
        assert!(s.admission.is_none());
        assert!(!s.forecast.credit.unwrap().reachable); // only 10 bonus points are left
    }

    #[test]
    fn bonuses_of_both_parts_are_capped_together() {
        let first = [works(1, "s", 2, Some(8.0)), works(30, "b1", 1, Some(8.0))].concat();
        let (s, t) = run(&rules(), &first, &works(31, "b2", 1, Some(8.0)));
        assert_eq!((t.bonus_raw, t.bonus_earned), (16.0, 10.0));
        assert_eq!(s.earned, 26.0);
    }

    #[test]
    fn the_total_never_passes_a_hundred() {
        let first = [
            works(1, "s", 7, Some(8.0)), works(10, "m1", 1, Some(7.0)), works(11, "m2", 1, Some(7.0)),
            works(30, "b1", 1, Some(8.0)),
        ].concat();
        let (s, t) = run(&rules(), &first, &works(20, "s", 3, Some(10.0)));
        assert_eq!(t.parts.iter().map(|p| p.earned).sum::<f64>(), 100.0);
        assert_eq!((t.bonus_earned, s.earned, s.forecast.max_possible), (8.0, 100.0, 100.0));
        assert_eq!(s.grade.unwrap().grade, "A");
    }

    #[test]
    fn ordinary_points_are_cut_at_the_part_maximum() {
        // part 2 described with more than its 30 points
        let a = vec![item("s", "Семінари", ItemKind::Other, 7, 10.0)];
        let b = vec![item("s", "Семінари", ItemKind::Other, 4, 10.0)];
        let first = works(1, "s", 1, Some(5.0));
        let second = works(20, "s", 4, Some(10.0));
        let parts = [
            PartInput { subject_id: 1, max_points: 70.0, items: a, works: &first },
            PartInput { subject_id: 2, max_points: 30.0, items: b, works: &second },
        ];
        let (s, t) = combine(&rules(), &parts, 1);
        assert_eq!((t.parts[1].raw, t.parts[1].earned, t.parts[1].described), (40.0, 30.0, 40.0));
        assert_eq!(s.earned, 35.0);
        assert_eq!(s.forecast.remaining_max, 60.0); // part 1: six seminars × 10, within 65 left
    }

    #[test]
    fn a_credit_group_ignores_a_threshold() {
        let mut r = rules();
        r.admission_threshold = Some(40.0);
        let (s, _) = run(&r, &works(1, "s", 3, Some(8.0)), &[]);
        assert_eq!((s.admission, s.verdict), (None, Verdict::NotCredited));
    }

    #[test]
    fn an_exam_threshold_brings_admission_back_and_counts_the_sum() {
        let mut r = rules();
        r.control_type = ControlType::Exam;
        r.admission_threshold = Some(40.0);
        let (s, _) = run(&r, &works(1, "s", 3, Some(8.0)), &[]);
        let a = s.admission.unwrap();
        assert_eq!((a.threshold, a.semester_earned, a.to_go, a.status), (40.0, 24.0, 16.0, AdmissionStatus::Possible));
        assert_eq!(s.verdict, Verdict::Possible);
        let (s, _) = run(&r, &works(1, "s", 4, Some(8.0)), &works(20, "s", 1, Some(9.0)));
        assert_eq!(s.verdict, Verdict::AdmittedToExam);
        r.admission_threshold = None;
        assert_eq!(run(&r, &[], &[]).0.verdict, Verdict::NoAdmission);
    }

    #[test]
    fn every_grade_from_a_to_e_over_the_sum_of_both_parts() {
        // 40 in part 1 and 20 in part 2
        let (s, _) = run(&rules(), &works(1, "s", 5, Some(8.0)), &works(20, "s", 2, Some(10.0)));
        assert_eq!(s.earned, 60.0);
        let goals: Vec<(&str, f64, bool)> = s.forecast.targets.iter().map(|t| (t.grade.as_str(), t.needed, t.achieved)).collect();
        assert_eq!(goals, [("A", 35.0, false), ("B", 25.0, false), ("C", 15.0, false), ("D", 5.0, false), ("E", 0.0, true)]);
        assert_eq!(s.grade.unwrap().grade, "E");
    }
}
