//! «Резервна копія» and «Відновити з копії». The dialogs are opened here: the page never sees paths.

use crate::{
    backup::{
        archive::{self, Info, Limits},
        swap::Outcome,
        DB_NAME, PENDING, SAFETY, STAGING,
    },
    commands::settings,
    db::{now_iso, Db},
    error::{AppError, AppResult},
};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Instant,
};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

pub struct BackupState {
    /// What the start-up swap did; told to the page once.
    outcome: Mutex<Outcome>,
    /// A checked copy waits in the staging folder.
    staged: Mutex<Option<String>>,
    busy: AtomicBool,
    restarted: bool,
}

impl BackupState {
    pub fn new(outcome: Outcome) -> Self {
        BackupState {
            outcome: Mutex::new(outcome),
            staged: Mutex::new(None),
            busy: AtomicBool::new(false),
            restarted: outcome != Outcome::Nothing,
        }
    }
    /// The app was restarted by a restore: the window is shown even after an autostart launch.
    pub fn restarted(&self) -> bool {
        self.restarted
    }
}

fn data_dir(app: &AppHandle) -> AppResult<PathBuf> {
    app.path().app_data_dir().map_err(|e| AppError::System(e.to_string()))
}

fn failed(what: &str, e: impl std::fmt::Display, message: &str) -> AppError {
    log::error!("{what}: {e}");
    AppError::Rejected(message.into())
}

/// One backup or restore at a time, off the main thread.
pub(crate) async fn exclusive<T: Send + 'static>(app: AppHandle, work: impl FnOnce(&AppHandle) -> AppResult<T> + Send + 'static) -> AppResult<T> {
    if app.state::<BackupState>().busy.swap(true, Ordering::SeqCst) {
        return Err(AppError::Rejected("Копіювання вже триває.".into()));
    }
    let worker = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || work(&worker)).await;
    app.state::<BackupState>().busy.store(false, Ordering::SeqCst);
    result.map_err(|e| AppError::System(e.to_string()))?
}

#[derive(Debug, Clone, Serialize)]
struct Progress {
    done: u64,
    total: u64,
}

/// Zips a consistent snapshot of the database and the materials into `dest`.
fn write_copy(app: &AppHandle, data: &Path, dest: &Path) -> AppResult<()> {
    let snapshot = data.join("snapshot.tmp");
    app.state::<Db>().with(|c| archive::snapshot(c, &snapshot))?;
    let mut sent = Instant::now();
    let result = archive::create(data, &snapshot, dest, &mut |done, total| {
        if done >= total || sent.elapsed().as_millis() >= 100 {
            sent = Instant::now();
            let _ = app.emit("backup-progress", Progress { done, total });
        }
    });
    let _ = std::fs::remove_file(&snapshot);
    result.map(drop)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupStatus {
    size: u64,
    last_backup_at: Option<String>,
}

#[tauri::command]
pub fn backup_status(app: AppHandle, db: State<Db>) -> AppResult<BackupStatus> {
    Ok(BackupStatus { size: archive::estimate(&data_dir(&app)?)?, last_backup_at: db.with(settings::last_backup_db)? })
}

/// Returns the chosen path, or None when the dialog was cancelled.
#[tauri::command]
pub async fn create_backup(app: AppHandle) -> AppResult<Option<String>> {
    exclusive(app, |app| {
        let today = chrono::Utc::now().with_timezone(&chrono_tz::Europe::Kyiv).format("%Y-%m-%d");
        let picked = app
            .dialog()
            .file()
            .set_title("Зберегти резервну копію")
            .set_file_name(format!("kpi-hub-backup-{today}.zip"))
            .add_filter("ZIP", &["zip"])
            .blocking_save_file();
        let Some(dest) = picked.and_then(|f| f.into_path().ok()) else { return Ok(None) };
        let data = data_dir(app)?;
        if dest.starts_with(&data) {
            return Err(AppError::Rejected("Оберіть місце поза папкою даних застосунку.".into()));
        }
        write_copy(app, &data, &dest)
            .map_err(|e| failed("backup", e, "Не вдалося зберегти копію. Перевірте, чи досить вільного місця."))?;
        app.state::<Db>().with(|c| settings::set_last_backup_db(c, &now_iso()))?;
        Ok(Some(dest.to_string_lossy().into_owned()))
    })
    .await
}

/// Asks for a zip, unpacks and checks it. Nothing changes until `apply_restore`.
#[tauri::command]
pub async fn pick_restore(app: AppHandle) -> AppResult<Option<Info>> {
    exclusive(app, |app| {
        *app.state::<BackupState>().staged.lock().map_err(|_| AppError::Lock)? = None;
        let picked = app.dialog().file().set_title("Відновити з копії").add_filter("ZIP", &["zip"]).blocking_pick_file();
        let Some(zip) = picked.and_then(|f| f.into_path().ok()) else { return Ok(None) };
        let info = archive::unpack(&zip, &data_dir(app)?.join(STAGING), Limits::default()).map_err(|e| match e {
            AppError::Rejected(_) => e,
            e => failed("restore", e, "Не вдалося прочитати копію. Перевірте файл і вільне місце."),
        })?;
        *app.state::<BackupState>().staged.lock().map_err(|_| AppError::Lock)? = Some(info.created_at.clone());
        Ok(Some(info))
    })
    .await
}

#[tauri::command]
pub fn cancel_restore(app: AppHandle, state: State<BackupState>) -> AppResult<()> {
    if state.staged.lock().map_err(|_| AppError::Lock)?.take().is_some() {
        let _ = std::fs::remove_dir_all(data_dir(&app)?.join(STAGING));
    }
    Ok(())
}

/// Saves the current data aside, queues the checked copy and restarts.
#[tauri::command]
pub async fn apply_restore(app: AppHandle) -> AppResult<()> {
    exclusive(app, |app| {
        let created_at = app.state::<BackupState>().staged.lock().map_err(|_| AppError::Lock)?.take();
        let Some(created_at) = created_at else { return Err(AppError::NotFound) };
        let data = data_dir(app)?;
        let prepare = || -> AppResult<()> {
            let safety = data.join(SAFETY);
            std::fs::create_dir_all(&safety)?;
            let now = chrono::Utc::now().with_timezone(&chrono_tz::Europe::Kyiv).format("%Y-%m-%d-%H%M%S");
            write_copy(app, &data, &safety.join(format!("{}-{now}.zip", archive::BEFORE_RESTORE)))?;
            archive::prune_safety(&safety)?;
            // the restored data was last copied when this archive was made
            let staged = rusqlite::Connection::open(data.join(STAGING).join(DB_NAME))?;
            settings::set_last_backup_db(&staged, &created_at)?;
            drop(staged);
            let pending = data.join(PENDING);
            let _ = std::fs::remove_dir_all(&pending);
            std::fs::rename(data.join(STAGING), &pending)?;
            Ok(())
        };
        prepare().map_err(|e| failed("apply restore", e, "Не вдалося підготувати відновлення. Ваші дані не змінено."))?;
        app.request_restart();
        Ok(())
    })
    .await
}

/// "restored" / "failed" once after a restart, otherwise None.
#[tauri::command]
pub fn take_restore_result(state: State<BackupState>) -> Option<&'static str> {
    let mut outcome = state.outcome.lock().ok()?;
    match std::mem::replace(&mut *outcome, Outcome::Nothing) {
        Outcome::Restored => Some("restored"),
        Outcome::Failed => Some("failed"),
        Outcome::Nothing | Outcome::Stuck => None,
    }
}
