//! A work is already labelled «{type} №{number}», so its topic must not say that again.
//! The same rules live in src/lib/topic.ts — keep them in step.

use crate::{commands::settings, error::AppResult};
use rusqlite::{params, Connection};

const CLEANED_FLAG: &str = "topics_cleaned_v1";

/// Spellings that say no more than the kind's own label. «МКР» is a modular test: it says more.
pub(crate) fn aliases(kind: &str) -> &'static [&'static str] {
    match kind {
        "practical" => &["пр", "прак", "практ", "пз", "практична", "практичні", "практичнаробота", "практичнезаняття"],
        "lab" => &["лаб", "лр", "лабораторна", "лабораторні", "лабораторнаробота", "лабробота"],
        "test" => &["кр", "контрольна", "контрольні", "контрольнаробота"],
        "rgr" => &["ргр"],
        "coursework" => &["кп", "курсова", "курсоваробота"],
        "exam" => &["екзамен", "іспит"],
        "bonus" => &["бонус"],
        "other" => &["інше"],
        _ => &[],
    }
}

fn is_dash(c: char) -> bool {
    matches!(c, '-' | '‐' | '‑' | '–' | '—')
}

/// Is `text` just the label — «ПР-1» for practical №1? With no number, the type word alone.
fn repeats_label(kind: &str, number: Option<i64>, text: &str) -> bool {
    let mut head = text.trim().trim_end_matches('.');
    if let Some(n) = number {
        let before = head.trim_end_matches(|c: char| c.is_ascii_digit());
        if head[before.len()..].parse() != Ok(n) {
            return false;
        }
        let before = before.trim_end();
        let before = before.strip_suffix(['№', '#']).unwrap_or(before);
        head = before.trim_end_matches(|c: char| c.is_whitespace() || is_dash(c));
    }
    let key: String = head.to_lowercase().chars().filter(|c| !c.is_whitespace() && !matches!(c, '.' | '№' | '#')).collect();
    aliases(kind).contains(&key.as_str())
}

/// The part of the topic worth keeping next to the label: nothing for a pure repeat,
/// «Тема» for «Практична 3. Тема».
pub fn topic_of(kind: &str, number: Option<i64>, title: &str) -> String {
    let topic = title.trim();
    if repeats_label(kind, number, topic) {
        return String::new();
    }
    for (at, c) in topic.char_indices() {
        let head = topic[..at].trim_end();
        let spaced = head.len() < at && topic[at + c.len_utf8()..].starts_with(char::is_whitespace);
        if !(matches!(c, '.' | ':') || (is_dash(c) && spaced)) || !head.ends_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let rest = topic[at + c.len_utf8()..].trim_start();
        if rest.starts_with(|c: char| !c.is_ascii_digit()) && repeats_label(kind, number, head) {
            return rest.to_string();
        }
    }
    topic.to_string()
}

/// Once per database: empties topics that exactly repeat the label (nothing else is touched).
pub fn clean_repeated_topics_once(c: &Connection) -> AppResult<usize> {
    if settings::flag_db(c, CLEANED_FLAG)? {
        return Ok(0);
    }
    let rows: Vec<(i64, String, Option<i64>, String)> = c
        .prepare("SELECT id, kind, number, title FROM assignments WHERE title <> ''")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let tx = c.unchecked_transaction()?;
    let mut cleared = 0;
    for (id, kind, number, title) in rows {
        if repeats_label(&kind, number, &title) {
            cleared += tx.execute("UPDATE assignments SET title = '' WHERE id = ?1", params![id])?;
        }
    }
    settings::set_flag_db(&tx, CLEANED_FLAG)?;
    tx.commit()?;
    if cleared > 0 {
        log::info!("cleared {cleared} topics that repeated the work's label");
    }
    Ok(cleared)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        commands::{assignments, subjects},
        db::test_conn,
    };

    #[test]
    fn same_rules_as_the_ui() {
        for t in ["Практична 1", "Практична №1", "ПР 1", "ПР-1", "Пр. #1", "Практична робота № 1.", "Практичне заняття 1"] {
            assert_eq!(topic_of("practical", Some(1), t), "", "{t}");
        }
        assert_eq!(topic_of("lab", Some(2), "Лаб. робота 2"), "");
        assert_eq!(topic_of("bonus", Some(1), "Бонус 1"), "");
        assert_eq!(topic_of("exam", Some(1), "Екзамен 1"), "");
        assert_eq!(topic_of("bonus", Some(1), "КАХУТ - БОНУС"), "КАХУТ - БОНУС");
        assert_eq!(topic_of("lab", None, "Лабораторні"), "");
        for t in ["МКР - 1", "МКР 1"] {
            assert_eq!(topic_of("test", Some(1), t), t);
        }
        for t in ["Семінар 1", "Практична 3", "Лаб 1", "Практична 1-3", "Практична 1.2"] {
            assert_eq!(topic_of("practical", Some(1), t), t);
        }
        assert_eq!(topic_of("practical", Some(3), "Практична 3. Тема про масиви"), "Тема про масиви");
        assert_eq!(topic_of("lab", Some(1), "Лаб 1 – Списки"), "Списки");
        assert_eq!(topic_of("practical", Some(3), "Семінар 3. Тема"), "Семінар 3. Тема");
    }

    #[test]
    fn cleanup_clears_only_exact_repeats_and_keeps_everything_else() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("ОП")).unwrap().id;
        let add = |number: i64, title: &str| {
            let mut i = assignments::sample(s, Some("2026-12-20T10:00:00Z"));
            i.kind = "practical".into();
            i.number = Some(number);
            i.title = title.into();
            i.status = "submitted".into();
            i.points = Some(7.0);
            i.rso_item = Some("item".into());
            assignments::create_db(&c, &i).unwrap()
        };
        let double = add(1, "Практична 1");
        let mine = add(2, "Рекурсія");
        let longer = add(3, "Практична 3. Графи"); // more than a repeat: left as typed
        assert_eq!(clean_repeated_topics_once(&c).unwrap(), 1);
        let after = assignments::get_db(&c, double.id).unwrap();
        assert_eq!(after, crate::models::Assignment { title: String::new(), ..double });
        assert_eq!(assignments::get_db(&c, mine.id).unwrap(), mine);
        assert_eq!(assignments::get_db(&c, longer.id).unwrap(), longer);
        add(4, "ПР 4");
        assert_eq!(clean_repeated_topics_once(&c).unwrap(), 0); // once per database
    }
}
