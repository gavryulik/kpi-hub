//! The app-wide search. Names only: nothing inside files is read. Pure ranking over a list of
//! documents; the page only shows the result.

use crate::schedule::groups::normalize;
use serde::Serialize;

pub const LIMIT: usize = 20;

/// In the order the groups are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Subject,
    Work,
    /// A manual deadline.
    Deadline,
    Material,
    Exam,
    Page,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub group: Group,
    pub id: i64,
    pub subject_id: Option<i64>,
    pub title: String,
    /// Work kind, or `file` / `link` of a material.
    pub kind: Option<String>,
    pub number: Option<i64>,
    pub status: Option<String>,
    /// Exam start.
    pub date: Option<String>,
    /// Route of an app page.
    pub path: Option<String>,
    /// The subject (of a work, a material, a deadline) is in «Архів».
    pub archived: bool,
}

impl Hit {
    pub fn new(group: Group, id: i64, title: impl Into<String>) -> Self {
        Hit { group, id, subject_id: None, title: title.into(), kind: None, number: None, status: None, date: None, path: None, archived: false }
    }
}

/// Something findable: what to show and which texts lead to it.
#[derive(Debug, Clone)]
pub struct Doc {
    pub hit: Hit,
    /// Names.
    pub primary: Vec<String>,
    /// Other ways in (teachers), ranked below a name.
    pub secondary: Vec<String>,
}

/// A text as its words: runs of letters or of digits («лаб3» is two words), each normalized the way
/// group names are (case, Latin letters that look like Cyrillic ones). Apostrophes join a word.
fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut last: Option<bool> = None; // was the previous character a digit?
    for c in text.chars().filter(|c| !matches!(c, '\'' | '’' | 'ʼ' | '`')) {
        if !c.is_alphanumeric() {
            last = None;
            continue;
        }
        let digit = c.is_numeric();
        if last != Some(digit) {
            out.push(String::new());
        }
        out.last_mut().expect("just pushed").push(c);
        last = Some(digit);
    }
    out.iter().map(|w| normalize(w)).collect()
}

const FROM_START: u32 = 0;
const FROM_A_WORD: u32 = 1;
const BY_WORDS: u32 = 2;
const FROM_THE_MIDDLE: u32 = 3;

/// Does `query` stand at byte `at` of `text` without cutting a number in two («3» is not in «30»)?
fn whole_numbers(text: &str, at: usize, query: &str) -> bool {
    let digit = |c: Option<char>| c.is_some_and(|c| c.is_numeric());
    let cut_before = digit(query.chars().next()) && digit(text[..at].chars().next_back());
    let cut_after = digit(query.chars().next_back()) && digit(text[at + query.len()..].chars().next());
    !cut_before && !cut_after
}

/// How well one text answers the query (smaller is better), spaces and hyphens ignored.
fn score(text: &str, query: &[String]) -> Option<u32> {
    let words = words(text);
    let joined = words.concat();
    let wanted = query.concat();
    if wanted.is_empty() {
        return None;
    }
    let found: Vec<usize> = joined.match_indices(&wanted).map(|(at, _)| at).filter(|&at| whole_numbers(&joined, at, &wanted)).collect();
    let starts: Vec<usize> = words.iter().scan(0, |at, w| Some(std::mem::replace(at, *at + w.len()))).collect();
    if found.contains(&0) {
        return Some(FROM_START);
    }
    if found.iter().any(|at| starts.contains(at)) {
        return Some(FROM_A_WORD);
    }
    // every word of the query begins some word of the text: «лаб 3», «теор граф»
    let begins = |q: &String| {
        words.iter().any(|w| if q.starts_with(|c: char| c.is_numeric()) { w == q } else { w.starts_with(q.as_str()) })
    };
    if query.iter().all(begins) {
        return Some(BY_WORDS);
    }
    (!found.is_empty()).then_some(FROM_THE_MIDDLE)
}

fn score_doc(doc: &Doc, query: &[String]) -> Option<u32> {
    let best = |texts: &[String]| texts.iter().filter_map(|t| score(t, query)).min();
    let primary = best(&doc.primary).map(|s| s * 2);
    let secondary = best(&doc.secondary).map(|s| s * 2 + 1);
    primary.into_iter().chain(secondary).min()
}

/// At most `LIMIT` hits, grouped. The places are shared: the best of every group go in before the
/// second best of any, so a long list of works does not push everything else out.
pub fn rank(docs: Vec<Doc>, query: &str) -> Vec<Hit> {
    let query = words(query);
    let mut found: Vec<(u32, Hit)> = docs.into_iter().filter_map(|d| Some((score_doc(&d, &query)?, d.hit))).collect();
    found.sort_by_cached_key(|(score, hit)| (hit.group, *score, hit.title.to_lowercase()));

    let mut place = 0;
    let mut picked: Vec<(u32, usize, usize)> = vec![]; // score, place in its group, position
    for (i, (score, hit)) in found.iter().enumerate() {
        place = if i > 0 && found[i - 1].1.group == hit.group { place + 1 } else { 0 };
        picked.push((*score, place, i));
    }
    picked.sort_unstable();
    picked.truncate(LIMIT);
    let mut keep: Vec<usize> = picked.into_iter().map(|p| p.2).collect();
    keep.sort_unstable();
    keep.into_iter().map(|i| found[i].1.clone()).collect()
}

#[cfg(test)]
mod tests;
