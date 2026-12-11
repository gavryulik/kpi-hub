//! Background mode: closing the window hides it (the app keeps running in the tray so
//! deadline notifications keep working); autostart launches the app hidden.

use crate::{commands::settings, db::Db, error::{AppError, AppResult}};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager, Window, WindowEvent};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_notification::NotificationExt;

pub const MAIN_WINDOW: &str = "main";
const AUTOSTART_ARG: &str = "--autostart";

pub fn started_by_autostart() -> bool {
    std::env::args().any(|a| a == AUTOSTART_ARG)
}

pub fn autostart_arg() -> Vec<&'static str> {
    vec![AUTOSTART_ARG]
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN_WINDOW) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// The first appearance of the window; an autostart launch stays hidden.
pub fn show_on_start(app: &AppHandle) {
    static DONE: AtomicBool = AtomicBool::new(false);
    let restored = app.try_state::<crate::commands::backup::BackupState>().is_some_and(|s| s.restarted());
    if !DONE.swap(true, Ordering::SeqCst) && (restored || !started_by_autostart()) {
        show_main(app);
    }
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() != MAIN_WINDOW {
        return;
    }
    if let WindowEvent::CloseRequested { api, .. } = event {
        api.prevent_close();
        let _ = window.hide();
        announce_background_mode(window.app_handle());
    }
}

/// One-time hint so the user knows the app is still running and how to quit it.
fn announce_background_mode(app: &AppHandle) {
    let db = app.state::<Db>();
    let shown = db.with(|c| settings::flag_db(c, "background_notice_shown")).unwrap_or(true);
    if shown {
        return;
    }
    let res = app
        .notification()
        .builder()
        .title("КПІ Хаб працює у фоні")
        .body("Сповіщення про дедлайни приходитимуть. Вийти можна через іконку в треї (menu bar).")
        .show();
    match res {
        Ok(()) => {
            let _ = db.with(|c| settings::set_flag_db(c, "background_notice_shown"));
        }
        Err(e) => log::error!("background notice failed: {e}"),
    }
}

/// Enable autostart on the very first release run (not in dev, where the binary path is temporary).
pub fn init_autostart_default(app: &AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    let db = app.state::<Db>();
    if db.with(|c| settings::flag_db(c, "autostart_initialized")).unwrap_or(true) {
        return;
    }
    if let Err(e) = app.autolaunch().enable() {
        log::error!("autostart enable failed: {e}");
    }
    let _ = db.with(|c| settings::set_flag_db(c, "autostart_initialized"));
}

#[tauri::command]
pub fn get_autostart(app: AppHandle) -> AppResult<bool> {
    app.autolaunch().is_enabled().map_err(|e| AppError::System(e.to_string()))
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> AppResult<()> {
    let m = app.autolaunch();
    let res = if enabled { m.enable() } else { m.disable() };
    res.map_err(|e| AppError::System(e.to_string()))
}
