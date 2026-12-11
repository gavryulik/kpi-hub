//! «Резервна копія»: one zip with the database and the materials, and the way back.
//!
//! Layout: `manifest.json`, `kpi-hub.db`, `materials/<subject_id>/<file>`. A restore is first
//! unpacked and checked in a staging folder; the data itself is swapped on the next start, before
//! the database is opened (see `swap`).

pub mod archive;
pub mod swap;

#[cfg(test)]
mod tests;

use crate::error::AppError;

pub const DB_NAME: &str = "kpi-hub.db";
pub const MATERIALS: &str = "materials";
pub const MANIFEST: &str = "manifest.json";
const APP_ID: &str = "kpi-hub";
/// Version of the archive layout.
const FORMAT: u32 = 1;

/// Unpacked and checked, waiting for «Замінити».
pub const STAGING: &str = "restore-staging";
/// Confirmed: applied on the next start.
pub const PENDING: &str = "restore-pending";
/// The service folder with the copies made automatically before a restore.
pub const SAFETY: &str = "backups";
const SAFETY_KEPT: usize = 3;

fn rejected(message: impl Into<String>) -> AppError {
    AppError::Rejected(message.into())
}
