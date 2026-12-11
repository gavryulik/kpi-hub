//! Everything that touches the file system. Only plain file names inside
//! `materials/<subject_id>/` are ever accepted — callers never pass paths from the outside.

use super::{names, MaterialError};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

/// Read/write buffer for streaming copies and hashing (never the whole file in memory).
const BUF_BYTES: usize = 256 * 1024;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Streams `reader` into `writer` (if given), hashing every byte. Returns (bytes, SHA-256 hex).
fn stream(mut reader: impl Read, mut writer: Option<&mut dyn Write>) -> io::Result<(u64, String)> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; BUF_BYTES];
    let mut total = 0u64;
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        hasher.update(&buf[..n]);
        if let Some(w) = writer.as_mut() {
            w.write_all(&buf[..n])?;
        }
        total += n as u64;
    }
    Ok((total, hex(hasher.finalize().as_slice())))
}

/// SHA-256 (hex) of a stored file — used to give older materials a hash when they are first compared.
pub fn hash_file(root: &Path, subject_id: i64, stored_name: &str) -> Result<String, MaterialError> {
    let path = safe_file_path(root, subject_id, stored_name)?;
    Ok(stream(File::open(path)?, None)?.1)
}

pub fn subject_dir(root: &Path, subject_id: i64) -> PathBuf {
    root.join(subject_id.to_string())
}

/// Result of copying a file in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    /// Name inside the subject's folder (sanitized, unique).
    pub stored_name: String,
    pub size: u64,
    /// SHA-256 of the content (hex), computed while copying.
    pub content_hash: String,
    /// File name of the source, for the default title.
    pub original_name: String,
}

/// Creates the file under the first free name (`a.pdf`, `a (2).pdf`, …). `create_new` makes the claim
/// atomic, so an existing file is never overwritten — whatever `taken` (lowercase names already
/// recorded in the database) says.
fn claim_file(dir: &Path, name: &str, taken: &HashSet<String>) -> io::Result<(String, File)> {
    for cand in names::candidate_names(name).take(10_000) {
        if taken.contains(&cand.to_lowercase()) {
            continue;
        }
        match OpenOptions::new().write(true).create_new(true).open(dir.join(&cand)) {
            Ok(f) => return Ok((cand, f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free file name"))
}

/// Copies `src` into the subject's folder, streaming (the bytes never go through memory or the
/// webview). Refuses folders, blocked types and files over `max_bytes`; on any failure the
/// half-written copy is removed.
pub fn copy_into(
    src: &Path,
    root: &Path,
    subject_id: i64,
    taken: &HashSet<String>,
    max_bytes: u64,
) -> Result<Stored, MaterialError> {
    let original_name = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(ext) = names::blocked_extension(&original_name) {
        return Err(MaterialError::Blocked(ext));
    }
    let meta = fs::metadata(src).map_err(MaterialError::SourceUnreadable)?;
    if !meta.is_file() {
        return Err(MaterialError::NotAFile);
    }
    if meta.len() > max_bytes {
        return Err(MaterialError::TooLarge { size: meta.len(), max: max_bytes });
    }
    let source = File::open(src).map_err(MaterialError::SourceUnreadable)?;

    let dir = subject_dir(root, subject_id);
    fs::create_dir_all(&dir)?;
    let (stored_name, mut dest) = claim_file(&dir, &names::sanitize_file_name(&original_name), taken)?;
    let path = dir.join(&stored_name);

    // `take(max + 1)` also stops a file that keeps growing while it is being copied.
    let result = stream(source.take(max_bytes + 1), Some(&mut dest));
    drop(dest); // closed before a possible removal (Windows)
    match result {
        Ok((copied, content_hash)) if copied <= max_bytes => Ok(Stored { stored_name, size: copied, content_hash, original_name }),
        Ok((copied, _)) => {
            let _ = fs::remove_file(&path);
            Err(MaterialError::TooLarge { size: copied, max: max_bytes })
        }
        Err(e) => {
            let _ = fs::remove_file(&path);
            Err(MaterialError::Io(e))
        }
    }
}

/// The path of a stored file, after checking that it really is a regular file inside the materials
/// root: a plain name (no `..`, no separators), not a symlink, and — after resolving links in the
/// folders above it — still under the root. The returned path is the plain joined one (on Windows
/// `canonicalize` yields `\\?\…` paths that some programs refuse to open).
pub fn safe_file_path(root: &Path, subject_id: i64, stored_name: &str) -> Result<PathBuf, MaterialError> {
    if !names::is_plain_name(stored_name) {
        return Err(MaterialError::Unsafe);
    }
    let path = subject_dir(root, subject_id).join(stored_name);
    let meta = match fs::symlink_metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(MaterialError::Missing),
        Err(e) => return Err(MaterialError::Io(e)),
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(MaterialError::Unsafe);
    }
    let real_root = fs::canonicalize(root)?;
    let real_file = fs::canonicalize(&path)?;
    if !real_file.starts_with(&real_root) {
        return Err(MaterialError::Unsafe);
    }
    Ok(path)
}

/// Does the stored file exist (and is it a safe, regular file)?
pub fn file_exists(root: &Path, subject_id: i64, stored_name: &str) -> bool {
    safe_file_path(root, subject_id, stored_name).is_ok()
}

/// Deletes one stored file. A file that is already gone is fine.
pub fn remove_file(root: &Path, subject_id: i64, stored_name: &str) -> Result<(), MaterialError> {
    if !names::is_plain_name(stored_name) {
        return Err(MaterialError::Unsafe);
    }
    match fs::remove_file(subject_dir(root, subject_id).join(stored_name)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(MaterialError::Io(e)),
    }
}

/// Deletes the whole folder of a subject. The path is built from the numeric id only, so it can
/// never point outside the root.
pub fn remove_subject_dir(root: &Path, subject_id: i64) -> io::Result<()> {
    let dir = subject_dir(root, subject_id);
    match fs::remove_dir_all(&dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Reads at most `limit` bytes of a file (for tests and diagnostics).
pub fn read_prefix(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    File::open(path)?.take(limit).read_to_end(&mut buf)?;
    Ok(buf)
}
