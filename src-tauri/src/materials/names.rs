//! File names: sanitizing, collision-free candidates and the list of file types we never keep.

use super::MAX_NAME_CHARS;

const ILLEGAL: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// Executable or script types: the app never copies or opens them, so a double click on a material
/// can not run anything. The check looks at the last extension, so `report.pdf.exe` is caught too.
const BLOCKED_EXTENSIONS: [&str; 18] = [
    "exe", "bat", "cmd", "com", "msi", "scr", "ps1", "vbs", "js", "jar", "sh", "command", "app", "dmg", "lnk",
    "reg", "hta", "wsf",
];

fn is_trim_char(c: char) -> bool {
    c == '.' || c == ' '
}

/// `(stem, extension)`. A leading dot (".pdf") or a very long "extension" is not an extension.
fn split_ext(name: &str) -> (&str, Option<&str>) {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() && ext.chars().count() <= 20 => (stem, Some(ext)),
        _ => (name, None),
    }
}

/// Windows reserves these names (with any extension): CON, PRN, AUX, NUL, COM1–9, LPT1–9.
fn is_reserved(stem: &str) -> bool {
    let base = stem.split('.').next().unwrap_or("").to_lowercase();
    matches!(base.as_str(), "con" | "prn" | "aux" | "nul")
        || ((base.starts_with("com") || base.starts_with("lpt")) && base.len() == 4 && matches!(base.as_bytes()[3], b'1'..=b'9'))
}

/// A name that is safe on Mac, Windows and Linux: no path parts, no characters Windows forbids,
/// no trailing dots or spaces, no reserved names, at most `MAX_NAME_CHARS` characters (extension kept).
pub fn sanitize_file_name(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = last
        .chars()
        .map(|c| if ILLEGAL.contains(&c) || c.is_control() { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches(is_trim_char);
    if trimmed.is_empty() {
        return "file".into();
    }
    let (stem, ext) = split_ext(trimmed);
    let stem = if is_reserved(stem) { format!("_{stem}") } else { stem.to_string() };
    let ext_part = ext.map(|e| format!(".{e}")).unwrap_or_default();
    let room = MAX_NAME_CHARS.saturating_sub(ext_part.chars().count()).max(1);
    let stem: String = stem.chars().take(room).collect();
    let stem = stem.trim_end_matches(is_trim_char);
    if stem.is_empty() {
        return "file".into();
    }
    format!("{stem}{ext_part}")
}

/// The extension (lowercase) when the file type is blocked.
pub fn blocked_extension(name: &str) -> Option<String> {
    let ext = name.trim().rsplit_once('.')?.1.to_lowercase();
    BLOCKED_EXTENSIONS.contains(&ext.as_str()).then_some(ext)
}

/// `a.pdf`, `a (2).pdf`, `a (3).pdf`, … — the name itself first, then numbered variants.
pub fn candidate_names(name: &str) -> impl Iterator<Item = String> {
    let (stem, ext) = split_ext(name);
    let stem = stem.to_string();
    let ext = ext.map(|e| format!(".{e}")).unwrap_or_default();
    std::iter::once(name.to_string()).chain((2u32..).map(move |n| format!("{stem} ({n}){ext}")))
}

/// A stored name is a single plain file name: no separators, no `.`/`..`, no NUL.
pub fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', '\0'])
}

/// Title shown in the app by default: the file name without its extension.
pub fn default_title(original_name: &str) -> String {
    let base = original_name.rsplit(['/', '\\']).next().unwrap_or(original_name).trim();
    let (stem, _) = split_ext(base);
    let title: String = stem.trim().chars().take(super::MAX_TITLE_CHARS).collect();
    if title.is_empty() { base.chars().take(super::MAX_TITLE_CHARS).collect() } else { title }
}
