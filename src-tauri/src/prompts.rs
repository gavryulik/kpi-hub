//! Prompt templates for "copy prompt" flows. They are data, not code: the defaults ship as files in
//! `src-tauri/prompts/`, and a user's own version (set later in the UI) is stored in the database.

use crate::{
    commands::settings,
    error::{AppError, AppResult},
};
use rusqlite::Connection;
use serde::Serialize;

pub const SYLLABUS: &str = "syllabus";
/// Where the syllabus text goes in a template.
pub const SYLLABUS_PLACEHOLDER: &str = "{{Силабус}}";
/// Above this many characters the UI warns that the prompt may not fit a chat message.
pub const LONG_PROMPT_CHARS: usize = 30_000;

pub fn default_template(name: &str) -> Option<&'static str> {
    match name {
        SYLLABUS => Some(include_str!("../prompts/syllabus.uk.md")),
        _ => None,
    }
}

fn key(name: &str) -> String {
    format!("prompt_template:{name}")
}

/// The user's template if they saved one, otherwise the default.
pub fn template(c: &Connection, name: &str) -> AppResult<String> {
    let default = default_template(name).ok_or_else(|| AppError::Invalid(format!("unknown template {name}")))?;
    let custom: String = settings::get(c, &key(name))?;
    Ok(if custom.trim().is_empty() { default.to_string() } else { custom })
}

pub fn set_template(c: &Connection, name: &str, text: &str) -> AppResult<()> {
    default_template(name).ok_or_else(|| AppError::Invalid(format!("unknown template {name}")))?;
    settings::set(c, &key(name), &text.to_string())
}

pub fn reset_template(c: &Connection, name: &str) -> AppResult<()> {
    set_template(c, name, "")
}

/// Puts the text into the template; a custom template without the placeholder gets it appended.
pub fn render(template: &str, placeholder: &str, text: &str) -> String {
    if template.contains(placeholder) {
        template.replace(placeholder, text)
    } else {
        format!("{}\n\n{}", template.trim_end(), text)
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BuiltPrompt {
    pub prompt: String,
    pub chars: usize,
    pub too_long: bool,
}

pub fn build_syllabus_prompt(c: &Connection, syllabus_text: &str) -> AppResult<BuiltPrompt> {
    let text = syllabus_text.trim();
    if text.is_empty() {
        return Err(AppError::Rejected("Спершу додайте текст силабуса.".into()));
    }
    let prompt = render(&template(c, SYLLABUS)?, SYLLABUS_PLACEHOLDER, text);
    let chars = prompt.chars().count();
    Ok(BuiltPrompt { prompt, chars, too_long: chars > LONG_PROMPT_CHARS })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_conn;

    #[test]
    fn default_syllabus_template_has_the_placeholder_the_schema_and_the_split_rule() {
        let t = default_template(SYLLABUS).unwrap();
        assert!(t.contains(SYLLABUS_PLACEHOLDER));
        for kind in ["lab", "practical", "coursework", "rgr", "test", "exam", "bonus", "other"] {
            assert!(t.contains(&format!("\"{kind}\"")), "kind {kind} missing");
        }
        for field in ["items", "bonusMode", "admissionThreshold", "scale", "maxPoints", "count", "grade", "min"] {
            assert!(t.contains(field), "{field} missing");
        }
        // different points for works of one type → several items with numbers in the names
        assert!(t.contains("«Лабораторні 1-3» (count 3, maxPoints 3) і «Лабораторні 4-6» (count 3, maxPoints 8)"));
        assert!(t.contains("дорівнювати рівно 100"));
        // the form of control: "credit" for a залік (no exam item), "exam" for an екзамен
        assert!(t.contains("\"controlType\""));
        assert!(t.contains("\"credit\"") && t.contains("залік") && t.contains("НЕ додавай елемент \"exam\""));
    }

    #[test]
    fn prompt_embeds_the_text_and_flags_long_ones() {
        let c = test_conn();
        let p = build_syllabus_prompt(&c, "  Лабораторні: 9 × 5 балів  ").unwrap();
        assert!(p.prompt.contains("\"\"\"\nЛабораторні: 9 × 5 балів\n\"\"\""));
        assert!(!p.prompt.contains(SYLLABUS_PLACEHOLDER));
        assert!(!p.too_long);
        assert_eq!(p.chars, p.prompt.chars().count());

        let long = build_syllabus_prompt(&c, &"а".repeat(LONG_PROMPT_CHARS)).unwrap();
        assert!(long.too_long);
        assert!(matches!(build_syllabus_prompt(&c, "   "), Err(AppError::Rejected(_))));
    }

    #[test]
    fn custom_template_overrides_the_default_and_can_be_reset() {
        let c = test_conn();
        assert_eq!(template(&c, SYLLABUS).unwrap(), default_template(SYLLABUS).unwrap());

        set_template(&c, SYLLABUS, "Свій промпт: {{Силабус}} — кінець").unwrap();
        assert_eq!(build_syllabus_prompt(&c, "текст").unwrap().prompt, "Свій промпт: текст — кінець");

        set_template(&c, SYLLABUS, "Без плейсхолдера").unwrap();
        assert_eq!(build_syllabus_prompt(&c, "текст").unwrap().prompt, "Без плейсхолдера\n\nтекст");

        reset_template(&c, SYLLABUS).unwrap();
        assert_eq!(template(&c, SYLLABUS).unwrap(), default_template(SYLLABUS).unwrap());
        assert!(template(&c, "nope").is_err());
        assert!(set_template(&c, "nope", "x").is_err());
    }
}
