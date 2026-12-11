use super::{archive::*, swap::*, *};
use crate::{
    commands::{settings, subjects},
    db,
    models::Profile,
};
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};
use zip::{write::SimpleFileOptions, ZipWriter};

/// A data folder with one subject and one material.
fn data(dir: &Path, subject: &str) -> PathBuf {
    let data = dir.join(subject);
    fs::create_dir_all(data.join("materials/1")).unwrap();
    let c = db::open(&data.join(DB_NAME)).unwrap();
    subjects::create_db(&c, &subjects::sample(subject)).unwrap();
    settings::set_profile_db(&c, &Profile::default()).unwrap();
    fs::write(data.join("materials/1/lecture.pdf"), format!("pdf of {subject}")).unwrap();
    data
}

fn subject_names(data: &Path) -> Vec<String> {
    let c = db::open(&data.join(DB_NAME)).unwrap();
    subjects::list_db(&c).unwrap().into_iter().map(|s| s.name).collect()
}

fn lecture(data: &Path) -> String {
    fs::read_to_string(data.join("materials/1/lecture.pdf")).unwrap_or_default()
}

fn back_up(data: &Path, to: &Path) {
    let live = db::open(&data.join(DB_NAME)).unwrap(); // stays open, as in the app
    let snap = data.join("snapshot.tmp");
    snapshot(&live, &snap).unwrap();
    let mut seen = (0, 0);
    create(data, &snap, to, &mut |done, total| seen = (done, total)).unwrap();
    assert!(seen.0 == seen.1 && seen.1 > 0, "progress {seen:?}");
    fs::remove_file(snap).unwrap();
}

/// A zip with the given entries.
fn zip_of(path: &Path, entries: &[(&str, &[u8])]) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    for (name, bytes) in entries {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

const MANIFEST_V1: &[u8] = br#"{"app":"kpi-hub","format":1,"createdAt":"2026-12-09T10:00:00Z","schema":1}"#;

fn database(dir: &Path, version: Option<i64>) -> Vec<u8> {
    let path = dir.join("some.db");
    let _ = fs::remove_file(&path);
    let c = db::open(&path).unwrap();
    if let Some(v) = version {
        c.pragma_update(None, "user_version", v).unwrap();
    }
    drop(c);
    fs::read(path).unwrap()
}

fn refusal(zip: &Path, staging: &Path, limits: Limits) -> String {
    let error = unpack(zip, staging, limits).unwrap_err().to_string();
    assert!(!staging.exists(), "staging is left behind");
    error
}

#[test]
fn a_copy_brings_everything_back() {
    let tmp = tempfile::tempdir().unwrap();
    let data = data(tmp.path(), "ОП");
    fs::write(data.join("materials/1/.DS_Store"), "x").unwrap();
    fs::write(data.join("materials/1/virus.exe"), "x").unwrap();
    let zip = tmp.path().join("copy.zip");
    back_up(&data, &zip);
    assert!(!tmp.path().join("copy.zip.part").exists());
    assert!(estimate(&data).unwrap() > 0);

    // the data changes after the copy
    {
        let c = db::open(&data.join(DB_NAME)).unwrap();
        subjects::create_db(&c, &subjects::sample("Нове")).unwrap();
    }
    fs::write(data.join("materials/1/lecture.pdf"), "changed").unwrap();

    let info = unpack(&zip, &data.join(STAGING), Limits::default()).unwrap();
    assert_eq!((info.subjects, info.files), (1, 1)); // neither the junk nor the program is in it
    fs::rename(data.join(STAGING), data.join(PENDING)).unwrap();
    assert_eq!(apply_pending(&data), Outcome::Restored);
    assert_eq!(subject_names(&data), ["ОП"]);
    assert_eq!(lecture(&data), "pdf of ОП");
    for folder in [PENDING, "restore-old", "restore-trash"] {
        assert!(!data.join(folder).exists(), "{folder}");
    }
    assert_eq!(apply_pending(&data), Outcome::Nothing);
}

#[test]
fn copies_from_newer_versions_and_foreign_files_are_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let (zip, staging) = (tmp.path().join("c.zip"), tmp.path().join(STAGING));
    let newer = database(tmp.path(), Some(crate::db::migrations::latest() + 1));
    zip_of(&zip, &[(MANIFEST, MANIFEST_V1), (DB_NAME, &newer)]);
    assert!(refusal(&zip, &staging, Limits::default()).contains("новішою версією"));
    let good = database(tmp.path(), None);
    zip_of(&zip, &[(MANIFEST, br#"{"app":"kpi-hub","format":2,"createdAt":"x","schema":1}"#), (DB_NAME, &good)]);
    assert!(refusal(&zip, &staging, Limits::default()).contains("новішою версією"));
    zip_of(&zip, &[(DB_NAME, &good)]);
    assert!(refusal(&zip, &staging, Limits::default()).contains("не резервна копія"));
    zip_of(&zip, &[(MANIFEST, MANIFEST_V1)]);
    assert!(refusal(&zip, &staging, Limits::default()).contains("немає бази"));
    zip_of(&zip, &[(MANIFEST, MANIFEST_V1), (DB_NAME, b"not a database")]);
    assert!(refusal(&zip, &staging, Limits::default()).contains("пошкоджено"));
    fs::write(&zip, "not a zip").unwrap();
    assert!(refusal(&zip, &staging, Limits::default()).contains("не резервна копія"));
}

#[test]
fn nothing_gets_out_of_the_folder_and_programs_stay_out() {
    let tmp = tempfile::tempdir().unwrap();
    let (zip, staging) = (tmp.path().join("c.zip"), tmp.path().join("data").join(STAGING));
    let good = database(tmp.path(), None);
    for bad in [
        "../escape.txt",
        "materials/../../escape.txt",
        "materials/1/../../../escape.txt",
        "/etc/escape.txt",
        "materials/1/..",
        "materials\\1\\escape.txt",
        "materials/1/..\\..\\escape.txt",
        "materials/1/C:escape.txt",
        "materials/x/escape.txt",
        "materials/1/sub/escape.txt",
        "other/escape.txt",
        "kpi-hub.db-wal",
    ] {
        zip_of(&zip, &[(MANIFEST, MANIFEST_V1), (DB_NAME, &good), (bad, b"x")]);
        assert!(refusal(&zip, &staging, Limits::default()).contains("сторонніми шляхами"), "{bad}");
    }
    assert!(!tmp.path().join("escape.txt").exists() && !tmp.path().join("data/escape.txt").exists());
    zip_of(&zip, &[(MANIFEST, MANIFEST_V1), (DB_NAME, &good), ("materials/1/report.pdf.exe", b"x")]);
    assert!(refusal(&zip, &staging, Limits::default()).contains("виконуваний файл"));

    let mut link = ZipWriter::new(File::create(&zip).unwrap());
    link.add_symlink("materials/1/link.pdf", "/etc/passwd", SimpleFileOptions::default()).unwrap();
    link.finish().unwrap();
    assert!(refusal(&zip, &staging, Limits::default()).contains("символьні посилання"));
}

#[test]
fn size_limits_count_the_real_bytes() {
    let tmp = tempfile::tempdir().unwrap();
    let (zip, staging) = (tmp.path().join("c.zip"), tmp.path().join(STAGING));
    let good = database(tmp.path(), None);
    zip_of(&zip, &[(MANIFEST, MANIFEST_V1), (DB_NAME, &good), ("materials/1/big.pdf", &[0; 2000])]);
    let limits = Limits::default();
    for small in [Limits { file: 1999, ..limits }, Limits { total: good.len() as u64 + 1999, ..limits }, Limits { entries: 2, ..limits }] {
        let error = refusal(&zip, &staging, small);
        assert!(error.contains("завелика") || error.contains("забагато"), "{error}");
    }
    assert!(unpack(&zip, &staging, Limits { file: 2000, ..limits }).is_ok());
}

/// A restored copy waiting in `pending`, next to current data that differs from it.
fn pending_restore(tmp: &Path) -> PathBuf {
    let from = data(tmp, "Копія");
    let zip = tmp.join("copy.zip");
    back_up(&from, &zip);
    let current = data(tmp, "Поточні");
    unpack(&zip, &current.join(PENDING), Limits::default()).unwrap();
    current
}

#[test]
fn a_failure_at_any_step_leaves_the_data_as_it_was() {
    // the database and the materials are set aside, two are brought in, the old folder is dropped
    for broken_step in 0..5 {
        let tmp = tempfile::tempdir().unwrap();
        let current = pending_restore(tmp.path());
        let calls = std::cell::Cell::new(0);
        let outcome = apply_with(&current, &|a, b| {
            let n = calls.get();
            calls.set(n + 1);
            if n == broken_step {
                return Err(std::io::Error::other("disk"));
            }
            fs::rename(a, b)
        });
        assert_eq!(outcome, Outcome::Failed, "step {broken_step}");
        assert_eq!(subject_names(&current), ["Поточні"], "step {broken_step}");
        assert_eq!(lecture(&current), "pdf of Поточні", "step {broken_step}");
        assert!(!current.join(PENDING).exists());
    }
}

#[test]
fn a_swap_cut_off_half_way_is_finished_on_the_next_start() {
    let tmp = tempfile::tempdir().unwrap();
    let current = pending_restore(tmp.path());
    // as if the power went out after the new database was already in place
    fs::create_dir_all(current.join("restore-old")).unwrap();
    fs::rename(current.join(DB_NAME), current.join("restore-old").join(DB_NAME)).unwrap();
    fs::rename(current.join(MATERIALS), current.join("restore-old").join(MATERIALS)).unwrap();
    fs::rename(current.join(PENDING).join(DB_NAME), current.join(DB_NAME)).unwrap();
    assert_eq!(apply_pending(&current), Outcome::Restored);
    assert_eq!(subject_names(&current), ["Копія"]);
    assert_eq!(lecture(&current), "pdf of Копія");
}

#[test]
fn if_even_undoing_fails_both_copies_stay_for_the_next_start() {
    let tmp = tempfile::tempdir().unwrap();
    let current = pending_restore(tmp.path());
    let calls = std::cell::Cell::new(0);
    let outcome = apply_with(&current, &|a, b| {
        calls.set(calls.get() + 1);
        if calls.get() > 2 {
            return Err(std::io::Error::other("disk"));
        }
        fs::rename(a, b)
    });
    assert_eq!(outcome, Outcome::Stuck);
    assert_eq!(apply_pending(&current), Outcome::Restored);
    assert_eq!(subject_names(&current), ["Копія"]);
}

#[test]
fn only_the_last_three_safety_copies_are_kept() {
    let tmp = tempfile::tempdir().unwrap();
    for day in 1..=5 {
        fs::write(tmp.path().join(format!("before-restore-2026-12-0{day}-100000.zip")), "x").unwrap();
    }
    fs::write(tmp.path().join("mine.zip"), "x").unwrap();
    prune_safety(tmp.path()).unwrap();
    let mut left: Vec<String> = fs::read_dir(tmp.path()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    left.sort();
    assert_eq!(left, [
        "before-restore-2026-12-03-100000.zip",
        "before-restore-2026-12-04-100000.zip",
        "before-restore-2026-12-05-100000.zip",
        "mine.zip",
    ]);
}

#[test]
fn a_copy_made_before_the_bonus_mode_reads_its_bonuses_as_inside() {
    use crate::grading::{store, BonusMode};
    let tmp = tempfile::tempdir().unwrap();
    // a database as the previous version left it: schema 13, a bonus without a mode
    let path = tmp.path().join("old.db");
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        db::migrations::run_up_to(&c, 13).unwrap();
        c.execute(
            "INSERT INTO subjects (name, grading, created_at) VALUES ('Старий', ?1, 'c')",
            [r#"{"controlType":"credit","items":[{"id":"b","name":"Бонус","kind":"bonus","count":1,"maxPoints":5}],"scale":[]}"#],
        )
        .unwrap();
    }
    let zip = tmp.path().join("old.zip");
    zip_of(&zip, &[(MANIFEST, MANIFEST_V1), (DB_NAME, &fs::read(&path).unwrap())]);
    let data = tmp.path().join("data");
    fs::create_dir_all(&data).unwrap();
    unpack(&zip, &data.join(STAGING), Limits::default()).unwrap();
    fs::rename(data.join(STAGING), data.join(PENDING)).unwrap();
    assert_eq!(apply_pending(&data), Outcome::Restored);
    let c = db::open(&data.join(DB_NAME)).unwrap(); // opening migrates it
    let item = store::load(&c, 1).unwrap().unwrap().items.remove(0);
    assert_eq!(item.bonus_mode, BonusMode::Inside);
}
