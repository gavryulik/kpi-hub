//! «Поділитися РСО»: the rules of a subject (or of a combined pair) as a code for a chat or a file,
//! and the way in. Only the structure travels — no points, statuses, names of people or dates.
//! What comes in is untrusted: sizes are limited, strings are cleaned and the items go through the
//! same checks as an imported syllabus.

use super::{
    default_scale, fmt_num, group, keep_ids, store, syllabus, validate, BonusMode, ControlType, GradeBand, Grading, Item, ItemKind, Source, MAX_RATING,
};
use crate::{
    commands::subjects,
    db::atomically,
    error::{AppError, AppResult},
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as BASE64, Engine};
use flate2::{read::DeflateDecoder, write::DeflateEncoder, Compression};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{Read, Write};

pub const MAX_INPUT_BYTES: usize = 100 * 1024;
const MAX_ITEMS: usize = 50;
const MAX_BANDS: usize = 12;
const MAX_NAME_CHARS: usize = 100;
const MAX_GRADE_CHARS: usize = 10;
const FORMAT: &str = "kpi-hub/rso";
/// One subject (or one combined pair). Still what «Тільки цей предмет» writes, so older apps read it.
const VERSION: u64 = 1;
/// Several subjects at once (`subjects[]`, each like a version 1 package without `format`).
pub(crate) const BUNDLE_VERSION: u64 = 2;
/// One yearly subject («Річний предмет»: `yearly` and the semester of every element). A version of
/// its own, so that an older app refuses it instead of reading it as an ordinary 100-point РСО
/// (the admission would come out wrong).
const YEARLY_VERSION: u64 = 3;
/// The newest version this app reads.
const NEWEST: u64 = YEARLY_VERSION;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub title: String,
    pub max_points: f64,
    pub items: Vec<Item>,
}

/// A checked package: one part, or the two parts of a combined grading.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Package {
    pub title: String,
    pub control_type: ControlType,
    pub admission_threshold: Option<f64>,
    pub scale: Vec<GradeBand>,
    pub bonus_cap: f64,
    pub credit_work: bool,
    pub parts: Vec<Part>,
    /// «Річний предмет» (version 3): the items carry their semester.
    pub yearly: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    /// Present only when there are no errors.
    pub package: Option<Package>,
    /// Several subjects (format version 2): each is checked on its own; `package` stays empty.
    pub entries: Vec<bundle::Entry>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// Where a package goes. `partner` and `position` matter for a pair only.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub subject_id: i64,
    pub partner_id: Option<i64>,
    /// Which part (0 or 1) `subject_id` is.
    #[serde(default)]
    pub position: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exported {
    pub title: String,
    pub code: String,
    pub json: String,
}

fn rejected(message: impl Into<String>) -> AppError {
    AppError::Rejected(message.into())
}

// ---------------------------------------------------------------- out

fn items_json(items: &[Item]) -> Value {
    items.iter().map(|i| {
            let mut out = json!({"name": i.name, "kind": i.kind, "count": i.count, "maxPoints": i.max_points});
            // only a bonus has a mode; a code without it is read as «Входить у 100»
            if i.kind == ItemKind::Bonus {
                out["bonusMode"] = json!(i.bonus_mode);
            }
            if let Some(half) = i.semester {
                out["semester"] = json!(half);
            }
            out
        })
        .collect()
}

fn rules_json(title: &str, control: ControlType, threshold: Option<f64>, scale: &[GradeBand]) -> Value {
    let mut out = json!({"format": FORMAT, "formatVersion": VERSION, "title": title, "controlType": control, "scale": scale});
    if control == ControlType::Exam {
        out["admissionThreshold"] = json!(threshold);
    }
    out
}

/// The rules of the subject; of both parts when it is in a combined grading.
pub fn export(c: &Connection, subject_id: i64) -> AppResult<Exported> {
    let subject = subjects::get_db(c, subject_id)?;
    let (title, package) = match group::of_subject(c, subject_id)? {
        Some(g) => {
            let mut parts = vec![];
            for member in &g.input.parts {
                let items = store::load(c, member.subject_id)?.map(|r| r.items).unwrap_or_default();
                let name = subjects::get_db(c, member.subject_id)?.name;
                parts.push(json!({"title": name, "maxPoints": member.max_points, "items": items_json(&items)}));
            }
            let mut out = rules_json(&g.input.name, g.input.control_type, g.input.admission_threshold, &g.scale);
            out["bonusCap"] = json!(g.input.bonus_cap);
            out["creditWork"] = json!(g.input.credit_work);
            out["parts"] = parts.into();
            (g.input.name.clone(), out)
        }
        None => {
            let rules = store::load(c, subject_id)?.ok_or_else(|| rejected("У предмета ще немає РСО."))?;
            let mut out = rules_json(&subject.name, rules.control_type, rules.admission_threshold, &rules.scale);
            out["items"] = items_json(&rules.items);
            if rules.yearly {
                out["formatVersion"] = json!(YEARLY_VERSION);
                out["yearly"] = json!(true);
            }
            (subject.name, out)
        }
    };
    let json = serde_json::to_string_pretty(&package)?;
    // never hand out something that the other side would refuse
    let problems = parse(&json).errors;
    if !problems.is_empty() {
        return Err(rejected(format!("РСО ще не готова, щоб нею ділитися. {}", problems.join(" "))));
    }
    let version = package["formatVersion"].as_u64().unwrap_or(VERSION);
    let code = code_of(&package, version)?;
    Ok(Exported { title, code, json })
}

/// `KPIRSO<version>:` and the compact JSON, deflated and in base64url.
fn code_of(package: &Value, version: u64) -> AppResult<String> {
    let mut packed = DeflateEncoder::new(vec![], Compression::best());
    packed.write_all(serde_json::to_string(package)?.as_bytes())?;
    Ok(format!("KPIRSO{version}:{}", BASE64.encode(packed.finish()?)))
}

// ---------------------------------------------------------------- in

/// No control or invisible direction characters, single spaces, a bounded length.
fn clean(s: &str, max: usize) -> String {
    let visible: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'))
        .collect();
    visible.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect::<String>().trim_end().into()
}

fn clean_field(v: &mut Value, key: &str, max: usize) {
    if let Some(text) = v.get(key).and_then(Value::as_str) {
        v[key] = clean(text, max).into();
    }
}

const NOT_OURS: &str = "Це не РСО з КПІ Хаб. Вставте код повністю або виберіть файл .kpirso.json.";
const NEWER: &str = "РСО зроблено новішою версією КПІ Хаб. Оновіть застосунок і спробуйте ще раз.";

/// The JSON inside a code (which may sit inside a chat message) or a file.
pub(crate) fn read(text: &str) -> Result<Value, &'static str> {
    if text.len() > MAX_INPUT_BYTES {
        return Err("Завеликий вхідний текст (понад 100 КБ).");
    }
    let json = match text.find("KPIRSO") {
        Some(at) => {
            let rest = &text[at + "KPIRSO".len()..];
            let (version, payload) = rest.split_once(':').ok_or(NOT_OURS)?;
            match version.parse::<u64>().map_err(|_| NOT_OURS)? {
                1..=NEWEST => {}
                0 => return Err(NOT_OURS),
                _ => return Err(NEWER),
            }
            // chats wrap long lines
            let code: String = payload
                .chars()
                .filter(|c| !c.is_whitespace())
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            let packed = BASE64.decode(code).map_err(|_| "Код пошкоджено або скопійовано не повністю.")?;
            let mut json = String::new();
            DeflateDecoder::new(packed.as_slice())
                .take(MAX_INPUT_BYTES as u64 + 1)
                .read_to_string(&mut json)
                .map_err(|_| "Код пошкоджено або скопійовано не повністю.")?;
            if json.len() > MAX_INPUT_BYTES {
                return Err("Завеликий вхідний текст (понад 100 КБ).");
            }
            json
        }
        None => text.trim().trim_start_matches('\u{feff}').to_string(),
    };
    serde_json::from_str(&json).map_err(|_| NOT_OURS)
}

/// Cleans the items of one part in place; too many of them is an error.
fn prepare_items(v: &mut Value) -> Result<(), String> {
    let Some(items) = v.get_mut("items").and_then(Value::as_array_mut) else {
        return Err("Немає списку елементів оцінювання.".into());
    };
    if items.len() > MAX_ITEMS {
        return Err(format!("Забагато елементів: {}, дозволено до {MAX_ITEMS}.", items.len()));
    }
    for item in items {
        if item.is_object() {
            clean_field(item, "name", MAX_NAME_CHARS);
        }
    }
    Ok(())
}

/// A code or a file of either kind: one subject in `package`, several in `entries`.
pub fn parse(text: &str) -> Preview {
    let mut out = Preview::default();
    let root = match read(text) {
        Ok(root) => root,
        Err(message) => {
            out.errors.push(message.into());
            return out;
        }
    };
    if root.get("format").and_then(Value::as_str) != Some(FORMAT) {
        out.errors.push(NOT_OURS.into());
        return out;
    }
    match root.get("formatVersion").and_then(Value::as_u64) {
        Some(VERSION) => {
            let (package, errors, warnings) = check_one(root);
            out.package = package;
            out.errors = errors;
            out.warnings = warnings;
        }
        Some(YEARLY_VERSION) => {
            let (package, errors, warnings) = check_yearly(root);
            out.package = package;
            out.errors = errors;
            out.warnings = warnings;
        }
        Some(BUNDLE_VERSION) => match bundle::entries(&root) {
            Ok(entries) => out.entries = entries,
            Err(message) => out.errors.push(message),
        },
        Some(v) if v > NEWEST => out.errors.push(NEWER.into()),
        _ => out.errors.push(NOT_OURS.into()),
    }
    out
}

/// One package (version 1, `format` already checked): the package only when there are no errors.
pub(crate) fn check_one(root: Value) -> (Option<Package>, Vec<String>, Vec<String>) {
    let (mut errors, mut warnings) = (vec![], vec![]);
    let package = match check(root, &mut errors, &mut warnings) {
        Ok(package) if errors.is_empty() => Some(package),
        Ok(_) => None,
        Err(message) => {
            errors.push(message);
            None
        }
    };
    (package, errors, warnings)
}

/// A yearly subject (version 3): the version 1 checks, then the semesters of the elements.
fn check_yearly(root: Value) -> (Option<Package>, Vec<String>, Vec<String>) {
    if root.get("parts").is_some() {
        return (None, vec!["Об'єднане оцінювання не буває річним.".into()], vec![]);
    }
    if root.get("yearly").and_then(Value::as_bool) != Some(true) {
        return (None, vec![NOT_OURS.into()], vec![]);
    }
    let raw: Vec<Value> = root.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
    let (package, mut errors, mut warnings) = check_one(root);
    let Some(mut package) = package else { return (None, errors, warnings) };
    // without errors every raw item became an item, in the same order
    let mut items = package.parts[0].items.clone();
    for (item, raw) in items.iter_mut().zip(&raw) {
        item.semester = raw.get("semester").and_then(Value::as_u64).filter(|h| (1..=2).contains(h)).map(|h| h as u8);
    }
    let g = Grading {
        control_type: package.control_type,
        items: items.clone(),
        admission_threshold: package.admission_threshold,
        scale: package.scale.clone(),
        source: Source::Manual,
        yearly: true,
    };
    let problems = validate::check(&g);
    errors.extend(problems.errors);
    warnings.extend(problems.warnings.into_iter().filter(|w| !warnings.contains(w)).collect::<Vec<_>>());
    if !errors.is_empty() {
        return (None, errors, warnings);
    }
    package.parts[0].items = items;
    package.yearly = true;
    (Some(package), errors, warnings)
}

fn check(mut root: Value, errors: &mut Vec<String>, warnings: &mut Vec<String>) -> Result<Package, String> {
    let title = clean(root.get("title").and_then(Value::as_str).unwrap_or(""), MAX_NAME_CHARS);
    if !matches!(root.get("controlType").and_then(Value::as_str), Some("exam" | "credit")) {
        return Err("Не вказано форму контролю (екзамен чи залік).".into());
    }
    if let Some(bands) = root.get_mut("scale").and_then(Value::as_array_mut) {
        if bands.len() > MAX_BANDS {
            return Err(format!("У шкалі забагато оцінок (понад {MAX_BANDS})."));
        }
        for band in bands.iter_mut().filter(|b| b.is_object()) {
            clean_field(band, "grade", MAX_GRADE_CHARS);
        }
    }

    let Some(parts) = root.get("parts").cloned() else {
        // one subject: exactly the syllabus checks, sum of 100 included
        prepare_items(&mut root)?;
        let read = syllabus::parse_value(&root);
        errors.extend(read.errors);
        warnings.extend(read.warnings);
        let Some(g) = read.grading else { return Ok(empty(&title)) };
        return Ok(Package {
            title: title.clone(),
            control_type: g.control_type,
            admission_threshold: g.admission_threshold,
            scale: g.scale,
            bonus_cap: 0.0,
            credit_work: false,
            parts: vec![Part { title, max_points: MAX_RATING, items: g.items }],
            yearly: false,
        });
    };

    let Some(parts) = parts.as_array().filter(|p| p.len() == 2) else {
        return Err("В об'єднаному оцінюванні має бути дві частини.".into());
    };
    // rules of the pair, checked by the syllabus reader on a stand-in item
    let mut rules = root.clone();
    rules["items"] = json!([{"name": "x", "kind": "other", "count": 1, "maxPoints": 100}]);
    rules["admissionThreshold"] = Value::Null;
    let read = syllabus::parse_value(&rules);
    errors.extend(read.errors);
    let Some(base) = read.grading else { return Ok(empty(&title)) };
    let number = |key: &str| root.get(key).and_then(Value::as_f64);
    let threshold = number("admissionThreshold").filter(|_| base.control_type == ControlType::Exam);
    let bonus_cap = number("bonusCap").unwrap_or(10.0);
    let in_range = |v: f64| (0.0..=MAX_RATING).contains(&v);
    if !threshold.is_none_or(in_range) || !in_range(bonus_cap) {
        errors.push("Поріг допуску та ліміт заохочувальних балів мають бути від 0 до 100.".into());
    }

    let mut out = vec![];
    for (n, part) in parts.iter().enumerate() {
        let mut part = part.clone();
        let name = clean(part.get("title").and_then(Value::as_str).unwrap_or(""), MAX_NAME_CHARS);
        let who = format!("Частина {} («{name}»)", n + 1);
        let max = part.get("maxPoints").and_then(Value::as_f64).filter(|m| *m > 0.0 && *m < MAX_RATING).unwrap_or(0.0);
        if max == 0.0 {
            errors.push(format!("{who}: максимум частини має бути від 0 до 100."));
        }
        prepare_items(&mut part).map_err(|e| format!("{who}: {e}"))?;
        let mut problems = vec![];
        let raw_items = part["items"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let mut items = syllabus::parse_items(raw_items, &mut problems);
        if problems.is_empty() {
            // a part of a pair: its bonuses are always on top (the group's cap), so only the rest adds up
            for it in &mut items {
                it.bonus_mode = if it.kind == ItemKind::Bonus { BonusMode::Over } else { BonusMode::Inside };
            }
        }
        let g = Grading { control_type: base.control_type, items, admission_threshold: None, scale: base.scale.clone(), source: Source::Manual, yearly: false };
        if problems.is_empty() {
            problems = validate::check(&g).errors;
        }
        if problems.is_empty() && max > 0.0 && (g.sum_max() - max).abs() > 1e-9 {
            problems.push(format!("сума елементів {}, а має бути {}.", fmt_num(g.sum_max()), fmt_num(max)));
        }
        errors.extend(problems.into_iter().map(|p| format!("{who}: {p}")));
        out.push(Part { title: name, max_points: max, items: g.items });
    }
    if errors.is_empty() && (out[0].max_points + out[1].max_points - MAX_RATING).abs() > 1e-9 {
        errors.push("Максимуми частин мають разом давати 100.".into());
    }
    Ok(Package {
        title,
        control_type: base.control_type,
        admission_threshold: threshold,
        scale: base.scale,
        bonus_cap,
        credit_work: root.get("creditWork").and_then(Value::as_bool).unwrap_or(false),
        parts: out,
        yearly: false,
    })
}

/// Stands in when there are errors already: it is never handed out.
fn empty(title: &str) -> Package {
    Package { title: title.into(), control_type: ControlType::Exam, admission_threshold: None, scale: default_scale(), bonus_cap: 0.0, credit_work: false, parts: vec![], yearly: false }
}

// ---------------------------------------------------------------- applying

fn package(text: &str) -> AppResult<Package> {
    let preview = parse(text);
    if !preview.entries.is_empty() {
        return Err(rejected("Це набір РСО кількох предметів: імпортуйте його як набір."));
    }
    preview.package.ok_or_else(|| rejected(preview.errors.join(" ")))
}

/// The rules each target subject would get.
pub(crate) fn plan(c: &Connection, p: &Package, t: Target) -> AppResult<Vec<(i64, Grading)>> {
    let current = group::of_subject(c, t.subject_id)?;
    if p.parts.len() == 1 {
        if current.is_some() {
            return Err(rejected("Предмет в об'єднаному оцінюванні. Імпортуйте РСО з двох частин або спершу роз'єднайте предмети."));
        }
        let old = store::load(c, t.subject_id)?;
        let items = keep_ids(&p.parts[0].items, old.as_ref().map(|g| g.items.as_slice()).unwrap_or(&[]));
        let g = Grading {
            control_type: p.control_type,
            items,
            admission_threshold: p.admission_threshold,
            scale: p.scale.clone(),
            source: Source::Manual,
            yearly: p.yearly,
        };
        return Ok(vec![(t.subject_id, g)]);
    }
    let partner = t
        .partner_id
        .filter(|id| *id != t.subject_id && t.position < 2)
        .ok_or_else(|| rejected("Оберіть другий предмет для об'єднаного оцінювання."))?;
    let theirs = group::of_subject(c, partner)?;
    if current.map(|g| g.id) != theirs.map(|g| g.id) {
        return Err(rejected("Один із предметів уже входить в інше об'єднане оцінювання."));
    }
    let ids = if t.position == 0 { [t.subject_id, partner] } else { [partner, t.subject_id] };
    ids.into_iter()
        .zip(&p.parts)
        .map(|(id, part)| {
            // a part keeps its own form, threshold and scale for the day the pair is split
            let mut g = store::load(c, id)?.unwrap_or_else(|| Grading {
                control_type: p.control_type,
                items: vec![],
                admission_threshold: None,
                scale: p.scale.clone(),
                source: Source::Manual,
                yearly: false,
            });
            g.items = keep_ids(&part.items, &g.items);
            if g.items.iter().any(|i| i.kind == ItemKind::Exam) {
                g.control_type = ControlType::Exam;
            }
            if g.admission_threshold.is_some_and(|x| x > g.semester_max()) {
                g.admission_threshold = None;
            }
            Ok((id, g))
        })
        .collect()
}

/// Works that applying would leave without an element.
pub fn changes(c: &Connection, text: &str, t: Target) -> AppResult<Vec<store::Affected>> {
    let mut out = vec![];
    for (id, g) in plan(c, &package(text)?, t)? {
        out.extend(store::changes(c, id, &g)?);
    }
    Ok(out)
}

/// Saves the rules (and joins the pair), makes the missing works. All or nothing; returns how many
/// works were made.
pub fn apply(c: &Connection, text: &str, t: Target, orphans: Option<store::OrphanAction>) -> AppResult<usize> {
    let p = package(text)?;
    atomically(c, || apply_package(c, &p, t, orphans))
}

/// `apply` without its own transaction: the caller holds one.
pub(crate) fn apply_package(c: &Connection, p: &Package, t: Target, orphans: Option<store::OrphanAction>) -> AppResult<usize> {
    let planned = plan(c, p, t)?;
    let pair = planned.len() == 2;
    if pair {
        group::dissolve(c, t.subject_id)?;
    }
    let mut created = 0;
    for (id, g) in &planned {
        let options = store::SaveOptions { orphans, replace: false, create_works: true };
        created += store::save_with(c, *id, g, options)?.created_works;
    }
    if pair {
        let name = if p.title.is_empty() { subjects::get_db(c, planned[0].0)?.name } else { p.title.clone() };
        group::save(c, &group::GroupInput {
            name,
            control_type: p.control_type,
            admission_threshold: p.admission_threshold,
            bonus_cap: p.bonus_cap,
            credit_work: p.credit_work,
            parts: planned.iter().zip(&p.parts).map(|((id, _), part)| group::Member { subject_id: *id, max_points: part.max_points }).collect(),
        })?;
        c.execute(
            "UPDATE grading_groups SET scale = ?1 WHERE id = (SELECT group_id FROM grading_group_members WHERE subject_id = ?2)",
            params![serde_json::to_string(&p.scale)?, t.subject_id],
        )?;
    }
    Ok(created)
}

pub mod bundle;

#[cfg(test)]
mod tests;
