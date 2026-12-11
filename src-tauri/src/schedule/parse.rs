use super::{groups::normalize, weeks};
use crate::error::{AppError, AppResult};
use chrono::NaiveDate;
use serde::Deserialize;

#[derive(Deserialize)]
struct RawSchedule {
    #[serde(rename = "scheduleFirstWeek", default)]
    first: Vec<RawDay>,
    #[serde(rename = "scheduleSecondWeek", default)]
    second: Vec<RawDay>,
}

#[derive(Deserialize)]
struct RawDay {
    #[serde(default)]
    pairs: Vec<RawPair>,
}

#[derive(Deserialize)]
struct RawPair {
    name: String,
    #[serde(default)]
    tag: Option<String>,
    time: String,
    #[serde(default)]
    lecturer: Option<RawLecturer>,
    #[serde(default)]
    location: Option<serde_json::Value>,
    #[serde(default)]
    dates: Vec<String>,
}

#[derive(Deserialize)]
struct RawLecturer {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedLesson {
    pub week: i64,
    pub day: i64,
    pub start: String,
    pub name: String,
    pub kind: String,
    pub lecturer: Option<String>,
    pub location: Option<String>,
    pub dates: Vec<String>,
    pub lesson_key: String,
}

/// Stable key for user overrides: discipline + kind + lecturer.
pub fn lesson_key(name: &str, kind: &str, lecturer: Option<&str>) -> String {
    format!("{}|{}|{}", normalize(name), kind, lecturer.map(normalize).unwrap_or_default())
}

pub fn kind_from_tag(tag: Option<&str>) -> &'static str {
    match tag {
        Some("lec") => "lec",
        Some("prac") => "prac",
        Some("lab") => "lab",
        _ => "other",
    }
}

/// "12:20:00" / "8:30" → "12:20"
pub fn hhmm(t: &str) -> Option<String> {
    let mut it = t.split(':');
    let h: u32 = it.next()?.trim().parse().ok()?;
    let m: u32 = it.next()?.trim().parse().ok()?;
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

pub fn parse_lessons(raw: &str) -> AppResult<Vec<ParsedLesson>> {
    let s: RawSchedule = serde_json::from_str(raw)?;
    let mut out = vec![];
    for (week, days) in [(1, &s.first), (2, &s.second)] {
        for (i, day) in days.iter().enumerate() {
            for p in &day.pairs {
                let start = hhmm(&p.time).ok_or_else(|| AppError::Invalid(format!("bad time {}", p.time)))?;
                let kind = kind_from_tag(p.tag.as_deref()).to_string();
                let lecturer = p.lecturer.as_ref().map(|l| l.name.trim().to_string()).filter(|n| !n.is_empty());
                let location = p.location.as_ref().and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
                out.push(ParsedLesson {
                    week,
                    day: i as i64 + 1,
                    start,
                    name: p.name.trim().to_string(),
                    lesson_key: lesson_key(&p.name, &kind, lecturer.as_deref()),
                    kind,
                    lecturer,
                    location,
                    dates: p.dates.iter().filter(|d| weeks::parse_date(d).is_some()).cloned().collect(),
                });
            }
        }
    }
    Ok(out)
}

/// Fallback anchor when /time/current is unavailable: any dated week-1 lesson.
pub fn week1_monday_from_dates(lessons: &[ParsedLesson]) -> Option<NaiveDate> {
    lessons
        .iter()
        .filter(|l| l.week == 1)
        .flat_map(|l| l.dates.iter())
        .find_map(|d| weeks::parse_date(d))
        .map(weeks::monday_of)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../tests/fixtures/lessons_sample.json");

    #[test]
    fn parses_real_response() {
        let ls = parse_lessons(FIXTURE).unwrap();
        assert_eq!(ls.iter().filter(|l| l.week == 1).count(), 15);
        assert_eq!(ls.iter().filter(|l| l.week == 2).count(), 20);
        let asd = ls.iter().find(|l| l.week == 1 && l.day == 1 && l.start == "12:20").unwrap();
        assert!(asd.name.starts_with("Алгоритми та структури даних"));
        assert_eq!(asd.kind, "prac");
        assert_eq!(asd.lecturer.as_deref(), Some("Кленовий Максим Ігорович"));
        assert_eq!(asd.dates.first().map(String::as_str), Some("2026-09-14"));
        assert!(ls.iter().all(|l| ["lec", "prac", "lab"].contains(&l.kind.as_str())));
        assert!(ls.iter().all(|l| l.location.is_none()));
    }

    #[test]
    fn anchor_from_dates_agrees_with_time_current() {
        let ls = parse_lessons(FIXTURE).unwrap();
        let from_dates = week1_monday_from_dates(&ls).unwrap();
        let today = weeks::parse_date("2026-12-05").unwrap(); // API said currentWeek = 2 that day
        assert_eq!(weeks::week_of(today, from_dates), 2);
    }

    #[test]
    fn empty_and_broken_input() {
        assert!(parse_lessons(r#"{"groupCode":"0","scheduleFirstWeek":[],"scheduleSecondWeek":[]}"#).unwrap().is_empty());
        assert!(parse_lessons("<html>403</html>").is_err());
        assert_eq!(hhmm("8:30:00").as_deref(), Some("08:30"));
        assert_eq!(hhmm("25:00"), None);
    }

    #[test]
    fn lesson_key_is_stable_and_normalized() {
        assert_eq!(
            lesson_key("Англійська мова", "prac", Some("Степова Л. Д.")),
            lesson_key("англійська  мова", "prac", Some("СТЕПОВА Л.Д."))
        );
        assert_ne!(lesson_key("X", "lec", None), lesson_key("X", "prac", None));
    }
}
