//! Native side of the theme: title bar, scrollbars and `prefers-color-scheme` of the window.

use crate::background::MAIN_WINDOW;
use tauri::{window::Color, AppHandle, Manager, Theme};

/// `--background` of src/index.css: what the window shows until the page paints.
const LIGHT_BG: Color = Color(0xf6, 0xf6, 0xf8, 0xff);
const DARK_BG: Color = Color(0x0e, 0x0e, 0x10, 0xff);

pub fn apply(app: &AppHandle, pref: &str) {
    let forced = match pref {
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        _ => None, // follow the system, live
    };
    app.set_theme(forced);
    if let Some(w) = app.get_webview_window(MAIN_WINDOW) {
        let dark = forced.or_else(|| w.theme().ok()) == Some(Theme::Dark);
        if let Err(e) = w.set_background_color(Some(if dark { DARK_BG } else { LIGHT_BG })) {
            log::warn!("window background: {e}");
        }
    }
}
