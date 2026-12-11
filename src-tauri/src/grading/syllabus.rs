//! Reads the JSON an external AI returns for the syllabus prompt and turns it into a `Grading`.
//! Everything that can be wrong gets a plain Ukrainian explanation.

use super::{default_scale, validate, BonusMode, ControlType, GradeBand, Grading, Item, ItemKind, Source};
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyllabusParse {
    /// Present only when there are no errors.
    pub grading: Option<Grading>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    /// The syllabus gave no scale, so the KPI one was filled in.
    pub default_scale: bool,
    /// The syllabus gave no admission threshold: 60% of the semester points will be used.
    pub auto_threshold: bool,
}

const KINDS: [(&str, ItemKind); 8] = [
    ("lab", ItemKind::Lab),
    ("practical", ItemKind::Practical),
    ("coursework", ItemKind::Coursework),
    ("rgr", ItemKind::Rgr),
    ("test", ItemKind::Test),
    ("exam", ItemKind::Exam),
    ("bonus", ItemKind::Bonus),
    ("other", ItemKind::Other),
];

/// A number that may arrive as `5`, `"5"` or `"7,5"`.
fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().replace(',', ".").parse().ok(),
        _ => None,
    }
}

/// The JSON object inside the reply, ignoring chatter and ```json fences around it.
fn json_slice(text: &str) -> Option<&str> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    (end > start).then(|| &text[start..=end])
}

/// Rules written before the bonus had a mode (an old code, an AI reply that never heard of it) put
/// the bonus outside the 100. When the sum is not `target` as it stands but is once the bonuses
/// that name no mode are taken out, they are bonuses «понад 100». An explicit mode is never changed.
/// Only for items that all came through `parse_items` without errors (`raw` and `items` line up).
pub(super) fn settle_legacy_bonus(raw: &[Value], items: &mut [Item], target: f64) {
    let sum = |items: &[Item]| super::fsum(items.iter().filter(|i| !i.is_over()).map(Item::total_max));
    if raw.len() != items.len() || (sum(items) - target).abs() < 1e-9 {
        return;
    }
    let legacy: Vec<usize> = (0..items.len())
        .filter(|&i| items[i].kind == ItemKind::Bonus && raw[i].get("bonusMode").is_none())
        .collect();
    let mut tried = items.to_vec();
    for &i in &legacy {
        tried[i].bonus_mode = BonusMode::Over;
    }
    if !legacy.is_empty() && (sum(&tried) - target).abs() < 1e-9 {
        items.clone_from_slice(&tried);
    }
}

/// The `items` array: every problem is reported, only complete items are returned.
pub(super) fn parse_items(raw_items: &[Value], errors: &mut Vec<String>) -> Vec<Item> {
    let mut items = vec![];
    for (i, v) in raw_items.iter().enumerate() {
        let name = v.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string();
        let who = if name.is_empty() { format!("Елемент №{}", i + 1) } else { format!("«{name}»") };
        if name.is_empty() {
            errors.push(format!("{who}: немає назви («name»)."));
        }
        let kind_text = v.get("kind").and_then(Value::as_str).unwrap_or("").trim().to_lowercase();
        let kind = KINDS.iter().find(|(k, _)| *k == kind_text).map(|(_, k)| *k);
        if kind.is_none() {
            errors.push(format!(
                "{who}: невідомий тип «{}». Дозволені: {}.",
                kind_text,
                KINDS.iter().map(|(k, _)| *k).collect::<Vec<_>>().join(", ")
            ));
        }
        let count = v.get("count").and_then(num);
        if !count.is_some_and(|c| c.fract() == 0.0 && c >= 1.0 && c <= 100.0) {
            errors.push(format!("{who}: «count» має бути цілим числом від 1 до 100."));
        }
        let max = v.get("maxPoints").and_then(num);
        if !max.is_some_and(|m| m > 0.0 && m <= 100.0) {
            errors.push(format!("{who}: «maxPoints» (максимум за одну роботу) має бути числом більше 0."));
        }
        let bonus_mode = match v.get("bonusMode").and_then(Value::as_str).map(|m| m.trim().to_lowercase()).as_deref() {
            None | Some("inside") => BonusMode::Inside,
            Some("over") => BonusMode::Over,
            Some(other) => {
                errors.push(format!("{who}: «bonusMode» має бути \"inside\" або \"over\", а не «{other}»."));
                BonusMode::Inside
            }
        };
        if let (Some(kind), Some(count), Some(max)) = (kind, count, max) {
            items.push(Item { id: format!("item-{}", i + 1), name, kind, count: count as u32, max_points: max, bonus_mode, semester: None });
        }
    }
    items
}

pub fn parse_response(raw: &str) -> SyllabusParse {
    let mut out = SyllabusParse::default();
    let text = raw.trim();
    if text.is_empty() {
        out.errors.push("Відповідь порожня. Вставте відповідь ШІ повністю.".into());
        return out;
    }
    let Some(slice) = json_slice(text) else {
        out.errors.push("У відповіді не знайдено JSON. Попросіть ШІ повернути лише JSON за схемою з промпту.".into());
        return out;
    };
    let root: Value = match serde_json::from_str(slice) {
        Ok(v) => v,
        Err(e) => {
            out.errors.push(format!(
                "Не вдалося прочитати JSON (рядок {}, символ {}). Попросіть ШІ повернути лише JSON без пояснень, повністю, без обрізання.",
                e.line(),
                e.column()
            ));
            return out;
        }
    };
    parse_value(&root)
}

/// The checks of an already read object.
pub(super) fn parse_value(root: &Value) -> SyllabusParse {
    let mut out = SyllabusParse::default();
    let Some(raw_items) = root.get("items").and_then(Value::as_array) else {
        out.errors.push("У відповіді немає списку «items» з елементами оцінювання.".into());
        return out;
    };

    let mut items = parse_items(raw_items, &mut out.errors);
    if out.errors.is_empty() {
        settle_legacy_bonus(raw_items, &mut items, super::MAX_RATING);
    }

    // Form of control: an exam unless the syllabus says "credit".
    let control_type = match root.get("controlType") {
        None | Some(Value::Null) => {
            out.warnings.push("У відповіді не вказано форму контролю («controlType») - взято екзамен.".into());
            ControlType::Exam
        }
        Some(v) => match v.as_str().map(|t| t.trim().to_lowercase()).as_deref() {
            Some("exam") => ControlType::Exam,
            Some("credit") => ControlType::Credit,
            _ => {
                out.errors.push("«controlType» має бути \"exam\" (екзамен) або \"credit\" (залік).".into());
                ControlType::Exam
            }
        },
    };

    // Admission threshold, for exams only: a number, or null/absent for the default
    // (60% of the semester points).
    let given = root.get("admissionThreshold").filter(|_| control_type == ControlType::Exam);
    let threshold = match given {
        None | Some(Value::Null) => None,
        Some(v) => match num(v) {
            Some(t) => Some(t),
            None => {
                out.errors.push("«admissionThreshold» має бути числом або null.".into());
                None
            }
        },
    };
    out.auto_threshold = control_type == ControlType::Exam && threshold.is_none();

    // Scale: from the syllabus, or the KPI one.
    let mut scale = vec![];
    match root.get("scale") {
        None | Some(Value::Null) => {}
        Some(Value::Array(bands)) if bands.is_empty() => {}
        Some(Value::Array(bands)) => {
            for (i, b) in bands.iter().enumerate() {
                let grade = b.get("grade").map(|g| g.as_str().map(String::from).unwrap_or_else(|| g.to_string()));
                match (grade, b.get("min").and_then(num)) {
                    (Some(grade), Some(min)) if !grade.trim().is_empty() => scale.push(GradeBand { grade: grade.trim().into(), min }),
                    _ => out.errors.push(format!("Шкала, оцінка №{}: потрібні «grade» і числове «min».", i + 1)),
                }
            }
        }
        Some(_) => out.errors.push("«scale» має бути списком оцінок або null.".into()),
    }
    out.default_scale = scale.is_empty() && out.errors.is_empty();
    if scale.is_empty() {
        scale = default_scale();
    }
    scale.sort_by(|a, b| b.min.total_cmp(&a.min));

    if !out.errors.is_empty() {
        return out;
    }

    let grading = Grading { control_type, items, admission_threshold: threshold, scale, source: Source::Syllabus, yearly: false };
    out.errors.extend(validate::check(&grading).errors);
    if out.errors.is_empty() {
        if let Err(m) = validate::ensure_sum_100(&grading) {
            out.errors.push(format!(
                "{m} Перевірте, чи не пропущено елемент і чи розбито роботи з різними балами на окремі елементи (наприклад, «Лабораторні 1-3» і «Лабораторні 4-6»)."
            ));
        }
    }
    if out.errors.is_empty() {
        out.warnings.extend(validate::check(&grading).warnings);
        out.grading = Some(grading);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 3×3 + 3×8 labs, a 15-point test, a 52-point exam = 100.
    const GOOD: &str = r#"{
      "items": [
        {"name": "Лабораторні 1–3", "kind": "lab", "count": 3, "maxPoints": 3},
        {"name": "Лабораторні 4–6", "kind": "lab", "count": 3, "maxPoints": 8},
        {"name": "Контрольна", "kind": "test", "count": 1, "maxPoints": 15},
        {"name": "Екзамен", "kind": "exam", "count": 1, "maxPoints": 52}
      ],
      "admissionThreshold": 24,
      "scale": [{"grade":"A","min":90},{"grade":"B","min":75},{"grade":"C","min":60},{"grade":"F","min":0}]
    }"#;

    fn errors(raw: &str) -> Vec<String> {
        let p = parse_response(raw);
        assert!(p.grading.is_none(), "unexpectedly valid: {raw}");
        p.errors
    }

    #[test]
    fn valid_response_becomes_a_grading() {
        let p = parse_response(GOOD);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        let g = p.grading.unwrap();
        assert_eq!(g.source, Source::Syllabus);
        assert_eq!(g.items.len(), 4);
        assert_eq!(g.sum_max(), 100.0);
        assert_eq!(g.items[1].name, "Лабораторні 4–6");
        assert_eq!((g.items[1].count, g.items[1].max_points), (3, 8.0));
        assert_eq!(g.admission_threshold, Some(24.0));
        assert_eq!(g.scale.len(), 4);
        assert!(!p.default_scale && !p.auto_threshold);
        // ids are unique and non-empty
        let ids: std::collections::HashSet<_> = g.items.iter().map(|i| &i.id).collect();
        assert_eq!(ids.len(), 4);
    }

    #[test]
    fn tolerates_fences_chatter_numeric_strings_and_kind_case() {
        let raw = format!(
            "Звісно, ось результат:\n```json\n{}\n```\nЯкщо потрібно — уточню.",
            GOOD.replace("\"count\": 3, \"maxPoints\": 8", "\"count\": \"3\", \"maxPoints\": \"8\"").replace("\"exam\"", "\"EXAM\"")
        );
        let p = parse_response(&raw);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(p.grading.unwrap().items[1].max_points, 8.0);
        let comma = GOOD.replace("\"maxPoints\": 15", "\"maxPoints\": \"15,0\"");
        assert!(parse_response(&comma).errors.is_empty());
    }

    const CREDIT: &str = r#"{
      "controlType": "credit",
      "items": [
        {"name": "Лабораторні", "kind": "lab", "count": 8, "maxPoints": 10},
        {"name": "Контрольна", "kind": "test", "count": 1, "maxPoints": 20}
      ],
      "admissionThreshold": null,
      "scale": null
    }"#;

    #[test]
    fn the_form_of_control_comes_from_the_reply() {
        let g = parse_response(CREDIT).grading.unwrap();
        assert_eq!(g.control_type, ControlType::Credit);
        assert_eq!(g.sum_max(), 100.0);
        // a threshold in the reply means nothing for a credit
        let with = parse_response(&CREDIT.replace("\"admissionThreshold\": null", "\"admissionThreshold\": 40"));
        assert_eq!((with.grading.unwrap().admission_threshold, with.auto_threshold), (None, false));
        assert_eq!(g.admission_threshold, None);
        let exam = parse_response(&GOOD.replacen("\"items\"", "\"controlType\": \"exam\", \"items\"", 1));
        assert_eq!(exam.grading.unwrap().control_type, ControlType::Exam);
        assert!(parse_response(&CREDIT.replace("credit", "CREDIT")).grading.is_some()); // case does not matter
    }

    #[test]
    fn a_reply_without_a_form_of_control_is_an_exam_with_a_note() {
        let p = parse_response(GOOD); // the old reply format
        assert_eq!(p.grading.unwrap().control_type, ControlType::Exam);
        assert!(p.warnings.iter().any(|m| m.contains("«controlType»")), "{:?}", p.warnings);
        assert!(parse_response(&CREDIT).warnings.is_empty());
    }

    #[test]
    fn a_credit_with_an_exam_item_or_an_unknown_form_is_an_error() {
        let with_exam = CREDIT.replace(
            "{\"name\": \"Контрольна\", \"kind\": \"test\", \"count\": 1, \"maxPoints\": 20}",
            "{\"name\": \"Екзамен\", \"kind\": \"exam\", \"count\": 1, \"maxPoints\": 20}",
        );
        assert!(errors(&with_exam).iter().any(|m| m.contains("для заліку елемент типу «Екзамен» не потрібен")));
        assert!(errors(&CREDIT.replace("\"credit\"", "\"test\""))[0].contains("«controlType» має бути"));
    }

    #[test]
    fn missing_scale_and_threshold_fall_back_to_defaults() {
        let raw = r#"{"items":[{"name":"Усе","kind":"lab","count":10,"maxPoints":10}],"admissionThreshold":null,"scale":null}"#;
        let p = parse_response(raw);
        let g = p.grading.unwrap();
        assert!(p.default_scale && p.auto_threshold);
        assert_eq!(g.scale, default_scale());
        assert_eq!(g.admission_threshold, None);
        assert_eq!(g.effective_threshold(), 60.0); // 60% of the semester points
        // keys may simply be absent
        let bare = parse_response(r#"{"items":[{"name":"Усе","kind":"other","count":1,"maxPoints":100}]}"#);
        assert!(bare.grading.is_some() && bare.default_scale && bare.auto_threshold);
    }

    #[test]
    fn scale_is_sorted_from_the_top_and_bonus_is_outside_the_sum() {
        let raw = r#"{"items":[
            {"name":"Усе","kind":"lab","count":10,"maxPoints":10},
            {"name":"Заохочення","kind":"bonus","count":1,"maxPoints":10}],
          "scale":[{"grade":"C","min":60},{"grade":"A","min":90},{"grade":"F","min":0}]}"#;
        let g = parse_response(raw).grading.unwrap();
        assert_eq!(g.scale.iter().map(|b| b.grade.as_str()).collect::<Vec<_>>(), ["A", "C", "F"]);
        assert_eq!(g.sum_max(), 100.0);
    }

    #[test]
    fn the_sum_must_be_exactly_100() {
        let e = errors(&GOOD.replace("\"maxPoints\": 52", "\"maxPoints\": 44"));
        assert_eq!(e.len(), 1);
        assert!(e[0].starts_with("Сума максимальних балів за роботи дорівнює 92, а має бути 100."), "{}", e[0]);
        assert!(e[0].contains("«Лабораторні 1-3» і «Лабораторні 4-6»"));
        let over = errors(&GOOD.replace("\"maxPoints\": 52", "\"maxPoints\": 60"));
        assert!(over[0].contains("дорівнює 108"));
    }

    #[test]
    fn explains_what_is_wrong_with_the_reply() {
        assert_eq!(errors("   "), ["Відповідь порожня. Вставте відповідь ШІ повністю."]);
        assert!(errors("Не можу цього зробити.")[0].contains("не знайдено JSON"));
        assert!(errors(r#"{"items": [ {"name": "x" "#)[0].contains("не знайдено JSON")); // cut off, no closing brace
        let broken = errors("{\"items\": [ {\"name\": \"x\", } ]}");
        assert!(broken[0].starts_with("Не вдалося прочитати JSON (рядок 1, символ"), "{}", broken[0]);
        assert!(errors(r#"{"scale": null}"#)[0].contains("немає списку «items»"));
        assert!(errors(r#"{"items": "x"}"#)[0].contains("немає списку «items»"));
    }

    #[test]
    fn item_level_errors_are_specific() {
        let e = errors(
            r#"{"items":[
              {"name":"Лаби","kind":"laboratory","count":3,"maxPoints":5},
              {"name":"","kind":"lab","count":0,"maxPoints":5},
              {"name":"Тест","kind":"test","count":1.5,"maxPoints":"багато"}]}"#,
        );
        assert!(e.iter().any(|m| m.starts_with("«Лаби»: невідомий тип «laboratory». Дозволені: lab, practical, coursework")), "{e:?}");
        assert!(e.iter().any(|m| m.starts_with("Елемент №2: немає назви")));
        assert!(e.iter().any(|m| m.starts_with("Елемент №2: «count»")));
        assert!(e.iter().any(|m| m.starts_with("«Тест»: «count»")));
        assert!(e.iter().any(|m| m.starts_with("«Тест»: «maxPoints»")));
    }

    #[test]
    fn threshold_and_scale_errors() {
        let base = |extra: &str| format!(r#"{{"items":[{{"name":"Усе","kind":"lab","count":10,"maxPoints":10}}],{extra}}}"#);
        assert!(errors(&base(r#""admissionThreshold": "багато""#))[0].contains("admissionThreshold"));
        assert!(errors(&base(r#""admissionThreshold": -3"#))[0].contains("від'ємним"));
        assert!(errors(&base(r#""scale": "A-F""#))[0].contains("«scale» має бути списком"));
        assert!(errors(&base(r#""scale": [{"grade":"A"}]"#))[0].contains("Шкала, оцінка №1"));
        let dup = errors(&base(r#""scale": [{"grade":"A","min":60},{"grade":"B","min":60}]"#));
        assert!(dup[0].contains("від більшого порогу"), "{dup:?}");
    }

    #[test]
    fn practical_items_are_accepted_and_counted_in_the_semester() {
        let raw = r#"{"controlType":"exam","items":[
            {"name":"Практичні","kind":"practical","count":5,"maxPoints":8},
            {"name":"Екзамен","kind":"exam","count":1,"maxPoints":60}]}"#;
        let p = parse_response(raw);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        let g = p.grading.unwrap();
        assert_eq!(g.items[0].kind, ItemKind::Practical);
        assert_eq!(g.semester_max(), 40.0);
        assert_eq!(serde_json::to_value(&g).unwrap()["items"][0]["kind"], "practical");
    }

    const WITH_BONUS: &str = r#"{"controlType":"credit","items":[
        {"name":"Лаби","kind":"lab","count":10,"maxPoints":10},
        {"name":"Бонус","kind":"bonus","count":1,"maxPoints":10 BONUS}]}"#;

    fn bonus(extra: &str) -> SyllabusParse {
        parse_response(&WITH_BONUS.replace(" BONUS", extra))
    }

    #[test]
    fn the_bonus_mode_is_read_from_the_reply() {
        let on_top = bonus(r#","bonusMode":"over""#).grading.unwrap();
        assert_eq!((on_top.items[1].bonus_mode, on_top.sum_max()), (BonusMode::Over, 100.0));
        let errors = bonus(r#","bonusMode":"inside""#).errors; // inside: 110 is not 100
        assert!(errors[0].contains("дорівнює 110"), "{errors:?}");
        assert!(bonus(r#","bonusMode":"sideways""#).errors.iter().any(|e| e.contains("«bonusMode»")));
    }

    #[test]
    fn a_reply_without_a_mode_keeps_working_the_way_it_did() {
        // the old rule: the bonus is outside the 100. The sum only fits that way, so that is what it is
        let g = bonus("").grading.unwrap();
        assert_eq!((g.items[1].bonus_mode, g.sum_max()), (BonusMode::Over, 100.0));
        // when the bonus is needed to make 100 it is inside
        let raw = r#"{"controlType":"credit","items":[
            {"name":"Лаби","kind":"lab","count":9,"maxPoints":10},
            {"name":"Бонус","kind":"bonus","count":1,"maxPoints":10}]}"#;
        let g = parse_response(raw).grading.unwrap();
        assert_eq!((g.items[1].bonus_mode, g.sum_max()), (BonusMode::Inside, 100.0));
    }
}
