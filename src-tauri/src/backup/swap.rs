//! Replacing the data with a restored copy, on start-up while nothing is open. Only renames inside
//! the data folder, and every one of them can be undone, so a failure (or a crash half way) leaves
//! the data as it was.

use super::*;
use std::{fs, io, path::Path};

/// Where the current data is set aside during the swap.
const OLD: &str = "restore-old";
const TRASH: &str = "restore-trash";
/// Everything the swap moves out of the way; a copy brings the database and the materials.
const ITEMS: [&str; 5] = [DB_NAME, "kpi-hub.db-journal", "kpi-hub.db-wal", "kpi-hub.db-shm", MATERIALS];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    Restored,
    /// The data is as it was before.
    Failed,
    /// Even undoing failed: the app must not start, or it would put an empty database in the gap.
    Stuck,
}

pub type Move<'a> = &'a dyn Fn(&Path, &Path) -> io::Result<()>;

/// Puts the set-aside data back where it was.
fn roll_back(data: &Path, mv: Move) -> io::Result<()> {
    let (old, pending) = (data.join(OLD), data.join(PENDING));
    for item in ITEMS {
        if old.join(item).exists() {
            if data.join(item).exists() {
                // the restored one: back to where it came from
                fs::create_dir_all(&pending)?;
                mv(&data.join(item), &pending.join(item))?;
            }
            mv(&old.join(item), &data.join(item))?;
        }
    }
    fs::remove_dir_all(&old)
}

fn swap(data: &Path, mv: Move) -> io::Result<()> {
    let (old, pending) = (data.join(OLD), data.join(PENDING));
    // so that both sides always have both items, which is what makes the way back exact
    fs::create_dir_all(data.join(MATERIALS))?;
    fs::create_dir_all(&old)?;
    for item in ITEMS {
        if data.join(item).exists() {
            mv(&data.join(item), &old.join(item))?;
        }
    }
    for item in [DB_NAME, MATERIALS] {
        mv(&pending.join(item), &data.join(item))?;
    }
    // the point of no return
    mv(&old, &data.join(TRASH))
}

pub fn apply_pending(data: &Path) -> Outcome {
    apply_with(data, &|a, b| fs::rename(a, b))
}

pub fn apply_with(data: &Path, mv: Move) -> Outcome {
    let (old, pending) = (data.join(OLD), data.join(PENDING));
    let _ = fs::remove_dir_all(data.join(TRASH));
    // a swap that was interrupted is undone first
    if old.exists() {
        if let Err(e) = roll_back(data, mv) {
            log::error!("undoing an interrupted restore failed: {e}");
            return Outcome::Stuck;
        }
    }
    if !pending.exists() {
        return Outcome::Nothing;
    }
    let complete = pending.join(DB_NAME).is_file() && pending.join(MATERIALS).is_dir();
    let outcome = if !complete {
        Outcome::Nothing
    } else {
        match swap(data, mv) {
            Ok(()) => Outcome::Restored,
            Err(e) => {
                log::error!("restore failed: {e}");
                if old.exists() {
                    if let Err(e) = roll_back(data, mv) {
                        // keep both folders: the next start tries again
                        log::error!("undoing the restore failed: {e}");
                        return Outcome::Stuck;
                    }
                }
                Outcome::Failed
            }
        }
    };
    let _ = fs::remove_dir_all(&pending);
    let _ = fs::remove_dir_all(data.join(TRASH));
    outcome
}
