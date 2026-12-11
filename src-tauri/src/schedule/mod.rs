//! Class schedule: KPI group list, lessons cache, week parity and occurrences.
//! Data is fetched by the WebView (the KPI API blocks non-browser clients) and passed here raw.

pub mod electives;
pub mod group_change;
pub mod groups;
pub mod occurrences;
pub mod exams;
pub mod exams_parse;
pub mod ics;
pub mod import;
pub mod parse;
pub mod store;
pub mod suggest;
pub mod weeks;

use serde::{Deserialize, Serialize};

/// KPI pairs last 95 minutes.
pub const PAIR_MINUTES: i64 = 95;
pub const KINDS: &[&str] = &["lec", "prac", "lab", "other"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KpiGroup {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub faculty: String,
}

/// A recurring lesson slot joined with the user's overrides and subject binding.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Lesson {
    pub id: i64,
    pub source: String,
    pub week: i64,
    pub day: i64,
    pub start: String,
    pub name: String,
    pub kind: String,
    pub lecturer: Option<String>,
    pub location: Option<String>,
    pub dates: Vec<String>,
    pub lesson_key: String,
    pub room: Option<String>,
    pub url: Option<String>,
    pub subject_id: Option<i64>,
}

/// One concrete class on a specific date.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Occurrence {
    pub lesson: Lesson,
    pub date: String,
    pub starts_at: String,
    pub ends_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ScheduleMeta {
    pub group_id: Option<i64>,
    pub group_name: Option<String>,
    pub fetched_at: Option<String>,
    /// Monday ("YYYY-MM-DD") of any week that counts as week 1.
    pub week1_monday: Option<String>,
    /// A new group's schedule brought overlapping disciplines: open the choice window.
    pub ask_electives: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleView {
    pub meta: ScheduleMeta,
    pub lessons: Vec<Lesson>,
    /// Downloaded KPI classes, hidden ones included: tells «nothing published» from «all hidden».
    pub kpi_lessons: i64,
    /// Week (1/2) of today in Kyiv, if the week anchor is known.
    pub current_week: Option<u8>,
    /// Monday of the current week, "YYYY-MM-DD".
    pub current_monday: String,
    /// Result of the automatic subject import that ran together with a schedule save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import: Option<import::ImportReport>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NowNext {
    pub current: Option<Occurrence>,
    pub next: Option<Occurrence>,
    pub today: Vec<Occurrence>,
}

/// The nearest later day that has classes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpcomingDay {
    /// Kyiv date, "YYYY-MM-DD".
    pub date: String,
    /// 1 = tomorrow, 2 = the day after, …
    pub days_ahead: i64,
    /// All classes of that day, by start time; the first one is the nearest.
    pub items: Vec<Occurrence>,
}

/// What the «Сьогодні» screen shows for the classes.
/// Classes left today → `card` (+ `rest`); nothing left → `day` (tomorrow or the nearest day with classes).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DayPlan {
    /// The class on now, or the next one today.
    pub card: Option<Occurrence>,
    /// `card` is happening right now.
    pub ongoing: bool,
    /// The other classes still ahead today (finished ones are left out).
    pub rest: Vec<Occurrence>,
    /// Set only when nothing is left today.
    pub day: Option<UpcomingDay>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualLessonInput {
    pub day: i64,
    pub start: String,
    pub name: String,
    pub kind: String,
    pub lecturer: Option<String>,
}
