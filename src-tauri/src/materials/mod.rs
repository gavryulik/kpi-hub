#![allow(dead_code)] // used by the material commands and the «Матеріали» tab (next steps)

//! Materials: files and links attached to a subject.
//!
//! Files are *copied* into the app's data folder (`materials/<subject_id>/`), never referenced by
//! their original path. The database keeps only metadata. Everything that touches the file system
//! goes through `storage`, which accepts nothing but plain file names inside the subject's folder.

pub mod batch;
pub mod links;
pub mod names;
pub mod storage;
pub mod store;

use crate::{error::AppError, grading::fmt_num};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Largest file that may be added.
pub const MAX_FILE_BYTES: u64 = 500 * 1024 * 1024;
pub const MAX_TITLE_CHARS: usize = 200;
/// Longest file name we create (extension included) — keeps Windows paths short enough.
pub const MAX_NAME_CHARS: usize = 120;
pub const MAX_URL_LEN: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    File,
    Link,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::File => "file",
            Kind::Link => "link",
        }
    }
    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "file" => Some(Kind::File),
            "link" => Some(Kind::Link),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Lecture,
    Practice,
    Lab,
    Other,
}

impl Category {
    /// Display order of the groups.
    pub const ALL: [Category; 4] = [Category::Lecture, Category::Practice, Category::Lab, Category::Other];

    pub fn as_str(self) -> &'static str {
        match self {
            Category::Lecture => "lecture",
            Category::Practice => "practice",
            Category::Lab => "lab",
            Category::Other => "other",
        }
    }
    pub fn parse(s: &str) -> Option<Category> {
        Category::ALL.into_iter().find(|c| c.as_str() == s)
    }
    pub fn rank(self) -> usize {
        Category::ALL.iter().position(|c| *c == self).unwrap()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Material {
    pub id: i64,
    pub subject_id: i64,
    pub kind: Kind,
    pub title: String,
    pub category: Category,
    pub stored_name: Option<String>,
    pub url: Option<String>,
    pub size: Option<i64>,
    pub added_at: String,
    /// A file whose copy is no longer in the data folder (deleted by hand). Always false for links.
    pub missing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub files: u32,
    pub links: u32,
    /// Bytes of all the subject's files.
    pub total_size: i64,
}

/// Root of all materials: `<app data>/materials`.
pub fn materials_root(data_dir: &Path) -> PathBuf {
    data_dir.join("materials")
}

#[derive(Debug, thiserror::Error)]
pub enum MaterialError {
    #[error("file too large: {size} bytes, limit {max}")]
    TooLarge { size: u64, max: u64 },
    #[error("blocked file type: .{0}")]
    Blocked(String),
    #[error("not a regular file")]
    NotAFile,
    #[error("cannot read the source file: {0}")]
    SourceUnreadable(std::io::Error),
    #[error("invalid link")]
    InvalidUrl,
    #[error("empty title")]
    EmptyTitle,
    #[error("title too long")]
    TitleTooLong,
    #[error("the file is missing from the data folder")]
    Missing,
    #[error("unsafe path")]
    Unsafe,
    #[error("unknown category or kind")]
    BadValue,
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// Megabytes for messages. The file size is rounded *up* to two decimals so that a file that is
/// one byte over the limit never reads as «500 МБ, максимум 500 МБ».
fn mb(bytes: u64) -> String {
    fmt_num((bytes as f64 / (1024.0 * 1024.0) * 100.0).ceil() / 100.0)
}

impl From<MaterialError> for AppError {
    /// Plain Ukrainian explanations; technical detail stays in the log.
    fn from(e: MaterialError) -> AppError {
        match e {
            MaterialError::TooLarge { size, max } => {
                AppError::Rejected(format!("Файл завеликий ({} МБ, максимум {} МБ).", mb(size), mb(max)))
            }
            MaterialError::Blocked(ext) => AppError::Rejected(format!(
                "Файли типу .{ext} не додаються: застосунок не відкриває виконувані файли."
            )),
            MaterialError::NotAFile => AppError::Rejected("Це не файл. Виберіть файл, а не папку.".into()),
            MaterialError::SourceUnreadable(_) => AppError::Rejected("Не вдалося прочитати файл. Перевірте, чи він доступний.".into()),
            MaterialError::InvalidUrl => AppError::Rejected("Посилання має починатися з http:// або https:// і бути коректним.".into()),
            MaterialError::EmptyTitle => AppError::Rejected("Вкажіть назву.".into()),
            MaterialError::TitleTooLong => {
                AppError::Rejected(format!("Назва задовга (максимум {MAX_TITLE_CHARS} символів)."))
            }
            MaterialError::Missing => AppError::Rejected("Файл не знайдено в папці даних застосунку.".into()),
            MaterialError::Unsafe => AppError::Rejected("Недопустимий шлях до файлу.".into()),
            MaterialError::BadValue => AppError::Invalid("unknown category or kind".into()),
            MaterialError::Io(e) => AppError::Io(e),
        }
    }
}

#[cfg(test)]
mod tests;
