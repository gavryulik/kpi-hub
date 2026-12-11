use crate::{
    submit_undo::SubmitUndo,
    db::{now_iso, Db},
    error::{AppError, AppResult},
    models::{Assignment, AssignmentInput, KINDS, STATUSES},
};
use rusqlite::{params, Connection, Row};
use std::time::Instant;
use tauri::State;

const COLS: &str = "id, subject_id, kind, number, title, description, deadline_at, status, points, created_at, updated_at, rso_item, rso_detached";

fn from_row(r: &Row) -> rusqlite::Result<Assignment> {
    Ok(Assignment {
        id: r.get(0)?,
        subject_id: r.get(1)?,
        kind: r.get(2)?,
        number: r.get(3)?,
        title: r.get(4)?,
        description: r.get(5)?,
        deadline_at: r.get(6)?,
        status: r.get(7)?,
        points: r.get(8)?,
        created_at: r.get(9)?,
        updated_at: r.get(10)?,
        rso_item: r.get(11)?,
        rso_detached: r.get::<_, i64>(12)? != 0,
    })
}

fn rso_item(i: &AssignmentInput) -> Option<String> {
    i.rso_item.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

/// Linking to an item ends the "detached" state.
fn rso_detached(i: &AssignmentInput) -> i64 {
    (i.rso_detached && rso_item(i).is_none()) as i64
}

fn validate(i: &AssignmentInput) -> AppResult<()> {
    if !KINDS.contains(&i.kind.as_str()) {
        return Err(AppError::Invalid(format!("unknown kind {}", i.kind)));
    }
    if !STATUSES.contains(&i.status.as_str()) {
        return Err(AppError::Invalid(format!("unknown status {}", i.status)));
    }
    if let Some(d) = &i.deadline_at {
        chrono::DateTime::parse_from_rfc3339(d)
            .map_err(|_| AppError::Invalid(format!("bad deadline {d}")))?;
    }
    if i.points.is_some_and(|p| p < 0.0) {
        return Err(AppError::Invalid("negative points".into()));
    }
    Ok(())
}

pub fn list_db(c: &Connection, subject_id: Option<i64>) -> AppResult<Vec<Assignment>> {
    let mut st = c.prepare(&format!(
        "SELECT {COLS} FROM assignments
         WHERE (?1 IS NULL OR subject_id = ?1)
         ORDER BY kind, COALESCE(number, 1000000), id"
    ))?;
    let rows = st.query_map([subject_id], from_row)?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn get_db(c: &Connection, id: i64) -> AppResult<Assignment> {
    c.query_row(&format!("SELECT {COLS} FROM assignments WHERE id = ?1"), [id], from_row)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => AppError::NotFound,
            e => e.into(),
        })
}

/// Points were entered for a work: it is «Здано» now, unless it already was (never lowered).
/// The one place of this rule: every way of entering points (the field in «Оцінювання», the works
/// list, the work's dialog, a new work typed with points) goes through it.
pub fn status_after_points(current: &str) -> &str {
    let at = |s: &str| STATUSES.iter().position(|x| *x == s);
    if at(current) < at("submitted") { "submitted" } else { current }
}

pub fn create_db(c: &Connection, i: &AssignmentInput) -> AppResult<Assignment> {
    crate::archive::ensure_active(c, i.subject_id)?;
    validate(i)?;
    let now = now_iso();
    let status = if i.points.is_some() { status_after_points(&i.status) } else { i.status.as_str() };
    c.execute(
        "INSERT INTO assignments (subject_id, kind, number, title, description, deadline_at, status, points, created_at, updated_at, rso_item, rso_detached)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, ?10, ?11)",
        params![i.subject_id, i.kind, i.number, i.title.trim(), i.description, i.deadline_at, status, i.points, now, rso_item(i), rso_detached(i)],
    )?;
    get_db(c, c.last_insert_rowid())
}

/// Statuses only go forward (staying is fine); «Здано» is final.
fn check_transition(from: &str, to: &str) -> AppResult<()> {
    let at = |s: &str| STATUSES.iter().position(|x| *x == s);
    if at(to) >= at(from) {
        return Ok(());
    }
    Err(AppError::Rejected(if from == "submitted" {
        "Роботу вже здано - її статус не змінюється.".into()
    } else {
        "Статус можна змінити лише вперед.".into()
    }))
}

pub fn update_db(c: &Connection, id: i64, i: &AssignmentInput) -> AppResult<Assignment> {
    crate::archive::ensure_active_of(c, "assignments", id)?;
    crate::archive::ensure_active(c, i.subject_id)?;
    validate(i)?;
    let before = get_db(c, id)?;
    check_transition(&before.status, &i.status)?;
    // a score typed in (any number, 0 too) makes the work «Здано»; clearing it, or saving a work
    // whose score did not change, leaves the status as it is
    let entered = i.points.is_some() && i.points != before.points;
    let status = if entered { status_after_points(&i.status) } else { i.status.as_str() };
    let n = c.execute(
        "UPDATE assignments SET subject_id=?1, kind=?2, number=?3, title=?4, description=?5,
         deadline_at=?6, status=?7, points=?8, updated_at=?9, rso_item=?10, rso_detached=?11 WHERE id=?12",
        params![i.subject_id, i.kind, i.number, i.title.trim(), i.description, i.deadline_at, status, i.points, now_iso(), rso_item(i), rso_detached(i), id],
    )?;
    if n == 0 {
        return Err(AppError::NotFound);
    }
    get_db(c, id)
}

pub fn set_status_db(c: &Connection, id: i64, status: &str) -> AppResult<Assignment> {
    crate::archive::ensure_active_of(c, "assignments", id)?;
    if !STATUSES.contains(&status) {
        return Err(AppError::Invalid(format!("unknown status {status}")));
    }
    check_transition(&get_db(c, id)?.status, status)?;
    let n = c.execute("UPDATE assignments SET status=?1, updated_at=?2 WHERE id=?3", params![status, now_iso(), id])?;
    if n == 0 {
        return Err(AppError::NotFound);
    }
    get_db(c, id)
}

pub fn delete_db(c: &Connection, id: i64) -> AppResult<()> {
    crate::archive::ensure_active_of(c, "assignments", id)?;
    if c.execute("DELETE FROM assignments WHERE id = ?1", [id])? == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

#[tauri::command]
pub fn list_assignments(db: State<Db>, subject_id: Option<i64>) -> AppResult<Vec<Assignment>> {
    db.with(|c| list_db(c, subject_id))
}
#[tauri::command]
pub fn create_assignment(db: State<Db>, input: AssignmentInput) -> AppResult<Assignment> {
    db.with(|c| create_db(c, &input))
}
#[tauri::command]
pub fn update_assignment(db: State<Db>, undo: State<SubmitUndo>, id: i64, input: AssignmentInput) -> AppResult<Assignment> {
    db.with(|c| {
        let before = get_db(c, id)?;
        let after = update_db(c, id, &input)?;
        undo.remember(&before, &after.status, Instant::now());
        Ok(after)
    })
}
#[tauri::command]
pub fn set_assignment_status(db: State<Db>, undo: State<SubmitUndo>, id: i64, status: String) -> AppResult<Assignment> {
    db.with(|c| {
        let before = get_db(c, id)?;
        let after = set_status_db(c, id, &status)?;
        undo.remember(&before, &after.status, Instant::now());
        Ok(after)
    })
}
/// Starts the seconds in which «Здано» can still be taken back.
#[tauri::command]
pub fn open_submit_undo(undo: State<SubmitUndo>, id: i64) {
    undo.open(id, Instant::now())
}
#[tauri::command]
pub fn undo_submit(db: State<Db>, undo: State<SubmitUndo>, id: i64) -> AppResult<()> {
    db.with(|c| undo.undo(c, id, Instant::now()))
}
#[tauri::command]
pub fn delete_assignment(db: State<Db>, id: i64) -> AppResult<()> {
    db.with(|c| delete_db(c, id))
}

#[cfg(test)]
pub fn sample(subject_id: i64, deadline: Option<&str>) -> AssignmentInput {
    AssignmentInput {
        subject_id,
        kind: "lab".into(),
        number: Some(1),
        title: "Тема".into(),
        description: String::new(),
        deadline_at: deadline.map(String::from),
        status: "todo".into(),
        points: None,
        rso_item: None,
        rso_detached: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{commands::subjects, db::test_conn};

    #[test]
    fn crud_status_and_cascade() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("ОП")).unwrap();
        let a = create_db(&c, &sample(s.id, Some("2026-12-10T10:00:00Z"))).unwrap();
        assert_eq!(a.status, "todo");

        assert_eq!(set_status_db(&c, a.id, "done").unwrap().status, "done");
        assert!(set_status_db(&c, a.id, "bogus").is_err());

        let mut upd = sample(s.id, None);
        upd.points = Some(7.5);
        upd.status = "done".into();
        assert_eq!(update_db(&c, a.id, &upd).unwrap().points, Some(7.5));

        assert_eq!(list_db(&c, Some(s.id)).unwrap().len(), 1);
        assert_eq!(list_db(&c, Some(999)).unwrap().len(), 0);

        subjects::delete_db(&c, s.id).unwrap(); // ON DELETE CASCADE
        assert!(matches!(get_db(&c, a.id), Err(AppError::NotFound)));
    }

    #[test]
    fn validation() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("ОП")).unwrap();
        let mut bad = sample(s.id, Some("not a date"));
        assert!(create_db(&c, &bad).is_err());
        bad.deadline_at = None;
        bad.kind = "nope".into();
        assert!(create_db(&c, &bad).is_err());
    }

    #[test]
    fn statuses_only_go_forward() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("ОП")).unwrap().id;
        let new = |status: &str| {
            let mut i = sample(s, None);
            i.status = status.into();
            create_db(&c, &i).unwrap()
        };
        let order = ["todo", "in_progress", "done", "submitted"];
        for (from, a) in order.iter().enumerate() {
            for (to, b) in order.iter().enumerate() {
                let w = new(a);
                // one step, a jump forward, and staying are fine; nothing else is
                assert_eq!(set_status_db(&c, w.id, b).is_ok(), to >= from, "{a} → {b}");
                let kept = get_db(&c, w.id).unwrap().status;
                assert_eq!(kept, order[from.max(to)], "{a} → {b}");
            }
        }
        let error = set_status_db(&c, new("submitted").id, "done").unwrap_err().to_string();
        assert!(error.contains("вже здано"), "{error}");
        assert!(set_status_db(&c, new("todo").id, "defended").is_err()); // gone
    }

    #[test]
    fn editing_a_handed_in_work_keeps_its_status_but_not_its_other_fields() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("ОП")).unwrap().id;
        let mut i = sample(s, None);
        i.status = "submitted".into();
        let w = create_db(&c, &i).unwrap();
        i.points = Some(4.0);
        i.title = "Нова тема".into();
        i.deadline_at = Some("2026-12-20T10:00:00Z".into());
        let after = update_db(&c, w.id, &i).unwrap();
        assert_eq!((after.points, after.title.as_str(), after.status.as_str()), (Some(4.0), "Нова тема", "submitted"));
        i.status = "done".into();
        i.title = "Не збережеться".into();
        assert!(update_db(&c, w.id, &i).is_err());
        assert_eq!(get_db(&c, w.id).unwrap().title, "Нова тема");
    }

    fn work_with(c: &Connection, status: &str, points: Option<f64>, deadline: Option<&str>) -> Assignment {
        let s = crate::commands::subjects::create_db(c, &crate::commands::subjects::sample("ОП")).unwrap().id;
        let mut i = sample(s, deadline);
        i.status = status.into();
        let w = create_db(c, &i).unwrap();
        c.execute("UPDATE assignments SET points = ?1 WHERE id = ?2", params![points, w.id]).unwrap();
        get_db(c, w.id).unwrap()
    }

    fn typed(w: &Assignment, points: Option<f64>) -> AssignmentInput {
        let mut i = sample(w.subject_id, w.deadline_at.as_deref());
        i.status = w.status.clone();
        i.points = points;
        i
    }

    #[test]
    fn a_score_typed_into_an_early_work_makes_it_submitted() {
        for from in ["todo", "in_progress", "done"] {
            let c = test_conn();
            let w = work_with(&c, from, None, None);
            let after = update_db(&c, w.id, &typed(&w, Some(10.0))).unwrap();
            assert_eq!((after.status.as_str(), after.points), ("submitted", Some(10.0)), "{from}");
        }
    }

    #[test]
    fn zero_is_a_score_too() {
        let c = test_conn();
        let w = work_with(&c, "todo", None, None);
        assert_eq!(update_db(&c, w.id, &typed(&w, Some(0.0))).unwrap().status, "submitted");
    }

    #[test]
    fn a_submitted_work_stays_submitted_and_clearing_a_score_does_not_roll_back() {
        let c = test_conn();
        let w = work_with(&c, "submitted", Some(7.0), None);
        let after = update_db(&c, w.id, &typed(&w, Some(9.0))).unwrap();
        assert_eq!((after.status.as_str(), after.points), ("submitted", Some(9.0)));
        let cleared = update_db(&c, w.id, &typed(&after, None)).unwrap();
        assert_eq!((cleared.status.as_str(), cleared.points), ("submitted", None));
        // an early work whose score is cleared keeps its status as well
        let w = work_with(&c, "in_progress", Some(4.0), None);
        let cleared = update_db(&c, w.id, &typed(&w, None)).unwrap();
        assert_eq!((cleared.status.as_str(), cleared.points), ("in_progress", None));
    }

    #[test]
    fn saving_a_work_whose_score_did_not_change_does_not_change_its_status() {
        let c = test_conn();
        let w = work_with(&c, "in_progress", Some(4.0), None);
        let mut i = typed(&w, Some(4.0));
        i.title = "Нова тема".into();
        assert_eq!(update_db(&c, w.id, &i).unwrap().status, "in_progress");
    }

    #[test]
    fn a_new_work_typed_with_points_is_submitted_without_them_it_is_as_asked() {
        let c = test_conn();
        let s = crate::commands::subjects::create_db(&c, &crate::commands::subjects::sample("ОП")).unwrap().id;
        let mut i = sample(s, None);
        i.status = "todo".into();
        assert_eq!(create_db(&c, &i).unwrap().status, "todo");
        i.points = Some(5.0);
        assert_eq!(create_db(&c, &i).unwrap().status, "submitted");
    }

    #[test]
    fn the_other_way_to_enter_points_does_the_same_and_the_deadline_closes() {
        let c = test_conn();
        let w = work_with(&c, "todo", None, Some("2099-01-01T10:00:00Z"));
        let open = |c: &Connection| crate::commands::deadlines::list_db(c, None, false).unwrap().len();
        let all = |c: &Connection| crate::commands::deadlines::list_db(c, None, true).unwrap().iter().filter(|d| d.done).count();
        assert_eq!((open(&c), all(&c)), (1, 0));
        crate::grading::store::set_points(&c, w.id, 8.0).unwrap();
        assert_eq!(get_db(&c, w.id).unwrap().status, "submitted");
        // «зроблено» closes the deadline on the main screen, as a manual change to «Здано» does
        assert_eq!((open(&c), all(&c)), (0, 1));
    }

}

/// First free number for a new work of this kind in the subject (numbers count per kind).
#[tauri::command]
pub fn next_work_number(db: State<Db>, subject_id: i64, kind: String) -> AppResult<i64> {
    db.with(|c| crate::numbering::next_work_number(c, subject_id, &kind))
}
