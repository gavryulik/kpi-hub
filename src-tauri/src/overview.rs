//! «Завдання»: the works of every subject together with the manual deadlines, filtered and
//! ordered. Pure, the page only shows it.

use crate::{
    grading::calc::CLOSED,
    models::{Assignment, ManualDeadline, Subject},
    schedule::occurrences::kyiv_today,
};
use chrono::{DateTime, Datelike, Duration, Utc};
use serde::{Deserialize, Serialize};

/// The last status: a handed in work.
const SUBMITTED: &str = "submitted";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "source", rename_all = "lowercase")]
pub enum Task {
    Work(Assignment),
    Manual(ManualDeadline),
}

impl Task {
    pub fn subject_id(&self) -> Option<i64> {
        match self {
            Task::Work(w) => Some(w.subject_id),
            Task::Manual(m) => m.subject_id,
        }
    }

    fn due(&self) -> Option<DateTime<Utc>> {
        match self {
            Task::Work(w) => w.deadline_at.as_deref()?.parse().ok(),
            Task::Manual(m) => m.due_at.parse().ok(),
        }
    }

    /// Its deadline is closed, so it is never overdue: a work «Зроблено» or «Здано», a ticked one.
    fn closed(&self) -> bool {
        match self {
            Task::Work(w) => CLOSED.contains(&w.status.as_str()),
            Task::Manual(m) => m.done,
        }
    }

    /// Off the «Активні» list, on the «Здані» one: a handed in work, a ticked manual deadline.
    /// The one place that says what finished means.
    fn finished(&self) -> bool {
        match self {
            Task::Work(w) => w.status == SUBMITTED,
            Task::Manual(m) => m.done,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    All,
    /// Due by the end of the current week (Monday-Sunday, Kyiv), the overdue ones included.
    Week,
    Dated,
    Undated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    Subjects,
    /// One list by due date.
    Date,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filter {
    pub mode: Mode,
    pub view: View,
    pub subject_id: Option<i64>,
    /// false: the active ones (not handed in, not ticked); true: only the finished ones.
    pub finished: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// None: «Власні» (manual deadlines of no subject), or the single list of the date view.
    pub subject_id: Option<i64>,
    pub tasks: Vec<Task>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Overview {
    pub view: View,
    pub groups: Vec<Group>,
    /// Works and manual deadlines in the whole app, whatever the filter: an empty app is not
    /// «everything handed in».
    pub total: usize,
}

fn fits(task: &Task, mode: Mode, now: DateTime<Utc>) -> bool {
    match mode {
        Mode::All => true,
        Mode::Dated => task.due().is_some(),
        Mode::Undated => task.due().is_none(),
        Mode::Week => task.due().is_some_and(|at| {
            let today = kyiv_today(now);
            let sunday = today + Duration::days(7 - i64::from(today.weekday().number_from_monday()));
            (at < now && !task.closed()) || (today..=sunday).contains(&kyiv_today(at))
        }),
    }
}

/// By subject: groups follow the order of `subjects`, «Власні» last. Inside a group, and in the
/// date view, the dated come first, earliest on top (so the overdue lead).
pub fn build(
    subjects: &[Subject],
    works: Vec<Assignment>,
    deadlines: Vec<ManualDeadline>,
    filter: Filter,
    now: DateTime<Utc>,
) -> Overview {
    let total = works.len() + deadlines.len();
    let place = |task: &Task| task.subject_id().and_then(|id| subjects.iter().position(|s| s.id == id));
    let mut shown: Vec<Task> = works
        .into_iter()
        .map(Task::Work)
        .chain(deadlines.into_iter().map(Task::Manual))
        .filter(|t| t.finished() == filter.finished)
        .filter(|t| filter.subject_id.is_none_or(|id| t.subject_id() == Some(id)))
        .filter(|t| fits(t, filter.mode, now))
        .collect();
    // stable: works without a date keep the order they came in (kind, number)
    shown.sort_by_key(|t| (t.due().is_none(), t.due(), place(t).unwrap_or(usize::MAX)));

    let groups = match filter.view {
        View::Date => vec![Group { subject_id: None, tasks: shown }],
        View::Subjects => {
            let mut tasks: Vec<Vec<Task>> = vec![vec![]; subjects.len() + 1]; // the last: «Власні»
            for task in shown {
                tasks[place(&task).unwrap_or(subjects.len())].push(task);
            }
            let ids = subjects.iter().map(|s| Some(s.id)).chain([None]);
            ids.zip(tasks).map(|(subject_id, tasks)| Group { subject_id, tasks }).collect()
        }
    };
    Overview { view: filter.view, groups: groups.into_iter().filter(|g| !g.tasks.is_empty()).collect(), total }
}

#[cfg(test)]
mod tests;
