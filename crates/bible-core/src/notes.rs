//! Notes and highlights, stored as plain Markdown files the user owns:
//!
//! ```text
//! <root>/Bible/43 John/John 03.md
//! ---
//! book: John
//! chapter: 3
//! highlights:
//!   - {verse: 16, color: promises}
//! ---
//!
//! ## 3:16
//! The gift precedes the response — compare [Eph 2:8](bible://Eph.2.8).
//! ```
//!
//! Notes on more than a verse come first, before any verse's, under headings
//! of their own: "## Chapter 3", "## 3:14-18", and "## 3:16 (2)" for a second
//! note on a verse. 0.25 takes what's there for text of your own and keeps it
//! word for word (tests/notes_through_025.rs). Notes on a whole book are in
//! "John.md" beside its chapters, each under "## Whole book". The format in
//! full is in docs/ARCHITECTURE.md.

use crate::refs::{find_refs, Ref};
use crate::v11n;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A highlight on part of a verse: character offsets into the verse's plain text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RangeHighlight {
    pub verse: u16,
    pub from: usize,
    pub to: usize,
    pub color: String,
    /// the highlighted words, kept so the Markdown file reads well in Obsidian
    pub text: String,
}

/// What a note is on. (In this order in a file.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum About {
    /// in the book's own file
    Book,
    Chapter,
    /// from and to, the same for one verse
    Verses(u16, u16),
}

impl About {
    pub fn verse(v: u16) -> About {
        About::Verses(v, v)
    }

    /// Whether it's on this verse, by itself or among others.
    pub fn covers(&self, v: u16) -> bool {
        match *self {
            About::Verses(a, b) => a <= v && v <= b,
            _ => v > 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub about: About,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChapterNotes {
    /// whole-verse highlights
    pub highlights: BTreeMap<u16, String>,
    /// highlights on part of a verse
    pub ranges: Vec<RangeHighlight>,
    /// each verse's own note, or the first of them
    pub notes: BTreeMap<u16, String>,
    /// Every other note: on more than a verse, and a verse's second, third…
    /// (Only on a verse that has one in `notes` too.)
    pub more: Vec<Note>,
    /// Text before the first "## c:v" heading that isn't ours: kept verbatim.
    pub preamble: String,
    /// Front matter that isn't ours (tags, aliases…), line by line: kept verbatim.
    pub front: Vec<String>,
}

impl ChapterNotes {
    pub fn is_empty(&self) -> bool {
        self.highlights.is_empty()
            && self.ranges.is_empty()
            && self.notes.is_empty()
            && self.more.is_empty()
            && self.preamble.trim().is_empty()
            && self.front.is_empty()
    }

    /// Every note with something in it: on the book or chapter, then by verse.
    pub fn all(&self) -> Vec<Note> {
        let mut out: Vec<Note> = self.notes.iter().map(|(v, t)| Note { about: About::verse(*v), text: t.clone() }).chain(self.more.iter().cloned()).filter(|n| !n.text.trim().is_empty()).collect();
        out.sort_by_key(|n| n.about);
        out
    }

    /// The notes on exactly this, in order.
    pub fn of(&self, about: About) -> Vec<&str> {
        let first = match about {
            About::Verses(a, b) if a == b => self.notes.get(&a),
            _ => None,
        };
        first.into_iter().chain(self.more.iter().filter(|n| n.about == about).map(|n| &n.text)).map(String::as_str).collect()
    }

    /// One more note; its place among those on the same.
    pub fn add(&mut self, about: About, text: &str) -> usize {
        let nth = self.of(about).len();
        match about {
            About::Verses(a, b) if a == b && nth == 0 => {
                self.notes.insert(a, text.to_string());
            }
            _ => {
                let at = self.more.iter().position(|n| n.about > about).unwrap_or(self.more.len());
                self.more.insert(at, Note { about, text: text.to_string() });
            }
        }
        nth
    }

    /// Writes the nth note on this again, or adds it if there's none.
    pub fn set(&mut self, about: About, nth: usize, text: &str) {
        match self.slot(about, nth) {
            Some(s) => *s = text.to_string(),
            None => {
                self.add(about, text);
            }
        }
    }

    fn slot(&mut self, about: About, nth: usize) -> Option<&mut String> {
        let mut nth = nth;
        if let About::Verses(a, b) = about {
            if a == b && self.notes.contains_key(&a) {
                if nth == 0 {
                    return self.notes.get_mut(&a);
                }
                nth -= 1;
            }
        }
        self.more.iter_mut().filter(|n| n.about == about).nth(nth).map(|n| &mut n.text)
    }

    /// Takes the nth note on this away, and gives its words.
    pub fn take(&mut self, about: About, nth: usize) -> Option<String> {
        let had = std::mem::take(self.slot(about, nth)?);
        match about {
            About::Verses(a, b) if a == b && nth == 0 => {
                self.notes.remove(&a);
                self.first_on_each_verse();
            }
            _ => {
                let own = matches!(about, About::Verses(a, b) if a == b) as usize;
                let at = self.more.iter().enumerate().filter(|(_, n)| n.about == about).nth(nth - own)?.0;
                self.more.remove(at);
            }
        }
        Some(had)
    }

    /// A verse whose first note is gone: the next is its first.
    fn first_on_each_verse(&mut self) {
        let mut i = 0;
        while i < self.more.len() {
            match self.more[i].about {
                About::Verses(a, b) if a == b && !self.notes.contains_key(&a) => {
                    let n = self.more.remove(i);
                    self.notes.insert(a, n.text);
                }
                _ => i += 1,
            }
        }
    }

    pub fn ranges_for(&self, verse: u16) -> impl Iterator<Item = &RangeHighlight> {
        self.ranges.iter().filter(move |r| r.verse == verse)
    }

    /// Add a part-verse highlight, replacing any overlap in the same verse.
    pub fn add_range(&mut self, r: RangeHighlight) {
        self.remove_range(r.verse, r.from, r.to);
        self.ranges.push(r);
        self.ranges.sort_by_key(|x| (x.verse, x.from));
    }

    /// Remove part-verse highlights overlapping [from, to).
    pub fn remove_range(&mut self, verse: u16, from: usize, to: usize) {
        self.ranges
            .retain(|x| !(x.verse == verse && x.from < to && from < x.to));
    }
}

/// The app's own part of the notes folder: nothing in it is a note.
pub const APP_FILES: &str = "App files (used by Bible)";

#[derive(Debug, Clone)]
pub struct NotesStore {
    pub root: PathBuf,
    pub obsidian_links: bool,
}

impl NotesStore {
    pub fn new(root: impl Into<PathBuf>) -> NotesStore {
        NotesStore {
            root: root.into(),
            obsidian_links: true,
        }
    }

    /// Bible/43 John/John 03.md, numbered in canonical order; for chapter 0,
    /// the notes on the whole book, Bible/43 John/John.md.
    pub fn chapter_path(&self, book: &str, chapter: u16) -> PathBuf {
        let sys = v11n::system("KJVA");
        let kjv = v11n::kjv();
        let (num, name) = match kjv.book_index(book) {
            Some(i) => (i + 1, kjv.books[i].name.clone()),
            None => (
                sys.book_index(book).map(|i| i + 1).unwrap_or(99),
                Ref::new(book, 1, 0).english_name(),
            ),
        };
        let width = if kjv.book(book).map(|b| b.chapters()).unwrap_or(0) >= 100 {
            3
        } else {
            2
        };
        let dir = self.root.join("Bible").join(format!("{num:02} {name}"));
        if chapter == 0 {
            return dir.join(format!("{name}.md"));
        }
        dir.join(format!("{name} {:0width$}.md", chapter, width = width))
    }

    pub fn load(&self, book: &str, chapter: u16) -> ChapterNotes {
        self.try_load(book, chapter).unwrap_or_default()
    }

    /// A chapter's notes; none if there's no file yet, an error if there is
    /// one that can't be read (its text isn't UTF-8, no permission).
    pub fn try_load(&self, book: &str, chapter: u16) -> io::Result<ChapterNotes> {
        Ok(read_text(&self.chapter_path(book, chapter))?.map(|s| parse(&s, chapter)).unwrap_or_default())
    }

    /// Change a chapter's notes as they are on disk now, so what was written
    /// elsewhere meanwhile (Obsidian, the Notes page) stays.
    pub fn update(&self, book: &str, chapter: u16, f: impl FnOnce(&mut ChapterNotes)) -> io::Result<ChapterNotes> {
        let was = self.try_load(book, chapter)?;
        let mut n = was.clone();
        f(&mut n);
        if n != was {
            self.save(book, chapter, &n)?;
        }
        Ok(n)
    }

    /// Writes a chapter's file. A file there that can't be read is left alone.
    pub fn save(&self, book: &str, chapter: u16, n: &ChapterNotes) -> io::Result<PathBuf> {
        let path = self.chapter_path(book, chapter);
        read_text(&path)?;
        if n.is_empty() {
            let _ = fs::remove_file(&path);
            return Ok(path);
        }
        write_text(&path, &render(book, chapter, n, self.obsidian_links))?;
        Ok(path)
    }

    /// Every Markdown file under the notes folder, newest first.
    pub fn all_files(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        walk(&self.root, &mut out);
        out.sort_by_key(|p| std::cmp::Reverse(fs::metadata(p).and_then(|m| m.modified()).ok()));
        out
    }
}

/// Whether `a` has every paragraph of `b`.
fn has(a: &str, b: &str) -> bool {
    b.split("\n\n").all(|p| a.split("\n\n").any(|q| q.trim() == p.trim()))
}

/// Two writings of a note as one: one under the other, or the one that has
/// all of the other.
pub fn join(a: &str, b: &str) -> String {
    match (a.trim(), b.trim()) {
        (a, b) if b.is_empty() || has(a, b) => a.to_string(),
        (a, b) if a.is_empty() || has(b, a) => b.to_string(),
        (a, b) => format!("{a}\n\n{b}"),
    }
}

/// The same chapter written on two computers before they'd heard of each other:
/// nothing of either is lost. A verse with a note in both has one under the
/// other; a highlight in both stays as it's here. Of the other notes, those
/// that are only there are added.
pub fn both(here: &ChapterNotes, there: &ChapterNotes) -> ChapterNotes {
    let mut n = here.clone();
    for (v, t) in &there.notes {
        let one = n.notes.get(v).map_or(t.clone(), |h| join(h, t));
        n.notes.insert(*v, one);
    }
    for t in &there.more {
        if here.of(t.about).iter().any(|h| has(h, &t.text)) {
            continue;
        }
        // the same note, with more added to it there
        let fuller = (0..).zip(here.of(t.about)).filter(|(i, h)| (*i > 0 || !matches!(t.about, About::Verses(a, b) if a == b)) && has(&t.text, h)).map(|(i, _)| i).next();
        match fuller {
            Some(i) => n.set(t.about, i, &t.text),
            None => {
                n.add(t.about, &t.text);
            }
        }
    }
    for (v, c) in &there.highlights {
        n.highlights.entry(*v).or_insert_with(|| c.clone());
    }
    for r in &there.ranges {
        if !n.ranges.iter().any(|h| h.verse == r.verse && h.from < r.to && r.from < h.to) {
            n.ranges.push(r.clone());
        }
    }
    n.preamble = join(&here.preamble, &there.preamble);
    n.front = both_fronts(&here.front, &there.front);
    n
}

/// Two files' front matter as one: a list ("tags:") has what's in either,
/// anything else in both stays as it's here.
fn both_fronts(here: &[String], there: &[String]) -> Vec<String> {
    // each field with the lines that belong to it
    fn fields(l: &[String]) -> Vec<Vec<String>> {
        let mut out: Vec<Vec<String>> = vec![];
        for x in l {
            let new = !x.starts_with([' ', '\t', '-']) && x.contains(':');
            match out.last_mut().filter(|_| !new) {
                Some(f) => f.push(x.clone()),
                None => out.push(vec![x.clone()]),
            }
        }
        out
    }
    fn key(f: &[String]) -> &str {
        f[0].split(':').next().unwrap_or("").trim()
    }
    // what's in a list, written on one line or one under another
    fn items(f: &[String]) -> Option<Vec<String>> {
        let first = f[0].split_once(':')?.1.trim();
        if let Some(l) = first.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            return Some(l.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect());
        }
        let rest: Vec<String> = f[1..].iter().filter_map(|l| l.trim().strip_prefix('-').map(|x| x.trim().to_string())).collect();
        (first.is_empty() && !rest.is_empty()).then_some(rest)
    }
    let mut out = fields(here);
    for f in fields(there) {
        let Some(mine) = out.iter_mut().find(|m| key(m) == key(&f)) else {
            out.push(f);
            continue;
        };
        if let (Some(a), Some(b)) = (items(mine), items(&f)) {
            let more: Vec<String> = b.into_iter().filter(|x| !a.contains(x)).collect();
            if more.is_empty() {
                continue;
            }
            if mine.len() == 1 {
                mine[0] = format!("{}: [{}]", key(mine), a.into_iter().chain(more).collect::<Vec<_>>().join(", "));
            } else {
                mine.extend(more.into_iter().map(|x| format!("  - {x}")));
            }
        }
    }
    out.concat()
}

/// The file a copy is of, if a syncing program made it when both had changed:
/// "John 03.sync-conflict-20261231-101500-ABCDEF7.md" (Syncthing), "John 03
/// (conflicted copy 2026-12-31).md" (Nextcloud, Dropbox), "John 03 (1).md"
/// (Google Drive).
pub fn copy_of(p: &Path) -> Option<PathBuf> {
    let stem = p.file_name()?.to_str()?.strip_suffix(".md")?;
    let of = match stem.split_once(".sync-conflict-") {
        Some((of, _)) => of,
        None => {
            let (of, how) = stem.strip_suffix(')')?.rsplit_once(" (")?;
            let numbered = !how.is_empty() && how.len() < 3 && how.chars().all(|c| c.is_ascii_digit());
            if !numbered && !how.contains("conflicted copy") {
                return None;
            }
            of
        }
    };
    (!of.is_empty()).then(|| p.with_file_name(format!("{of}.md")))
}

/// Writes a chapter's notes to a file, as `NotesStore` does.
pub fn write_chapter(p: &Path, book: &str, chapter: u16, n: &ChapterNotes, links: bool) -> io::Result<()> {
    write_text(p, &render(book, chapter, n, links))
}

/// A chapter's notes from any file.
pub fn read_chapter(p: &Path, chapter: u16) -> io::Result<ChapterNotes> {
    Ok(read_text(p)?.map(|s| parse(&s, chapter)).unwrap_or_default())
}

/// A text file's words, or None if there's no such file.
pub fn read_text(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) if e.kind() == io::ErrorKind::InvalidData => Err(io::Error::new(e.kind(), "the file isn’t plain UTF-8 text")),
        Err(e) => Err(e),
    }
}

/// Write a file whole or not at all: beside it first, then in its place.
pub fn write_text(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("md.tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if !p
                .file_name()
                .map(|n| n.to_string_lossy().starts_with('.') || n == APP_FILES)
                .unwrap_or(false)
            {
                walk(&p, out);
            }
        } else if p.extension().map(|x| x == "md").unwrap_or(false) {
            out.push(p);
        }
    }
}

/// Turn plain references in a note into links, so Obsidian and this app can follow them.
pub fn linkify(text: &str) -> String {
    let mut out = String::new();
    let mut last = 0;
    for f in find_refs(text) {
        // skip refs already inside a [label](link)
        let before = &text[..f.start];
        if before.ends_with('[')
            || before
                .rfind("](")
                .map(|i| !before[i..].contains(')'))
                .unwrap_or(false)
        {
            continue;
        }
        out.push_str(&text[last..f.start]);
        out.push_str(&format!("[{}]({})", &text[f.start..f.end], f.r.uri()));
        last = f.end;
    }
    out.push_str(&text[last..]);
    out
}

/// Show stored notes without the link syntax: "[Eph 2:8](bible://Eph.2.8)" -> "Eph 2:8".
pub fn unlink(text: &str) -> String {
    link_re().replace_all(text, "$1").into_owned()
}

fn link_re() -> &'static regex::Regex {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    // no "[" in the label: "[see [Rom 5:8](bible://…)]" links the inside only
    RE.get_or_init(|| regex::Regex::new(r"\[([^\[\]]+)\]\(bible://[^)]+\)").unwrap())
}

/// Undo [`linkify`]: only links it would make itself, so one the person
/// wrote with words of their own ("[God's love](bible://…)") stays.
pub fn unlinkify(text: &str) -> String {
    link_re()
        .replace_all(text, |c: &regex::Captures| if linkify(&c[1]) == c[0] { c[1].to_string() } else { c[0].to_string() })
        .into_owned()
}

/// What a note's heading says it's on.
enum Head {
    /// "## 3:16": a verse's note, or more of it
    Verse(u16),
    /// any other: a note of its own
    Own(About),
}

/// "## 3:16", "## 3:16 (2)", "## 3:14-18", "## Chapter 3", and in a book's
/// file (chapter 0) "## Whole book".
fn heading(line: &str, chapter: u16) -> Option<Head> {
    let h = line.strip_prefix("## ")?.trim();
    if chapter == 0 {
        return (h == "Whole book").then_some(Head::Own(About::Book));
    }
    if h.strip_prefix("Chapter ").is_some_and(|c| c.trim().parse() == Ok(chapter)) {
        return Some(Head::Own(About::Chapter));
    }
    let (c, v) = h.split_once(':')?;
    if c.trim().parse() != Ok(chapter) {
        return None;
    }
    let v = v.trim();
    if let Ok(v) = v.parse() {
        return Some(Head::Verse(v));
    }
    if let Some((v, n)) = v.strip_suffix(')').and_then(|v| v.split_once(" (")) {
        return n.parse::<u16>().ok().and_then(|_| v.trim().parse().ok()).map(|v| Head::Own(About::verse(v)));
    }
    let (a, b) = v.split_once(['-', '–'])?;
    let (a, b) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    (a <= b).then_some(Head::Own(About::Verses(a, b)))
}

/// A line in a note that would pass for a note's heading gets a "\\" before
/// it, as Markdown has it, and loses it again when it's read.
fn guard(text: &str, chapter: u16) -> String {
    text.split('\n').map(|l| if heading(l.trim_start_matches('\\'), chapter).is_some() { format!("\\{l}") } else { l.to_string() }).collect::<Vec<_>>().join("\n")
}

fn unguard(line: &str, chapter: u16) -> &str {
    match line.strip_prefix('\\') {
        Some(l) if heading(l.trim_start_matches('\\'), chapter).is_some() => l,
        _ => line,
    }
}

fn render(book: &str, chapter: u16, n: &ChapterNotes, links: bool) -> String {
    let mut s = String::from("---\n");
    s.push_str(&format!("book: {book}\n"));
    if chapter > 0 {
        s.push_str(&format!("chapter: {chapter}\n"));
    }
    if !n.highlights.is_empty() || !n.ranges.is_empty() {
        s.push_str("highlights:\n");
        for (v, c) in &n.highlights {
            s.push_str(&format!("  - {{verse: {v}, color: {c}}}\n"));
        }
        for r in &n.ranges {
            let t = r.text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ");
            s.push_str(&format!(
                "  - {{verse: {}, color: {}, from: {}, to: {}, text: \"{}\"}}\n",
                r.verse, r.color, r.from, r.to, t
            ));
        }
    }
    for l in &n.front {
        s.push_str(l);
        s.push('\n');
    }
    s.push_str("---\n");
    if !n.preamble.trim().is_empty() {
        s.push('\n');
        s.push_str(n.preamble.trim_end());
        s.push('\n');
    }
    let body = |text: &str| {
        let t = guard(text.trim(), chapter);
        if links { linkify(&t) } else { t }
    };
    // before the verses': 0.25 keeps what's above the first verse as it is,
    // and would take these for part of the verse they came after
    let mut nth: BTreeMap<u16, usize> = BTreeMap::new();
    for m in n.more.iter().filter(|m| !m.text.trim().is_empty()) {
        let head = match m.about {
            About::Book => "Whole book".to_string(),
            About::Chapter => format!("Chapter {chapter}"),
            About::Verses(a, b) if a == b => {
                let i = nth.entry(a).or_insert(1);
                *i += 1;
                format!("{chapter}:{a} ({i})")
            }
            About::Verses(a, b) => format!("{chapter}:{a}-{b}"),
        };
        s.push_str(&format!("\n## {head}\n{}\n", body(&m.text)));
    }
    for (v, text) in n.notes.iter().filter(|(_, t)| !t.trim().is_empty()) {
        s.push_str(&format!("\n## {chapter}:{v}\n{}\n", body(text)));
    }
    s
}

/// One highlight's fields, from "verse: 16, color: promises" or from the
/// lines of a list item ("verse: 16", "color: promises"), as other programs
/// write the same thing.
#[derive(Default)]
struct Item {
    verse: Option<u16>,
    color: Option<String>,
    from: Option<usize>,
    to: Option<usize>,
    text: String,
}

impl Item {
    fn set(&mut self, field: &str) {
        let Some((k, v)) = field.split_once(':') else { return };
        let v = unquote(v.trim());
        match k.trim() {
            "verse" => self.verse = v.parse().ok(),
            "color" => self.color = Some(v),
            "from" => self.from = v.parse().ok(),
            "to" => self.to = v.parse().ok(),
            "text" => self.text = v,
            _ => {}
        }
    }

    fn add_to(self, n: &mut ChapterNotes) {
        match (self.verse, self.color, self.from, self.to) {
            (Some(verse), Some(color), Some(from), Some(to)) if to > from => {
                n.ranges.push(RangeHighlight { verse, from, to, color, text: self.text })
            }
            (Some(v), Some(c), _, _) => {
                n.highlights.insert(v, c);
            }
            _ => {}
        }
    }
}

/// A YAML value without its quotes.
fn unquote(v: &str) -> String {
    if let Some(x) = v.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        let mut out = String::new();
        let mut it = x.chars();
        while let Some(c) = it.next() {
            out.push(if c == '\\' { it.next().unwrap_or(c) } else { c });
        }
        return out;
    }
    match v.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')) {
        Some(x) => x.replace("''", "'"),
        None => v.to_string(),
    }
}

/// The parts of "a: 1, b: \"x, y\"" between its commas, not those in quotes.
fn fields(s: &str) -> Vec<&str> {
    let (mut out, mut start, mut quote, mut skip) = (vec![], 0, None, false);
    for (i, c) in s.char_indices() {
        if std::mem::take(&mut skip) {
            continue;
        }
        match (quote, c) {
            (Some('"'), '\\') => skip = true,
            (Some(q), c) if q == c => quote = None,
            (Some(_), _) => {}
            // a quote opens only at the start of a value: not in "Lord's"
            (None, '"' | '\'') if s[..i].trim_end().ends_with([':', ',']) => quote = Some(c),
            (None, ',') => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

/// The front matter's lines: our fields read, everything else kept.
fn parse_front(front: &str, n: &mut ChapterNotes) {
    let mut ours = false;
    let mut item: Option<Item> = None;
    for line in front.lines() {
        let l = line.trim();
        let inside = line.starts_with([' ', '\t', '-']) || l.is_empty();
        if !inside {
            let (key, value) = line.split_once(':').unwrap_or((line, ""));
            ours = matches!(key.trim(), "book" | "chapter" | "highlights");
            if key.trim() == "highlights" {
                // all on one line: [{verse: 16, color: promises}, …]
                for x in value.split('{').skip(1) {
                    let mut it = Item::default();
                    fields(x.rsplit_once('}').map_or(x, |y| y.0)).into_iter().for_each(|f| it.set(f));
                    it.add_to(n);
                }
            }
        }
        if !ours {
            n.front.push(line.to_string());
            continue;
        }
        if !inside {
            continue;
        }
        if let Some(rest) = l.strip_prefix('-') {
            if let Some(i) = item.take() {
                i.add_to(n);
            }
            let rest = rest.trim();
            let mut it = Item::default();
            match rest.strip_prefix('{').and_then(|x| x.strip_suffix('}')) {
                Some(inner) => fields(inner).into_iter().for_each(|f| it.set(f)),
                None => it.set(rest),
            }
            item = Some(it);
        } else if let Some(i) = item.as_mut() {
            i.set(l);
        }
    }
    if let Some(i) = item {
        i.add_to(n);
    }
}

fn parse(src: &str, chapter: u16) -> ChapterNotes {
    let mut n = ChapterNotes::default();
    // Windows line ends and a byte-order mark, from other editors
    let src = src.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut body = src.as_str();
    if let Some(rest) = src.strip_prefix("---\n") {
        let mut at = 0;
        let end = rest.split_inclusive('\n').find_map(|l| {
            let here = at;
            at += l.len();
            (l.trim_end() == "---").then_some(here)
        });
        if let Some(end) = end {
            parse_front(&rest[..end], &mut n);
            body = rest[at..].trim_start_matches('\n');
        }
    }
    let mut cur: Option<Head> = None;
    let mut buf = String::new();
    let flush = |cur: &Option<Head>, buf: &mut String, n: &mut ChapterNotes| {
        match cur {
            Some(Head::Verse(v)) => {
                // a verse headed twice: both its notes
                let t = unlinkify(buf.trim());
                let note = n.notes.entry(*v).or_default();
                if !note.is_empty() && !t.is_empty() {
                    note.push_str("\n\n");
                }
                note.push_str(&t);
            }
            Some(Head::Own(about)) => {
                let text = unlinkify(buf.trim());
                if !text.is_empty() {
                    n.more.push(Note { about: *about, text });
                }
            }
            None => n.preamble = buf.trim().to_string(),
        }
        buf.clear();
    };
    for line in body.lines() {
        if let Some(h) = heading(line, chapter) {
            flush(&cur, &mut buf, &mut n);
            cur = Some(h);
        } else {
            buf.push_str(if cur.is_some() { unguard(line, chapter) } else { line });
            buf.push('\n');
        }
    }
    flush(&cur, &mut buf, &mut n);
    n.first_on_each_verse();
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_copies_of_a_chapter_make_one_with_all_of_both() {
        let mut a = ChapterNotes::default();
        a.notes.insert(16, "from the desk".into());
        a.notes.insert(17, "the same\n\nand more".into());
        a.highlights.insert(16, "promises".into());
        let mut b = ChapterNotes::default();
        b.notes.insert(16, "from the laptop".into());
        b.notes.insert(17, "the same".into());
        b.notes.insert(3, "only there".into());
        b.highlights.insert(16, "sin".into());
        b.highlights.insert(3, "christ".into());
        let n = both(&a, &b);
        assert_eq!(n.notes[&16], "from the desk\n\nfrom the laptop");
        assert_eq!(n.notes[&17], "the same\n\nand more");
        assert_eq!(n.notes[&3], "only there");
        assert_eq!((n.highlights[&16].as_str(), n.highlights[&3].as_str()), ("promises", "christ"));
        assert_eq!(both(&a, &a), a, "the same twice is once");
    }

    /// QA, 0.26: two "tags:", a tag under "aliases:", and "He is" lost to "He
    /// isn't here".
    #[test]
    fn two_copies_keep_their_tags_and_their_short_notes() {
        let n = |front: &[&str], note: &str| ChapterNotes { front: front.iter().map(|s| s.to_string()).collect(), notes: [(16, note.to_string())].into(), ..Default::default() };
        let one = both(&n(&["tags: [prayer]", "mood: glad"], "He is"), &n(&["tags: [hope, prayer]", "mood: sad"], "He isn't here"));
        assert_eq!(one.front, ["tags: [prayer, hope]", "mood: glad"]);
        assert_eq!(one.notes[&16], "He is\n\nHe isn't here");
        let one = both(&n(&["tags:", "  - prayer", "aliases:", "  - J3"], ""), &n(&["tags:", "  - hope"], "x"));
        assert_eq!(one.front, ["tags:", "  - prayer", "  - hope", "aliases:", "  - J3"]);
    }

    #[test]
    fn a_copy_is_known_by_what_the_syncing_programs_call_it() {
        let of = |n: &str| copy_of(Path::new(n)).map(|p| p.display().to_string().replace("\\", "/"));
        assert_eq!(of("x/John 03.sync-conflict-20261231-101500-ABCDEF7.md").as_deref(), Some("x/John 03.md"));
        assert_eq!(of("x/John 03 (conflicted copy 2026-12-31 101500).md").as_deref(), Some("x/John 03.md"));
        assert_eq!(of("x/John 03 (Alfonso's conflicted copy 2026-12-31).md").as_deref(), Some("x/John 03.md"));
        assert_eq!(of("x/John 03 (1).md").as_deref(), Some("x/John 03.md"));
        for own in ["John 03.md", "Grace (Romans).md", "Psalms (119).md", "1 (1).txt"] {
            assert_eq!(of(own), None, "{own}");
        }
    }

    #[test]
    fn round_trip() {
        let dir = std::env::temp_dir().join(format!("bible-notes-test-{}", std::process::id()));
        let store = NotesStore::new(&dir);
        let mut n = ChapterNotes::default();
        n.highlights.insert(16, "promises".into());
        n.highlights.insert(17, "christ".into());
        n.notes.insert(
            16,
            "The gift precedes the response — compare Eph 2:8.".into(),
        );
        n.add_range(RangeHighlight {
            verse: 3,
            from: 24,
            to: 52,
            color: "christ".into(),
            text: "Verily, verily, I say unto thee".into(),
        });
        let path = store.save("John", 3, &n).unwrap();
        assert!(path.ends_with("Bible/43 John/John 03.md"));
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("[Eph 2:8](bible://Eph.2.8)"));
        assert!(text.contains("  - {verse: 16, color: promises}"));
        let back = store.load("John", 3);
        assert_eq!(back, n);
        assert_eq!(
            store.chapter_path("Ps", 23).file_name().unwrap(),
            "Psalms 023.md"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    fn store(name: &str) -> NotesStore {
        let dir = std::env::temp_dir().join(format!("bible-notes-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        NotesStore::new(dir)
    }

    /// Read a chapter file, save it again, read that.
    fn again(src: &str) -> (ChapterNotes, String) {
        let n = parse(src, 3);
        let out = render("John", 3, &n, true);
        assert_eq!(parse(&out, 3), n, "saving loses nothing: {out}");
        (n, out)
    }

    #[test]
    fn what_obsidian_adds_or_rewrites_stays() {
        let (n, out) = again("---\nbook: John\nchapter: 3\ntags: [sermon]\naliases:\n  - Nicodemus\n  - by night\nhighlights:\n  - verse: 16\n    color: promises\n  - verse: 3\n    color: \"christ\"\n    from: 2\n    to: 9\n    text: Verily, verily\ncssclass: wide\n---\n\n## 3:1\nmine\n");
        assert_eq!(n.highlights[&16], "promises");
        assert_eq!((n.ranges[0].verse, n.ranges[0].color.as_str(), n.ranges[0].text.as_str()), (3, "christ", "Verily, verily"));
        for l in ["tags: [sermon]", "aliases:\n  - Nicodemus\n  - by night", "cssclass: wide"] {
            assert!(out.contains(l), "{l} in {out}");
        }
        let (n, _) = again("---\r\nbook: John\r\nchapter: 3\r\nhighlights:\r\n  - {verse: 16, color: promises}\r\n---\r\n\r\n## 3:16\r\nGrace\r\n");
        assert_eq!((n.highlights[&16].as_str(), n.notes[&16].as_str(), n.preamble.as_str()), ("promises", "Grace", ""));
        let (n, _) = again("---\nhighlights: [{verse: 16, color: promises}, {verse: 17, color: christ}]\n---\n");
        assert_eq!(n.highlights.len(), 2);
        // a note whose first line is a rule, not front matter
        assert_eq!(again("---\nmy prayer\n").0.preamble, "---\nmy prayer");
    }

    #[test]
    fn a_verse_headed_twice_keeps_both_notes() {
        let (n, _) = again("## 3:16\nfirst thought\n\n## 3:16\nsecond thought\n");
        assert_eq!(n.notes[&16], "first thought\n\nsecond thought");
    }

    #[test]
    fn highlighted_words_with_quotes_come_back_the_same() {
        let mut n = ChapterNotes::default();
        n.add_range(RangeHighlight { verse: 1, from: 8, to: 20, color: "x".into(), text: "\"Come\", he said \\ to: 4".into() });
        assert_eq!(parse(&render("John", 3, &n, true), 3), n);
    }

    #[test]
    fn a_file_that_cant_be_read_is_never_replaced() {
        let st = store("unreadable");
        let p = st.chapter_path("John", 3);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        let words = b"## 3:5\ncaf\xe9, my long note\n";
        fs::write(&p, words).unwrap();
        assert!(st.try_load("John", 3).is_err());
        let mut n = ChapterNotes::default();
        assert!(st.save("John", 3, &n).is_err(), "not removed either");
        n.highlights.insert(16, "promises".into());
        assert!(st.save("John", 3, &n).is_err());
        assert!(st.update("John", 3, |n| n.preamble = "x".into()).is_err());
        assert_eq!(fs::read(&p).unwrap(), words);
        fs::remove_dir_all(&st.root).unwrap();
    }

    #[test]
    fn a_change_is_made_to_the_file_as_it_is_now() {
        let st = store("update");
        let mut n = ChapterNotes::default();
        n.notes.insert(3, "written in Obsidian".into());
        st.save("John", 3, &n).unwrap();
        st.update("John", 3, |n| {
            n.highlights.insert(16, "promises".into());
        })
        .unwrap();
        let n = st.load("John", 3);
        assert_eq!((n.notes[&3].as_str(), n.highlights[&16].as_str()), ("written in Obsidian", "promises"));
        fs::remove_dir_all(&st.root).unwrap();
    }

    #[test]
    fn links_people_wrote_themselves_stay() {
        for t in ["Given [see Rom 5:8] freely.", "[God’s love](bible://Rom.5.8) here", "compare Rom 5:8."] {
            let mut n = ChapterNotes::default();
            n.notes.insert(1, t.into());
            assert_eq!(parse(&render("John", 3, &n, true), 3).notes[&1], t);
        }
        assert_eq!(unlink("[God’s love](bible://Rom.5.8) here"), "God’s love here");
    }

    /// A chapter with a note of each kind.
    fn each_kind() -> ChapterNotes {
        let mut n = ChapterNotes { preamble: "# My John\n\nwritten at home".into(), ..Default::default() };
        n.add(About::verse(16), "The gift comes first. Compare Eph 2:8.");
        n.add(About::verse(16), "a second on it");
        n.add(About::verse(16), "and a third");
        n.add(About::Verses(14, 18), "The lifted serpent, Num 21:8.\n\n## 3:16\nnot a heading, nor\n## Chapter 3\n\\## 3:1-2\n## Something else");
        n.add(About::Verses(14, 18), "another on the same verses");
        n.add(About::Chapter, "He comes by night here.");
        n
    }

    #[test]
    fn notes_on_more_than_a_verse_come_back_the_same() {
        let n = each_kind();
        for links in [true, false] {
            let out = render("John", 3, &n, links);
            assert_eq!(parse(&out, 3), n, "{out}");
        }
        let out = render("John", 3, &n, true);
        for h in ["\n## Chapter 3\n", "\n## 3:14-18\n", "\n## 3:16\n", "\n## 3:16 (2)\n", "\n## 3:16 (3)\n"] {
            assert!(out.contains(h), "{h} in {out}");
        }
        assert_eq!(n.all().iter().map(|x| x.about).collect::<Vec<_>>(), [About::Chapter, About::Verses(14, 18), About::Verses(14, 18), About::verse(16), About::verse(16), About::verse(16)]);
        // typed by hand, with a dash of any kind, and after the verses
        let n = parse("## 3:5\nwater\n\n## 3:1–8\nby night\n", 3);
        assert_eq!((n.notes[&5].as_str(), n.of(About::Verses(1, 8))), ("water", vec!["by night"]));
        // another chapter's, or the wrong way round, is only text
        assert!(parse("## 3:5\nx\n## 4:1-8\ny\n## 3:8-1\n## Chapter 4\n", 3).more.is_empty());
    }

    #[test]
    fn a_note_is_changed_moved_and_taken_away_by_its_place() {
        let mut n = each_kind();
        n.set(About::verse(16), 2, "the third, again");
        assert_eq!(n.of(About::verse(16))[2], "the third, again");
        assert_eq!(n.take(About::verse(16), 0).unwrap(), "The gift comes first. Compare Eph 2:8.");
        assert_eq!((n.notes[&16].as_str(), n.of(About::verse(16)).len()), ("a second on it", 2), "the second is the first now");
        let t = n.take(About::Verses(14, 18), 1).unwrap();
        assert_eq!(n.add(About::Verses(15, 18), &t), 0);
        assert_eq!((n.of(About::Verses(14, 18)).len(), n.of(About::Verses(15, 18))), (1, vec!["another on the same verses"]));
        assert_eq!(n.take(About::verse(2), 0), None);
        assert!(About::Verses(14, 18).covers(18) && !About::Verses(14, 18).covers(19) && About::Chapter.covers(1) && !About::Book.covers(0));
    }

    #[test]
    fn a_whole_book_s_notes_are_a_file_beside_its_chapters() {
        let st = store("book");
        st.update("John", 0, |n| {
            n.add(About::Book, "Signs, and who he is.");
            n.add(About::Book, "Read it in one sitting.");
        })
        .unwrap();
        let p = st.chapter_path("John", 0);
        assert!(p.ends_with("Bible/43 John/John.md"));
        let text = fs::read_to_string(&p).unwrap();
        assert!(text.starts_with("---\nbook: John\n---\n\n## Whole book\n") && !text.contains("chapter:"), "{text}");
        assert_eq!(st.load("John", 0).of(About::Book), ["Signs, and who he is.", "Read it in one sitting."]);
        // a page of your own of that name keeps all it says
        fs::write(&p, "---\ntags: [gospel]\n---\n# John\nmine\n## 3:16\nmine too\n").unwrap();
        let n = st.update("John", 0, |n| { n.add(About::Book, "new"); }).unwrap();
        assert_eq!((n.preamble.as_str(), n.front.len()), ("# John\nmine\n## 3:16\nmine too", 1));
        assert_eq!(st.load("John", 0), n);
        fs::remove_dir_all(&st.root).unwrap();
    }

    #[test]
    fn two_copies_keep_every_note_on_more_than_a_verse() {
        let (a, mut b) = (each_kind(), each_kind());
        assert_eq!(both(&a, &b), a);
        b.set(About::Chapter, 0, "He comes by night here.\n\nAnd by day in chapter 7.");
        b.set(About::Verses(14, 18), 1, "changed there");
        b.add(About::Verses(1, 8), "only there");
        b.set(About::verse(16), 1, "the second, changed");
        let n = both(&a, &b);
        assert_eq!(n.of(About::Chapter), ["He comes by night here.\n\nAnd by day in chapter 7."], "the fuller one");
        assert_eq!(n.of(About::Verses(14, 18)).len(), 3);
        assert_eq!(n.of(About::Verses(1, 8)), ["only there"]);
        assert_eq!(n.of(About::verse(16)), ["The gift comes first. Compare Eph 2:8.", "a second on it", "and a third", "the second, changed"]);
        assert_eq!(parse(&render("John", 3, &n, true), 3), n);
    }
}
