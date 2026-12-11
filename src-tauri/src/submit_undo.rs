//! «Здано» is final, except for a few seconds in which a slip can be taken back. What there was
//! before is remembered only in memory, so after the window (or a restart) there is no way back.

use crate::{
    db::now_iso,
    error::{AppError, AppResult},
    models::Assignment,
};
use rusqlite::{params, Connection};
use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// The toast lasts 8 s (src/lib/submitUndo.ts); the rest is slack for the click to arrive.
const WINDOW: Duration = Duration::from_secs(10);
/// The window opens after the points dialog; one left open for longer than this forfeits it.
const OPEN_WITHIN: Duration = Duration::from_secs(10 * 60);

struct Before {
    status: String,
    points: Option<f64>,
    submitted_at: Instant,
    opened_at: Option<Instant>,
}

#[derive(Default)]
pub struct SubmitUndo(Mutex<HashMap<i64, Before>>);

impl SubmitUndo {
    fn map(&self) -> MutexGuard<'_, HashMap<i64, Before>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Call after a status change; `before` is the work as it was.
    pub fn remember(&self, before: &Assignment, status: &str, now: Instant) {
        if before.status != "submitted" && status == "submitted" {
            let entry = Before { status: before.status.clone(), points: before.points, submitted_at: now, opened_at: None };
            self.map().insert(before.id, entry);
        }
    }

    pub fn open(&self, id: i64, now: Instant) {
        if let Some(b) = self.map().get_mut(&id) {
            if b.opened_at.is_none() && now.duration_since(b.submitted_at) <= OPEN_WITHIN {
                b.opened_at = Some(now);
            }
        }
    }

    pub fn undo(&self, c: &Connection, id: i64, now: Instant) -> AppResult<()> {
        crate::archive::ensure_active_of(c, "assignments", id)?;
        let mut map = self.map();
        let b = map
            .get(&id)
            .filter(|b| b.opened_at.is_some_and(|at| now.duration_since(at) <= WINDOW))
            .ok_or_else(|| AppError::Rejected("Час на скасування минув.".into()))?;
        c.execute(
            "UPDATE assignments SET status = ?1, points = ?2, updated_at = ?3 WHERE id = ?4 AND status = 'submitted'",
            params![b.status, b.points, now_iso(), id],
        )?;
        map.remove(&id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        commands::{assignments, subjects},
        db::test_conn,
    };

    fn work(c: &Connection) -> i64 {
        let s = subjects::create_db(c, &subjects::sample("ОП")).unwrap().id;
        let mut i = assignments::sample(s, None);
        i.status = "in_progress".into();
        let id = assignments::create_db(c, &i).unwrap().id;
        // points typed into a work make it «Здано» by themselves; this one has them and is not
        c.execute("UPDATE assignments SET points = 3 WHERE id = ?1", [id]).unwrap();
        id
    }

    /// Hands the work in and enters points, as the UI does.
    fn hand_in(c: &Connection, undo: &SubmitUndo, id: i64, at: Instant) {
        let before = assignments::get_db(c, id).unwrap();
        assignments::set_status_db(c, id, "submitted").unwrap();
        undo.remember(&before, "submitted", at);
        c.execute("UPDATE assignments SET points = 5 WHERE id = ?1", [id]).unwrap();
    }

    fn state(c: &Connection, id: i64) -> (String, Option<f64>) {
        let w = assignments::get_db(c, id).unwrap();
        (w.status, w.points)
    }

    #[test]
    fn gives_back_status_and_points_inside_the_window_only_once() {
        let (c, undo, t0) = (test_conn(), SubmitUndo::default(), Instant::now());
        let id = work(&c);
        hand_in(&c, &undo, id, t0);
        assert!(undo.undo(&c, id, t0).is_err()); // the window has not been opened
        undo.open(id, t0 + Duration::from_secs(60)); // after the points dialog
        undo.undo(&c, id, t0 + Duration::from_secs(68)).unwrap();
        assert_eq!(state(&c, id), ("in_progress".to_string(), Some(3.0)));
        assert!(undo.undo(&c, id, t0 + Duration::from_secs(68)).is_err());
    }

    #[test]
    fn too_late_is_too_late_and_the_window_can_not_be_opened_again() {
        let (c, undo, t0) = (test_conn(), SubmitUndo::default(), Instant::now());
        let id = work(&c);
        hand_in(&c, &undo, id, t0);
        undo.open(id, t0);
        undo.open(id, t0 + Duration::from_secs(60));
        let error = undo.undo(&c, id, t0 + Duration::from_secs(11)).unwrap_err().to_string();
        assert!(error.contains("минув"), "{error}");
        assert_eq!(state(&c, id), ("submitted".to_string(), Some(5.0)));
    }

    #[test]
    fn only_the_change_to_submitted_is_remembered() {
        let (c, undo, t0) = (test_conn(), SubmitUndo::default(), Instant::now());
        let id = work(&c);
        undo.remember(&assignments::get_db(&c, id).unwrap(), "done", t0);
        undo.open(id, t0);
        assert!(undo.undo(&c, id, t0).is_err());
    }
}
