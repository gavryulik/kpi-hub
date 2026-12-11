//! Automatic subjects from the schedule: one subject per discipline, teachers with roles,
//! a distinct color, no duplicates, and no resurrection of subjects the user got rid of.

use super::{electives, groups::normalize, store, suggest};
use crate::{
    commands::{settings, subjects},
    error::AppResult,
    models::{Subject, SubjectInput},
};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};

/// First 8 are the colors offered in the subject form; the rest cover schedules with more disciplines.
pub const PALETTE: [&str; 12] = [
    "#6366f1", "#ec4899", "#f59e0b", "#10b981", "#06b6d4", "#ef4444", "#8b5cf6", "#64748b",
    "#84cc16", "#f97316", "#14b8a6", "#0ea5e9",
];
/// Display order of roles.
const ROLE_ORDER: [&str; 3] = ["lec", "prac", "lab"];
const PREFS_KEY: &str = "schedule_import";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    /// New subjects created.
    pub created: usize,
    /// Disciplines attached to a subject that already existed.
    pub linked: usize,
    /// Already linked subjects that received missing teachers (manual import only).
    pub updated: usize,
    /// Disciplines skipped because the user removed their subject earlier.
    pub skipped_ignored: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ImportPrefs {
    pub auto_create: bool,
}

impl Default for ImportPrefs {
    fn default() -> Self {
        Self { auto_create: true }
    }
}

pub fn prefs(c: &Connection) -> AppResult<ImportPrefs> {
    settings::get(c, PREFS_KEY)
}

pub fn set_prefs(c: &Connection, p: &ImportPrefs) -> AppResult<()> {
    settings::set(c, PREFS_KEY, p)
}

/// A discipline as it appears in the schedule, with the people who teach it.
struct Discipline {
    name: String,
    /// Subject the discipline is currently bound to, if any.
    subject_id: Option<i64>,
    teachers: Vec<Teacher>,
}

struct Teacher {
    name: String,
    roles: BTreeSet<String>,
}

fn norm_person(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn collect(c: &Connection) -> AppResult<Vec<Discipline>> {
    let mut out: Vec<Discipline> = vec![];
    for l in store::lessons(c)?.into_iter().filter(|l| l.source == "kpi") {
        let d = match out.iter().position(|d| d.name == l.name) {
            Some(i) => &mut out[i],
            None => {
                out.push(Discipline { name: l.name.clone(), subject_id: l.subject_id, teachers: vec![] });
                out.last_mut().unwrap()
            }
        };
        let Some(t) = l.lecturer.as_deref().map(str::trim).filter(|t| !t.is_empty()) else { continue };
        let i = match d.teachers.iter().position(|x| norm_person(&x.name) == norm_person(t)) {
            Some(i) => i,
            None => {
                d.teachers.push(Teacher { name: t.to_string(), roles: BTreeSet::new() });
                d.teachers.len() - 1
            }
        };
        if ROLE_ORDER.contains(&l.kind.as_str()) {
            d.teachers[i].roles.insert(l.kind.clone());
        }
    }
    Ok(out)
}

fn sorted_roles(roles: impl IntoIterator<Item = String>) -> Vec<String> {
    let set: HashSet<String> = roles.into_iter().collect();
    ROLE_ORDER.iter().filter(|r| set.contains(**r)).map(|r| r.to_string()).collect()
}

/// Adds missing teachers (matched by normalized name) and merges their roles into the subject.
/// Returns whether anything changed.
fn merge_teachers(c: &Connection, subject_id: i64, incoming: &[Teacher]) -> AppResult<bool> {
    let s = subjects::get_db(c, subject_id)?;
    let mut teachers = s.teachers.clone();
    let mut roles = s.teacher_roles.clone();
    for t in incoming {
        let key = teachers.iter().find(|x| norm_person(x) == norm_person(&t.name)).cloned().unwrap_or_else(|| {
            teachers.push(t.name.clone());
            t.name.clone()
        });
        if !t.roles.is_empty() {
            let merged = roles.get(&key).cloned().unwrap_or_default().into_iter().chain(t.roles.iter().cloned());
            roles.insert(key, sorted_roles(merged));
        }
    }
    let changed = teachers != s.teachers || roles != s.teacher_roles;
    if changed {
        subjects::set_teachers(c, subject_id, &teachers, &roles)?;
    }
    Ok(changed)
}

/// The user's existing subject for a discipline: same name, same name without the "Частина N…" tail,
/// or the usual abbreviation ("АСД"). Oldest subject wins.
pub(crate) fn find_match<'a>(existing: &'a [Subject], discipline: &str) -> Option<&'a Subject> {
    let name_keys = [normalize(discipline), normalize(&suggest::subject_name(discipline))];
    let short = normalize(&suggest::short_name(discipline));
    existing
        .iter()
        .filter(|s| {
            let n = normalize(&s.name);
            let sh = s.short_name.as_deref().map(normalize).filter(|x| !x.is_empty());
            name_keys.contains(&n)
                || (!short.is_empty() && n == short)
                || sh.is_some_and(|x| name_keys.contains(&x) || x == short)
        })
        .min_by_key(|s| s.id)
}

/// First palette color nobody uses; when all are taken, the least used one (first on ties).
pub fn pick_color(used: &HashMap<String, usize>) -> &'static str {
    let count = |c: &&str| used.get(&c.to_lowercase()).copied().unwrap_or(0);
    PALETTE.iter().min_by_key(|c| count(c)).copied().unwrap_or(PALETTE[0])
}

/// Makes abbreviations unique: "ІЗСР" twice → "ІЗСР 1", "ІЗСР 2" (number from "Модуль N" / "Частина N").
fn unique_short(base: &str, discipline: &str, clashes: bool, taken: &HashSet<String>) -> String {
    if !clashes || base.is_empty() {
        return base.to_string();
    }
    let free = |s: &str| !taken.contains(&normalize(s));
    if let Some(n) = suggest::part_number(discipline) {
        let candidate = format!("{base} {n}");
        if free(&candidate) {
            return candidate;
        }
    }
    (2..).map(|n| format!("{base} {n}")).find(|s| free(s)).unwrap()
}

/// Creates or links subjects for every schedule discipline that has none and is not ignored.
///
/// `manual` is true when the user asked for it (the refresh button or the import button): the
/// ignore list is cleared first, so subjects deleted earlier come back, and already linked
/// subjects also get missing teachers. Automatic runs respect the ignore list and leave linked
/// subjects alone, so deleted subjects and removed teachers do not keep coming back.
pub fn import_subjects(c: &Connection, manual: bool) -> AppResult<ImportReport> {
    if manual {
        c.execute("DELETE FROM ignored_disciplines", [])?;
    }
    let disciplines = collect(c)?;
    let ignored = store::ignored(c)?;
    let bound = store::bound_disciplines(c)?;
    let undecided = electives::undecided(c)?; // no subject until the user says it is theirs
    // subjects as they were before this run; one in «Архів» is never matched again
    let snapshot = subjects::list_active_db(c)?;

    crate::db::atomically(c, || {
        let tx = c;
        let mut report = ImportReport::default();
        let mut to_create: Vec<&Discipline> = vec![];

        for d in &disciplines {
            if bound.contains(&d.name) {
                if let (true, Some(id)) = (manual, d.subject_id) {
                    if merge_teachers(&tx, id, &d.teachers)? {
                        report.updated += 1;
                    }
                }
                continue;
            }
            if undecided.contains(&d.name) {
                continue;
            }
            if ignored.contains(&d.name) {
                report.skipped_ignored += 1;
                continue;
            }
            match find_match(&snapshot, &d.name) {
                Some(s) => {
                    merge_teachers(&tx, s.id, &d.teachers)?;
                    store::bind_discipline(&tx, &d.name, Some(s.id))?;
                    report.linked += 1;
                }
                None => to_create.push(d),
            }
        }

        let mut used: HashMap<String, usize> = HashMap::new();
        for s in &snapshot {
            *used.entry(s.color.to_lowercase()).or_default() += 1;
        }
        let mut taken: HashSet<String> = snapshot
            .iter()
            .filter_map(|s| s.short_name.as_deref())
            .map(normalize)
            .collect();
        let bases: Vec<String> = to_create.iter().map(|d| suggest::short_name(&d.name)).collect();

        for (i, d) in to_create.iter().enumerate() {
            let key = normalize(&bases[i]);
            let clashes = taken.contains(&key) || bases.iter().enumerate().any(|(j, b)| j != i && normalize(b) == key);
            let short = unique_short(&bases[i], &d.name, clashes, &taken);
            taken.insert(normalize(&short));

            let color = pick_color(&used);
            *used.entry(color.to_lowercase()).or_default() += 1;

            let subject = subjects::create_db(
                &tx,
                &SubjectInput {
                    name: d.name.clone(),
                    short_name: Some(short).filter(|s| !s.is_empty()),
                    teachers: vec![],
                    color: color.to_string(),
                    links: vec![],
                },
            )?;
            tx.execute("UPDATE subjects SET origin = 'schedule' WHERE id = ?1", [subject.id])?;
            merge_teachers(&tx, subject.id, &d.teachers)?;
            store::bind_discipline(&tx, &d.name, Some(subject.id))?;
            report.created += 1;
        }

        Ok(report)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{commands::subjects, db::test_conn, schedule::weeks};

    const FIXTURE: &str = include_str!("../../tests/fixtures/lessons_sample.json");
    const DISCIPLINES: usize = 9;

    fn loaded() -> Connection {
        let c = test_conn();
        store::save_schedule(&c, 990001, "ТС-01", FIXTURE, Some(2), weeks::parse_date("2026-12-05").unwrap()).unwrap();
        c
    }

    fn all(c: &Connection) -> Vec<Subject> {
        subjects::list_db(c).unwrap()
    }

    fn by_name<'a>(subs: &'a [Subject], prefix: &str) -> &'a Subject {
        subs.iter().find(|s| s.name.starts_with(prefix)).unwrap_or_else(|| panic!("no subject {prefix}"))
    }

    #[test]
    fn creates_one_subject_per_discipline_without_duplicates() {
        let c = loaded();
        let r = import_subjects(&c, false).unwrap();
        assert_eq!(r, ImportReport { created: DISCIPLINES, ..Default::default() });
        let subs = all(&c);
        assert_eq!(subs.len(), DISCIPLINES);
        assert_eq!(store::bound_disciplines(&c).unwrap().len(), DISCIPLINES);

        // Full schedule names, short names from the suggestion logic.
        let asd = by_name(&subs, "Алгоритми та структури даних");
        assert_eq!(asd.short_name.as_deref(), Some("АСД"));
        assert_eq!(by_name(&subs, "Англійська мова").short_name.as_deref(), Some("АМ"));

        // Running it again changes nothing.
        let again = import_subjects(&c, false).unwrap();
        assert_eq!(again, ImportReport::default());
        assert_eq!(all(&c).len(), DISCIPLINES);
    }

    #[test]
    fn teachers_come_with_roles_and_without_duplicates() {
        let c = loaded();
        import_subjects(&c, false).unwrap();
        let subs = all(&c);

        let asd = by_name(&subs, "Алгоритми та структури даних");
        assert_eq!(asd.teachers.len(), 2);
        assert_eq!(asd.teacher_roles["Кленовий Максим Ігорович"], ["prac"]);
        assert_eq!(asd.teacher_roles["Вишнева Ганна Сергіївна"], ["lec"]);

        // One person, several roles, listed once and in lec → prac → lab order.
        let discrete = by_name(&subs, "Комп'ютерна дискретна математика");
        assert_eq!(discrete.teachers, ["Луговська Віра Романівна"]);
        assert_eq!(discrete.teacher_roles["Луговська Віра Романівна"], ["lec", "prac"]);
        let prog = by_name(&subs, "Основи програмування");
        assert_eq!(prog.teacher_roles["Липовецький Юрій Павлович"], ["lec", "lab"]);
    }

    #[test]
    fn existing_subject_is_linked_and_gets_missing_teachers() {
        let c = loaded();
        let mut mine = subjects::sample("АСД");
        mine.teachers = vec!["вишнева  ганна сергіївна".into()]; // same person, different spelling
        let mine = subjects::create_db(&c, &mine).unwrap();
        let mut also = subjects::sample("Англійська мова");
        also.color = "#6366f1".into();
        subjects::create_db(&c, &also).unwrap();

        let r = import_subjects(&c, false).unwrap();
        assert_eq!((r.created, r.linked), (DISCIPLINES - 2, 2));
        assert_eq!(all(&c).len(), DISCIPLINES); // no extra АСД, no second Англійська

        let after = subjects::get_db(&c, mine.id).unwrap();
        assert_eq!(after.teachers, ["вишнева  ганна сергіївна", "Кленовий Максим Ігорович"]); // no duplicate
        assert_eq!(after.teacher_roles["вишнева  ганна сергіївна"], ["lec"]);
        assert_eq!(after.teacher_roles["Кленовий Максим Ігорович"], ["prac"]);
        let bound = store::lessons(&c).unwrap().into_iter().find(|l| l.name.starts_with("Алгоритми")).unwrap();
        assert_eq!(bound.subject_id, Some(mine.id));
    }

    #[test]
    fn matches_by_name_without_the_part_suffix() {
        let c = loaded();
        let mine = subjects::create_db(&c, &subjects::sample("Алгоритми та структури даних")).unwrap();
        let r = import_subjects(&c, false).unwrap();
        assert_eq!(r.linked, 1);
        assert!(all(&c).iter().filter(|s| s.name.starts_with("Алгоритми")).count() == 1);
        assert!(subjects::get_db(&c, mine.id).unwrap().teachers.len() == 2);
    }

    #[test]
    fn already_bound_disciplines_are_left_alone() {
        let c = loaded();
        let mine = subjects::create_db(&c, &subjects::sample("Моя англійська")).unwrap();
        store::bind_discipline(&c, "Англійська мова", Some(mine.id)).unwrap();
        import_subjects(&c, false).unwrap();
        // Not touched: no teachers added, and no second subject for it.
        assert!(subjects::get_db(&c, mine.id).unwrap().teachers.is_empty());
        assert_eq!(all(&c).len(), DISCIPLINES); // mine + 8 created
    }

    #[test]
    fn manual_import_tops_up_teachers_of_already_linked_subjects() {
        let c = loaded();
        let mut mine = subjects::sample("Алгоритми і структури даних"); // different wording than the schedule
        mine.short_name = Some("АСД".into());
        let mine = subjects::create_db(&c, &mine).unwrap();
        store::bind_discipline(&c, "Алгоритми та структури даних. Частина 1. Основи алгоритмізації", Some(mine.id)).unwrap();

        // Automatic run: linked subjects stay as the user left them.
        import_subjects(&c, false).unwrap();
        assert!(subjects::get_db(&c, mine.id).unwrap().teachers.is_empty());

        // Manual run adds the missing teachers once, then it is a no-op.
        let r = import_subjects(&c, true).unwrap();
        assert_eq!((r.created, r.updated), (0, 1));
        let after = subjects::get_db(&c, mine.id).unwrap();
        assert_eq!(after.teachers.len(), 2);
        assert_eq!(after.teacher_roles["Кленовий Максим Ігорович"], ["prac"]);
        assert_eq!(import_subjects(&c, true).unwrap().updated, 0);
        assert_eq!(all(&c).len(), DISCIPLINES);
    }

    #[test]
    fn deleted_subject_is_not_recreated_until_rebound() {
        let c = loaded();
        import_subjects(&c, false).unwrap();
        let pe = by_name(&all(&c), "Англійська мова").id;
        subjects::delete_db(&c, pe).unwrap();

        let r = import_subjects(&c, false).unwrap();
        assert_eq!((r.created, r.skipped_ignored), (0, 1));
        assert_eq!(all(&c).len(), DISCIPLINES - 1);

        // Manual re-create from the schedule binds it and lifts the ignore.
        let again = subjects::create_db(&c, &subjects::sample("Англійська мова")).unwrap();
        store::bind_discipline(&c, "Англійська мова", Some(again.id)).unwrap();
        assert!(store::ignored(&c).unwrap().is_empty());
        assert_eq!(import_subjects(&c, false).unwrap(), ImportReport::default());
    }

    /// Refresh the same schedule like the app does: in the background or by the user's click.
    fn refresh(c: &Connection, manual: bool) -> ImportReport {
        let today = weeks::parse_date("2026-12-05").unwrap();
        store::save_and_import(c, 990001, "ТС-01", FIXTURE, Some(2), today, manual).unwrap().unwrap()
    }

    #[test]
    fn manual_refresh_restores_deleted_subjects_but_background_refresh_does_not() {
        let c = test_conn();
        assert_eq!(refresh(&c, false).created, DISCIPLINES);
        let english = by_name(&all(&c), "Англійська мова").id;
        subjects::delete_db(&c, english).unwrap();
        assert_eq!(store::ignored(&c).unwrap().len(), 1);

        // Background refresh respects the ignore list.
        let r = refresh(&c, false);
        assert_eq!((r.created, r.skipped_ignored), (0, 1));
        assert_eq!(all(&c).len(), DISCIPLINES - 1);

        // The user's own refresh brings it back and clears the list.
        let r = refresh(&c, true);
        assert_eq!((r.created, r.skipped_ignored), (1, 0));
        assert_eq!(all(&c).len(), DISCIPLINES);
        assert!(store::ignored(&c).unwrap().is_empty());
        assert!(store::lessons(&c).unwrap().iter().filter(|l| l.name == "Англійська мова").all(|l| l.subject_id.is_some()));

        // Deleting after a manual refresh is remembered again.
        let english = by_name(&all(&c), "Англійська мова").id;
        subjects::delete_db(&c, english).unwrap();
        assert_eq!(store::ignored(&c).unwrap().len(), 1);
        assert_eq!(refresh(&c, false).created, 0);
        assert_eq!(all(&c).len(), DISCIPLINES - 1);
    }

    #[test]
    fn manual_refresh_also_clears_no_subject_choices_but_respects_the_auto_switch() {
        let c = test_conn();
        refresh(&c, false);
        store::bind_discipline(&c, "Англійська мова", None).unwrap(); // "no subject"
        let r = refresh(&c, false);
        assert_eq!((r.created, r.linked, r.skipped_ignored), (0, 0, 1));
        // The subject itself still exists, so the user's refresh links the discipline back to it.
        let r = refresh(&c, true);
        assert_eq!((r.created, r.linked, r.skipped_ignored), (0, 1, 0));
        assert_eq!(all(&c).len(), DISCIPLINES);
        assert!(store::ignored(&c).unwrap().is_empty());

        // With the switch off a refresh never creates anything, manual or not.
        let c = test_conn();
        set_prefs(&c, &ImportPrefs { auto_create: false }).unwrap();
        let today = weeks::parse_date("2026-12-05").unwrap();
        assert!(store::save_and_import(&c, 990001, "ТС-01", FIXTURE, Some(2), today, true).unwrap().is_none());
        assert!(all(&c).is_empty());
    }

    #[test]
    fn import_button_restores_deleted_subjects_too() {
        let c = loaded();
        import_subjects(&c, false).unwrap();
        let id = by_name(&all(&c), "Англійська мова").id;
        subjects::delete_db(&c, id).unwrap();
        assert_eq!(import_subjects(&c, false).unwrap().skipped_ignored, 1);
        assert_eq!(import_subjects(&c, true).unwrap().created, 1);
        assert!(store::ignored(&c).unwrap().is_empty());
    }

    #[test]
    fn choosing_no_subject_means_ignore() {
        let c = loaded();
        import_subjects(&c, false).unwrap();
        store::bind_discipline(&c, "Англійська мова", None).unwrap();
        assert!(store::ignored(&c).unwrap().contains("Англійська мова"));
        let r = import_subjects(&c, false).unwrap();
        assert_eq!((r.created, r.linked, r.skipped_ignored), (0, 0, 1));
    }

    #[test]
    fn colors_are_distinct_and_skip_taken_ones() {
        let c = loaded();
        let mut mine = subjects::sample("Моє");
        mine.color = PALETTE[0].to_uppercase(); // case does not matter
        subjects::create_db(&c, &mine).unwrap();
        import_subjects(&c, false).unwrap();

        let subs = all(&c);
        let auto: Vec<&str> = subs.iter().filter(|s| s.name != "Моє").map(|s| s.color.as_str()).collect();
        assert_eq!(auto.len(), DISCIPLINES);
        assert_eq!(auto.iter().collect::<HashSet<_>>().len(), DISCIPLINES, "colors repeat: {auto:?}");
        assert!(!auto.contains(&PALETTE[0]));
    }

    #[test]
    fn pick_color_prefers_unused_then_least_used() {
        assert_eq!(pick_color(&HashMap::new()), PALETTE[0]);
        let mut used: HashMap<String, usize> = PALETTE.iter().map(|c| (c.to_string(), 2)).collect();
        used.insert(PALETTE[5].to_string(), 1);
        assert_eq!(pick_color(&used), PALETTE[5]);
        used.insert(PALETTE[5].to_string(), 2);
        assert_eq!(pick_color(&used), PALETTE[0]); // all equal → first
    }

    #[test]
    fn identical_abbreviations_are_told_apart() {
        let c = loaded();
        import_subjects(&c, false).unwrap();
        let subs = all(&c);
        let m1 = by_name(&subs, "Історико-філософські засади суспільного розвитку (Модуль 1)");
        let m2 = by_name(&subs, "Історико-філософські засади суспільного розвитку (Модуль 2)");
        assert_eq!(m1.short_name.as_deref(), Some("ІЗСР 1"));
        assert_eq!(m2.short_name.as_deref(), Some("ІЗСР 2"));
        // Everyone else keeps the plain abbreviation.
        assert_eq!(by_name(&subs, "Лінійна алгебра").short_name.as_deref(), Some("ЛААГ"));
        let shorts: HashSet<_> = subs.iter().filter_map(|s| s.short_name.clone()).collect();
        assert_eq!(shorts.len(), DISCIPLINES);
    }

    #[test]
    fn your_subject_with_the_same_abbreviation_is_reused() {
        let c = loaded();
        let mut mine = subjects::sample("Алгебра");
        mine.short_name = Some("ЛААГ".into());
        let mine = subjects::create_db(&c, &mine).unwrap();
        let r = import_subjects(&c, false).unwrap();
        assert_eq!((r.created, r.linked), (DISCIPLINES - 1, 1));
        let algebra = store::lessons(&c).unwrap().into_iter().find(|l| l.name.starts_with("Лінійна алгебра")).unwrap();
        assert_eq!(algebra.subject_id, Some(mine.id));
        assert_eq!(all(&c).len(), DISCIPLINES);
    }

    #[test]
    fn auto_flag_controls_the_import_after_saving() {
        let today = weeks::parse_date("2026-12-05").unwrap();
        let c = test_conn();
        set_prefs(&c, &ImportPrefs { auto_create: false }).unwrap();
        let r = store::save_and_import(&c, 990001, "ТС-01", FIXTURE, Some(2), today, false).unwrap();
        assert!(r.is_none());
        assert!(all(&c).is_empty());
        // The manual import still works.
        assert_eq!(import_subjects(&c, false).unwrap().created, DISCIPLINES);

        let c = test_conn();
        assert!(prefs(&c).unwrap().auto_create); // on by default
        let r = store::save_and_import(&c, 990001, "ТС-01", FIXTURE, Some(2), today, false).unwrap().unwrap();
        assert_eq!(r.created, DISCIPLINES);
        // Refreshing the same schedule adds nothing new.
        let r = store::save_and_import(&c, 990001, "ТС-01", FIXTURE, Some(2), today, false).unwrap().unwrap();
        assert_eq!(r, ImportReport::default());
    }

    #[test]
    fn new_discipline_in_a_refresh_gets_its_own_subject() {
        let today = weeks::parse_date("2026-12-05").unwrap();
        let c = test_conn();
        store::save_and_import(&c, 990001, "ТС-01", FIXTURE, Some(2), today, false).unwrap();
        let extended = FIXTURE.replacen(
            r#""scheduleSecondWeek":["#,
            r#""scheduleSecondWeek":[{"day":"Нд","pairs":[{"lecturer":{"id":"x","name":"Новий В. В."},"type":"Лек","time":"08:30:00","name":"Нова дисципліна","location":null,"tag":"lec","dates":[]}]},"#,
            1,
        );
        assert_ne!(extended, FIXTURE);
        let r = store::save_and_import(&c, 990001, "ТС-01", &extended, Some(2), today, false).unwrap().unwrap();
        assert_eq!(r.created, 1);
        assert_eq!(all(&c).len(), DISCIPLINES + 1);
    }

    #[test]
    fn manual_edit_keeps_roles_only_for_remaining_teachers() {
        let c = loaded();
        import_subjects(&c, false).unwrap();
        let s = by_name(&all(&c), "Алгоритми та структури даних").clone();
        let input = SubjectInput {
            name: s.name.clone(),
            short_name: s.short_name.clone(),
            teachers: vec!["Кленовий Максим Ігорович".into()],
            color: s.color.clone(),
            links: vec![],
        };
        let after = subjects::update_db(&c, s.id, &input).unwrap();
        assert_eq!(after.teacher_roles.len(), 1);
        assert_eq!(after.teacher_roles["Кленовий Максим Ігорович"], ["prac"]);
    }
}
