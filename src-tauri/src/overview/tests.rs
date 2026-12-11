use super::*;
use crate::{
    commands::{assignments, deadlines, subjects},
    db::test_conn,
    models::ManualDeadlineInput,
};
use rusqlite::Connection;

/// Wednesday 09.12.2026, 12:00 in Kyiv (UTC+2). The week ends on Sunday 13.12.
const NOW: &str = "2026-12-09T10:00:00Z";

fn work(c: &Connection, subject: i64, number: i64, deadline: Option<&str>, status: &str) {
    let mut input = assignments::sample(subject, deadline);
    input.number = Some(number);
    input.status = status.into();
    assignments::create_db(c, &input).unwrap();
}

fn manual(c: &Connection, subject_id: Option<i64>, title: &str, due: &str, done: bool) {
    let input = ManualDeadlineInput { subject_id, title: title.into(), due_at: due.into() };
    let id = deadlines::create_manual_db(c, &input).unwrap().id;
    deadlines::set_manual_done_db(c, id, done).unwrap();
}

/// Subject «А»: works 1-9 and two manual deadlines; «Б»: one undated work 20; «В»: only a submitted
/// work; and two manual deadlines of no subject.
fn database() -> (Connection, [i64; 3]) {
    let c = test_conn();
    let ids = ["А", "Б", "В"].map(|n| subjects::create_db(&c, &subjects::sample(n)).unwrap().id);
    let a = ids[0];
    work(&c, a, 1, None, "todo");
    work(&c, a, 2, Some("2026-12-20T10:00:00Z"), "todo"); // later
    work(&c, a, 3, Some("2026-12-13T21:59:00Z"), "in_progress"); // Sunday 23:59 in Kyiv
    work(&c, a, 4, Some("2026-12-13T22:00:00Z"), "todo"); // Monday 00:00 in Kyiv
    work(&c, a, 5, Some("2026-11-01T10:00:00Z"), "todo"); // long overdue
    work(&c, a, 6, Some("2026-12-09T07:00:00Z"), "todo"); // overdue since this morning
    work(&c, a, 7, Some("2026-11-02T10:00:00Z"), "done"); // done: not overdue any more
    work(&c, a, 8, Some("2026-12-10T10:00:00Z"), "done");
    work(&c, a, 9, Some("2026-12-11T10:00:00Z"), "submitted");
    work(&c, ids[1], 20, None, "todo");
    work(&c, ids[2], 30, None, "submitted");
    manual(&c, Some(a), "квіз", "2026-12-12T10:00:00Z", false);
    manual(&c, Some(a), "тест", "2026-12-10T08:00:00Z", true);
    manual(&c, None, "внесок", "2026-12-01T10:00:00Z", false); // overdue
    manual(&c, None, "подія", "2026-12-25T10:00:00Z", false);
    (c, ids)
}

fn name(task: &Task) -> String {
    match task {
        Task::Work(w) => w.number.unwrap().to_string(),
        Task::Manual(m) => m.title.clone(),
    }
}

type Shown = Vec<(Option<i64>, Vec<String>)>;

fn run(c: &Connection, view: View, mode: Mode, subject_id: Option<i64>, finished: bool) -> Shown {
    let overview = build(
        &subjects::list_db(c).unwrap(),
        assignments::list_db(c, None).unwrap(),
        deadlines::list_manual_db(c).unwrap(),
        Filter { mode, view, subject_id, finished },
        NOW.parse().unwrap(),
    );
    assert_eq!((overview.total, overview.view), (15, view));
    overview.groups.into_iter().map(|g| (g.subject_id, g.tasks.iter().map(name).collect())).collect()
}

fn group(subject_id: Option<i64>, names: &str) -> (Option<i64>, Vec<String>) {
    (subject_id, names.split(' ').map(String::from).collect())
}

#[test]
fn by_subject_with_manual_deadlines_inside_and_their_own_group_last() {
    let (c, [a, b, _]) = database();
    assert_eq!(
        run(&c, View::Subjects, Mode::All, None, false),
        [group(Some(a), "5 7 6 8 квіз 3 4 2 1"), group(Some(b), "20"), group(None, "внесок подія")]
    );
}

#[test]
fn by_date_is_one_list_with_the_undated_at_the_end() {
    let (c, _) = database();
    assert_eq!(run(&c, View::Date, Mode::All, None, false), [group(None, "5 7 внесок 6 8 квіз 3 4 2 подія 1 20")]);
}

#[test]
fn finished_is_a_list_of_its_own_not_an_addition_to_the_active_one() {
    let (c, [a, _, v]) = database();
    // submitted works and ticked manual deadlines, and nothing else
    assert_eq!(
        run(&c, View::Subjects, Mode::All, None, true),
        [group(Some(a), "тест 9"), group(Some(v), "30")]
    );
    assert_eq!(run(&c, View::Date, Mode::All, None, true), [group(None, "тест 9 30")]);
    // «зроблено» is not handed in: it stays among the active ones
    let active: Vec<String> = run(&c, View::Date, Mode::All, None, false).remove(0).1;
    assert!(active.contains(&"7".to_string()) && active.contains(&"8".to_string()));
    // together they are everything, and no task is in both
    let finished: Vec<String> = run(&c, View::Date, Mode::All, None, true).remove(0).1;
    assert!(finished.iter().all(|n| !active.contains(n)));
    assert_eq!(active.len() + finished.len(), 15);
}

#[test]
fn finished_works_with_the_mode_and_the_subject() {
    let (c, [a, _, v]) = database();
    // this week: «тест» (10.12) and work 9 (11.12); the undated 30 is not due this week
    assert_eq!(run(&c, View::Date, Mode::Week, None, true), [group(None, "тест 9")]);
    assert_eq!(run(&c, View::Subjects, Mode::Undated, None, true), [group(Some(v), "30")]);
    assert_eq!(run(&c, View::Subjects, Mode::Dated, None, true), [group(Some(a), "тест 9")]);
    // one subject
    assert_eq!(run(&c, View::Subjects, Mode::All, Some(v), true), [group(Some(v), "30")]);
    assert_eq!(run(&c, View::Subjects, Mode::Week, Some(a), true), [group(Some(a), "тест 9")]);
    assert!(run(&c, View::Subjects, Mode::Week, Some(v), true).is_empty());
    // the active list of the same subject has none of them
    assert!(run(&c, View::Date, Mode::All, Some(v), false).is_empty());
}

#[test]
fn this_week_is_up_to_sunday_in_kyiv_plus_the_overdue() {
    let (c, [a, ..]) = database();
    // 4 is next Monday, 7 was done long ago, «подія» is far ahead
    assert_eq!(
        run(&c, View::Subjects, Mode::Week, None, false),
        [group(Some(a), "5 6 8 квіз 3"), group(None, "внесок")]
    );
    assert_eq!(run(&c, View::Date, Mode::Week, None, false), [group(None, "5 внесок 6 8 квіз 3")]);
}

#[test]
fn with_and_without_a_deadline() {
    let (c, [a, b, _]) = database();
    assert_eq!(
        run(&c, View::Subjects, Mode::Dated, None, false),
        [group(Some(a), "5 7 6 8 квіз 3 4 2"), group(None, "внесок подія")]
    );
    // a manual deadline always has a date
    assert_eq!(run(&c, View::Subjects, Mode::Undated, None, false), [group(Some(a), "1"), group(Some(b), "20")]);
}

#[test]
fn one_subject_only() {
    let (c, [_, b, v]) = database();
    assert_eq!(run(&c, View::Subjects, Mode::All, Some(b), false), [group(Some(b), "20")]);
    assert!(run(&c, View::Subjects, Mode::All, Some(v), false).is_empty()); // nothing fits: no empty group
    assert!(run(&c, View::Date, Mode::All, Some(v), false).is_empty());
}
