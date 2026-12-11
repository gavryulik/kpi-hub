//! Grading (РСО): per-subject scoring rules stored as data in `subjects.grading`,
//! earned points taken from the subject's works, and all the arithmetic around them.

pub mod autocreate;
pub mod bulk;
pub mod calc;
pub mod combined;
pub mod group;
pub mod share;
pub mod store;
pub mod syllabus;
pub mod validate;

use serde::{Deserialize, Serialize};

/// The semester rating is out of 100; bonus points cannot push the total past it.
pub const MAX_RATING: f64 = 100.0;
/// Default admission threshold for an exam: share of the semester (non-exam) points.
pub const EXAM_ADMISSION_RATIO: f64 = 0.6;
/// Points that earn a credit («Зараховано») whatever the grade scale says.
pub const CREDIT_PASS_POINTS: f64 = 60.0;
pub const EPS: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Lab,
    Practical,
    Coursework,
    Rgr,
    Test,
    /// Exam or credit. Not part of the semester points used for admission.
    Exam,
    /// Incentive points; whether they are inside the 100 or on top depends on `BonusMode`.
    Bonus,
    Other,
}

/// How a bonus item relates to the 100 points. Meaningful for `ItemKind::Bonus` only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BonusMode {
    /// «Входить у 100»: an optional part of the 100-point sum, counted like any other item.
    #[default]
    Inside,
    /// «Додається понад 100»: extra points on top; outside the sum of maxima, they can only make
    /// up for lost points (the total is still cut at 100).
    Over,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Free-form unique id inside one grading (the UI uses UUIDs).
    pub id: String,
    pub name: String,
    pub kind: ItemKind,
    /// How many works this item consists of.
    pub count: u32,
    /// Maximum for ONE work; the item is worth `count × max_points`.
    pub max_points: f64,
    /// Missing in older saved rules and codes = «Входить у 100».
    #[serde(default)]
    pub bonus_mode: BonusMode,
    /// «Річний предмет» only: the semester (1 or 2) the element belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semester: Option<u8>,
}

impl Item {
    /// A bonus on top of the 100 points: not part of the sum of maxima.
    pub fn is_over(&self) -> bool {
        self.kind == ItemKind::Bonus && self.bonus_mode == BonusMode::Over
    }

    pub fn total_max(&self) -> f64 {
        self.count as f64 * self.max_points
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GradeBand {
    pub grade: String,
    /// Lowest total that earns this grade (inclusive).
    pub min: f64,
}

/// How the subject ends: an exam (екзамен) or a credit (залік).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ControlType {
    /// Admission is judged on the semester points; the grade comes after the exam.
    #[default]
    Exam,
    /// All 100 points are earned during the semester; 60 or more is a credit.
    Credit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Manual,
    Syllabus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Grading {
    /// Missing in older saved rules = exam.
    #[serde(default)]
    pub control_type: ControlType,
    #[serde(default)]
    pub items: Vec<Item>,
    /// Exams only. None = automatic: 60% of the semester points.
    #[serde(default)]
    pub admission_threshold: Option<f64>,
    #[serde(default = "default_scale")]
    pub scale: Vec<GradeBand>,
    #[serde(default)]
    pub source: Source,
    /// «Річний предмет»: elements of two semesters, one total of 100 and one grade at the end of
    /// the year (the points of the 1st semester stay and add up with the 2nd).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub yearly: bool,
}

/// KPI scale: 95–100 A, 85–94 B, 75–84 C, 65–74 D, 60–64 E, below 60 FX.
pub fn default_scale() -> Vec<GradeBand> {
    [("A", 95.0), ("B", 85.0), ("C", 75.0), ("D", 65.0), ("E", 60.0), ("FX", 0.0)]
        .into_iter()
        .map(|(grade, min)| GradeBand { grade: grade.into(), min })
        .collect()
}

impl Grading {
    /// Sum of all maxima except bonuses on top of the 100 — must be 100 for a complete РСО.
    pub fn sum_max(&self) -> f64 {
        fsum(self.items.iter().filter(|i| !i.is_over()).map(Item::total_max))
    }

    /// Points available before the exam (admission is judged on these). A bonus inside the 100
    /// counts, a bonus on top does not.
    pub fn semester_max(&self) -> f64 {
        fsum(self.items.iter().filter(|i| i.kind != ItemKind::Exam && !i.is_over()).map(Item::total_max))
    }

    /// Maximum of the elements of one semester of a yearly subject (a bonus on top not counted).
    pub fn half_max(&self, half: u8) -> f64 {
        fsum(self.items.iter().filter(|i| i.semester == Some(half) && !i.is_over()).map(Item::total_max))
    }
    /// Admission threshold of an exam; a credit has none.
    pub fn effective_threshold(&self) -> f64 {
        self.admission_threshold.unwrap_or_else(|| self.semester_max() * EXAM_ADMISSION_RATIO)
    }

    /// Grade for a point total: the highest band whose minimum is reached.
    pub fn grade_for(&self, points: f64) -> Option<&GradeBand> {
        self.scale
            .iter()
            .filter(|b| points + EPS >= b.min)
            .max_by(|a, b| a.min.total_cmp(&b.min))
    }
}

fn same_name(a: &str, b: &str) -> bool {
    let key = |s: &str| s.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect::<String>();
    key(a) == key(b)
}

/// An imported element that is already there (same kind and name) keeps its id, so its works and
/// points stay with it and nothing is made twice. Every other element gets a new id, never one
/// of the elements that are gone: works linked to those must not land in a stranger (BUG-13).
pub(crate) fn keep_ids(incoming: &[Item], existing: &[Item]) -> Vec<Item> {
    let stamp = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default();
    let mut used: Vec<&str> = vec![];
    incoming
        .iter()
        .enumerate()
        .map(|(n, item)| {
            let old = existing
                .iter()
                .find(|o| o.kind == item.kind && same_name(&o.name, &item.name) && !used.contains(&o.id.as_str()));
            let id = match old {
                Some(o) => {
                    used.push(&o.id);
                    o.id.clone()
                }
                None => format!("rso-{stamp:x}-{n}"),
            };
            Item { id, ..item.clone() }
        })
        .collect()
}

/// Sum of floats starting from +0.0. `Iterator::sum` on an empty f64 iterator is -0.0,
/// which serializes as `-0.0` and shows up as «-0» in the UI.
pub fn fsum(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(0.0, |a, b| a + b)
}

/// "7" / "7,5" — Ukrainian number formatting for messages built in Rust.
pub fn fmt_num(n: f64) -> String {
    if (n - n.round()).abs() < 1e-9 {
        format!("{}", n.round() as i64)
    } else {
        format!("{:.2}", n).trim_end_matches('0').trim_end_matches('.').replace('.', ",")
    }
}

#[cfg(test)]
pub fn item(id: &str, name: &str, kind: ItemKind, count: u32, max_points: f64) -> Item {
    Item { id: id.into(), name: name.into(), kind, count, max_points, bonus_mode: BonusMode::Inside, semester: None }
}

#[cfg(test)]
pub fn over_bonus(id: &str, name: &str, count: u32, max_points: f64) -> Item {
    Item { bonus_mode: BonusMode::Over, ..item(id, name, ItemKind::Bonus, count, max_points) }
}

#[cfg(test)]
pub fn grading(items: Vec<Item>) -> Grading {
    Grading { control_type: ControlType::Exam, items, admission_threshold: None, scale: default_scale(), source: Source::Manual, yearly: false }
}

/// КДМ: 6 tests × 10, a РГР 25 and a bonus 15 that is part of the 100 (a credit).
#[cfg(test)]
pub fn kdm() -> Grading {
    let mut g = grading(vec![
        item("kr", "КР", ItemKind::Test, 6, 10.0),
        item("rgr", "РГР", ItemKind::Rgr, 1, 25.0),
        item("b", "Бонус", ItemKind::Bonus, 1, 15.0),
    ]);
    g.control_type = ControlType::Credit;
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kpi_scale_boundaries() {
        let g = grading(vec![]);
        let grade = |p: f64| g.grade_for(p).unwrap().grade.clone();
        for (points, expected) in [
            (0.0, "FX"), (35.0, "FX"), (59.0, "FX"), (59.99, "FX"),
            (60.0, "E"), (64.0, "E"), (64.5, "E"),
            (65.0, "D"), (74.0, "D"),
            (75.0, "C"), (84.0, "C"),
            (85.0, "B"), (94.0, "B"), (94.5, "B"),
            (95.0, "A"), (100.0, "A"),
        ] {
            assert_eq!(grade(points), expected, "{points}");
        }
    }

    #[test]
    fn custom_scale_is_used() {
        let mut g = grading(vec![]);
        g.scale = vec![
            GradeBand { grade: "5".into(), min: 90.0 },
            GradeBand { grade: "4".into(), min: 70.0 },
            GradeBand { grade: "3".into(), min: 50.0 },
        ];
        assert_eq!(g.grade_for(89.9).unwrap().grade, "4");
        assert_eq!(g.grade_for(90.0).unwrap().grade, "5");
        assert!(g.grade_for(49.0).is_none()); // below the lowest band
    }

    #[test]
    fn maxima_sums() {
        let g = grading(vec![
            item("a", "Лаби 1–3", ItemKind::Lab, 3, 3.0),
            item("b", "Лаби 4–6", ItemKind::Lab, 3, 8.0),
            item("c", "Контрольна", ItemKind::Test, 1, 7.0),
            item("d", "Екзамен", ItemKind::Exam, 1, 60.0),
            over_bonus("e", "Бонус", 1, 10.0),
        ]);
        assert_eq!(g.sum_max(), 100.0); // 9 + 24 + 7 + 60, bonus on top is outside
        assert_eq!(g.semester_max(), 40.0); // without exam and the bonus on top
        assert_eq!(g.effective_threshold(), 24.0); // 60% of 40
        let mut g = g;
        g.admission_threshold = Some(30.0);
        assert_eq!(g.effective_threshold(), 30.0);
    }

    #[test]
    fn rules_saved_before_the_mode_existed_read_as_inside() {
        let old = r#"{"controlType":"exam","items":[{"id":"b","name":"Бонус","kind":"bonus","count":1,"maxPoints":5}],"scale":[]}"#;
        let g: Grading = serde_json::from_str(old).unwrap();
        assert_eq!(g.items[0].bonus_mode, BonusMode::Inside);
        let out = serde_json::to_value(&g).unwrap();
        assert_eq!(out["items"][0]["bonusMode"], "inside");
        let over: Item = serde_json::from_str(r#"{"id":"b","name":"Б","kind":"bonus","count":1,"maxPoints":5,"bonusMode":"over"}"#).unwrap();
        assert!(over.is_over() && !g.items[0].is_over());
        // a mode on an ordinary item means nothing
        let lab = Item { bonus_mode: BonusMode::Over, ..item("l", "Л", ItemKind::Lab, 1, 5.0) };
        assert!(!lab.is_over());
    }

    #[test]
    fn number_formatting() {
        assert_eq!(fmt_num(92.0), "92");
        assert_eq!(fmt_num(7.5), "7,5");
        assert_eq!(fmt_num(33.333333), "33,33");
    }
}

#[cfg(test)]
mod yearly_tests;
