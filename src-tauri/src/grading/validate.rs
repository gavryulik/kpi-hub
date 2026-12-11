use super::{fmt_num, ControlType, Grading, ItemKind, MAX_RATING};
use serde::Serialize;
use std::collections::HashSet;

/// `errors` block saving; `warnings` are shown but allowed (e.g. a half-filled РСО while editing).
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Problems {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    /// Works made by the save (0 for a mere check).
    pub created_works: usize,
}

impl Problems {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

fn label(i: usize, name: &str) -> String {
    if name.trim().is_empty() { format!("Елемент №{}", i + 1) } else { format!("«{}»", name.trim()) }
}

pub fn check(g: &Grading) -> Problems {
    check_with(g, MAX_RATING)
}

/// `target`: what the maxima should add up to — 100, or a part's maximum of a combined grading.
pub fn check_with(g: &Grading, target: f64) -> Problems {
    let mut p = Problems::default();

    if g.items.is_empty() {
        p.errors.push("Додайте хоча б один елемент оцінювання.".into());
    }

    let mut ids = HashSet::new();
    for (i, it) in g.items.iter().enumerate() {
        let who = label(i, &it.name);
        if g.control_type == ControlType::Credit && it.kind == ItemKind::Exam {
            p.errors.push(format!(
                "{who}: для заліку елемент типу «Екзамен» не потрібен - усі 100 балів набираються за семестр."
            ));
        }
        if it.name.trim().is_empty() {
            p.errors.push(format!("{who}: вкажіть назву."));
        }
        if it.id.trim().is_empty() || !ids.insert(it.id.as_str()) {
            p.errors.push(format!("{who}: внутрішній ідентифікатор порожній або повторюється."));
        }
        if !(1..=100).contains(&it.count) {
            p.errors.push(format!("{who}: кількість має бути від 1 до 100."));
        }
        if !it.max_points.is_finite() || it.max_points <= 0.0 || it.max_points > MAX_RATING {
            p.errors.push(format!("{who}: максимум за одну роботу має бути більшим за 0 і не більшим за 100."));
        } else if it.total_max() > MAX_RATING + 1e-9 && !it.is_over() {
            p.errors.push(format!("{who}: разом {} - більше за 100 балів.", fmt_num(it.total_max())));
        }
    }

    if g.yearly {
        for (i, it) in g.items.iter().enumerate() {
            let who = label(i, &it.name);
            match it.semester {
                Some(1 | 2) => {}
                _ => p.errors.push(format!("{who}: вкажіть семестр - 1 або 2.")),
            }
            if it.kind == ItemKind::Exam && it.semester == Some(1) {
                p.errors.push(format!("{who}: екзамен річного предмета - у кінці року, тож у 2 семестрі."));
            }
        }
        for half in [1, 2] {
            if !g.items.is_empty() && !g.items.iter().any(|i| i.semester == Some(half)) {
                p.warnings.push(format!("У {half} семестрі ще немає елементів."));
            }
        }
    }

    let mut bands = g.scale.iter();
    if g.scale.len() < 2 {
        p.errors.push("У шкалі оцінок має бути щонайменше дві оцінки.".into());
    }
    for b in &g.scale {
        if b.grade.trim().is_empty() {
            p.errors.push("У шкалі є оцінка без назви.".into());
        }
        if !b.min.is_finite() || !(0.0..=MAX_RATING).contains(&b.min) {
            p.errors.push(format!("Оцінка «{}»: поріг має бути від 0 до 100.", b.grade.trim()));
        }
    }
    if let Some(mut prev) = bands.next() {
        for b in bands {
            if b.min >= prev.min {
                p.errors.push("Шкала має йти від більшого порогу до меншого, без повторів.".into());
                break;
            }
            prev = b;
        }
    }
    if g.scale.iter().all(|b| b.min > 0.0) && !g.scale.is_empty() {
        p.warnings.push("У шкалі немає оцінки для балів нижче найменшого порогу.".into());
    }

    // a credit has no admission: what is saved there is ignored
    if let Some(t) = g.admission_threshold.filter(|_| g.control_type == ControlType::Exam) {
        if !t.is_finite() || t < 0.0 {
            p.errors.push("Поріг допуску не може бути від'ємним.".into());
        } else if t > g.semester_max() + 1e-9 && g.semester_max() > 0.0 {
            p.warnings.push(format!(
                "Поріг допуску ({}) більший за семестрові бали ({}).",
                fmt_num(t),
                fmt_num(g.semester_max())
            ));
        }
    }

    let sum = g.sum_max();
    if !g.items.is_empty() && (sum - target).abs() > 1e-9 {
        p.warnings.push(format!("Сума максимумів: {} з {}.", fmt_num(sum), fmt_num(target)));
    }
    p
}

/// Strict check for imports (syllabus): the maxima must add up to exactly 100.
pub fn ensure_sum_100(g: &Grading) -> Result<(), String> {
    let sum = g.sum_max();
    if (sum - MAX_RATING).abs() > 1e-9 {
        return Err(format!("Сума максимальних балів за роботи дорівнює {}, а має бути 100.", fmt_num(sum)));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grading::{default_scale, grading, item, kdm, over_bonus, BonusMode, ControlType, GradeBand};

    fn valid() -> Grading {
        grading(vec![
            item("l", "Лабораторні", ItemKind::Lab, 5, 8.0),
            item("t", "Контрольна", ItemKind::Test, 1, 20.0),
            item("e", "Екзамен", ItemKind::Exam, 1, 40.0),
        ])
    }

    #[test]
    fn valid_rso_has_no_problems() {
        assert_eq!(check(&valid()), Problems::default());
        assert!(ensure_sum_100(&valid()).is_ok());
    }

    #[test]
    fn sum_is_a_warning_in_the_editor_and_an_error_for_imports() {
        let mut g = valid();
        g.items[0].max_points = 7.0; // 35 + 20 + 40 = 95
        let p = check(&g);
        assert!(p.is_ok());
        assert_eq!(p.warnings, ["Сума максимумів: 95 з 100."]);
        assert_eq!(ensure_sum_100(&g).unwrap_err(), "Сума максимальних балів за роботи дорівнює 95, а має бути 100.");
    }

    #[test]
    fn a_credit_cannot_have_an_exam_item() {
        let mut g = valid(); // contains «Екзамен» of kind exam
        g.control_type = ControlType::Credit;
        let e = check(&g).errors;
        assert!(e.iter().any(|m| m.starts_with("«Екзамен»: для заліку елемент типу «Екзамен» не потрібен")), "{e:?}");
        g.items.pop(); // 60 points left; a credit has to add up to 100 from the semester alone
        assert!(check(&g).is_ok());
        assert_eq!(check(&g).warnings, ["Сума максимумів: 60 з 100."]);
        g.items[0].max_points = 12.0; // 5 × 12 = 60
        g.items[1].max_points = 40.0; // + 40 = 100, all of it earned during the semester
        assert_eq!(check(&g), Problems::default());
    }

    #[test]
    fn a_bonus_on_top_is_outside_the_sum_and_a_bonus_inside_is_in_it() {
        let mut g = valid();
        g.items.push(over_bonus("b", "Бонус", 1, 10.0));
        assert_eq!(check(&g), Problems::default());
        assert!(ensure_sum_100(&g).is_ok());
        // the same bonus inside the 100: the sum is 110 and the editor says so
        g.items[3].bonus_mode = BonusMode::Inside;
        assert_eq!(check(&g).warnings, ["Сума максимумів: 110 з 100."]);
        assert!(ensure_sum_100(&g).is_err());
    }

    #[test]
    fn kdm_six_tests_a_rgr_and_an_inside_bonus_make_exactly_100() {
        let g = kdm();
        assert_eq!(g.sum_max(), 100.0);
        assert_eq!(check(&g), Problems::default());
        assert!(ensure_sum_100(&g).is_ok());
    }

    #[test]
    fn a_bonus_over_the_limit_of_one_item_is_an_error_only_inside() {
        let mut g = valid();
        g.items.push(over_bonus("b", "Бонус", 1, 100.0));
        g.items[3].count = 2;
        assert!(check(&g).errors.is_empty()); // on top: no limit besides 100 a work
        g.items[3].bonus_mode = BonusMode::Inside;
        assert!(check(&g).errors.iter().any(|e| e.contains("більше за 100")));
    }

    #[test]
    fn item_errors() {
        let mut g = valid();
        g.items[0].name = "  ".into();
        g.items[1].count = 0;
        g.items[2].max_points = -1.0;
        g.items.push(item("l", "Дубль id", ItemKind::Other, 1, 1.0));
        let e = check(&g).errors;
        assert!(e.iter().any(|m| m.starts_with("Елемент №1: вкажіть назву")), "{e:?}");
        assert!(e.iter().any(|m| m.contains("«Контрольна»: кількість")));
        assert!(e.iter().any(|m| m.contains("«Екзамен»: максимум")));
        assert!(e.iter().any(|m| m.contains("«Дубль id»: внутрішній ідентифікатор")));
        assert!(check(&grading(vec![])).errors[0].contains("хоча б один елемент"));
    }

    #[test]
    fn scale_and_threshold_errors() {
        let mut g = valid();
        g.scale = vec![GradeBand { grade: "A".into(), min: 60.0 }, GradeBand { grade: "B".into(), min: 70.0 }];
        assert!(check(&g).errors.iter().any(|m| m.contains("від більшого порогу")));
        g.scale = default_scale();
        g.admission_threshold = Some(-5.0);
        assert!(check(&g).errors.iter().any(|m| m.contains("від'ємним")));
        g.admission_threshold = Some(95.0);
        assert!(check(&g).warnings.iter().any(|m| m.contains("більший за семестрові")));
        g.scale = vec![GradeBand { grade: "A".into(), min: 60.0 }];
        assert!(check(&g).errors.iter().any(|m| m.contains("щонайменше дві")));
    }

    #[test]
    fn a_hidden_threshold_of_a_credit_blocks_nothing() {
        let mut g = grading(vec![item("l", "Лаби", ItemKind::Lab, 10, 10.0)]);
        g.control_type = ControlType::Credit;
        g.admission_threshold = Some(150.0); // typed while it was an exam
        assert!(check(&g).errors.is_empty());
    }
}
