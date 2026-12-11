use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Link {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subject {
    pub id: i64,
    pub name: String,
    pub short_name: Option<String>,
    pub teachers: Vec<String>,
    /// Teacher name → lesson kinds they teach ("lec" / "prac" / "lab"); filled from the schedule.
    #[serde(default)]
    pub teacher_roles: std::collections::BTreeMap<String, Vec<String>>,
    pub color: String,
    pub links: Vec<Link>,
    pub grading: Option<serde_json::Value>,
    pub created_at: String,
    /// Set when the subject is in «Архів»: the term it belongs to (`terms.id`).
    #[serde(default)]
    pub archived_term: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectInput {
    pub name: String,
    pub short_name: Option<String>,
    #[serde(default)]
    pub teachers: Vec<String>,
    pub color: String,
    #[serde(default)]
    pub links: Vec<Link>,
}

pub const KINDS: &[&str] = &["lab", "practical", "coursework", "rgr", "test", "exam", "bonus", "other"];
/// In order: a work only ever moves to a later one, so the last («Здано») is final.
pub const STATUSES: &[&str] = &["todo", "in_progress", "done", "submitted"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Assignment {
    pub id: i64,
    pub subject_id: i64,
    pub kind: String,
    pub number: Option<i64>,
    pub title: String,
    pub description: String,
    pub deadline_at: Option<String>,
    pub status: String,
    pub points: Option<f64>,
    /// Grading item this work counts for; None = matched by kind and number (see grading::calc).
    pub rso_item: Option<String>,
    /// Deliberately taken out of the grading: never matched automatically, counts for nothing.
    pub rso_detached: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssignmentInput {
    pub subject_id: i64,
    pub kind: String,
    pub number: Option<i64>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub deadline_at: Option<String>,
    pub status: String,
    pub points: Option<f64>,
    #[serde(default)]
    pub rso_item: Option<String>,
    #[serde(default)]
    pub rso_detached: bool,
}

/// Manually created deadline (not tied to an assignment).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ManualDeadline {
    pub id: i64,
    pub subject_id: Option<i64>,
    pub title: String,
    pub due_at: String,
    pub done: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualDeadlineInput {
    pub subject_id: Option<i64>,
    pub title: String,
    pub due_at: String,
}

/// Unified view: assignment deadlines + manual deadlines.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeadlineItem {
    pub source: String, // "assignment" | "manual"
    pub id: i64,
    pub subject_id: Option<i64>,
    pub title: String,
    pub kind: Option<String>,
    pub number: Option<i64>,
    pub due_at: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub full_name: String,
    pub group: String,
    /// KPI schedule API id of the group, set when picked from the list.
    pub group_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct NotificationSettings {
    pub enabled: bool,
    /// Minutes before the deadline, e.g. [1440, 180].
    pub offsets_min: Vec<i64>,
    /// Remind before each class.
    pub lessons_enabled: bool,
    pub lesson_offset_min: i64,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self { enabled: true, offsets_min: vec![1440, 180], lessons_enabled: true, lesson_offset_min: 10 }
    }
}
