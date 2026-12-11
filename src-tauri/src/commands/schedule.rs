use crate::{
    db::Db,
    error::AppResult,
    schedule::{electives, exams, group_change, groups, ics, import, occurrences, store, DayPlan, KpiGroup, ManualLessonInput, NowNext, Occurrence, ScheduleView},
};
use tauri::{AppHandle, State};

const SEARCH_LIMIT: usize = 15;

#[tauri::command]
pub fn save_groups(db: State<Db>, groups: Vec<KpiGroup>) -> AppResult<usize> {
    db.with(|c| groups::save_all(c, &groups))
}
#[tauri::command]
pub fn groups_count(db: State<Db>) -> AppResult<i64> {
    db.with(groups::count)
}
#[tauri::command]
pub fn search_groups(db: State<Db>, query: String) -> AppResult<Vec<KpiGroup>> {
    db.with(|c| groups::search(c, &query, SEARCH_LIMIT))
}
#[tauri::command]
pub fn find_group(db: State<Db>, name: String) -> AppResult<Option<KpiGroup>> {
    db.with(|c| groups::find_exact(c, &name))
}

#[tauri::command]
pub fn save_schedule(
    app: AppHandle,
    db: State<Db>,
    group_id: i64,
    group_name: String,
    raw: String,
    current_week: Option<u8>,
    manual: bool,
) -> AppResult<ScheduleView> {
    let now = crate::clock::now();
    let view = db.with(|c| {
        let report = store::save_and_import(c, group_id, &group_name, &raw, current_week, occurrences::kyiv_today(now), manual)?;
        let mut view = store::view(c, now)?;
        view.import = report;
        Ok(view)
    })?;
    if let Ok(line) = db.with(|c| crate::tray::status_line(c, now)) {
        crate::tray::set_status(&app, &line);
    }
    Ok(view)
}
#[tauri::command]
pub fn get_schedule(db: State<Db>) -> AppResult<ScheduleView> {
    db.with(|c| store::view(c, crate::clock::now()))
}
#[tauri::command]
pub fn get_now_next(db: State<Db>) -> AppResult<NowNext> {
    db.with(|c| store::now_next(c, crate::clock::now()))
}
#[tauri::command]
pub fn get_day_plan(db: State<Db>) -> AppResult<DayPlan> {
    db.with(|c| store::day_plan(c, crate::clock::now()))
}
#[tauri::command]
pub fn get_occurrences(db: State<Db>, from: String, to: String) -> AppResult<Vec<Occurrence>> {
    db.with(|c| store::occurrences_between(c, &from, &to))
}
#[tauri::command]
pub fn set_current_week(db: State<Db>, week: u8) -> AppResult<()> {
    db.with(|c| store::set_current_week(c, week, occurrences::kyiv_today(crate::clock::now())))
}
#[tauri::command]
pub fn set_lesson_override(db: State<Db>, lesson_key: String, room: Option<String>, url: Option<String>) -> AppResult<()> {
    db.with(|c| store::set_override(c, &lesson_key, room.as_deref(), url.as_deref()))
}
#[tauri::command]
pub fn bind_discipline(db: State<Db>, discipline: String, subject_id: Option<i64>) -> AppResult<()> {
    db.with(|c| store::bind_discipline(c, &discipline, subject_id))
}
#[tauri::command]
pub fn create_manual_lessons(db: State<Db>, input: ManualLessonInput, weeks: Vec<u8>) -> AppResult<Vec<i64>> {
    db.with(|c| store::create_manual(c, &input, &weeks))
}
#[tauri::command]
pub fn update_manual_lesson(db: State<Db>, id: i64, input: ManualLessonInput) -> AppResult<()> {
    db.with(|c| store::update_manual(c, id, &input))
}
#[tauri::command]
pub fn delete_manual_lesson(db: State<Db>, id: i64) -> AppResult<()> {
    db.with(|c| store::delete_manual(c, id))
}

#[tauri::command]
pub fn import_subjects(db: State<Db>) -> AppResult<import::ImportReport> {
    db.with(|c| import::import_subjects(c, true))
}
#[tauri::command]
pub fn get_import_prefs(db: State<Db>) -> AppResult<import::ImportPrefs> {
    db.with(import::prefs)
}
#[tauri::command]
pub fn set_import_prefs(db: State<Db>, prefs: import::ImportPrefs) -> AppResult<()> {
    db.with(|c| import::set_prefs(c, &prefs))
}

// ---- Overlapping disciplines ----

#[tauri::command]
pub fn get_electives(db: State<Db>) -> AppResult<electives::Electives> {
    db.with(electives::view)
}
#[tauri::command]
pub fn decide_electives(db: State<Db>, shown: Vec<String>, hidden: Vec<String>) -> AppResult<Option<import::ImportReport>> {
    db.with(|c| electives::decide(c, &shown, &hidden))
}
#[tauri::command]
pub fn dismiss_electives(db: State<Db>) -> AppResult<()> {
    db.with(electives::dismiss)
}
#[tauri::command]
pub fn set_discipline_hidden(db: State<Db>, discipline: String, hidden: bool) -> AppResult<Option<import::ImportReport>> {
    db.with(|c| electives::set_hidden(c, &discipline, hidden))
}
#[tauri::command]
pub fn discipline_works(db: State<Db>, discipline: String) -> AppResult<i64> {
    db.with(|c| electives::works_count(c, &discipline))
}

// ---- Session schedule ----

/// Stores what the WebView got from the exams endpoint. Never fails because of the answer itself:
/// a bad answer becomes the «не вдалося завантажити» state.
#[tauri::command]
pub fn save_exams(db: State<Db>, fetch: exams::ExamsFetch) -> AppResult<exams::ExamsView> {
    db.with(|c| exams::save_fetch(c, &fetch, crate::clock::now()))
}
#[tauri::command]
pub fn get_exams(db: State<Db>) -> AppResult<exams::ExamsView> {
    db.with(|c| exams::view(c, crate::clock::now()))
}

/// «Експорт у календар»: builds the file first (so an empty range is said before any dialog),
/// then asks where to save it. Returns the number of events, or None when the dialog was cancelled.
#[tauri::command]
pub async fn export_calendar(app: AppHandle, options: ics::Options) -> AppResult<Option<usize>> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;
    tauri::async_runtime::spawn_blocking(move || {
        let built = app.state::<Db>().with(|c| ics::build(c, &options, crate::clock::now()))?;
        let picked = app
            .dialog()
            .file()
            .set_title("Експорт у календар")
            .set_file_name(ics::FILE_NAME)
            .add_filter("iCalendar", &["ics"])
            .blocking_save_file();
        let Some(path) = picked.and_then(|f| f.into_path().ok()) else { return Ok(None) };
        std::fs::write(&path, built.text).map_err(|e| {
            log::error!("calendar export: {e}");
            crate::error::AppError::Rejected("Не вдалося зберегти файл. Оберіть іншу папку.".into())
        })?;
        Ok(Some(built.events))
    })
    .await
    .map_err(|e| crate::error::AppError::System(e.to_string()))?
}

/// What changing to the group with this schedule would delete (for the confirmation).
#[tauri::command]
pub fn group_change_preview(db: State<Db>, raw: String) -> AppResult<group_change::Preview> {
    db.with(|c| group_change::preview(c, &raw))
}

/// Changes the group: a backup first when old subjects are to be deleted, then one transaction;
/// the material folders of the deleted subjects go after the commit.
#[tauri::command]
pub async fn change_group(app: AppHandle, change: group_change::Change) -> AppResult<ScheduleView> {
    use crate::backup::archive;
    use tauri::Manager;
    crate::commands::backup::exclusive(app, move |app| {
        let data = app.path().app_data_dir().map_err(|e| crate::error::AppError::System(e.to_string()))?;
        let now = crate::clock::now();
        let db = app.state::<Db>();
        let applied = db.with(|c| {
            group_change::change(c, &change, occurrences::kyiv_today(now), |c| {
                archive::safety_copy(c, &data, archive::BEFORE_GROUP_CHANGE).map(drop)
            })
        })?;
        if !applied.removed.is_empty() {
            match super::materials::root(app) {
                Ok(root) => {
                    for id in &applied.removed {
                        if let Err(e) = crate::materials::storage::remove_subject_dir(&root, *id) {
                            log::error!("could not remove the materials folder of subject {id}: {e}");
                        }
                    }
                }
                Err(e) => log::error!("materials root unavailable: {e}"),
            }
        }
        let mut view = db.with(|c| store::view(c, now))?;
        view.import = applied.import;
        if let Ok(line) = db.with(|c| crate::tray::status_line(c, now)) {
            crate::tray::set_status(app, &line);
        }
        Ok(view)
    })
    .await
}

/// The simulation stand (debug builds only): the file of `KPIHUB_FAKE_SCHEDULE` stands in for the
/// KPI API (`{groups, currentWeek, lessons, exams}`, see `docs/semesters.md`). `None` - the real
/// API; a release build always says `None`, the reading is not even compiled there.
#[tauri::command]
pub fn simulation_data() -> AppResult<Option<String>> {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("KPIHUB_FAKE_SCHEDULE") {
        return std::fs::read_to_string(&path).map(Some).map_err(|e| {
            log::error!("KPIHUB_FAKE_SCHEDULE {path:?}: {e}");
            crate::error::AppError::Rejected(format!("Не вдалося прочитати файл симуляції: {e}"))
        });
    }
    Ok(None)
}
