//! Keeps the code in line with the architecture diagram in docs/ARCHITECTURE.md.
//!
//! Every module of the app sits in one layer. A view may use helpers, the
//! shell's `ctx` and the library crates, but never another view; a helper
//! never uses a view. These tests read each module's `crate::` paths and fail
//! when one crosses a line, or when a module is missing from the diagram.

use std::collections::BTreeSet;
use std::path::Path;

/// Starts the app and holds what every view shares.
const SHELL: &[&str] = &["main", "window", "ctx"];

/// The pages in the sidebar, one module each.
const VIEWS: &[&str] = &[
    "today", "reader", "books", "plans", "children", "timeline", "search", "notes_view", "bookmarks",
    "library", "prefs", "about", "wordstudy", "journey", "atlas", "fasting", "crossrefs", "fathers", "versemap", "welcome", "studies_view", "tour", "upgrade", "drawings",
];

/// Shared code and widgets the views are built from.
const HELPERS: &[&str] = &[
    "render", "i18n", "loader", "config", "log", "theme", "wiki", "history", "audio",
    "mpris", "sounds", "splash", "searchprovider", "export", "present", "initial", "update",
    "map", "placed", "xrefflow", "crossrefs_data", "fathers_data", "article", "shelf", "jobs", "statusbar", "peek", "connections", "connections_art", "drawing_panel", "theme_picker", "pets", "stories", "authors", "characters", "familytree", "accent", "gallery", "hexbox", "lang", "versemap_data", "trail", "suggest", "sections", "colours", "note_format", "fresh", "clock", "carry", "state", "sync", "golden", "speech", "tabs", "studies", "translations", "report", "architecture", "testutil", "walks", "note_about", "note_print", "study_notes", "notes_two", "folder", "gather", "onefile", "takeaway",
];

fn layer(m: &str) -> Option<&'static str> {
    if SHELL.contains(&m) {
        Some("shell")
    } else if VIEWS.contains(&m) {
        Some("view")
    } else if HELPERS.contains(&m) {
        Some("helper")
    } else {
        None
    }
}

fn src() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// Each module's name and its source, without its tests. Files in a folder
/// (reader/) belong to the folder's module.
fn modules() -> Vec<(String, String)> {
    let mut out = vec![];
    let mut walk = vec![src()];
    while let Some(dir) = walk.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk.push(p);
                continue;
            }
            if p.extension().is_none_or(|x| x != "rs") {
                continue;
            }
            let rel = p.strip_prefix(src()).unwrap();
            let name = rel
                .components()
                .next()
                .unwrap()
                .as_os_str()
                .to_string_lossy()
                .trim_end_matches(".rs")
                .to_string();
            let text = std::fs::read_to_string(&p).unwrap();
            // a file that is only tests ("#[cfg(test)] mod elsewhere;") can
            // use any page, as the tests inside a file can
            let stem = p.file_stem().unwrap().to_string_lossy().to_string();
            let parent = std::fs::read_to_string(p.with_file_name("mod.rs")).unwrap_or_default();
            if parent.replace("\r\n", "\n").contains(&format!("#[cfg(test)]\nmod {stem};")) {
                continue;
            }
            out.push((name, without_tests(&text)));
        }
    }
    out
}

/// `text` with each `#[cfg(test)] mod … { … }` block taken out, wherever it is.
fn without_tests(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("#[cfg(test)]") {
        out.push_str(&rest[..i]);
        let after = &rest[i..];
        let Some(open) = after.find('{') else { return out };
        let mut depth = 0;
        let mut end = after.len();
        for (k, c) in after[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = open + k + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// The modules `text` names with `crate::name` or `use crate::{a, b::c}`.
fn uses(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = text;
    while let Some(i) = rest.find("crate::") {
        rest = &rest[i + 7..];
        if let Some(group) = rest.strip_prefix('{') {
            // top-level names in a braced group
            let mut depth = 0;
            let mut word = String::new();
            let mut at_start = true;
            for c in group.chars() {
                match c {
                    '{' => depth += 1,
                    '}' if depth == 0 => break,
                    '}' => depth -= 1,
                    ',' if depth == 0 => at_start = true,
                    c if depth == 0 && at_start && (c.is_alphanumeric() || c == '_') => {
                        word.push(c)
                    }
                    _ if !word.is_empty() => {
                        out.insert(std::mem::take(&mut word));
                        at_start = false;
                    }
                    _ => {}
                }
            }
            if !word.is_empty() {
                out.insert(word);
            }
        } else {
            let w: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            out.insert(w);
        }
    }
    out
}

/// Every `crate::` path that crosses a line, as "from -> to".
fn crossings() -> BTreeSet<String> {
    let mut bad = BTreeSet::new();
    for (from, text) in modules() {
        if from == "walks" || from == "golden" {
            continue; // tests of the whole window, from the top
        }
        let Some(lf) = layer(&from) else { continue };
        for to in uses(&text) {
            let Some(lt) = layer(&to) else { continue }; // a function in main.rs
            if to == from {
                continue;
            }
            let ok = match (lf, lt) {
                ("shell", _) => true,
                (_, "shell") => to == "ctx" || to == "main",
                ("view", "helper") | ("helper", "helper") => true,
                _ => false,
            };
            if !ok {
                bad.insert(format!("{from} ({lf}) -> {to} ({lt})"));
            }
        }
    }
    bad
}

#[test]
fn views_and_helpers_keep_to_their_layers() {
    let bad = crossings();
    assert!(
        bad.is_empty(),
        "these modules cross the layers in docs/ARCHITECTURE.md's diagram:\n  {}",
        bad.into_iter().collect::<Vec<_>>().join("\n  ")
    );
}

#[test]
fn every_module_is_in_the_diagram() {
    let readme = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/ARCHITECTURE.md")).unwrap();
    let section = readme
        .split("## How it fits together")
        .nth(1)
        .expect("docs/ARCHITECTURE.md has a 'How it fits together' section")
        .split("\n## ")
        .next()
        .unwrap();
    let mut missing = vec![];
    let mut seen = BTreeSet::new();
    for (name, _) in modules() {
        if !seen.insert(name.clone()) {
            continue;
        }
        if layer(&name).is_none() {
            missing.push(format!("{name}: not in SHELL, VIEWS or HELPERS"));
        } else if name != "architecture" && name != "testutil" && name != "walks" && name != "main" && !section.contains(&name) {
            missing.push(format!("{name}: not named in docs/ARCHITECTURE.md's diagram"));
        }
    }
    for m in SHELL.iter().chain(VIEWS).chain(HELPERS) {
        if !seen.contains(*m) {
            missing.push(format!("{m}: listed here but has no file"));
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
fn skips_test_blocks_anywhere() {
    let t = without_tests("a\n#[cfg(test)]\nmod t { fn x() { crate::b::y(); } }\nc crate::d::e");
    assert_eq!(uses(&t).into_iter().collect::<Vec<_>>(), ["d"]);
}

#[test]
fn reads_braced_imports() {
    let u = uses("use crate::{config::Config, i18n::t};\nlet x = crate::render::spans(a);");
    assert_eq!(u.into_iter().collect::<Vec<_>>(), ["config", "i18n", "render"]);
}

/// The app's colour sets live in colours.rs alone, so a setting that
/// changes them reaches every view: no view keeps its own copy of a set's
/// colours, its own distance scale, or a fixed gradient for the key.
#[test]
fn colour_sets_are_defined_in_one_place() {
    // values only the colour sets use (the classic highlights are GNOME's
    // palette, which accents use too, so they're found through these)
    let only_sets = [
        "#f0e442", "#0077bb", "#cc3311", "#66ccee", "#cc79a7", "#ee6677", "0x0d0887", "0xf0f921", "0.933, 0.467", "0.94, 0.44, 0.37",
        "0.0, 0.447, 0.698", "* 0.78", "fn hue(", "fn distance_colour(t",
        // the parts of the Bible, eras, lanes, fasting kinds and marks
        "0xe69f00", "0x88ccee", "0xddcc77", "0.85, 0.55, 0.35", "0.45, 0.60, 0.95", "group_colour(g: &str) ->", "GROUPS: [",
        "0x77aadd", "0xffaabb", "0x99c1f1", "0x8ff0a4", "ERA_COLOURS", "fn lane_colour(",
        "0x33bbee", "#9141ac, 0.22", "#c061cb", "0.96, 0.76, 0.07", "0.95, 0.76, 0.31", "#f2c14e", "#f6d32d",
    ];
    let mut found = vec![];
    for (name, text) in modules() {
        if name == "colours" || name == "architecture" {
            continue;
        }
        for v in only_sets {
            if text.to_lowercase().contains(&v.to_lowercase()) {
                found.push(format!("  {name}: {v}"));
            }
        }
    }
    let css = std::fs::read_to_string(src().join("style.css")).unwrap();
    for kind in ["fast-strict", "fast-day", "fast-abstinence", "fast-free"] {
        if css.lines().any(|l| l.contains(&format!(".{kind}")) && l.contains("background")) {
            found.push(format!("  style.css: a fixed colour for .{kind} (build it from crate::colours in theme.rs)"));
        }
    }
    if css.contains("linear-gradient") {
        found.push("  style.css: a fixed gradient (build it from crate::colours in theme.rs)".into());
    }
    assert!(found.is_empty(), "colours defined outside colours.rs:\n{}", found.join("\n"));
}

/// The owner, online: "You're not connected to the internet", on the first
/// press after opening the Flatpak. GTK's NetworkMonitor says no until its
/// answer comes: try the thing itself, and say what went wrong.
#[test]
fn nothing_asks_whether_there_s_internet_before_trying() {
    let word = ["Network", "Monitor"].concat();
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().flatten().map(|f| f.path()).filter(|f| f.is_file()) {
        let uses = std::fs::read_to_string(&f).unwrap().lines().any(|l| l.contains(&word) && !l.trim_start().starts_with("//"));
        assert!(!uses, "{}", f.display());
    }
}

/// The owner: the card with just those verses, "anywhere there's a ref, not
/// just commentary". A link to a verse that goes off to its chapter instead
/// is a page that does it differently.
#[test]
fn every_link_to_a_verse_opens_the_card() {
    fn walk(d: &Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let mut files = vec![];
    walk(&src(), &mut files);
    let mut bad = vec![];
    for f in files.iter().filter(|f| !f.ends_with("architecture.rs")) {
        let text = std::fs::read_to_string(f).unwrap();
        for (i, _) in text.match_indices("connect_activate_link(") {
            let here: String = text[i..].lines().take(16).collect::<Vec<_>>().join("\n");
            let own = here.find("Propagation::Stop\n").map_or(here.as_str(), |e| &here[..e]);
            if own.contains("open_ref(") {
                bad.push(format!("{}:{}", f.display(), text[..i].lines().count()));
            }
        }
    }
    assert!(bad.is_empty(), "these go to the chapter, without peek::at: {bad:#?}");
}
