use crate::{db::Db, error::{AppError, AppResult}, models::{NotificationSettings, Profile}};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};
use tauri::State;

const THEME_KEY: &str = "theme";

pub(crate) fn get<T: DeserializeOwned + Default>(c: &Connection, key: &str) -> AppResult<T> {
    let raw: Option<String> =
        c.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?;
    Ok(match raw {
        Some(s) => serde_json::from_str(&s)?,
        None => T::default(),
    })
}

pub(crate) fn set<T: Serialize>(c: &Connection, key: &str, value: &T) -> AppResult<()> {
    c.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, serde_json::to_string(value)?],
    )?;
    Ok(())
}

/// One-off boolean flags (e.g. "background notice already shown").
pub fn flag_db(c: &Connection, key: &str) -> AppResult<bool> {
    get(c, key)
}
pub fn set_flag_db(c: &Connection, key: &str) -> AppResult<()> {
    set(c, key, &true)
}

/// When the last «Резервна копія» was made (UTC ISO).
pub fn last_backup_db(c: &Connection) -> AppResult<Option<String>> {
    get(c, "last_backup_at")
}
pub fn set_last_backup_db(c: &Connection, at: &str) -> AppResult<()> {
    set(c, "last_backup_at", &at)
}

pub fn get_profile_db(c: &Connection) -> AppResult<Profile> {
    get(c, "profile")
}
pub fn set_profile_db(c: &Connection, p: &Profile) -> AppResult<()> {
    set(c, "profile", p)
}
pub fn get_notification_settings_db(c: &Connection) -> AppResult<NotificationSettings> {
    get(c, "notifications")
}
pub fn set_notification_settings_db(c: &Connection, s: &NotificationSettings) -> AppResult<()> {
    let mut s = s.clone();
    s.offsets_min.retain(|m| *m > 0);
    s.offsets_min.sort_unstable_by(|a, b| b.cmp(a));
    s.offsets_min.dedup();
    s.lesson_offset_min = s.lesson_offset_min.clamp(1, 120);
    set(c, "notifications", &s)
}

#[tauri::command]
pub fn get_profile(db: State<Db>) -> AppResult<Profile> {
    db.with(get_profile_db)
}
#[tauri::command]
pub fn set_profile(db: State<Db>, profile: Profile) -> AppResult<()> {
    db.with(|c| set_profile_db(c, &profile))
}
#[tauri::command]
pub fn get_notification_settings(db: State<Db>) -> AppResult<NotificationSettings> {
    db.with(get_notification_settings_db)
}
#[tauri::command]
pub fn set_notification_settings(db: State<Db>, settings: NotificationSettings) -> AppResult<()> {
    db.with(|c| set_notification_settings_db(c, &settings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_conn;

    #[test]
    fn profile_defaults_then_roundtrip() {
        let c = test_conn();
        assert_eq!(get_profile_db(&c).unwrap(), Profile::default());
        let p = Profile { full_name: "Тест Тестович".into(), group: "ТС-01".into(), ..Default::default() };
        set_profile_db(&c, &p).unwrap();
        assert_eq!(get_profile_db(&c).unwrap(), p);
    }

    #[test]
    fn legacy_profile_with_removed_fields_still_loads() {
        let c = test_conn();
        c.execute(
            "INSERT INTO settings (key, value) VALUES ('profile', ?1)",
            [r#"{"fullName":"А Б","group":"ТС-01","faculty":"ФІОТ","department":"x","course":2}"#],
        )
        .unwrap();
        let p = get_profile_db(&c).unwrap();
        assert_eq!((p.full_name.as_str(), p.group.as_str()), ("А Б", "ТС-01"));
        // the old course is ignored on read and not written back on save
        set_profile_db(&c, &p).unwrap();
        let raw: String = c.query_row("SELECT value FROM settings WHERE key = 'profile'", [], |r| r.get(0)).unwrap();
        assert!(!raw.contains("course"), "{raw}");
    }

    #[test]
    fn flags_default_false_then_set() {
        let c = test_conn();
        assert!(!flag_db(&c, "x").unwrap());
        set_flag_db(&c, "x").unwrap();
        assert!(flag_db(&c, "x").unwrap());
    }

    #[test]
    fn notification_offsets_are_normalized() {
        let c = test_conn();
        assert_eq!(get_notification_settings_db(&c).unwrap().offsets_min, vec![1440, 180]);
        set_notification_settings_db(&c, &NotificationSettings { enabled: true, offsets_min: vec![60, -5, 180, 60, 0], ..Default::default() }).unwrap();
        assert_eq!(get_notification_settings_db(&c).unwrap().offsets_min, vec![180, 60]);
    }
}

// ---- Guided tour ----

const TOUR_PAGES: [&str; 6] = ["today", "schedule", "rating", "subject", "settings", "tasks"];

/// Where the user is in the interactive tour (`settings` key `tour`).
/// `main`: `None` = never offered (an existing user after an update: nothing starts by itself),
/// `"pending"` = to be shown (set after onboarding or by «Показати підказки знову»), `"done"` = finished or skipped.
/// `pages`: the mini-tour of a page has been shown (`today`, `schedule`, `rating`, `subject`, `settings`, `tasks`).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TourState {
    pub main: Option<String>,
    pub pages: std::collections::BTreeMap<String, bool>,
    /// Old format (the subject mini-tour flag); folded into `pages` on read and never written again.
    #[serde(skip_serializing)]
    pub subject: bool,
}

pub fn get_tour_db(c: &Connection) -> AppResult<TourState> {
    let mut s: TourState = get(c, "tour")?;
    if std::mem::take(&mut s.subject) {
        s.pages.insert("subject".into(), true);
    }
    // flags of pages that no longer exist would make the next save fail
    s.pages.retain(|page, _| TOUR_PAGES.contains(&page.as_str()));
    Ok(s)
}
pub fn set_tour_db(c: &Connection, s: &TourState) -> AppResult<()> {
    let bad_main = !matches!(s.main.as_deref(), None | Some("pending") | Some("done"));
    if bad_main || s.pages.keys().any(|k| !TOUR_PAGES.contains(&k.as_str())) {
        return Err(crate::error::AppError::Invalid("bad tour state".into()));
    }
    set(c, "tour", s)
}

#[tauri::command]
pub fn get_tour_state(db: State<Db>) -> AppResult<TourState> {
    db.with(get_tour_db)
}
#[tauri::command]
pub fn set_tour_state(db: State<Db>, state: TourState) -> AppResult<()> {
    db.with(|c| set_tour_db(c, &state))
}

#[cfg(test)]
mod tour_tests {
    use super::*;
    use crate::db::test_conn;

    fn state(main: Option<&str>, pages: &[(&str, bool)]) -> TourState {
        TourState { main: main.map(String::from), pages: pages.iter().map(|(k, v)| (k.to_string(), *v)).collect(), subject: false }
    }

    #[test]
    fn tour_state_defaults_to_never_offered_and_roundtrips() {
        let c = test_conn();
        assert_eq!(get_tour_db(&c).unwrap(), TourState::default());
        let s = state(Some("done"), &[("today", true), ("subject", false), ("settings", true), ("tasks", true)]);
        set_tour_db(&c, &s).unwrap();
        assert_eq!(get_tour_db(&c).unwrap(), s);
        assert!(set_tour_db(&c, &state(Some("x"), &[])).is_err());
        assert!(set_tour_db(&c, &state(None, &[("nowhere", true)])).is_err());
    }

    #[test]
    fn flags_of_removed_pages_are_dropped_so_the_state_can_still_be_saved() {
        let c = test_conn();
        set(&c, "tour", &serde_json::json!({ "main": "done", "pages": { "deadlines": true, "works": true, "rating": true } }))
            .unwrap();
        let s = get_tour_db(&c).unwrap();
        assert_eq!(s, state(Some("done"), &[("rating", true)]));
        set_tour_db(&c, &s).unwrap();
    }

    #[test]
    fn the_old_subject_flag_moves_into_pages() {
        let c = test_conn();
        set(&c, "tour", &serde_json::json!({ "main": "done", "subject": true })).unwrap();
        assert_eq!(get_tour_db(&c).unwrap(), state(Some("done"), &[("subject", true)]));
        set(&c, "tour", &serde_json::json!({ "main": "pending", "subject": false })).unwrap();
        assert_eq!(get_tour_db(&c).unwrap(), state(Some("pending"), &[]));
    }
}

/// «light» / «dark» / «system» (the default).
pub fn get_theme_db(c: &Connection) -> AppResult<String> {
    let saved: String = get(c, THEME_KEY)?;
    Ok(if saved.is_empty() { "system".into() } else { saved })
}

pub fn set_theme_db(c: &Connection, pref: &str) -> AppResult<()> {
    if !["light", "dark", "system"].contains(&pref) {
        return Err(AppError::Invalid(format!("unknown theme {pref}")));
    }
    set(c, THEME_KEY, &pref.to_string())
}

#[tauri::command]
pub fn get_theme(db: State<Db>) -> AppResult<String> {
    db.with(get_theme_db)
}

#[tauri::command]
pub fn set_theme(app: tauri::AppHandle, db: State<Db>, pref: String) -> AppResult<()> {
    db.with(|c| set_theme_db(c, &pref))?;
    crate::theme::apply(&app, &pref);
    Ok(())
}

#[cfg(test)]
mod theme_tests {
    use super::*;
    use crate::db::test_conn;

    #[test]
    fn defaults_to_system_and_keeps_the_choice() {
        let c = test_conn();
        assert_eq!(get_theme_db(&c).unwrap(), "system");
        set_theme_db(&c, "dark").unwrap();
        assert_eq!(get_theme_db(&c).unwrap(), "dark");
        assert!(set_theme_db(&c, "sepia").is_err());
        assert_eq!(get_theme_db(&c).unwrap(), "dark");
    }
}
