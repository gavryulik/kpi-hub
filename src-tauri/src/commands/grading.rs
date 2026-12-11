use crate::{
    db::Db,
    error::AppResult,
    grading::{autocreate, bulk, calc::Summary, group, default_scale, store, syllabus, validate, validate::Problems, GradeBand, Grading},
    prompts,
};
use tauri::State;

#[tauri::command]
pub fn get_grading(db: State<Db>, subject_id: i64) -> AppResult<Option<Grading>> {
    db.with(|c| store::load(c, subject_id))
}

/// Saves the rules; returns warnings (errors are returned as a rejected call with the explanation).
/// `orphans` says what to do with the works of removed or shrunk items (see `grading_changes`);
/// `replace` is for swapping the whole РСО (syllabus import).
#[tauri::command]
pub fn save_grading(
    db: State<Db>,
    subject_id: i64,
    grading: Grading,
    orphans: Option<store::OrphanAction>,
    replace: Option<bool>,
) -> AppResult<Problems> {
    let opts = store::SaveOptions { orphans, replace: replace.unwrap_or(false), create_works: true };
    db.with(|c| store::save_with(c, subject_id, &grading, opts))
}

/// Works that saving these rules would leave without an item (removed items, lowered counts).
#[tauri::command]
pub fn grading_changes(db: State<Db>, subject_id: i64, grading: Grading) -> AppResult<Vec<store::Affected>> {
    db.with(|c| store::changes(c, subject_id, &grading))
}

#[tauri::command]
pub fn clear_grading(db: State<Db>, subject_id: i64, orphans: Option<store::OrphanAction>) -> AppResult<()> {
    db.with(|c| store::clear(c, subject_id, orphans))
}

/// «ПР 1–5»: the works and their РСО items in one transaction.
#[tauri::command]
pub fn create_works_bulk(db: State<Db>, input: bulk::BulkWorks) -> AppResult<usize> {
    db.with(|c| bulk::create_works(c, &input))
}

#[tauri::command]
pub fn set_assignment_points(db: State<Db>, id: i64, points: f64) -> AppResult<()> {
    db.with(|c| store::set_points(c, id, points))
}

/// How many works «Створити відсутні роботи» would make.
#[tauri::command]
pub fn missing_works(db: State<Db>, subject_id: i64) -> AppResult<usize> {
    db.with(|c| autocreate::missing(c, subject_id))
}

#[tauri::command]
pub fn create_missing_works(db: State<Db>, subject_id: i64) -> AppResult<usize> {
    db.with(|c| autocreate::create_missing(c, subject_id))
}

/// Live validation for the editor, without saving.
#[tauri::command]
pub fn check_grading(db: State<Db>, grading: Grading, subject_id: Option<i64>) -> AppResult<Problems> {
    db.with(|c| {
        let merged = match subject_id {
            Some(id) => group::of_subject(c, id)?.and_then(|m| m.part_of(id).map(|i| (m, i))),
            None => None,
        };
        Ok(match merged {
            Some((m, i)) => validate::check_with(&m.rules().grading(grading.items), m.input.parts[i].max_points),
            None => validate::check(&grading),
        })
    })
}

/// Which item a work without an explicit link would count for.
#[tauri::command]
pub fn match_rso_item(db: State<Db>, subject_id: i64, kind: String, number: Option<i64>, assignment_id: Option<i64>) -> AppResult<Option<store::Match>> {
    db.with(|c| store::preview_item(c, subject_id, &kind, number, assignment_id))
}

/// The combined grading the subject belongs to, if any.
#[tauri::command]
pub fn get_grading_group(db: State<Db>, subject_id: i64) -> AppResult<Option<group::Group>> {
    db.with(|c| group::of_subject(c, subject_id))
}

/// «Об'єднати з іншим предметом», or new settings of an existing pair.
#[tauri::command]
pub fn save_grading_group(db: State<Db>, input: group::GroupInput) -> AppResult<()> {
    db.with(|c| group::save(c, &input))
}

/// «Роз'єднати».
#[tauri::command]
pub fn dissolve_grading_group(db: State<Db>, subject_id: i64) -> AppResult<()> {
    db.with(|c| group::dissolve(c, subject_id))
}

#[tauri::command]
pub fn default_grading_scale() -> Vec<GradeBand> {
    default_scale()
}

#[tauri::command]
pub fn get_grading_summary(db: State<Db>, subject_id: i64) -> AppResult<Option<Summary>> {
    db.with(|c| store::summary(c, subject_id))
}

#[tauri::command]
pub fn list_subject_stats(db: State<Db>) -> AppResult<Vec<store::SubjectStats>> {
    db.with(store::stats)
}

/// Reads an AI reply to the syllabus prompt; never fails — problems come back as readable errors.
#[tauri::command]
pub fn parse_syllabus_response(raw: String) -> syllabus::SyllabusParse {
    syllabus::parse_response(&raw)
}

#[tauri::command]
pub fn build_syllabus_prompt(db: State<Db>, text: String) -> AppResult<prompts::BuiltPrompt> {
    db.with(|c| prompts::build_syllabus_prompt(c, &text))
}

#[tauri::command]
pub fn get_prompt_template(db: State<Db>, name: String) -> AppResult<String> {
    db.with(|c| prompts::template(c, &name))
}

#[tauri::command]
pub fn set_prompt_template(db: State<Db>, name: String, text: String) -> AppResult<()> {
    db.with(|c| prompts::set_template(c, &name, &text))
}

#[tauri::command]
pub fn reset_prompt_template(db: State<Db>, name: String) -> AppResult<()> {
    db.with(|c| prompts::reset_template(c, &name))
}
