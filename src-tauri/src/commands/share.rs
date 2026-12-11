//! «Поділитися РСО» / «Імпортувати РСО». The file dialogs are opened here: no paths in the page.

use crate::{
    db::Db,
    error::{AppError, AppResult},
    grading::{
        share::{
            self,
            bundle::{self, Candidate, Choice},
            Exported, Preview, Target, MAX_INPUT_BYTES,
        },
        store::{Affected, OrphanAction},
    },
    materials::names,
};
use serde::Serialize;
use std::io::Read;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub fn share_export(db: State<Db>, subject_id: i64) -> AppResult<Exported> {
    db.with(|c| share::export(c, subject_id))
}

async fn off_main<T: Send + 'static>(work: impl FnOnce() -> AppResult<T> + Send + 'static) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| AppError::System(e.to_string()))?
}

/// Returns false when the dialog was cancelled.
#[tauri::command]
pub async fn share_save_file(app: AppHandle, subject_id: i64) -> AppResult<bool> {
    off_main(move || {
        let out = app.state::<Db>().with(|c| share::export(c, subject_id))?;
        let name = names::sanitize_file_name(&format!("{}.kpirso.json", out.title));
        let picked = app.dialog().file().set_title("Зберегти РСО").set_file_name(name).add_filter("JSON", &["json"]).blocking_save_file();
        let Some(path) = picked.and_then(|f| f.into_path().ok()) else { return Ok(false) };
        std::fs::write(path, out.json)?;
        Ok(true)
    })
    .await
}

#[derive(Debug, Serialize)]
pub struct PickedRso {
    text: String,
    preview: Preview,
}

#[tauri::command]
pub async fn share_pick_file(app: AppHandle) -> AppResult<Option<PickedRso>> {
    off_main(move || {
        let picked = app.dialog().file().set_title("Імпортувати РСО").add_filter("JSON", &["json"]).blocking_pick_file();
        let Some(path) = picked.and_then(|f| f.into_path().ok()) else { return Ok(None) };
        let mut bytes = vec![];
        std::fs::File::open(path)?.take(MAX_INPUT_BYTES as u64 + 1).read_to_end(&mut bytes)?;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let preview = share::parse(&text);
        Ok(Some(PickedRso { text, preview }))
    })
    .await
}

#[tauri::command]
pub fn share_parse(text: String) -> Preview {
    share::parse(&text)
}

#[tauri::command]
pub fn share_changes(db: State<Db>, text: String, target: Target) -> AppResult<Vec<Affected>> {
    db.with(|c| share::changes(c, &text, target))
}

/// Returns how many works were made.
#[tauri::command]
pub fn share_apply(db: State<Db>, text: String, target: Target, orphans: Option<OrphanAction>) -> AppResult<usize> {
    db.with(|c| share::apply(c, &text, target, orphans))
}

// ---------------------------------------------------------------- several subjects

#[tauri::command]
pub fn share_candidates(db: State<Db>) -> AppResult<Vec<Candidate>> {
    db.with(bundle::candidates)
}

#[tauri::command]
pub fn share_export_many(db: State<Db>, subject_ids: Vec<i64>) -> AppResult<Exported> {
    db.with(|c| bundle::export_many(c, &subject_ids))
}

/// `file_name` comes from the page («РСО ХХ-61 (5 предметів)»); it is cleaned here. False when the
/// dialog was cancelled.
#[tauri::command]
pub async fn share_save_many_file(app: AppHandle, subject_ids: Vec<i64>, file_name: String) -> AppResult<bool> {
    off_main(move || {
        let out = app.state::<Db>().with(|c| bundle::export_many(c, &subject_ids))?;
        let name = names::sanitize_file_name(&format!("{}.kpirso.json", file_name.trim()));
        let picked = app.dialog().file().set_title("Зберегти РСО").set_file_name(name).add_filter("JSON", &["json"]).blocking_save_file();
        let Some(path) = picked.and_then(|f| f.into_path().ok()) else { return Ok(false) };
        std::fs::write(path, out.json)?;
        Ok(true)
    })
    .await
}

#[tauri::command]
pub fn share_bundle_matches(db: State<Db>, text: String) -> AppResult<Vec<Option<i64>>> {
    db.with(|c| bundle::matches(c, &text))
}

#[tauri::command]
pub fn share_bundle_changes(db: State<Db>, text: String, choices: Vec<Choice>) -> AppResult<Vec<Affected>> {
    db.with(|c| bundle::changes(c, &text, &choices))
}

/// Returns how many works were made.
#[tauri::command]
pub fn share_bundle_apply(db: State<Db>, text: String, choices: Vec<Choice>, orphans: Option<OrphanAction>) -> AppResult<usize> {
    db.with(|c| bundle::apply(c, &text, &choices, orphans))
}
