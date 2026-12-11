pub mod migrations;

use crate::error::{AppError, AppResult};
use rusqlite::Connection;
use std::{path::Path, sync::Mutex};

pub struct Db(pub Mutex<Connection>);

impl Db {
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
        let guard = self.0.lock().map_err(|_| AppError::Lock)?;
        f(&guard)
    }
}

pub fn init(conn: &Connection) -> AppResult<()> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrations::run(conn)
}

pub fn open(path: &Path) -> AppResult<Connection> {
    let conn = Connection::open(path)?;
    init(&conn)?;
    Ok(conn)
}

/// All or nothing, also when the caller is already inside such a block (a SAVEPOINT nests).
pub fn atomically<T>(c: &Connection, f: impl FnOnce() -> AppResult<T>) -> AppResult<T> {
    c.execute_batch("SAVEPOINT step")?;
    let result = f().and_then(|value| {
        c.execute_batch("RELEASE step")?;
        Ok(value)
    });
    if result.is_err() {
        c.execute_batch("ROLLBACK TO step; RELEASE step")?;
    }
    result
}

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

#[cfg(test)]
pub fn test_conn() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    init(&conn).unwrap();
    conn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_apply_and_are_idempotent() {
        let conn = test_conn();
        migrations::run(&conn).unwrap();
        let v: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
        assert_eq!(v, 19);
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM sqlite_master WHERE name='subjects'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn exams_migration_keeps_real_rows_and_drops_leftover_demo_rows() {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        for sql in [
            include_str!("../../migrations/0001_init.sql"),
            include_str!("../../migrations/0002_schedule.sql"),
            include_str!("../../migrations/0003_auto_subjects.sql"),
            include_str!("../../migrations/0004_grading.sql"),
            include_str!("../../migrations/0005_rso_detached.sql"),
            include_str!("../../migrations/0006_materials.sql"),
            include_str!("../../migrations/0007_material_hash.sql"),
            include_str!("../../migrations/0008_exams.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 8).unwrap();
        for (src, key) in [("kpi", "a"), ("demo", "demo-0")] {
            conn.execute(
                "INSERT INTO exams (source, ext_key, discipline, first_seen_at, updated_at) VALUES (?1, ?2, 'Фізика', 'x', 'x')",
                [src, key],
            )
            .unwrap();
        }
        migrations::run(&conn).unwrap();
        let rows: Vec<String> = conn
            .prepare("SELECT source || ':' || ext_key FROM exams")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(rows, ["kpi:a"]);
        conn.execute("INSERT INTO exams (source, ext_key, discipline, kind, first_seen_at, updated_at) VALUES ('kpi','b','X','consultation','x','x')", []).unwrap();
        assert!(conn.execute("INSERT INTO exams (source, ext_key, discipline, first_seen_at, updated_at) VALUES ('demo','c','X','x','x')", []).is_err());
    }

    #[test]
    fn practical_kind_migration_keeps_works_and_the_id_counter() {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        for sql in [
            include_str!("../../migrations/0001_init.sql"),
            include_str!("../../migrations/0002_schedule.sql"),
            include_str!("../../migrations/0003_auto_subjects.sql"),
            include_str!("../../migrations/0004_grading.sql"),
            include_str!("../../migrations/0005_rso_detached.sql"),
            include_str!("../../migrations/0006_materials.sql"),
            include_str!("../../migrations/0007_material_hash.sql"),
            include_str!("../../migrations/0008_exams.sql"),
            include_str!("../../migrations/0009_exams_consultation.sql"),
        ] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 9).unwrap();
        conn.execute_batch(
            "INSERT INTO subjects (id, name, created_at) VALUES (1, 'ОП', 'x');
             INSERT INTO assignments (id, subject_id, kind, number, title, description, deadline_at, status, points, created_at, updated_at, rso_item, rso_detached)
             VALUES (3, 1, 'lab', 2, 'Тема', 'Опис', '2026-12-10T10:00:00Z', 'done', 4.5, 'c', 'u', 'item', 0),
                    (4, 1, 'other', NULL, '', '', NULL, 'todo', NULL, 'c', 'u', NULL, 1),
                    (9, 1, 'test', 1, '', '', NULL, 'todo', NULL, 'c', 'u', NULL, 0);
             DELETE FROM assignments WHERE id = 9;",
        )
        .unwrap();
        let dump = |c: &Connection| -> Vec<String> {
            c.prepare(
                "SELECT quote(id)||quote(subject_id)||quote(kind)||quote(number)||quote(title)||quote(description)||quote(deadline_at)
                        ||quote(status)||quote(points)||quote(created_at)||quote(updated_at)||quote(rso_item)||quote(rso_detached)
                 FROM assignments ORDER BY id",
            )
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
        };
        let before = dump(&conn);
        migrations::run(&conn).unwrap();
        assert_eq!(dump(&conn), before);

        conn.execute("INSERT INTO assignments (subject_id, kind, created_at, updated_at) VALUES (1, 'practical', 'c', 'u')", []).unwrap();
        assert_eq!(conn.last_insert_rowid(), 10); // 9 was used before and is not reused
        assert!(conn.execute("INSERT INTO assignments (subject_id, kind, created_at, updated_at) VALUES (1, 'nope', 'c', 'u')", []).is_err());
        conn.execute("DELETE FROM subjects WHERE id = 1", []).unwrap(); // the cascade survived the rebuild
        assert!(dump(&conn).is_empty());
    }

    #[test]
    fn defended_works_become_submitted_and_lose_nothing() {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        // the database as it was before the status was removed
        migrations::run_up_to(&conn, 11).unwrap();
        conn.execute_batch(
            "INSERT INTO subjects (id, name, color, created_at) VALUES (1, 'ОП', '#000000', 'x');
             INSERT INTO assignments (id, subject_id, kind, number, title, deadline_at, status, points, created_at, updated_at, rso_item, rso_detached)
             VALUES (5, 1, 'lab', 2, 'Стек', '2026-12-01T10:00:00Z', 'defended', 7.5, 'c', 'u', 'item', 0),
                    (6, 1, 'lab', 3, '', NULL, 'done', NULL, 'c', 'u', NULL, 1);
             DELETE FROM assignments WHERE id = 6;
             INSERT INTO assignments (subject_id, kind, status, created_at, updated_at) VALUES (1, 'test', 'todo', 'c', 'u');",
        )
        .unwrap();
        migrations::run(&conn).unwrap();
        let w = crate::commands::assignments::get_db(&conn, 5).unwrap();
        assert_eq!((w.status.as_str(), w.points, w.number, w.title.as_str()), ("submitted", Some(7.5), Some(2), "Стек"));
        assert_eq!((w.deadline_at.as_deref(), w.rso_item.as_deref(), w.updated_at.as_str()), (Some("2026-12-01T10:00:00Z"), Some("item"), "u"));
        let ids: Vec<i64> = crate::commands::assignments::list_db(&conn, None).unwrap().iter().map(|w| w.id).collect();
        assert_eq!(ids, [5, 7]); // the id of a deleted work is not handed out again
        assert!(conn.execute("UPDATE assignments SET status = 'defended' WHERE id = 5", []).is_err());
    }

    #[test]
    fn choices_migration_hides_nothing_and_counts_the_current_schedule_as_decided() {
        let conn = Connection::open_in_memory().unwrap();
        migrations::run_up_to(&conn, 12).unwrap();
        for (source, week, name) in [("kpi", 1, "Фізика"), ("kpi", 2, "Фізика"), ("manual", 1, "Гурток")] {
            conn.execute(
                "INSERT INTO lessons (source, week, day, start, name, kind, lesson_key) VALUES (?1, ?2, 1, '08:30', ?3, 'lec', ?3)",
                rusqlite::params![source, week, name],
            )
            .unwrap();
        }
        migrations::run(&conn).unwrap();
        let rows: Vec<(String, i64)> = conn
            .prepare("SELECT discipline, hidden FROM discipline_choices")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(rows, [("Фізика".to_string(), 0)]);
    }

    #[test]
    fn bonus_mode_migration_makes_every_existing_bonus_inside_and_touches_nothing_else() {
        let conn = Connection::open_in_memory().unwrap();
        migrations::run_up_to(&conn, 13).unwrap();
        let old = r#"{"controlType":"credit","items":[
            {"id":"a","name":"Лаби","kind":"lab","count":5,"maxPoints":8.5},
            {"id":"b","name":"Бонус","kind":"bonus","count":1,"maxPoints":15}],"scale":[{"grade":"A","min":95}]}"#;
        for (name, grading) in [("З бонусом", Some(old)), ("Без РСО", None), ("Без бонуса", Some(r#"{"items":[{"id":"x","name":"Лаби","kind":"lab","count":1,"maxPoints":100}]}"#))] {
            conn.execute("INSERT INTO subjects (name, grading, created_at) VALUES (?1, ?2, 'c')", rusqlite::params![name, grading]).unwrap();
        }
        migrations::run(&conn).unwrap();
        let read = |id: i64| -> Option<serde_json::Value> {
            let raw: Option<String> = conn.query_row("SELECT grading FROM subjects WHERE id = ?1", [id], |r| r.get(0)).unwrap();
            raw.map(|s| serde_json::from_str(&s).unwrap())
        };
        let with = read(1).unwrap();
        assert_eq!(with["items"][1]["bonusMode"], "inside");
        assert_eq!(with["items"][1]["maxPoints"], 15);
        assert!(with["items"][0].get("bonusMode").is_none());
        assert_eq!((with["items"][0]["maxPoints"].as_f64(), with["controlType"].as_str(), with["scale"][0]["min"].as_i64()), (Some(8.5), Some("credit"), Some(95)));
        assert!(read(2).is_none());
        assert_eq!(read(3).unwrap(), serde_json::from_str::<serde_json::Value>(r#"{"items":[{"id":"x","name":"Лаби","kind":"lab","count":1,"maxPoints":100}]}"#).unwrap());
        // and the typed reader agrees
        let g: crate::grading::Grading = serde_json::from_value(with).unwrap();
        assert_eq!(g.items[1].bonus_mode, crate::grading::BonusMode::Inside);
    }

    #[test]
    fn bonus_kind_migration_keeps_every_work_and_its_link_and_allows_the_new_kind() {
        let conn = Connection::open_in_memory().unwrap();
        migrations::run_up_to(&conn, 14).unwrap();
        conn.execute("INSERT INTO subjects (name, created_at) VALUES ('КАХУТ', 'c')", []).unwrap();
        for (kind, rso_item, detached) in [("other", Some("b"), 0), ("lab", None, 0), ("test", Some("b"), 1)] {
            conn.execute(
                "INSERT INTO assignments (subject_id, kind, title, status, points, rso_item, rso_detached, created_at, updated_at)
                 VALUES (1, ?1, 'x', 'done', 7.5, ?2, ?3, 'c', 'u')",
                rusqlite::params![kind, rso_item, detached],
            )
            .unwrap();
        }
        assert!(conn.execute("INSERT INTO assignments (subject_id, kind, created_at, updated_at) VALUES (1, 'bonus', 'c', 'u')", []).is_err());
        migrations::run(&conn).unwrap();
        let rows: Vec<(i64, String, Option<String>, i64, f64)> = conn
            .prepare("SELECT id, kind, rso_item, rso_detached, points FROM assignments ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(rows, [
            (1, "other".to_string(), Some("b".to_string()), 0, 7.5),
            (2, "lab".to_string(), None, 0, 7.5),
            (3, "test".to_string(), Some("b".to_string()), 1, 7.5),
        ]);
        conn.execute("INSERT INTO assignments (subject_id, kind, created_at, updated_at) VALUES (1, 'bonus', 'c', 'u')", []).unwrap();
        // the counter goes on: ids of earlier works are not handed out again
        let id: i64 = conn.query_row("SELECT MAX(id) FROM assignments", [], |r| r.get(0)).unwrap();
        assert_eq!(id, 4);
        assert!(conn.execute("INSERT INTO assignments (subject_id, kind, created_at, updated_at) VALUES (1, 'nope', 'c', 'u')", []).is_err());
    }

    #[test]
    fn exam_kind_and_title_cleanup_migrations_are_conservative() {
        let conn = Connection::open_in_memory().unwrap();
        migrations::run_up_to(&conn, 15).unwrap();
        let grading = r#"{"controlType":"exam","items":[
            {"id":"kr","name":"МКР 1","kind":"test","count":1,"maxPoints":10},
            {"id":"o","name":"Активність","kind":"other","count":1,"maxPoints":5}]}"#;
        conn.execute("INSERT INTO subjects (name, grading, created_at) VALUES ('ОП', ?1, 'c')", [grading]).unwrap();
        // (kind, title, rso_item): the title that is the name of its item, a real topic, a different case,
        // an «Інше» work named after its item, an unlinked work with the same words
        for (kind, title, item) in [
            ("test", "МКР 1", Some("kr")), ("test", "Рекурсія", Some("kr")), ("test", "мкр 1", Some("kr")),
            ("other", "Активність", Some("o")), ("test", "МКР 1", None), ("test", "МКР 1", Some("gone")),
        ] {
            conn.execute(
                "INSERT INTO assignments (subject_id, kind, title, rso_item, created_at, updated_at) VALUES (1, ?1, ?2, ?3, 'c', 'u')",
                rusqlite::params![kind, title, item],
            )
            .unwrap();
        }
        assert!(conn.execute("INSERT INTO assignments (subject_id, kind, created_at, updated_at) VALUES (1, 'exam', 'c', 'u')", []).is_err());
        migrations::run(&conn).unwrap();
        let titles: Vec<String> = conn
            .prepare("SELECT title FROM assignments ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        // only the first one (exactly the name of its own item) is cleared: 1 of 6
        assert_eq!(titles, ["", "Рекурсія", "мкр 1", "Активність", "МКР 1", "МКР 1"]);
        conn.execute("INSERT INTO assignments (subject_id, kind, created_at, updated_at) VALUES (1, 'exam', 'c', 'u')", []).unwrap();
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM assignments", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 7); // nothing lost by the rebuild
    }
}
