//! Semesters ("terms"). The KPI API says nothing about them (no number, no dates; only the current
//! week), so the app works them out from dates: September - January is the 1st semester of the
//! academic year that starts in September, February - August the 2nd one.
//! The current term is the setting `current_term`; until a transition sets it, today decides.

use crate::{commands::settings, db::now_iso, error::AppResult};
use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Key {
    /// The year the academic year starts in: 2026 for 2026/27.
    pub year: i32,
    /// 1 or 2.
    pub half: u8,
}

impl Key {
    pub fn of_date(d: NaiveDate) -> Key {
        match d.month() {
            8..=12 => Key { year: d.year(), half: 1 },
            // January is the session of the 1st semester
            1 => Key { year: d.year() - 1, half: 1 },
            _ => Key { year: d.year() - 1, half: 2 },
        }
    }

    /// The term the earliest of `dates` (YYYY-MM-DD) falls in, or `fallback` without dates.
    pub fn of_dates<'a>(dates: impl IntoIterator<Item = &'a str>, fallback: NaiveDate) -> Key {
        let first = dates.into_iter().filter_map(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).min();
        Key::of_date(first.unwrap_or(fallback))
    }

    pub fn next(self) -> Key {
        match self.half {
            1 => Key { year: self.year, half: 2 },
            _ => Key { year: self.year + 1, half: 1 },
        }
    }

    pub fn previous(self) -> Key {
        match self.half {
            2 => Key { year: self.year, half: 1 },
            _ => Key { year: self.year - 1, half: 2 },
        }
    }

    /// «1 семестр 2026/27».
    pub fn label(self) -> String {
        format!("{} семестр {}/{:02}", self.half, self.year, (self.year + 1) % 100)
    }

    pub fn valid(self) -> bool {
        (2000..=2100).contains(&self.year) && (self.half == 1 || self.half == 2)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Term {
    pub id: Option<i64>,
    pub year: i32,
    pub half: u8,
    pub label: String,
}

impl Term {
    pub fn new(id: Option<i64>, k: Key) -> Term {
        Term { id, year: k.year, half: k.half, label: k.label() }
    }
    pub fn key(&self) -> Key {
        Key { year: self.year, half: self.half }
    }
}

const CURRENT: &str = "current_term";

/// The row of a term, made when it is first needed.
pub fn ensure(c: &Connection, k: Key) -> AppResult<i64> {
    if !k.valid() {
        return Err(crate::error::AppError::Invalid(format!("bad term {k:?}")));
    }
    c.execute(
        "INSERT OR IGNORE INTO terms (year, half, started_at) VALUES (?1, ?2, ?3)",
        rusqlite::params![k.year, k.half, now_iso()],
    )?;
    Ok(c.query_row("SELECT id FROM terms WHERE year = ?1 AND half = ?2", rusqlite::params![k.year, k.half], |r| r.get(0))?)
}

#[cfg(test)]
fn get(c: &Connection, id: i64) -> AppResult<Option<Term>> {
    Ok(c
        .query_row("SELECT id, year, half FROM terms WHERE id = ?1", [id], |r| {
            Ok(Term::new(Some(r.get(0)?), Key { year: r.get(1)?, half: r.get(2)? }))
        })
        .optional()?)
}

/// The current term: the one a transition set, else the one of `today`.
pub fn current(c: &Connection, today: NaiveDate) -> AppResult<Term> {
    let set: Option<Key> = settings::get(c, CURRENT)?;
    let k = set.filter(|k| k.valid()).unwrap_or_else(|| Key::of_date(today));
    let id = c
        .query_row("SELECT id FROM terms WHERE year = ?1 AND half = ?2", rusqlite::params![k.year, k.half], |r| r.get(0))
        .optional()?;
    Ok(Term::new(id, k))
}

pub fn set_current(c: &Connection, k: Key) -> AppResult<i64> {
    let id = ensure(c, k)?;
    settings::set(c, CURRENT, &Some(k))?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_conn;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }
    fn k(year: i32, half: u8) -> Key {
        Key { year, half }
    }

    #[test]
    fn the_term_of_a_date() {
        assert_eq!(Key::of_date(d("2026-09-01")), k(2026, 1));
        assert_eq!(Key::of_date(d("2026-12-31")), k(2026, 1));
        assert_eq!(Key::of_date(d("2027-01-20")), k(2026, 1)); // the winter session
        assert_eq!(Key::of_date(d("2027-02-02")), k(2026, 2));
        assert_eq!(Key::of_date(d("2027-06-30")), k(2026, 2));
        assert_eq!(Key::of_date(d("2027-08-25")), k(2027, 1));
        assert_eq!(k(2026, 1).label(), "1 семестр 2026/27");
        assert_eq!(k(2099, 2).label(), "2 семестр 2099/00");
        assert_eq!(k(2026, 1).next(), k(2026, 2));
        assert_eq!(k(2026, 2).next(), k(2027, 1));
        assert_eq!(k(2027, 1).previous(), k(2026, 2));
        assert_eq!(k(2026, 2).previous(), k(2026, 1));
    }

    #[test]
    fn the_term_of_a_schedule_is_its_first_date() {
        // the fixture: dated lessons from 2026-09-01 to 2027-01-12
        let raw = include_str!("../tests/fixtures/lessons_sample.json");
        let parsed = crate::schedule::parse::parse_lessons(raw).unwrap();
        let dates = parsed.iter().flat_map(|l| l.dates.iter().map(String::as_str));
        assert_eq!(Key::of_dates(dates, d("2027-03-01")), k(2026, 1));
        // no dates: today decides
        assert_eq!(Key::of_dates(["", "не дата"], d("2027-03-01")), k(2026, 2));
    }

    #[test]
    fn the_current_term_follows_today_until_a_transition_sets_it() {
        let c = test_conn();
        let now = current(&c, d("2026-10-10")).unwrap();
        assert_eq!((now.key(), now.id), (k(2026, 1), None));
        let id = set_current(&c, k(2026, 2)).unwrap();
        let now = current(&c, d("2026-10-10")).unwrap();
        assert_eq!((now.key(), now.id), (k(2026, 2), Some(id)));
        assert_eq!(ensure(&c, k(2026, 2)).unwrap(), id);
        assert_eq!(get(&c, id).unwrap().unwrap().label, "2 семестр 2026/27");
        assert!(ensure(&c, k(1999, 1)).is_err());
        assert!(ensure(&c, k(2026, 3)).is_err());
        // terms are never deleted; if one were, its subjects would simply be active again
        let s = crate::commands::subjects::create_db(&c, &crate::commands::subjects::sample("Матан")).unwrap().id;
        c.execute("UPDATE subjects SET archived_term = ?1 WHERE id = ?2", [id, s]).unwrap();
        c.execute("DELETE FROM terms WHERE id = ?1", [id]).unwrap();
        let left: Option<i64> = c.query_row("SELECT archived_term FROM subjects WHERE id = ?1", [s], |r| r.get(0)).unwrap();
        assert_eq!(left, None);
    }
}
