//! Adding several files in one go (the user picks many in the system dialog).
//! The database is locked only for the short steps, never while a big file is being copied.

use super::{names, storage, store, Category, Material};
use crate::{db::Db, error::AppResult};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    /// File name as the user knows it.
    pub name: String,
    /// Why it was not added (Ukrainian).
    pub message: String,
}

/// A picked file that was not added because the subject already has a file with the same content.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Duplicate {
    /// File name of the picked file.
    pub name: String,
    /// The material that is already there (any category).
    pub existing: Material,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddReport {
    /// The user closed the dialog without choosing anything.
    pub cancelled: bool,
    pub added: Vec<Material>,
    /// Skipped because the same content is already in the subject.
    pub duplicates: Vec<Duplicate>,
    pub failed: Vec<Failure>,
}

enum Outcome {
    Added(Material),
    Duplicate(Material),
}

/// Copies every file into the subject's folder and records it. A file that can not be added
/// (blocked type, too large, unreadable, …) is reported and does not stop the others. A file whose
/// content (size + SHA-256, hashed while copying) is already in the subject — in any category — is
/// not kept: its fresh copy is deleted and it is reported as a duplicate.
pub fn add_files(
    db: &Db,
    root: &Path,
    subject_id: i64,
    category: Category,
    paths: &[PathBuf],
    max_bytes: u64,
) -> AppResult<AddReport> {
    db.with(|c| store::ensure_subject(c, subject_id))?; // an unknown subject fails at once
    let mut report = AddReport::default();
    for path in paths {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let attempt = (|| -> AppResult<Outcome> {
            // names already used by earlier files of this very batch are in the database by now
            let taken = db.with(|c| store::stored_names_lower(c, subject_id))?;
            let stored = storage::copy_into(path, root, subject_id, &taken, max_bytes)?;
            let title = names::default_title(&stored.original_name);
            // The comparison runs under the database lock; it only reads files of exactly the same
            // size that were added before hashes existed (once each), so it is short.
            let result = db.with(|c| {
                if let Some(existing) = store::find_file_duplicate(c, root, subject_id, stored.size, &stored.content_hash)? {
                    return Ok(Outcome::Duplicate(existing));
                }
                store::add_file_record(c, root, subject_id, &title, category, &stored.stored_name, stored.size, &stored.content_hash)
                    .map(Outcome::Added)
            });
            if !matches!(result, Ok(Outcome::Added(_))) {
                let _ = storage::remove_file(root, subject_id, &stored.stored_name); // no copy without a record
            }
            result
        })();
        match attempt {
            Ok(Outcome::Added(m)) => report.added.push(m),
            Ok(Outcome::Duplicate(existing)) => report.duplicates.push(Duplicate { name, existing }),
            Err(e) => {
                log::warn!("material not added ({name}): {e}");
                report.failed.push(Failure { name, message: e.user_message() });
            }
        }
    }
    Ok(report)
}
