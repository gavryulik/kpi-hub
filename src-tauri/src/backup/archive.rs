//! Making a copy and unpacking one. Everything is streamed.

use super::*;
use crate::{
    db::{migrations, now_iso},
    error::{AppError, AppResult},
    materials::{names, MAX_FILE_BYTES},
};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub entries: usize,
    pub total: u64,
    pub database: u64,
    pub file: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { entries: 50_000, total: 20 << 30, database: 1 << 30, file: MAX_FILE_BYTES }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    app: String,
    format: u32,
    created_at: String,
    schema: i64,
}

/// What the confirmation shows about a checked copy.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub created_at: String,
    pub subjects: i64,
    pub files: usize,
    pub bytes: u64,
}

fn schema_of(c: &Connection) -> rusqlite::Result<i64> {
    c.pragma_query_value(None, "user_version", |r| r.get(0))
}

/// A consistent copy of the live database (safe while the app is using it).
pub fn snapshot(c: &Connection, to: &Path) -> AppResult<()> {
    let _ = fs::remove_file(to);
    c.execute("VACUUM INTO ?1", [to.to_string_lossy()])?;
    Ok(())
}

/// The files that belong in a copy: plain files in `materials/<id>/`, no links and nothing the app
/// would refuse to add. `(name inside the zip, path, size)`.
fn material_files(data: &Path) -> io::Result<Vec<(String, PathBuf, u64)>> {
    let mut out = vec![];
    let Ok(subjects) = fs::read_dir(data.join(MATERIALS)) else { return Ok(out) };
    for dir in subjects {
        let dir = dir?;
        let id = dir.file_name().to_string_lossy().into_owned();
        if !dir.file_type()?.is_dir() || !is_id(&id) {
            continue;
        }
        for file in fs::read_dir(dir.path())? {
            let file = file?;
            let name = file.file_name().to_string_lossy().into_owned();
            if file.file_type()?.is_file() && is_material_name(&name) {
                out.push((format!("{MATERIALS}/{id}/{name}"), file.path(), file.metadata()?.len()));
            }
        }
    }
    out.sort();
    Ok(out)
}

fn is_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 18 && s.bytes().all(|b| b.is_ascii_digit())
}

fn is_material_name(name: &str) -> bool {
    names::is_plain_name(name)
        && !name.contains(':')
        && !name.chars().any(char::is_control)
        && name != ".DS_Store"
        && names::blocked_extension(name).is_none()
}

/// About how big the copy will be.
pub fn estimate(data: &Path) -> AppResult<u64> {
    let db = fs::metadata(data.join(DB_NAME)).map(|m| m.len()).unwrap_or(0);
    Ok(db + material_files(data)?.iter().map(|f| f.2).sum::<u64>())
}

/// Copies `from` to `to`, calling `step` with the size of every chunk.
fn pump(from: &mut impl Read, to: &mut impl Write, step: &mut dyn FnMut(u64)) -> io::Result<u64> {
    let mut buf = vec![0u8; 256 * 1024];
    let mut total = 0;
    loop {
        let n = match from.read(&mut buf) {
            Ok(0) => return Ok(total),
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        to.write_all(&buf[..n])?;
        total += n as u64;
        step(n as u64);
    }
}

fn zip_error(e: zip::result::ZipError) -> AppError {
    AppError::System(format!("zip: {e}"))
}

/// Writes the copy to `dest` (through a `.part` file: a failure leaves nothing behind).
/// `snapshot` is the database made by `snapshot`; `progress` gets (done, total) bytes.
pub fn create(data: &Path, snapshot: &Path, dest: &Path, progress: &mut dyn FnMut(u64, u64)) -> AppResult<u64> {
    let mut part = dest.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let result = write_zip(data, snapshot, &part, progress).and_then(|()| {
        fs::rename(&part, dest)?;
        Ok(fs::metadata(dest)?.len())
    });
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

fn write_zip(data: &Path, snapshot: &Path, dest: &Path, progress: &mut dyn FnMut(u64, u64)) -> AppResult<()> {
    let manifest = {
        let c = Connection::open_with_flags(snapshot, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        Manifest { app: APP_ID.into(), format: FORMAT, created_at: now_iso(), schema: schema_of(&c)? }
    };
    let files = material_files(data)?;
    let total = fs::metadata(snapshot)?.len() + files.iter().map(|f| f.2).sum::<u64>();
    let mut done = 0;
    let mut step = |n: u64| {
        done += n;
        progress(done, total);
    };
    let mut zip = ZipWriter::new(File::create(dest)?);
    let packed = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).large_file(true);
    // documents and pictures barely shrink: stored, so a big folder is quick
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored).large_file(true);
    zip.start_file(MANIFEST, packed).map_err(zip_error)?;
    zip.write_all(&serde_json::to_vec(&manifest)?)?;
    zip.start_file(DB_NAME, packed).map_err(zip_error)?;
    pump(&mut File::open(snapshot)?, &mut zip, &mut step)?;
    for (name, path, _) in files {
        // a material deleted while we were busy is simply not there any more
        let Ok(mut file) = File::open(&path) else { continue };
        zip.start_file(name, stored).map_err(zip_error)?;
        pump(&mut file, &mut zip, &mut step)?;
    }
    zip.finish().map_err(zip_error)?.sync_all()?;
    Ok(())
}

enum Entry {
    Manifest,
    Database,
    Material(String, String),
    /// A folder entry that other tools add; nothing to write.
    Folder,
}

/// Only the names we write ourselves are accepted: no `..`, absolute paths or backslashes can pass.
fn classify(name: &str) -> AppResult<Entry> {
    let parts: Vec<&str> = name.split('/').collect();
    match parts.as_slice() {
        [MANIFEST] => Ok(Entry::Manifest),
        [DB_NAME] => Ok(Entry::Database),
        [MATERIALS, ""] => Ok(Entry::Folder),
        [MATERIALS, id, ""] if is_id(id) => Ok(Entry::Folder),
        [MATERIALS, id, file] if is_id(id) && names::blocked_extension(file).is_some() => {
            Err(rejected(format!("У копії є виконуваний файл «{file}». Таку копію не відновлено.")))
        }
        [MATERIALS, id, ".DS_Store"] if is_id(id) => Ok(Entry::Folder),
        [MATERIALS, id, file] if is_id(id) && is_material_name(file) => Ok(Entry::Material(id.to_string(), file.to_string())),
        _ => Err(rejected("У копії є файли зі сторонніми шляхами. Таку копію не відновлено.")),
    }
}

fn not_a_copy() -> AppError {
    rejected("Це не резервна копія КПІ Хаб або файл пошкоджено.")
}

/// Unpacks the copy into `staging` (emptied first) and checks it. Nothing else is touched;
/// on any failure the staging folder is removed.
pub fn unpack(zip: &Path, staging: &Path, limits: Limits) -> AppResult<Info> {
    let result = unpack_into(zip, staging, limits);
    if result.is_err() {
        let _ = fs::remove_dir_all(staging);
    }
    result
}

fn unpack_into(zip: &Path, staging: &Path, limits: Limits) -> AppResult<Info> {
    let _ = fs::remove_dir_all(staging);
    fs::create_dir_all(staging.join(MATERIALS))?;
    let mut archive = ZipArchive::new(File::open(zip)?).map_err(|_| not_a_copy())?;
    if archive.len() > limits.entries {
        return Err(rejected("У копії забагато файлів."));
    }
    let too_big = || rejected("Копія завелика або пошкоджена.");
    let (mut manifest, mut database, mut files, mut bytes) = (None, false, 0, 0u64);
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|_| not_a_copy())?;
        if entry.is_symlink() {
            return Err(rejected("У копії є символьні посилання. Таку копію не відновлено."));
        }
        let name = entry.name().map_err(|_| not_a_copy())?.into_owned();
        let (target, cap) = match classify(&name)? {
            Entry::Folder => continue,
            Entry::Manifest => {
                let mut text = String::new();
                (&mut entry).take(64 * 1024).read_to_string(&mut text).map_err(|_| not_a_copy())?;
                manifest = Some(serde_json::from_str::<Manifest>(&text).map_err(|_| not_a_copy())?);
                continue;
            }
            Entry::Database => {
                database = true;
                (staging.join(DB_NAME), limits.database)
            }
            Entry::Material(id, file) => {
                files += 1;
                let dir = staging.join(MATERIALS).join(id);
                fs::create_dir_all(&dir)?;
                (dir.join(file), limits.file)
            }
        };
        let cap = cap.min(limits.total - bytes);
        // `create_new`: two entries can not overwrite one another (names differing in case included)
        let mut out = File::options().write(true).create_new(true).open(target).map_err(|_| not_a_copy())?;
        // the real size is counted, whatever the archive claims
        let written = pump(&mut (&mut entry).take(cap + 1), &mut out, &mut |_| {}).map_err(|_| not_a_copy())?;
        if written > cap {
            return Err(too_big());
        }
        bytes += written;
    }

    let manifest = manifest.filter(|m| m.app == APP_ID).ok_or_else(not_a_copy)?;
    if !database {
        return Err(rejected("У копії немає бази даних."));
    }
    let newer = || rejected("Копію зроблено новішою версією КПІ Хаб. Оновіть застосунок і спробуйте ще раз.");
    if manifest.format > FORMAT {
        return Err(newer());
    }
    let subjects = check_database(&staging.join(DB_NAME), &staging.join("check.db"), newer)?;
    Ok(Info { created_at: manifest.created_at, subjects, files, bytes })
}

/// The schema must be ours and not newer; an older one is tried out on a throwaway copy, so that a
/// database that can not be migrated is refused now and not at the next start.
fn check_database(db: &Path, trial: &Path, newer: impl Fn() -> AppError) -> AppResult<i64> {
    let broken = |_| rejected("Базу даних у копії пошкоджено.");
    let c = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(broken)?;
    let ok: String = c.query_row("PRAGMA quick_check", [], |r| r.get(0)).map_err(broken)?;
    if ok != "ok" {
        return Err(rejected("Базу даних у копії пошкоджено."));
    }
    let version = schema_of(&c).map_err(broken)?;
    if version > migrations::latest() {
        return Err(newer());
    }
    if version < 1 {
        return Err(not_a_copy());
    }
    let subjects = c.query_row("SELECT COUNT(*) FROM subjects", [], |r| r.get(0)).map_err(|_| not_a_copy())?;
    c.query_row("SELECT COUNT(*) FROM settings", [], |r| r.get::<_, i64>(0)).map_err(|_| not_a_copy())?;
    drop(c);

    fs::copy(db, trial)?;
    let tried = crate::db::open(trial).map(drop);
    let _ = fs::remove_file(trial);
    tried.map_err(|e| {
        log::error!("migrating the copy failed: {e}");
        rejected("Базу даних із копії не вдалося оновити до поточної версії.")
    })?;
    Ok(subjects)
}

/// Names of the copies made automatically: before a restore and before a group change.
pub const BEFORE_RESTORE: &str = "before-restore";
pub const BEFORE_GROUP_CHANGE: &str = "before-group-change";

/// Copies made automatically: keeps the newest few of each kind.
pub fn prune_safety(dir: &Path) -> io::Result<()> {
    for prefix in [BEFORE_RESTORE, BEFORE_GROUP_CHANGE] {
        let mut ours: Vec<PathBuf> = fs::read_dir(dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.file_name().is_some_and(|n| {
                let n = n.to_string_lossy();
                n.starts_with(&format!("{prefix}-")) && n.ends_with(".zip")
            }))
            .collect();
        ours.sort(); // the names start with the date and time
        for old in ours.iter().rev().skip(SAFETY_KEPT) {
            fs::remove_file(old)?;
        }
    }
    Ok(())
}

/// A full copy into `<data>/backups/<prefix>-<date-time>.zip` (the same zip as «Резервна копія»).
/// Must run outside a transaction: the snapshot is `VACUUM INTO`.
pub fn safety_copy(c: &Connection, data: &Path, prefix: &str) -> AppResult<PathBuf> {
    let dir = data.join(super::SAFETY);
    fs::create_dir_all(&dir)?;
    let now = chrono::Utc::now().with_timezone(&chrono_tz::Europe::Kyiv).format("%Y-%m-%d-%H%M%S");
    let dest = dir.join(format!("{prefix}-{now}.zip"));
    let snap = data.join("snapshot.tmp");
    snapshot(c, &snap)?;
    let result = create(data, &snap, &dest, &mut |_, _| {});
    let _ = fs::remove_file(&snap);
    result?;
    prune_safety(&dir)?;
    Ok(dest)
}
