//! Bring Bible study over from e-Sword, theWord and MySword.
//!
//! What comes over: people's own work (study notes on verses, topic notes,
//! journals) and the Bibles, commentaries and dictionaries they made or
//! downloaded free. What never does: anything locked by its publisher. A
//! locked file is reported as locked and left alone; nothing here tries to
//! open it.
//!
//! Everything is read from a copy (see [`copy::make_copy`]): the originals
//! are opened read-only, if at all, and never changed.
//!
//! The formats aren't published, so tables are recognised by their columns,
//! not their names: e-Sword's commentary tables, for one, are named
//! differently in different versions.

pub mod copy;
pub mod docs;
pub mod html;
pub mod places;
pub mod rtf;
pub mod sample;
pub mod tags;
pub mod write;
pub mod xiphos;
#[cfg(test)]
mod odd;

use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};

/// The program a file comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Program {
    ESword,
    TheWord,
    MySword,
    Xiphos,
    BibleTime,
    /// a SWORD module either Xiphos or BibleTime writes (a personal commentary)
    Sword,
}

impl Program {
    pub fn name(self) -> &'static str {
        match self {
            Program::ESword => "e-Sword",
            Program::TheWord => "theWord",
            Program::MySword => "MySword",
            Program::Xiphos => "Xiphos",
            Program::BibleTime => "BibleTime",
            Program::Sword => "Xiphos or BibleTime",
        }
    }
}

/// What a file holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// notes on verses, written by the person
    StudyNotes,
    /// notes by topic (sermons, studies), written by the person
    TopicNotes,
    /// dated or titled journal entries, written by the person
    Journal,
    /// e-Sword's prayer requests
    PrayerList,
    /// e-Sword's memory verses
    MemoryVerses,
    /// a list of verses the person made
    VerseList,
    Bible,
    Commentary,
    Dictionary,
    /// a book or devotional: listed, not brought over yet
    Other,
}

impl Kind {
    /// The person's own writing, as opposed to a module.
    pub fn is_own_work(self) -> bool {
        matches!(self, Kind::StudyNotes | Kind::TopicNotes | Kind::Journal | Kind::PrayerList | Kind::MemoryVerses | Kind::VerseList)
    }

    /// The folder under the notes folder where this kind's notes go
    /// (verse notes go into the Bible's chapter files instead).
    pub fn folder(self) -> &'static str {
        match self {
            Kind::Journal => "Journal",
            Kind::PrayerList => "Prayer list",
            Kind::VerseList => "Verse lists",
            Kind::MemoryVerses => "Memory verses",
            _ => "Topics",
        }
    }
}

/// One file found, and what's in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub path: PathBuf,
    pub program: Program,
    pub kind: Kind,
    /// the module's title or abbreviation, or the file's name
    pub title: String,
    /// locked by its publisher: never read, never brought over
    pub locked: bool,
    /// verses, notes, topics or entries in it (0 when locked)
    pub count: usize,
}

/// A note on a verse (or a run of verses, kept on the first).
#[derive(Debug, Clone, PartialEq)]
pub struct VerseNote {
    /// OSIS book ("John")
    pub book: String,
    pub chapter: u16,
    /// 0 for a note on the whole chapter
    pub verse: u16,
    /// last verse when the note covers several
    pub to_verse: u16,
    /// Markdown
    pub text: String,
}

/// A note by topic, or a journal entry.
#[derive(Debug, Clone, PartialEq)]
pub struct TopicNote {
    pub title: String,
    /// Markdown
    pub text: String,
}

/// A reference as people write it: "John 3:16".
fn reference(book: i64, chapter: i64, verse: i64) -> Option<String> {
    let kjv = bible_core::v11n::kjv();
    let b = kjv.books.get(usize::try_from(book).ok()?.checked_sub(1)?)?;
    Some(if verse > 0 { format!("{} {chapter}:{verse}", b.name) } else { format!("{} {chapter}", b.name) })
}

/// A verse of a Bible.
#[derive(Debug, Clone, PartialEq)]
pub struct Verse {
    pub book: String,
    pub chapter: u16,
    pub verse: u16,
    pub text: String,
}

#[derive(Debug)]
pub enum Error {
    /// locked by its publisher: we don't open it
    Locked,
    /// not a file we know how to read
    Unknown,
    Sqlite(rusqlite::Error),
    Io(std::io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::Locked => write!(f, "locked by its publisher"),
            Error::Unknown => write!(f, "not a file we can read"),
            Error::Sqlite(e) => write!(f, "{e}"),
            Error::Io(e) => write!(f, "{e}"),
        }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Error {
        Error::Sqlite(e)
    }
}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Error {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// The program and kind a file name says, before looking inside.
pub fn by_name(path: &Path) -> Option<(Program, Kind, bool)> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    let ends = |e: &str| name.ends_with(e);
    use Kind::*;
    use Program::*;
    Some(match () {
        _ if ends(".bblx") || ends(".bbli") => (ESword, Bible, false),
        _ if ends(".cmtx") || ends(".cmti") => (ESword, Commentary, false),
        _ if ends(".dctx") || ends(".dcti") || ends(".lexi") || ends(".lexx") => (ESword, Dictionary, false),
        _ if ends(".notx") || ends(".noti") => (ESword, StudyNotes, false),
        _ if ends(".topx") || ends(".topi") => (ESword, TopicNotes, false),
        _ if ends(".jnlx") || ends(".jnli") => (ESword, Journal, false),
        _ if ends(".prlx") || ends(".prli") => (ESword, PrayerList, false),
        _ if ends(".memx") || ends(".memi") => (ESword, MemoryVerses, false),
        _ if ends(".lstx") || ends(".lsti") => (ESword, VerseList, false),
        // devotionals, reference books, reading plans, harmonies, maps and
        // highlights (whose codes aren't known): listed, not brought over
        _ if [".devx", ".devi", ".refx", ".refi", ".brpx", ".brpi", ".harx", ".hari", ".mapx", ".mapi", ".ovlx", ".ovli"].iter().any(|e| ends(e)) => (ESword, Other, false),
        _ if ends(".ont") || ends(".ot") || ends(".nt") => (TheWord, Bible, false),
        // theWord's encrypted Bibles
        _ if ends(".ontx") || ends(".otx") || ends(".ntx") => (TheWord, Bible, true),
        _ if ends(".cmt.twm") => (TheWord, Commentary, false),
        _ if ends(".dct.twm") => (TheWord, Dictionary, false),
        _ if ends(".twm") => (TheWord, Other, false),
        _ if ends(".cmt.twmx") || ends(".dct.twmx") || ends(".twmx") => (TheWord, Other, true),
        _ if ends(".bbl.mybible") => (MySword, Bible, false),
        _ if ends(".cmt.mybible") => (MySword, Commentary, false),
        _ if ends(".dct.mybible") => (MySword, Dictionary, false),
        _ if ends(".jor.mybible") => (MySword, Journal, false),
        _ if ends(".bok.mybible") || ends(".devot.mybible") => (MySword, Other, false),
        // a plain ".mybible", with no kind before it, is the person's own notes
        _ if ends(".mybible") => (MySword, StudyNotes, false),
        _ => return xiphos::by_name(path).map(|(k, locked)| (Xiphos, k, locked)),
    })
}

/// Open read-only, without writing a journal beside the file, so it works
/// on a read-only Windows partition and leaves no trace.
///
/// What the program last wrote can still be in a "-wal" (or "-journal") file
/// beside the database, which an immutable open doesn't see. Then a copy of
/// the two in a scratch folder is put together and read instead.
pub(crate) fn open(path: &Path) -> Result<Connection> {
    let pending = beside(path);
    if pending.is_empty() {
        return open_as_is(path);
    }
    let dir = std::env::temp_dir().join(format!("bible-import-{}-{:x}", std::process::id(), write::hash(&path.to_string_lossy())));
    // made new, and only this user's to read: it's someone's notes
    let _ = std::fs::remove_dir_all(&dir);
    let mut make = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    make.create(&dir)?;
    let whole = || -> Result<Connection> {
        let to = dir.join("notes.db");
        std::fs::copy(path, &to)?;
        for (p, end) in &pending {
            std::fs::copy(p, dir.join(format!("notes.db{end}")))?;
        }
        Connection::open(&to)?.query_row("PRAGMA journal_mode=DELETE", [], |r| r.get::<_, String>(0))?;
        // read into memory, so nothing is left on the disk
        let mut mem = Connection::open_in_memory()?;
        rusqlite::backup::Backup::new(&open_as_is(&to)?, &mut mem)?.run_to_completion(1000, std::time::Duration::ZERO, None)?;
        Ok(mem)
    };
    let c = whole();
    let _ = std::fs::remove_dir_all(&dir);
    c.or_else(|_| open_as_is(path))
}

/// The files beside a database that hold changes not in it yet, and the
/// ending of each.
pub(crate) fn beside(path: &Path) -> Vec<(PathBuf, &'static str)> {
    ["-wal", "-journal"]
        .into_iter()
        .map(|end| {
            let mut p = path.as_os_str().to_owned();
            p.push(end);
            (PathBuf::from(p), end)
        })
        .filter(|(p, _)| std::fs::metadata(p).is_ok_and(|m| m.len() > 0))
        .collect()
}

fn open_as_is(path: &Path) -> Result<Connection> {
    let uri = format!("file:{}?mode=ro&immutable=1", url_path(path));
    let c = Connection::open_with_flags(uri, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    // a database encrypted as a whole doesn't even have a readable schema
    match c.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)) {
        Ok(_) => Ok(c),
        Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::NotADatabase => Err(Error::Locked),
        Err(e) => Err(e.into()),
    }
}

fn url_path(p: &Path) -> String {
    let s = p.to_string_lossy();
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            // letters beyond ASCII are several bytes, each written as %XX
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' | b':' | b'\\' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// A table's columns, lower case.
fn columns(c: &Connection, table: &str) -> Vec<String> {
    let Ok(mut st) = c.prepare(&format!("PRAGMA table_info(\"{}\")", table.replace('"', "\"\""))) else { return vec![] };
    st.query_map([], |r| r.get::<_, String>(1)).map(|rows| rows.flatten().map(|s| s.to_ascii_lowercase()).collect()).unwrap_or_default()
}

fn tables(c: &Connection) -> Vec<String> {
    let Ok(mut st) = c.prepare("SELECT name FROM sqlite_master WHERE type='table'") else { return vec![] };
    st.query_map([], |r| r.get::<_, String>(0)).map(|rows| rows.flatten().collect()).unwrap_or_default()
}

/// The first table that has all of `want` (lower case), with its real column names.
fn find_table(c: &Connection, want: &[&str]) -> Option<String> {
    tables(c).into_iter().find(|t| {
        let cols = columns(c, t);
        want.iter().all(|w| cols.iter().any(|c| c == w))
    })
}

/// Of `choices`, the first column the table has.
fn pick(c: &Connection, table: &str, choices: &[&str]) -> Option<String> {
    let cols = columns(c, table);
    choices.iter().find(|w| cols.iter().any(|c| c == *w)).map(|s| s.to_string())
}

/// Read a text column whatever SQLite stored it as (theWord declares some
/// as BLOB but stores text). None when it isn't text at all.
fn text_of(v: rusqlite::types::ValueRef) -> Option<String> {
    use rusqlite::types::ValueRef::*;
    match v {
        // not UTF-8: read it as Windows wrote it, and let `readable` judge it
        Text(t) => Some(windows_text(t)),
        // a BLOB that isn't words either way isn't text at all
        Blob(b) => Some(windows_text(b)).filter(|s| readable(s)),
        Integer(i) => Some(i.to_string()),
        Real(f) => Some(f.to_string()),
        Null => Some(String::new()),
    }
}

/// UTF-8, or else Windows-1252.
fn windows_text(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => encoding_rs::WINDOWS_1252.decode_without_bom_handling(b).0.into_owned(),
    }
}

/// Text that reads as words, not as scrambled bytes (how a locked module's
/// contents look when its file itself opens).
pub(crate) fn readable(s: &str) -> bool {
    if s.is_empty() {
        return true;
    }
    let bad = s.chars().filter(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t') || *c == '\u{fffd}').count();
    bad * 20 < s.chars().count()
}

/// Turn a stored note into Markdown, whatever the program stored it as.
pub fn note_markdown(s: &str) -> String {
    // a whole RTF document says so; otherwise HTML is told by its tags
    // before anything with a backslash is taken for RTF
    if s.trim_start().starts_with("{\\rtf") {
        rtf::to_markdown(s)
    } else if html::looks_like_html(s) {
        html::to_markdown(s)
    } else if rtf::looks_like_rtf(s) {
        rtf::to_markdown(s)
    } else {
        rtf::tidy(&html::decode_entities(s))
    }
}

/// The OSIS name of book `n` as e-Sword, theWord and MySword number them
/// (1 Genesis … 66 Revelation).
pub fn book_osis(n: i64) -> Option<&'static str> {
    let kjv = bible_core::v11n::kjv();
    usize::try_from(n).ok().filter(|&n| n >= 1).and_then(|n| kjv.books.get(n - 1)).map(|b| b.osis.as_str())
}

/// Look at one file: what it is, and whether it's locked.
pub fn identify(path: &Path) -> Option<Found> {
    let (program, kind, locked_by_name) = by_name(path)?;
    if program == Program::Xiphos {
        return xiphos::identify(path);
    }
    let file_title = || {
        let n = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        n.split('.').next().unwrap_or(n).to_string()
    };
    let mut f = Found { path: path.to_path_buf(), program, kind, title: file_title(), locked: locked_by_name, count: 0 };
    if f.locked {
        return Some(f);
    }
    if program == Program::TheWord && kind == Kind::Bible {
        match theword_bible(path) {
            Ok((verses, title)) => {
                f.count = verses.len();
                if let Some(t) = title {
                    f.title = t;
                }
            }
            Err(Error::Locked) => f.locked = true,
            Err(_) => return None,
        }
        return Some(f);
    }
    let c = match open(path) {
        Ok(c) => c,
        Err(Error::Locked) => {
            f.locked = true;
            return Some(f);
        }
        Err(_) => return None,
    };
    if let Some(t) = module_title(&c) {
        f.title = t;
    }
    // the extension isn't always the truth: a ".refx" with a Topics table
    // holds topic notes
    let kind = if kind == Kind::Other && program == Program::ESword && find_table(&c, &["title", "notes"]).is_some() { Kind::TopicNotes } else { kind };
    f.kind = kind;
    let counted = match kind {
        Kind::StudyNotes => verse_notes_of(&c, program).map(|n| n.len()),
        Kind::TopicNotes | Kind::Journal => topic_notes_of(&c).map(|n| n.len()),
        Kind::Bible => bible_of(&c, program).map(|v| v.len()),
        Kind::Commentary => verse_notes_of(&c, program).map(|n| n.len()),
        Kind::Dictionary => topic_notes_of(&c).map(|n| n.len()),
        Kind::PrayerList => prayers_of(&c).map(|n| n.len()),
        Kind::MemoryVerses => memory_of(&c).map(|n| n.len()),
        Kind::VerseList => verse_list_of(&c).map(|n| n.len()),
        // theWord's own books can be the person's: see `TheWord` in the app
        Kind::Other if program == Program::TheWord => topic_notes_of(&c).map(|n| n.len()),
        Kind::Other => Ok(0),
    };
    match counted {
        Ok(n) => f.count = n,
        Err(Error::Locked) => f.locked = true,
        Err(_) => {}
    }
    // any ".mybible" may turn up here: only one with notes on verses counts
    if program == Program::MySword && kind == Kind::StudyNotes && f.count == 0 && !f.locked {
        return None;
    }
    Some(f)
}

/// A module's title from its Details/details/config table, if it says one.
fn module_title(c: &Connection) -> Option<String> {
    if let Some(t) = find_table(c, &["name", "value"]) {
        for key in ["title", "short.title", "abbrev"] {
            if let Ok(v) = c.query_row(&format!("SELECT value FROM \"{t}\" WHERE name=?1"), [key], |r| r.get::<_, String>(0)) {
                if !v.trim().is_empty() {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    let t = tables(c).into_iter().find(|t| t.eq_ignore_ascii_case("details"))?;
    for col in ["title", "description", "abbreviation"] {
        if let Some(col) = pick(c, &t, &[col]) {
            if let Ok(v) = c.query_row(&format!("SELECT \"{col}\" FROM \"{t}\" LIMIT 1"), [], |r| r.get::<_, Option<String>>(0)) {
                if let Some(v) = v.filter(|v| !v.trim().is_empty()) {
                    return Some(note_markdown(&v).replace(['*', '\n'], " ").trim().to_string());
                }
            }
        }
    }
    None
}

/// Locked by theWord's own settings: `do.encrypt=1` or `secure=1`.
fn theword_locked(c: &Connection) -> bool {
    let Some(t) = find_table(c, &["name", "value"]) else { return false };
    ["do.encrypt", "secure"].iter().any(|k| {
        c.query_row(&format!("SELECT value FROM \"{t}\" WHERE name=?1"), [k], |r| r.get::<_, String>(0)).map(|v| v.trim() == "1").unwrap_or(false)
    })
}

/// Notes on verses in an open file: e-Sword study notes and commentaries,
/// MySword commentaries, theWord commentaries.
fn verse_notes_of(c: &Connection, program: Program) -> Result<Vec<VerseNote>> {
    if program == Program::TheWord {
        return theword_commentary(c);
    }
    let mut out = vec![];
    let mut sample = vec![];
    // a verse, or a run of verses
    let tables_ = tables(c);
    for t in &tables_ {
        let cols = columns(c, t);
        let has = |n: &str| cols.iter().any(|c| c == n);
        let text = ["notes", "comments", "data", "comment", "content"].into_iter().find(|n| has(n));
        let Some(text) = text else { continue };
        let (book, ch, v, v2, ch2) = if has("book") && has("chapterbegin") && has("versebegin") {
            ("book", "chapterbegin", Some("versebegin"), has("verseend").then_some("verseend"), has("chapterend").then_some("chapterend"))
        } else if has("book") && has("chapter") && has("fromverse") {
            ("book", "chapter", Some("fromverse"), has("toverse").then_some("toverse"), None)
        } else if has("book") && has("chapter") && has("verse") {
            ("book", "chapter", Some("verse"), None, None)
        } else if has("book") && has("chapter") {
            ("book", "chapter", None, None, None)
        } else if has("book") {
            // a note on the whole book: chapter 0
            ("book", "0", None, None, None)
        } else {
            continue;
        };
        let ch = if ch == "0" { "0".to_string() } else { format!("\"{ch}\"") };
        let sql = format!(
            "SELECT \"{book}\", {ch}, {}, {}, {}, \"{text}\" FROM \"{t}\"",
            v.map(|v| format!("\"{v}\"")).unwrap_or("0".into()),
            v2.map(|v| format!("\"{v}\"")).unwrap_or("0".into()),
            ch2.map(|v| format!("\"{v}\"")).unwrap_or("0".into()),
        );
        let mut st = c.prepare(&sql)?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let Some(osis) = book_osis(r.get::<_, i64>(0).unwrap_or(0)) else { continue };
            let chapter = r.get::<_, i64>(1).unwrap_or(0).clamp(0, u16::MAX as i64) as u16;
            let verse = r.get::<_, i64>(2).unwrap_or(0).clamp(0, u16::MAX as i64) as u16;
            let to = r.get::<_, i64>(3).unwrap_or(0).clamp(0, u16::MAX as i64) as u16;
            let chapter_end = r.get::<_, i64>(4).unwrap_or(0) as u16;
            let Some(raw) = text_of(r.get_ref(5)?) else {
                sample.push(false);
                continue;
            };
            if sample.len() < 50 {
                sample.push(readable(&raw));
            }
            let md = note_markdown(&raw);
            // chapter 0 is a note on the whole book, and only those tables give it
            if md.trim().is_empty() || (chapter == 0 && ch != "0") {
                continue;
            }
            // a run into the next chapter is kept on its first verse, and says so
            let (to_verse, md) = if chapter_end > chapter && to > 0 { (verse, format!("*{chapter}:{verse}–{chapter_end}:{to}:* {md}")) } else { (to.max(verse), md) };
            out.push(VerseNote { book: osis.to_string(), chapter, verse, to_verse, text: md });
        }
    }
    if locked_sample(&sample) {
        return Err(Error::Locked);
    }
    Ok(out)
}

/// Most of a sample unreadable: a locked module.
fn locked_sample(sample: &[bool]) -> bool {
    !sample.is_empty() && sample.iter().filter(|ok| !**ok).count() * 2 > sample.len()
}

/// theWord commentaries: `bible_refs` (book, chapter, from and to verse)
/// joined to `content`.
fn theword_commentary(c: &Connection) -> Result<Vec<VerseNote>> {
    if theword_locked(c) {
        return Err(Error::Locked);
    }
    let Some(refs) = find_table(c, &["topic_id", "bi", "ci", "fvi"]) else { return Err(Error::Unknown) };
    let Some(content) = find_table(c, &["topic_id", "data"]) else { return Err(Error::Unknown) };
    let tvi = pick(c, &refs, &["tvi"]).map(|t| format!("r.\"{t}\"")).unwrap_or("r.fvi".into());
    let sql = format!("SELECT r.bi, r.ci, r.fvi, {tvi}, c.data FROM \"{refs}\" r JOIN \"{content}\" c ON c.topic_id = r.topic_id");
    let mut st = c.prepare(&sql)?;
    let mut rows = st.query([])?;
    let mut out = vec![];
    let mut sample = vec![];
    while let Some(r) = rows.next()? {
        let Some(osis) = book_osis(r.get::<_, i64>(0).unwrap_or(0)) else { continue };
        let chapter = r.get::<_, i64>(1).unwrap_or(0) as u16;
        let verse = r.get::<_, i64>(2).unwrap_or(0) as u16;
        let to = r.get::<_, i64>(3).unwrap_or(0) as u16;
        let Some(raw) = text_of(r.get_ref(4)?) else {
            sample.push(false);
            continue;
        };
        if sample.len() < 50 {
            sample.push(readable(&raw));
        }
        let md = note_markdown(&raw);
        if !md.is_empty() && chapter > 0 {
            out.push(VerseNote { book: osis.to_string(), chapter, verse, to_verse: to.max(verse), text: md });
        }
    }
    if locked_sample(&sample) {
        return Err(Error::Locked);
    }
    Ok(out)
}

/// Notes by topic, journal entries or dictionary entries in an open file.
fn topic_notes_of(c: &Connection) -> Result<Vec<TopicNote>> {
    if theword_locked(c) {
        return Err(Error::Locked);
    }
    // theWord: topics joined to content
    if let (Some(topics), Some(content)) = (find_table(c, &["id", "subject"]), find_table(c, &["topic_id", "data"])) {
        let sql = format!("SELECT t.subject, c.data FROM \"{topics}\" t JOIN \"{content}\" c ON c.topic_id = t.id");
        return collect_topics(c, &sql);
    }
    for t in tables(c) {
        if t.eq_ignore_ascii_case("details") {
            continue;
        }
        let Some(title) = pick(c, &t, &["title", "topic", "subject", "word", "name", "date"]) else { continue };
        let Some(text) = pick(c, &t, &["notes", "definition", "content", "comments", "data", "text"]) else { continue };
        if title == text {
            continue;
        }
        // MySword journals and e-Sword journals may date their entries
        let date = pick(c, &t, &["date", "created"]).filter(|d| *d != title);
        let sql = match date {
            // an entry with no title goes by its date
            Some(d) => format!("SELECT CASE WHEN COALESCE(TRIM(\"{title}\"), '') = '' THEN \"{d}\" ELSE \"{title}\" || COALESCE(' (' || \"{d}\" || ')', '') END, \"{text}\" FROM \"{t}\""),
            None => format!("SELECT \"{title}\", \"{text}\" FROM \"{t}\""),
        };
        return collect_topics(c, &sql);
    }
    Err(Error::Unknown)
}

fn collect_topics(c: &Connection, sql: &str) -> Result<Vec<TopicNote>> {
    let mut st = c.prepare(sql)?;
    let mut rows = st.query([])?;
    let mut out = vec![];
    let mut sample = vec![];
    while let Some(r) = rows.next()? {
        let title = text_of(r.get_ref(0)?).unwrap_or_default();
        let Some(raw) = text_of(r.get_ref(1)?) else {
            sample.push(false);
            continue;
        };
        if sample.len() < 50 {
            sample.push(readable(&raw));
        }
        let md = note_markdown(&raw);
        let title = note_markdown(&title).replace(['*', '\n'], " ").trim().to_string();
        if !md.is_empty() || !title.is_empty() {
            out.push(TopicNote { title: if title.is_empty() { "Untitled".into() } else { title }, text: md });
        }
    }
    if locked_sample(&sample) {
        return Err(Error::Locked);
    }
    Ok(out)
}

/// e-Sword's prayer requests: one note each.
fn prayers_of(c: &Connection) -> Result<Vec<TopicNote>> {
    let t = find_table(c, &["title", "request"]).ok_or(Error::Unknown)?;
    collect_topics(c, &format!("SELECT Title, Request FROM \"{t}\""))
}

/// e-Sword's memory verses: one note, by category.
fn memory_of(c: &Connection) -> Result<Vec<(String, String, String)>> {
    let t = find_table(c, &["reference"]).ok_or(Error::Unknown)?;
    let cat = pick(c, &t, &["category"]).map(|x| format!("\"{x}\"")).unwrap_or("''".into());
    let hint = pick(c, &t, &["hint"]).map(|x| format!("\"{x}\"")).unwrap_or("''".into());
    let mut st = c.prepare(&format!("SELECT Reference, {cat}, {hint} FROM \"{t}\""))?;
    let rows = st.query_map([], |r| Ok((r.get::<_, Option<String>>(0)?.unwrap_or_default(), r.get::<_, Option<String>>(1)?.unwrap_or_default(), r.get::<_, Option<String>>(2)?.unwrap_or_default())))?;
    Ok(rows.flatten().filter(|(r, _, _)| !r.trim().is_empty()).collect())
}

/// An e-Sword verse list: its references, in the person's order.
fn verse_list_of(c: &Connection) -> Result<Vec<String>> {
    let t = find_table(c, &["book", "chapter", "verse"]).ok_or(Error::Unknown)?;
    let order = pick(c, &t, &["position", "order", "id"]).map(|o| format!(" ORDER BY \"{o}\"")).unwrap_or_default();
    let mut st = c.prepare(&format!("SELECT Book, Chapter, Verse FROM \"{t}\"{order}"))?;
    let rows = st.query_map([], |r| Ok(reference(r.get(0)?, r.get(1)?, r.get(2)?)))?;
    Ok(rows.flatten().flatten().collect())
}

/// Prayer requests, memory verses and verse lists, as topic notes: what
/// comes over from them.
pub fn read_lists(path: &Path) -> Result<Vec<TopicNote>> {
    let (program, kind, locked) = by_name(path).ok_or(Error::Unknown)?;
    if program == Program::Xiphos {
        return xiphos::read_lists(path);
    }
    if locked {
        return Err(Error::Locked);
    }
    let c = open(path)?;
    let stem = copy::own_stem(path);
    match kind {
        Kind::PrayerList => prayers_of(&c),
        Kind::MemoryVerses => {
            let mut by_cat: std::collections::BTreeMap<String, Vec<String>> = Default::default();
            for (r, cat, hint) in memory_of(&c)? {
                let line = if hint.trim().is_empty() { format!("- {}", r.trim()) } else { format!("- {}: {}", r.trim(), hint.trim()) };
                by_cat.entry(cat.trim().to_string()).or_default().push(line);
            }
            let text = by_cat.into_iter().map(|(cat, lines)| if cat.is_empty() { lines.join("\n") } else { format!("**{cat}**\n{}", lines.join("\n")) }).collect::<Vec<_>>().join("\n\n");
            Ok(vec![TopicNote { title: "Memory verses".into(), text }])
        }
        Kind::VerseList => Ok(vec![TopicNote { title: stem, text: verse_list_of(&c)?.iter().map(|r| format!("- {r}")).collect::<Vec<_>>().join("\n") }]),
        _ => Err(Error::Unknown),
    }
}

/// A Bible in an open e-Sword or MySword file.
fn bible_of(c: &Connection, program: Program) -> Result<Vec<Verse>> {
    let Some(t) = find_table(c, &["book", "chapter", "verse", "scripture"]) else { return Err(Error::Unknown) };
    let mut st = c.prepare(&format!("SELECT Book, Chapter, Verse, Scripture FROM \"{t}\" ORDER BY Book, Chapter, Verse"))?;
    let mut rows = st.query([])?;
    let mut out = vec![];
    let mut sample = vec![];
    while let Some(r) = rows.next()? {
        let Some(osis) = book_osis(r.get::<_, i64>(0).unwrap_or(0)) else { continue };
        let Some(raw) = text_of(r.get_ref(3)?) else {
            sample.push(false);
            continue;
        };
        if sample.len() < 50 {
            sample.push(readable(&raw));
        }
        let text = match program {
            Program::ESword => tags::esword_to_text(&raw),
            _ => tags::gbf_to_text(&raw),
        };
        out.push(Verse { book: osis.to_string(), chapter: r.get::<_, i64>(1).unwrap_or(0) as u16, verse: r.get::<_, i64>(2).unwrap_or(0) as u16, text });
    }
    if locked_sample(&sample) {
        return Err(Error::Locked);
    }
    Ok(out)
}

/// A theWord Bible (".ont", ".ot", ".nt"): one verse a line in the KJV's
/// order, then `key=value` lines about the module. Returns the verses and
/// the title, if it gives one.
fn theword_bible(path: &Path) -> Result<(Vec<Verse>, Option<String>)> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes).to_vec()).map_err(|_| Error::Locked)?;
    let name = path.to_string_lossy().to_ascii_lowercase();
    let kjv = bible_core::v11n::kjv();
    let first = if name.ends_with(".nt") { 39 } else { 0 };
    let last = if name.ends_with(".ot") { 39 } else { 66 };
    let mut slots = vec![];
    for b in &kjv.books[first..last] {
        for (ci, &n) in b.verses.iter().enumerate() {
            for v in 1..=n {
                slots.push((b.osis.as_str(), ci as u16 + 1, v));
            }
        }
    }
    let mut lines = text.lines();
    let mut out = Vec::with_capacity(slots.len());
    for &(book, chapter, verse) in &slots {
        let Some(line) = lines.next() else { return Err(Error::Unknown) };
        if !readable(line) {
            return Err(Error::Locked);
        }
        out.push(Verse { book: book.to_string(), chapter, verse, text: tags::gbf_to_text(line) });
    }
    let mut title = None;
    for l in lines {
        if let Some((k, v)) = l.split_once('=') {
            match k.trim() {
                "description" | "short.title" | "title" if title.is_none() && !v.trim().is_empty() => title = Some(v.trim().to_string()),
                "do.encrypt" | "secure" if v.trim() == "1" => return Err(Error::Locked),
                _ => {}
            }
        }
    }
    Ok((out, title))
}

/// The notes on verses in a study-notes file or commentary.
pub fn read_verse_notes(path: &Path) -> Result<Vec<VerseNote>> {
    let (program, _, locked) = by_name(path).ok_or(Error::Unknown)?;
    if program == Program::Xiphos {
        return xiphos::read_verse_notes(path);
    }
    if locked {
        return Err(Error::Locked);
    }
    verse_notes_of(&open(path)?, program)
}

/// The notes by topic, journal entries or dictionary entries in a file.
pub fn read_topic_notes(path: &Path) -> Result<Vec<TopicNote>> {
    // (by name, a ".refx" is a book; identify() tells when it's topics)
    let (program, _, locked) = by_name(path).ok_or(Error::Unknown)?;
    if program == Program::Xiphos {
        return xiphos::read_topic_notes(path);
    }
    if locked {
        return Err(Error::Locked);
    }
    topic_notes_of(&open(path)?)
}

/// The verses of a Bible file, and its title when it gives one.
pub fn read_bible(path: &Path) -> Result<(Vec<Verse>, Option<String>)> {
    let (program, _, locked) = by_name(path).ok_or(Error::Unknown)?;
    if locked {
        return Err(Error::Locked);
    }
    if program == Program::TheWord {
        return theword_bible(path);
    }
    let c = open(path)?;
    let title = module_title(&c);
    Ok((bible_of(&c, program)?, title))
}

/// A fresh scratch folder for one test.
#[cfg(test)]
pub(crate) fn tests_scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("bible-import-tests-{}", std::process::id())).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use sample::*;

    struct Scratch(PathBuf);
    impl Scratch {
        fn new(n: &str) -> Scratch {
            Scratch(tests_scratch(n))
        }
    }

    #[test]
    fn file_names_say_the_program_and_kind() {
        let k = |n: &str| by_name(Path::new(n));
        assert_eq!(k("study.notx"), Some((Program::ESword, Kind::StudyNotes, false)));
        assert_eq!(k("Topic.TOPX"), Some((Program::ESword, Kind::TopicNotes, false)));
        assert_eq!(k("study.noti"), Some((Program::ESword, Kind::StudyNotes, false)), "e-Sword 11 and later");
        assert_eq!(k("kjv.ont"), Some((Program::TheWord, Kind::Bible, false)));
        assert_eq!(k("niv.ontx"), Some((Program::TheWord, Kind::Bible, true)), "theWord's encrypted Bibles");
        assert_eq!(k("mhc.cmt.twm"), Some((Program::TheWord, Kind::Commentary, false)));
        assert_eq!(k("kjv.bbl.mybible"), Some((Program::MySword, Kind::Bible, false)));
        assert_eq!(k("notes.txt"), None);
        assert!(Kind::StudyNotes.is_own_work() && !Kind::Bible.is_own_work());
    }

    #[test]
    fn e_sword_study_notes_come_over_as_markdown_on_their_verses() {
        let d = Scratch::new("notx");
        let p = esword_study_notes(&d.0);
        let f = identify(&p).unwrap();
        assert_eq!((f.program, f.kind, f.locked, f.count), (Program::ESword, Kind::StudyNotes, false, 3));
        let notes = read_verse_notes(&p).unwrap();
        let j316 = notes.iter().find(|n| n.book == "John" && n.chapter == 3 && n.verse == 16).unwrap();
        assert_eq!(j316.text, "Preached 3 March: **so loved** is *how*, not how much.\n\nSee Numbers 21:8–9.");
        assert!(notes.iter().any(|n| n.book == "Gen" && n.verse == 1), "book 1 is Genesis");
        assert!(notes.iter().any(|n| n.book == "Rev"), "book 66 is Revelation");
    }

    #[test]
    fn e_sword_11_notes_are_html() {
        let d = Scratch::new("noti");
        let p = esword_study_notes_html(&d.0);
        let notes = read_verse_notes(&p).unwrap();
        assert_eq!(notes[0].text, "Grace is **given**, not earned.");
    }

    #[test]
    fn topic_notes_and_journals_keep_their_titles() {
        let d = Scratch::new("topx");
        let p = esword_topic_notes(&d.0);
        let t = read_topic_notes(&p).unwrap();
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].title, "Forgiveness");
        assert!(t[0].text.contains("Matthew 18:21–22"), "{}", t[0].text);
        let j = mysword_journal(&d.0);
        let entries = read_topic_notes(&j).unwrap();
        assert_eq!(entries[0].title, "Advent, week 1");
    }

    #[test]
    fn commentaries_from_every_e_sword_version_and_from_mysword_and_theword() {
        let d = Scratch::new("cmt");
        for p in [esword_commentary_v9(&d.0), esword_commentary_v10(&d.0)] {
            let n = read_verse_notes(&p).unwrap();
            let v = n.iter().find(|n| n.verse == 14).unwrap();
            assert_eq!((v.book.as_str(), v.chapter, v.to_verse), ("John", 3, 15), "a run of verses: {p:?}");
            assert!(n.iter().any(|n| n.verse == 0 && n.chapter == 3), "a note on the whole chapter: {p:?}");
        }
        let m = read_verse_notes(&mysword_commentary(&d.0)).unwrap();
        assert_eq!(m[0].text, "God so loved the world.");
        let t = read_verse_notes(&theword_commentary_file(&d.0)).unwrap();
        assert_eq!((t[0].book.as_str(), t[0].chapter, t[0].verse, t[0].to_verse), ("John", 3, 16, 17));
        assert_eq!(t[0].text, "The love of God, **given**.");
    }

    #[test]
    fn bibles_from_all_three_programs() {
        let d = Scratch::new("bbl");
        let (v, title) = read_bible(&esword_bible(&d.0)).unwrap();
        assert_eq!(title.as_deref(), Some("King James Version"));
        assert_eq!(v.iter().find(|v| v.book == "John" && v.verse == 16).unwrap().text, "For God so loved the world, that he gave his only begotten Son");
        let (m, _) = read_bible(&mysword_bible(&d.0)).unwrap();
        assert_eq!(m[0].text, "In the beginning God created the heaven and the earth.");
        let (t, title) = read_bible(&theword_nt(&d.0)).unwrap();
        assert_eq!(t.len(), 7957, "every New Testament verse of the KJV");
        assert_eq!((t[0].book.as_str(), t[0].chapter, t[0].verse), ("Matt", 1, 1));
        assert_eq!(title.as_deref(), Some("Sample New Testament"));
        let found = identify(&theword_nt(&d.0)).unwrap();
        assert_eq!((found.count, found.title.as_str()), (7957, "Sample New Testament"));
    }

    #[test]
    fn locked_files_are_reported_and_never_read() {
        let d = Scratch::new("locked");
        // encrypted as a whole: not even a readable schema
        let whole = d.0.join("Premium.bblx");
        std::fs::write(&whole, scrambled(4096)).unwrap();
        let f = identify(&whole).unwrap();
        assert!(f.locked && f.count == 0, "{f:?}");
        assert!(matches!(read_bible(&whole), Err(Error::Locked)));
        // a file that opens, with scrambled verses
        let rows = esword_bible_scrambled(&d.0);
        assert!(identify(&rows).unwrap().locked);
        assert!(matches!(read_bible(&rows), Err(Error::Locked)));
        // theWord's own flags
        let tw = theword_commentary_locked(&d.0);
        assert!(identify(&tw).unwrap().locked);
        assert!(matches!(read_verse_notes(&tw), Err(Error::Locked)));
        // theWord's encrypted Bibles, by name alone
        let ontx = d.0.join("niv.ontx");
        std::fs::write(&ontx, "anything").unwrap();
        assert!(identify(&ontx).unwrap().locked);
        assert!(matches!(read_bible(&ontx), Err(Error::Locked)));
    }

    #[test]
    fn reading_never_changes_or_adds_files() {
        let d = Scratch::new("ro");
        let p = esword_study_notes(&d.0);
        let before = std::fs::read(&p).unwrap();
        let listing = || {
            let mut v: Vec<_> = std::fs::read_dir(&d.0).unwrap().flatten().map(|e| e.file_name()).collect();
            v.sort();
            v
        };
        let files = listing();
        let _ = identify(&p);
        let _ = read_verse_notes(&p);
        assert_eq!(std::fs::read(&p).unwrap(), before);
        assert_eq!(listing(), files, "no journal or lock file left beside it");
    }

    #[test]
    fn book_notes_prayers_memory_verses_and_verse_lists() {
        let d = Scratch::new("lists");
        let notes = read_verse_notes(&esword_commentary_v9(&d.0)).unwrap();
        assert!(notes.iter().any(|n| n.book == "John" && n.chapter == 0 && n.text == "The Gospel of belief."), "a note on the whole book: {notes:?}");
        let pr = read_lists(&esword_prayers(&d.0)).unwrap();
        assert_eq!((pr[0].title.as_str(), pr[0].text.as_str()), ("Mum's surgery", "For **peace** and a steady hand."));
        let f = identify(&esword_prayers(&d.0)).unwrap();
        assert_eq!((f.kind, f.count, f.kind.folder()), (Kind::PrayerList, 2, "Prayer list"));
        let mem = read_lists(&esword_memory(&d.0)).unwrap();
        assert_eq!(mem[0].title, "Memory verses");
        assert_eq!(mem[0].text, "**Assurance**\n- John 10:28\n- 1 John 5:13: that ye may know\n\n**Grace**\n- Eph 2:8-9", "by category, each in the person's order");
        let vl = read_lists(&esword_verse_list(&d.0)).unwrap();
        assert_eq!(vl[0].title, "Romans Road");
        assert_eq!(vl[0].text, "- Romans 3:23\n- Romans 6:23\n- Romans 10:9", "in the person's order");
        assert_eq!(Kind::VerseList.folder(), "Verse lists");
        assert_eq!(by_name(Path::new("x.ovlx")).map(|t| t.1), Some(Kind::Other), "highlights are listed, not brought over");
    }

    #[test]
    fn a_refx_holding_topics_is_topic_notes_and_lexicons_are_dictionaries() {
        let d = Scratch::new("refx");
        let topics = esword_topic_notes(&d.0);
        let refx = d.0.join("Sermons.refx");
        std::fs::copy(&topics, &refx).unwrap();
        let f = identify(&refx).unwrap();
        assert_eq!((f.kind, f.count), (Kind::TopicNotes, 2));
        assert_eq!(read_topic_notes(&refx).unwrap()[0].title, "Forgiveness");
        assert_eq!(by_name(Path::new("Strong.lexx")).map(|t| t.1), Some(Kind::Dictionary));
    }

    #[test]
    fn book_numbers_and_readability() {
        assert_eq!(book_osis(1), Some("Gen"));
        assert_eq!(book_osis(43), Some("John"));
        assert_eq!(book_osis(66), Some("Rev"));
        assert_eq!(book_osis(0), None);
        assert_eq!(book_osis(67), None, "apocrypha numbering differs between programs: not guessed");
        assert!(readable("Grace and peace"));
        assert!(!readable("\u{1}\u{2}\u{3}\u{4}x"));
    }
}
