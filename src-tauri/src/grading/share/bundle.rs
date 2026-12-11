//! «Кілька предметів»: the rules of several subjects in one code or file (format version 2,
//! `subjects[]`, each entry a version 1 package of one subject without `format`). A combined pair
//! is shared on its own, never inside a set. On the way in every entry is checked by itself, so one
//! broken subject does not take the others down, and the whole set is applied in one transaction.

use super::{
    apply_package, check_one, clean, code_of, export, parse, plan, rejected, store, Exported, Package, Target, BUNDLE_VERSION, FORMAT,
    MAX_INPUT_BYTES, MAX_NAME_CHARS, VERSION,
};
use crate::{
    commands::subjects,
    db::atomically,
    error::{AppError, AppResult},
    grading::group,
    schedule::import,
};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const MAX_SUBJECTS: usize = 40;

/// One subject of a set as it was read.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// The sender's name of the subject («Предмет N» when there is none).
    pub title: String,
    /// Present only when there are no errors.
    pub package: Option<Package>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// The entries of a version 2 root (`format` and `formatVersion` already checked).
pub(super) fn entries(root: &Value) -> Result<Vec<Entry>, String> {
    let list = root.get("subjects").and_then(Value::as_array).ok_or("У наборі немає списку предметів.")?;
    if list.is_empty() {
        return Err("Набір РСО порожній.".into());
    }
    if list.len() > MAX_SUBJECTS {
        return Err(format!("Забагато предметів у наборі: {}, дозволено до {MAX_SUBJECTS}.", list.len()));
    }
    Ok(list.iter().enumerate().map(|(n, raw)| entry(n, raw)).collect())
}

fn entry(n: usize, raw: &Value) -> Entry {
    let title = clean(raw.get("title").and_then(Value::as_str).unwrap_or(""), MAX_NAME_CHARS);
    let title = if title.is_empty() { format!("Предмет {}", n + 1) } else { title };
    let refused = |message: &str| Entry { title: title.clone(), package: None, errors: vec![message.into()], warnings: vec![] };
    if !raw.is_object() {
        return refused("Запис пошкоджено.");
    }
    if raw.get("parts").is_some() {
        return refused("Об'єднане оцінювання передається лише окремо, не в наборі.");
    }
    if raw.get("yearly").and_then(Value::as_bool) == Some(true) {
        return refused("Річний предмет передається лише окремо, не в наборі.");
    }
    let mut one = raw.clone();
    one["format"] = FORMAT.into();
    one["formatVersion"] = VERSION.into();
    let (package, errors, warnings) = check_one(one);
    Entry { title, package, errors, warnings }
}

// ---------------------------------------------------------------- out

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Ready,
    /// Has elements, but they do not add up yet: such rules cannot be shared.
    Incomplete,
    /// In a combined grading: shared on its own only.
    Combined,
    /// «Річний предмет»: shared on its own only (a version of the format of its own).
    Yearly,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub subject_id: i64,
    pub name: String,
    pub state: State,
}

/// Subjects with rules (at least one element), by name; the ones without and those in «Архів» are left out.
pub fn candidates(c: &Connection) -> AppResult<Vec<Candidate>> {
    let mut out = vec![];
    for s in subjects::list_active_db(c)? {
        let Some(rules) = store::load(c, s.id)?.filter(|g| !g.items.is_empty()) else { continue };
        let state = if group::of_subject(c, s.id)?.is_some() {
            State::Combined
        } else if rules.yearly {
            State::Yearly
        } else if export(c, s.id).is_ok() {
            State::Ready
        } else {
            State::Incomplete
        };
        out.push(Candidate { subject_id: s.id, name: s.name, state });
    }
    Ok(out)
}

/// One set with the rules of the chosen subjects (each once, in the given order).
pub fn export_many(c: &Connection, subject_ids: &[i64]) -> AppResult<Exported> {
    let mut seen = vec![];
    let mut list = vec![];
    for &id in subject_ids {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let name = subjects::get_db(c, id)?.name;
        if group::of_subject(c, id)?.is_some() {
            return Err(rejected(format!("«{name}» в об'єднаному оцінюванні: ним можна поділитися лише окремо.")));
        }
        if store::load(c, id)?.is_some_and(|g| g.yearly) {
            return Err(rejected(format!("«{name}» - річний предмет: ним можна поділитися лише окремо.")));
        }
        let one = export(c, id).map_err(|e| match e {
            AppError::Rejected(m) => rejected(format!("«{name}»: {m}")),
            other => other,
        })?;
        let mut rules: Value = serde_json::from_str(&one.json)?;
        if let Some(fields) = rules.as_object_mut() {
            fields.remove("format");
            fields.remove("formatVersion");
        }
        list.push(rules);
    }
    if list.is_empty() {
        return Err(rejected("Оберіть хоча б один предмет."));
    }
    if list.len() > MAX_SUBJECTS {
        return Err(rejected(format!("Можна поділитися щонайбільше {MAX_SUBJECTS} предметами за раз.")));
    }
    let count = list.len();
    let package = json!({"format": FORMAT, "formatVersion": BUNDLE_VERSION, "subjects": list});
    let json = serde_json::to_string_pretty(&package)?;
    if json.len() > MAX_INPUT_BYTES {
        return Err(rejected("Забагато даних для одного файла: оберіть менше предметів."));
    }
    // never hand out something that the other side would refuse
    let check = parse(&json);
    if !check.errors.is_empty() || check.entries.len() != count || check.entries.iter().any(|e| e.package.is_none()) {
        return Err(rejected("Не вдалося зібрати набір РСО."));
    }
    Ok(Exported { title: format!("РСО ({count})"), code: code_of(&package, BUNDLE_VERSION)?, json })
}

// ---------------------------------------------------------------- in

/// Where one entry of a set goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    /// The entry's position in the set.
    pub index: usize,
    pub subject_id: i64,
}

fn read_entries(text: &str) -> AppResult<Vec<Entry>> {
    let preview = parse(text);
    if !preview.errors.is_empty() {
        return Err(rejected(preview.errors.join(" ")));
    }
    if preview.entries.is_empty() {
        return Err(rejected("Це РСО одного предмета, а не набір."));
    }
    Ok(preview.entries)
}

/// For each entry, a subject of the same name (the rules of the schedule import); a subject that an
/// earlier entry already took, or one in a combined grading, is not offered. Broken entries get none.
pub fn matches(c: &Connection, text: &str) -> AppResult<Vec<Option<i64>>> {
    let entries = read_entries(text)?;
    let mut free = vec![];
    for s in subjects::list_active_db(c)? {
        if group::of_subject(c, s.id)?.is_none() {
            free.push(s);
        }
    }
    let mut out = vec![];
    for e in &entries {
        let found = e.package.as_ref().and_then(|_| import::find_match(&free, &e.title)).map(|s| s.id);
        if let Some(id) = found {
            free.retain(|s| s.id != id);
        }
        out.push(found);
    }
    Ok(out)
}

/// The chosen entries with their targets, checked: each entry and each subject once.
fn chosen(c: &Connection, text: &str, choices: &[Choice]) -> AppResult<Vec<(Package, Target)>> {
    let entries = read_entries(text)?;
    if choices.is_empty() {
        return Err(rejected("Оберіть хоча б один предмет."));
    }
    let mut out: Vec<(Package, Target)> = vec![];
    let mut used_entries = vec![];
    for ch in choices {
        let entry = entries.get(ch.index).ok_or_else(|| rejected("Такого предмета в наборі немає."))?;
        let package = entry.package.clone().ok_or_else(|| rejected(format!("«{}»: {}", entry.title, entry.errors.join(" "))))?;
        let name = subjects::get_db(c, ch.subject_id)?.name;
        if used_entries.contains(&ch.index) || out.iter().any(|(_, t)| t.subject_id == ch.subject_id) {
            return Err(rejected(format!("«{name}» обрано двічі.")));
        }
        used_entries.push(ch.index);
        out.push((package, Target { subject_id: ch.subject_id, partner_id: None, position: 0 }));
    }
    Ok(out)
}

/// Works that applying would leave without an element, in all the chosen subjects.
pub fn changes(c: &Connection, text: &str, choices: &[Choice]) -> AppResult<Vec<store::Affected>> {
    let mut out = vec![];
    for (p, t) in chosen(c, text, choices)? {
        for (id, g) in plan(c, &p, t)? {
            out.extend(store::changes(c, id, &g)?);
        }
    }
    Ok(out)
}

/// Saves the rules of every chosen subject and makes their missing works, all or nothing; returns
/// how many works were made.
pub fn apply(c: &Connection, text: &str, choices: &[Choice], orphans: Option<store::OrphanAction>) -> AppResult<usize> {
    let planned = chosen(c, text, choices)?;
    atomically(c, || {
        let mut created = 0;
        for (p, t) in &planned {
            created += apply_package(c, p, *t, orphans)?;
        }
        Ok(created)
    })
}

#[cfg(test)]
mod tests;
