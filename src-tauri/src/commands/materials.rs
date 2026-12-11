use crate::{
    db::Db,
    error::{AppError, AppResult},
    materials::{
        batch::{self, AddReport},
        links, materials_root, names, storage, store, Category, Kind, Material, Summary, MAX_FILE_BYTES,
    },
};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// `<app data>/materials`
pub fn root(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app.path().app_data_dir().map_err(|e| AppError::System(e.to_string()))?;
    Ok(materials_root(&dir))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialsList {
    pub items: Vec<Material>,
    pub summary: Summary,
}

#[tauri::command]
pub fn list_materials(app: AppHandle, db: State<Db>, subject_id: i64) -> AppResult<MaterialsList> {
    let root = root(&app)?;
    db.with(|c| Ok(MaterialsList { items: store::list(c, &root, subject_id)?, summary: store::summary(c, subject_id)? }))
}

/// How many materials a subject has — shown when the subject is about to be deleted.
#[tauri::command]
pub fn materials_summary(db: State<Db>, subject_id: i64) -> AppResult<Summary> {
    db.with(|c| store::summary(c, subject_id))
}

/// Opens the system file dialog (several files may be chosen) and copies the chosen files into the
/// app's data folder. Everything happens in Rust: the webview never sees a path or file contents.
#[tauri::command]
pub async fn pick_and_add_materials(app: AppHandle, subject_id: i64, category: Category) -> AppResult<AddReport> {
    let root = root(&app)?;
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> AppResult<AddReport> {
        let picked = worker.dialog().file().set_title("Додати матеріали").blocking_pick_files();
        let Some(files) = picked else {
            return Ok(AddReport { cancelled: true, ..Default::default() });
        };
        let paths: Vec<PathBuf> = files.into_iter().filter_map(|f| f.into_path().ok()).collect();
        let db = worker.state::<Db>();
        batch::add_files(&db, &root, subject_id, category, &paths, MAX_FILE_BYTES)
    })
    .await
    .map_err(|e| AppError::System(e.to_string()))?
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkResult {
    /// The same address is already in the subject: nothing was added and `material` is the existing one.
    pub duplicate: bool,
    pub material: Material,
}

#[tauri::command]
pub fn add_link(app: AppHandle, db: State<Db>, subject_id: i64, title: String, category: Category, url: String) -> AppResult<LinkResult> {
    let root = root(&app)?;
    let added = db.with(|c| store::add_link(c, &root, subject_id, &title, category, &url))?;
    Ok(LinkResult { duplicate: added.is_duplicate(), material: added.material().clone() })
}

#[tauri::command]
pub fn rename_material(app: AppHandle, db: State<Db>, id: i64, title: String) -> AppResult<Material> {
    let root = root(&app)?;
    db.with(|c| store::rename(c, &root, id, &title))
}

#[tauri::command]
pub fn set_material_category(app: AppHandle, db: State<Db>, id: i64, category: Category) -> AppResult<Material> {
    let root = root(&app)?;
    db.with(|c| store::set_category(c, &root, id, category))
}

/// Deletes the material and, for a file, its copy.
#[tauri::command]
pub fn delete_material(app: AppHandle, db: State<Db>, id: i64) -> AppResult<()> {
    let root = root(&app)?;
    db.with(|c| store::delete(c, &root, id))
}

fn open_failed(what: &str, e: impl std::fmt::Display) -> AppError {
    log::error!("{what} failed: {e}");
    AppError::Rejected("Не вдалося відкрити. Перевірте, чи є на комп'ютері програма для цього типу файлів.".into())
}

/// Opens a file in the default program, or a link in the browser. Only files that are stored
/// inside the materials folder are ever opened (the path is rebuilt from the database, never taken
/// from the page), and only http(s) links.
#[tauri::command]
pub fn open_material(app: AppHandle, db: State<Db>, id: i64) -> AppResult<()> {
    let root = root(&app)?;
    let m = db.with(|c| store::get(c, &root, id))?;
    match (m.kind, m.stored_name.as_deref(), m.url.as_deref()) {
        (Kind::File, Some(name), _) => {
            if names::blocked_extension(name).is_some() {
                return Err(AppError::Rejected("Виконувані файли не відкриваються.".into()));
            }
            let path = storage::safe_file_path(&root, m.subject_id, name)?;
            app.opener().open_path(path.to_string_lossy().to_string(), None::<&str>).map_err(|e| open_failed("open_path", e))
        }
        (Kind::Link, _, Some(url)) => {
            let url = links::validate_url(url)?;
            app.opener().open_url(url, None::<&str>).map_err(|e| open_failed("open_url", e))
        }
        _ => Err(AppError::NotFound),
    }
}

/// Shows the stored file in Finder / Explorer.
#[tauri::command]
pub fn reveal_material(app: AppHandle, db: State<Db>, id: i64) -> AppResult<()> {
    let root = root(&app)?;
    let m = db.with(|c| store::get(c, &root, id))?;
    let Some(name) = m.stored_name.as_deref().filter(|_| m.kind == Kind::File) else {
        return Err(AppError::Rejected("У посилання немає файла.".into()));
    };
    let path = storage::safe_file_path(&root, m.subject_id, name)?;
    app.opener().reveal_item_in_dir(&path).map_err(|e| open_failed("reveal_item_in_dir", e))
}

/// The app data folder (database + materials), shown in Settings.
#[tauri::command]
pub fn get_data_dir(app: AppHandle) -> AppResult<String> {
    let dir = app.path().app_data_dir().map_err(|e| AppError::System(e.to_string()))?;
    Ok(dir.to_string_lossy().into_owned())
}

/// Opens the app data folder in Finder / Explorer. The path is never taken from the page.
#[tauri::command]
pub fn reveal_data_dir(app: AppHandle) -> AppResult<()> {
    let dir = app.path().app_data_dir().map_err(|e| AppError::System(e.to_string()))?;
    std::fs::create_dir_all(&dir)?;
    // BUG-14: the folder is named after the identifier, `ua.kpihub.app`, and macOS takes a folder
    // ending in `.app` for an application: `open` tries to launch it and fails. Revealing the
    // database inside it opens the folder itself in Finder, with the file selected.
    #[cfg(target_os = "macos")]
    {
        let db = dir.join(crate::backup::DB_NAME);
        if db.exists() {
            return app.opener().reveal_item_in_dir(&db).map_err(|e| open_failed("reveal_item_in_dir(data dir)", e));
        }
    }
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| open_failed("open_path(data dir)", e))
}
