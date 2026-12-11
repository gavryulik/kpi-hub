use super::KpiGroup;
use crate::{commands::settings, db::now_iso, error::AppResult};
use rusqlite::{params, Connection, OptionalExtension};

/// Case-insensitive key where Latin letters that look like Cyrillic ones are treated as Cyrillic
/// (i/і, o/о, …); spaces, hyphens and underscores are ignored. No transliteration.
pub fn normalize(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '–' | '—' | '_'))
        .map(|c| match c {
            'a' => 'а',
            'b' => 'в',
            'c' => 'с',
            'e' => 'е',
            'h' => 'н',
            'i' => 'і',
            'k' => 'к',
            'm' => 'м',
            'o' => 'о',
            'p' => 'р',
            't' => 'т',
            'x' => 'х',
            'y' => 'у',
            c => c,
        })
        .collect()
}

pub fn save_all(c: &Connection, groups: &[KpiGroup]) -> AppResult<usize> {
    let tx = c.unchecked_transaction()?;
    tx.execute("DELETE FROM kpi_groups", [])?;
    {
        let mut st = tx.prepare("INSERT OR REPLACE INTO kpi_groups (id, name, faculty, norm) VALUES (?1, ?2, ?3, ?4)")?;
        for g in groups {
            st.execute(params![g.id, g.name.trim(), g.faculty, normalize(&g.name)])?;
        }
    }
    settings::set(&tx, "groups_fetched_at", &now_iso())?;
    tx.commit()?;
    Ok(groups.len())
}

pub fn count(c: &Connection) -> AppResult<i64> {
    Ok(c.query_row("SELECT COUNT(*) FROM kpi_groups", [], |r| r.get(0))?)
}

fn like_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<KpiGroup> {
    Ok(KpiGroup { id: r.get(0)?, name: r.get(1)?, faculty: r.get(2)? })
}

/// Prefix matches first (shortest first), then substring matches.
pub fn search(c: &Connection, query: &str, limit: usize) -> AppResult<Vec<KpiGroup>> {
    let q = normalize(query);
    if q.is_empty() {
        return Ok(vec![]);
    }
    let esc = like_escape(&q);
    let mut st = c.prepare(
        "SELECT id, name, faculty FROM kpi_groups
         WHERE norm LIKE ?1 || '%' ESCAPE '\\'
            OR norm LIKE '%' || ?1 || '%' ESCAPE '\\'
         ORDER BY (norm LIKE ?1 || '%' ESCAPE '\\') DESC, length(norm), name
         LIMIT ?2",
    )?;
    let rows = st.query_map(params![esc, limit as i64], row)?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Exact match after normalization ("ТС-О01" with Latin O finds "ТС-о01").
pub fn find_exact(c: &Connection, name: &str) -> AppResult<Option<KpiGroup>> {
    Ok(c.query_row("SELECT id, name, faculty FROM kpi_groups WHERE norm = ?1", [normalize(name)], row).optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_conn;

    fn g(id: i64, name: &str) -> KpiGroup {
        KpiGroup { id, name: name.into(), faculty: "ФІОТ".into() }
    }

    fn seeded() -> Connection {
        let c = test_conn();
        save_all(&c, &[g(990001, "ТС-о01"), g(990002, "ТС-о02"), g(990003, "ТС-01"), g(5000, "ХХ-о01"), g(7000, "ЯЯ-31e")]).unwrap();
        c
    }

    #[test]
    fn normalize_lookalikes_case_and_separators() {
        let target = normalize("ТС-о01");
        for v in ["тс-о01", "ТС О01", "TС-O01", "тc-o01", "тсо01", "ТС_о01"] {
            assert_eq!(normalize(v), target, "{v}");
        }
        assert_ne!(normalize("ts-o01"), target); // Latin s is not a lookalike of Cyrillic с — no transliteration
    }

    #[test]
    fn exact_and_search() {
        let c = seeded();
        assert_eq!(find_exact(&c, "TC-O01").unwrap().unwrap().id, 990001);
        assert_eq!(find_exact(&c, "ЯЯ-31е").unwrap().unwrap().id, 7000); // Cyrillic е finds Latin e in source
        assert!(find_exact(&c, "ТС-о99").unwrap().is_none());

        let names: Vec<_> = search(&c, "тс-о0", 10).unwrap().into_iter().map(|g| g.name).collect();
        assert_eq!(names, ["ТС-о01", "ТС-о02"]);
        let names: Vec<_> = search(&c, "о01", 10).unwrap().into_iter().map(|g| g.name).collect();
        assert_eq!(names, ["ТС-о01", "ХХ-о01"]);
        assert!(search(&c, "  ", 10).unwrap().is_empty());
        assert!(search(&c, "%", 10).unwrap().is_empty());
        assert_eq!(count(&c).unwrap(), 5);
    }
}
