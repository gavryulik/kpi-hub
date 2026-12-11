//! Texts the user sees (errors, notifications, the tray) use the plain hyphen only. Reads the string
//! literals of the sources outside tests; comments and the `char`s that parse typed text are free.

use std::{fs, path::Path};

/// String literals outside comments and `#[cfg(test)]` items.
fn literals(code: &str) -> Vec<String> {
    let c: Vec<char> = code.chars().collect();
    let starts = |i: usize, s: &str| s.chars().enumerate().all(|(k, x)| c.get(i + k) == Some(&x));
    let (mut out, mut i, mut depth) = (Vec::new(), 0, 0usize);
    // set by `#[cfg(test)]`: the item that follows is skipped up to the end of its braces
    let (mut pending, mut skip_above) = (false, None::<usize>);
    while i < c.len() {
        if starts(i, "//") {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if starts(i, "/*") {
            while i < c.len() && !starts(i, "*/") {
                i += 1;
            }
            i += 2;
        } else if starts(i, "#[cfg(test)]") {
            pending = true;
            i += 12;
        } else if c[i] == '\'' {
            // a char literal; a lifetime has no closing quote right after
            if c.get(i + 1) == Some(&'\\') {
                i += 3;
                while i < c.len() && c[i] != '\'' {
                    i += 1;
                }
                i += 1;
            } else if c.get(i + 2) == Some(&'\'') {
                i += 3;
            } else {
                i += 1;
            }
        } else if c[i] == '"' {
            let hashes = c[..i].iter().rev().take_while(|x| **x == '#').count();
            let raw = i > hashes && c[i - hashes - 1] == 'r';
            let end = format!("\"{}", "#".repeat(if raw { hashes } else { 0 }));
            let mut s = String::new();
            i += 1;
            while i < c.len() && !starts(i, &end) {
                if !raw && c[i] == '\\' {
                    s.push(c[i]);
                    i += 1;
                }
                s.push(c[i]);
                i += 1;
            }
            i += end.len();
            if skip_above.is_none() && !pending {
                out.push(s);
            }
        } else {
            match c[i] {
                '{' => {
                    if pending && skip_above.is_none() {
                        skip_above = Some(depth);
                        pending = false;
                    }
                    depth += 1;
                }
                '}' => {
                    depth = depth.saturating_sub(1);
                    if skip_above == Some(depth) {
                        skip_above = None;
                    }
                }
                ';' if skip_above.is_none() => pending = false,
                _ => {}
            }
            i += 1;
        }
    }
    out
}

fn dashed(s: &str) -> bool {
    s.contains(['\u{2013}', '\u{2014}'])
}

fn check(dir: &Path, found: &mut Vec<String>, read: &mut usize) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            check(&path, found, read);
        } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("tests.rs") && !path.ends_with("dash_guard.rs") {
            *read += 1;
            let code = fs::read_to_string(&path).unwrap();
            found.extend(literals(&code).into_iter().filter(|s| dashed(s)).map(|s| format!("{}: {s}", path.display())));
        }
    }
}

#[test]
fn reads_literals_but_not_comments_chars_or_tests() {
    let code = "// \"—\"\nfn a<'x>() { let c = '—'; let q = '\"'; f(\"one — two\", r#\"\"raw\" –\"#); }\n\
                #[cfg(test)]\nmod tests { fn b() { \"— in a test\"; } }\nfn c() { \"after —\"; }";
    let found: Vec<_> = literals(code).into_iter().filter(|s| dashed(s)).collect();
    assert_eq!(found, ["one — two", "\"raw\" –", "after —"]);
}

#[test]
fn no_long_dashes_in_user_facing_strings() {
    let (mut found, mut read) = (Vec::new(), 0);
    check(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found, &mut read);
    assert!(read > 20, "read only {read} files");
    assert!(found.is_empty(), "long dashes:\n{}", found.join("\n"));
}
