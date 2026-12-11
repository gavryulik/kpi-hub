use crate::{
    commands::{assignments, deadlines, subjects},
    db::Db,
    error::AppResult,
    notifier::kind_label,
    schedule::exams,
    search::{self, Doc, Group, Hit},
    topic,
};
use chrono::{DateTime, Utc};
use rusqlite::Connection;
use serde::Deserialize;
use tauri::State;

/// An app page: its title lives in the interface texts, so the interface sends it.
#[derive(Debug, Clone, Deserialize)]
pub struct Page {
    pub path: String,
    pub title: String,
}

/// Everything that can be found. Names and titles only — no file contents, no descriptions.
pub(crate) fn documents(c: &Connection, pages: &[Page], now: DateTime<Utc>) -> AppResult<Vec<Doc>> {
    let mut docs = vec![];
    for s in subjects::list_db(c)? {
        let mut primary = vec![s.name.clone()];
        primary.extend(s.short_name.clone());
        docs.push(Doc { hit: Hit::new(Group::Subject, s.id, s.name), primary, secondary: s.teachers });
    }
    for w in assignments::list_db(c, None)? {
        let number = w.number.map(|n| n.to_string()).unwrap_or_default();
        let topic = topic::topic_of(&w.kind, w.number, &w.title);
        // «лаб 3» through the label, «лр 3» through the usual short spellings
        let mut primary: Vec<String> = std::iter::once(kind_label(&w.kind))
            .chain(topic::aliases(&w.kind).iter().copied())
            .map(|name| format!("{name} {number} {topic}"))
            .collect();
        primary.push(topic);
        let hit = Hit {
            subject_id: Some(w.subject_id),
            kind: Some(w.kind),
            number: w.number,
            status: Some(w.status),
            ..Hit::new(Group::Work, w.id, w.title)
        };
        docs.push(Doc { hit, primary, secondary: vec![] });
    }
    for d in deadlines::list_manual_db(c)? {
        let hit = Hit {
            subject_id: d.subject_id,
            status: d.done.then(|| "done".to_string()),
            date: Some(d.due_at),
            ..Hit::new(Group::Deadline, d.id, d.title.clone())
        };
        docs.push(Doc { hit, primary: vec![d.title], secondary: vec![] });
    }
    let mut materials = c.prepare("SELECT id, subject_id, kind, title FROM materials")?;
    let rows = materials.query_map([], |r| {
        let title: String = r.get(3)?;
        Ok(Hit { subject_id: r.get(1)?, kind: r.get(2)?, ..Hit::new(Group::Material, r.get(0)?, title) })
    })?;
    for hit in rows {
        let hit = hit?;
        docs.push(Doc { primary: vec![hit.title.clone()], hit, secondary: vec![] });
    }
    for e in exams::view(c, now)?.exams {
        let mut primary = vec![e.discipline.clone()];
        primary.extend(e.short_name);
        let hit = Hit { date: e.starts_at, ..Hit::new(Group::Exam, e.id, e.discipline) };
        docs.push(Doc { hit, primary, secondary: vec![] });
    }
    let archived = crate::archive::archived_ids(c)?;
    for d in &mut docs {
        let subject = if d.hit.group == Group::Subject { Some(d.hit.id) } else { d.hit.subject_id };
        d.hit.archived = subject.is_some_and(|id| archived.contains(&id));
    }
    for (i, page) in pages.iter().enumerate() {
        let hit = Hit { path: Some(page.path.clone()), ..Hit::new(Group::Page, i as i64, page.title.clone()) };
        docs.push(Doc { primary: vec![page.title.clone()], hit, secondary: vec![] });
    }
    Ok(docs)
}

#[tauri::command]
pub fn search(db: State<Db>, query: String, pages: Vec<Page>) -> AppResult<Vec<Hit>> {
    let query: String = query.chars().take(100).collect();
    db.with(|c| Ok(search::rank(documents(c, &pages, crate::clock::now())?, &query)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_conn;

    fn find(c: &Connection, query: &str) -> Vec<(Group, String)> {
        let pages = [Page { path: "/tasks".into(), title: "Завдання".into() }];
        let docs = documents(c, &pages, "2026-12-09T10:00:00Z".parse().unwrap()).unwrap();
        search::rank(docs, query).into_iter().map(|h| (h.group, h.title)).collect()
    }

    #[test]
    fn subjects_works_materials_and_pages_are_found_by_their_names() {
        let c = test_conn();
        let mut s = subjects::sample("Алгоритми та структури даних");
        s.short_name = Some("АСД".into());
        s.teachers = vec!["Ковальчук Олена".into()];
        let id = subjects::create_db(&c, &s).unwrap().id;
        let mut work = assignments::sample(id, None);
        work.number = Some(3);
        work.title = "Бінарні купи".into();
        work.description = "секретний опис".into();
        assignments::create_db(&c, &work).unwrap();
        c.execute(
            "INSERT INTO materials (subject_id, kind, title, url, added_at) VALUES (?1, 'link', 'Лекції про купи', 'https://example.com/x', 'now')",
            [id],
        )
        .unwrap();
        c.execute(
            "INSERT INTO exams (source, ext_key, discipline, first_seen_at, updated_at) VALUES ('kpi', '1', 'Алгоритми та структури даних', 'now', 'now')",
            [],
        )
        .unwrap();

        c.execute(
            "INSERT INTO deadlines (title, due_at, created_at) VALUES ('Внесок за гуртожиток', '2026-12-20T10:00:00Z', 'now')",
            [],
        )
        .unwrap();

        let name = "Алгоритми та структури даних".to_string();
        assert_eq!(find(&c, "асд"), [(Group::Subject, name.clone())]);
        assert_eq!(find(&c, "ковальч"), [(Group::Subject, name.clone())]);
        assert_eq!(find(&c, "алгор"), [(Group::Subject, name.clone()), (Group::Exam, name)]);
        for query in ["лаб 3", "лр3", "лабораторна №3"] {
            assert_eq!(find(&c, query), [(Group::Work, "Бінарні купи".to_string())], "{query}");
        }
        assert_eq!(find(&c, "купи"), [(Group::Work, "Бінарні купи".into()), (Group::Material, "Лекції про купи".into())]);
        assert_eq!(find(&c, "завдан"), [(Group::Page, "Завдання".to_string())]);
        assert_eq!(find(&c, "внесок"), [(Group::Deadline, "Внесок за гуртожиток".to_string())]);
        // neither the description of a work nor the address of a link is searched
        assert!(find(&c, "секретний").is_empty() && find(&c, "example").is_empty());
    }
}
