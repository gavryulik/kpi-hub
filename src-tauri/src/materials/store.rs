//! Material records in the database, plus the orchestration that keeps files and rows in step.

use super::{links, names, storage, Category, Kind, Material, MaterialError, Summary, MAX_FILE_BYTES, MAX_TITLE_CHARS};
use crate::{
    commands::subjects,
    db::now_iso,
    error::{AppError, AppResult},
};
use rusqlite::{params, Connection, Row};
use std::{collections::HashSet, path::Path};

const COLS: &str = "id, subject_id, kind, title, category, stored_name, url, size, added_at";

/// Result of adding a material: a new record, or the existing one it duplicates (nothing was added).
#[derive(Debug, Clone, PartialEq)]
pub enum Added {
    New(Material),
    Duplicate(Material),
}

impl Added {
    pub fn material(&self) -> &Material {
        match self {
            Added::New(m) | Added::Duplicate(m) => m,
        }
    }
    pub fn is_duplicate(&self) -> bool {
        matches!(self, Added::Duplicate(_))
    }
}

fn row(root: &Path, r: &Row) -> rusqlite::Result<Material> {
    let kind_s: String = r.get(2)?;
    let cat_s: String = r.get(4)?;
    let bad = |i: usize, what: &str| {
        rusqlite::Error::FromSqlConversionFailure(i, rusqlite::types::Type::Text, format!("unknown {what}").into())
    };
    let kind = Kind::parse(&kind_s).ok_or_else(|| bad(2, "kind"))?;
    let category = Category::parse(&cat_s).ok_or_else(|| bad(4, "category"))?;
    let subject_id: i64 = r.get(1)?;
    let stored_name: Option<String> = r.get(5)?;
    let missing = match (&kind, &stored_name) {
        (Kind::File, Some(n)) => !storage::file_exists(root, subject_id, n),
        _ => false,
    };
    Ok(Material {
        id: r.get(0)?,
        subject_id,
        kind,
        title: r.get(3)?,
        category,
        stored_name,
        url: r.get(6)?,
        size: r.get(7)?,
        added_at: r.get(8)?,
        missing,
    })
}

pub fn clean_title(raw: &str) -> Result<String, MaterialError> {
    let t = raw.trim();
    if t.is_empty() {
        return Err(MaterialError::EmptyTitle);
    }
    if t.chars().count() > MAX_TITLE_CHARS {
        return Err(MaterialError::TitleTooLong);
    }
    Ok(t.to_string())
}

pub fn get(c: &Connection, root: &Path, id: i64) -> AppResult<Material> {
    c.query_row(&format!("SELECT {COLS} FROM materials WHERE id = ?1"), [id], |r| row(root, r))
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => AppError::NotFound,
            e => e.into(),
        })
}

/// All materials of a subject, grouped order: by category (lecture, practice, lab, other), then by title.
pub fn list(c: &Connection, root: &Path, subject_id: i64) -> AppResult<Vec<Material>> {
    let mut st = c.prepare(&format!("SELECT {COLS} FROM materials WHERE subject_id = ?1"))?;
    let mut items = st.query_map([subject_id], |r| row(root, r))?.collect::<Result<Vec<_>, _>>()?;
    items.sort_by(|a, b| {
        (a.category.rank(), a.title.to_lowercase(), a.id).cmp(&(b.category.rank(), b.title.to_lowercase(), b.id))
    });
    Ok(items)
}

pub fn summary(c: &Connection, subject_id: i64) -> AppResult<Summary> {
    let (files, links, size): (i64, i64, i64) = c.query_row(
        "SELECT COALESCE(SUM(kind = 'file'), 0), COALESCE(SUM(kind = 'link'), 0), COALESCE(SUM(size), 0)
         FROM materials WHERE subject_id = ?1",
        [subject_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok(Summary { files: files as u32, links: links as u32, total_size: size })
}

/// Names already recorded for the subject, lowercase — input for `storage::copy_into`.
pub fn stored_names_lower(c: &Connection, subject_id: i64) -> AppResult<HashSet<String>> {
    let mut st = c.prepare("SELECT stored_name FROM materials WHERE subject_id = ?1 AND stored_name IS NOT NULL")?;
    let names = st
        .query_map([subject_id], |r| r.get::<_, String>(0))?
        .map(|n| n.map(|n| n.to_lowercase()))
        .collect::<Result<HashSet<_>, _>>()?;
    Ok(names)
}

pub fn ensure_subject(c: &Connection, subject_id: i64) -> AppResult<()> {
    crate::archive::ensure_active(c, subject_id)?;
    subjects::get_db(c, subject_id).map(|_| ())
}

/// Records a file that is already stored (with the SHA-256 computed while it was copied).
pub fn add_file_record(
    c: &Connection,
    root: &Path,
    subject_id: i64,
    title: &str,
    category: Category,
    stored_name: &str,
    size: u64,
    content_hash: &str,
) -> AppResult<Material> {
    let title = clean_title(title)?;
    c.execute(
        "INSERT INTO materials (subject_id, kind, title, category, stored_name, size, added_at, content_hash)
         VALUES (?1, 'file', ?2, ?3, ?4, ?5, ?6, ?7)",
        params![subject_id, title, category.as_str(), stored_name, size as i64, now_iso(), content_hash],
    )?;
    get(c, root, c.last_insert_rowid())
}

/// A stored file of the subject with the same size as a new one — a possible duplicate.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub id: i64,
    pub stored_name: String,
    pub hash: Option<String>,
}

/// Files of the subject (any category) that have exactly `size` bytes.
pub fn duplicate_candidates(c: &Connection, subject_id: i64, size: u64) -> AppResult<Vec<Candidate>> {
    let mut st = c.prepare(
        "SELECT id, stored_name, content_hash FROM materials
         WHERE subject_id = ?1 AND kind = 'file' AND size = ?2 ORDER BY id",
    )?;
    let rows = st
        .query_map(params![subject_id, size as i64], |r| {
            Ok(Candidate { id: r.get(0)?, stored_name: r.get(1)?, hash: r.get(2)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn remember_hash(c: &Connection, id: i64, hash: &str) -> AppResult<()> {
    c.execute("UPDATE materials SET content_hash = ?1 WHERE id = ?2", params![hash, id])?;
    Ok(())
}

/// The existing file of this subject with the same content (size + SHA-256), whatever its name or
/// category. Only files of the same size are looked at; one that has no hash yet (added before hashes
/// existed) is hashed now and the hash is saved, so each old file is read at most once. A record whose
/// copy has vanished can not be hashed and is skipped.
pub fn find_file_duplicate(c: &Connection, root: &Path, subject_id: i64, size: u64, hash: &str) -> AppResult<Option<Material>> {
    for cand in duplicate_candidates(c, subject_id, size)? {
        let candidate_hash = match cand.hash {
            Some(h) => h,
            None => match storage::hash_file(root, subject_id, &cand.stored_name) {
                Ok(h) => {
                    remember_hash(c, cand.id, &h)?;
                    h
                }
                Err(_) => continue,
            },
        };
        if candidate_hash == hash {
            return get(c, root, cand.id).map(Some);
        }
    }
    Ok(None)
}

/// The same address is the same link: compared in the normalised form the URL parser produces
/// (host case, default port, a missing trailing slash).
fn link_key(url: &str) -> String {
    url::Url::parse(url).map(|u| u.to_string()).unwrap_or_else(|_| url.to_string())
}

pub fn find_link_duplicate(c: &Connection, root: &Path, subject_id: i64, url: &str) -> AppResult<Option<Material>> {
    let key = link_key(url);
    let mut st = c.prepare("SELECT id, url FROM materials WHERE subject_id = ?1 AND kind = 'link' ORDER BY id")?;
    let rows = st
        .query_map([subject_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    match rows.into_iter().find(|(_, u)| link_key(u) == key) {
        Some((id, _)) => get(c, root, id).map(Some),
        None => Ok(None),
    }
}

pub fn add_link(c: &Connection, root: &Path, subject_id: i64, title: &str, category: Category, url: &str) -> AppResult<Added> {
    ensure_subject(c, subject_id)?;
    let url = links::validate_url(url)?;
    if let Some(existing) = find_link_duplicate(c, root, subject_id, &url)? {
        return Ok(Added::Duplicate(existing));
    }
    let title = if title.trim().is_empty() { links::default_title(&url) } else { title.to_string() };
    let title = clean_title(&title)?;
    c.execute(
        "INSERT INTO materials (subject_id, kind, title, category, url, added_at) VALUES (?1, 'link', ?2, ?3, ?4, ?5)",
        params![subject_id, title, category.as_str(), url, now_iso()],
    )?;
    get(c, root, c.last_insert_rowid()).map(Added::New)
}

/// Copy + duplicate check + record in one go (the commands do the same in separate steps so the
/// database is not locked while a big file is copied). A file whose content is already in the
/// subject is not kept: the fresh copy is removed and the existing material is returned.
pub fn add_file(
    c: &Connection,
    root: &Path,
    subject_id: i64,
    src: &Path,
    category: Category,
    title: Option<&str>,
    max_bytes: u64,
) -> AppResult<Added> {
    ensure_subject(c, subject_id)?;
    let taken = stored_names_lower(c, subject_id)?;
    let stored = storage::copy_into(src, root, subject_id, &taken, max_bytes)?;
    let discard = || {
        let _ = storage::remove_file(root, subject_id, &stored.stored_name); // no orphan copy without a record
    };
    match find_file_duplicate(c, root, subject_id, stored.size, &stored.content_hash) {
        Ok(Some(existing)) => {
            discard();
            return Ok(Added::Duplicate(existing));
        }
        Ok(None) => {}
        Err(e) => {
            discard();
            return Err(e);
        }
    }
    let title = match title.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => t.to_string(),
        None => names::default_title(&stored.original_name),
    };
    add_file_record(c, root, subject_id, &title, category, &stored.stored_name, stored.size, &stored.content_hash)
        .inspect_err(|_| discard())
        .map(Added::New)
}

/// Default size limit variant used by the app.
pub fn add_file_default(c: &Connection, root: &Path, subject_id: i64, src: &Path, category: Category) -> AppResult<Added> {
    add_file(c, root, subject_id, src, category, None, MAX_FILE_BYTES)
}

/// Changes the name shown in the app (the file on disk keeps its name).
pub fn rename(c: &Connection, root: &Path, id: i64, title: &str) -> AppResult<Material> {
    crate::archive::ensure_active_of(c, "materials", id)?;
    let title = clean_title(title)?;
    if c.execute("UPDATE materials SET title = ?1 WHERE id = ?2", params![title, id])? == 0 {
        return Err(AppError::NotFound);
    }
    get(c, root, id)
}

pub fn set_category(c: &Connection, root: &Path, id: i64, category: Category) -> AppResult<Material> {
    crate::archive::ensure_active_of(c, "materials", id)?;
    if c.execute("UPDATE materials SET category = ?1 WHERE id = ?2", params![category.as_str(), id])? == 0 {
        return Err(AppError::NotFound);
    }
    get(c, root, id)
}

/// Deletes the copy of a file and then the record. If the copy can not be removed (permissions),
/// the record stays so the user can try again.
pub fn delete(c: &Connection, root: &Path, id: i64) -> AppResult<()> {
    crate::archive::ensure_active_of(c, "materials", id)?;
    let m = get(c, root, id)?;
    if let (Kind::File, Some(name)) = (m.kind, &m.stored_name) {
        storage::remove_file(root, m.subject_id, name)?;
    }
    c.execute("DELETE FROM materials WHERE id = ?1", [id])?;
    Ok(())
}
