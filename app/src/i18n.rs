//! Translations. Strings are marked with `t("…")` and translated from
//! gettext `.po` files in `po/`, built into the app so it works offline.
//! The language follows the desktop (LANGUAGE, LC_ALL, LC_MESSAGES, LANG)
//! unless one is chosen in Preferences.
//!
//! To add a language: copy `po/es.po` to `po/xx.po`, translate the
//! `msgstr` lines, and add it to `CATALOGS` below.

use std::collections::HashMap;
use std::sync::OnceLock;

/// (code, name in that language, catalog)
pub const CATALOGS: &[(&str, &str, &str)] = &[("es", "Español", include_str!("../../po/es.po"))];

static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();

/// The language to use: the Preferences choice ("" or "system" means follow
/// the desktop), else the environment.
pub fn pick(choice: &str) -> String {
    if !choice.is_empty() && choice != "system" {
        return choice.to_string();
    }
    for var in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(var) {
            let first = v.split(':').next().unwrap_or("");
            let code = first.split(['_', '.', '@']).next().unwrap_or("");
            if !code.is_empty() && code != "C" && code != "POSIX" {
                return code.to_lowercase();
            }
        }
    }
    "en".into()
}

/// Load the catalog for a language (call once at startup).
pub fn init(lang: &str) {
    let table = CATALOGS
        .iter()
        .find(|c| c.0 == lang)
        .map(|c| parse(c.2))
        .unwrap_or_default();
    let _ = TABLE.set(table);
    bible_core::refs::speak(lang);
}

/// Translate a string; untranslated strings come back as they are.
pub fn t(s: &str) -> String {
    TABLE
        .get()
        .and_then(|m| m.get(s))
        .filter(|x| !x.is_empty())
        .cloned()
        .unwrap_or_else(|| s.to_string())
}

/// Translate a fixed string where a `&'static str` is needed (match arms,
/// `if … else` labels). Each translation is stored once and kept for the
/// app's lifetime, so this can't grow without bound.
pub fn ts(s: &'static str) -> &'static str {
    let Some(tr) = TABLE.get().and_then(|m| m.get(s)).filter(|x| !x.is_empty()) else {
        return s;
    };
    static KEPT: std::sync::OnceLock<std::sync::Mutex<HashMap<&'static str, &'static str>>> =
        std::sync::OnceLock::new();
    let mut kept = KEPT.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    kept.entry(s).or_insert_with(|| Box::leak(tr.clone().into_boxed_str()))
}

fn unquote(line: &str) -> String {
    let l = line.trim();
    let l = l.strip_prefix('"').unwrap_or(l);
    let inner = l.strip_suffix('"').unwrap_or(l);
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// A small reader for gettext .po files: msgid/msgstr pairs, multi-line
/// strings, comments. (No plurals or contexts yet.)
pub fn parse(po: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let (mut id, mut st) = (String::new(), String::new());
    #[derive(PartialEq)]
    enum In {
        None,
        Id,
        Str,
    }
    let mut cur = In::None;
    let mut flush = |id: &mut String, st: &mut String| {
        if !id.is_empty() {
            map.insert(std::mem::take(id), std::mem::take(st));
        } else {
            st.clear();
        }
    };
    for line in po.lines() {
        let l = line.trim();
        if l.starts_with('#') || l.is_empty() {
            continue;
        }
        if let Some(rest) = l.strip_prefix("msgid ") {
            if cur == In::Str {
                flush(&mut id, &mut st);
            }
            id = unquote(rest);
            cur = In::Id;
        } else if let Some(rest) = l.strip_prefix("msgstr ") {
            st = unquote(rest);
            cur = In::Str;
        } else if l.starts_with('"') {
            match cur {
                In::Id => id.push_str(&unquote(l)),
                In::Str => st.push_str(&unquote(l)),
                In::None => {}
            }
        }
    }
    if cur == In::Str {
        flush(&mut id, &mut st);
    }
    map
}

/// Translated, with what goes in it: `with("{n} verses", &[("n", "3")])`.
pub fn with(s: &str, put: &[(&str, &str)]) -> String {
    put.iter().fold(t(s), |s, (k, v)| s.replace(&format!("{{{k}}}"), v))
}

/// How a date is said.
#[derive(Clone, Copy)]
pub enum Date {
    /// Wednesday, June 10, 2026
    Whole,
    /// June 10, 2026
    Day,
    /// June 10
    MonthDay,
    /// June 2026
    Month,
    /// Sat, Jun 13
    Short,
    /// Jun 13
    Shortest,
}

/// A date in the app's language.
pub fn date(d: chrono::NaiveDate, how: Date) -> String {
    let part = |f: &str| t(&d.format(f).to_string());
    let (day, year) = (d.format("%-d").to_string(), d.format("%Y").to_string());
    let (pattern, week, month) = match how {
        Date::Whole => ("{weekday}, {month} {day}, {year}", "%A", "%B"),
        Date::Day => ("{month} {day}, {year}", "%A", "%B"),
        Date::MonthDay => ("{month} {day}", "%A", "%B"),
        Date::Month => ("{month} {year}", "%A", "%B"),
        Date::Short => ("{weekday}, {month} {day} ", "%a", "%b"),
        Date::Shortest => ("{month} {day} ", "%a", "%b"),
    };
    with(pattern, &[("weekday", &part(week)), ("month", &part(month)), ("day", &day), ("year", &year)]).trim_end().to_string()
}

/// Years as the timeline writes them, "c. AD 27–30" or "586 BC", with the
/// letters where this language has them: "c. 27–30 d. C.".
pub fn years(s: &str) -> String {
    let (bc, ad) = (t("BC"), t("AD"));
    if ad == "AD" {
        return s.to_string();
    }
    let s = s.replace("BC", &bc);
    let mut parts = s.split("AD ");
    let mut out = parts.next().unwrap_or_default().to_string();
    for p in parts {
        let end = p.find(|c: char| !c.is_ascii_digit() && c != '–').unwrap_or(p.len());
        out.push_str(&format!("{} {ad}{}", &p[..end], &p[end..]));
    }
    out
}

/// A day of the church's year, which may be counted: "2nd week of Advent".
pub fn church(s: &str) -> String {
    let digits = s.chars().take_while(char::is_ascii_digit).count();
    match s.split_once(' ') {
        Some((nth, rest)) if digits > 0 => with(&format!("{{nth}} {rest}"), &[("nth", nth), ("n", &s[..digits])]),
        _ => t(s),
    }
}

/// For tests of words kept in tables, which the search of the code for
/// `t("…")` can't see.
#[cfg(test)]
pub fn in_spanish(key: &str) -> bool {
    parse(CATALOGS[0].2).contains_key(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_po() {
        let m = parse("# c\nmsgid \"\"\nmsgstr \"Content-Type: text/plain\\n\"\n\nmsgid \"Today\"\nmsgstr \"Hoy\"\n\nmsgid \"\"\n\"Two \"\n\"lines\"\nmsgstr \"Dos \\\"líneas\\\"\"\n");
        assert_eq!(m.get("Today").map(String::as_str), Some("Hoy"));
        assert_eq!(m.get("Two lines").map(String::as_str), Some("Dos \"líneas\""));
        assert!(!m.contains_key(""));
    }

    #[test]
    fn spanish_catalog_is_complete_and_sane() {
        let m = parse(CATALOGS[0].2);
        assert!(m.len() > 40, "{} strings", m.len());
        for (k, v) in &m {
            assert!(!v.is_empty(), "untranslated: {k}");
            // placeholders must survive translation
            assert_eq!(k.matches("{}").count(), v.matches("{}").count(), "{k}");
        }
    }

    /// The owner: "more Spanish". What's marked to be translated is.
    #[test]
    fn nothing_marked_for_translation_is_left_in_english() {
        fn files(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    files(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let have = parse(CATALOGS[0].2);
        let mut all = vec![];
        files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        let mut missing = vec![];
        for f in all {
            let name = f.file_name().unwrap().to_string_lossy().into_owned();
            if ["i18n.rs", "walks.rs", "golden.rs", "testutil.rs"].contains(&name.as_str()) {
                continue;
            }
            let text = std::fs::read_to_string(&f).unwrap();
            // (up to its tests: a module written here, not one in a file)
            let text = text.replace("\r\n", "\n");
            let tests = text.match_indices("#[cfg(test)]\nmod ").find(|(i, _)| text[*i..].lines().nth(1).is_some_and(|l| l.ends_with('{')));
            let text = &text[..tests.map_or(text.len(), |t| t.0)];
            for call in ["t(\"", "ts(\"", "with(\""] {
                for (i, _) in text.match_indices(call) {
                    if text[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                        continue; // another function, whose name ends so
                    }
                    let rest = &text[i + call.len() - 1..];
                    // (as the compiler reads it: \" and \\ and all)
                    let mut end = 1;
                    while !rest[end..].starts_with('"') {
                        end += if rest[end..].starts_with('\\') { 2 } else { rest[end..].chars().next().unwrap().len_utf8() };
                    }
                    let key = unquote(&rest[..=end]);
                    if key.chars().filter(|c| c.is_alphabetic()).count() > 1 && !have.contains_key(&key) {
                        missing.push(format!("{name}: {key}"));
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "po/es.po hasn't got:\n{}", missing.join("\n"));
    }

    #[test]
    fn dates_and_church_days_are_said_in_the_language() {
        let d = chrono::NaiveDate::from_ymd_opt(2026, 6, 10).unwrap();
        assert_eq!(date(d, Date::Whole), "Wednesday, June 10, 2026");
        assert_eq!(date(d, Date::Short), "Wed, Jun 10");
        assert_eq!(church("2nd week of Advent"), "2nd week of Advent");
        // (the language is set once for a whole run, so the catalog itself)
        let es = parse(CATALOGS[0].2);
        assert_eq!(es["{weekday}, {month} {day}, {year}"], "{weekday}, {day} de {month} de {year}");
        assert_eq!(es["{nth} week of Advent"], "{n}.ª semana de Adviento");
    }

    #[test]
    fn picks_language_from_environment_shape() {
        assert_eq!(pick("es"), "es");
    }

    #[test]
    fn the_catalog_is_loaded_once_and_strings_come_back_translated_or_as_they_are() {
        // English: no catalog, so the tests' strings stay as written
        init("en");
        assert_eq!(t("Today"), "Today");
        assert_eq!(t("A string nobody translated"), "A string nobody translated");
        assert_eq!(ts("Today"), ts("Today"), "kept, so it can be borrowed for good");
        assert_eq!(parse("msgid \"a\\tb\"\nmsgstr \"x\\ty\\\"\n")["a\tb"], "x\ty");
    }
}
