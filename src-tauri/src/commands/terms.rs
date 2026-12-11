use crate::{
    db::Db,
    error::AppResult,
    schedule::occurrences::kyiv_today,
    terms::{self, Term},
};
use tauri::State;

pub fn today() -> chrono::NaiveDate {
    kyiv_today(crate::clock::now())
}

#[tauri::command]
pub fn current_term(db: State<Db>) -> AppResult<Term> {
    db.with(|c| terms::current(c, today()))
}

/// Terms that have subjects in «Архів», the newest first.
#[tauri::command]
pub fn archive_terms(db: State<Db>) -> AppResult<Vec<Term>> {
    db.with(crate::archive::terms)
}

/// To «Архів» under `term` (the current one when not given); pairs go as a whole. Returns the ids moved.
#[tauri::command]
pub fn archive_subjects(db: State<Db>, ids: Vec<i64>, term: Option<terms::Key>) -> AppResult<Vec<i64>> {
    db.with(|c| {
        let k = match term {
            Some(k) => k,
            None => terms::current(c, today())?.key(),
        };
        crate::archive::archive(c, &ids, k)
    })
}

#[tauri::command]
pub fn restore_subject(db: State<Db>, id: i64) -> AppResult<Vec<i64>> {
    db.with(|c| crate::archive::restore(c, id))
}

/// The «Новий семестр» window: `auto` when it would open by itself (None: it should not).
#[tauri::command]
pub fn semester_proposal(db: State<Db>, auto: bool) -> AppResult<Option<crate::semester::Proposal>> {
    db.with(|c| crate::semester::proposal(c, auto, crate::clock::now()))
}

#[tauri::command]
pub fn start_semester(db: State<Db>, input: crate::semester::Start) -> AppResult<crate::semester::Started> {
    db.with(|c| crate::semester::start(c, &input))
}

#[tauri::command]
pub fn decline_semester(db: State<Db>) -> AppResult<()> {
    db.with(crate::semester::decline)
}
