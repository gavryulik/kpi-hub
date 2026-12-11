//! Numbering of works: every kind (lab, test, …) counts from 1 on its own inside a subject.

use crate::{
    commands::settings,
    db::now_iso,
    error::{AppError, AppResult},
    models::KINDS,
};
use rusqlite::{params, Connection};
use std::collections::{BTreeMap, BTreeSet};

const FIXED_FLAG: &str = "numbering_fixed_v1";

/// Smallest positive number not in `used` ("count + 1" when there are no gaps).
pub fn first_free(used: &BTreeSet<i64>) -> i64 {
    (1..).find(|n| !used.contains(n)).unwrap()
}

/// Number for a new work of `kind` in the subject: the first free number among that kind's works.
pub fn next_work_number(c: &Connection, subject_id: i64, kind: &str) -> AppResult<i64> {
    if !KINDS.contains(&kind) {
        return Err(AppError::Invalid(format!("unknown kind {kind}")));
    }
    let mut st = c.prepare("SELECT number FROM assignments WHERE subject_id = ?1 AND kind = ?2 AND number IS NOT NULL")?;
    let used = st
        .query_map(params![subject_id, kind], |r| r.get::<_, i64>(0))?
        .collect::<Result<BTreeSet<_>, _>>()?;
    Ok(first_free(&used))
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "lab" => "Лабораторна",
        "practical" => "Практична",
        "coursework" => "Курсова",
        "rgr" => "РГР",
        "test" => "Контрольна",
        "exam" => "Екзамен",
        "bonus" => "Бонус",
        _ => "Інше",
    }
}

/// Is this a title the app generates by itself — empty, or exactly «{тип} №N»?
/// Anything the user typed (a topic, a different wording) is not.
pub fn is_auto_title(title: &str, kind: &str) -> bool {
    let t = title.trim();
    if t.is_empty() {
        return true;
    }
    let label = kind_label(kind).to_lowercase();
    let lower = t.to_lowercase();
    let Some(rest) = lower.strip_prefix(&label) else { return false };
    let Some(digits) = rest.trim_start().strip_prefix('№') else { return false };
    let digits = digits.trim();
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}

/// Renumbers the automatically named works of every subject per kind: they take the lowest free
/// numbers (in their current order), around the numbers of works with a title the user wrote.
/// A stale generated title («Контрольна №7») is cleared — the number is shown next to the type anyway.
/// Returns how many works changed.
pub fn renumber_auto_named(c: &Connection) -> AppResult<usize> {
    struct Row {
        id: i64,
        number: i64,
        title: String,
    }
    let mut groups: BTreeMap<(i64, String), Vec<Row>> = BTreeMap::new();
    {
        let mut st = c.prepare("SELECT id, subject_id, kind, number, title FROM assignments WHERE number IS NOT NULL")?;
        let rows = st.query_map([], |r| {
            Ok((r.get::<_, i64>(1)?, r.get::<_, String>(2)?, Row { id: r.get(0)?, number: r.get(3)?, title: r.get(4)? }))
        })?;
        for row in rows {
            let (subject, kind, r) = row?;
            groups.entry((subject, kind)).or_default().push(r);
        }
    }

    let tx = c.unchecked_transaction()?;
    let mut changed = 0;
    let now = now_iso();
    for ((_, kind), rows) in groups {
        let mut taken: BTreeSet<i64> = rows.iter().filter(|r| !is_auto_title(&r.title, &kind)).map(|r| r.number).collect();
        let mut auto: Vec<&Row> = rows.iter().filter(|r| is_auto_title(&r.title, &kind)).collect();
        auto.sort_by_key(|r| (r.number, r.id));
        for r in auto {
            let new = first_free(&taken);
            taken.insert(new);
            let stale_title = !r.title.trim().is_empty();
            if new != r.number || stale_title {
                tx.execute(
                    "UPDATE assignments SET number = ?1, title = '', updated_at = ?2 WHERE id = ?3",
                    params![new, now, r.id],
                )?;
                changed += 1;
            }
        }
    }
    tx.commit()?;
    Ok(changed)
}

/// Runs the renumbering once per database (at startup).
pub fn fix_auto_numbers_once(c: &Connection) -> AppResult<usize> {
    if settings::flag_db(c, FIXED_FLAG)? {
        return Ok(0);
    }
    let changed = renumber_auto_named(c)?;
    settings::set_flag_db(c, FIXED_FLAG)?;
    if changed > 0 {
        log::info!("renumbered {changed} automatically named works");
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        commands::{assignments, subjects},
        db::test_conn,
    };

    fn add(c: &Connection, subject: i64, kind: &str, number: Option<i64>, title: &str) -> i64 {
        let mut i = assignments::sample(subject, None);
        i.kind = kind.into();
        i.number = number;
        i.title = title.into();
        assignments::create_db(c, &i).unwrap().id
    }

    fn numbers(c: &Connection, subject: i64, kind: &str) -> Vec<(i64, i64, String)> {
        let mut v: Vec<_> = assignments::list_db(c, Some(subject))
            .unwrap()
            .into_iter()
            .filter(|a| a.kind == kind)
            .map(|a| (a.id, a.number.unwrap_or(-1), a.title))
            .collect();
        v.sort();
        v
    }

    #[test]
    fn each_kind_counts_from_one_on_its_own() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("КДМ")).unwrap().id;
        for n in 1..=6 {
            add(&c, s, "lab", Some(n), "");
        }
        // a test after six labs is №1, not №7
        assert_eq!(next_work_number(&c, s, "test").unwrap(), 1);
        add(&c, s, "test", Some(1), "");
        // the second test is №2; labs are unaffected
        assert_eq!(next_work_number(&c, s, "test").unwrap(), 2);
        assert_eq!(next_work_number(&c, s, "lab").unwrap(), 7);
        // other kinds start from their own №1
        for kind in ["practical", "coursework", "rgr", "other"] {
            assert_eq!(next_work_number(&c, s, kind).unwrap(), 1, "{kind}");
        }
        assert!(next_work_number(&c, s, "nope").is_err());
    }

    #[test]
    fn a_gap_is_filled_with_the_first_free_number() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("КДМ")).unwrap().id;
        for n in [1, 2, 4, 5] {
            add(&c, s, "lab", Some(n), "");
        }
        assert_eq!(next_work_number(&c, s, "lab").unwrap(), 3);
        add(&c, s, "lab", Some(3), "");
        assert_eq!(next_work_number(&c, s, "lab").unwrap(), 6);
        // works without a number do not occupy one; other subjects are independent
        add(&c, s, "test", None, "Тема");
        assert_eq!(next_work_number(&c, s, "test").unwrap(), 1);
        let other = subjects::create_db(&c, &subjects::sample("ОП")).unwrap().id;
        assert_eq!(next_work_number(&c, other, "lab").unwrap(), 1);
    }

    #[test]
    fn first_free_basics() {
        assert_eq!(first_free(&BTreeSet::new()), 1);
        assert_eq!(first_free(&BTreeSet::from([1, 2, 3])), 4);
        assert_eq!(first_free(&BTreeSet::from([2, 3])), 1);
        assert_eq!(first_free(&BTreeSet::from([0, -1, 1])), 2);
    }

    #[test]
    fn recognizes_generated_titles_only() {
        for t in ["", "  ", "Контрольна №7", "контрольна № 7", "КОНТРОЛЬНА №12 "] {
            assert!(is_auto_title(t, "test"), "{t:?}");
        }
        for t in ["Інтеграли", "Контрольна №7 (переписування)", "Контрольна №", "Контрольна 7", "Лабораторна №7"] {
            assert!(!is_auto_title(t, "test"), "{t:?}");
        }
        assert!(is_auto_title("Лабораторна №3", "lab"));
        assert!(is_auto_title("РГР №1", "rgr"));
        assert!(!is_auto_title("Курсова №1", "lab")); // wrong type for the title
    }

    #[test]
    fn renumbering_fixes_a_run_through_numbering_and_leaves_custom_titles_alone() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("КДМ")).unwrap().id;
        let other = subjects::create_db(&c, &subjects::sample("ОП")).unwrap().id;
        for n in 1..=6 {
            add(&c, s, "lab", Some(n), "");
        }
        let t7 = add(&c, s, "test", Some(7), ""); // numbered through the whole subject
        let t8 = add(&c, s, "test", Some(8), "Контрольна №8"); // generated title that went stale
        let mine = add(&c, s, "test", Some(3), "Модульна контрольна"); // typed by the user: stays №3
        let foreign = add(&c, other, "test", Some(5), ""); // another subject is fixed on its own
        let exam = add(&c, s, "other", None, "Екзамен"); // not numbered at all

        assert_eq!(renumber_auto_named(&c).unwrap(), 3);

        let tests = numbers(&c, s, "test");
        assert!(tests.contains(&(t7, 1, String::new())), "{tests:?}"); // №7 → №1
        assert!(tests.contains(&(t8, 2, String::new())), "{tests:?}"); // №8 → №2, stale title cleared
        assert!(tests.contains(&(mine, 3, "Модульна контрольна".into())), "{tests:?}"); // untouched
        assert_eq!(numbers(&c, other, "test"), vec![(foreign, 1, String::new())]);
        // labs keep 1..6, the unnumbered exam keeps its title
        assert_eq!(numbers(&c, s, "lab").iter().map(|x| x.1).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6]);
        assert_eq!(numbers(&c, s, "other"), vec![(exam, -1, "Екзамен".into())]);
        // a second run finds nothing to do
        assert_eq!(renumber_auto_named(&c).unwrap(), 0);
    }

    #[test]
    fn renumbering_around_custom_numbers_skips_taken_ones() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("КДМ")).unwrap().id;
        let custom = add(&c, s, "test", Some(1), "Вхідна");
        let a = add(&c, s, "test", Some(4), "");
        let b = add(&c, s, "test", Some(9), "");
        renumber_auto_named(&c).unwrap();
        let tests = numbers(&c, s, "test");
        assert!(tests.contains(&(custom, 1, "Вхідна".into())));
        assert!(tests.contains(&(a, 2, String::new())) && tests.contains(&(b, 3, String::new())), "{tests:?}");
    }

    #[test]
    fn the_fix_runs_once_per_database() {
        let c = test_conn();
        let s = subjects::create_db(&c, &subjects::sample("КДМ")).unwrap().id;
        let t = add(&c, s, "test", Some(7), "");
        assert_eq!(fix_auto_numbers_once(&c).unwrap(), 1);
        assert_eq!(numbers(&c, s, "test")[0], (t, 1, String::new()));
        // numbers the user sets later are not touched again
        c.execute("UPDATE assignments SET number = 5 WHERE id = ?1", [t]).unwrap();
        assert_eq!(fix_auto_numbers_once(&c).unwrap(), 0);
        assert_eq!(numbers(&c, s, "test")[0].1, 5);
    }
}
