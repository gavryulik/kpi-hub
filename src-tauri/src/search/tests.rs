use super::*;

fn doc(group: Group, title: &str, primary: &[&str], secondary: &[&str]) -> Doc {
    let own = |list: &[&str]| list.iter().map(|s| s.to_string()).collect();
    Doc { hit: Hit::new(group, 0, title), primary: own(primary), secondary: own(secondary) }
}

fn subject(name: &str) -> Doc {
    doc(Group::Subject, name, &[name], &[])
}

fn titles(docs: Vec<Doc>, query: &str) -> Vec<String> {
    rank(docs, query).into_iter().map(|h| h.title).collect()
}

#[test]
fn case_spaces_hyphens_apostrophes_and_lookalike_letters_do_not_matter() {
    let docs = || vec![subject("Об'єктно-орієнтоване програмування"), subject("Фізика")];
    for query in ["об'єктно орієнтоване", "ОБ’ЄКТНООРІЄНТОВАНЕ", "обєктно-орієнт", "oб'єктнo-opiєнтoвaнe"] {
        assert_eq!(titles(docs(), query), ["Об'єктно-орієнтоване програмування"], "{query}");
    }
}

#[test]
fn nothing_to_look_for_finds_nothing() {
    for query in ["", "   ", "-", "'"] {
        assert!(titles(vec![subject("Фізика")], query).is_empty(), "{query:?}");
    }
    assert!(titles(vec![subject("Фізика")], "хімія").is_empty());
}

#[test]
fn the_start_of_a_word_beats_its_middle() {
    let docs = vec![subject("Алгоритми та аналіз"), subject("Теорія графів"), subject("Мова та література"), subject("Графіка")];
    // «граф»: a name starting with it, then a word starting with it
    assert_eq!(titles(docs.clone(), "граф"), ["Графіка", "Теорія графів"]);
    // «ліз»: only the middle of «аналіз» has it
    assert_eq!(titles(docs.clone(), "ліз"), ["Алгоритми та аналіз"]);
    let mixed = vec![subject("Аналіз"), subject("Лізинг")];
    assert_eq!(titles(mixed, "ліз"), ["Лізинг", "Аналіз"]);
}

#[test]
fn a_work_is_found_by_its_type_and_number() {
    let lab = |n: i64, topic: &str| {
        let full = format!("Лабораторна {n} {topic}");
        doc(Group::Work, &full, &[&full, topic], &[])
    };
    let docs = || vec![lab(3, "Стек"), lab(30, "Черга"), lab(13, "Дерево")];
    for query in ["лаб 3", "лаб3", "лабораторна №3", "Лаб-3"] {
        assert_eq!(titles(docs(), query), ["Лабораторна 3 Стек"], "{query}");
    }
    assert_eq!(titles(docs(), "лаб 3 стек"), ["Лабораторна 3 Стек"]);
    assert_eq!(titles(docs(), "черга"), ["Лабораторна 30 Черга"]);
}

#[test]
fn a_name_beats_another_way_in() {
    let docs = vec![
        doc(Group::Subject, "Бази даних", &["Бази даних"], &["Петренко Олег"]),
        subject("Петрографія"),
    ];
    assert_eq!(titles(docs, "петр"), ["Петрографія", "Бази даних"]);
}

#[test]
fn groups_come_in_their_order_and_share_the_twenty_places() {
    let mut docs: Vec<Doc> = (0..40).map(|n| doc(Group::Work, &format!("Тест {n:02}"), &["Тест"], &[])).collect();
    docs.push(doc(Group::Page, "Тестова сторінка", &["Тестова сторінка"], &[]));
    docs.push(doc(Group::Material, "Тести з теми", &["Тести з теми"], &[]));
    docs.push(subject("Тестування"));
    let hits = rank(docs, "тест");
    assert_eq!(hits.len(), LIMIT);
    let groups: Vec<Group> = hits.iter().map(|h| h.group).collect();
    assert_eq!(groups[0], Group::Subject);
    assert!(groups.windows(2).all(|w| w[0] <= w[1]), "{groups:?}");
    assert_eq!(&groups[18..], [Group::Material, Group::Page]); // the many works did not push them out
}
