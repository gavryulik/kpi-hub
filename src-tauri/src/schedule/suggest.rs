//! Subject name suggestions from schedule discipline names.
//! Mirrors `suggestSubjectName` / `suggestShortName` in `src/lib/schedule.ts` (used to prefill forms);
//! both sides are tested against the same cases.

const STOP_WORDS: &[&str] = &["та", "і", "й", "з", "із", "зі", "в", "у", "на", "до", "для", "по", "о", "а"];

/// Discipline name up to the first ". " ("Частина 1. …" and similar suffixes dropped).
pub fn subject_name(discipline: &str) -> String {
    let mut prev_dot = None;
    for (i, ch) in discipline.char_indices() {
        if let Some(dot) = prev_dot {
            if ch.is_whitespace() {
                return discipline[..dot].trim().to_string();
            }
        }
        prev_dot = if ch == '.' { Some(i) } else { None };
    }
    discipline.trim().to_string()
}

/// "Алгоритми та структури даних. Частина 1" → "АСД"; "Фізика" → "Фізика"; "Програмування" → "Прог".
pub fn short_name(discipline: &str) -> String {
    let name = subject_name(discipline).replace(['(', ')', ','], " ");
    let words: Vec<&str> = name
        .split_whitespace()
        .filter(|w| !STOP_WORDS.contains(&w.to_lowercase().as_str()))
        .collect();
    if words.len() >= 2 {
        return words
            .iter()
            .take(4)
            .filter_map(|w| w.chars().next())
            .flat_map(char::to_uppercase)
            .collect();
    }
    let w = words.first().copied().unwrap_or("");
    // a hyphenated word: the first letters of its parts, never a cut that ends in «-» (BUG-03)
    let parts: Vec<&str> = w.split(['-', '–', '—']).filter(|p| !p.is_empty()).collect();
    if parts.len() >= 2 {
        return parts.iter().take(4).filter_map(|p| p.chars().next()).flat_map(char::to_uppercase).collect();
    }
    if w.chars().count() <= 6 { w.to_string() } else { w.chars().take(4).collect() }
}

/// Abbreviations the KPI session schedule may use for a discipline: first letters of all words
/// («Енергоефективність та розумні будинки» → «ЕТРБ», «Історія ігор: від Колізею до гейм-деву» →
/// «ІІВКДГ») and of the words without the service ones («ЕРБ»), for the full name and for the name
/// without «Частина N…». A hyphenated word is one word («Смарт-управління містами» → «СМ»). Only
/// names of two words or more have one. Not the subject's short name: that is `short_name`.
pub fn initials(discipline: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for name in [discipline.to_string(), subject_name(discipline)] {
        let words: Vec<&str> = name
            .split(|c: char| c.is_whitespace() || matches!(c, ',' | ':' | ';' | '.' | '(' | ')' | '«' | '»' | '"'))
            .filter(|w| w.chars().next().is_some_and(char::is_alphabetic))
            .collect();
        let significant: Vec<&str> = words.iter().copied().filter(|w| !STOP_WORDS.contains(&w.to_lowercase().as_str())).collect();
        for set in [&words, &significant] {
            if set.len() >= 2 {
                let abbr: String = set.iter().filter_map(|w| w.chars().next()).flat_map(char::to_uppercase).collect();
                if !out.contains(&abbr) {
                    out.push(abbr);
                }
            }
        }
    }
    out
}

/// Number from "Модуль 2" / "Частина 1" in a discipline name, used to tell sibling disciplines apart.
pub fn part_number(discipline: &str) -> Option<u32> {
    let lower = discipline.to_lowercase();
    ["модуль", "частина"].iter().find_map(|kw| {
        let rest = lower[lower.find(kw)? + kw.len()..].trim_start();
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Keep in sync with the cases in src/lib/schedule.test.ts.
    #[test]
    fn short_names() {
        assert_eq!(short_name("Алгоритми та структури даних. Частина 1. Основи алгоритмізації"), "АСД");
        assert_eq!(short_name("Вища математика"), "ВМ");
        assert_eq!(short_name("Фізика"), "Фізика");
        assert_eq!(short_name("Програмування"), "Прог");
        assert_eq!(short_name("Веб-дизайн"), "ВД");
    }

    #[test]
    fn short_names_of_real_disciplines() {
        assert_eq!(short_name("Основи програмування. Частина 1. Базові конструкції"), "ОП");
        assert_eq!(short_name("Історико-філософські засади суспільного розвитку (Модуль 1)"), "ІЗСР");
        assert_eq!(short_name("Лінійна алгебра та аналітична геометрія"), "ЛААГ");
        assert_eq!(short_name("Комп'ютерна дискретна математика"), "КДМ");
        assert_eq!(short_name("Англійська мова"), "АМ");
    }

    #[test]
    fn initials_of_real_session_names() {
        // ХХ-о51, the session of 2026: the abbreviations count every word, service ones too
        assert!(initials("Енергоефективність та розумні будинки").contains(&"ЕТРБ".to_string()));
        assert!(initials("Історія ігор: від Колізею до гейм-деву").contains(&"ІІВКДГ".to_string()));
        assert!(initials("Цивільний захист, оборона та патріотичне виховання").contains(&"ЦЗОТПВ".to_string()));
        assert!(initials("Смарт-управління містами").contains(&"СМ".to_string()));
        assert!(initials("Історія розвитку військової техніки").contains(&"ІРВТ".to_string()));
        // and without them
        assert_eq!(initials("Алгоритми та структури даних. Частина 1. Основи алгоритмізації"), ["АТСДЧОА", "АСДЧОА", "АТСД", "АСД"]);
        assert!(initials("Фізика").is_empty());
    }

    #[test]
    fn subject_names() {
        assert_eq!(
            subject_name("Алгоритми та структури даних. Частина 1. Основи алгоритмізації"),
            "Алгоритми та структури даних"
        );
        assert_eq!(subject_name("Англійська мова"), "Англійська мова");
        assert_eq!(subject_name("Модуль 1.5 тест"), "Модуль 1.5 тест"); // a dot not followed by whitespace
        assert_eq!(subject_name("Кінець."), "Кінець.");
    }

    #[test]
    fn part_numbers() {
        assert_eq!(part_number("Історико-філософські засади (Модуль 2)"), Some(2));
        assert_eq!(part_number("Математичний аналіз. Частина 1. Диференціальне"), Some(1));
        assert_eq!(part_number("Англійська мова"), None);
    }
}
