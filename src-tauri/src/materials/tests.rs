use super::{
    links::{default_title as link_title, validate_url},
    materials_root,
    names::{blocked_extension, candidate_names, default_title, is_plain_name, sanitize_file_name},
    storage::{copy_into, file_exists, read_prefix, remove_file, remove_subject_dir, safe_file_path, subject_dir},
    store, Category, Kind, MaterialError, MAX_FILE_BYTES,
};
use crate::{commands::subjects, db::test_conn, error::AppError};
use rusqlite::Connection;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

// ---------- helpers ----------

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let p = dir.join(name);
    fs::write(&p, bytes).unwrap();
    p
}

/// Adds a file and expects it to be new.
fn add_default(c: &Connection, root: &Path, subject_id: i64, src: &Path, cat: Category) -> super::Material {
    match store::add_file_default(c, root, subject_id, src, cat).unwrap() {
        store::Added::New(m) => m,
        store::Added::Duplicate(d) => panic!("unexpected duplicate of {:?}", d.title),
    }
}

fn add_titled(c: &Connection, root: &Path, subject_id: i64, src: &Path, cat: Category, title: &str, max: u64) -> super::Material {
    match store::add_file(c, root, subject_id, src, cat, Some(title), max).unwrap() {
        store::Added::New(m) => m,
        store::Added::Duplicate(d) => panic!("unexpected duplicate of {:?}", d.title),
    }
}

fn add_link_new(c: &Connection, root: &Path, subject_id: i64, title: &str, cat: Category, url: &str) -> super::Material {
    match store::add_link(c, root, subject_id, title, cat, url).unwrap() {
        store::Added::New(m) => m,
        store::Added::Duplicate(d) => panic!("unexpected duplicate of {:?}", d.title),
    }
}

fn none() -> HashSet<String> {
    HashSet::new()
}

/// A temp folder with `src/` (where files come from) and `materials/` (the root).
struct Env {
    _tmp: TempDir,
    src: PathBuf,
    root: PathBuf,
}

fn env() -> Env {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    fs::create_dir_all(&src).unwrap();
    let root = materials_root(&tmp.path().join("data"));
    Env { _tmp: tmp, src, root }
}

fn subject(c: &Connection, name: &str) -> i64 {
    subjects::create_db(c, &subjects::sample(name)).unwrap().id
}

/// True when permission bits are not enforced (running as root) — such tests are skipped.
#[cfg(unix)]
fn permissions_ignored(dir: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let probe = dir.join("perm-probe");
    fs::write(&probe, b"x").unwrap();
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o000)).unwrap();
    let ignored = fs::File::open(&probe).is_ok();
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o600)).unwrap();
    let _ = fs::remove_file(&probe);
    ignored
}

// ---------- names ----------

#[test]
fn sanitizing_removes_path_parts_and_forbidden_characters() {
    assert_eq!(sanitize_file_name("a/b\\c.pdf"), "c.pdf");
    assert_eq!(sanitize_file_name("../../etc/passwd"), "passwd");
    assert_eq!(sanitize_file_name("re:port?*.pdf"), "re_port__.pdf");
    assert_eq!(sanitize_file_name("a\u{0}b\u{7}.txt"), "a_b_.txt");
    assert_eq!(sanitize_file_name("<x>|\"y\".docx"), "_x___y_.docx");
    // trailing dots and spaces are not allowed on Windows
    assert_eq!(sanitize_file_name("  name. . "), "name");
    assert_eq!(sanitize_file_name("report.pdf."), "report.pdf");
    assert_eq!(sanitize_file_name("report .pdf"), "report.pdf");
}

#[test]
fn reserved_windows_names_and_empty_names() {
    for (raw, want) in [
        ("CON.txt", "_CON.txt"),
        ("nul", "_nul"),
        ("Com1.pdf", "_Com1.pdf"),
        ("lpt9", "_lpt9"),
        ("aux.tar.gz", "_aux.tar.gz"),
        ("COM10.pdf", "COM10.pdf"),
        ("console.txt", "console.txt"),
    ] {
        assert_eq!(sanitize_file_name(raw), want, "{raw}");
    }
    for raw in ["", "..", "...", "   ", "/", "dir/", "\\"] {
        assert_eq!(sanitize_file_name(raw), "file", "{raw:?}");
    }
}

#[test]
fn sanitizing_keeps_cyrillic_and_limits_the_length() {
    assert_eq!(sanitize_file_name("Лекція №1 (частина 2).pdf"), "Лекція №1 (частина 2).pdf");
    assert_eq!(sanitize_file_name("Звіт.DOCX"), "Звіт.DOCX");
    let long = sanitize_file_name(&format!("{}.pdf", "а".repeat(300)));
    assert_eq!(long.chars().count(), 120);
    assert!(long.ends_with(".pdf"));
    let odd = sanitize_file_name(&format!("a.{}", "x".repeat(40))); // not a real extension
    assert!(odd.chars().count() <= 120);
    assert_eq!(sanitize_file_name(".pdf"), ".pdf");
    assert_eq!(sanitize_file_name("a.b.c"), "a.b.c");
}

#[test]
fn executable_types_are_blocked_by_their_last_extension() {
    for n in [
        "x.exe", "X.EXE", "a.Bat", "b.cmd", "c.com", "d.msi", "e.scr", "f.ps1", "g.vbs", "h.js", "i.jar", "j.sh",
        "k.command", "l.app", "m.dmg", "n.lnk", "o.reg", "p.hta", "q.wsf", "report.pdf.exe",
    ] {
        assert!(blocked_extension(n).is_some(), "{n}");
    }
    for n in ["a.pdf", "a.docx", "a.pptx", "a.png", "a.jpg", "a.zip", "a.txt", "noext", "a.exe.pdf", "Лекція.PDF"] {
        assert!(blocked_extension(n).is_none(), "{n}");
    }
    assert_eq!(blocked_extension("tool.EXE").as_deref(), Some("exe"));
}

#[test]
fn candidates_are_numbered_before_the_extension() {
    assert_eq!(candidate_names("a.pdf").take(3).collect::<Vec<_>>(), ["a.pdf", "a (2).pdf", "a (3).pdf"]);
    assert_eq!(candidate_names("a").take(2).collect::<Vec<_>>(), ["a", "a (2)"]);
    assert_eq!(candidate_names("Лекція 1.pdf").nth(1).unwrap(), "Лекція 1 (2).pdf");
}

#[test]
fn plain_names_and_default_titles() {
    for ok in ["a.pdf", "Лекція 1.pdf", "a (2).pdf", ".hidden"] {
        assert!(is_plain_name(ok), "{ok}");
    }
    for bad in ["", ".", "..", "a/b", "a\\b", "../x", "..\\x", "a\0b", "/etc/passwd", "C:\\x"] {
        assert!(!is_plain_name(bad), "{bad:?}");
    }
    assert_eq!(default_title("Лекція 1.pdf"), "Лекція 1");
    assert_eq!(default_title("archive.tar.gz"), "archive.tar");
    assert_eq!(default_title("noext"), "noext");
    assert_eq!(default_title(".pdf"), ".pdf");
    assert_eq!(default_title(&"а".repeat(500)).chars().count(), 200);
}

// ---------- links ----------

#[test]
fn only_http_and_https_links_are_accepted() {
    for ok in ["https://example.com/a?b=1", "http://localhost:8080/x", "  https://example.com  ", "HTTPS://Example.com/Path"] {
        assert!(validate_url(ok).is_ok(), "{ok}");
    }
    assert_eq!(validate_url("  https://example.com/a  ").unwrap(), "https://example.com/a");
    let long = format!("https://a.com/{}", "x".repeat(2100));
    for bad in [
        "javascript:alert(1)", "file:///etc/passwd", "data:text/html,<b>x</b>", "ftp://example.com", "mailto:a@b.c",
        "https://", "http:///x", "https://exa mple.com", "https://a.com/\u{0}", "example.com", "", "   ",
        "//example.com", "https:example.com", &long,
    ] {
        assert!(matches!(validate_url(bad), Err(MaterialError::InvalidUrl)), "{bad:?}");
    }
    assert_eq!(link_title("https://www.example.com/x"), "example.com");
    assert_eq!(link_title("https://moodle.kpi.ua/course/1"), "moodle.kpi.ua");
}

// ---------- storage ----------

#[test]
fn a_file_is_copied_byte_for_byte_under_its_sanitized_name() {
    let e = env();
    let data: Vec<u8> = (0..3 * 1024 * 1024 + 17).map(|i| (i % 251) as u8).collect(); // bigger than the copy buffer
    let src = write(&e.src, "Лекція 1.pdf", &data);
    let stored = copy_into(&src, &e.root, 7, &none(), MAX_FILE_BYTES).unwrap();
    assert_eq!(stored.stored_name, "Лекція 1.pdf");
    assert_eq!(stored.size, data.len() as u64);
    assert_eq!(stored.original_name, "Лекція 1.pdf");
    let copy = subject_dir(&e.root, 7).join("Лекція 1.pdf");
    assert_eq!(fs::read(copy).unwrap(), data);
    assert_eq!(fs::read(&src).unwrap(), data, "the original is left alone");
}

#[cfg(unix)]
#[test]
fn forbidden_characters_in_the_source_name_are_replaced() {
    let e = env();
    let src = write(&e.src, "re:port?.pdf", b"x");
    assert_eq!(copy_into(&src, &e.root, 1, &none(), 100).unwrap().stored_name, "re_port_.pdf");
}

#[test]
fn the_same_name_is_never_overwritten() {
    let e = env();
    let src = write(&e.src, "a.pdf", b"new");
    let names: Vec<String> = (0..3)
        .map(|_| copy_into(&src, &e.root, 1, &none(), 100).unwrap().stored_name)
        .collect();
    // "none()" is passed every time, so the disk alone has to prevent clashes
    assert_eq!(names, ["a.pdf", "a (2).pdf", "a (3).pdf"]);
    for n in &names {
        assert_eq!(fs::read(subject_dir(&e.root, 1).join(n)).unwrap(), b"new");
    }
}

#[test]
fn names_recorded_in_the_database_count_too_and_case_does_not_matter() {
    let e = env();
    let taken: HashSet<String> = ["a.pdf".to_string()].into();
    let src = write(&e.src, "A.PDF", b"x");
    assert_eq!(copy_into(&src, &e.root, 1, &taken, 100).unwrap().stored_name, "A (2).PDF");
    // a stray file already on disk is not overwritten either
    write(&subject_dir(&e.root, 2), "b.pdf", b"old");
    let src = write(&e.src, "b.pdf", b"new");
    assert_eq!(copy_into(&src, &e.root, 2, &none(), 100).unwrap().stored_name, "b (2).pdf");
    assert_eq!(fs::read(subject_dir(&e.root, 2).join("b.pdf")).unwrap(), b"old");
}

#[test]
fn the_size_limit_is_enforced_and_leaves_nothing_behind() {
    let e = env();
    let src = write(&e.src, "big.pdf", &[7u8; 11]);
    match copy_into(&src, &e.root, 1, &none(), 10) {
        Err(MaterialError::TooLarge { size: 11, max: 10 }) => {}
        other => panic!("{other:?}"),
    }
    assert!(!e.root.exists(), "nothing was created");
    // exactly at the limit is fine
    let ok = write(&e.src, "ok.pdf", &[7u8; 10]);
    assert_eq!(copy_into(&ok, &e.root, 1, &none(), 10).unwrap().size, 10);
}

#[test]
fn blocked_types_folders_and_missing_sources_are_refused_cleanly() {
    let e = env();
    let exe = write(&e.src, "tool.EXE", b"MZ");
    assert!(matches!(copy_into(&exe, &e.root, 1, &none(), 100), Err(MaterialError::Blocked(ext)) if ext == "exe"));
    let dir = e.src.join("folder");
    fs::create_dir_all(&dir).unwrap();
    assert!(matches!(copy_into(&dir, &e.root, 1, &none(), 100), Err(MaterialError::NotAFile)));
    assert!(matches!(copy_into(&e.src.join("nope.pdf"), &e.root, 1, &none(), 100), Err(MaterialError::SourceUnreadable(_))));
    assert!(!e.root.exists(), "no folder is created for a refused file");
}

#[cfg(unix)]
#[test]
fn an_unreadable_source_leaves_no_partial_copy() {
    use std::os::unix::fs::PermissionsExt;
    let e = env();
    if permissions_ignored(&e.src) {
        return;
    }
    let src = write(&e.src, "secret.pdf", b"x");
    fs::set_permissions(&src, fs::Permissions::from_mode(0o000)).unwrap();
    let r = copy_into(&src, &e.root, 1, &none(), 100);
    fs::set_permissions(&src, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(matches!(r, Err(MaterialError::SourceUnreadable(_))));
    assert!(!e.root.exists() || fs::read_dir(subject_dir(&e.root, 1)).map_or(true, |mut d| d.next().is_none()));
}

#[test]
fn only_plain_names_of_regular_files_inside_the_root_are_opened() {
    let e = env();
    let src = write(&e.src, "a.pdf", b"x");
    let stored = copy_into(&src, &e.root, 5, &none(), 100).unwrap();
    let path = safe_file_path(&e.root, 5, &stored.stored_name).unwrap();
    assert_eq!(read_prefix(&path, 10).unwrap(), b"x");
    assert!(file_exists(&e.root, 5, "a.pdf"));

    for bad in ["../a.pdf", "..", ".", "", "sub/a.pdf", "..\\a.pdf", "/etc/passwd", "C:\\Windows\\win.ini"] {
        assert!(matches!(safe_file_path(&e.root, 5, bad), Err(MaterialError::Unsafe)), "{bad:?}");
    }
    assert!(matches!(safe_file_path(&e.root, 5, "nope.pdf"), Err(MaterialError::Missing)));
    assert!(matches!(safe_file_path(&e.root, 6, "a.pdf"), Err(MaterialError::Missing)), "another subject's folder");
    // a folder with that name is not a file
    fs::create_dir_all(subject_dir(&e.root, 5).join("dir.pdf")).unwrap();
    assert!(matches!(safe_file_path(&e.root, 5, "dir.pdf"), Err(MaterialError::Unsafe)));
    assert!(!file_exists(&e.root, 5, "dir.pdf"));
}

#[cfg(unix)]
#[test]
fn symlinks_can_not_lead_out_of_the_materials_folder() {
    use std::os::unix::fs::symlink;
    let e = env();
    let outside = write(&e.src, "outside.txt", b"private");
    // a symlinked file
    fs::create_dir_all(subject_dir(&e.root, 1)).unwrap();
    symlink(&outside, subject_dir(&e.root, 1).join("link.txt")).unwrap();
    assert!(matches!(safe_file_path(&e.root, 1, "link.txt"), Err(MaterialError::Unsafe)));
    // the subject's folder itself is a symlink to a folder outside
    let elsewhere = e.src.join("elsewhere");
    write(&elsewhere, "x.txt", b"private");
    symlink(&elsewhere, subject_dir(&e.root, 2)).unwrap();
    assert!(matches!(safe_file_path(&e.root, 2, "x.txt"), Err(MaterialError::Unsafe)));
}

#[test]
fn removing_files_stays_inside_the_subject_folder() {
    let e = env();
    let src = write(&e.src, "a.pdf", b"x");
    copy_into(&src, &e.root, 1, &none(), 100).unwrap();
    let victim = write(e.root.parent().unwrap(), "victim.txt", b"keep me");

    for bad in ["../../victim.txt", "../victim.txt", "/etc/hosts", "..", ""] {
        assert!(matches!(remove_file(&e.root, 1, bad), Err(MaterialError::Unsafe)), "{bad:?}");
    }
    assert!(victim.exists());
    remove_file(&e.root, 1, "a.pdf").unwrap();
    assert!(!file_exists(&e.root, 1, "a.pdf"));
    remove_file(&e.root, 1, "a.pdf").unwrap(); // already gone: fine
}

#[test]
fn a_subjects_folder_is_removed_without_touching_the_others() {
    let e = env();
    let src = write(&e.src, "a.pdf", b"x");
    copy_into(&src, &e.root, 1, &none(), 100).unwrap();
    copy_into(&src, &e.root, 2, &none(), 100).unwrap();
    remove_subject_dir(&e.root, 1).unwrap();
    assert!(!subject_dir(&e.root, 1).exists());
    assert!(file_exists(&e.root, 2, "a.pdf"));
    remove_subject_dir(&e.root, 1).unwrap(); // nothing there: fine
    remove_subject_dir(&e.root, 99).unwrap();
}

// ---------- database ----------

#[test]
fn a_file_becomes_a_material_with_a_default_title() {
    let e = env();
    let c = test_conn();
    let s = subject(&c, "Алгоритми");
    let src = write(&e.src, "Лекція 1.pdf", b"hello");
    let m = add_default(&c, &e.root, s, &src, Category::Lecture);
    assert_eq!((m.kind, m.title.as_str(), m.category), (Kind::File, "Лекція 1", Category::Lecture));
    assert_eq!((m.stored_name.as_deref(), m.size, m.missing, m.url), (Some("Лекція 1.pdf"), Some(5), false, None));
    assert!(file_exists(&e.root, s, "Лекція 1.pdf"));
    // an explicit title is trimmed and used
    let src2 = write(&e.src, "b.pdf", b"x");
    let m2 = add_titled(&c, &e.root, s, &src2, Category::Lab, "  Мій конспект  ", 100);
    assert_eq!(m2.title, "Мій конспект");
}

#[test]
fn files_with_the_same_name_but_different_content_get_numbered_names() {
    let e = env();
    let c = test_conn();
    let s = subject(&c, "А");
    let first = write(&e.src, "a.pdf", b"first version");
    let a = add_default(&c, &e.root, s, &first, Category::Other);
    let other_dir = e.src.join("other");
    let second = write(&other_dir, "a.pdf", b"second version, different bytes");
    let b = add_default(&c, &e.root, s, &second, Category::Other);
    assert_eq!((a.stored_name.as_deref(), b.stored_name.as_deref()), (Some("a.pdf"), Some("a (2).pdf")));
    assert_eq!(store::stored_names_lower(&c, s).unwrap(), ["a.pdf".to_string(), "a (2).pdf".to_string()].into());
}

#[test]
fn links_are_stored_with_their_url_and_validated() {
    let e = env();
    let c = test_conn();
    let s = subject(&c, "А");
    let m = add_link_new(&c, &e.root, s, "Moodle курсу", Category::Other, " https://moodle.kpi.ua/course/1 ");
    assert_eq!((m.kind, m.url.as_deref(), m.stored_name, m.size, m.missing), (Kind::Link, Some("https://moodle.kpi.ua/course/1"), None, None, false));
    let auto = add_link_new(&c, &e.root, s, "  ", Category::Other, "https://www.example.com/x");
    assert_eq!(auto.title, "example.com");
    for bad in ["javascript:alert(1)", "file:///etc/passwd", "ftp://x.com", "no scheme"] {
        assert!(matches!(store::add_link(&c, &e.root, s, "t", Category::Other, bad), Err(AppError::Rejected(_))), "{bad}");
    }
    assert!(matches!(store::add_link(&c, &e.root, 999, "t", Category::Other, "https://a.com"), Err(AppError::NotFound)));
}

#[test]
fn the_list_is_grouped_by_category_then_title_and_flags_vanished_files() {
    let e = env();
    let c = test_conn();
    let s = subject(&c, "А");
    let other = subject(&c, "Б");
    let add = |name: &str, title: &str, cat: Category| {
        let src = write(&e.src, name, name.as_bytes()); // different content, so none is a duplicate
        add_titled(&c, &e.root, s, &src, cat, title, 100)
    };
    let z = add("z.pdf", "Задачі", Category::Other);
    add("l2.pdf", "лекція 2", Category::Lecture);
    add("l1.pdf", "Лекція 1", Category::Lecture);
    add("p.pdf", "Практика", Category::Practice);
    add("lab.pdf", "Лаба", Category::Lab);
    add_link_new(&c, &e.root, s, "Сайт", Category::Practice, "https://a.com");
    let foreign = write(&e.src, "f.pdf", b"x");
    add_default(&c, &e.root, other, &foreign, Category::Lecture);

    let list = store::list(&c, &e.root, s).unwrap();
    let order: Vec<_> = list.iter().map(|m| (m.category, m.title.as_str())).collect();
    assert_eq!(
        order,
        [
            (Category::Lecture, "Лекція 1"), (Category::Lecture, "лекція 2"), (Category::Practice, "Практика"),
            (Category::Practice, "Сайт"), (Category::Lab, "Лаба"), (Category::Other, "Задачі"),
        ]
    );
    assert!(list.iter().all(|m| !m.missing));

    // the copy disappears from the data folder: only that material is flagged
    fs::remove_file(subject_dir(&e.root, s).join("z.pdf")).unwrap();
    let list = store::list(&c, &e.root, s).unwrap();
    assert!(list.iter().find(|m| m.id == z.id).unwrap().missing);
    assert_eq!(list.iter().filter(|m| m.missing).count(), 1);
    assert!(store::get(&c, &e.root, z.id).unwrap().missing);
}

#[test]
fn renaming_changes_only_the_title() {
    let e = env();
    let c = test_conn();
    let s = subject(&c, "А");
    let src = write(&e.src, "a.pdf", b"x");
    let m = add_default(&c, &e.root, s, &src, Category::Other);
    let r = store::rename(&c, &e.root, m.id, "  Нова назва ").unwrap();
    assert_eq!((r.title.as_str(), r.stored_name.as_deref()), ("Нова назва", Some("a.pdf")));
    assert!(file_exists(&e.root, s, "a.pdf"), "the file keeps its name");
    assert!(matches!(store::rename(&c, &e.root, m.id, "   "), Err(AppError::Rejected(_))));
    assert!(matches!(store::rename(&c, &e.root, m.id, &"я".repeat(201)), Err(AppError::Rejected(_))));
    assert!(matches!(store::rename(&c, &e.root, 9999, "x"), Err(AppError::NotFound)));
    assert_eq!(store::rename(&c, &e.root, m.id, &"я".repeat(200)).unwrap().title.chars().count(), 200);
}

#[test]
fn the_category_can_be_changed() {
    let e = env();
    let c = test_conn();
    let s = subject(&c, "А");
    let m = add_link_new(&c, &e.root, s, "t", Category::Other, "https://a.com");
    assert_eq!(store::set_category(&c, &e.root, m.id, Category::Lab).unwrap().category, Category::Lab);
    assert!(matches!(store::set_category(&c, &e.root, 9999, Category::Lab), Err(AppError::NotFound)));
    assert_eq!(Category::parse("practice"), Some(Category::Practice));
    assert_eq!(Category::parse("nope"), None);
}

#[test]
fn the_database_itself_refuses_inconsistent_rows() {
    let c = test_conn();
    let s = subject(&c, "А");
    let insert = |kind: &str, cat: &str, stored: Option<&str>, url: Option<&str>| {
        c.execute(
            "INSERT INTO materials (subject_id, kind, title, category, stored_name, url, added_at) VALUES (?1, ?2, 't', ?3, ?4, ?5, 'now')",
            rusqlite::params![s, kind, cat, stored, url],
        )
    };
    assert!(insert("file", "other", None, None).is_err(), "a file needs a stored name");
    assert!(insert("file", "other", Some("a.pdf"), Some("https://a.com")).is_err(), "a file has no url");
    assert!(insert("link", "other", None, None).is_err(), "a link needs a url");
    assert!(insert("link", "other", Some("a.pdf"), Some("https://a.com")).is_err(), "a link has no stored name");
    assert!(insert("file", "homework", Some("a.pdf"), None).is_err(), "unknown category");
    assert!(insert("video", "other", Some("a.pdf"), None).is_err(), "unknown kind");
    assert!(insert("file", "other", Some("A.pdf"), None).is_ok());
    assert!(insert("file", "lab", Some("a.PDF"), None).is_err(), "names are unique per subject, ignoring case");
}

#[test]
fn totals_count_files_links_and_bytes_per_subject() {
    let e = env();
    let c = test_conn();
    let s = subject(&c, "А");
    let other = subject(&c, "Б");
    assert_eq!(store::summary(&c, s).unwrap(), Default::default());
    for (name, bytes) in [("a.pdf", 1000usize), ("b.pdf", 2500)] {
        let src = write(&e.src, name, &vec![1u8; bytes]);
        add_default(&c, &e.root, s, &src, Category::Other);
    }
    add_link_new(&c, &e.root, s, "l", Category::Other, "https://a.com");
    add_link_new(&c, &e.root, s, "l2", Category::Other, "https://b.com");
    let src = write(&e.src, "c.pdf", &[1u8; 77]);
    add_default(&c, &e.root, other, &src, Category::Other);
    let t = store::summary(&c, s).unwrap();
    assert_eq!((t.files, t.links, t.total_size), (2, 2, 3500));
    assert_eq!(store::summary(&c, other).unwrap().total_size, 77);
}

#[test]
fn deleting_a_material_deletes_its_copy_too() {
    let e = env();
    let c = test_conn();
    let s = subject(&c, "А");
    let src = write(&e.src, "a.pdf", b"x");
    let file = add_default(&c, &e.root, s, &src, Category::Other);
    let link = add_link_new(&c, &e.root, s, "l", Category::Other, "https://a.com");
    store::delete(&c, &e.root, file.id).unwrap();
    assert!(!file_exists(&e.root, s, "a.pdf"));
    assert!(matches!(store::get(&c, &e.root, file.id), Err(AppError::NotFound)));
    store::delete(&c, &e.root, link.id).unwrap();
    assert!(store::list(&c, &e.root, s).unwrap().is_empty());
    assert!(matches!(store::delete(&c, &e.root, file.id), Err(AppError::NotFound)));
    // a record whose copy vanished can still be deleted
    let src = write(&e.src, "b.pdf", b"x");
    let gone = add_default(&c, &e.root, s, &src, Category::Other);
    fs::remove_file(subject_dir(&e.root, s).join("b.pdf")).unwrap();
    store::delete(&c, &e.root, gone.id).unwrap();
}

#[cfg(unix)]
#[test]
fn a_record_stays_when_its_copy_can_not_be_removed() {
    use std::os::unix::fs::PermissionsExt;
    let e = env();
    let c = test_conn();
    let s = subject(&c, "А");
    let src = write(&e.src, "a.pdf", b"x");
    let m = add_default(&c, &e.root, s, &src, Category::Other);
    let dir = subject_dir(&e.root, s);
    if permissions_ignored(&e.src) {
        return;
    }
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap(); // read-only folder
    let r = store::delete(&c, &e.root, m.id);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(r.is_err());
    assert!(store::get(&c, &e.root, m.id).is_ok(), "the record is kept so the user can retry");
    assert!(file_exists(&e.root, s, "a.pdf"));
}

#[test]
fn deleting_a_subject_removes_its_records_and_then_its_folder() {
    let e = env();
    let c = test_conn();
    let s = subject(&c, "А");
    let keep = subject(&c, "Б");
    let src = write(&e.src, "a.pdf", b"x");
    add_default(&c, &e.root, s, &src, Category::Other);
    add_link_new(&c, &e.root, s, "l", Category::Other, "https://a.com");
    add_default(&c, &e.root, keep, &src, Category::Other);

    subjects::delete_db(&c, s).unwrap(); // rows disappear by ON DELETE CASCADE
    assert!(store::list(&c, &e.root, s).unwrap().is_empty());
    assert_eq!(store::summary(&c, s).unwrap(), Default::default());
    assert!(subject_dir(&e.root, s).exists(), "files go in a separate step, after the database commit");
    remove_subject_dir(&e.root, s).unwrap();
    assert!(!subject_dir(&e.root, s).exists());
    assert_eq!(store::list(&c, &e.root, keep).unwrap().len(), 1);
    assert!(file_exists(&e.root, keep, "a.pdf"));
}

#[test]
fn adding_to_a_missing_subject_or_with_a_bad_title_leaves_no_files() {
    let e = env();
    let c = test_conn();
    let src = write(&e.src, "a.pdf", b"x");
    assert!(matches!(store::add_file_default(&c, &e.root, 999, &src, Category::Other), Err(AppError::NotFound)));
    assert!(!e.root.exists());

    let s = subject(&c, "А");
    let long_title = "я".repeat(201);
    assert!(store::add_file(&c, &e.root, s, &src, Category::Other, Some(&long_title), 100).is_err());
    assert!(!file_exists(&e.root, s, "a.pdf"), "the copy is removed when the record can not be written");
    assert!(matches!(store::add_file(&c, &e.root, s, &src, Category::Other, None, 0), Err(AppError::Rejected(_))), "limit of 0 bytes");
    assert!(store::list(&c, &e.root, s).unwrap().is_empty());
}

// ---------- user-facing messages ----------

#[test]
fn errors_explain_themselves_in_ukrainian() {
    let msg = |e: MaterialError| AppError::from(e).user_message();
    assert_eq!(msg(MaterialError::TooLarge { size: 600 * 1024 * 1024, max: 500 * 1024 * 1024 }), "Файл завеликий (600 МБ, максимум 500 МБ).");
    assert!(msg(MaterialError::TooLarge { size: 549_000_000, max: MAX_FILE_BYTES }).contains("523,"));
    // one byte over the limit still reads as "over"
    assert_eq!(
        msg(MaterialError::TooLarge { size: MAX_FILE_BYTES + 1, max: MAX_FILE_BYTES }),
        "Файл завеликий (500,01 МБ, максимум 500 МБ)."
    );
    assert!(msg(MaterialError::Blocked("exe".into())).contains(".exe"));
    assert!(msg(MaterialError::InvalidUrl).contains("http://"));
    assert_eq!(msg(MaterialError::Missing), "Файл не знайдено в папці даних застосунку.");
    assert_eq!(msg(MaterialError::EmptyTitle), "Вкажіть назву.");
    assert!(msg(MaterialError::TitleTooLong).contains("200"));
}

#[test]
fn the_root_lives_in_the_data_folder() {
    assert_eq!(materials_root(Path::new("/data")), Path::new("/data/materials"));
    assert_eq!(subject_dir(Path::new("/data/materials"), 12), Path::new("/data/materials/12"));
    assert_eq!(Category::ALL.map(Category::as_str), ["lecture", "practice", "lab", "other"]);
}

// ---------- adding several files at once ----------

fn shared_db() -> crate::db::Db {
    crate::db::Db(std::sync::Mutex::new(test_conn()))
}

#[test]
fn a_batch_reports_what_was_added_and_what_was_not() {
    use super::batch::add_files;
    let e = env();
    let db = shared_db();
    let s = db.with(|c| Ok(subject(c, "А"))).unwrap();
    let ok1 = write(&e.src, "Лекція 1.pdf", b"one");
    let ok2 = write(&e.src, "slides.pptx", b"two");
    let exe = write(&e.src, "setup.exe", b"MZ");
    let big = write(&e.src, "video.mp4", &[1u8; 50]);
    let folder = e.src.join("folder");
    fs::create_dir_all(&folder).unwrap();
    let gone = e.src.join("vanished.pdf");

    let paths = vec![ok1, exe, ok2, big, folder, gone];
    let r = add_files(&db, &e.root, s, Category::Lab, &paths, 10).unwrap();
    assert!(!r.cancelled);
    assert_eq!(r.added.iter().map(|m| m.title.as_str()).collect::<Vec<_>>(), ["Лекція 1", "slides"]);
    assert!(r.added.iter().all(|m| m.category == Category::Lab && !m.missing));
    let failed: Vec<_> = r.failed.iter().map(|f| (f.name.as_str(), f.message.as_str())).collect();
    assert_eq!(failed.len(), 4);
    assert!(failed[0].0 == "setup.exe" && failed[0].1.contains(".exe"));
    assert!(failed[1].0 == "video.mp4" && failed[1].1.starts_with("Файл завеликий"));
    assert!(failed[2].0 == "folder" && failed[2].1.contains("Це не файл"));
    assert!(failed[3].0 == "vanished.pdf" && failed[3].1.contains("Не вдалося прочитати"));
    // only the two good files exist on disk and in the database
    assert_eq!(fs::read_dir(subject_dir(&e.root, s)).unwrap().count(), 2);
    assert_eq!(db.with(|c| store::list(c, &e.root, s)).unwrap().len(), 2);
}

#[test]
fn the_same_file_picked_three_times_is_added_once() {
    use super::batch::add_files;
    let e = env();
    let db = shared_db();
    let s = db.with(|c| Ok(subject(c, "А"))).unwrap();
    let src = write(&e.src, "a.pdf", b"x");
    let r = add_files(&db, &e.root, s, Category::Other, &[src.clone(), src.clone(), src], MAX_FILE_BYTES).unwrap();
    assert_eq!(r.added.iter().map(|m| m.stored_name.clone().unwrap()).collect::<Vec<_>>(), ["a.pdf"]);
    assert_eq!(r.duplicates.len(), 2);
    assert!(r.duplicates.iter().all(|d| d.existing.title == "a" && d.name == "a.pdf"));
    assert_eq!(fs::read_dir(subject_dir(&e.root, s)).unwrap().count(), 1, "the extra copies were deleted");
}

#[test]
fn a_batch_for_an_unknown_subject_fails_at_once_and_creates_nothing() {
    use super::batch::add_files;
    let e = env();
    let db = shared_db();
    let src = write(&e.src, "a.pdf", b"x");
    assert!(matches!(add_files(&db, &e.root, 999, Category::Other, &[src], MAX_FILE_BYTES), Err(AppError::NotFound)));
    assert!(!e.root.exists());
    // an empty selection is an empty report
    let s = db.with(|c| Ok(subject(c, "А"))).unwrap();
    let r = add_files(&db, &e.root, s, Category::Other, &[], MAX_FILE_BYTES).unwrap();
    assert!(r.added.is_empty() && r.failed.is_empty());
}

// ---------- duplicates ----------

const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

fn hash_of(c: &Connection, id: i64) -> Option<String> {
    c.query_row("SELECT content_hash FROM materials WHERE id = ?1", [id], |r| r.get(0)).unwrap()
}

#[test]
fn the_hash_is_computed_while_copying_and_is_a_real_sha256() {
    use sha2::{Digest, Sha256};
    let e = env();
    let abc = write(&e.src, "abc.txt", b"abc");
    assert_eq!(copy_into(&abc, &e.root, 1, &none(), 100).unwrap().content_hash, ABC_SHA256);
    // a file bigger than the copy buffer
    let data: Vec<u8> = (0..2 * 1024 * 1024 + 123).map(|i| (i * 7 % 253) as u8).collect();
    let big = write(&e.src, "big.bin", &data);
    let stored = copy_into(&big, &e.root, 1, &none(), MAX_FILE_BYTES).unwrap();
    let expected: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(stored.content_hash, expected);
    // hashing a stored file later gives the same value
    assert_eq!(super::storage::hash_file(&e.root, 1, &stored.stored_name).unwrap(), expected);
    assert!(matches!(super::storage::hash_file(&e.root, 1, "../x"), Err(MaterialError::Unsafe)));
    assert!(matches!(super::storage::hash_file(&e.root, 1, "nope.bin"), Err(MaterialError::Missing)));
}

#[test]
fn a_duplicate_in_another_category_with_another_name_is_not_added() {
    let e = env();
    let c = test_conn();
    let s = subject(&c, "А");
    let original = write(&e.src, "Лекція 1.pdf", b"the same bytes");
    let first = add_titled(&c, &e.root, s, &original, Category::Lecture, "Лекція 1", 100);
    assert!(hash_of(&c, first.id).is_some(), "new materials get their hash right away");

    // same content, different name, picked for another category
    let renamed = write(&e.src.join("downloads"), "scan_0042.pdf", b"the same bytes");
    match store::add_file_default(&c, &e.root, s, &renamed, Category::Lab).unwrap() {
        store::Added::Duplicate(existing) => {
            assert_eq!((existing.id, existing.title.as_str(), existing.category), (first.id, "Лекція 1", Category::Lecture));
        }
        other => panic!("{other:?}"),
    }
    // nothing was kept: no record and no second copy on disk
    assert_eq!(store::list(&c, &e.root, s).unwrap().len(), 1);
    assert_eq!(fs::read_dir(subject_dir(&e.root, s)).unwrap().count(), 1);
}

#[test]
fn another_subject_may_hold_the_same_content() {
    let e = env();
    let c = test_conn();
    let (a, b) = (subject(&c, "А"), subject(&c, "Б"));
    let src = write(&e.src, "a.pdf", b"shared");
    add_default(&c, &e.root, a, &src, Category::Lecture);
    add_default(&c, &e.root, b, &src, Category::Lecture); // not a duplicate: duplicates are per subject
    assert_eq!(store::summary(&c, b).unwrap().files, 1);
}

#[test]
fn same_size_but_different_content_is_not_a_duplicate() {
    let e = env();
    let c = test_conn();
    let s = subject(&c, "А");
    add_default(&c, &e.root, s, &write(&e.src, "a.pdf", b"AAAA"), Category::Other);
    let b = add_default(&c, &e.root, s, &write(&e.src.join("x"), "b.pdf", b"BBBB"), Category::Other);
    assert_eq!(b.stored_name.as_deref(), Some("b.pdf"));
    // and an empty file is a duplicate of another empty file, like any other content
    add_default(&c, &e.root, s, &write(&e.src, "e1.txt", b""), Category::Other);
    assert!(store::add_file_default(&c, &e.root, s, &write(&e.src, "e2.txt", b""), Category::Other).unwrap().is_duplicate());
}

/// An older record without a hash, as it was before migration 0007.
fn legacy_record(c: &Connection, root: &Path, src_dir: &Path, subject_id: i64, name: &str, content: &[u8]) -> i64 {
    let dir = subject_dir(root, subject_id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(name), content).unwrap();
    c.execute(
        "INSERT INTO materials (subject_id, kind, title, category, stored_name, size, added_at) VALUES (?1, 'file', ?2, 'lecture', ?3, ?4, 'then')",
        rusqlite::params![subject_id, name, name, content.len() as i64],
    )
    .unwrap();
    let _ = src_dir;
    c.last_insert_rowid()
}

#[test]
fn records_without_a_hash_are_hashed_lazily_the_first_time_they_are_compared() {
    let e = env();
    let c = test_conn();
    let s = subject(&c, "А");
    let same = legacy_record(&c, &e.root, &e.src, s, "old-same.pdf", b"abc");
    let same_size_other = legacy_record(&c, &e.root, &e.src, s, "old-other.pdf", b"xyz");
    let other_size = legacy_record(&c, &e.root, &e.src, s, "old-long.pdf", b"a much longer file");
    let vanished = legacy_record(&c, &e.root, &e.src, s, "old-gone.pdf", b"qqq");
    fs::remove_file(subject_dir(&e.root, s).join("old-gone.pdf")).unwrap();
    for id in [same, same_size_other, other_size, vanished] {
        assert_eq!(hash_of(&c, id), None);
    }

    // a new 3-byte file with the content of the first old record is found as its duplicate
    let fresh = write(&e.src, "fresh.pdf", b"abc");
    match store::add_file_default(&c, &e.root, s, &fresh, Category::Lab).unwrap() {
        store::Added::Duplicate(d) => assert_eq!(d.id, same),
        other => panic!("{other:?}"),
    }
    // the search stops at the first match: only that record was read (and now has its hash)
    assert_eq!(hash_of(&c, same).as_deref(), Some(ABC_SHA256));
    assert_eq!(hash_of(&c, same_size_other), None);
    assert_eq!(hash_of(&c, other_size), None);
    assert_eq!(hash_of(&c, vanished), None, "a record whose copy vanished can not be hashed — and does not break the check");

    // the saved hash is used next time (the old file's copy is no longer needed for the comparison)
    fs::remove_file(subject_dir(&e.root, s).join("old-same.pdf")).unwrap();
    assert!(store::add_file_default(&c, &e.root, s, &write(&e.src.join("again"), "again.pdf", b"abc"), Category::Lab).unwrap().is_duplicate());
    // a file that differs from all of them is added
    let new = add_default(&c, &e.root, s, &write(&e.src, "new.pdf", b"qqq"), Category::Lab); // same size as the vanished record
    assert_eq!(new.stored_name.as_deref(), Some("new.pdf"));
    // this check went through every same-size record: the readable one was hashed, the other size never
    assert!(hash_of(&c, same_size_other).is_some());
    assert_eq!(hash_of(&c, other_size), None);
    assert_eq!(hash_of(&c, vanished), None);
}

#[test]
fn a_mixed_batch_reports_added_duplicates_and_refusals_separately() {
    use super::batch::add_files;
    let e = env();
    let db = shared_db();
    let s = db.with(|c| Ok(subject(c, "А"))).unwrap();
    let existing = write(&e.src, "Лекція 1.pdf", b"lecture one");
    db.with(|c| Ok(add_titled(c, &e.root, s, &existing, Category::Lecture, "Лекція 1", 100))).unwrap();

    let a = write(&e.src.join("new"), "A.pdf", b"content A");
    let dup_of_existing = write(&e.src.join("dl"), "copy of lecture.pdf", b"lecture one");
    let b = write(&e.src.join("new"), "B.pdf", b"content B");
    let exe = write(&e.src, "setup.exe", b"MZ");
    let dup_of_a = write(&e.src.join("dl"), "A again.pdf", b"content A");
    let big = write(&e.src, "huge.mp4", &[1u8; 40]);

    let paths = vec![a, dup_of_existing, b, exe, dup_of_a, big];
    let r = add_files(&db, &e.root, s, Category::Practice, &paths, 20).unwrap();
    assert_eq!(r.added.iter().map(|m| m.title.as_str()).collect::<Vec<_>>(), ["A", "B"]);
    assert!(r.added.iter().all(|m| m.category == Category::Practice));
    let dups: Vec<_> = r.duplicates.iter().map(|d| (d.name.as_str(), d.existing.title.as_str(), d.existing.category)).collect();
    assert_eq!(dups, [("copy of lecture.pdf", "Лекція 1", Category::Lecture), ("A again.pdf", "A", Category::Practice)]);
    let failed: Vec<_> = r.failed.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(failed, ["setup.exe", "huge.mp4"]);
    // exactly three files are stored: the old one and the two new ones
    assert_eq!(fs::read_dir(subject_dir(&e.root, s)).unwrap().count(), 3);
    assert_eq!(db.with(|c| store::list(c, &e.root, s)).unwrap().len(), 3);
}

#[test]
fn the_same_link_is_a_duplicate_within_a_subject() {
    let e = env();
    let c = test_conn();
    let (s, other) = (subject(&c, "А"), subject(&c, "Б"));
    let first = add_link_new(&c, &e.root, s, "Moodle", Category::Lecture, "https://moodle.kpi.ua/course/1");
    for same in [
        "https://moodle.kpi.ua/course/1", "  https://moodle.kpi.ua/course/1  ", "HTTPS://Moodle.KPI.ua/course/1",
        "https://moodle.kpi.ua:443/course/1",
    ] {
        match store::add_link(&c, &e.root, s, "Інша назва", Category::Lab, same).unwrap() {
            store::Added::Duplicate(d) => assert_eq!((d.id, d.category), (first.id, Category::Lecture), "{same}"),
            other => panic!("{same}: {other:?}"),
        }
    }
    // a different address (path or query) is another link, and another subject may have the same one
    add_link_new(&c, &e.root, s, "Курс 2", Category::Lecture, "https://moodle.kpi.ua/course/2");
    add_link_new(&c, &e.root, s, "З параметром", Category::Lecture, "https://moodle.kpi.ua/course/1?x=1");
    add_link_new(&c, &e.root, other, "Moodle", Category::Lecture, "https://moodle.kpi.ua/course/1");
    assert_eq!(store::summary(&c, s).unwrap().links, 3);
    // a bare host and the same host with a slash are one address
    add_link_new(&c, &e.root, s, "Сайт", Category::Other, "https://example.com");
    assert!(store::add_link(&c, &e.root, s, "x", Category::Other, "https://example.com/").unwrap().is_duplicate());
}

#[test]
fn a_file_and_a_link_never_count_as_duplicates_of_each_other() {
    let e = env();
    let c = test_conn();
    let s = subject(&c, "А");
    add_default(&c, &e.root, s, &write(&e.src, "a.txt", b"https://example.com"), Category::Other);
    assert!(!store::add_link(&c, &e.root, s, "t", Category::Other, "https://example.com").unwrap().is_duplicate());
}
