use crate::{
    background,
    error::AppResult,
    notifier::{format_left, lesson_kind_short, subject_name},
    schedule::{self, Occurrence},
};
use chrono::{DateTime, Datelike, Duration, Utc};
use rusqlite::Connection;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Wry,
};

const APP_NAME: &str = "КПІ Хаб";
const WEEKDAYS: [&str; 7] = ["пн", "вт", "ср", "чт", "пт", "сб", "нд"];
const MAX_NAME: usize = 32;

/// Disabled first menu item that shows the current/next class.
struct StatusItem(MenuItem<Wry>);

fn short(s: &str) -> String {
    if s.chars().count() <= MAX_NAME {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(MAX_NAME - 1).collect::<String>().trim_end())
    }
}

fn label(c: &Connection, o: &Occurrence) -> AppResult<String> {
    let name = subject_name(c, o.lesson.subject_id)?.unwrap_or_else(|| o.lesson.name.clone());
    Ok(format!("{} ({})", short(&name), lesson_kind_short(&o.lesson.kind)))
}

/// "Зараз: АСД (лаб) — лишилось 40 хв" / "Наступна пара: АСД (лаб) о 12:20 — через 25 хв" /
/// "Наступна пара: АСД (лаб), завтра о 08:30" / "Розклад не завантажено".
pub fn status_line(c: &Connection, now: DateTime<Utc>) -> AppResult<String> {
    if schedule::store::lessons(c)?.is_empty() {
        return Ok("Розклад не завантажено".into());
    }
    let nn = schedule::store::now_next(c, now)?;
    if let Some(cur) = &nn.current {
        let end = DateTime::parse_from_rfc3339(&cur.ends_at).map(|d| d.with_timezone(&Utc)).unwrap_or(now);
        return Ok(format!("Зараз: {} - лишилось {}", label(c, cur)?, format_left((end - now).num_seconds())));
    }
    let Some(next) = &nn.next else { return Ok("Найближчим часом пар немає".into()) };
    let today = schedule::occurrences::kyiv_today(now);
    let date = schedule::weeks::parse_date(&next.date).unwrap_or(today);
    let start = DateTime::parse_from_rfc3339(&next.starts_at).map(|d| d.with_timezone(&Utc)).unwrap_or(now);
    let l = label(c, next)?;
    Ok(if date == today {
        format!("Наступна пара: {l} о {} - через {}", next.lesson.start, format_left((start - now).num_seconds()))
    } else if date == today + Duration::days(1) {
        format!("Наступна пара: {l}, завтра о {}", next.lesson.start)
    } else {
        let wd = WEEKDAYS[date.weekday().num_days_from_monday() as usize];
        format!("Наступна пара: {l}, {wd} {} о {}", date.format("%d.%m"), next.lesson.start)
    })
}

/// Updates the tray tooltip and the status menu item. Safe to call from any thread.
pub fn set_status(app: &AppHandle, line: &str) {
    if let Some(item) = app.try_state::<StatusItem>() {
        let _ = item.0.set_text(line);
    }
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_tooltip(Some(format!("{APP_NAME}\n{line}")));
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, "status", "Розклад не завантажено", false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Відкрити КПІ Хаб", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Вийти", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&status, &sep, &open, &quit])?;
    app.manage(StatusItem(status));

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip(APP_NAME)
        .menu(&menu)
        // macOS: click opens the menu; Windows: left click shows the window, right click the menu.
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => background::show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                background::show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{commands::subjects, db::test_conn};

    const FIXTURE: &str = include_str!("../tests/fixtures/lessons_sample.json");

    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn status_lines() {
        let c = test_conn();
        assert_eq!(status_line(&c, at("2026-12-07T08:00:00Z")).unwrap(), "Розклад не завантажено");

        let today = schedule::weeks::parse_date("2026-12-05").unwrap();
        schedule::store::save_schedule(&c, 990001, "ТС-01", FIXTURE, Some(2), today).unwrap();
        let mut sub = subjects::sample("Алгоритми та структури даних");
        sub.short_name = Some("АСД".into());
        let s = subjects::create_db(&c, &sub).unwrap();
        let asd = schedule::store::lessons(&c).unwrap().into_iter().find(|l| l.name.starts_with("Алгоритми")).unwrap();
        schedule::store::bind_discipline(&c, &asd.name, Some(s.id)).unwrap();

        // Mon 07.12 (week 1): АСД practice 12:20–13:55 Kyiv = 10:20–11:55Z
        assert_eq!(
            status_line(&c, at("2026-12-07T09:55:00Z")).unwrap(),
            "Наступна пара: АСД (прак) о 12:20 - через 25 хв"
        );
        assert_eq!(status_line(&c, at("2026-12-07T11:15:00Z")).unwrap(), "Зараз: АСД (прак) - лишилось 40 хв");
        // Sunday evening → Monday
        assert!(status_line(&c, at("2026-12-06T18:00:00Z")).unwrap().starts_with("Наступна пара: АСД (прак), завтра о 12:20"));
    }

    #[test]
    fn long_names_are_shortened() {
        let s = short("Алгоритми та структури даних. Частина 1. Основи алгоритмізації");
        assert!(s.chars().count() <= MAX_NAME && s.ends_with('…'));
        assert_eq!(short("Фізика"), "Фізика");
    }
}
