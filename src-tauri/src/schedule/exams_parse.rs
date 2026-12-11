//! Session schedule: parsing of the API answer (`GET /schedule/exams/group?groupId=`).
//!
//! A real entry looks like
//! `{"daysLeft":21,"id":"…","date":"2026-12-28T08:30:00","lecturerName":"…","lecturerId":"…",
//!   "lecturer":{"id":"…","name":"…"},"room":null,"subjectShort":null,
//!   "subject":"Основи програмування. Частина 1. Базові конструкції (екзамен)",
//!   "group":"ТС-01","groupId":990001,"type":"Exam"}`.
//! The parser stays tolerant anyway: every field is optional, unknown `type` values are fine and an
//! unreadable date becomes an `unknown` date (kept as received) with a log line.

use crate::error::{AppError, AppResult};
use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Europe::Kyiv;
use serde_json::Value;

use super::groups::normalize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Exam,
    Credit,
    Consultation,
    Unknown,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Exam => "exam",
            Kind::Credit => "credit",
            Kind::Consultation => "consultation",
            Kind::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedExam {
    pub ext_key: String,
    pub discipline: String,
    pub short_name: Option<String>,
    pub kind: Kind,
    pub starts_at: Option<DateTime<Utc>>,
    pub has_time: bool,
    pub date_raw: String,
    pub room: Option<String>,
    pub lecturer: Option<String>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Parsed {
    pub exams: Vec<ParsedExam>,
    /// Entries without any usable name.
    pub skipped: usize,
    /// Entries whose date could not be read (kept, shown as received).
    pub unknown_dates: usize,
}

fn fold(s: &str) -> String {
    s.trim().to_lowercase().replace('i', "і")
}

/// The API `type`: `Exam` and `Assessment` (залік); `Credit` / `Consultation` by guess. Anything else is not trusted.
fn kind_from_type(t: &str) -> Option<Kind> {
    match t.trim().to_lowercase().as_str() {
        "exam" => Some(Kind::Exam),
        "assessment" | "credit" | "zalik" => Some(Kind::Credit),
        "consultation" => Some(Kind::Consultation),
        _ => None,
    }
}

/// A discipline name without the notes the API appends in brackets.
#[derive(Debug, PartialEq)]
pub struct Suffixes {
    pub name: String,
    /// From the outermost «(екзамен)» / «(зал)» style note.
    pub kind: Option<Kind>,
    /// The «(N перескладання)» note as written.
    pub retake: Option<String>,
}

/// Cuts every trailing «(екзамен)», «(екз)», «(залік)», «(зал)», «(консультація)» and
/// «(N перескладання)» (any case, any order), so the name can be matched with a subject.
/// Other brackets stay, and so does a name that is nothing but a note.
pub fn split_suffixes(name: &str) -> Suffixes {
    let mut out = Suffixes { name: name.trim().to_string(), kind: None, retake: None };
    loop {
        let Some((rest, note)) = out.name.strip_suffix(')').and_then(|n| n.rsplit_once('(')) else { break };
        let rest = rest.trim_end_matches([' ', '.', ',', '-', '–']);
        if rest.is_empty() {
            break;
        }
        let word = fold(note);
        let word = word.trim_end_matches('.');
        let kind = match word {
            "екзамен" | "екз" | "іспит" => Some(Kind::Exam),
            "залік" | "зал" => Some(Kind::Credit),
            "консультація" => Some(Kind::Consultation),
            _ => None,
        };
        if word.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start() == "перескладання" {
            out.retake = out.retake.or_else(|| Some(note.trim().to_string()));
        } else if kind.is_some() {
            out.kind = out.kind.or(kind);
        } else {
            break;
        }
        out.name = rest.to_string();
    }
    out
}

fn text(v: &Value, key: &str) -> Option<String> {
    match v.get(key)? {
        Value::String(s) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn local_to_utc(dt: NaiveDateTime) -> Option<DateTime<Utc>> {
    Kyiv.from_local_datetime(&dt).earliest().map(|d| d.with_timezone(&Utc))
}

fn from_millis(ms: i64) -> Option<DateTime<Utc>> {
    // below 1e11 the number is seconds, not milliseconds
    DateTime::from_timestamp_millis(if ms.abs() < 100_000_000_000 { ms * 1000 } else { ms })
}

/// Reads a date in any of the supported formats. Returns (instant, has_time).
/// Time without a zone is Europe/Kyiv; a date without time becomes 00:00 Kyiv with `has_time = false`.
pub fn parse_date(v: &Value) -> Option<(DateTime<Utc>, bool)> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).and_then(from_millis).map(|d| (d, true)),
        Value::String(s) => parse_date_str(s.trim()),
        _ => None,
    }
}

fn parse_date_str(s: &str) -> Option<(DateTime<Utc>, bool)> {
    if s.is_empty() {
        return None;
    }
    if s.chars().all(|c| c.is_ascii_digit()) && s.len() >= 9 {
        return from_millis(s.parse().ok()?).map(|d| (d, true));
    }
    // RFC 3339 / ISO with an explicit zone
    if let Ok(d) = DateTime::parse_from_rfc3339(s) {
        return Some((d.with_timezone(&Utc), true));
    }
    let s = s.replace(',', " ");
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    for f in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%d %H:%M", "%d.%m.%Y %H:%M:%S", "%d.%m.%Y %H:%M", "%d.%m.%y %H:%M"] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(&s, f) {
            return local_to_utc(dt).map(|d| (d, true));
        }
    }
    for f in ["%Y-%m-%d", "%d.%m.%Y", "%d.%m.%y"] {
        if let Ok(d) = NaiveDate::parse_from_str(&s, f) {
            return local_to_utc(d.and_time(NaiveTime::MIN)).map(|d| (d, false));
        }
    }
    None
}

/// FNV-1a, hex. Only used to build a key when the API gives no id.
fn fnv(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn entries(v: &Value) -> AppResult<&Vec<Value>> {
    match v {
        Value::Array(a) => Ok(a),
        Value::Object(o) => ["exams", "data", "items", "result", "results"]
            .iter()
            .find_map(|k| o.get(*k).and_then(Value::as_array))
            .ok_or_else(|| AppError::Invalid("exams: unexpected object".into())),
        _ => Err(AppError::Invalid("exams: unexpected json".into())),
    }
}

/// An empty body or `[]` gives an empty result (= "not published yet"). Broken JSON is an error.
pub fn parse_exams(raw: &str) -> AppResult<Parsed> {
    let raw = raw.trim();
    let mut out = Parsed::default();
    if raw.is_empty() {
        return Ok(out);
    }
    let v: Value = serde_json::from_str(raw)?;
    if v.as_object().is_some_and(|o| o.is_empty()) || v.is_null() {
        return Ok(out);
    }
    for e in entries(&v)? {
        let discipline = text(e, "subject").or_else(|| text(e, "subjectShort"));
        let Some(discipline) = discipline else {
            log::warn!("exams: an entry without a subject was skipped");
            out.skipped += 1;
            continue;
        };
        let date_raw = match e.get("date") {
            Some(Value::String(s)) => s.trim().to_string(),
            Some(Value::Null) | None => String::new(),
            Some(other) => other.to_string(),
        };
        let parsed = e.get("date").and_then(parse_date);
        if parsed.is_none() {
            log::warn!("exams: unknown date format {date_raw:?} for {discipline:?}");
            out.unknown_dates += 1;
        }
        let Suffixes { name, kind: suffix_kind, retake } = split_suffixes(&discipline);
        // The retake note stays in the stored name (there is no column for it): it keeps a retake
        // apart from the first attempt, and the view cuts it off again.
        let discipline = match retake {
            Some(note) => format!("{name} ({note})"),
            None => name,
        };
        let kind = text(e, "type").and_then(|t| kind_from_type(&t)).or(suffix_kind).unwrap_or(Kind::Unknown);
        let ext_key = text(e, "id").unwrap_or_else(|| fnv(&format!("{}|{}", normalize(&discipline), date_raw)));
        let lecturer = text(e, "lecturerName")
            .or_else(|| e.get("lecturer").and_then(|l| text(l, "name")));
        out.exams.push(ParsedExam {
            ext_key,
            kind,
            short_name: text(e, "subjectShort"),
            discipline,
            starts_at: parsed.map(|p| p.0),
            has_time: parsed.map(|p| p.1).unwrap_or(false),
            date_raw,
            room: text(e, "room"),
            lecturer,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const FIXTURE: &str = include_str!("../../tests/fixtures/exams_sample.json");

    fn utc(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }
    fn d(v: Value) -> Option<(DateTime<Utc>, bool)> {
        parse_date(&v)
    }

    #[test]
    fn date_formats() {
        // winter: Kyiv = UTC+2
        assert_eq!(d(json!("2026-12-21T12:20:00")), Some((utc("2026-12-21T10:20:00Z"), true)));
        assert_eq!(d(json!("2026-12-21 12:20")), Some((utc("2026-12-21T10:20:00Z"), true)));
        assert_eq!(d(json!("21.12.2026 12:20")), Some((utc("2026-12-21T10:20:00Z"), true)));
        assert_eq!(d(json!("21.12.2026, 12:20")), Some((utc("2026-12-21T10:20:00Z"), true)));
        // an explicit zone wins over Kyiv
        assert_eq!(d(json!("2026-12-21T12:20:00Z")), Some((utc("2026-12-21T12:20:00Z"), true)));
        assert_eq!(d(json!("2026-12-21T12:20:00.000+02:00")), Some((utc("2026-12-21T10:20:00Z"), true)));
        // milliseconds (number and numeric string), seconds
        assert_eq!(d(json!(1797848400000i64)), Some((utc("2026-12-21T10:20:00Z"), true)));
        assert_eq!(d(json!("1797848400000")), Some((utc("2026-12-21T10:20:00Z"), true)));
        assert_eq!(d(json!(1797848400)), Some((utc("2026-12-21T10:20:00Z"), true)));
        // date only: 00:00 Kyiv, no time
        assert_eq!(d(json!("28.12.2026")), Some((utc("2026-12-27T22:00:00Z"), false)));
        assert_eq!(d(json!("2026-12-28")), Some((utc("2026-12-27T22:00:00Z"), false)));
        // summer time
        assert_eq!(d(json!("2026-06-10T12:00:00")), Some((utc("2026-06-10T09:00:00Z"), true)));
    }

    #[test]
    fn unknown_dates_do_not_panic() {
        for v in [json!("післязавтра"), json!(""), json!(null), json!(true), json!({"a": 1}), json!("31.02.2026 10:00")] {
            assert_eq!(parse_date(&v), None, "{v}");
        }
    }

    #[test]
    fn suffix_is_split_off_in_any_case() {
        let case = |n: &str| {
            let s = split_suffixes(n);
            (s.name, s.kind)
        };
        assert_eq!(case("Фізика (екзамен)"), ("Фізика".into(), Some(Kind::Exam)));
        assert_eq!(case("Англійська мова (ЗАЛІК)"), ("Англійська мова".into(), Some(Kind::Credit)));
        assert_eq!(case("Вища математика (Консультація) "), ("Вища математика".into(), Some(Kind::Consultation)));
        assert_eq!(case("Основи програмування. Частина 1. Базові конструкції (екзамен)").0, "Основи програмування. Частина 1. Базові конструкції");
        // only a known word at the very end; other brackets and the whole name stay
        assert_eq!(case("Історія (Модуль 1)"), ("Історія (Модуль 1)".into(), None));
        assert_eq!(case("Екзамен з історії"), ("Екзамен з історії".into(), None));
        assert_eq!(case("(екзамен)"), ("(екзамен)".into(), None));
        assert_eq!(case("Фізика (екзамен) (залік)").1, Some(Kind::Credit));
    }

    #[test]
    fn every_suffix_and_their_combinations_leave_a_clean_name() {
        let case = |n: &str| {
            let s = split_suffixes(n);
            (s.name, s.kind, s.retake)
        };
        let retake = |s: &str| Some(s.to_string());
        for (input, kind) in [
            ("ПК (зал)", Some(Kind::Credit)),
            ("ПК (залік)", Some(Kind::Credit)),
            ("ПК (зал) (залік)", Some(Kind::Credit)),
            ("ПК (екз)", Some(Kind::Exam)),
            ("ПК (екз) (екзамен)", Some(Kind::Exam)),
            ("ПК (ЗАЛ.)", Some(Kind::Credit)),
        ] {
            assert_eq!(case(input), ("ПК".to_string(), kind, None), "{input}");
        }
        assert_eq!(case("Фізика (1 перескладання)"), ("Фізика".into(), None, retake("1 перескладання")));
        assert_eq!(case("Фізика (2 Перескладання) "), ("Фізика".into(), None, retake("2 Перескладання")));
        assert_eq!(case("Фізика (перескладання)"), ("Фізика".into(), None, retake("перескладання")));
        assert_eq!(case("ПК (зал) (1 перескладання)"), ("ПК".into(), Some(Kind::Credit), retake("1 перескладання")));
        assert_eq!(case("ПК (2 перескладання) (екзамен)"), ("ПК".into(), Some(Kind::Exam), retake("2 перескладання")));
        // other brackets stay, also in front of the known ones
        assert_eq!(case("Історія (Модуль 1) (зал)"), ("Історія (Модуль 1)".into(), Some(Kind::Credit), None));
        assert_eq!(case("(зал)"), ("(зал)".into(), None, None));
    }

    #[test]
    fn a_retake_keeps_its_suffix_in_the_stored_name_only() {
        let p = parse_exams(r#"[{"subject":"Фізика (екзамен)"},{"subject":"Фізика (1 перескладання)"},
                                {"subject":"ПК (зал) (залік)","type":"Assessment"}]"#)
            .unwrap();
        let names: Vec<_> = p.exams.iter().map(|e| e.discipline.as_str()).collect();
        assert_eq!(names, ["Фізика", "Фізика (1 перескладання)", "ПК"]);
        assert_eq!(p.exams[2].kind, Kind::Credit);
    }

    #[test]
    fn assessment_is_a_credit() {
        let p = parse_exams(r#"[{"subject":"X","type":"Assessment"}]"#).unwrap();
        assert_eq!(p.exams[0].kind, Kind::Credit);
    }

    #[test]
    fn kind_comes_from_the_type_then_from_the_suffix() {
        let kind = |e: &str| parse_exams(&format!("[{e}]")).unwrap().exams[0].kind;
        assert_eq!(kind(r#"{"subject":"X","type":"Exam"}"#), Kind::Exam);
        assert_eq!(kind(r#"{"subject":"X","type":"exam"}"#), Kind::Exam);
        assert_eq!(kind(r#"{"subject":"X","type":"Credit"}"#), Kind::Credit);
        assert_eq!(kind(r#"{"subject":"X","type":"Consultation"}"#), Kind::Consultation);
        // the type wins over the suffix; an unknown type falls back to the suffix, then to «Іспит/залік»
        assert_eq!(kind(r#"{"subject":"X (залік)","type":"Exam"}"#), Kind::Exam);
        assert_eq!(kind(r#"{"subject":"X (залік)","type":"Whatever"}"#), Kind::Credit);
        assert_eq!(kind(r#"{"subject":"X (консультація)"}"#), Kind::Consultation);
        assert_eq!(kind(r#"{"subject":"X","type":"Whatever"}"#), Kind::Unknown);
        assert_eq!(kind(r#"{"subject":"X","type":5}"#), Kind::Unknown);
        assert_eq!(kind(r#"{"subject":"Залік або екзамен"}"#), Kind::Unknown);
    }

    #[test]
    fn real_format_fixture_is_read() {
        let p = parse_exams(FIXTURE).unwrap();
        assert_eq!((p.exams.len(), p.skipped, p.unknown_dates), (4, 0, 0));
        let prog = &p.exams[0];
        assert_eq!(prog.ext_key, "00000000-0000-4000-8000-000000000001");
        assert_eq!(prog.discipline, "Основи тестування. Частина 1. Базові конструкції", "the suffix is removed");
        assert_eq!(prog.kind, Kind::Exam);
        // 2026-12-28T08:30:00 has no zone → Europe/Kyiv (UTC+2 in winter)
        assert_eq!(prog.starts_at, Some(utc("2026-12-28T06:30:00Z")));
        assert!(prog.has_time);
        assert_eq!((prog.room.as_deref(), prog.lecturer.as_deref(), prog.short_name.as_deref()), (Some("101-18"), Some("Тестенко Тест Тестович"), None));
        // room null → none; type Credit
        let en = &p.exams[1];
        assert_eq!((en.discipline.as_str(), en.kind, en.room.clone()), ("Англійська мова", Kind::Credit, None));
        // an unknown type with a suffix
        assert_eq!((p.exams[2].discipline.as_str(), p.exams[2].kind), ("Вища математика", Kind::Consultation));
        // an unknown type without a suffix, no lecturer at all
        let phys = &p.exams[3];
        assert_eq!((phys.kind, phys.lecturer.clone(), phys.room.clone()), (Kind::Unknown, None, None));
    }

    #[test]
    fn lecturer_from_the_nested_object_when_the_flat_name_is_missing() {
        let p = parse_exams(r#"[{"subject":"X","lecturer":{"id":"1","name":"Тестенко Т."}}]"#).unwrap();
        assert_eq!(p.exams[0].lecturer.as_deref(), Some("Тестенко Т."));
    }

    #[test]
    fn empty_and_odd_answers() {
        for raw in ["", "  ", "[]", "{}", "null", r#"{"exams":[]}"#] {
            assert_eq!(parse_exams(raw).unwrap(), Parsed::default(), "{raw:?}");
        }
        assert_eq!(parse_exams(r#"{"data":[{"subject":"Х","date":"2026-12-21 10:00"}]}"#).unwrap().exams.len(), 1);
        assert!(parse_exams("<html>403</html>").is_err());
        assert!(parse_exams(r#"{"error":"nope"}"#).is_err());
        assert!(parse_exams("42").is_err());
    }

    #[test]
    fn tolerant_to_missing_and_odd_fields() {
        let p = parse_exams(r#"[{"subjectShort":"АСД"}, {}, 5, {"subject":"Х","date":"колись","room":7,"id":12}]"#).unwrap();
        assert_eq!(p.exams.len(), 2);
        assert_eq!(p.skipped, 2);
        assert_eq!(p.unknown_dates, 2);
        assert_eq!(p.exams[0].discipline, "АСД");
        assert_eq!(p.exams[0].starts_at, None);
        assert_eq!((p.exams[1].ext_key.as_str(), p.exams[1].room.as_deref(), p.exams[1].date_raw.as_str()), ("12", Some("7"), "колись"));
    }

    #[test]
    fn key_is_stable_without_id() {
        let a = parse_exams(r#"[{"subject":"Фізика","date":"2026-12-28"}]"#).unwrap().exams[0].ext_key.clone();
        let b = parse_exams(r#"[{"subject":" фізика ","date":"2026-12-28"}]"#).unwrap().exams[0].ext_key.clone();
        assert_eq!(a, b);
    }
}
